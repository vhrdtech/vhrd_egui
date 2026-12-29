//! The tag field (THM-31) driven as a person would: type and press Enter, type a comma, paste a list, remove
//! with × and with two Backspaces, a refused tag that says why, a suggestion picked by keys and by click, a
//! disabled field; and a field of many tags wrapping onto rows, pixel-compared (`tag_field_rows.png`).

use egui::accesskit::Role;
use egui::{Event, Key, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::props::TagField;

use super::harness;

fn tags(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

fn field(start: &[&str]) -> Harness<'static, Vec<String>> {
    harness(tags(start), |ui, tags| {
        ui.add(TagField::new("tags", tags).max_tags(4).max_chars(10));
    })
}

/// A click into the field, then two frames so the editor has focus.
fn focus(h: &mut Harness<'static, Vec<String>>) {
    h.get_by_role(Role::TextInput).click();
    h.run();
    h.run();
}

/// Enter adds the typed text; a comma adds what comes before it and keeps typing after it
#[test]
fn tag_field_enter_and_comma_add() {
    let mut h = field(&[]);
    focus(&mut h);
    h.get_by_role(Role::TextInput).type_text("dev");
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state(), &tags(&["dev"]));
    h.get_by_role(Role::TextInput).type_text("gui, da");
    h.run();
    assert_eq!(h.state(), &tags(&["dev", "gui"]));
    h.get_by_role(Role::TextInput).type_text("sh");
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state(), &tags(&["dev", "gui", "dash"]));
    h.get_by_label("dash");
}

/// A paste of a list adds every piece at once
#[test]
fn tag_field_paste_splits() {
    let mut h = field(&["dev"]);
    focus(&mut h);
    h.event(Event::Paste("gui, dash\nops".to_owned()));
    h.run();
    h.run();
    assert_eq!(h.state(), &tags(&["dev", "gui", "dash", "ops"]));
}

/// × removes its chip; Backspace on the empty editor first marks the last chip and says so, the second removes it
#[test]
fn tag_field_removes_by_cross_and_two_backspaces() {
    let mut h = field(&["dev", "gui", "dash"]);
    h.get_by_label("Remove gui").click();
    h.run();
    assert_eq!(h.state(), &tags(&["dev", "dash"]));
    focus(&mut h);
    h.key_press(Key::Backspace);
    h.run();
    assert_eq!(
        h.state(),
        &tags(&["dev", "dash"]),
        "one Backspace only marks"
    );
    h.get_by_label("Backspace again removes \"dash\"; Esc keeps it");
    h.key_press(Key::Backspace);
    h.run();
    assert_eq!(h.state(), &tags(&["dev"]));
}

/// Typing after the mark keeps the chip
#[test]
fn tag_field_typing_unmarks() {
    let mut h = field(&["dev"]);
    focus(&mut h);
    h.key_press(Key::Backspace);
    h.run();
    h.get_by_role(Role::TextInput).type_text("g");
    h.run();
    h.key_press(Key::Backspace);
    h.run();
    h.key_press(Key::Backspace);
    h.run();
    assert_eq!(
        h.state(),
        &tags(&["dev"]),
        "the Backspaces ate the typed g, then marked dev"
    );
}

/// A refused tag stays typed and the line under the field says why, until the text changes
#[test]
fn tag_field_refusal_says_why() {
    let mut h = field(&["Dev"]);
    focus(&mut h);
    h.get_by_role(Role::TextInput).type_text("dev");
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state(), &tags(&["Dev"]));
    h.get_by_label("\"dev\" not added: already there as \"Dev\"");
    h.get_by_role(Role::TextInput).type_text("ops");
    h.run();
    assert!(
        h.query_by_label("\"dev\" not added: already there as \"Dev\"")
            .is_none(),
        "the line goes once the text is edited"
    );
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state(), &tags(&["Dev", "devops"]));
    h.get_by_role(Role::TextInput).type_text("a, b, c");
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state(), &tags(&["Dev", "devops", "a", "b"]));
    h.get_by_label("\"c\" not added: the field holds 4 tags at most");
}

