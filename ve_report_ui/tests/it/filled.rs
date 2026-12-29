//! A report an agent filled in: its words are marked, the person's stay, and a change stops a click on its way.

use egui::accesskit::Role;
use egui::{Theme, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ve_report_ui::{Draft, Filled, FilledBox, Off, Request, WORDS, Way, Ways};
use vhrd_report::{Body, Kind, Part, read};

use crate::support::{Window, all_ways, click, draft, holds, save, tall, type_into, window};

fn filled(title: &str, seen: &str) -> Filled {
    let named = |id: &str, name: &str, text: &str| FilledBox {
        id: id.to_owned(),
        name: name.to_owned(),
        text: text.to_owned(),
    };
    Filled {
        by: "Claude".to_owned(),
        title: title.to_owned(),
        boxes: vec![
            named("seen", "What came instead", seen),
            named("guess", "Likely cause, a guess", ""),
        ],
    }
}

/// A window with a filled report, its wait over.
fn opened() -> Window {
    let mut draft = draft();
    draft.fill(filled("The view is empty", "no curve"));
    let mut h = tall(draft);
    wait(&mut h);
    h
}

/// Lets more than two seconds pass.
fn wait(h: &mut Window) {
    // the harness counts a quarter of a second a step
    h.run_steps(10);
}

fn words(h: &mut Window) -> String {
    let report = read(save(h).bytes()).expect("a report");
    let part = report.parts.into_iter().find(|part| part.id == WORDS);
    match part.expect("the words").body {
        Body::Text(text) => text,
        other => panic!("text, not {other:?}"),
    }
}

#[test]
fn filled_words_are_marked_and_leave_under_their_names() {
    let mut h = opened();
    let marks = h.query_all_by_label_contains("Written by Claude").count();
    assert_eq!(marks, 2, "the title and the one box with words");
    assert!(h.query_by_label("Likely cause, a guess").is_none(), "empty");
    let words = words(&mut h);
    assert_eq!(
        words,
        "The view is empty\n\nTitle written by Claude\n\nWhat came instead (written by Claude):\nno curve"
    );
}

#[test]
fn a_second_fill_leaves_what_the_person_changed() {
    let mut h = opened();
    type_into(&mut h, Role::TextInput, "Title", "!");
    let marks = h.query_all_by_label_contains("Written by Claude").count();
    assert_eq!(marks, 1, "the title is the person's now");
    let mine = words(&mut h);
    let title = mine.lines().next().expect("a title").to_owned();
    h.state_mut()
        .draft
        .fill(filled("Another title", "one curve"));
    h.run_steps(2);
    wait(&mut h);
    let words = words(&mut h);
    assert_eq!(
        words,
        format!("{title}\n\nWhat came instead (written by Claude):\none curve")
    );
}

/// The address of the issue that opens now, without its percent signs.
fn issue(h: &mut Window) -> String {
    click(h, Role::Button, "Open a GitHub issue");
    let Some(Request::Issue { address, .. }) = h.state_mut().requests.pop() else {
        panic!("an issue");
    };
    let mut bytes = Vec::new();
    let mut rest = address.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        let hex = after
            .get(..2)
            .filter(|_| *first == b'%')
            .and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        bytes.push(hex.unwrap_or(*first));
        rest = if hex.is_some() { &after[2..] } else { after };
    }
    String::from_utf8(bytes).expect("a text")
}

#[test]
fn filled_words_stay_text_in_an_issue_and_the_persons_are_as_typed() {
    let mut draft = draft();
    let seen = "```\n<!-- fixes #1 --> @ada\u{202e}";
    draft.fill(filled("Emp\u{200b}ty", seen));
    let mut h = tall(draft);
    wait(&mut h);
    type_into(&mut h, Role::MultilineTextInput, "Your words", "**often**");
    let address = issue(&mut h);
    assert!(address.contains("title=Emp\\u{200b}ty&"), "{address}");
    let body = "body=Title written by `Claude`\n\n\
        What came instead (written by `Claude`):\n\
        ````text\n```\n<!-- fixes #1 --> @ada\\u{202e}\n````\n\n\
        **often**\n\n- demo: 1.2.0";
    assert!(address.contains(body), "{address}");

    // one letter of the person's makes none of the rest theirs
    type_into(&mut h, Role::MultilineTextInput, "What came instead", "!");
    let address = issue(&mut h);
    assert!(
        address.contains("What came instead:\n````text\n"),
        "{address}"
    );
}

