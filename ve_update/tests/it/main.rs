//! The update bar as a person meets it (CHR-9): headless through egui_kittest, each state also a snapshot.
//!
//! After an intended visual change: `UPDATE_SNAPSHOTS=1 cargo test -p ve_update` and commit the PNGs.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ve_update::{
    CHECK, Channel, DOWNLOAD, Line, PlacementStore, RESTART, Relaunch, Release, Releases, Running,
    SWITCH, Tone, UpdateBar, UpdateState, Updates, View, Watcher,
};

mod badge;
mod crash;
mod progress;

/// The clock every age here is counted to.
const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 3600;
const PROGRAM: &str = "/home/user/.local/bin/demo";

/// An installer as the bar sees it: a view the test sets, the switches asked for.
struct Fake {
    view: RefCell<Arc<View>>,
    switched: RefCell<Vec<String>>,
    program: Result<PathBuf, String>,
    checks: Cell<u32>,
    downloads: Cell<u32>,
    pauses: Cell<u32>,
    follows: Cell<u32>,
}

impl Releases for Fake {
    fn view(&self) -> Arc<View> {
        self.view.borrow().clone()
    }

    fn switch(&self, id: &str) {
        self.switched.borrow_mut().push(id.to_owned());
    }

    fn program(&self) -> Result<PathBuf, String> {
        self.program.clone()
    }

    fn check(&self) {
        self.checks.set(self.checks.get() + 1);
    }

    fn download(&self) {
        self.downloads.set(self.downloads.get() + 1);
    }

    fn pause(&self) {
        self.pauses.set(self.pauses.get() + 1);
    }

    fn follow(&self) {
        self.follows.set(self.follows.get() + 1);
    }
}

fn release(id: &str, version: &str, age_h: i64) -> Release {
    Release {
        id: id.to_owned(),
        version: version.to_owned(),
        commit: None,
        build: Some(format!("{id}9a1c0e5b7d2f")),
        installed_unix: Some(NOW - age_h * HOUR),
        note: Some("proved itself here".to_owned()),
        tone: Tone::Good,
        switch: Ok(()),
    }
}

/// Three kept releases: `c` newest, `b` running, `a` failed its check.
fn kept() -> Vec<Release> {
    let mut a = release("a", "0.4.0", 72);
    a.note = Some("failed its check: exit 1".to_owned());
    a.tone = Tone::Bad;
    a.switch = Err(
        "Marked bad: only `binkeep rollback demo --to a --allow-bad` at a terminal goes there."
            .to_owned(),
    );
    let mut c = release("c", "0.4.2", 2);
    c.commit = Some("a1b2c3d".to_owned());
    c.note = None;
    c.tone = Tone::Neutral;
    vec![c, release("b", "0.4.1", 26), a]
}

fn view(running: &str, installed: &str) -> View {
    View {
        running: Running::Release(running.to_owned()),
        installed: Some(installed.to_owned()),
        releases: kept(),
        working: None,
        problem: None,
        updates: None,
    }
}

fn fake(v: View) -> Rc<Fake> {
    Rc::new(Fake {
        view: RefCell::new(Arc::new(v)),
        switched: RefCell::new(Vec::new()),
        program: Ok(PathBuf::from(PROGRAM)),
        checks: Cell::new(0),
        downloads: Cell::new(0),
        pauses: Cell::new(0),
        follows: Cell::new(0),
    })
}

/// The bar in a window of `size`, light themed, with an optional busy reason.
fn harness(
    f: &Rc<Fake>,
    relaunch: &Relaunch,
    busy: Option<&'static str>,
    size: egui::Vec2,
) -> Harness<'static> {
    let (f, relaunch) = (f.clone(), relaunch.clone());
    let set_up = Cell::new(false);
    let mut h = Harness::builder()
        .with_size(size)
        .with_theme(Theme::Light)
        .build_ui(move |ui| {
            if !set_up.replace(true) {
                ve_theme::setup(ui.ctx());
            }
            let bg = ve_theme::Tokens::of(ui.ctx(), Theme::Light).colors.bg;
            ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
            UpdateBar::new(&*f, &relaunch)
                .busy(busy)
                .now_unix(NOW)
                .show(ui);
        });
    h.run();
    h
}

