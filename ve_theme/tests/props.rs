//! The property-panel widgets (THM-17) driven as a person would: drag a number, type one, cancel with Esc, pick
//! a segment, a disabled segment that says why, a toggle chip, a list row, a sub-pane folding; and the props
//! page of the gallery pixel-compared in dark and light (`tests/snapshots/props_dark.png`, `props_light.png`;
//! after an intended change: `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test props`).

use egui::accesskit::Toggled;
use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::Tone;
use ve_theme::gallery::PropsGallery;
use ve_theme::props::*;

/// The side panel and its rail (CHR-6), in this binary to keep the crate's test binaries few.
#[path = "props/panel.rs"]
mod panel;

/// The side panel's edges, limits and settings, round 2 of its review (CHR-6).
#[path = "props/panel_edges.rs"]
mod panel_edges;

/// A panel of views with rows in one and free content in another (CHR-33).
#[path = "props/panel_views.rs"]
mod panel_views;

/// A view's empty state, its actions on and off (THM-47).
#[path = "props/empty_state.rs"]
mod empty_state;

/// The settings panel on phone and desktop sizes (CHR-10).
#[path = "props/settings.rs"]
mod settings;

/// The split between two areas (CHR-12).
#[path = "props/split.rs"]
mod split;

/// The selection marker's glide (CHR-20).
#[path = "props/nav_glide.rs"]
mod nav_glide;

/// The path field (THM-32).
#[path = "props/path_field.rs"]
mod path_field;

/// The side panel from the keyboard, and the low findings of its review (CHR-6).
#[path = "props/panel_keyboard.rs"]
mod panel_keyboard;

/// The card picker (THM-34); needs the `phosphor` feature.
#[cfg(feature = "phosphor")]
#[path = "props/card_picker.rs"]
mod card_picker;
/// The drop zone (THM-35).
#[path = "props/drop_zone.rs"]
mod drop_zone;

/// The tag field (THM-31).
#[path = "props/tag_field.rs"]
mod tag_field;

/// The text field that commits on Enter (THM-48).
#[path = "props/text_field.rs"]
mod text_field;

/// Click, drag and hover on the fields' text and edges.
#[path = "props/field_interaction.rs"]
mod field_interaction;

/// The switch and the check box (THM-25, THM-26).
#[path = "props/switch.rs"]
mod switch;

/// The inline property row (THM-40).
#[path = "props/inline_row.rs"]
mod inline_row;

/// The one disabled look (THM-41).
#[path = "props/disabled.rs"]
mod disabled;

/// A group as a card: raised, with an edge in a tone (THM-52).
#[path = "props/group.rs"]
mod group;

fn props_snapshot(theme: Theme, name: &str) {
    let mut gallery = PropsGallery::default();
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(380.0, 1000.0))
        .with_theme(theme)
        .build_ui(move |ui| {
            let bg = ve_theme::Tokens::of(ui.ctx(), theme).colors.bg;
            ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
            gallery.themed(ui, theme);
        });
    h.fit_contents();
    h.run();
    h.snapshot(name);
}

#[test]
fn props_dark_snapshot() {
    props_snapshot(Theme::Dark, "props_dark");
}

#[test]
fn props_light_snapshot() {
    props_snapshot(Theme::Light, "props_light");
}

fn harness<S: 'static>(
    state: S,
    add: impl FnMut(&mut egui::Ui, &mut S) + 'static,
) -> Harness<'static, S> {
    let mut add = add;
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(360.0, 400.0))
        .build_ui_state(move |ui, s: &mut S| add(ui, s), state);
    h.run();
    h
}

/// Dragging sideways changes the number by `speed` per point, kept to its decimals and clamped to its range
#[test]
fn scalar_field_drags() {
    let mut h = harness(5.0_f64, |ui, v| {
        ui.add(
            ScalarField::new(v)
                .speed(0.5)
                .range(0.0..=20.0)
                .decimals(1)
                .unit("mm"),
        );
    });
    let field = h.get_by_role(egui::accesskit::Role::Slider);
    let at = field.rect().center();
    h.drag_at(at);
    h.run();
    h.hover_at(at + vec2(10.0, 0.0));
    h.run();
    h.drop_at(at + vec2(10.0, 0.0));
    h.run();
    assert!((*h.state() - 10.0).abs() < 1e-9, "{}", h.state());
    // Far past the end: clamped
    let at = h.get_by_role(egui::accesskit::Role::Slider).rect().center();
    h.drag_at(at);
    h.run();
    h.hover_at(at + vec2(200.0, 0.0));
    h.run();
    h.drop_at(at + vec2(200.0, 0.0));
    h.run();
    assert_eq!(*h.state(), 20.0);
}

