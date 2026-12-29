//! What the app adds to the build badge (CHR-60) reaches the top bar: the part beside the badge takes clicks and
//! the head comes first in the app menu.

use std::cell::Cell;
use std::rc::Rc;

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_basics::BADGE_HOVER;
use ve_shell::{Shell, Slots};
use ve_theme::topbar::BadgeExtra;

use crate::review::options;

const BESIDE: &str = "Restart";
const HEAD: &str = "Check for updates";

#[test]
fn the_badge_extra_reaches_the_top_bar() {
    let clicks = Rc::new(Cell::new(0_u32));
    let seen = clicks.clone();
    let mut shell: Option<Shell> = None;
    let mut h = Harness::builder()
        .with_size(vec2(1400.0, 500.0))
        .with_theme(Theme::Dark)
        .build_ui(move |ui| {
            let shell = shell.get_or_insert_with(|| Shell::new(ui.ctx(), None, options()));
            let seen = &seen;
            let extra = BadgeExtra::new("Updates")
                .channel("beta")
                .beside(64.0, |ui| {
                    if ui.button(BESIDE).clicked() {
                        seen.set(seen.get() + 1);
                    }
                })
                .menu(|ui| {
                    ui.label(HEAD);
                });
            shell.show(ui, Slots::new().badge(extra));
        });
    h.run();
    h.get_by_label(BESIDE).click();
    h.run();
    assert_eq!(clicks.get(), 1, "the part beside the badge takes clicks");
    h.get_by_label(BADGE_HOVER).click();
    h.run();
    assert!(
        h.query_by_label(HEAD).is_some(),
        "the head is in the app menu"
    );
}
