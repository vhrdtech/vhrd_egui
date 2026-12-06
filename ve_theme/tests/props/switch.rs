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
        .with_size(vec2(240.0, 120.0))
        .with_theme(Theme::Dark)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(240)
        .build_ui_state(add, state);
    ve_theme::setup(&h.ctx);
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
