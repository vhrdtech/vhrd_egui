//! A process's memory as `/proc/PID/status` and `/proc/meminfo` give it.

use std::path::Path;

use crate::error::{ParseError, ReadError, number, read_text};

/// `/proc/PID/status` is about 1.5 KiB; more is not read.
pub const STATUS_BYTES_MAX: u64 = 16 * 1024;

/// `/proc/meminfo` is about 1.5 KiB; more is not read.
pub const MEMINFO_BYTES_MAX: u64 = 16 * 1024;

/// A process's memory from its status file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// Resident memory (`VmRSS`).
    pub rss_bytes: u64,
    /// Resident anonymous memory: heap, stacks, private mappings (`RssAnon`).
    pub rss_anon_bytes: u64,
    /// Resident file-backed memory: code, libraries, mapped files (`RssFile`).
    pub rss_file_bytes: u64,
    /// Resident shared memory (`RssShmem`).
    pub rss_shmem_bytes: u64,
    /// Anonymous memory swapped out, zram included (`VmSwap`).
    pub swap_bytes: u64,
    /// The process's threads.
    pub threads: u64,
}

/// The value of a `Key:   N kB` line in bytes, or of a `Key:   N` line as it is.
fn field(text: &str, key: &'static str) -> Result<u64, ParseError> {
    let value = text
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
        .ok_or(ParseError::Missing(key))?
        .trim();
    match value.strip_suffix("kB") {
        Some(kib) => number(key, Some(kib.trim())).map(|k| k.saturating_mul(1024)),
        None => number(key, Some(value)),
    }
}

/// Parse a status file. Kernel threads have no memory lines and fail with [`ParseError::Missing`].
pub fn parse_status(text: &str) -> Result<Status, ParseError> {
    Ok(Status {
        rss_bytes: field(text, "VmRSS")?,
        rss_anon_bytes: field(text, "RssAnon")?,
        rss_file_bytes: field(text, "RssFile")?,
        rss_shmem_bytes: field(text, "RssShmem")?,
        swap_bytes: field(text, "VmSwap")?,
        threads: field(text, "Threads")?,
    })
}

/// Read and parse a status file.
pub fn read_status(path: &Path) -> Result<Status, ReadError> {
    let text = read_text(path, STATUS_BYTES_MAX)?;
    parse_status(&text).map_err(|e| ReadError::parse(path, e))
}

/// This process's memory.
pub fn self_status() -> Result<Status, ReadError> {
    read_status(Path::new("/proc/self/status"))
}

/// The machine's memory and swap from `/proc/meminfo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemInfo {
    /// Physical memory (`MemTotal`).
    pub total_bytes: u64,
    /// What could be had without swapping (`MemAvailable`).
    pub available_bytes: u64,
    /// Swap space, zram included (`SwapTotal`); 0 without swap.
    pub swap_total_bytes: u64,
    /// Unused swap space (`SwapFree`).
    pub swap_free_bytes: u64,
}

/// Parse `/proc/meminfo`.
pub fn parse_meminfo(text: &str) -> Result<MemInfo, ParseError> {
    Ok(MemInfo {
        total_bytes: field(text, "MemTotal")?,
        available_bytes: field(text, "MemAvailable")?,
        swap_total_bytes: field(text, "SwapTotal")?,
        swap_free_bytes: field(text, "SwapFree")?,
    })
}

/// The machine's memory and swap.
pub fn meminfo() -> Result<MemInfo, ReadError> {
    let path = Path::new("/proc/meminfo");
    let text = read_text(path, MEMINFO_BYTES_MAX)?;
    parse_meminfo(&text).map_err(|e| ReadError::parse(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A GUI app's status, captured and cut to the lines around the ones read.
    const STATUS: &str = "Name:\tve_demo\nUmask:\t0022\nState:\tS (sleeping)\nVmPeak:\t 1473256 kB\n\
        VmHWM:\t  312480 kB\nVmRSS:\t  288112 kB\nRssAnon:\t  201320 kB\nRssFile:\t   80412 kB\n\
        RssShmem:\t    6380 kB\nVmData:\t 1302624 kB\nVmSwap:\t   27648 kB\nHugetlbPages:\t       0 kB\n\
        CoreDumping:\t0\nThreads:\t23\nSigQ:\t0/127573\n";

    #[test]
    fn status_values_are_in_bytes() {
        let s = parse_status(STATUS).unwrap();
        assert_eq!(
            s,
            Status {
                rss_bytes: 288_112 * 1024,
                rss_anon_bytes: 201_320 * 1024,
                rss_file_bytes: 80_412 * 1024,
                rss_shmem_bytes: 6_380 * 1024,
                swap_bytes: 27_648 * 1024,
                threads: 23,
            }
        );
    }

    #[test]
    fn a_kernel_thread_has_no_memory_lines() {
        let kthread = "Name:\tkworker/0:1\nState:\tI (idle)\nThreads:\t1\n";
        assert_eq!(parse_status(kthread), Err(ParseError::Missing("VmRSS")));
    }

    #[test]
    fn a_key_is_matched_whole() {
        // VmRSS must not be read from a line of another key that starts the same.
        let text = STATUS.replace("VmRSS:", "VmRSSx:");
        assert_eq!(parse_status(&text), Err(ParseError::Missing("VmRSS")));
    }

    #[test]
    fn meminfo_reads_memory_and_swap() {
        let text = "MemTotal:       32651228 kB\nMemFree:          412000 kB\nMemAvailable:    9213456 kB\n\
                    SwapCached:       482304 kB\nSwapTotal:      31457276 kB\nSwapFree:        3812004 kB\n";
        let m = parse_meminfo(text).unwrap();
        assert_eq!(m.total_bytes, 32_651_228 * 1024);
        assert_eq!(m.available_bytes, 9_213_456 * 1024);
        assert_eq!(m.swap_total_bytes, 31_457_276 * 1024);
        assert_eq!(m.swap_free_bytes, 3_812_004 * 1024);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_has_resident_memory_and_threads() {
        let s = self_status().unwrap();
        assert!(s.rss_bytes > 0);
        assert!(s.threads >= 1);
        assert!(meminfo().unwrap().total_bytes > 0);
    }
}
