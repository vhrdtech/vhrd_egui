//! The swap rehearsal in the shell (OS-3): `ve_os::Rehearsal` pushes the app's memory to swap through its own
//! cgroup, wakes the app, and the shell records the frames that bring it back. Started from the Debug window's
//! *Swap rehearsal* section or by the host ([`crate::Shell::rehearse`]).

use std::time::Duration;

use egui::Ui;
use ve_basics::perf::Recorder;
use ve_os::{
    FrameRow, Phase, Reclaim, Refusal, Rehearsal, RehearsalError, RehearsalSettings, SwitchBack,
};

use crate::Repainter;
use crate::perf::{Ended, Perf};

/// How a rehearsal ended.
#[derive(Debug)]
pub enum RehearsalOutcome {
    /// It ran: the reclaim and the frames of the switch-back.
    Done(SwitchBack),
    /// It cannot run here, and why.
    Refused(Refusal),
    /// It failed.
    Failed(RehearsalError),
}

impl std::fmt::Display for RehearsalOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Done(s) => s.fmt(f),
            Self::Refused(r) => write!(f, "swap rehearsal refused: {r}"),
            Self::Failed(e) => write!(f, "swap rehearsal failed: {e}"),
        }
    }
}

/// The frames after the wake, as they end.
#[derive(Debug)]
pub(crate) struct Recording {
    reclaim: Reclaim,
    /// Frames that began before this are not part of the switch-back.
    from_ns: u64,
    /// The first row's begin.
    first_ns: Option<u64>,
    rows: Vec<FrameRow>,
    wanted: usize,
}

impl Recording {
    /// `wanted` is at most `ve_os::rehearse::FRAMES_MAX`: the rehearsal refuses more.
    pub(crate) fn new(reclaim: Reclaim, from_ns: u64, wanted: u32) -> Self {
        let wanted = wanted.min(ve_os::rehearse::FRAMES_MAX) as usize;
        Self {
            reclaim,
            from_ns,
            first_ns: None,
            rows: Vec::with_capacity(wanted),
            wanted,
        }
    }

    /// Takes the frame that ended; `true` once it holds every frame wanted.
    pub(crate) fn frame(&mut self, ended: Option<Ended>) -> bool {
        if let Some(e) = ended.filter(|e| e.start_ns >= self.from_ns) {
            let first = *self.first_ns.get_or_insert(e.start_ns);
            self.rows.push(FrameRow {
                at: Duration::from_nanos(e.start_ns.saturating_sub(first)),
                cpu: e.cpu,
                faults: e.faults,
            });
        }
        self.rows.len() >= self.wanted
    }

    pub(crate) fn finish(self, swap_after_bytes: Option<u64>) -> SwitchBack {
        SwitchBack {
            reclaim: self.reclaim,
            frames: self.rows,
            swap_after_bytes,
        }
    }
}

/// A rehearsal running.
#[derive(Debug)]
struct Running {
    rehearsal: Rehearsal,
    /// The frames after the wake, once it woke.
    recording: Option<Recording>,
    /// What it is doing, as of this frame.
    doing: &'static str,
}

/// A rehearsal running, and the last one's outcome.
#[derive(Debug, Default)]
pub(crate) struct Rehearsing {
    running: Option<Running>,
    outcome: Option<RehearsalOutcome>,
    /// The outcome is new: [`Self::take_finished`] has not handed it out.
    fresh: bool,
}

impl Rehearsing {
    /// Start one unless one runs.
    pub(crate) fn start(&mut self, settings: RehearsalSettings, repainter: &Repainter) {
        if self.running.is_some() {
            return;
        }
        let repainter = repainter.clone();
        self.running = Some(Running {
            rehearsal: Rehearsal::start(settings, move || repainter.repaint()),
            recording: None,
            doing: Phase::Checking.label(),
        });
    }

