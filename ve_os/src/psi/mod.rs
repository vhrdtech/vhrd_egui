//! Memory pressure as the kernel's pressure stall information (PSI) gives it: `/proc/pressure/memory`, or a
//! cgroup's `memory.pressure`.
//!
//! One read of the averages, for a decision at one moment (whether to prefetch now); the edges as they happen
//! from a [`Watcher`], whose thread waits on PSI triggers; elsewhere it reports every source off.

mod trigger;

#[cfg(all(unix, any(test, feature = "fakes")))]
pub use trigger::FakePsi;
pub use trigger::{Scope, Snapshot, SourceState, Stall, Trigger, Watch, Watcher, WatcherSettings};

use std::path::Path;

use crate::error::{ParseError, ReadError, read_text};

/// The system-wide memory pressure file.
pub const MEMORY_PRESSURE: &str = "/proc/pressure/memory";

/// A pressure file is two lines of about 70 bytes; more is not read.
pub const PRESSURE_BYTES_MAX: u64 = 1024;

/// The share of time tasks stalled on memory, averaged over the last 10 seconds, in percent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pressure {
    /// At least one task stalled (`some avg10`).
    pub some_avg10_pct: f32,
    /// Every non-idle task stalled at once (`full avg10`); 0 where the file has no `full` line.
    pub full_avg10_pct: f32,
}

/// The `avg10` of the line starting with `kind`.
fn avg10(text: &str, kind: &'static str) -> Result<Option<f32>, ParseError> {
    let Some(line) = text
        .lines()
        .find(|l| l.split_ascii_whitespace().next() == Some(kind))
    else {
        return Ok(None);
    };
    let value = line
        .split_ascii_whitespace()
        .find_map(|f| f.strip_prefix("avg10="))
        .ok_or(ParseError::Missing("avg10"))?;
    value
        .parse()
        .map(Some)
        .map_err(|_| ParseError::Missing("avg10"))
}

/// Parse a pressure file.
pub fn parse_pressure(text: &str) -> Result<Pressure, ParseError> {
    Ok(Pressure {
        some_avg10_pct: avg10(text, "some")?.ok_or(ParseError::Missing("some"))?,
        full_avg10_pct: avg10(text, "full")?.unwrap_or(0.0),
    })
}

/// Read and parse a pressure file.
pub fn read_pressure(path: &Path) -> Result<Pressure, ReadError> {
    let text = read_text(path, PRESSURE_BYTES_MAX)?;
    parse_pressure(&text).map_err(|e| ReadError::parse(path, e))
}

/// The machine's memory pressure; fails on a kernel without PSI (before 4.20, or `psi=0`).
pub fn memory_pressure() -> Result<Pressure, ReadError> {
    read_pressure(Path::new(MEMORY_PRESSURE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_lines_give_their_ten_second_average() {
        let text = "some avg10=12.50 avg60=2.30 avg300=4.09 total=2278399622\n\
                    full avg10=3.25 avg60=2.15 avg300=3.92 total=1550270447\n";
        assert_eq!(
            parse_pressure(text),
            Ok(Pressure {
                some_avg10_pct: 12.5,
                full_avg10_pct: 3.25,
            })
        );
    }

    #[test]
    fn a_file_without_full_has_no_full_stall() {
        let p = parse_pressure("some avg10=0.10 avg60=0.00 avg300=0.00 total=1\n").unwrap();
        assert!((p.full_avg10_pct).abs() < f32::EPSILON);
        assert_eq!(parse_pressure(""), Err(ParseError::Missing("some")));
        assert_eq!(
            parse_pressure("some avg60=1.00\n"),
            Err(ParseError::Missing("avg10"))
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_machine_reports_pressure_or_has_no_psi() {
        match memory_pressure() {
            Ok(p) => assert!(p.some_avg10_pct >= 0.0),
            Err(e) => assert!(e.io().is_some(), "{e}"),
        }
    }
}
