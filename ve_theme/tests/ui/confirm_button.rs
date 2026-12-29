//! The confirm button (THM-51) as a person uses it: a click arms it in place, Cancel or Escape disarms it, the
//! confirm reports once, a button that is off says why; and the armed look in both themes (snapshots
//! `confirm_button_armed_{dark,light}`; after an intended change: `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test
//! ui confirm_button`).

use egui::epaint::ClippedShape;
use egui::{Key, Shape, Theme, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use ve_theme::{CONFIRM_CANCEL, ConfirmButton, Tokens, Tone};

const QUESTION: &str = "Remove bench-psu? Its device gets a new role when it comes back.";
const BUSY: &str = "The last command for this role is still on its way";

/// What the test sets and what the buttons report.
#[derive(Default)]
struct State {
    busy: bool,
    confirmed: [u32; 2],
    armed: [bool; 2],
}

/// Two confirm buttons in one `Ui`, one per role, told apart by their salt.
fn harness(theme: Theme) -> Harness<'static, State> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(720.0, 90.0))
        .with_theme(theme)
        .build_ui_state(
            move |ui, s: &mut State| {
                let bg = Tokens::of(ui.ctx(), theme).colors.bg;
                ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
                for (i, role) in ["bench-psu", "dut"].into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(role);
                        let asked =
                            ConfirmButton::new(("remove", role), "Remove…", "Takes this role out")
                                .question(if i == 0 { QUESTION } else { "Remove dut?" })
                                .confirm("Confirm remove", "Removes the role")
                                .disabled_because((s.busy && i == 0).then_some(BUSY))
                                .show(ui);
                        s.confirmed[i] += u32::from(asked.confirmed);
                        s.armed[i] = asked.armed;
                    });
                }
            },
            State::default(),
        );
    h.run();
    h
}

/// Click the first role's Remove….
fn arm(h: &mut Harness<'_, State>) {
    h.get_all_by_label("Remove…")
        .next()
        .expect("a Remove… button")
        .click();
    h.run();
}

fn shown(h: &Harness<'_, State>, label: &str) -> usize {
    h.query_all_by_label(label).count()
}

/// A click arms the button in place: the question, Cancel and the confirm show in its spot, nothing pops up, and
/// the other role's button stays as it was
#[test]
fn a_click_arms_it_in_place() {
    let mut h = harness(Theme::Dark);
    let at = h
        .get_all_by_label("Remove…")
        .next()
        .expect("Remove…")
        .rect();
    arm(&mut h);
    assert_eq!(h.state().armed, [true, false]);
    h.get_by_label(QUESTION);
    let cancel = h.get_by_label(CONFIRM_CANCEL).rect();
    h.get_by_label("Confirm remove");
    assert_eq!(
        shown(&h, "Remove…"),
        1,
        "only the other role's button is left"
    );
    assert!(
        (cancel.top() - at.top()).abs() < 1.0,
        "Cancel is not on the button's line"
    );
    assert_eq!(h.state().confirmed, [0, 0]);
    // It stays armed across frames: the state is egui's, not the caller's
    h.run();
    h.run();
    assert_eq!(h.state().armed, [true, false]);
}

/// Cancel disarms it without confirming
#[test]
fn cancel_disarms() {
    let mut h = harness(Theme::Dark);
    arm(&mut h);
    h.get_by_label(CONFIRM_CANCEL).click();
    h.run();
    assert_eq!(h.state().armed, [false, false]);
    assert_eq!(shown(&h, "Remove…"), 2);
    assert!(h.query_by_label("Confirm remove").is_none());
    assert_eq!(h.state().confirmed, [0, 0]);
}

/// Escape disarms it without confirming
#[test]
fn escape_disarms() {
    let mut h = harness(Theme::Dark);
    arm(&mut h);
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(h.state().armed, [false, false]);
    assert!(h.query_by_label(QUESTION).is_none());
    assert_eq!(h.state().confirmed, [0, 0]);
}

/// The confirm reports once, for the frame it was clicked, and disarms
#[test]
fn confirm_reports_once_and_disarms() {
    let mut h = harness(Theme::Dark);
    arm(&mut h);
    h.get_by_label("Confirm remove").click();
    h.run();
    h.run();
    assert_eq!(h.state().confirmed, [1, 0]);
    assert_eq!(h.state().armed, [false, false]);
    assert_eq!(shown(&h, "Remove…"), 2);
}

/// Armed from the keyboard, the focus moves to Cancel: a second Enter cancels, it never confirms
#[test]
fn armed_from_the_keyboard_the_second_enter_cancels() {
    let mut h = harness(Theme::Dark);
    h.get_all_by_label("Remove…")
        .next()
        .expect("Remove…")
        .focus();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    h.run();
    assert_eq!(h.state().armed, [true, false]);
    assert!(h.get_by_label(CONFIRM_CANCEL).accesskit_node().is_focused());
    h.key_press(Key::Enter);
    h.run();
    h.run();
    assert_eq!(h.state().confirmed, [0, 0]);
    assert_eq!(h.state().armed, [false, false]);
}

/// Off, the button takes no click and says why; going off while armed disarms it
#[test]
fn off_it_does_not_arm_and_says_why() {
    let mut h = harness(Theme::Dark);
    arm(&mut h);
    h.state_mut().busy = true;
    h.run();
    assert_eq!(h.state().armed, [false, false], "going off disarms");
    let first = h.get_all_by_label("Remove…").next().expect("Remove…");
    assert!(first.accesskit_node().is_disabled());
    first.click();
    h.run();
    assert_eq!(h.state().armed, [false, false]);
    h.get_all_by_label("Remove…")
        .next()
        .expect("Remove…")
        .hover();
    for _ in 0..8 {
        h.step();
    }
    h.get_by_label(&format!("Off: {BUSY}"));
}

/// The confirm is plain with its label in the crit tone, never filled: no `primary` or `crit` fill is painted
#[test]
fn the_confirm_is_crit_and_never_prominent() {
    for theme in [Theme::Dark, Theme::Light] {
        let mut h = harness(theme);
        arm(&mut h);
        let t = Tokens::of(&h.ctx, theme);
        let confirm = h.get_by_label("Confirm remove").rect();
        let mut fills = Vec::new();
        let mut ink = None;
        for ClippedShape { shape, .. } in &h.output().shapes {
            visit(shape, &mut |s| match s {
                Shape::Rect(r) if confirm.expand(0.5).contains_rect(r.rect) => fills.push(r.fill),
                Shape::Text(text) if confirm.contains(text.visual_bounding_rect().center()) => {
                    ink = text.galley.job.sections.first().map(|s| s.format.color);
                }
                _ => {}
            });
        }
        assert!(
            !fills.contains(&t.colors.primary) && !fills.contains(&t.colors.crit),
            "{theme:?}: the confirm is filled"
        );
        let fill = h.ctx.style_of(theme).visuals.widgets.inactive.weak_bg_fill;
        assert_eq!(
            ink,
            Some(t.legible(Tone::Crit.ink(&t), fill)),
            "{theme:?}: the confirm's label is not crit"
        );
    }
}

fn visit(shape: &Shape, f: &mut impl FnMut(&Shape)) {
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| visit(s, f)),
        s => f(s),
    }
}

/// The armed look in both themes: the question muted, Cancel plain, the confirm in crit
#[test]
fn armed_snapshots() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut h = harness(theme);
        arm(&mut h);
        h.snapshot(format!("confirm_button_armed_{name}"));
        results.extend(h.take_snapshot_results());
    }
}
