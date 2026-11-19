//! Gallery page for the bottom bar (CHR-5): the bar at the bottom of a window with the settings that shape it
//! in a side panel (strip, density, theme, readouts), buttons that start jobs and push messages, and a
//! window you can narrow to watch the collapse ladder.
//!
//! Run: `cargo run -p ve_dash --example bottom_bar`

use eframe::egui;
use ve_dash::{BarSettings, BottomBar, Item, Jobs, Message, Messages, ProgressStrip};
use ve_theme::{Chrome, Density, Tokens, Tone, UiExt as _};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 420.0])
            .with_title("ve_dash bottom bar"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "ve_dash bottom bar",
        options,
        Box::new(|cc| {
            ve_theme::setup(&cc.egui_ctx);
            Ok(Box::<Gallery>::default())
        }),
    )
}

#[derive(Default)]
struct Gallery {
    settings: BarSettings,
    density: Density,
    jobs: Jobs,
    messages: Messages,
    running: Vec<(ve_dash::Job, f32)>,
    paused: bool,
    last_action: Option<String>,
}

impl Gallery {
    /// Density (S3) and the light style (S29) are tokens: set them for both themes.
    fn apply_tokens(&self, ctx: &egui::Context) {
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let mut t = Tokens::for_theme(theme);
            t.chrome = Chrome::for_density(self.density);
            t.apply(ctx, theme);
        }
    }
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let dt = ui.input(|i| i.stable_dt);
        // Jobs advance by themselves; a cancelled one stops.
        self.running.retain_mut(|(job, f)| {
            *f += dt * 0.08;
            job.set(*f);
            *f < 1.0 && !job.cancelled()
        });
        let time = ui.input(|i| i.time);
        let frame_ms = format!("{:.1} ms", 4.0 + 2.0 * (time * 1.7).sin().abs());
        let mut actions = Vec::new();
        egui::Panel::bottom("bar")
            .frame(egui::Frame::NONE)
            .show_separator_line(false)
            .show(ui, |ui| {
                let mut bar = BottomBar::new(&mut self.settings, &self.jobs, &self.messages)
                    .left(Item::link(Tone::Good, "dev0 · USB · 12 Mbit/s"))
                    .left(if self.paused {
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
                    })
                    .right(Item::readout("cursor", "", "0.452 800 s", 12).hover("Cursor time"))
                    .right(
                        Item::readout("selection", "Δ", "23.5 ms · 41", 12)
                            .hover("Selection length and count"),
                    )
                    .right(Item::readout("memory", "", "412 MB", 7).hover("Memory in use"))
                    .right(Item::readout("frame", "frame", frame_ms, 7).hover("Frame time"));
                if time as u32 % 4 == 3 {
                    bar = bar.right(Item::text("tick"));
                }
                let out = bar.show(ui);
                if let Some(a) = out.action {
                    actions.push(a);
                }
            });
        if let Some(a) = actions.pop() {
            self.last_action = Some(a);
        }
        egui::CentralPanel::default().show(ui, |ui| {
            ui.section_header(
                "Settings",
                "What shapes the bar; right-click the bar for the same",
            );
            ui.horizontal(|ui| {
                ui.label("Progress strip");
                for (v, n) in [
                    (ProgressStrip::Vernier, "Vernier"),
                    (ProgressStrip::Plain, "Plain line"),
                    (ProgressStrip::Off, "Off"),
                ] {
                    ui.selectable_value(&mut self.settings.strip, v, n);
                }
            });
            let density = self.density;
            ui.horizontal(|ui| {
                ui.label("Density");
                ui.selectable_value(&mut self.density, Density::Comfortable, "Comfortable");
                ui.selectable_value(&mut self.density, Density::Compact, "Compact");
            });
            ui.horizontal(|ui| {
                let mut dark = ui.visuals().dark_mode;
                ui.label("Theme");
                let before = dark;
                ui.selectable_value(&mut dark, true, "Dark");
                ui.selectable_value(&mut dark, false, "Light");
                if dark != before {
                    ui.ctx().set_theme(if dark {
                        egui::Theme::Dark
                    } else {
                        egui::Theme::Light
                    });
                }
            });
            if density != self.density || ui.input(|i| i.time) < 0.2 {
                self.apply_tokens(ui.ctx());
            }
            ui.label("Readouts: right-click the bar.");
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Start a job").clicked() {
                    let n = self.running.len() + 1;
                    self.running
                        .push((self.jobs.start(format!("Spectrogram L{n}")), 0.0));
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
                ui.checkbox(&mut self.paused, "Recording paused");
            });
            if let Some(a) = &self.last_action {
                ui.label(format!("Action from a message: {a}"));
            }
        });
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
}
