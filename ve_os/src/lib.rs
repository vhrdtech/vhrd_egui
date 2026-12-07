//! Facts about the process and the OS around a vhrd egui app, for measuring what a switch-back after swapping
//! costs and for knowing when to save memory (OS-1, OS-2, OS-3, OS-5, OS-6), the prefetch that brings swapped
//! memory back early (OS-7) and the stages of a return (OS-9).
//!
//! - [`stat`]: a task's page faults and CPU time (`/proc/PID/task/TID/stat`); [`ThreadFaults`], the calling
//!   thread's faults without allocating, cheap enough for a counter per frame.
//! - [`status`]: resident and swapped memory (`/proc/PID/status`), the machine's memory and swap
//!   (`/proc/meminfo`).
//! - [`smaps`]: the mappings (`/proc/PID/smaps`) and a [`Breakdown`]: anonymous against file-backed, the
//!   groups holding most, the most swapped.
//! - [`cgroup`]: the process's cgroup v2, who shares it, `memory.reclaim`.
//! - [`rehearse`]: the swap rehearsal, which pushes this process's memory to swap through its own cgroup and
//!   records the frames that bring it back.
//! - [`prefetch`]: bring the process's swapped pages back on worker threads, before the UI thread needs them.
//! - [`psi`]: memory pressure (PSI averages, triggers watched by a thread).
//! - [`presence`]: whether the person can see the app, from the window system, Hyprland ([`hyprland`]) and an
//!   idle rule, each saying how sure it is.
//! - [`resume`]: when a return from hidden or swapped out starts and ends, and the prefetch it claims.
//! - [`watch`]: another process's main-thread faults, CPU and swap over time; the engine of `ve_os watch`.
//!
//! Linux reads procfs and cgroupfs; elsewhere every read fails with an I/O error, and the parsers still work.
//! No eframe here: `ve_shell` takes this crate and stays eframe-free. egui only behind the feature `egui`.

pub mod cgroup;
mod error;
#[cfg(unix)]
pub mod hyprland;
pub mod prefetch;
pub mod presence;
pub mod psi;
pub mod rehearse;
pub mod resume;
pub mod smaps;
pub mod stat;
pub mod status;
pub mod watch;

pub use cgroup::{Cgroup, CgroupError, Reclaimed};
pub use error::{ParseError, ReadError};
pub use prefetch::{HotSet, Prefetch, PrefetchSettings};
pub use presence::{
    Certainty, DesktopFacts, Facts, Presence, PresenceSettings, State, Tracker, ViewportFacts,
};
pub use psi::Pressure;
pub use rehearse::{
    FrameRow, Phase, Reclaim, Refusal, Rehearsal, RehearsalError, RehearsalSettings, SwitchBack,
    Target,
};
pub use resume::{Cause, End, Machine, PrefetchState, Prefetcher, Rules, Stage};
pub use smaps::{Breakdown, Group, Mapping, MappingKind};
pub use stat::{Faults, TaskStat, ThreadFaults};
pub use status::{MemInfo, Status, meminfo, self_status};
pub use watch::{Process, Reading, Sample, Totals, Watched};
