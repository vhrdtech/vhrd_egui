//! A report from outside: the sender's words as plain text.

use egui::accesskit::Role;
use egui::{OutputCommand, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ve_report_ui::Outside;
use vhrd_report::{Body, Kind, Part, Report, UtcSeconds, pack, read};

use crate::support::{app, field, png};

pub fn report() -> Report {
    let part = |id: &str, title: &str, body| Part::new(id, title, Kind::Plain, body);
    Report {
        app: app(),
        time: UtcSeconds(1_798_136_405),
        parts: vec![
            part(
                "words",
                "What happened",
                Body::Text("see https://example.org/x\nturned \u{202e}around".to_owned()),
            ),
            part(
                "log",
                "Last log lines",
                Body::Lines(vec![
                    "\u{1b}[31mred".to_owned(),
                    "[docs](https://example.org/y)".to_owned(),
                ]),
            ),
            part(
                "versions",
                "Versions",
                Body::Fields(vec![field("demo", "1.2.0")]),
            ),
            part("picture", "Picture", Body::Png(png(64, 32, [40, 90, 160]))),
            part(
                "own",
                "Capture",
                Body::Own {
                    bytes: vec![1, 2, 3],
                    text: "three samples".to_owned(),
                },
            ),
        ],
    }
}

pub fn window(report: Report, theme: Theme) -> Harness<'static, Outside> {
    let mut h = Harness::builder()
        // No font has the pictures of control characters (U+241B); a box stands for them.
        .allow_missing_glyphs()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(700.0, 900.0))
        .with_theme(theme)
        .build_ui_state(
            |ui, outside: &mut Outside| outside.show(ui),
            Outside::new(report),
        );
    h.run_steps(4);
    h
}

#[test]
fn it_says_who_wrote_it_and_its_version_and_time_are_claims() {
    let file = pack(&report()).expect("a file");
    let h = window(read(file.bytes()).expect("a report"), Theme::Dark);
    h.get_by_label_contains("From outside: everything here was written by the sender");
    h.get_by_label("It says it was made by demo 1.2.0 (a1b2c3d) on 2026-12-24 18:20:05 UTC.");
    h.get_by_label_contains("three samples");
    h.get_by_label("Picture, 64 × 32 pixels");
}

#[test]
fn an_address_in_it_is_text_and_a_click_opens_nothing() {
    let mut h = window(report(), Theme::Dark);
    assert_eq!(h.query_all_by_role(Role::Link).count(), 0);
    for label in ["https://example.org/x", "https://example.org/y"] {
        let text = h.get_by_label_contains(label);
        assert_eq!(text.accesskit_node().role(), Role::Label);
        text.click();
        h.step();
        let commands = &h.output().platform_output.commands;
        assert!(
            !commands
                .iter()
                .any(|c| matches!(c, OutputCommand::OpenUrl(_))),
            "{commands:?}"
        );
    }
}

#[test]
fn hidden_characters_show_even_if_the_report_was_not_read_from_a_file() {
    let h = window(report(), Theme::Dark);
    h.get_by_label_contains("turned \\u{202e}around");
    h.get_by_label("\u{241b}[31mred");
}

#[test]
fn nothing_in_it_can_be_changed() {
    let h = window(report(), Theme::Dark);
    for role in [Role::CheckBox, Role::TextInput, Role::MultilineTextInput] {
        assert_eq!(h.query_all_by_role(role).count(), 0, "{role:?}");
    }
}

#[test]
fn a_part_is_copied_as_it_is_shown() {
    let mut h = window(report(), Theme::Dark);
    let copy = h.get_all_by_label("Copy").next().expect("the first part's");
    copy.click();
    h.step();
    let commands = &h.output().platform_output.commands;
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, OutputCommand::CopyText(text)
            if text == "see https://example.org/x\nturned \\u{202e}around\n")),
        "{commands:?}"
    );
}

#[test]
fn a_picture_that_is_none_says_so() {
    let mut broken = report();
    let mut file = png(64, 32, [1, 2, 3]);
    file.truncate(45);
    for (part, bytes) in broken.parts.iter_mut().zip([file, b"GIF89a".to_vec()]) {
        part.body = Body::Png(bytes);
    }
    let h = window(broken, Theme::Light);
    assert_eq!(
        h.query_all_by_label_contains("The picture cannot be shown")
            .count(),
        2
    );
}
