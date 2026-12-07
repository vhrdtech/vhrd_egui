//! A prefetch tried on a buffer of the process's own: fill it, push the process to swap through its cgroup's
//! `memory.reclaim` (as the swap rehearsal does), prefetch, then touch every page of the buffer and count the
//! touching thread's major faults. Without a prefetch the same steps measure what the touch alone costs.
//!
//! The reclaim takes the pages of every process in the cgroup, so it runs only where the cgroup holds this
//! process alone ([`Target::check`]): `systemd-run --user --scope ve_os prefetch-trial`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::error::ReadError;
use crate::rehearse::{Refusal, RehearsalError, RehearsalSettings, Target};
use crate::stat::{Faults, ThreadFaults};

use super::{
    HotSet, Outcome, Prefetch, PrefetchError, PrefetchSettings, Report, Skip, span_of,
    swapped_bytes,
};

/// The largest buffer a trial fills.
pub const BUFFER_BYTES_MAX: u64 = 16 << 30;

/// What a trial does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrialSettings {
    /// The buffer pushed out and brought back, 1 MiB to [`BUFFER_BYTES_MAX`] (256 MiB).
    pub buffer_bytes: u64,
    /// The prefetch between the reclaim and the touch; `None` touches at once: the cost without one.
    pub prefetch: Option<PrefetchSettings>,
}

impl Default for TrialSettings {
    fn default() -> Self {
        Self {
            buffer_bytes: 256 << 20,
            prefetch: Some(PrefetchSettings::default()),
        }
    }
}

/// What a trial measured.
#[derive(Clone, Debug, PartialEq)]
pub struct TrialRow {
    /// The buffer's size.
    pub buffer_bytes: u64,
    /// Bytes of the buffer in swap after the reclaim.
    pub swapped_bytes: u64,
    /// The prefetch's report; `None` without one.
    pub prefetch: Option<Report>,
    /// The touching thread's faults while it read one byte of every page.
    pub touch_faults: Faults,
    /// How long the touch took.
    pub touch_took: Duration,
}

impl TrialRow {
    /// The buffer's bytes per second while the touch brought them back, in MiB; the rate a UI thread sees.
    pub fn touch_mib_per_s(&self) -> f64 {
        let secs = self.touch_took.as_secs_f64();
        if secs > 0.0 {
            #[expect(clippy::cast_precision_loss, reason = "a rate shown in MiB/s")]
            let b = self.swapped_bytes as f64;
            b / f64::from(1 << 20) / secs
        } else {
            0.0
        }
    }
}

/// Why a trial could not run, or failed.
#[derive(Debug)]
pub enum TrialError {
    /// The reclaim cannot run here: not alone in the cgroup, no `memory.reclaim`, no swap.
    Refused(Refusal),
    /// Too little free swap for the buffer.
    SwapRoom {
        /// Free swap.
        free_bytes: u64,
        /// What the trial needs: twice the buffer, for the rest of the process too.
        need_bytes: u64,
    },
    /// The settings are out of range.
    Settings(String),
    /// The reclaim failed.
    Reclaim(RehearsalError),
    /// The touching thread's faults could not be read.
    Faults(ReadError),
    /// The page tables could not be read, or the prefetch failed.
    Prefetch(PrefetchError),
    /// The prefetch was skipped.
    Skipped(Skip),
}

impl std::fmt::Display for TrialError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(r) => r.fmt(f),
            Self::SwapRoom {
                free_bytes,
                need_bytes,
            } => write!(
                f,
                "{} MiB of swap free, the trial needs {} MiB",
                free_bytes >> 20,
                need_bytes >> 20
            ),
            Self::Settings(e) => write!(f, "settings out of range: {e}"),
            Self::Reclaim(e) => e.fmt(f),
            Self::Faults(e) => write!(f, "cannot count the faults: {e}"),
            Self::Prefetch(e) => e.fmt(f),
            Self::Skipped(s) => write!(f, "the prefetch was skipped: {s}"),
        }
    }
}

impl std::error::Error for TrialError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Refused(e) => Some(e),
            Self::Reclaim(e) => Some(e),
            Self::Faults(e) => Some(e),
            Self::Prefetch(e) => Some(e),
            Self::SwapRoom { .. } | Self::Settings(_) | Self::Skipped(_) => None,
        }
    }
}

