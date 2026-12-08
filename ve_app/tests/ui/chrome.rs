//! The shell's chrome (CHR-11, K10 of the chrome design, zyablik's G1 to G5) on the slots demo, a single-view app:
//! the top bar's menus with the app's actions, its slot item, both side panels resizing and keeping their
//! widths, the bottom bar's controls, a split whose ratio survives a restart, and the whole window at 1600 and
//! 900 px in both themes (`tests/snapshots/slots_{1600,900}_{dark,light}.png`).

#[path = "../../examples/slots_demo/main.rs"]
mod slots_demo;

use egui::{Key, Modifiers, Pos2, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use slots_demo::{Demo, FOLLOW, PLAY};
use ve_app::{Shell, ShellOptions};
use ve_widget::context::Context;

use crate::{MemStorage, button, click, fixed};

/// The demo's options as the tests need them: a fixed build, the brand colours, no window controls, the frame
/// readout on a clock that does not move.
fn options() -> ShellOptions {
    fixed(slots_demo::options())
}

fn harness_sized(size: egui::Vec2, theme: Theme) -> Harness<'static, Demo> {
    harness_with(options(), None, size, theme)
}

fn harness() -> Harness<'static, Demo> {
    harness_sized(vec2(1600.0, 900.0), Theme::Dark)
}

fn harness_with(
    options: ShellOptions,
    storage: Option<&'static MemStorage>,
    size: egui::Vec2,
    theme: Theme,
) -> Harness<'static, Demo> {
    let mut h = Harness::builder()
        .with_size(size)
        .with_theme(theme)
        .with_step_dt(1.0 / 40.0)
        .build_eframe(move |cc| {
            if let Some(s) = storage {
                cc.storage = Some(s);
            }
            Demo::new(Shell::new(cc, Context::new(Box::new(())), options))
        });
    h.run();
    h
}

/// G1: the top bar holds the shell's menus and the app's, each entry an action; the app's fire to the app.
#[test]
fn menus_hold_the_shell_and_the_app_actions() {
    let mut h = harness();
    for (menu, entries) in [
        ("File", &["Settings…", "Quit"][..]),
        (
            "View",
            &[
                "Open widget",
                "Left panel",
                "Right panel",
                "Dark theme",
                "Reset layout",
            ],
        ),
        ("Windows", &["Debug", "Center on screen"]),
        ("Help", &["About", "Reset UI memory"]),
        ("Transport", &["Play", "Follow playhead"]),
    ] {
        click(&mut h, menu);
        for entry in entries {
            assert!(button(&h, entry).is_some(), "menu {menu} must have {entry}");
        }
        h.key_press(Key::Escape);
        h.run();
    }
    // Play is off until a broadcast is open, and says why.
    click(&mut h, "Transport");
    assert!(
        h.query_by_label("Nothing to play: open a broadcast first")
            .is_some()
    );
    h.key_press(Key::Escape);
    h.run();
    click(&mut h, "bench-18nov2026");
    click(&mut h, "Transport");
    // The menu's Play, not the bottom bar's.
    let entry = h
        .query_all_by_label("Play")
        .map(|n| n.rect().center())
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .expect("Play in the menu");
    crate::pclick(&mut h, entry);
    assert!(h.state().playing);
    assert_eq!(h.state().log.last().map(String::as_str), Some(PLAY));
    click(&mut h, "Transport");
    click(&mut h, "Follow playhead");
    assert!(!h.state().follow, "the toggle went off");
    assert_eq!(h.state().log.last().map(String::as_str), Some(FOLLOW));
}

/// The app's key fires its action; while the action is off the key says why on the bottom bar.
#[test]
fn keys_fire_the_apps_actions() {
    let mut h = harness();
    h.key_press(Key::K);
    h.run();
    assert!(!h.state().playing);
    assert!(
        h.query_by_label_contains("Nothing to play: open a broadcast first")
            .is_some(),
        "the refusal is on the bottom bar"
    );
    click(&mut h, "bench-18nov2026");
    h.key_press(Key::K);
    h.run();
    assert!(h.state().playing);
}

/// G1: the build badge opens the app menu; the theme button switches the theme; the settings button opens
/// the settings window, which lists the chrome's settings.
#[test]
fn badge_theme_and_settings() {
    let mut h = harness();
    click(&mut h, ve_basics::BADGE_HOVER);
    assert!(h.query_by_label("Reset storage to defaults…").is_some());
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(h.ctx.theme(), Theme::Dark);
    click(&mut h, "Dark theme");
    assert_eq!(h.ctx.theme(), Theme::Light);
    click(&mut h, "Settings…");
    for row in ["Density", "Status lights"] {
        // the row's label and its Reset, named for it
        assert!(
            h.query_all_by_label_contains(row).next().is_some(),
            "settings: {row}"
        );
    }
    h.get_all_by_label("Top bar")
        .next()
        .expect("the category")
        .click();
    h.run();
    for row in ["Menus", "Command field", "Window controls"] {
        assert!(
            h.query_all_by_label_contains(row).next().is_some(),
            "settings: {row}"
        );
    }
}

