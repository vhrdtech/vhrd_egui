//! A single-view app on the shell: no tiles of widgets, the app's own state, both side panels, its items in the
//! top and bottom bars, a split between two views, its own actions. `cargo run -p ve_app --example slots_demo`

use egui::Ui;
use ve_app::{Shell, ShellOptions, Slots};
use ve_basics::actions::Action;
use ve_dash::Item;
use ve_native::{WindowApp, WindowFrame};
use ve_theme::split::Split;
use ve_widget::context::Context;

/// The demo's loads, 10 % to 100 % in steps of 10.
pub const LOADS: [&str; 10] = [
    "10 %", "20 %", "30 %", "40 %", "50 %", "60 %", "70 %", "80 %", "90 %", "100 %",
];

/// Play or pause from the cursor.
pub const PLAY: &str = "transport.play";
/// Keep the playhead in view.
pub const FOLLOW: &str = "transport.follow";

/// The demo's own actions: they join the shell's menus.
pub fn actions() -> [Action; 2] {
    [
        Action::new(PLAY, "Play")
            .group("Transport")
            .keys(&["K"])
            .help("Play or pause from the cursor"),
        Action::new(FOLLOW, "Follow playhead")
            .group("Transport")
            .toggle()
            .help("Keep the playhead in view"),
    ]
}

/// The demo's options; `tests/ui.rs` builds the same shell.
pub fn options() -> ShellOptions {
    ShellOptions::new("Review demo", ve_basics::build_info!())
        .description("A single-view app on the vhrd_egui shell.")
        .actions(actions())
        .slot_panels(true, true)
}

/// The app around the shell: its own state, filled into the shell each frame.
pub struct Demo {
    pub shell: Shell,
    /// A broadcast is open: transport works.
    pub open: Option<usize>,
    pub playing: bool,
    pub follow: bool,
    /// The service is connected: the load can be set.
    pub connected: bool,
    pub load: usize,
    /// What the app's actions and items did, newest last.
    pub log: Vec<String>,
}

impl Demo {
    pub fn new(shell: Shell) -> Self {
        Self {
            shell,
            open: None,
            playing: false,
            follow: true,
            connected: true,
            load: 4,
            log: Vec::new(),
        }
    }

    /// One frame: the shell with the app's parts, then what came back.
    pub fn frame(&mut self, ui: &mut Ui) {
        let actions = self.shell.actions_mut();
        actions.set_checked(FOLLOW, self.follow);
        actions.set_enabled(
            PLAY,
            match self.open {
                Some(_) => Ok(()),
                None => Err("Nothing to play: open a broadcast first".into()),
            },
        );
        let mut play = Item::button("play", if self.playing { "Pause" } else { "Play" })
            .hover("Play or pause from the cursor (K)");
        if self.open.is_none() {
            play = play.disabled_because("Nothing to play: open a broadcast first");
        }
        let mut load =
            Item::choice("load", "Load", LOADS, self.load).hover("How hard the service works");
        if !self.connected {
            load = load.disabled_because("The service is not connected: start it first");
        }
        let (open, log) = (&mut self.open, &mut self.log);
        let mut imported = false;
        let out = self.shell.show(
            ui,
            Slots::new()
                .top_right("Import", 72.0, |ui| {
                    if ui
                        .button("Import…")
                        .on_hover_text("Import a recording")
                        .clicked()
                    {
                        imported = true;
                    }
                })
                .bottom_left(play)
                .bottom_left(
                    Item::toggle("follow", "Follow", self.follow)
                        .hover("Keep the playhead in view"),
                )
                .bottom_left(Item::popover("units", "3 units"))
                .bottom_content("units", |ui| {
                    ui.label("decoder · running");
                    ui.label("detector · running");
                    ui.label("uploader · idle");
                })
                .bottom_right(load)
                .bottom_right(Item::readout("cursor", "", "00:12:04.250", 12))
                .left("Broadcasts", |ui| {
                    for (i, name) in ["bench-18nov2026", "stream-01dec2026"].iter().enumerate() {
                        if ui.selectable_label(*open == Some(i), *name).clicked() {
                            *open = Some(i);
                        }
                    }
                })
                .right("Review", |ui| {
                    ui.label("Candidates and the decision bar go here.");
                })
                .centre_split(
                    "review",
                    Split::vertical("review")
                        .names("Frames", "Timeline")
                        .default_ratio(0.6),
                    |ui| {
                        ui.centered_and_justified(|ui| ui.weak("Frames"));
                    },
                    |ui| {
                        ui.centered_and_justified(|ui| ui.weak("Timeline"));
                    },
                ),
        );
        if imported {
            log.push("import".to_owned());
        }
        for fired in &out.fired {
            match fired.id {
                PLAY => self.playing ^= true,
                FOLLOW => self.follow ^= true,
                _ => {}
            }
            log.push(fired.id.to_owned());
        }
        match out.bottom.clicked.as_deref() {
            Some("play") => self.playing ^= true,
            Some("follow") => self.follow ^= true,
            _ => {}
        }
        if let Some((id, i)) = &out.bottom.chosen
            && id == "load"
        {
            self.load = *i;
        }
    }
}

/// The shell has a part in each of these: an app forwards them all.
impl WindowApp for Demo {
    fn logic(&mut self, ctx: &egui::Context, window: &mut WindowFrame<'_>) {
        WindowApp::logic(&mut self.shell, ctx, window);
    }

    fn ui(&mut self, ui: &mut Ui, _window: &mut WindowFrame<'_>) {
        self.frame(ui);
    }

    fn raw_input(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        WindowApp::raw_input(&mut self.shell, ctx, input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        WindowApp::save(&mut self.shell, storage);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        WindowApp::clear_color(&self.shell, visuals)
    }

    fn persist_egui_memory(&self) -> bool {
        WindowApp::persist_egui_memory(&self.shell)
    }
}

#[allow(dead_code, reason = "unused when included by the tests")]
fn main() -> eframe::Result {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 720.0])
            .with_min_inner_size([360.0, 240.0]),
        renderer: eframe::Renderer::Wgpu,
        ..ve_native::native_options()
    };
    ve_native::run_windows("ve_app slots demo", native_options, |window| {
        let cx = Context::new(Box::new(()));
        Ok(Box::new(Demo::new(Shell::in_window(window, cx, options()))))
    })
}