const BAR: egui::Vec2 = egui::vec2(560.0, 40.0);

#[test]
fn the_running_release_shows_its_version_and_no_restart() {
    let f = fake(view("c", "c"));
    let relaunch = Relaunch::new();
    let mut h = harness(&f, &relaunch, None, BAR);
    h.get_by_label("0.4.2 (a1b2c3d)");
    assert!(h.query_by_label(RESTART).is_none());
    assert!(h.query_by_label_contains("New version installed").is_none());
    h.snapshot("update_bar_current");
}

#[test]
fn a_newer_install_offers_restart_into_the_installed_program() {
    let f = fake(view("b", "c"));
    let relaunch = Relaunch::new();
    let mut h = harness(&f, &relaunch, None, BAR);
    h.get_by_label("New version installed: 0.4.2 (a1b2c3d), 2 h ago");
    h.snapshot("update_bar_newer");
    h.get_by_label(RESTART).click();
    h.run();
    let planned = relaunch.planned().expect("Restart planned a relaunch");
    assert_eq!(planned.program, PathBuf::from(PROGRAM));
    assert_eq!(
        planned.args,
        std::env::args_os().skip(1).collect::<Vec<_>>(),
        "the same arguments"
    );
}

/// The person presses Restart and cancels the close in the app's save ask: the next quit only quits, and Restart
/// works again.
#[test]
fn a_restart_cancelled_in_the_save_ask_does_not_outlive_it() {
    let dir = std::env::temp_dir().join(format!("ve_update-cancel-{}", std::process::id()));
    let store = PlacementStore::in_dir(&dir);
    let f = fake(view("b", "c"));
    let relaunch = Relaunch::watched(Watcher {
        pid: 4_000_002,
        code: 75,
    });
    let mut h = harness(&f, &relaunch, None, BAR);
    h.get_by_label(RESTART).click();
    h.run();
    let cancelled = relaunch.cancel().expect("Restart planned a relaunch");
    assert_eq!(cancelled.program, PathBuf::from(PROGRAM));
    assert_eq!(
        relaunch.finish(&store).expect("nothing planned"),
        std::process::ExitCode::SUCCESS,
        "a normal quit after the cancel"
    );
    h.get_by_label(RESTART).click();
    h.run();
    assert_eq!(
        relaunch.finish(&store).expect("finished"),
        std::process::ExitCode::from(75),
        "a second Restart restarts"
    );
    std::fs::remove_dir_all(&dir).expect("cleaned up");
}

/// Whether the node labelled `label` lies whole inside `h`'s window of `size`.
fn in_view(h: &Harness<'_>, label: &str, size: egui::Vec2) -> bool {
    egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(h.get_by_label(label).rect())
}

const BUSY: &str = "A card waits for your answer: it comes back after the restart.";

#[test]
fn restart_while_busy_asks_first_in_one_row_and_keep_running_keeps_it() {
    let f = fake(view("b", "c"));
    let relaunch = Relaunch::new();
    // as high as a status bar: the question and its answers share the row
    let mut h = harness(&f, &relaunch, Some(BUSY), BAR);
    h.get_by_label(RESTART).click();
    h.run();
    h.get_by_label(&format!("{BUSY} Restart anyway?"));
    assert!(
        relaunch.planned().is_none(),
        "nothing restarts before the answer"
    );
    assert!(in_view(&h, "Keep running", BAR) && in_view(&h, "Restart anyway", BAR));
    h.snapshot("update_bar_confirm");
    h.get_by_label("Keep running").click();
    h.run();
    assert!(relaunch.planned().is_none());
    assert!(
        h.query_by_label_contains("Restart anyway?").is_none(),
        "the question clears after Keep running"
    );
    h.get_by_label(RESTART).click();
    h.run();
    h.get_by_label("Restart anyway").click();
    h.run();
    assert!(
        relaunch.planned().is_some(),
        "restarted on the second answer"
    );
    assert!(
        h.query_by_label_contains("Restart anyway?").is_none(),
        "the question clears after Restart anyway"
    );
}

