//! The parts and their switches, and that what leaves is what is shown.

use egui::accesskit::Role;
use egui::{Theme, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ve_report_ui::{CONTACT, Draft, Off, Request, VERSIONS, WORDS, Ways};
use vhrd_report::limits::TEXT_BYTES_MAX;
use vhrd_report::{Body, Kind, Part, UtcSeconds, read};

use crate::support::{all_ways, app, click, draft, holds, save, tall, type_into, window};

#[test]
fn a_part_that_is_off_is_not_in_the_packed_bytes() {
    let mut h = tall(draft());
    let report = save(&mut h);
    assert!(holds(&report, b"a capture was running"));
    click(&mut h, Role::CheckBox, "Context");
    h.get_by_label_contains("a capture was running");
    let report = save(&mut h);
    assert!(!holds(&report, b"a capture was running"));
    assert!(!holds(&report, b"Context"), "nor its name");
    assert!(holds(&report, b"log three"), "the others stay");
}

#[test]
fn a_line_goes_out_with_a_click_and_comes_back_with_another() {
    let mut h = tall(draft());
    click(&mut h, Role::CheckBox, "log secret two");
    h.get_by_label_contains("3 lines, 1 taken out");
    let report = save(&mut h);
    assert!(!holds(&report, b"secret"));
    assert!(holds(&report, b"log one") && holds(&report, b"log three"));
    click(&mut h, Role::CheckBox, "log secret two");
    assert!(holds(&save(&mut h), b"log secret two"));
}

#[test]
fn a_long_log_is_shown_to_its_last_line() {
    let lines = (0..8000).map(|n| format!("line number {n}")).collect();
    let log = Part::new("log", "Log", Kind::Plain, Body::Lines(lines));
    let long = Draft::new(app(), UtcSeconds(0)).with_part(log);
    let mut h = window(long, all_ways(), vec2(700.0, 600.0), Theme::Dark);
    assert!(h.query_by_label("line number 7999").is_none(), "below");
    h.hover_at(egui::pos2(300.0, 200.0));
    h.event(egui::Event::MouseWheel {
        source: egui::MouseWheelSource::Wheel,
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -1.0e6),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(60);
    h.get_by_label("line number 7999");
}

#[test]
fn the_words_and_the_contact_leave_as_typed() {
    let mut h = tall(draft());
    let report = read(save(&mut h).bytes()).expect("a report");
    assert!(
        !report
            .parts
            .iter()
            .any(|p| p.id == WORDS || p.id == CONTACT),
        "empty boxes are no parts"
    );
    assert!(!h.state().draft.has_own_words());
    type_into(&mut h, Role::TextInput, "Your address", "me@example.org");
    assert!(
        h.state().draft.has_own_words(),
        "how to reach them is theirs too"
    );
    type_into(&mut h, Role::TextInput, "Title", "It stops");
    type_into(
        &mut h,
        Role::MultilineTextInput,
        "Your words",
        "after a minute",
    );
    let report = save(&mut h);
    assert!(!holds(&report, b"me@example.org"), "off at first");
    click(&mut h, Role::CheckBox, "How to reach you");
    let report = read(save(&mut h).bytes()).expect("a report");
    let body = |id: &str| {
        let part = report.parts.iter().find(|p| p.id == id);
        part.expect("the part").body.clone()
    };
    assert_eq!(body(WORDS), Body::Text("It stops\n\nafter a minute".into()));
    assert_eq!(body(CONTACT), Body::Text("me@example.org".into()));
}

#[test]
fn typed_characters_without_a_shape_are_shown_below() {
    let mut h = tall(draft());
    type_into(&mut h, Role::TextInput, "Title", "a\u{200b}b");
    h.get_by_label_contains("a\\u{200b}b");
}

#[test]
fn an_issue_carries_the_title_the_words_and_the_versions_only() {
    let mut h = tall(draft());
    type_into(&mut h, Role::TextInput, "Title", "Stops");
    type_into(&mut h, Role::MultilineTextInput, "Your words", "often");
    click(&mut h, Role::Button, "Open a GitHub issue");
    let Some(Request::Issue { report, address }) = h.state_mut().requests.pop() else {
        panic!("an issue");
    };
    assert_eq!(
        address,
        "https://github.com/example/app/issues/new?title=Stops&body=often%0A%0A-%20demo%3A%201.2.0%0A-%20system%3A%20Linux"
    );
    assert!(holds(&report, b"log three"), "the file has all of it");

    click(&mut h, Role::CheckBox, "What happened");
    click(&mut h, Role::CheckBox, "Versions");
    click(&mut h, Role::Button, "Open a GitHub issue");
    let Some(Request::Issue { report, address }) = h.state_mut().requests.pop() else {
        panic!("an issue");
    };
    assert_eq!(
        address,
        "https://github.com/example/app/issues/new?title=&body="
    );
    let parts = read(report.bytes()).expect("a report").parts;
    assert!(!parts.iter().any(|p| p.id == VERSIONS || p.id == WORDS));
}

#[test]
fn a_way_that_is_off_says_why_and_takes_no_click() {
    let ways = Ways {
        issue: Err(Off::Because("the source is not public.".to_owned())),
        private: Err(Off::NoInbox),
        file: Ok(()),
    };
    let mut h = window(draft(), ways, crate::support::TALL, Theme::Light);
    h.get_by_label_contains("Off: there is no inbox for private reports yet");
    h.get_by_label("Off: the source is not public.");
    for label in ["Send privately", "Open a GitHub issue"] {
        let button = h.get_by_role_and_label(Role::Button, label);
        assert!(button.accesskit_node().is_disabled(), "{label}");
        click(&mut h, Role::Button, label);
    }
    assert!(h.state().requests.is_empty());
    h.get_by_role_and_label(Role::Button, "Send privately")
        .hover();
    h.run_steps(60);
    assert_eq!(
        h.query_all_by_label_contains("there is no inbox for private reports yet")
            .count(),
        2,
        "in the text and in the tooltip"
    );
}

#[test]
fn with_every_part_off_nothing_can_leave() {
    let mut h = tall(draft());
    for part in ["Context", "Versions", "Last log lines"] {
        click(&mut h, Role::CheckBox, part);
    }
    assert_eq!(
        h.query_all_by_label_contains("Off: nothing is in the report")
            .count(),
        3
    );
    click(&mut h, Role::Button, "Save as a file…");
    assert!(h.state().requests.is_empty());
}

#[test]
fn a_part_over_its_limit_is_named_and_nothing_leaves() {
    let big = Part::new(
        "big",
        "Big",
        Kind::Plain,
        Body::Text("x".repeat(TEXT_BYTES_MAX + 1)),
    );
    let ways = all_ways();
    let mut h = window(
        draft().with_part(big),
        ways,
        vec2(900.0, 700.0),
        Theme::Dark,
    );
    click(&mut h, Role::Button, "Save as a file…");
    assert!(h.state().requests.is_empty());
    h.get_by_label_contains("nothing left: part big: its text has");
}

#[test]
fn what_came_of_the_file_is_said() {
    let mut h = tall(draft());
    h.state_mut().draft.not_saved("the disk is full");
    h.run_steps(2);
    h.get_by_label_contains("Not saved: the disk is full");
    save(&mut h);
    h.state_mut().draft.saved("/home/demo/report.zip");
    h.run_steps(2);
    h.get_by_label("Saved as /home/demo/report.zip");
    assert!(h.query_by_label_contains("Not saved").is_none());
}

#[test]
fn in_a_narrow_window_the_ways_are_at_the_end_of_the_parts() {
    let mut h = window(draft(), all_ways(), vec2(340.0, 1600.0), Theme::Dark);
    let log = h.get_by_label("log three").rect();
    let issue = h.get_by_label("Open a GitHub issue").rect();
    let file = h.get_by_label("Save as a file…").rect();
    assert!(log.bottom() < issue.top() && issue.bottom() < file.top());
    assert!(file.right() <= 340.0, "{file}");
    save(&mut h);
}
