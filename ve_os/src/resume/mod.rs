//! The return of an app after it was hidden or swapped out (OS-9): when it starts, its stages, when it ends.
//!
//! [`Machine`] is pure: the host gives it each frame's facts ([`Input`]) with the time on its own clock, so the
//! rules run the same under a test's hand-moved clock. A return starts on the first of:
//!
//! - [`Cause::Shown`]: the app was surely hidden and is not any more (winit's `Occluded(false)`, Hyprland's
//!   workspace event, a restore from minimized).
//! - [`Cause::Gap`]: the first frame after a gap of [`Rules::gap`] while the process has at least
//!   [`Rules::swap_bytes_min`] in swap.
//! - [`Cause::SwapDrop`]: the process's swap shrank by [`Rules::swap_drop_bytes`] between two reads: its pages are
//!   coming back.
//! - [`Cause::Faults`]: the frame before took [`Rules::majflt_spike`] major faults on the UI thread.
//!
//! Then the app is [`Stage::Warming`]: the host draws its chrome, then its parts one by one under a frame budget.
//! It is [`Stage::Full`] again when the prefetch ([`Prefetcher`]) reports done, when no prefetch runs and a
//! warming frame drew every part, or after [`Rules::warm_max`]. Hosts match on [`Stage`], so a stage before
//! Warming can join it.

mod prefetcher;
mod probe;

use std::time::Duration;

#[cfg(any(test, feature = "fakes"))]
pub use prefetcher::FakePrefetch;
pub use prefetcher::{PrefetchState, Prefetcher};
#[cfg(any(test, feature = "fakes"))]
pub use probe::FakeProbe;
pub use probe::{Probe, SelfProbe};

/// What starts a return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The app was surely hidden and is not any more.
    Shown,
    /// A frame after a gap with memory in swap.
    Gap {
        /// The time since the frame before.
        gap: Duration,
        /// The process's swap at this frame.
        swap_bytes: u64,
    },
    /// The process's swap shrank between two reads.
    SwapDrop {
        /// The swap at the read before.
        from_bytes: u64,
        /// The swap now.
        to_bytes: u64,
    },
    /// The frame before took many major faults on the UI thread.
    Faults {
        /// Its major faults.
        majflt: u64,
    },
}

impl std::fmt::Display for Cause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Shown => f.write_str("shown again after being hidden"),
            Self::Gap { gap, swap_bytes } => write!(
                f,
                "a frame after {:.1} s with {} MiB in swap",
                gap.as_secs_f64(),
                swap_bytes >> 20
            ),
            Self::SwapDrop {
                from_bytes,
                to_bytes,
            } => write!(
                f,
                "swap shrank from {} to {} MiB",
                from_bytes >> 20,
                to_bytes >> 20
            ),
            Self::Faults { majflt } => write!(f, "{majflt} major faults in a frame"),
        }
    }
}

/// Why a warming ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The prefetch finished: the memory is back, or it brought back what it could.
    Prefetched,
    /// No prefetch ran and a warming frame drew every part.
    AllDrawn,
    /// [`Rules::warm_max`] passed.
    TimedOut,
}

impl End {
    /// A few words for the Debug window.
    pub fn name(self) -> &'static str {
        match self {
            Self::Prefetched => "the prefetch finished",
            Self::AllDrawn => "every part was drawn",
            Self::TimedOut => "the longest warming passed",
        }
    }
}

/// Where the app is in a return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The chrome, then the parts one by one while the frame stays under the budget; the rest wait.
    Warming {
        /// What started it.
        cause: Cause,
        /// When it started, on the host's clock.
        since_ns: u64,
    },
    /// Everything is drawn.
    Full,
}

impl Stage {
    /// One word for the Debug window.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Warming { .. } => "warming",
            Self::Full => "full",
        }
    }
}

/// When a return starts and ends; every field has its default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// A frame this long after the one before is a return when swap holds [`Self::swap_bytes_min`] (2 s). Also
    /// the time after a warming during which faults and a swap drop do not start another: the warming's own
    /// last frames fault too.
    pub gap: Duration,
    /// The least swap for [`Cause::Gap`] (4 MiB).
    pub swap_bytes_min: u64,
    /// The least shrink of swap between two reads for [`Cause::SwapDrop`] (16 MiB).
    pub swap_drop_bytes: u64,
    /// Read the process's swap this often while frames run ([`Machine::wants_swap`], 1 s); also after a gap.
    pub swap_read_every: Duration,
    /// The least major faults of one frame for [`Cause::Faults`] (64).
    pub majflt_spike: u64,
    /// The longest warming (3 s).
    pub warm_max: Duration,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            gap: Duration::from_secs(2),
            swap_bytes_min: 4 << 20,
            swap_drop_bytes: 16 << 20,
            swap_read_every: Duration::from_secs(1),
            majflt_spike: 64,
            warm_max: Duration::from_secs(3),
        }
    }
}

/// One frame's facts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Input {
    /// Now, on the host's clock.
    pub now_ns: u64,
    /// A sure source says the app is hidden.
    pub surely_hidden: bool,
    /// The major faults of the frame before on the UI thread; `None` when not counted.
    pub majflt: Option<u64>,
    /// The process's swap, read this frame because [`Machine::wants_swap`] asked; `None` when not read.
    pub swap_bytes: Option<u64>,
    /// The prefetch of this return.
    pub prefetch: Option<PrefetchState>,
}