#[test]
fn a_narrow_bar_cuts_the_question_and_keeps_its_answers() {
    let f = fake(view("b", "c"));
    let relaunch = Relaunch::new();
    // Restart wraps to a second row here; the question then takes one row, the first
    let mut h = harness(&f, &relaunch, Some(BUSY), vec2(360.0, 72.0));
    h.get_by_label(RESTART).click();
    h.run();
    h.get_by_label(&format!("{BUSY} Restart anyway?"));
    let row = vec2(360.0, 40.0);
    assert!(in_view(&h, "Keep running", row) && in_view(&h, "Restart anyway", row));
    h.snapshot("update_bar_confirm_narrow");
}

#[test]
fn the_question_clears_once_nothing_is_busy() {
    let f = fake(view("b", "c"));
    let relaunch = Relaunch::new();
    let busy = Rc::new(Cell::new(Some(BUSY)));
    let (bar, plan, why) = (f.clone(), relaunch.clone(), busy.clone());
    let mut h = Harness::builder().with_size(BAR).build_ui(move |ui| {
        UpdateBar::new(&*bar, &plan)
            .busy(why.get())
            .now_unix(NOW)
            .show(ui);
    });
    h.run();
    h.get_by_label(RESTART).click();
    h.run();
    h.get_by_label_contains("Restart anyway?");
    busy.set(None);
    h.run();
    assert!(h.query_by_label_contains("Restart anyway?").is_none());
    h.get_by_label(RESTART).click();
    h.run();
    assert!(
        relaunch.planned().is_some(),
        "Restart restarts at once once nothing is busy"
    );
}

#[test]
fn restart_says_why_it_is_disabled() {
    let mut f = fake(view("b", "c"));
    Rc::get_mut(&mut f).expect("one owner").program =
        Err("the stable name ~/.local/bin/demo is gone".to_owned());
    let relaunch = Relaunch::new();
    let mut h = harness(&f, &relaunch, None, BAR);
    assert!(h.get_by_label(RESTART).accesskit_node().is_disabled());
    *f.view.borrow_mut() = Arc::new(View {
        working: Some("switching to 0.4.1".to_owned()),
        ..view("b", "c")
    });
    // the spinner repaints every frame
    h.run_steps(2);
    let restart = h.get_by_label(RESTART);
    assert!(restart.accesskit_node().is_disabled());
    h.get_by_label("switching to 0.4.1");
}

#[test]
fn the_menu_lists_every_kept_release_and_switches() {
    let f = fake(view("b", "c"));
    let relaunch = Relaunch::new();
    let mut h = harness(&f, &relaunch, None, vec2(560.0, 360.0));
    h.get_by_label("0.4.1 (build b9a1c0e5)").click();
    h.run();
    h.snapshot("update_bar_menu");
    let switches: Vec<bool> = h
        .get_all_by_label(SWITCH)
        .map(|n| n.accesskit_node().is_disabled())
        .collect();
    // c is installed, b runs and is not installed, a is marked bad
    assert_eq!(switches, [true, false, true]);
    h.get_by_label("failed its check: exit 1");
    let to_b = h.get_all_by_label(SWITCH).nth(1).expect("b's switch");
    to_b.click();
    h.run();
    assert_eq!(*f.switched.borrow(), ["b"]);
}

#[test]
fn a_problem_shows_beside_the_version() {
    let f = fake(View {
        problem: Some("not switched: the history of the releases is damaged".to_owned()),
        ..view("c", "c")
    });
    let relaunch = Relaunch::new();
    let h = harness(&f, &relaunch, None, BAR);
    h.get_by_label("not switched: the history of the releases is damaged");
}

/// The running release `c` with an update check in `state`, last checked `checked_s` seconds ago.
fn checking(state: UpdateState, checked_s: i64) -> View {
    View {
        updates: Some(Updates {
            channel: Channel::Stable,
            state,
            last_checked_unix: Some(NOW - checked_s),
            newest_seen: Some("0.4.2".to_owned()),
            newest: None,
            held: None,
            check: Ok(()),
            about: "Checks the stable channel once a day; sends one request and nothing else."
                .to_owned(),
        }),
        ..view("c", "c")
    }
}

