//! The look, as pictures.

use egui::{Theme, Vec2, vec2};
use ve_report_ui::{Off, Request, Ways};

use crate::support::{all_ways, draft, png, switches, window};

fn draft_picture(theme: Theme, size: Vec2, name: &str) {
    let ways = Ways {
        private: Err(Off::NoInbox),
        ..all_ways()
    };
    let mut h = window(draft().with_picture(switches()), ways, size, theme);
    let Some(Request::Picture(wanted)) = h.state_mut().requests.pop() else {
        panic!("the picture is asked for");
    };
    let picture = png(320, 80, [40, 90, 160]);
    h.state_mut().draft.picture_drawn(&wanted, Ok(picture));
    h.run_steps(20);
    h.snapshot(name);
}

#[test]
fn the_draft_in_dark() {
    draft_picture(Theme::Dark, vec2(900.0, 1100.0), "draft_dark");
}

#[test]
fn the_draft_in_light() {
    draft_picture(Theme::Light, vec2(900.0, 1100.0), "draft_light");
}

#[test]
fn the_draft_in_a_narrow_window() {
    draft_picture(Theme::Dark, vec2(340.0, 1500.0), "draft_narrow");
}

#[test]
fn a_report_from_outside() {
    let mut h = crate::outside::window(crate::outside::report(), Theme::Dark);
    h.snapshot("outside_dark");
}