fn suggesting() -> Harness<'static, Vec<String>> {
    harness(tags(&["gui"]), |ui, tags| {
        ui.add(TagField::new("tags", tags).suggestions(["firmware", "fw-tools", "gui", "docs"]));
    })
}

/// Arrows pick a suggestion and Enter adds it as it is written
#[test]
fn tag_field_suggestion_by_keys() {
    let mut h = suggesting();
    focus(&mut h);
    h.get_by_role(Role::TextInput).type_text("fw");
    h.run();
    h.run();
    h.get_by_label("fw-tools");
    h.get_by_label("firmware");
    h.key_press(Key::ArrowDown);
    h.run();
    h.key_press(Key::ArrowDown);
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state(), &tags(&["gui", "firmware"]));
}

/// A click on a suggestion adds it; tags already there are not offered
#[test]
fn tag_field_suggestion_by_click() {
    let mut h = suggesting();
    focus(&mut h);
    h.get_by_role(Role::TextInput).type_text("u");
    h.run();
    h.run();
    assert_eq!(
        h.query_all_by_label("gui").count(),
        1,
        "the chip only: a tag is not offered"
    );
    h.get_by_label("Tags: gui");
    h.key_press(Key::Backspace);
    h.run();
    h.get_by_role(Role::TextInput).type_text("do");
    h.run();
    h.run();
    h.get_by_label("docs").click();
    h.run();
    h.run();
    assert_eq!(h.state(), &tags(&["gui", "docs"]));
}

/// A disabled field keeps its chips, removes nothing and says why
#[test]
fn tag_field_disabled_says_why() {
    let mut h = harness(tags(&["release"]), |ui, tags| {
        ui.add(TagField::new("tags", tags).disabled_because(Some("the release is tagged")));
    });
    let cross = h.get_by_label("Remove release");
    assert!(cross.accesskit_node().is_disabled());
    cross.click();
    h.run();
    assert_eq!(h.state(), &tags(&["release"]));
    h.get_by_label("the release is tagged");
}

/// Many tags in a narrow field wrap onto rows and the field grows with them
#[test]
fn tag_field_rows_snapshot() {
    let words = [
        "dev",
        "gui",
        "dash",
        "firmware",
        "hardware",
        "docs",
        "ops",
        "theme",
        "a longer tag",
    ];
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(260.0, 160.0))
        .with_theme(Theme::Dark)
        .build_ui_state(
            |ui, (tags, height): &mut (Vec<String>, f32)| {
                let bg = ve_theme::Tokens::of(ui.ctx(), Theme::Dark).colors.bg;
                ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
                let r = ui.add(
                    TagField::new("rows", tags).category(|t| (t.len() % 3 == 0).then_some(t.len())),
                );
                *height = r.rect.height();
            },
            (tags(&words), 0.0),
        );
    h.run();
    h.run();
    let height = h.state().1;
    assert!(height >= 24.0 + 2.0 * 22.0, "three rows or more: {height}");
    assert_eq!((height - 24.0) % 22.0, 0.0, "each row adds 22 pt: {height}");
    h.snapshot("tag_field_rows");
}

/// The suggestion list under the field, its matched chars marked and the picked one filled
#[test]
fn tag_field_suggestions_snapshot() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(260.0, 160.0))
        .with_theme(Theme::Dark)
        .build_ui_state(
            |ui, tags: &mut Vec<String>| {
                let bg = ve_theme::Tokens::of(ui.ctx(), Theme::Dark).colors.bg;
                ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
                ui.add(
                    TagField::new("suggest", tags)
                        .suggestions(["firmware", "fw-tools", "hardware", "flow"]),
                );
            },
            tags(&["dev"]),
        );
    h.run();
    h.get_by_role(Role::TextInput).click();
    h.run();
    h.run();
    h.get_by_role(Role::TextInput).type_text("fw");
    h.run();
    h.key_press(Key::ArrowDown);
    h.run();
    h.run();
    h.snapshot("tag_field_suggestions");
}
