//! What the OS did to the UI thread, beside the frames (CHR-28): the thread's page faults counted per frame, the
//! process's resident and swapped memory read after a pause, and the stall log, the frames over a threshold with
//! what they ran and faulted. The Debug window's *Process* section shows them.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use egui::Ui;
use ve_basics::perf::{Breakdown, Recorder, Span};
use ve_os::{Faults, ThreadFaults};

/// The counter of the UI thread's major page faults: pages read in from swap or a file.
pub const MAJOR_FAULTS: &str = "ui.majflt";
/// The counter of the UI thread's minor page faults: no I/O.
pub const MINOR_FAULTS: &str = "ui.minflt";
/// The gauge of the process's resident memory (`VmRSS`), bytes.
pub const RSS_GAUGE: &str = "vm.rss";
/// The gauge of the process's swapped memory (`VmSwap`), bytes.
pub const SWAP_GAUGE: &str = "vm.swap";

/// The most stalls [`ProcessSettings::stalls_kept`] may keep.
pub const STALLS_KEPT_MAX: usize = 1024;
/// The most scopes [`ProcessSettings::stall_scopes`] may keep per stall.
pub const STALL_SCOPES_MAX: usize = 32;
/// The log target of a frame over [`ProcessSettings::slow_frame`].
pub const SLOW_FRAME_TARGET: &str = "ui.frame.slow";

/// What the shell watches of the process (CHR-28).
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessSettings {
    /// Count the UI thread's page faults into each recorded frame ([`MAJOR_FAULTS`], [`MINOR_FAULTS`]): one
    /// read of `/proc/thread-self/stat` per frame, a few microseconds.
    pub faults: bool,
    /// Read the process's resident and swapped memory ([`RSS_GAUGE`], [`SWAP_GAUGE`]) when a frame follows a
    /// pause of the recorder's idle line: what the OS took while the app slept shows before it comes back.
    pub memory_after_pause: bool,
    /// A frame whose CPU time reaches this goes into the stall log.
    pub stall_after: Duration,
    /// Stalls kept, the oldest dropped first; at most [`STALLS_KEPT_MAX`].
    pub stalls_kept: usize,
    /// The largest scopes kept with each stall; at most [`STALL_SCOPES_MAX`].
    pub stall_scopes: usize,
    /// A frame whose CPU time reaches this is logged as a warning on the target [`SLOW_FRAME_TARGET`], with its
    /// largest scopes and the calls started in it that still run; `None` logs none. On in debug builds at 50 ms.
    pub slow_frame: Option<Duration>,
}

impl Default for ProcessSettings {
    fn default() -> Self {
        Self {
            faults: true,
            memory_after_pause: true,
            stall_after: Duration::from_millis(100),
            stalls_kept: 64,
            stall_scopes: 8,
            slow_frame: cfg!(debug_assertions).then_some(Duration::from_millis(50)),
        }
    }
}

/// A frame that took [`ProcessSettings::stall_after`] or longer.
#[derive(Clone, Debug, PartialEq)]
pub struct Stall {
    /// Counts the stalls of the shell from 1, in the order they came into the log. Those of another window come after
    /// its next frame, so [`Self::at_ns`] may go back between two of them.
    pub seq: u64,
    /// The title of the OS window it was in; `None` for the main one.
    pub window: Option<Arc<str>>,
    /// When the frame began, on the recorder's clock.
    pub at_ns: u64,
    /// Its CPU time as the host measured it (eframe: without the wait for the display), else the shell's ui.
    pub cpu: Duration,
    /// The UI thread's page faults from this frame's begin to the next one's.
    pub faults: Faults,
    /// The process's swapped memory as the frame began, when it followed a pause.
    pub swap_before_bytes: Option<u64>,
    /// The frame came after a pause: a switch back to an app that slept.
    pub after_pause: bool,
    /// Its largest scopes and their time, largest first.
    pub scopes: Vec<(Arc<str>, Duration)>,
}

impl Stall {
    /// Its time, faults, swap and pause, without the scopes.
    fn headline(&self) -> String {
        let swap = self
            .swap_before_bytes
            .map(|b| format!(", swapped {:.1} MiB before", mib(b)))
            .unwrap_or_default();
        let pause = if self.after_pause {
            ", after a pause"
        } else {
            ""
        };
        format!(
            "{:.1} ms, {} major and {} minor faults{swap}{pause}",
            self.cpu.as_secs_f64() * 1000.0,
            self.faults.majflt,
            self.faults.minflt
        )
    }
}

/// One line: the window when it is not the main one, time, faults, swap before, whether it followed a pause, then its
/// scopes, largest first.
impl std::fmt::Display for Stall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(window) = &self.window {
            write!(f, "{window}: ")?;
        }
        f.write_str(&self.headline())?;
        for (i, (name, time)) in self.scopes.iter().enumerate() {
            let sep = if i == 0 { "; " } else { ", " };
            write!(f, "{sep}{name} {:.1} ms", time.as_secs_f64() * 1000.0)?;
        }
        Ok(())
    }
}

