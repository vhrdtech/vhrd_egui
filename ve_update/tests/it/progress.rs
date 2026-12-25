//! A newer release on its way, as the bar and the menu tell it: the line's state in words, Pause and Resume, the
//! newest release's row, a chosen older release. Each state of the menu's row is a snapshot `update_menu_*`.

use std::rc::Rc;
use std::sync::Arc;

use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotResults};
use ve_update::{
    DOWNLOAD_NOW, FOLLOW, Fate, Line, Newest, PAUSE, RESTART, RESUME, Relaunch, SWITCH_NEWEST,
    TRY_NOW, UpdateState, View,
};

use super::{BAR, Fake, HOUR, NOW, checking, fake, harness, view};

const MENU: egui::Vec2 = egui::vec2(620.0, 520.0);

fn downloading(line: Line) -> UpdateState {
    UpdateState::Downloading {
        version: "0.4.3".to_owned(),
        done: 12 << 20,
        total: 31 << 20,
        line,
    }
}

fn paused() -> UpdateState {
    UpdateState::Paused {
        version: "0.4.3".to_owned(),
        done: 12 << 20,
        total: 31 << 20,
    }
}

fn newest(mut v: View, version: &str, fate: Fate) -> View {
    if let Some(u) = v.updates.as_mut() {
        u.newest_seen = Some(version.to_owned());
        u.newest = Some(Newest {
            version: version.to_owned(),
            fate,
        });
    }
    v
}

/// `b` runs, `a` was chosen and is installed, the newest `c` waits.
pub fn chosen() -> View {
    let mut v = View {
        updates: checking(UpdateState::Idle, 2 * HOUR).updates,
        ..view("b", "b")
    };
    v.installed = Some("a".to_owned());
    v = newest(v, "0.4.2", Fate::Ready("c".to_owned()));
    if let Some(u) = v.updates.as_mut() {
        u.held = Some("a".to_owned());
    }
    v
}

fn menu(f: &Rc<Fake>, version: &str) -> Harness<'static> {
    let mut h = harness(f, &Relaunch::new(), None, MENU);
    h.get_by_label(version).click();
    h.run_steps(3);
    h
}

#[test]
fn a_stalled_line_and_a_broken_one_say_so() {
    let f = fake(checking(downloading(Line::Stalled(NOW - 12)), 60));
    // Try now and Pause wrap to a second row where the first has no room
    let mut h = harness(&f, &Relaunch::new(), None, egui::vec2(BAR.x, 72.0));
    h.get_by_label("38 % · stalled, nothing for 12 s");
    h.snapshot("update_bar_stalled");
    *f.view.borrow_mut() = Arc::new(checking(
        downloading(Line::Retrying {
            at_unix: NOW + 20,
            reason: "connection reset".to_owned(),
        }),
        60,
    ));
    h.run_steps(2);
    h.get_by_label("38 % · broke off, goes on in 20 s");
    h.snapshot("update_bar_broke_off");
    h.get_by_label(TRY_NOW).click();
    h.run_steps(2);
    assert_eq!(f.downloads.get(), 1);
}

#[test]
fn a_download_pauses_and_resumes() {
    let f = fake(checking(downloading(Line::Starting), 60));
    let mut h = harness(&f, &Relaunch::new(), None, BAR);
    h.get_by_label("38 %");
    h.get_by_label(PAUSE).click();
    h.run();
    assert_eq!(f.pauses.get(), 1);
    *f.view.borrow_mut() = Arc::new(checking(paused(), 60));
    h.run();
    h.get_by_label("0.4.3 paused");
    h.snapshot("update_bar_paused");
    h.get_by_label(RESUME).click();
    h.run();
    assert_eq!(f.downloads.get(), 1);
}

