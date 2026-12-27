//! The updates in the top bar's build badge (CHR-60), in the real `TopBar`: the channel after the version, the mark
//! and Restart once a newer release is installed, the check's states beside the badge, Restart's question while
//! busy, the kept releases and the check first in the badge's menu. Each state is a snapshot `update_badge_*`.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use egui::{Theme, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_basics::{BADGE_HOVER, BuildInfo};
use ve_theme::topbar::{Brand, Desktop, TopBar, TopBarSettings};
use ve_update::{
    CHECK, CRASH_NOTE, Channel, CrashNotice, DISMISS, DOWNLOAD, Line, REOPEN, REPORT, RESTART,
    Relaunch, Running, SWITCH, SWITCH_NEWEST, UpdateBadge, UpdateState, View,
};

use super::{BUSY, Fake, HOUR, NOW, PROGRAM, checking, fake, view};

const INFO: BuildInfo = BuildInfo {
    name: "demo",
    version: "0.4.1",
    git_sha: "b9a1c0e",
    build_time: "19 Dec 2026 10:00",
    debug: false,
    commit_unix: None,
};

/// The bar's size: wide enough for the badge's part, high enough for an open menu.
const SIZE: egui::Vec2 = vec2(900.0, 480.0);

/// The top bar with the badge's updates over `f`, dark themed; `busy` is read each frame.
fn harness(
    f: &Rc<Fake>,
    relaunch: &Relaunch,
    busy: &Rc<Cell<Option<&'static str>>>,
) -> Harness<'static> {
    crashed(f, relaunch, busy, None)
}

/// [harness] after a run that ended as `crash` says.
fn crashed(
    f: &Rc<Fake>,
    relaunch: &Relaunch,
    busy: &Rc<Cell<Option<&'static str>>>,
    crash: Option<CrashNotice>,
) -> Harness<'static> {
    let (f, relaunch, busy) = (f.clone(), relaunch.clone(), busy.clone());
    let set_up = Cell::new(false);
    let mut h = Harness::builder()
        .with_size(SIZE)
        .with_theme(Theme::Dark)
        .build_ui(move |ui| {
            if !set_up.replace(true) {
                ve_theme::setup(ui.ctx());
            }
            let bg = ve_theme::Tokens::of(ui.ctx(), Theme::Dark).colors.bg;
            ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
            let brand = Brand::new("Demo", &INFO);
            let extra = UpdateBadge::new(&*f, &relaunch)
                .busy(busy.get())
                .crash(crash.as_ref())
                .now_unix(NOW)
                .extra(ui.ctx());
            TopBar::new(&brand, &TopBarSettings::default())
                .desktop(Desktop::Tiling)
                .badge_extra(extra)
                .show(ui);
        });
    // the part beside the badge takes its width in the frame after it was drawn
    h.run_steps(3);
    h
}

fn quiet() -> Rc<Cell<Option<&'static str>>> {
    Rc::new(Cell::new(None))
}

fn exact() -> SnapshotOptions {
    SnapshotOptions::new().threshold(0.0).max_failed_pixels(0)
}

/// The bar's row alone, for a state's snapshot.
fn row(h: &mut Harness<'_>, name: &str, results: &mut SnapshotResults) {
    h.set_size(vec2(SIZE.x, 40.0));
    h.run_steps(2);
    h.snapshot_options(format!("update_badge_{name}"), &exact());
    results.extend_harness(h);
}

fn with_channel(mut v: View, channel: Channel) -> View {
    if let Some(u) = v.updates.as_mut() {
        u.channel = channel;
    }
    v
}

#[test]
fn the_badge_shows_the_channel_and_nothing_beside_when_current() {
    let mut results = SnapshotResults::new();
    let f = fake(with_channel(
        checking(UpdateState::Idle, 2 * HOUR),
        Channel::Beta,
    ));
    let mut h = harness(&f, &Relaunch::new(), &quiet());
    h.get_by_label(BADGE_HOVER);
    assert!(
        h.query_by_label(RESTART).is_none(),
        "nothing newer, no Restart"
    );
    row(&mut h, "current", &mut results);
}

#[test]
fn the_badge_names_the_nightly_channel() {
    let mut results = SnapshotResults::new();
    let f = fake(with_channel(
        checking(UpdateState::Idle, 2 * HOUR),
        Channel::Nightly,
    ));
    let mut h = harness(&f, &Relaunch::new(), &quiet());
    row(&mut h, "nightly", &mut results);
}

#[test]
fn a_newer_install_marks_the_badge_and_restart_relaunches() {
    let mut results = SnapshotResults::new();
    let f = fake(view("b", "c"));
    let relaunch = Relaunch::new();
    let mut h = harness(&f, &relaunch, &quiet());
    h.get_by_label(BADGE_HOVER).hover();
    h.run();
    h.get_by_label_contains("New version 0.4.2 (a1b2c3d) installed: Restart starts it.");
    h.get_by_label(RESTART).click();
    h.run();
    let planned = relaunch.planned().expect("Restart planned a relaunch");
    assert_eq!(planned.program, PathBuf::from(PROGRAM));
    let mut h = harness(&f, &Relaunch::new(), &quiet());
    row(&mut h, "newer", &mut results);
}