    /// What it is doing; `None` while none runs.
    pub(crate) fn running(&self) -> Option<&'static str> {
        self.running.as_ref().map(|r| r.doing)
    }

    /// The last outcome, once, the frame it ends.
    pub(crate) fn take_finished(&mut self) -> Option<&RehearsalOutcome> {
        if !self.fresh {
            return None;
        }
        self.fresh = false;
        self.outcome.as_ref()
    }

    /// Each pass, after the shell's frame began: follows the phases, records the frames after the wake. With the
    /// recorder off no frame ends recorded: the report ends with the frames it has.
    pub(crate) fn frame(&mut self, perf: &mut Perf) {
        let ended = perf.take_ended();
        let Some(run) = &mut self.running else {
            return;
        };
        let done = match &mut run.recording {
            Some(rec) => rec.frame(ended) || !perf.recorder.is_enabled(),
            None => {
                let phase = run.rehearsal.phase();
                run.doing = phase.label();
                match phase {
                    Phase::Woken(r) => {
                        let r = *r;
                        // The frame under way is the first of the switch-back.
                        let from = perf.frame_start().unwrap_or_else(|| perf.recorder.now_ns());
                        let wanted = run.rehearsal.settings().frames;
                        run.recording = Some(Recording::new(r, from, wanted));
                        false
                    }
                    p => p.is_done(),
                }
            }
        };
        if !done {
            return;
        }
        let Some(run) = self.running.take() else {
            return;
        };
        self.outcome = Some(match (run.recording, run.rehearsal.into_phase()) {
            (Some(rec), _) => {
                RehearsalOutcome::Done(rec.finish(ve_os::self_status().ok().map(|s| s.swap_bytes)))
            }
            (None, Phase::Refused(r)) => RehearsalOutcome::Refused(r),
            (None, Phase::Failed(e)) => RehearsalOutcome::Failed(e),
            (None, p) => unreachable!(
                "only a refused or failed one ends unwoken, not {}",
                p.label()
            ),
        });
        self.fresh = true;
    }

    /// The Debug window's part: the button, what runs, the last outcome.
    pub(crate) fn debug(
        &mut self,
        ui: &mut Ui,
        rec: &Recorder,
        settings: RehearsalSettings,
        repainter: &Repainter,
    ) {
        ui.collapsing("Swap rehearsal", |ui| {
            let why_not = if let Some(doing) = self.running() {
                Some(format!("A rehearsal is running: {doing}"))
            } else if !rec.is_enabled() {
                Some("Frame recording is off; it records the switch-back".to_owned())
            } else {
                None
            };
            let button = ui.add_enabled(why_not.is_none(), egui::Button::new("Rehearse a swap-out"));
            let button = match &why_not {
                Some(why) => button.on_disabled_hover_text(why),
                None => button.on_hover_text(format!(
                    "Waits {:.0} s for the app to go quiet, pushes up to {} MiB of its memory to swap through its \
                     own cgroup (memory.reclaim, swappiness {}), holds it out {:.0} s, then records {} frames of \
                     the switch-back. Only when the app has a cgroup of its own.",
                    settings.settle.as_secs_f64(),
                    settings.reclaim_bytes >> 20,
                    settings.swappiness,
                    settings.hold.as_secs_f64(),
                    settings.frames
                )),
            };
            if button.clicked() {
                self.start(settings, repainter);
            }
            if let Some(doing) = self.running() {
                ui.weak(format!("Running: {doing}"));
            }
            match &self.outcome {
                Some(o @ RehearsalOutcome::Done(_)) => {
                    ui.label(egui::RichText::new(o.to_string()).monospace());
                }
                Some(o) => {
                    ui.label(o.to_string());
                }
                None => {
                    ui.weak("No rehearsal yet");
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use ve_os::{Faults, Reclaimed, Status};

    use super::*;

    fn ended(start_ns: u64, majflt: u64) -> Option<Ended> {
        Some(Ended {
            start_ns,
            cpu: Duration::from_millis(start_ns / 1000),
            faults: Faults { minflt: 0, majflt },
        })
    }

    #[test]
    fn the_switch_back_takes_the_frames_from_the_wake_on() {
        let reclaim = Reclaim {
            reclaimed: Reclaimed::All,
            before: Status::default(),
            after: Status::default(),
            took: Duration::ZERO,
            swap_free_bytes: 0,
        };
        let mut rec = Recording::new(reclaim, 10_000, 2);
        assert!(!rec.frame(ended(5_000, 1)), "before the wake");
        assert!(!rec.frame(None), "no frame ended");
        assert!(!rec.frame(ended(10_000, 40)));
        assert!(rec.frame(ended(26_000, 3)));
        let s = rec.finish(Some(4096));
        let rows: Vec<(u128, u64)> = s
            .frames
            .iter()
            .map(|r| (r.at.as_micros(), r.faults.majflt))
            .collect();
        assert_eq!(rows, [(0, 40), (16, 3)]);
        assert_eq!(s.faults().majflt, 43);
        assert_eq!(s.swap_after_bytes, Some(4096));
    }
}