/// What a frame changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// A return started this frame: start the prefetch.
    pub started: Option<Cause>,
    /// The warming ended this frame.
    pub ended: Option<End>,
}

/// The return's state, kept from frame to frame.
#[derive(Clone, Debug)]
pub struct Machine {
    stage: Stage,
    /// The last frame's time.
    last_frame_ns: Option<u64>,
    hidden: bool,
    /// The last swap read and when.
    swap: Option<(u64, u64)>,
    /// When the last warming ended.
    ended_ns: Option<u64>,
    /// A warming frame was drawn and held no part back.
    all_drawn: bool,
    returns: u64,
    last_end: Option<End>,
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine {
    /// Full, before any frame.
    pub fn new() -> Self {
        Self {
            stage: Stage::Full,
            last_frame_ns: None,
            hidden: false,
            swap: None,
            ended_ns: None,
            all_drawn: false,
            returns: 0,
            last_end: None,
        }
    }

    /// The stage now.
    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// The returns so far.
    pub fn returns(&self) -> u64 {
        self.returns
    }

    /// Why the last warming ended; `None` before the first end.
    pub fn last_end(&self) -> Option<End> {
        self.last_end
    }

    /// Whether the host should read the process's swap this frame, at `now_ns`: after a gap, or
    /// [`Rules::swap_read_every`] after the last read.
    pub fn wants_swap(&self, now_ns: u64, rules: &Rules) -> bool {
        let since = |t: u64| Duration::from_nanos(now_ns.saturating_sub(t));
        let gap = self.last_frame_ns.is_some_and(|t| since(t) >= rules.gap);
        let due = self
            .swap
            .is_none_or(|(_, at)| since(at) >= rules.swap_read_every);
        gap || due
    }

    /// A warming frame was drawn; `held_back` parts waited.
    pub fn drawn(&mut self, held_back: usize) {
        if matches!(self.stage, Stage::Warming { .. }) {
            self.all_drawn = held_back == 0;
        }
    }

    /// Take a frame's facts.
    pub fn frame(&mut self, input: &Input, rules: &Rules) -> Step {
        let now = input.now_ns;
        let gap = self
            .last_frame_ns
            .map(|t| Duration::from_nanos(now.saturating_sub(t)));
        self.last_frame_ns = Some(now);
        let was_hidden = std::mem::replace(&mut self.hidden, input.surely_hidden);
        let swap_before = self.swap.map(|(bytes, _)| bytes);
        if let Some(bytes) = input.swap_bytes {
            self.swap = Some((bytes, now));
        }
        let mut step = Step::default();
        if input.surely_hidden {
            return step;
        }
        if let Stage::Warming { since_ns, .. } = self.stage {
            step.ended = self.end(now, since_ns, input.prefetch, rules);
            if step.ended.is_some() {
                return step;
            }
        }
        if matches!(self.stage, Stage::Full) {
            let cause = self.cause(was_hidden, gap, swap_before, input, rules);
            if let Some(cause) = cause {
                self.stage = Stage::Warming {
                    cause,
                    since_ns: now,
                };
                self.all_drawn = false;
                self.returns += 1;
                step.started = Some(cause);
            }
        }
        step
    }

    fn end(
        &mut self,
        now: u64,
        since_ns: u64,
        prefetch: Option<PrefetchState>,
        rules: &Rules,
    ) -> Option<End> {
        let end = if prefetch.is_some_and(|p| p.is_finished()) {
            End::Prefetched
        } else if Duration::from_nanos(now.saturating_sub(since_ns)) >= rules.warm_max {
            End::TimedOut
        } else if self.all_drawn && !prefetch.is_some_and(|p| p.is_running()) {
            End::AllDrawn
        } else {
            return None;
        };
        self.stage = Stage::Full;
        self.ended_ns = Some(now);
        self.last_end = Some(end);
        Some(end)
    }

    fn cause(
        &self,
        was_hidden: bool,
        gap: Option<Duration>,
        swap_before: Option<u64>,
        input: &Input,
        rules: &Rules,
    ) -> Option<Cause> {
        if was_hidden {
            return Some(Cause::Shown);
        }
        if let (Some(gap), Some(swap_bytes)) = (gap, input.swap_bytes)
            && gap >= rules.gap
            && swap_bytes >= rules.swap_bytes_min
        {
            return Some(Cause::Gap { gap, swap_bytes });
        }
        let settled = self
            .ended_ns
            .is_none_or(|t| Duration::from_nanos(input.now_ns.saturating_sub(t)) >= rules.gap);
        if !settled {
            return None;
        }
        if let (Some(from_bytes), Some(to_bytes)) = (swap_before, input.swap_bytes)
            && from_bytes.saturating_sub(to_bytes) >= rules.swap_drop_bytes
        {
            return Some(Cause::SwapDrop {
                from_bytes,
                to_bytes,
            });
        }
        match input.majflt {
            Some(majflt) if majflt >= rules.majflt_spike => Some(Cause::Faults { majflt }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
