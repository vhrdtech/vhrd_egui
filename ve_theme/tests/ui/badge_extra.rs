//! What another crate adds to the build badge (CHR-60): the channel in the hover and on the card, the mark with its meaning in
//! the hover, the part beside the badge, the app menu's head; folded, the head stays in the app menu and the part
//! is an item of the menu button's menu. Snapshots `badge_extra_*`; redraw with
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test ui badge_extra`.

use std::cell::Cell;
use std::rc::Rc;

use egui::{Theme, vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_basics::{BADGE_HOVER, BuildInfo};
use ve_theme::topbar::{BadgeExtra, Brand, Desktop, TopBar, TopBarSettings};

const INFO: BuildInfo = BuildInfo {
    name: "scopewright",
    version: "0.28.1",
    git_sha: "dfd23ca",
    build_time: "19 Dec 2026 10:00",
    debug: false,
    commit_unix: None,
};

const MARK: &str = "New version 0.29.0 installed: Restart starts it.";
const BESIDE: &str = "Restart";
const HEAD: &str = "Check for updates";

/// Clicks on the part beside the badge and on the menu head.
#[derive(Default)]
struct Clicks {
    beside: Cell<u32>,
    head: Cell<u32>,
}

fn bar(width: f32, theme: Theme) -> (Harness<'static>, Rc<Clicks>) {
    let clicks = Rc::new(Clicks::default());
    let seen = clicks.clone();
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(width, 220.0))
        .with_theme(theme)
        .build_ui(move |ui| {
            let bg = ve_theme::Tokens::of(ui.ctx(), theme).colors.bg;
            ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
            let brand = Brand::new("Scopewright", &INFO);
            let seen = &seen;
            let extra = BadgeExtra::new("Updates")
                .channel("beta")
                .mark(MARK)
                .beside(64.0, |ui| {
                    if ui.button(BESIDE).clicked() {
                        seen.beside.set(seen.beside.get() + 1);
                    }
                })
                .menu(|ui| {
                    if ui.button(HEAD).clicked() {
                        seen.head.set(seen.head.get() + 1);
                    }
                });
            TopBar::new(&brand, &TopBarSettings::default())
                .desktop(Desktop::Tiling)
                .badge_extra(extra)
                .show(ui);
        });
    h.run();
    (h, clicks)
}

fn exact() -> SnapshotOptions {
    SnapshotOptions::new().threshold(0.0).max_failed_pixels(0)
}

/// The channel is in the badge's hover and on its card; the part beside it takes clicks; the head comes first in the app
/// menu; the mark's meaning heads the badge's hover.
#[test]
fn badge_has_channel_part_and_menu_head() {
    let (mut h, clicks) = bar(1200.0, Theme::Dark);
    h.get_by_label(BESIDE).click();
    h.run();
    assert_eq!(
        clicks.beside.get(),
        1,
        "the part beside the badge takes clicks"
    );
    h.get_by_label(BADGE_HOVER).hover();
    h.run();
    assert!(
        h.query_by_label_contains(MARK).is_some(),
        "the mark's meaning is in the hover"
    );
    assert!(
        h.query_by_label_contains("channel: beta").is_some(),
        "the channel is in the hover"
    );
    h.get_by_label(BADGE_HOVER).click();
    h.run();
    h.get_by_label("beta");
    h.get_by_label(INFO.git_sha);
    h.get_by_label(HEAD).click();
    h.run();
    assert_eq!(clicks.head.get(), 1, "the head is in the app menu");
}

/// Folded into the menu button's menu, the part is an item under its label.
#[test]
fn folded_badge_keeps_the_part_in_the_menu() {
    let (mut h, clicks) = bar(260.0, Theme::Dark);
    assert!(
        h.query_by_label(BADGE_HOVER).is_none(),
        "the badge folded at 260 points"
    );
    h.get_by_label_contains("Scopewright").click();
    h.run();
    assert!(
        h.query_by_label("Updates").is_some(),
        "the part's label heads its item"
    );
    h.get_by_label(BESIDE).click();
    h.run();
    assert_eq!(clicks.beside.get(), 1, "the folded part takes clicks");
}

/// The badge with mark and the part beside it, in both themes.
#[test]
fn badge_extra_snapshots() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let (mut h, _) = bar(900.0, theme);
        h.set_size(vec2(900.0, 40.0));
        h.run();
        h.snapshot_options(format!("badge_extra_{name}"), &exact());
        results.extend_harness(&mut h);
    }
}