/// G3: the app's top bar item works.
#[test]
fn the_top_bar_slot_item_works() {
    let mut h = harness();
    h.get_by_label("Import…").click();
    h.run();
    assert_eq!(h.state().log, ["import"]);
}

/// G4: the bottom bar's controls: a button off with its reason, then on; a toggle; a choice; a popover.
#[test]
fn bottom_bar_controls() {
    let mut h = harness();
    let play = h.get_by_label("Play");
    assert!(play.accesskit_node().is_disabled());
    click(&mut h, "bench-18nov2026");
    h.get_by_label("Play").click();
    h.run();
    assert!(h.state().playing);
    h.get_by_label("Follow").click();
    h.run();
    assert!(!h.state().follow);
    h.get_by_label("Load 50 %").click();
    h.run();
    h.get_by_label("80 %").click();
    h.run();
    assert_eq!(h.state().load, 7);
    h.get_by_label("3 units").click();
    h.run();
    h.get_by_label("decoder · running");
}

/// The width of the panel titled `title`: its resize handle's place.
fn handle(h: &Harness<'_, Demo>, title: &str) -> Pos2 {
    h.get_by_label(&format!("Resize {title}")).rect().center()
}

fn drag(h: &mut Harness<'_, Demo>, from: Pos2, by: egui::Vec2) {
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    h.hover_at(from + by);
    h.step();
    h.drop_at(from + by);
    h.run();
}

/// G2 and G5: both side panels resize and keep their widths, the split keeps its ratio, all of it through a
/// restart.
#[test]
fn panels_and_split_keep_their_sizes_through_a_restart() {
    let mut h = harness();
    let left = handle(&h, "Broadcasts");
    drag(&mut h, egui::pos2(left.x, 400.0), vec2(60.0, 0.0));
    let right = handle(&h, "Review");
    drag(&mut h, egui::pos2(right.x, 400.0), vec2(-80.0, 0.0));
    let split = handle(&h, "Frames and Timeline");
    drag(&mut h, split, vec2(0.0, -90.0));
    let rect = |h: &Harness<'_, Demo>, l: &str| h.get_by_label(l).rect();
    let before = (
        handle(&h, "Broadcasts").x,
        handle(&h, "Review").x,
        rect(&h, "Frames").bottom(),
    );
    assert!(
        (before.0 - left.x - 60.0).abs() <= 2.0,
        "left grew: {before:?}"
    );
    assert!(
        (right.x - before.1 - 80.0).abs() <= 2.0,
        "right grew: {before:?}"
    );

    let mut storage = MemStorage::default();
    eframe::App::save(h.state_mut(), &mut storage);
    let storage: &'static MemStorage = Box::leak(Box::new(storage));
    let h = harness_with(options(), Some(storage), vec2(1600.0, 900.0), Theme::Dark);
    let after = (
        handle(&h, "Broadcasts").x,
        handle(&h, "Review").x,
        rect(&h, "Frames").bottom(),
    );
    assert_eq!(before, after, "the same sizes after a restart");
}

/// G2: *View → Right panel* hides the right panel behind its edge tab and brings it back; the left one keeps
/// Ctrl+B.
#[test]
fn panels_hide_and_come_back() {
    let mut h = harness();
    // the toggle steps open, rail, hidden, open
    for _ in 0..2 {
        click(&mut h, "View");
        click(&mut h, "Right panel");
        assert!(
            h.query_by_label("Candidates and the decision bar go here.")
                .is_none()
        );
    }
    click(&mut h, "View");
    click(&mut h, "Right panel");
    h.get_by_label("Candidates and the decision bar go here.");
    h.key_press_modifiers(Modifiers::COMMAND, Key::B);
    h.run();
    assert!(
        h.query_by_label("bench-18nov2026").is_none(),
        "the left panel is on its rail"
    );
    h.get_by_label("Candidates and the decision bar go here.");
}

/// Nothing overlaps at the narrowest window the demo allows: the bars fold, the panels fall back to rails.
#[test]
fn a_narrow_window_keeps_everything_reachable() {
    let mut h = harness_sized(vec2(360.0, 400.0), Theme::Light);
    h.run();
    let out_of = |r: egui::Rect| r.right() > 360.5 || r.left() < -0.5;
    for label in ["Review demo", ve_basics::BADGE_HOVER] {
        if let Some(n) = h.query_by_label(label) {
            assert!(
                !out_of(n.rect()),
                "{label} leaves the window: {:?}",
                n.rect()
            );
        }
    }
}

/// The whole window at 1600 and 900 px wide in both themes, a broadcast open.
#[test]
fn slots_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for width in [1600.0, 900.0] {
        for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
            let mut h = harness_sized(vec2(width, 720.0), theme);
            h.state_mut().open = Some(0);
            h.run();
            h.snapshot(format!("slots_{width}_{t}"));
            results.extend(h.take_snapshot_results());
        }
    }
}
