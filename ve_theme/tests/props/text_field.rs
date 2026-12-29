//! The text field (THM-48) driven as a person would: typing and Enter commits, Escape takes the text back, a click
//! elsewhere commits, a new value underneath leaves the draft alone, a refused text stays as a draft, a disabled
//! field takes no text and says why.

use egui::accesskit::Role;
use egui::{Key, Modifiers, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::props::TextField;

/// The value the caller keeps, and what the field gave back.
#[derive(Default)]
struct Seen {
    value: String,
    committed: Vec<String>,
    taken_back: usize,
    /// Refuse every commit: the text should stay as a draft.
    refuse: bool,
    disabled: Option<&'static str>,
}

fn harness(value: &str) -> Harness<'static, Seen> {
    let state = Seen {
        value: value.to_owned(),
        ..Seen::default()
    };
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(320.0, 120.0))
        .with_theme(Theme::Dark)
        .build_ui_state(
            |ui, s: &mut Seen| {
                let r = TextField::new(&s.value)
                    .label("Name")
                    .id_salt("name")
                    .tooltip("The bench's name")
                    .disabled_because(s.disabled)
                    .trim()
                    .show(ui);
                s.taken_back += usize::from(r.taken_back);
                if let Some(text) = r.committed.clone() {
                    s.committed.push(text.clone());
                    if s.refuse {
                        r.refuse(ui.ctx());
                    } else {
                        s.value = text;
                    }
                }
                // a second control to click away to
                ui.button("Elsewhere").on_hover_text("Takes the focus");
            },
            state,
        );
    h.run();
    h
}

/// Focuses the field, selects its text and types `text` in its place.
fn type_over(h: &mut Harness<'_, Seen>, text: &str) {
    h.get_by_label("Name").focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_label("Name").type_text(text);
    h.run();
}

fn shown(h: &Harness<'_, Seen>) -> String {
    let node = h.get_by_label("Name");
    assert_eq!(node.accesskit_node().role(), Role::TextInput);
    node.accesskit_node().value().unwrap_or_default().to_owned()
}

#[test]
fn typing_and_enter_commits_once() {
    let mut h = harness("bench left");
    type_over(&mut h, "  bench right ");
    assert!(
        h.state().committed.is_empty(),
        "nothing is set while typing"
    );
    assert_eq!(h.state().value, "bench left");
    h.key_press(Key::Enter);
    h.run();
    h.run();
    assert_eq!(h.state().committed, ["bench right"], "trimmed, once");
    assert_eq!(h.state().value, "bench right");
    assert_eq!(shown(&h), "bench right");
}

#[test]
fn escape_takes_the_text_back() {
    let mut h = harness("bench left");
    type_over(&mut h, "oops");
    assert_eq!(shown(&h), "oops");
    h.key_press(Key::Escape);
    h.run();
    h.run();
    assert!(h.state().committed.is_empty(), "nothing set");
    assert_eq!(h.state().taken_back, 1);
    assert_eq!(shown(&h), "bench left", "the value is back");
}

#[test]
fn a_click_elsewhere_commits() {
    let mut h = harness("bench left");
    type_over(&mut h, "rig a");
    h.get_by_label("Elsewhere").click();
    h.run();
    h.run();
    assert_eq!(h.state().committed, ["rig a"]);
    assert_eq!(h.state().value, "rig a");
}

#[test]
fn the_same_text_commits_nothing() {
    let mut h = harness("bench left");
    type_over(&mut h, "bench left");
    h.key_press(Key::Enter);
    h.run();
    assert!(h.state().committed.is_empty(), "{:?}", h.state().committed);
}

#[test]
fn a_new_value_underneath_leaves_the_draft_alone() {
    let mut h = harness("bench left");
    type_over(&mut h, "half typ");
    // the device was read again and says something else
    h.state_mut().value = "renamed elsewhere".to_owned();
    h.run();
    h.run();
    assert_eq!(shown(&h), "half typ", "the draft stays as typed");
    h.get_by_label("Name").type_text("ed");
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().committed, ["half typed"]);
    assert_eq!(h.state().value, "half typed");
}

#[test]
fn a_refused_text_stays_as_a_draft_until_escape() {
    let mut h = harness("8");
    h.state_mut().refuse = true;
    type_over(&mut h, "x");
    h.key_press(Key::Enter);
    h.run();
    h.run();
    assert_eq!(h.state().committed, ["x"], "committed once");
    assert_eq!(h.state().value, "8", "the caller did not take it");
    assert_eq!(shown(&h), "x", "kept to be fixed");
    h.run();
    assert_eq!(
        h.state().committed.len(),
        1,
        "not committed again by itself"
    );
    h.get_by_label("Name").focus();
    h.run();
    h.key_press(Key::Escape);
    h.run();
    h.run();
    assert_eq!(shown(&h), "8", "Escape takes it back");
}

#[test]
fn a_disabled_field_takes_no_text_and_says_why() {
    let mut h = harness("bench left");
    h.state_mut().disabled = Some("The variable BENCH_NAME sets it");
    h.run();
    assert!(h.get_by_label("Name").accesskit_node().is_disabled());
    h.get_by_label("Name").hover();
    h.run();
    h.get_by_label_contains("The variable BENCH_NAME sets it");
    assert_eq!(shown(&h), "bench left");
}