/// The process watch of one shell.
pub(crate) struct Process {
    settings: ProcessSettings,
    faults: Option<ThreadFaults>,
    /// Why the faults are not counted.
    faults_off: Option<String>,
    /// The thread's faults at the last read.
    seen: Option<Faults>,
    /// The process's memory at the last read, and when (recorder clock).
    memory: Option<(ve_os::Status, u64)>,
    memory_error: Option<String>,
    stalls: VecDeque<Stall>,
    /// How many stalls came into the log.
    stall_seq: u64,
    /// The title of the OS window whose frames these are; `None` for the main one.
    pub(crate) window: Option<Arc<str>>,
    breakdown: Breakdown,
    /// The app's calls, for the calls a slow frame started.
    pub(crate) calls: Option<im_promise::Runtime>,
}

/// What the frame under way knows for its stall check at the next begin.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FrameFacts {
    pub(crate) start_ns: u64,
    pub(crate) swap_before_bytes: Option<u64>,
    pub(crate) after_pause: bool,
}

impl Process {
    /// Opens the thread's stat file: call it on the UI thread.
    pub(crate) fn new(mut settings: ProcessSettings) -> Self {
        settings.stalls_kept = settings.stalls_kept.min(STALLS_KEPT_MAX);
        settings.stall_scopes = settings.stall_scopes.min(STALL_SCOPES_MAX);
        let (faults, faults_off) = if settings.faults {
            match ThreadFaults::open() {
                Ok(f) => (Some(f), None),
                Err(e) => (None, Some(e.to_string())),
            }
        } else {
            (None, Some("off in the shell's process settings".to_owned()))
        };
        Self {
            settings,
            faults,
            faults_off,
            seen: None,
            memory: None,
            memory_error: None,
            stalls: VecDeque::new(),
            stall_seq: 0,
            window: None,
            breakdown: Breakdown::default(),
            calls: None,
        }
    }

    /// The thread's faults since the last call; counted into the newest frame when `book` (the one that ended,
    /// with its tail). Allocates nothing.
    pub(crate) fn faults(&mut self, rec: &Recorder, book: bool) -> Faults {
        let Some(file) = &mut self.faults else {
            return Faults::default();
        };
        let now = match file.read() {
            Ok(f) => f,
            Err(e) => {
                self.faults_off = Some(e.to_string());
                self.faults = None;
                return Faults::default();
            }
        };
        let since = self.seen.map(|s| now.since(&s)).unwrap_or_default();
        self.seen = Some(now);
        if book {
            if since.majflt > 0 {
                rec.count(MAJOR_FAULTS, since.majflt);
            }
            if since.minflt > 0 {
                rec.count(MINOR_FAULTS, since.minflt);
            }
        }
        since
    }

    /// After a pause: read the process's memory into the gauges; its swapped bytes for the stall check.
    pub(crate) fn after_pause(&mut self, rec: &Recorder) -> Option<u64> {
        if !self.settings.memory_after_pause {
            return None;
        }
        match ve_os::self_status() {
            Ok(s) => {
                rec.gauge(RSS_GAUGE, s.rss_bytes);
                rec.gauge(SWAP_GAUGE, s.swap_bytes);
                self.memory = Some((s, rec.now_ns()));
                self.memory_error = None;
                Some(s.swap_bytes)
            }
            Err(e) => {
                self.memory_error = Some(e.to_string());
                None
            }
        }
    }

    /// The frame `frame` took `cpu` and faulted `faults`: kept when it is a stall. Called after the next frame
    /// began, so its scopes, tail included, are recorded.
    pub(crate) fn check_stall(
        &mut self,
        rec: &Recorder,
        frame: FrameFacts,
        cpu: Duration,
        faults: Faults,
    ) {
        let kept = self.settings.stalls_kept > 0 && cpu >= self.settings.stall_after;
        let slow = self.settings.slow_frame.is_some_and(|after| cpu >= after);
        if !kept && !slow {
            return;
        }
        let span = Span {
            from_ns: frame.start_ns,
            to_ns: rec.now_ns(),
        };
        rec.breakdown(span, &mut self.breakdown);
        let scopes = self
            .breakdown
            .scopes
            .iter()
            .take(self.settings.stall_scopes)
            .map(|s| (s.name.clone(), s.total))
            .collect();
        let stall = Stall {
            seq: 0,
            window: self.window.clone(),
            at_ns: frame.start_ns,
            cpu,
            faults,
            swap_before_bytes: frame.swap_before_bytes,
            after_pause: frame.after_pause,
            scopes,
        };
        if slow {
            // Up to the next frame's begin: a call younger than that started in this frame or just after it.
            let since_start = Duration::from_nanos(span.to_ns.saturating_sub(span.from_ns));
            let started = self
                .calls
                .as_ref()
                .map(|rt| started_in(&rt.in_flight(), since_start));
            log::warn!(target: SLOW_FRAME_TARGET, "{}", slow_line(&stall, started.as_deref()));
        }
        if kept {
            self.keep(stall);
        }
    }