#[test]
fn restart_while_busy_asks_beside_the_badge() {
    let mut results = SnapshotResults::new();
    let f = fake(view("b", "c"));
    let relaunch = Relaunch::new();
    let busy = Rc::new(Cell::new(Some(BUSY)));
    let mut h = harness(&f, &relaunch, &busy);
    h.get_by_label(RESTART).click();
    h.run_steps(3);
    h.get_by_label(&format!("{BUSY} Restart anyway?"));
    assert!(
        relaunch.planned().is_none(),
        "nothing restarts before the answer"
    );
    h.set_size(vec2(SIZE.x, 40.0));
    h.run_steps(2);
    h.snapshot_options("update_badge_confirm", &exact());
    results.extend_harness(&mut h);
    h.get_by_label("Restart anyway").click();
    h.run();
    assert!(relaunch.planned().is_some(), "restarted on the answer");
}

#[test]
fn the_check_shows_beside_the_badge_in_each_state() {
    let mut results = SnapshotResults::new();
    let available = UpdateState::Available {
        version: "0.4.3".to_owned(),
        size: 31 << 20,
    };
    let f = fake(checking(available, 60));
    let mut h = harness(&f, &Relaunch::new(), &quiet());
    h.get_by_label("0.4.3 available");
    h.get_by_label(DOWNLOAD).click();
    h.run();
    assert_eq!(f.downloads.get(), 1);
    row(&mut h, "available", &mut results);

    let downloading = UpdateState::Downloading {
        version: "0.4.3".to_owned(),
        done: 12 << 20,
        total: 31 << 20,
        line: Line::Moving {
            bytes_per_s: 25 << 10,
            left_s: 780,
        },
    };
    let f = fake(checking(downloading, 60));
    let mut h = harness(&f, &Relaunch::new(), &quiet());
    h.get_by_label("Downloading 0.4.3");
    h.get_by_label("38 % · 25 KiB/s · about 15 min left");
    row(&mut h, "downloading", &mut results);

    let failed = UpdateState::Failed {
        reason: "the manifest's signature is not valid".to_owned(),
    };
    let f = fake(checking(failed, 60));
    let mut h = harness(&f, &Relaunch::new(), &quiet());
    h.get_by_label("Update failed").hover();
    h.run();
    h.get_by_label_contains("Update failed: the manifest's signature is not valid.");
    row(&mut h, "failed", &mut results);
}

#[test]
fn a_switch_back_shows_as_taken_beside_the_badge() {
    let mut results = SnapshotResults::new();
    let f = fake(crate::progress::chosen());
    let mut h = harness(&f, &Relaunch::new(), &quiet());
    h.get_by_label("Switched to 0.4.0");
    h.get_by_label(RESTART);
    h.get_by_label("0.4.2 is ready");
    h.get_by_label(SWITCH_NEWEST).click();
    h.run();
    assert_eq!(*f.switched.borrow(), ["c"]);
    row(&mut h, "chosen", &mut results);
}

#[test]
fn the_badge_menu_checks_and_switches_kept_releases() {
    let mut results = SnapshotResults::new();
    let f = fake(View {
        running: Running::Release("b".to_owned()),
        ..checking(UpdateState::Idle, 2 * HOUR)
    });
    let mut h = harness(&f, &Relaunch::new(), &quiet());
    h.get_by_label(BADGE_HOVER).click();
    h.run();
    h.get_by_label("Last checked 2 h ago, newest seen 0.4.2");
    h.snapshot_options("update_badge_menu", &exact());
    results.extend_harness(&mut h);
    h.get_by_label(CHECK).click();
    h.run();
    assert_eq!(f.checks.get(), 1);
    h.get_by_label(BADGE_HOVER).click();
    h.run();
    let switches: Vec<bool> = h
        .get_all_by_label(SWITCH)
        .map(|n| n.accesskit_node().is_disabled())
        .collect();
    // c is installed, b runs and is not installed, a is marked bad
    assert_eq!(switches, [true, false, true]);
    h.get_all_by_label(SWITCH)
        .nth(1)
        .expect("b's switch")
        .click();
    h.run();
    assert_eq!(*f.switched.borrow(), ["b"]);
}

#[test]
fn a_build_that_does_not_update_itself_says_so_in_the_menu() {
    let what = "0.4.1, updated by the distribution's packages";
    let f = fake(View {
        running: Running::Other(what.to_owned()),
        installed: None,
        releases: Vec::new(),
        working: None,
        problem: None,
        updates: None,
    });
    let mut h = harness(&f, &Relaunch::new(), &quiet());
    assert!(
        h.query_by_label(RESTART).is_none(),
        "nothing beside the badge"
    );
    h.get_by_label(BADGE_HOVER).click();
    h.run();
    h.get_by_label(what);
    h.get_by_label("No kept releases: this build was not installed.");
}

#[test]
fn a_crash_and_all_its_buttons_fit_in_the_bars_row() {
    let mut results = SnapshotResults::new();
    let f = fake(view("c", "c"));
    let reported = Rc::new(Cell::new(0));
    let count = reported.clone();
    let notice = crate::crash::notice()
        .reopen(|| {})
        .report(move || count.set(count.get() + 1));
    let mut h = crashed(&f, &Relaunch::new(), &quiet(), Some(notice));
    h.get_by_label("Closed unexpectedly 2 h ago: signal 6 (SIGABRT).");
    row(&mut h, "crash", &mut results);
    for button in [REOPEN, REPORT, CRASH_NOTE, DISMISS] {
        let (at, row) = (h.get_by_label(button).rect(), h.get_by_label("Demo").rect());
        assert!(
            (at.center().y - row.center().y).abs() < 2.0,
            "{button}: {at:?}"
        );
    }
    h.get_by_label(REPORT).click();
    h.run_steps(2);
    assert_eq!(reported.get(), 1, "a click in the row reaches it");
    h.get_by_label(DISMISS).click();
    h.run_steps(2);
    assert!(h.query_by_label(DISMISS).is_none());
}
