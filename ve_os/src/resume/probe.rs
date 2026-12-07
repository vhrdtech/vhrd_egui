//! Where a host gets the process facts a [`super::Machine`] takes: the UI thread's major faults and the swap.

use crate::stat::{Faults, ThreadFaults};

/// The process facts of a frame, read on the UI thread.
pub trait Probe: Send {
    /// The calling thread's major faults since the last call; `None` where they cannot be read.
    fn majflt(&mut self) -> Option<u64>;
    /// The process's swap; `None` where it cannot be read.
    fn swap_bytes(&mut self) -> Option<u64>;
}

/// The real facts: the thread's stat file (kept open, read without allocating) and `/proc/self/status`.
#[derive(Debug, Default)]
pub struct SelfProbe {
    /// The stat file once opened, `None` inside when it could not be.
    faults: Option<Option<(ThreadFaults, Faults)>>,
}

impl SelfProbe {
    /// One that opens the stat file on its first read, on the thread that reads.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Probe for SelfProbe {
    fn majflt(&mut self) -> Option<u64> {
        let opened = self.faults.get_or_insert_with(|| {
            let mut file = ThreadFaults::open().ok()?;
            let start = file.read().ok()?;
            Some((file, start))
        });
        let (file, last) = opened.as_mut()?;
        let now = file.read().ok()?;
        let majflt = now.since(last).majflt;
        *last = now;
        Some(majflt)
    }

    fn swap_bytes(&mut self) -> Option<u64> {
        crate::status::self_status().ok().map(|s| s.swap_bytes)
    }
}

/// Facts a test sets: clones share them.
#[cfg(any(test, feature = "fakes"))]
#[derive(Clone, Debug, Default)]
pub struct FakeProbe {
    facts: std::sync::Arc<std::sync::Mutex<FakeFacts>>,
}

#[cfg(any(test, feature = "fakes"))]
#[derive(Debug, Default)]
struct FakeFacts {
    majflt: u64,
    swap_bytes: u64,
    swap_reads: u64,
}

#[cfg(any(test, feature = "fakes"))]
impl FakeProbe {
    /// No faults, nothing in swap.
    pub fn new() -> Self {
        Self::default()
    }

    fn facts(&self) -> std::sync::MutexGuard<'_, FakeFacts> {
        self.facts
            .lock()
            .expect("the fake's lock is held for a store, never across a panic")
    }

    /// The next read of faults gives `majflt`, the ones after it 0.
    pub fn fault(&self, majflt: u64) {
        self.facts().majflt = majflt;
    }

    /// The process's swap from now on.
    pub fn set_swap(&self, bytes: u64) {
        self.facts().swap_bytes = bytes;
    }

    /// The reads of swap so far.
    pub fn swap_reads(&self) -> u64 {
        self.facts().swap_reads
    }
}

#[cfg(any(test, feature = "fakes"))]
impl Probe for FakeProbe {
    fn majflt(&mut self) -> Option<u64> {
        Some(std::mem::take(&mut self.facts().majflt))
    }

    fn swap_bytes(&mut self) -> Option<u64> {
        let mut facts = self.facts();
        facts.swap_reads += 1;
        Some(facts.swap_bytes)
    }
}
