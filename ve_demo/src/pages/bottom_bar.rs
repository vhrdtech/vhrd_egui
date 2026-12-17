//! The bottom bar page (CHR-5): drives the shell's own bottom bar. The page puts a link, a recording and readouts
//! on it, starts jobs and pushes messages there, and switches its progress strip; narrow the window to watch the
//! collapse ladder. Density and theme are the app's: the shell's Settings and theme switch.
//!
//! Run: `cargo run -p ve_demo -- --page bottom-bar`

use ve_dash::{Item, Job, Jobs, Message, Messages, ProgressStrip};
use ve_theme::{Tone, UiExt as _};

use super::{Bottom, Start};

/// How much of a demo job a second does.
const JOB_RATE_PER_S: f32 = 0.08;

/// The shell's jobs and messages, the jobs this page runs, and what the page last saw.
pub struct Page {
    ctx: egui::Context,
    jobs: Jobs,
    messages: Messages,
    running: Vec<(Job, f32)>,
    paused: bool,
    /// The strip the bar shows, and whether the page changed it this frame.
    strip: ProgressStrip,
    strip_picked: bool,
    last_action: Option<String>,
}

impl Page {
    /// On the shell's jobs and messages.
    pub fn new(start: &Start) -> Self {
        Self {
            ctx: start.ctx.clone(),
            jobs: start.jobs.clone(),
            messages: start.messages.clone(),
            running: Vec::new(),
            paused: false,
            strip: ProgressStrip::default(),
            strip_picked: false,
            last_action: None,
        }
    }
}

impl super::Page for Page {
    fn bottom(&mut self, bar: &mut Bottom<'_>) {
        if self.strip_picked {
            bar.settings.strip = self.strip;
            self.strip_picked = false;
        } else {
            self.strip = bar.settings.strip;
        }
        if let Some(a) = bar.last.and_then(|l| l.action.as_ref()) {
            self.last_action = Some(a.clone());
        }
        let time = self.ctx.input(|i| i.time);
        let frame_ms = format!("{:.1} ms", 4.0 + 2.0 * (time * 1.7).sin().abs());
        bar.left
            .push(Item::link(Tone::Good, "dev0 · USB · 12 Mbit/s"));
        bar.left.push(if self.paused {
            Item::recording("00:12:04", "1.2 GB").paused()
        } else {
            Item::recording(
                format!(
                    "00:{:02}:{:02}",
                    (time / 60.0) as u32 % 60,
                    time as u32 % 60
                ),
                "1.2 GB",
            )
        });
        bar.right
            .push(Item::readout("cursor", "", "0.452 800 s", 12).hover("Cursor time"));
        bar.right.push(
            Item::readout("selection", "Δ", "23.5 ms · 41", 12).hover("Selection length and count"),
        );
        bar.right
            .push(Item::readout("memory", "", "412 MB", 7).hover("Memory in use"));
        bar.right
            .push(Item::readout("load", "load", frame_ms, 7).hover("A readout that changes"));
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        let dt = ui.input(|i| i.stable_dt);
        // Jobs advance by themselves; a cancelled one stops.
        self.running.retain_mut(|(job, f)| {
            *f += dt * JOB_RATE_PER_S;
            job.set(*f);
            *f < 1.0 && !job.cancelled()
        });
        ui.section_header(
            "The bottom bar",
            "This page puts its items on the app's bottom bar below; right-click the bar for its menu",
        );
        ui.horizontal(|ui| {
            ui.label("Progress strip");
            for (v, n, why) in [
                (
                    ProgressStrip::Plain,
                    "Plain line",
                    "A line along the bar's top edge",
                ),
                (
                    ProgressStrip::Vernier,
                    "Vernier",
                    "A line with a scale under it, lit where done",
                ),
                (
                    ProgressStrip::Off,
                    "Off",
                    "No strip; the job item still shows progress",
                ),
            ] {
                if ui
                    .selectable_value(&mut self.strip, v, n)
                    .on_hover_text(why)
                    .clicked()
                {
                    self.strip_picked = true;
                }
            }
        });
        ui.weak("Density and theme: the app's Settings and its theme switch. Readouts: right-click the bar.");
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Start a job").clicked() {
                let n = self.running.len() + 1;
                self.running
                    .push((self.jobs.start(format!("Spectrogram L{n}")), 0.0));
            }
            if ui.button("Start an uncancellable job").clicked() {
                let job = self
                    .jobs
                    .start("Save")
                    .uncancellable("saving cannot be interrupted safely");
                self.running.push((job, 0.0));
            }
            if ui.button("Error").clicked() {
                self.messages.push(
                    Message::new(Tone::Crit, "CRC error on can0 at 0.4528 s")
                        .action("Go to item", "goto.error"),
                );
            }
            if ui.button("Warning").clicked() {
                self.messages
                    .push(Message::new(Tone::Warn, "Buffer 80 % full"));
            }
            ui.check(&mut self.paused, "Recording paused");
        });
        if let Some(a) = &self.last_action {
            ui.label(format!("Action from a message: {a}"));
        }
        if !self.running.is_empty() {
            ui.ctx().request_repaint();
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(500));
        }
    }
}