impl TrialError {
    /// Whether the trial cannot run on this machine or in this cgroup, as against having failed.
    pub fn is_refusal(&self) -> bool {
        matches!(self, Self::Refused(_) | Self::SwapRoom { .. })
    }
}

/// Fill a buffer about as compressible as an app's heap (half of each page noise, half zeros): zram stores a
/// page of one repeated byte without compressing it, which would flatter the numbers.
fn fill(bytes: u64) -> Vec<u8> {
    let len = usize::try_from(bytes).expect("checked against BUFFER_BYTES_MAX");
    let mut buf = vec![0u8; len];
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
    for page in buf.chunks_mut(4096) {
        let noise = page.len() / 2;
        for b in &mut page[..noise] {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = x.to_le_bytes()[0];
        }
    }
    buf
}

/// Read one byte of every page; the sum keeps the reads from being optimised away.
fn touch(buf: &[u8]) -> u64 {
    buf.iter().step_by(4096).fold(0u64, |a, &b| {
        a.wrapping_add(u64::from(std::hint::black_box(b)))
    })
}

/// Run one trial on this thread; blocks for the reclaim, the prefetch and the touch (seconds).
pub fn run(settings: &TrialSettings) -> Result<TrialRow, TrialError> {
    if !(1 << 20..=BUFFER_BYTES_MAX).contains(&settings.buffer_bytes) {
        return Err(TrialError::Settings(format!(
            "a buffer of {} bytes is not 1 MiB to {} GiB",
            settings.buffer_bytes,
            BUFFER_BYTES_MAX >> 30
        )));
    }
    if let Some(p) = &settings.prefetch {
        p.validate().map_err(TrialError::Settings)?;
    }
    let target = Target::check().map_err(TrialError::Refused)?;
    let need_bytes = settings.buffer_bytes * 2;
    let free_bytes = target.meminfo().swap_free_bytes;
    if free_bytes < need_bytes {
        return Err(TrialError::SwapRoom {
            free_bytes,
            need_bytes,
        });
    }
    let buf = fill(settings.buffer_bytes);
    let span = span_of(&buf);
    let mut faults = ThreadFaults::open().map_err(TrialError::Faults)?;
    // Touch once so the touch's own code is resident and the hot set holds it.
    std::hint::black_box(touch(&buf));
    let hot = HotSet::capture().map_err(TrialError::Prefetch)?;
    target
        .reclaim(&RehearsalSettings::default())
        .map_err(TrialError::Reclaim)?;
    let swapped = swapped_bytes(span).map_err(TrialError::Prefetch)?;
    let prefetch = match settings.prefetch {
        None => None,
        Some(p) => match Prefetch::start(p, Some(Arc::new(hot)), || {}).wait() {
            Outcome::Done(r) | Outcome::Cancelled(r) => Some(r),
            Outcome::Skipped(s) => return Err(TrialError::Skipped(s)),
            Outcome::Failed(e) => return Err(TrialError::Prefetch(e)),
        },
    };
    let before = faults.read().map_err(TrialError::Faults)?;
    let t0 = Instant::now();
    std::hint::black_box(touch(&buf));
    let touch_took = t0.elapsed();
    let after = faults.read().map_err(TrialError::Faults)?;
    Ok(TrialRow {
        buffer_bytes: settings.buffer_bytes,
        swapped_bytes: swapped,
        prefetch,
        touch_faults: after.since(&before),
        touch_took,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buffer_is_half_noise_half_zeros() {
        let buf = fill(8192);
        assert!(buf[..2048].iter().any(|&b| b != 0));
        assert!(buf[2048..4096].iter().all(|&b| b == 0));
        assert!(buf[4096..6144].iter().any(|&b| b != 0));
        assert_ne!(buf[..2048], buf[4096..6144], "no page repeats another");
    }

    #[test]
    fn a_buffer_out_of_range_is_refused_before_anything_runs() {
        let s = TrialSettings {
            buffer_bytes: 4096,
            prefetch: None,
        };
        assert!(matches!(run(&s), Err(TrialError::Settings(_))));
    }
}
