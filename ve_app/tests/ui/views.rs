//! The app's views (WID-12) and the default layout (WID-13): views drawn from an app state the shell never
//! holds, laid out in splits, one tab each, closed and opened again with their state, saved and restored
//! through a store of the test's own ([`Shell::with_load`]).

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::time::Duration;
use ve_app::ve_shell::{Load, MemoryStorage};

use std::collections::BTreeMap;

use ve_app::prelude::Owner;
use ve_app::{Layout, Shell, ShellOptions, Slots, ViewInfo, Views};
use ve_basics::perf::{ManualClock, Recorder, RingRecorder, Settings};
use ve_widget::FrameSpec;
use ve_widget::context::Context;
use ve_widget::ve_frame::{Status, TitleIcon};

use crate::{click, fixed, hover};

const VIEWS: &[ViewInfo] = &[
    ViewInfo {
        key: "alpha",
        title: "Alpha",
        about: "The first view",
        group_path: "",
    },
    ViewInfo {
        key: "beta",
        title: "Beta",
        about: "The second view",
        group_path: "",
    },
    ViewInfo {
        key: "gamma",
        title: "Gamma",
        about: "The third view, with a count",
        group_path: "",
    },
];

/// Alpha and Beta side by side, Gamma across the whole width under them.
pub(crate) fn options() -> ShellOptions {
    fixed(
        ShellOptions::new("Views", ve_basics::build_info!())
            .views(VIEWS)
            .default_layout(|| {
                Layout::Vertical(vec![
                    (
                        2.0,
                        Layout::Horizontal(vec![
                            (1.0, Layout::View("alpha")),
                            (2.0, Layout::View("beta")),
                        ]),
                    ),
                    (1.0, Layout::View("gamma")),
                ])
            }),
    )
}

/// The app's state: not `Send` (an `Rc`), as a UI-thread state is.
#[derive(Default)]
pub(crate) struct Board {
    count: std::rc::Rc<std::cell::Cell<u32>>,
    /// Drawing a view moves this clock on so long (CHR-32).
    cost: Option<(ManualClock, Duration)>,
    /// The owner of each view (CHR-64), by key.
    pub(crate) owners: BTreeMap<&'static str, Owner>,
    /// The LED of each view, by key.
    pub(crate) leds: BTreeMap<&'static str, (Status, String)>,
    /// The icon of each view, by key.
    pub(crate) icons: BTreeMap<&'static str, TitleIcon>,
}

impl Views for Board {
    fn ui(&mut self, key: &str, ui: &mut egui::Ui) {
        if let Some((clock, took)) = &self.cost {
            clock.advance(*took);
        }
        match key {
            "alpha" => ui.label("Alpha body"),
            "beta" => ui.label("Beta body"),
            _ => {
                ui.label(format!("Gamma count {}", self.count.get()));
                if ui.button("Count").clicked() {
                    self.count.set(self.count.get() + 1);
                }
                ui.label("")
            }
        };
    }

    fn owner(&self, key: &str) -> Option<Owner> {
        self.owners.get(key).cloned()
    }

    fn frame_spec(&self, key: &str) -> FrameSpec {
        FrameSpec {
            led: self.leds.get(key).cloned(),
            icon: self.icons.get(key).cloned(),
            ..FrameSpec::default()
        }
    }
}

pub(crate) struct Host {
    pub(crate) shell: Option<Shell>,
    pub(crate) board: Board,
    load: Option<MemoryStorage>,
}

impl Host {
    pub(crate) fn shell(&self) -> &Shell {
        self.shell.as_ref().expect("built in the first frame")
    }
}

fn harness(load: Option<MemoryStorage>) -> Harness<'static, Host> {
    harness_with(options(), Board::default(), load)
}

pub(crate) fn harness_with(
    options: ShellOptions,
    board: Board,
    load: Option<MemoryStorage>,
) -> Harness<'static, Host> {
    let mut options = Some(options);
    let host = Host {
        shell: None,
        board,
        load,
    };
    let mut h = Harness::builder()
        .with_size(vec2(1100.0, 600.0))
        .build_ui_state(
            move |ui, host: &mut Host| {
                let shell = host.shell.get_or_insert_with(|| {
                    let load = host.load.as_ref().map(|l| l as &dyn Load);
                    let options = options.take().expect("the shell is made once");
                    Shell::with_load(ui.ctx(), load, Context::new(Box::new(())), options)
                });
                shell.show_views(ui, Slots::new(), &mut host.board);
            },
            host,
        );
    h.run();
    h
}

