//! The crash notice in the bar (CHR-55): shown first, Reopen calls the app's hook, Dismiss hides it.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, UNIX_EPOCH};

use egui::Theme;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ve_launch::ReleaseId;
use ve_launch::crash::{CrashNote, Ended};
use ve_update::{CRASH_NOTE, CrashNotice, DISMISS, REOPEN, REPORT, Relaunch, UpdateBar};

use super::{HOUR, NOW, fake, view};

const SUMMARY: &str = "Demo closed unexpectedly 2 h ago: signal 6 (SIGABRT).";

pub(crate) fn notice() -> CrashNotice {
    let note = CrashNote {
        time: UNIX_EPOCH + Duration::from_secs(u64::try_from(NOW - 2 * HOUR).expect("after 1970")),
        release: ReleaseId::new("0.4.1").expect("an id"),
        ended: Ended::Signal(6),
        stderr_tail: "app: about to abort\n".to_owned(),
    };
    CrashNotice::new(
        "Demo",
        PathBuf::from("/home/user/.local/share/demo/crashes/1.toml"),
        note,
    )
}

/// The bar of the running release with `notice`, light themed.
fn harness(notice: CrashNotice) -> Harness<'static> {
    let f = fake(view("c", "c"));
    let relaunch = Relaunch::new();
    let set_up = Cell::new(false);
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 64.0))
        .with_theme(Theme::Light)
        .build_ui(move |ui| {
            if !set_up.replace(true) {
                ve_theme::setup(ui.ctx());
            }
            let bg = ve_theme::Tokens::of(ui.ctx(), Theme::Light).colors.bg;
            ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
            UpdateBar::new(&*f, &relaunch)
                .crash(Some(&notice))
                .now_unix(NOW)
                .show(ui);
        });
    h.run();
    h
}

#[test]
fn reopen_calls_the_apps_hook_and_hides_the_notice() {
    let reopened = Rc::new(Cell::new(0));
    let r = reopened.clone();
    let mut h = harness(notice().reopen(move || r.set(r.get() + 1)));
    h.get_by_label(SUMMARY);
    h.snapshot("update_bar_crash");
    h.get_by_label(REOPEN).click();
    h.run();
    assert_eq!(reopened.get(), 1);
    assert!(h.query_by_label(SUMMARY).is_none(), "the notice is gone");
    h.get_by_label("0.4.2 (a1b2c3d)");
}

#[test]
fn without_a_hook_reopen_is_off_and_dismiss_hides_the_notice() {
    let mut h = harness(notice());
    assert!(h.get_by_label(REOPEN).accesskit_node().is_disabled());
    h.get_by_label(DISMISS).click();
    h.run();
    assert!(h.query_by_label(SUMMARY).is_none());
}

#[test]
fn the_note_shows_the_release_exit_and_stderr() {
    let mut h = harness(notice());
    h.get_by_label(CRASH_NOTE).click();
    h.run();
    h.get_by_label("Release 0.4.1: signal 6 (SIGABRT)");
    h.get_by_label_contains("app: about to abort");
}

#[test]
fn a_report_starts_from_the_notice_which_stays() {
    let reported = Rc::new(Cell::new(0));
    let r = reported.clone();
    let mut h = harness(notice().report(move || r.set(r.get() + 1)));
    h.get_by_label(REPORT).click();
    h.run();
    assert_eq!(reported.get(), 1);
    h.get_by_label(SUMMARY);
    assert!(harness(notice()).query_by_label(REPORT).is_none());
}