#[test]
fn the_buttons_hold_still_while_the_numbers_change() {
    let moving = |bytes_per_s, left_s| {
        Arc::new(checking(
            downloading(Line::Moving {
                bytes_per_s,
                left_s,
            }),
            60,
        ))
    };
    let f = fake(checking(downloading(Line::Starting), 60));
    let mut h = harness(&f, &Relaunch::new(), None, BAR);
    *f.view.borrow_mut() = moving(230 << 10, 4500);
    h.run_steps(2);
    let at = h.get_by_label(PAUSE).rect();
    *f.view.borrow_mut() = moving(9 << 10, 120);
    h.run_steps(2);
    assert_eq!(h.get_by_label(PAUSE).rect(), at);
}

#[test]
fn the_menu_says_what_happens_to_the_newest_release() {
    let mut results = SnapshotResults::new();
    let soon = newest(
        checking(UpdateState::Idle, 2 * HOUR),
        "0.4.3",
        Fate::DownloadsAt(NOW + 20),
    );
    let f = fake(soon.clone());
    let mut h = menu(&f, "0.4.2 (a1b2c3d)");
    h.get_by_label("0.4.3");
    h.get_by_label("downloads in 20 s");
    h.snapshot("update_menu_soon");
    results.extend_harness(&mut h);
    h.get_by_label(DOWNLOAD_NOW).click();
    h.run_steps(2);
    assert_eq!(f.downloads.get(), 1);

    let moving = downloading(Line::Moving {
        bytes_per_s: 25 << 10,
        left_s: 780,
    });
    let f = fake(newest(checking(moving, 60), "0.4.3", Fate::Waits));
    let mut h = menu(&f, "0.4.2 (a1b2c3d)");
    h.get_by_label("downloading 38 % · 25 KiB/s · about 15 min left");
    h.snapshot("update_menu_downloading");
    results.extend_harness(&mut h);

    let f = fake(newest(checking(paused(), 60), "0.4.3", Fate::Waits));
    let h = menu(&f, "0.4.2 (a1b2c3d)");
    h.get_by_label("paused at 38 %");
    assert_eq!(
        h.get_all_by_label(RESUME).count(),
        2,
        "in the bar and the menu"
    );

    let mut off = newest(soon, "0.4.3", Fate::Waits);
    if let Some(u) = off.updates.as_mut() {
        u.check = Err("Updates are off.".to_owned());
    }
    let h = menu(&fake(off), "0.4.2 (a1b2c3d)");
    h.get_by_label("not downloaded");
    assert!(h.get_by_label(DOWNLOAD_NOW).accesskit_node().is_disabled());

    let bad = newest(checking(UpdateState::Idle, 60), "0.4.3", Fate::FailedTrial);
    let h = menu(&fake(bad), "0.4.2 (a1b2c3d)");
    h.get_by_label("failed its trial here");
    assert!(h.query_by_label(DOWNLOAD_NOW).is_none());
}

#[test]
fn a_chosen_older_release_shows_as_taken_with_the_newest_ready() {
    let mut results = SnapshotResults::new();
    let f = fake(chosen());
    let mut h = harness(&f, &Relaunch::new(), None, egui::vec2(BAR.x, 72.0));
    h.get_by_label("Switched to 0.4.0 (build a9a1c0e5)");
    h.get_by_label(RESTART);
    h.get_by_label("0.4.2 is ready");
    h.snapshot("update_bar_chosen");
    results.extend_harness(&mut h);
    h.get_by_label(SWITCH_NEWEST).click();
    h.run();
    assert_eq!(*f.switched.borrow(), ["c"]);

    let mut h = menu(&f, "0.4.1 (build b9a1c0e5)");
    h.get_by_label("newest, ready");
    h.get_by_label("You chose 0.4.0 (build a9a1c0e5): newer releases wait for your switch.");
    h.snapshot("update_menu_chosen");
    results.extend_harness(&mut h);
    h.get_by_label(FOLLOW).click();
    h.run();
    assert_eq!(f.follows.get(), 1);
}
