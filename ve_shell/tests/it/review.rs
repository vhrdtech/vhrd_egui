//! A single-view review app on the shell, as an eframe-free crate keeps it: its own state, both side panels, an
//! item in the top bar, controls on the bottom bar, a split between two views, its own actions, its broadcasts
//! as a group of the command palette.

use egui::Ui;
use ve_basics::BuildInfo;
use ve_basics::actions::Action;
use ve_basics::perf::{ManualClock, Recorder, RingRecorder, Settings};
use ve_dash::Item;
use ve_os::resume::{FakeProbe, Prefetcher};
use ve_shell::{PaletteItem, ResumeGuard, ResumeSettings, Shell, ShellOptions, Slots};
use ve_theme::UiExt as _;
use ve_theme::settings::Setting;
use ve_theme::split::Split;

/// The loads, 10 % to 100 % in steps of 10.
pub const LOADS: [&str; 10] = [
    "10 %", "20 %", "30 %", "40 %", "50 %", "60 %", "70 %", "80 %", "90 %", "100 %",
];

/// The broadcasts, in the left panel and the palette's group.
pub const BROADCASTS: [&str; 2] = ["bench-18nov2026", "stream-01dec2026"];
/// The palette's group of broadcasts.
pub const BROADCASTS_GROUP: &str = "Broadcasts";

/// Play or pause from the cursor.
pub const PLAY: &str = "transport.play";
/// Keep the playhead in view.
pub const FOLLOW: &str = "transport.follow";

/// The app's own actions: they join the shell's menus.
fn actions() -> [Action; 2] {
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

/// The app's options, made the same on every machine and run: a fixed build, the brand colours whatever the
/// desktop theme, no window controls whatever the desktop, the frame readout on a clock that does not move, no
/// faults or swap and a prefetch that never ends.
pub fn options() -> ShellOptions {
    options_with(&ManualClock::new(), &FakeProbe::new(), Prefetcher::fake().0)
}

/// [`options`] with the recorder on `clock` and the return's facts from `probe` and `prefetcher` (CHR-32).
pub fn options_with(
    clock: &ManualClock,
    probe: &FakeProbe,
    prefetcher: Prefetcher,
) -> ShellOptions {
    let build = BuildInfo {
        name: "review",
        version: "1.2.3",
        git_sha: "abc1234",
        build_time: "8 Oct 2026 12:00",
        debug: false,
        commit_unix: None,
    };
    let rec = RingRecorder::with_clock(Settings::default(), clock.clone()).expect("valid settings");
    let resume = ResumeSettings {
        hyprland: false,
        pressure: None,
        ..ResumeSettings::default()
    };
    let guard = ResumeGuard::new(resume)
        .with_probe(Box::new(probe.clone()))
        .with_prefetcher(prefetcher);
    ShellOptions::new("Review", build)
        .description("A single-view app on the vhrd_egui shell, without eframe.")
        .actions(actions())
        .slot_panels(true, true)
        .desktop_theme(None)
        .desktop(ve_theme::topbar::Desktop::Tiling)
        .session(ve_native::Session::Other)
        .recorder(Recorder::new(rec))
        .resume(resume)
        .resume_guard(guard)
}

/// The app around the shell: its own state, filled into the shell each frame.
pub struct Review {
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
    /// Drawing the Frames view moves this clock on so long: a part that costs time (CHR-32).
    pub frames_cost: Option<(ManualClock, std::time::Duration)>,
    /// The app's own setting on the shell's Input page: the wheel zooms and Ctrl+wheel scrolls.
    pub swap_wheel: bool,
    /// The app's own setting on a page of its own: seconds the playhead runs ahead of the view.
    pub lead: u32,
}

/// The app's page in the Settings window.
pub const REVIEW_PAGE: &str = "review";

impl Review {
    pub fn new(shell: Shell) -> Self {
        Self {
            shell,
            open: None,
            playing: false,
            follow: true,
            connected: true,
            load: 4,
            log: Vec::new(),
            frames_cost: None,
            swap_wheel: false,
            lead: 2,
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
        let (swap_wheel, lead) = (&mut self.swap_wheel, &mut self.lead);
        let cost = self.frames_cost.clone();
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
                })
                .bottom_right(load)
                .settings(|s| {
                    s.category("input", "Input", "", |s| {
                        s.section("Wheel", |s| {
                            s.value(
                                Setting::new("review.swap_wheel", "Wheel zooms").description(
                                    "The wheel zooms the timeline, Ctrl+wheel scrolls it",
                                ),
                                swap_wheel,
                                &false,
                                |ui, v| ui.check(v, ""),
                            );
                        });
                    });
                    s.category(
                        REVIEW_PAGE,
                        "Review",
                        "The review window's own settings",
                        |s| {
                            s.section("Playhead", |s| {
                                s.value(
                                    Setting::new("review.lead", "Lead")
                                        .description("Seconds the playhead runs ahead of the view"),
                                    lead,
                                    &2,
                                    |ui, v| ui.add(egui::DragValue::new(v)),
                                );
                            });
                        },
                    );
                })
                .palette_group(
                    BROADCASTS_GROUP,
                    '@',
                    BROADCASTS.map(|b| PaletteItem::new(b, b).detail("recording")),
                )
                .left("Broadcasts", |ui| {
                    for (i, name) in BROADCASTS.iter().enumerate() {
                        if ui.selectable_label(*open == Some(i), *name).clicked() {
                            *open = Some(i);
                        }
                    }
                })
                .right("Decision", |ui| {
                    ui.label("Candidates and the decision bar go here.");
                })
                .centre_split(
                    "review",
                    Split::vertical("review")
                        .names("Frames", "Timeline")
                        .default_ratio(0.6),
                    move |ui| {
                        if let Some((clock, took)) = cost {
                            clock.advance(took);
                        }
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
        if let Some(pick) = &out.palette_picked {
            self.open = BROADCASTS.iter().position(|b| *b == pick.id);
            log.push(format!("palette {} {}", pick.group, pick.id));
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