/// A click opens the number for typing; Enter sets it (a comma is a decimal point), Esc keeps the old value
#[test]
fn scalar_field_types_and_cancels() {
    let mut h = harness(1.0_f32, |ui, v| {
        ui.name_inputs("Length", |ui| ui.add(ScalarField::new(v).decimals(2)));
    });
    h.get_by_role(egui::accesskit::Role::Slider).click();
    h.run();
    h.run();
    h.get_by_role(egui::accesskit::Role::TextInput)
        .type_text("2,5");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    assert_eq!(*h.state(), 2.5);
    h.get_by_role(egui::accesskit::Role::Slider).click();
    h.run();
    h.run();
    h.get_by_role(egui::accesskit::Role::TextInput)
        .type_text("99");
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    h.run();
    assert_eq!(*h.state(), 2.5);
    assert!(h.query_by_role(egui::accesskit::Role::TextInput).is_none());
}

/// A disabled field doesn't change and says why on hover
#[test]
fn scalar_field_disabled_says_why() {
    let mut h = harness(3.0_f64, |ui, v| {
        let field = ScalarField::new(v).disabled_because(Some("open a file first"));
        ui.add(field).accessible_name("Length");
    });
    let field = h.get_by_role(egui::accesskit::Role::Slider);
    assert!(field.accesskit_node().is_disabled());
    let at = field.rect().center();
    h.drag_at(at);
    h.run();
    h.drop_at(at + vec2(30.0, 0.0));
    h.run();
    assert_eq!(*h.state(), 3.0);
    h.hover_at(at);
    for _ in 0..8 {
        h.step();
    }
    h.get_by_label("open a file first");
}

/// Each axis of a Vec field changes its own value
#[test]
fn vec_field_axes() {
    let mut h = harness([1.0_f64, 2.0, 3.0], |ui, v| {
        let [x, y, z] = v;
        ui.add(VecField::new([x, y, z]).speed(0.25).decimals(0));
    });
    let sliders: Vec<_> = h
        .get_all_by_role(egui::accesskit::Role::Slider)
        .map(|n| n.rect().center())
        .collect();
    assert_eq!(sliders.len(), 3);
    h.get_by_label("Y");
    let at = sliders[1];
    h.drag_at(at);
    h.run();
    h.hover_at(at + vec2(20.0, 0.0));
    h.run();
    h.drop_at(at + vec2(20.0, 0.0));
    h.run();
    assert_eq!(*h.state(), [1.0, 7.0, 3.0]);
}

/// A segment picks its value; a disabled one doesn't, and says why
#[test]
fn segmented_picks_and_disabled_says_why() {
    let mut h = harness(0_u8, |ui, v| {
        Segmented::new(v)
            .item(0, "Normal", "plain")
            .item(1, "Multiply", "dark where both are")
            .item_if(2, "Screen", "", Some("needs the wgpu renderer"))
            .show(ui);
    });
    h.get_by_label("Multiply").click();
    h.run();
    assert_eq!(*h.state(), 1);
    assert_eq!(
        h.get_by_label("Multiply").accesskit_node().toggled(),
        Some(Toggled::True)
    );
    let screen = h.get_by_label("Screen");
    assert!(screen.accesskit_node().is_disabled());
    screen.click();
    h.run();
    assert_eq!(*h.state(), 1);
    h.get_by_label("Screen").hover();
    for _ in 0..8 {
        h.step();
    }
    h.get_by_label("Off: needs the wgpu renderer");
}

#[test]
fn toggle_chip_toggles() {
    let mut h = harness(false, |ui, v| {
        ui.add(ToggleChip::new(v, "Blink").tooltip("3 times a second"));
    });
    h.get_by_label("Blink").click();
    h.run();
    assert!(*h.state());
    assert_eq!(
        h.get_by_label("Blink").accesskit_node().toggled(),
        Some(Toggled::True)
    );
}

