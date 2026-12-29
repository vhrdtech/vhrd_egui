//! The icon-expand button (THM-27): 24 pt collapsed, opens over its neighbours on hover, nothing moves.

use egui::{Theme, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_theme::icons::ph;
use ve_theme::props::IconExpandButton;

struct State {
    clicks: u32,
    rects: Vec<egui::Rect>,
}

fn harness() -> Harness<'static, State> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(Vec2::new(300.0, 60.0))
        .with_theme(Theme::Dark)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(60)
        .build_ui_state(
            |ui, s: &mut State| {
                s.rects.clear();
                ui.horizontal(|ui| {
                    let r = ui.add(IconExpandButton::new(ph::GEAR_SIX, "Settings"));
                    s.clicks += u32::from(r.clicked());
                    s.rects.push(r.rect);
                    let r = ui.add(
                        IconExpandButton::new(ph::TRASH, "Delete")
                            .disabled_because("nothing selected"),
                    );
                    s.rects.push(r.rect);
                });
            },
            State {
                clicks: 0,
                rects: vec![],
            },
        );
    h.ctx.all_styles_mut(|s| s.animation_time = 1.0 / 12.0);
    h.run();
    h
}

#[test]
fn collapsed_is_24_square_and_hover_opens_without_moving_the_neighbour() {
    let mut h = harness();
    let (first, second) = (h.state().rects[0], h.state().rects[1]);
    assert_eq!(first.size(), vec2(24.0, 24.0));
    h.hover_at(first.center());
    h.run();
    assert_eq!(h.state().rects[0], first, "the layout slot never grows");
    assert_eq!(h.state().rects[1], second, "the neighbour does not move");
    h.hover_at(pos2(250.0, 50.0));
    h.run();
}

#[test]
fn a_click_on_the_button_counts_and_the_label_names_it() {
    let mut h = harness();
    h.get_by_label("Settings").click();
    h.run();
    assert_eq!(h.state().clicks, 1);
}
