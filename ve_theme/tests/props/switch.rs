//! The switch and the check box (THM-25, THM-26) driven as a person would: a click flips and the control says
//! so, a disabled one does not and says why, the indeterminate bar, the animation's length.

use egui::accesskit::Toggled;
use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::props::{Checkbox, Switch};

fn harness(
    state: [bool; 2],
    add: impl FnMut(&mut egui::Ui, &mut [bool; 2]) + 'static,
) -> Harness<'static, [bool; 2]> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(240.0, 120.0))
        .with_theme(Theme::Dark)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(240)
        .build_ui_state(add, state);
    h.ctx.all_styles_mut(|s| s.animation_time = 1.0 / 12.0);
    h.run();
    h
}

fn toggled(h: &Harness<'_, [bool; 2]>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn a_click_flips_a_switch_and_a_check_box() {
    let mut h = harness([false, false], |ui, s| {
        ui.add(Switch::new(&mut s[0], "Live"));
        ui.add(Checkbox::new(&mut s[1], "Pads"));
    });
    assert!(!toggled(&h, "Live") && !toggled(&h, "Pads"));
    h.get_by_label("Live").click();
    h.get_by_label("Pads").click();
    h.run();
    assert_eq!(h.state(), &[true, true]);
    assert!(toggled(&h, "Live") && toggled(&h, "Pads"));
    h.get_by_label("Live").click();
    h.run();
    assert_eq!(h.state(), &[false, true]);
}

#[test]
fn a_disabled_one_does_not_flip() {
    let mut h = harness([false, false], |ui, s| {
        ui.add(Switch::new(&mut s[0], "Live").disabled_because(Some("not now")));
        ui.add(Checkbox::new(&mut s[1], "Pads").disabled_because(Some("not now")));
    });
    h.get_by_label("Live").click();
    h.get_by_label("Pads").click();
    h.run();
    assert_eq!(h.state(), &[false, false]);
}

#[test]
fn the_indeterminate_bar_is_not_checked_and_a_click_ticks_it() {
    let mut h = harness([false, false], |ui, s| {
        ui.add(Checkbox::new(&mut s[1], "All").indeterminate(true));
    });
    assert!(!toggled(&h, "All"));
    h.get_by_label("All").click();
    h.run();
    assert_eq!(h.state(), &[false, true]);
}

/// The knob runs over the toggle time (0.14 s) and stops repainting after it; reduced motion shows it at once.
#[test]
fn the_switch_repaints_only_while_the_knob_moves() {
    let mut h = harness([false, false], |ui, s| {
        ui.add(Switch::new(&mut s[0], "Live"));
    });
    h.get_by_label("Live").click();
    let frames = h.run();
    assert!((8..=14).contains(&frames), "knob: {frames} frames");
    h.ctx.all_styles_mut(|s| s.animation_time = 0.0);
    h.get_by_label("Live").click();
    let frames = h.run();
    assert!(frames <= 3, "reduced motion: {frames} frames");
}

/// The control's painted outline closest in size to `size`, inside `row`: the check box or the switch knob.
fn outline(h: &Harness<'_, [bool; 2]>, row: egui::Rect, size: f32) -> egui::Rect {
    fn flatten(s: &egui::Shape, out: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| flatten(s, out)),
            egui::Shape::Rect(r) if r.fill != egui::Color32::TRANSPARENT => out.push(r.rect),
            _ => {}
        }
    }
    let mut rects = Vec::new();
    for c in &h.output().shapes {
        flatten(&c.shape, &mut rects);
    }
    rects
        .into_iter()
        .filter(|r| row.expand(4.0).contains_rect(*r))
        .min_by(|a, b| {
            let d = |r: &egui::Rect| (r.height() - size).abs();
            d(a).total_cmp(&d(b))
        })
        .expect("an outline in the row")
}

/// Press `label`'s control and let go: the frames the press ran, its outline at rest and pressed.
fn press_frames(
    h: &mut Harness<'_, [bool; 2]>,
    label: &str,
    size: f32,
) -> (u64, egui::Rect, egui::Rect) {
    let row = h.get_by_label(label).rect();
    let rest = outline(h, row, size);
    h.drag_at(rest.center());
    let frames = h.run();
    let pressed = outline(h, row, size);
    h.drop_at(rest.center());
    h.run();
    (frames, rest, pressed)
}

/// A press squashes the check box as it stretches the switch's knob, over the same frames
#[test]
fn a_check_box_press_squashes_like_the_switch() {
    let mut h = harness([false, false], |ui, s| {
        ui.add(Switch::new(&mut s[0], "Live"));
        ui.add(Checkbox::new(&mut s[1], "Pads"));
    });
    let (switch_frames, knob, stretched) =
        press_frames(&mut h, "Live", ve_theme::props::SWITCH_KNOB);
    assert!(
        stretched.width() > knob.width() + 1.0,
        "knob {knob:?} -> {stretched:?}"
    );
    let (check_frames, box_, squashed) =
        press_frames(&mut h, "Pads", ve_theme::props::CHECKBOX_BOX);
    assert!(
        squashed.width() > box_.width() + 1.0 && squashed.height() < box_.height() - 1.0,
        "box {box_:?} -> {squashed:?}"
    );
    assert!(
        switch_frames >= 4,
        "the switch's press is not animated: {switch_frames} frames"
    );
    assert!(
        check_frames.abs_diff(switch_frames) <= 1,
        "check box {check_frames} frames, switch {switch_frames}"
    );
    // Reduced motion: the press shows at once.
    h.ctx.all_styles_mut(|s| s.animation_time = 0.0);
    let (frames, _, squashed) = press_frames(&mut h, "Pads", ve_theme::props::CHECKBOX_BOX);
    assert!(frames <= 3, "reduced motion: {frames} frames");
    assert!(squashed.height() < box_.height() - 1.0);
}

/// `UiExt::check` and `UiExt::switch` are the props controls: they flip, say so, and keep a chained tooltip
#[test]
fn ui_check_and_switch_are_the_props_controls() {
    use ve_theme::UiExt;
    let mut h = harness([false, false], |ui, s| {
        ui.check(&mut s[0], "Pads").on_hover_text("Shows the pads");
        ui.switch(&mut s[1], "Live");
    });
    h.get_by_label("Pads").hover();
    // past the tooltip delay (0.5 s) at 60 frames a second
    for _ in 0..40 {
        h.step();
    }
    h.get_by_label("Shows the pads");
    h.get_by_label("Pads").click();
    h.get_by_label("Live").click();
    h.run();
    assert_eq!(h.state(), &[true, true]);
    assert!(toggled(&h, "Pads") && toggled(&h, "Live"));
}