fn centre(h: &Harness<'_, Host>, label: &str) -> egui::Pos2 {
    h.get_by_label(label).rect().center()
}

/// Open the ☰ menu of the lowest frame (Gamma's) and pick `entry`.
pub(crate) fn lowest_menu(h: &mut Harness<'_, Host>, entry: &str) {
    let menu = h
        .query_all_by_label("☰")
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("a frame menu");
    // A tab may have a button of the same name; the entry is the one that comes with the menu.
    let before: Vec<_> = h.query_all_by_label(entry).map(|n| n.rect()).collect();
    menu.click();
    h.run();
    h.query_all_by_label(entry)
        .find(|n| !before.contains(&n.rect()))
        .unwrap_or_else(|| panic!("no entry {entry}"))
        .click();
    h.run();
}

#[test]
fn the_default_layout_puts_each_view_in_its_split() {
    let h = harness(None);
    let (alpha, beta, gamma) = (
        centre(&h, "Alpha body"),
        centre(&h, "Beta body"),
        centre(&h, "Gamma count 0"),
    );
    assert!(beta.x > alpha.x, "Beta right of Alpha");
    assert!(gamma.y > alpha.y && gamma.y > beta.y, "Gamma under both");
    for title in ["Alpha", "Beta", "Gamma"] {
        h.get_by_label(title);
    }
}

#[test]
fn a_closed_view_opens_again_as_it_was_and_only_once() {
    let mut h = harness(None);
    h.get_by_label("Count").click();
    h.run();
    h.get_by_label("Gamma count 1");

    lowest_menu(&mut h, "Close");
    assert!(!h.state().shell().is_view_open("gamma"), "closed");
    assert!(h.query_by_label("Gamma count 1").is_none(), "not drawn");

    click(&mut h, "View");
    hover(&mut h, "Open widget");
    click(&mut h, "Gamma");
    assert!(h.state().shell().is_view_open("gamma"), "open again");
    h.get_by_label("Gamma count 1");

    click(&mut h, "View");
    hover(&mut h, "Open widget");
    click(&mut h, "Gamma");
    let gammas = h
        .state()
        .shell()
        .widgets()
        .filter(|w| w.app_view() == Some("gamma"))
        .count();
    assert_eq!(gammas, 1, "opening an open view brings it forward");
}

#[test]
fn the_layout_is_saved_and_restored_through_a_store() {
    let mut h = harness(None);
    lowest_menu(&mut h, "Close");
    let mut store = MemoryStorage::new();
    h.state_mut()
        .shell
        .as_mut()
        .expect("built")
        .save(&mut store);

    let h = harness(Some(store));
    let shell = h.state().shell();
    assert!(
        shell.is_view_open("alpha") && shell.is_view_open("beta"),
        "kept"
    );
    assert!(
        !shell.is_view_open("gamma"),
        "still closed after the restart"
    );
}

/// CHR-32: the first frame of a return from minimized, views that take 100 ms each under a 150 ms budget: Alpha
/// and Beta drawn, Gamma's frame kept with "Coming back…" in it; the next frame draws Gamma.
#[test]
fn a_returning_app_draws_its_views_part_by_part() {
    let clock = ManualClock::new();
    let rec = RingRecorder::with_clock(Settings::default(), clock.clone()).expect("valid settings");
    let mut options = options().recorder(Recorder::new(rec));
    options.shell.resume.frame_budget = Some(Duration::from_millis(150));
    let board = Board {
        cost: Some((clock, Duration::from_millis(100))),
        ..Board::default()
    };
    let mut h = harness_with(options, board, None);
    let minimize = |h: &mut Harness<'_, Host>, minimized: bool| {
        h.input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .minimized = Some(minimized);
    };
    minimize(&mut h, true);
    h.run();
    assert!(
        h.query_by_label("Alpha body").is_none(),
        "hidden: the chrome alone"
    );
    minimize(&mut h, false);
    h.step();
    h.get_by_label("Alpha body");
    h.get_by_label("Beta body");
    assert!(h.query_by_label("Gamma count 0").is_none(), "Gamma waits");
    h.get_by_label(ve_app::ve_shell::resume::COMING_BACK);
    h.get_by_label("Gamma");
    h.snapshot("views_half_warm");

    h.step();
    h.get_by_label("Gamma count 0");
    assert!(
        h.query_by_label(ve_app::ve_shell::resume::COMING_BACK)
            .is_none()
    );
}