/// A row is found by its text and picked by a click; the lead word is not part of its label
#[test]
fn list_rows_pick() {
    let mut h = harness(None::<usize>, |ui, picked| {
        ListView::new("t").show(ui, |list| {
            for (i, name) in ["Alpha", "Beta", "Gamma"].into_iter().enumerate() {
                if list
                    .row(
                        ListRow::new(name)
                            .lead("ok", Tone::Good)
                            .selected(*picked == Some(i)),
                    )
                    .clicked()
                {
                    *picked = Some(i);
                }
            }
        });
    });
    h.get_by_label("Beta").click();
    h.run();
    assert_eq!(*h.state(), Some(1));
    assert_eq!(
        h.get_by_label("Beta").accesskit_node().toggled(),
        Some(Toggled::True)
    );
}

/// A sub-pane folds on a click of its header and unfolds again; the summary stays on the header
#[test]
fn sub_pane_folds() {
    let mut h = harness((), |ui, _| {
        SubPane::new("View")
            .summary("Copper · Normal")
            .show(ui, |ui| {
                ui.label("inside");
            });
    });
    h.get_by_label("inside");
    h.get_by_label("View").click();
    for _ in 0..20 {
        h.step();
    }
    assert!(h.query_by_label("inside").is_none());
    h.get_by_label("View").click();
    for _ in 0..20 {
        h.step();
    }
    h.get_by_label("inside");
}

/// A value that changes length moves nothing: the labels keep their column, and the facts settle at once (a grid
/// re-measured its columns for frames on end when a value grew)
#[test]
fn facts_settle_when_a_value_grows() {
    let mut h = harness(String::from("fp1:aaaa"), |ui, v| {
        Facts::new("t").show(ui, |f| {
            f.fact("Footprint", "Mixed_Pads", "");
            f.fact("Footprint_Review", v.as_str(), "");
        });
    });
    let x0 = h.get_by_label("fp1:aaaa").rect().left();
    *h.state_mut() = "fp1:aaaa, the same: reviewed and a good deal longer than before".into();
    h.run();
    let node = h.get_by_label_contains("the same: reviewed");
    assert_eq!(node.rect().left(), x0);
}

/// The + and − buttons step by `step`; a button at the range limit is disabled
#[test]
fn stepper_buttons_step_and_stop_at_limits() {
    let mut h = harness(1_i32, |ui, v| {
        ui.add(ScalarField::new(v).stepper(1.0).range(0.0..=2.0));
    });
    h.get_by_label("Increase").click();
    h.run();
    assert_eq!(*h.state(), 2);
    assert!(h.get_by_label("Increase").accesskit_node().is_disabled());
    h.get_by_label("Decrease").click();
    h.run();
    h.get_by_label("Decrease").click();
    h.run();
    assert_eq!(*h.state(), 0);
    assert!(h.get_by_label("Decrease").accesskit_node().is_disabled());
}

/// A focused field steps on the arrow keys; an unfocused one doesn't
#[test]
fn stepper_keys_need_focus() {
    let mut h = harness(5.0_f64, |ui, v| {
        ui.add(ScalarField::new(v).stepper(0.5).decimals(1));
    });
    h.key_press(egui::Key::ArrowUp);
    h.run();
    assert_eq!(*h.state(), 5.0);
    h.get_by_role(egui::accesskit::Role::Slider).focus();
    h.run();
    h.key_press(egui::Key::ArrowUp);
    h.run();
    assert_eq!(*h.state(), 5.5);
    h.key_press(egui::Key::ArrowDown);
    h.run();
    h.key_press(egui::Key::ArrowDown);
    h.run();
    assert_eq!(*h.state(), 4.5);
}

/// A disabled stepper doesn't step
#[test]
fn stepper_disabled_does_not_step() {
    let mut h = harness(1_i32, |ui, v| {
        ui.add(
            ScalarField::new(v)
                .stepper(1.0)
                .disabled_because(Some("locked")),
        );
    });
    h.get_by_label("Increase").click();
    h.run();
    assert_eq!(*h.state(), 1);
}