    /// Puts `stall` into the log, dropping the oldest of a full one.
    pub(crate) fn keep(&mut self, mut stall: Stall) {
        if self.settings.stalls_kept == 0 {
            return;
        }
        if self.stalls.len() >= self.settings.stalls_kept {
            self.stalls.pop_front();
        }
        self.stall_seq += 1;
        stall.seq = self.stall_seq;
        self.stalls.push_back(stall);
    }

    /// The stalls kept, which leave this log for the main window's.
    pub(crate) fn take_stalls(&mut self) -> VecDeque<Stall> {
        std::mem::take(&mut self.stalls)
    }

    /// The stall log, oldest first.
    pub(crate) fn stalls(&self) -> &VecDeque<Stall> {
        &self.stalls
    }

    /// The Debug window's *Process* section.
    pub(crate) fn debug(&self, ui: &mut Ui, rec: &Recorder) {
        ui.collapsing("Process", |ui| {
            let now = rec.now_ns();
            match (&self.faults, &self.faults_off) {
                (Some(_), _) => {
                    let mut counters = Vec::new();
                    rec.counters(rec.last(Duration::from_secs(10)), &mut counters);
                    let of = |name: &str| counters.iter().find(|c| &*c.name == name);
                    let line = |c: Option<&ve_basics::perf::CounterStats>| {
                        c.map_or_else(
                            || "none".to_owned(),
                            |c| format!("{} (most {} in a frame)", c.total, c.worst),
                        )
                    };
                    ui.label(format!(
                        "UI thread faults, last 10 s: major {}, minor {}",
                        line(of(MAJOR_FAULTS)),
                        line(of(MINOR_FAULTS))
                    ));
                }
                (None, why) => {
                    ui.weak(format!(
                        "UI thread faults not counted: {}",
                        why.as_deref().unwrap_or("no reason given")
                    ));
                }
            }
            match (&self.memory, &self.memory_error) {
                (Some((s, at)), _) => {
                    ui.label(format!(
                        "Resident {:.1} MiB, swapped {:.1} MiB, read {:.0} s ago after a pause",
                        mib(s.rss_bytes),
                        mib(s.swap_bytes),
                        Duration::from_nanos(now.saturating_sub(*at)).as_secs_f64()
                    ));
                }
                (None, Some(e)) => {
                    ui.weak(format!("Memory not read: {e}"));
                }
                (None, None) if self.settings.memory_after_pause => {
                    ui.weak("Memory: read after the first pause");
                }
                (None, None) => {
                    ui.weak("Memory: not read, off in the shell's process settings");
                }
            }
            self.stall_log(ui, now);
        });
    }

    fn stall_log(&self, ui: &mut Ui, now: u64) {
        let after = self.settings.stall_after.as_millis();
        if self.stalls.is_empty() {
            ui.weak(format!("No stalls: no frame took {after} ms or more"));
            return;
        }
        ui.label(format!(
            "Stalls, frames of {after} ms or more (the last {}):",
            self.settings.stalls_kept
        ));
        for s in self.stalls.iter().rev() {
            let ago = Duration::from_nanos(now.saturating_sub(s.at_ns)).as_secs_f64();
            let window = s.window.as_ref().map(|w| format!(" in {w}"));
            let header = format!(
                "{ago:.0} s ago{}: {}",
                window.unwrap_or_default(),
                s.headline()
            );
            egui::CollapsingHeader::new(header)
                .id_salt(("stall", s.seq))
                .show(ui, |ui| {
                    if s.scopes.is_empty() {
                        ui.weak("No scopes recorded in it");
                    }
                    for (name, time) in &s.scopes {
                        ui.label(format!("{name}: {:.1} ms", time.as_secs_f64() * 1000.0));
                    }
                });
        }
    }
}

/// The names of the calls in `in_flight` that started within `since` from now, oldest first.
pub(crate) fn started_in(in_flight: &[im_promise::InFlight], since: Duration) -> Vec<&'static str> {
    let mut started: Vec<_> = in_flight.iter().filter(|call| call.age <= since).collect();
    started.sort_by_key(|call| std::cmp::Reverse(call.age));
    started.into_iter().map(|call| call.name).collect()
}

/// A slow frame as one log line: the stall's line, then the calls started in it that still run, when the shell
/// knows the app's calls.
pub(crate) fn slow_line(stall: &Stall, started: Option<&[&str]>) -> String {
    match started {
        None => stall.to_string(),
        Some([]) => format!("{stall}; no call started in it runs"),
        Some(names) => format!(
            "{stall}; calls started in it, running: {}",
            names.join(", ")
        ),
    }
}

fn mib(bytes: u64) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "a size shown in MiB")]
    let b = bytes as f64;
    b / f64::from(1 << 20)
}
