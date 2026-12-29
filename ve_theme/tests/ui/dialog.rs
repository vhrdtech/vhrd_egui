//! The dialog (THM-53) as a person uses it: a button answers, a button that is off says why and answers nothing,
//! Enter takes the primary button, Escape and a click outside dismiss; and its look in both themes (snapshots
//! `dialog_{dark,light}`; after an intended change: `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test ui dialog`).

use egui::{Key, Theme, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use ve_theme::{ActionButton, Dialog, DialogOutcome, Tokens};

const TITLE: &str = "Import take-3.wav";
const BUSY: &str = "The track refuses the file: it holds two channels";

/// The answers of the dialog's two buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Import {
    Skip,
    Go,
}

/// What the test sets and how the dialog closed.
#[derive(Default)]
struct State {
    blocked: bool,
    closed: Option<DialogOutcome<Import>>,
}

/// The dialog over a window, shown until it closes.
fn harness(theme: Theme) -> Harness<'static, State> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(560.0, 300.0))
        .with_theme(theme)
        .build_ui_state(
            move |ui, s: &mut State| {
                let ctx = ui.ctx().clone();
                let bg = Tokens::of(&ctx, theme).colors.bg;
                ui.painter().rect_filled(ctx.viewport_rect(), 0.0, bg);
                ui.label("The work under the dialog");
                if s.closed.is_some() {
                    return;
                }
                let why = s.blocked.then_some(BUSY);
                s.closed = Dialog::new("import", TITLE).show(&ctx, |ui, answers| {
                    ui.label("Where the file goes: onto the sound track, after its end.");
                    answers.button(
                        ActionButton::new("Don't import", "Leaves the file unread"),
                        Import::Skip,
                    );
                    answers.button(
                        ActionButton::new("Import", "Reads the file")
                            .primary()
                            .disabled_because(why),
                        Import::Go,
                    );
                });
            },
            State::default(),
        );
    h.run();
    h
}

#[test]
fn a_button_answers_and_an_off_one_says_why() {
    let mut h = harness(Theme::Dark);
    assert!(h.query_by_label(TITLE).is_some(), "the title heads it");
    h.state_mut().blocked = true;
    h.run();
    let import = h.get_by_label("Import");
    assert!(
        import.accesskit_node().is_disabled(),
        "off while the track refuses"
    );
    import.hover();
    h.run();
    assert!(
        h.query_by_label_contains(BUSY).is_some(),
        "the reason on hover"
    );
    h.get_by_label("Import").click();
    h.run();
    assert_eq!(h.state().closed, None, "an off button answers nothing");
    h.get_by_label("Don't import").click();
    h.run();
    assert_eq!(h.state().closed, Some(DialogOutcome::Answer(Import::Skip)));
    assert!(h.query_by_label(TITLE).is_none(), "gone once answered");
}

#[test]
fn enter_takes_the_primary_button_only_while_it_is_on() {
    let mut h = harness(Theme::Dark);
    h.state_mut().blocked = true;
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().closed, None, "the primary button is off");
    h.state_mut().blocked = false;
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().closed, Some(DialogOutcome::Answer(Import::Go)));
}

/// A Save is the answer of Enter while it is on, and looks like the plain button it is.
#[test]
fn enter_takes_a_plain_save_that_is_not_red() {
    #[derive(Default)]
    struct Saving {
        blocked: bool,
        closed: Option<DialogOutcome<&'static str>>,
    }
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(560.0, 300.0))
        .with_theme(Theme::Dark)
        .build_ui_state(
            |ui, s: &mut Saving| {
                if s.closed.is_some() {
                    return;
                }
                let ctx = ui.ctx().clone();
                s.closed = Dialog::new("save", "Save the take?").show(&ctx, |_, answers| {
                    answers.button(
                        ActionButton::new("Discard", "The take is lost")
                            .danger()
                            .takes_enter(),
                        "discard",
                    );
                    answers.button(
                        ActionButton::new("Save", "Writes the file")
                            .takes_enter()
                            .disabled_because(s.blocked.then_some(BUSY)),
                        "save",
                    );
                });
            },
            Saving {
                blocked: true,
                closed: None,
            },
        );
    h.run();
    assert!(h.get_by_label("Save").accesskit_node().is_disabled());
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().closed, None, "Save is off, Discard never answers");
    h.state_mut().blocked = false;
    h.run();
    assert!(!h.get_by_label("Save").accesskit_node().is_disabled());
    let red = Tokens::of(&h.ctx, Theme::Dark).colors.primary;
    assert!(
        !crate::red_marks::fills(&h).iter().any(|(_, c)| *c == red),
        "Save is not filled"
    );
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().closed, Some(DialogOutcome::Answer("save")));
}

#[test]
fn escape_or_a_click_outside_dismisses() {
    let mut h = harness(Theme::Dark);
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(h.state().closed, Some(DialogOutcome::Dismissed));

    let mut h = harness(Theme::Dark);
    h.event(egui::Event::PointerMoved(pos2(8.0, 8.0)));
    h.event(egui::Event::PointerButton {
        pos: pos2(8.0, 8.0),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: pos2(8.0, 8.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run();
    assert_eq!(h.state().closed, Some(DialogOutcome::Dismissed));
}

#[test]
fn the_dialog_in_both_themes() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dialog_dark"), (Theme::Light, "dialog_light")] {
        let mut h = harness(theme);
        let scrim = Tokens::of(&h.ctx, theme).colors.scrim;
        assert!(scrim.a() > 0, "the scrim covers the work");
        h.run();
        results.add(h.try_snapshot(name));
    }
}