#[test]
fn a_change_out_of_sight_stops_every_way_until_it_was_on_the_screen() {
    let lines = (0..400).map(|n| format!("line number {n}")).collect();
    let log = Part::new("long", "Long", Kind::Plain, Body::Lines(lines));
    let mut h = window(
        draft().with_part(log),
        all_ways(),
        vec2(700.0, 600.0),
        Theme::Dark,
    );
    let wheel = |h: &mut Window, by: f32| {
        h.hover_at(egui::pos2(300.0, 200.0));
        h.event(egui::Event::MouseWheel {
            source: egui::MouseWheelSource::Wheel,
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, by),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(60);
    };
    let is_off = |h: &Window| {
        let button = h.get_by_role_and_label(Role::Button, "Save as a file…");
        button.accesskit_node().is_disabled()
    };
    wheel(&mut h, -1.0e6);
    assert!(!is_off(&h));
    h.state_mut().draft.fill(filled("Another title", "x"));
    h.run_steps(60);
    assert!(is_off(&h), "nobody saw it");
    assert!(
        h.query_all_by_label_contains("What happened changed")
            .next()
            .is_some(),
        "it says where to look"
    );
    assert!(h.state_mut().draft.ask(Way::Save, &all_ways()).is_err());
    wheel(&mut h, 1.0e6);
    wait(&mut h);
    assert!(!is_off(&h), "it was on the screen");
}

#[test]
fn a_change_under_the_click_stops_it() {
    let mut h = opened();
    h.state_mut().draft.fill(filled("Another title", "x"));
    h.run_steps(2);
    let button = h.get_by_role_and_label(Role::Button, "Save as a file…");
    assert!(button.accesskit_node().is_disabled(), "just changed");
    h.get_by_role_and_label(Role::Button, "Save as a file…")
        .click();
    h.run_steps(4);
    assert!(h.state().requests.is_empty(), "nothing leaves");
    wait(&mut h);
    assert!(holds(&save(&mut h), b"Another title"));
}

#[test]
fn a_part_set_again_keeps_the_lines_taken_out_and_stays_off() {
    let log = |lines: &[&str]| {
        let lines = lines.iter().map(|line| (*line).to_owned()).collect();
        Part::new("log", "Last log lines", Kind::Plain, Body::Lines(lines))
    };
    let mut h = tall(draft());
    click(&mut h, Role::CheckBox, "log secret two");
    let same = log(&["log one", "log secret two", "log three"]);
    h.state_mut().draft.set_part(same);
    assert!(!holds(&save(&mut h), b"secret"), "still taken out");
    assert!(h.state_mut().draft.switch("log", false));
    h.state_mut().draft.set_part(log(&["log four"]));
    h.run_steps(2);
    wait(&mut h);
    assert!(!holds(&save(&mut h), b"log four"), "the part was off");
}

#[test]
fn a_filled_report_asks_for_nothing_by_itself() {
    let h = opened();
    let asked = |request: &Request| !matches!(request, Request::Picture(_));
    assert!(!h.state().requests.iter().any(asked));
    let empty = Draft::new(crate::support::app(), vhrd_report::UtcSeconds(0));
    assert!(empty.report().parts.is_empty());
}

#[test]
fn a_way_asked_for_is_off_as_its_button_is() {
    let ways = Ways {
        private: Err(Off::NoInbox),
        ..all_ways()
    };
    let mut h = tall(draft());
    h.state_mut().draft.fill(filled("The view is empty", ""));
    h.run_steps(1);
    let draft = &mut h.state_mut().draft;
    assert!(draft.ask(Way::Save, &ways).is_err(), "just changed");
    wait(&mut h);
    let draft = &mut h.state_mut().draft;
    let refused = draft.ask(Way::Send, &ways).expect_err("no inbox");
    assert!(!refused.is_empty());
    match draft.ask(Way::Issue, &ways) {
        Ok(Request::Issue { address, .. }) => assert!(address.contains("example/app"), "{address}"),
        other => panic!("an issue, not {other:?}"),
    }
    match draft.ask(Way::Save, &ways) {
        Ok(Request::Save(report)) => assert!(holds(&report, b"The view is empty")),
        other => panic!("a file, not {other:?}"),
    }
}

#[test]
fn it_has_words_of_the_persons_own_once_they_wrote_some() {
    let mut draft = draft();
    draft.fill(filled("The view is empty", ""));
    let mut h = tall(draft);
    assert!(
        !h.state().draft.has_own_words(),
        "what was filled in is not theirs"
    );
    type_into(&mut h, Role::TextInput, "Title", " in XY");
    assert!(h.state().draft.has_own_words());
}