#[test]
fn a_check_a_person_asked_for_shows_while_it_runs_and_its_answer_briefly() {
    let f = fake(checking(UpdateState::Checking { manual: false }, 2 * HOUR));
    let relaunch = Relaunch::new();
    let mut h = harness(&f, &relaunch, None, BAR);
    assert!(
        h.query_by_label("Checking for updates").is_none(),
        "a check of its own is quiet"
    );
    *f.view.borrow_mut() = Arc::new(checking(UpdateState::Checking { manual: true }, 2 * HOUR));
    h.run_steps(2);
    h.get_by_label("Checking for updates");
    *f.view.borrow_mut() = Arc::new(checking(UpdateState::UpToDate { manual: true }, 3));
    h.run_steps(2);
    h.get_by_label("Up to date");
    *f.view.borrow_mut() = Arc::new(checking(UpdateState::UpToDate { manual: true }, 60));
    h.run_steps(2);
    assert!(
        h.query_by_label("Up to date").is_none(),
        "gone after a few seconds"
    );
}

#[test]
fn an_available_release_downloads_on_click() {
    let f = fake(checking(
        UpdateState::Available {
            version: "0.4.3".to_owned(),
            size: 31 << 20,
        },
        60,
    ));
    let relaunch = Relaunch::new();
    let mut h = harness(&f, &relaunch, None, BAR);
    h.get_by_label("New version 0.4.3 available");
    h.snapshot("update_bar_available");
    h.get_by_label(DOWNLOAD).click();
    h.run();
    assert_eq!(f.downloads.get(), 1);
}

#[test]
fn a_download_shows_its_progress_then_the_check() {
    let f = fake(checking(
        UpdateState::Downloading {
            version: "0.4.3".to_owned(),
            done: 12 << 20,
            total: 31 << 20,
            line: Line::Moving {
                bytes_per_s: 25 << 10,
                left_s: 780,
            },
        },
        60,
    ));
    let relaunch = Relaunch::new();
    let mut h = harness(&f, &relaunch, None, egui::vec2(BAR.x, 72.0));
    h.get_by_label("Downloading 0.4.3");
    h.get_by_label("38 % · 25 KiB/s · about 15 min left");
    h.snapshot("update_bar_downloading");
    *f.view.borrow_mut() = Arc::new(checking(
        UpdateState::Verifying {
            version: "0.4.3".to_owned(),
        },
        60,
    ));
    h.run_steps(2);
    h.get_by_label("Verifying 0.4.3");
}

#[test]
fn a_failed_update_says_why() {
    let f = fake(checking(
        UpdateState::Failed {
            reason: "the manifest's signature is not valid".to_owned(),
        },
        60,
    ));
    let relaunch = Relaunch::new();
    let mut h = harness(&f, &relaunch, None, BAR);
    h.get_by_label("Update failed: the manifest's signature is not valid");
    h.snapshot("update_bar_failed");
}

#[test]
fn the_menu_checks_for_updates_and_says_when_it_last_did() {
    let f = fake(checking(UpdateState::Idle, 2 * HOUR));
    let relaunch = Relaunch::new();
    let mut h = harness(&f, &relaunch, None, vec2(560.0, 420.0));
    h.get_by_label("0.4.2 (a1b2c3d)").click();
    h.run();
    h.get_by_label("Last checked 2 h ago, newest seen 0.4.2");
    h.get_by_label("Checks the stable channel once a day; sends one request and nothing else.");
    h.snapshot("update_bar_menu_check");
    h.get_by_label(CHECK).click();
    h.run();
    assert_eq!(f.checks.get(), 1);

    // while a download runs, and with updates off, the check is disabled and says why
    *f.view.borrow_mut() = Arc::new(checking(
        UpdateState::Downloading {
            version: "0.4.3".to_owned(),
            done: 0,
            total: 1,
            line: Line::Starting,
        },
        60,
    ));
    h.run_steps(2);
    h.get_by_label("0.4.2 (a1b2c3d)").click();
    h.run_steps(2);
    assert!(h.get_by_label(CHECK).accesskit_node().is_disabled());
    let mut off = checking(UpdateState::Idle, 60);
    if let Some(u) = off.updates.as_mut() {
        u.check = Err("Updates are off: turn them on in Settings, Updates.".to_owned());
    }
    *f.view.borrow_mut() = Arc::new(off);
    h.run_steps(2);
    assert!(h.get_by_label(CHECK).accesskit_node().is_disabled());
}
