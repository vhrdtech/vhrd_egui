//! The parts used as a person uses them: by pointer, by keyboard and by a screen reader's names.

use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Shape, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ve_device::{
    Board, BoardPart, BoardPicture, Choice, ContactBox, Dip, Kind, Lane, LimitBar, Number,
    PanelButton, PanelCard, PanelLine, PlugContact, PlugFront, Section, State, Strip, StripSwitch,
    TextEntry, Tick, Value, WireSwitch, WordSwitch, sign,
};

/// What a control asked for over the frames of a test.
struct Asks<T> {
    state: State,
    asked: Vec<T>,
}

fn harness<T: 'static>(
    state: State,
    mut add: impl FnMut(&mut Ui, &State) -> Option<T> + 'static,
) -> Harness<'static, Asks<T>> {
    let start = Asks {
        state,
        asked: Vec::new(),
    };
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(400.0, 160.0))
        .build_ui_state(
            move |ui, asks: &mut Asks<T>| asks.asked.extend(add(ui, &asks.state)),
            start,
        );
    h.run_steps(3);
    h
}

fn wire(closed: Option<bool>, state: State) -> Harness<'static, Asks<bool>> {
    harness(state, move |ui, state| {
        WireSwitch::new("Plug VBUS", "Power to the device", closed)
            .state(state.clone())
            .show(ui)
            .wanted
    })
}

fn press<T>(h: &mut Harness<'_, Asks<T>>, key: Key) {
    h.key_press(key);
    h.run_steps(2);
}

/// Presses at `from`, moves to `to` and lets go there.
fn drag<T>(h: &mut Harness<'_, Asks<T>>, from: Pos2, to: Pos2) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for event in [
        Event::PointerMoved(from),
        button(from, true),
        Event::PointerMoved(from + (to - from) / 2.0),
        Event::PointerMoved(to),
        button(to, false),
    ] {
        h.event(event);
        h.step();
    }
    h.run_steps(2);
}

#[test]
fn a_click_on_a_switch_asks_and_changes_nothing() {
    let mut h = wire(Some(false), State::Ready);
    h.get_by_label("Plug VBUS").click();
    h.run_steps(3);
    assert_eq!(h.state().asked, [true]);
    let switch = h.get_by_label("Plug VBUS");
    assert_eq!(switch.accesskit_node().role(), Role::Switch);
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::False));
    assert_eq!(switch.value().as_deref(), Some("off"));
}

#[test]
fn a_switch_takes_no_request_while_it_cannot_be_used() {
    for state in [
        State::switching(true),
        State::unread("Not read yet"),
        State::not_now("The PD source drives it"),
        State::gone("Not on USB"),
    ] {
        let mut h = wire(Some(false), state.clone());
        h.get_by_label("Plug VBUS").click();
        h.run_steps(3);
        assert_eq!(h.state().asked, [], "{state:?}");
        assert!(h.get_by_label("Plug VBUS").accesskit_node().is_disabled());
    }
}

#[test]
fn a_tripped_switch_can_be_tried_again() {
    let mut h = wire(Some(false), State::trouble("tripped", "Over-current"));
    h.get_by_label("Plug VBUS").click();
    h.run_steps(3);
    assert_eq!(h.state().asked, [true]);
}

#[test]
fn a_switch_that_reports_nothing_offers_both() {
    let mut h = harness(State::Ready, |ui, _| {
        WordSwitch::new("Relay", "The load", None).show(ui).wanted
    });
    h.get_by_label("Relay").click();
    h.run_steps(3);
    assert_eq!(h.state().asked, []);
    h.get_by_label("Switch off").click();
    h.run_steps(3);
    assert_eq!(h.state().asked, [false]);
}

#[test]
fn the_reason_shows_on_hover() {
    let mut h = wire(Some(true), State::not_now("The PD source drives it"));
    h.get_by_label("Plug VBUS").hover();
    h.run_steps(80);
    assert!(h.query_by_label("Off: The PD source drives it").is_some());
    assert!(h.query_by_label("A click switches it off.").is_none());
}

#[test]
fn tab_and_enter_work_a_switch() {
    let mut h = wire(Some(true), State::Ready);
    press(&mut h, Key::Tab);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().asked, [false]);
}

fn limit_bar(limit: Option<f64>) -> Harness<'static, Asks<f64>> {
    harness(State::Ready, move |ui, state| {
        LimitBar::new("Limit", "Cuts above it", Kind::Current, 0.0..=2.0)
            .limit(limit)
            .width(200.0)
            .written(|a| Number::amps(Some(a)))
            .state(state.clone())
            .show(ui)
            .wanted
    })
}

#[test]
fn a_limit_is_dragged_and_asked_for_once() {
    let mut h = limit_bar(None);
    assert_eq!(h.get_by_label("Limit").value().as_deref(), Some("no limit"));
    let rect = h.get_by_label("Limit").rect();
    drag(&mut h, rect.right_center(), rect.center());
    let [amps] = h.state().asked[..] else {
        panic!("one request, not {:?}", h.state().asked);
    };
    assert!((amps - 1.0).abs() < 0.02, "{amps}");
}

#[test]
fn the_arrow_keys_move_a_limit_by_two_percent() {
    let mut h = limit_bar(Some(1.0));
    press(&mut h, Key::Tab);
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowDown);
    let asked: Vec<_> = h
        .state()
        .asked
        .iter()
        .map(|a| (a * 100.0).round())
        .collect();
    assert_eq!(asked, [104.0, 96.0]);
}

#[test]
fn a_dip_moves_on_a_logarithmic_scale() {
    let mut h = harness(State::Ready, |ui, _| {
        Dip::new("Off time", "How long", 0.1, 0.01..=100.0)
            .width(200.0)
            .show(ui)
            .wanted
    });
    assert_eq!(
        h.get_by_label("Off time").value().as_deref(),
        Some("100 ms")
    );
    let rect = h.get_by_label("Off time").rect();
    // the scale runs from 10 points after the left end to 6 before the right one
    let middle = Pos2::new(rect.left() + 10.0 + 92.0, rect.center().y);
    drag(&mut h, rect.left_center(), middle);
    assert!(
        (h.state().asked[0] - 1.0).abs() < 0.05,
        "{:?}",
        h.state().asked
    );
}

fn choice(picked: Option<usize>) -> Harness<'static, Asks<usize>> {
    harness(State::Ready, move |ui, state| {
        Choice::new("At power-on", "What the plug does", picked)
            .item("off", "No power")
            .item_off("on", "Set a limit first")
            .item("auto", "As before")
            .state(state.clone())
            .show(ui)
            .wanted
    })
}

#[test]
fn a_choice_asks_for_what_can_be_picked() {
    let mut h = choice(Some(0));
    for label in ["on", "off", "auto"] {
        h.get_by_label(label).click();
        h.run_steps(3);
    }
    assert_eq!(h.state().asked, [2]);
}

/// What is picked is turned round, without red, in every state that can be used; while the device is at it, not yet.
#[test]
fn what_is_picked_is_turned_round() {
    fn fills(shape: &Shape, out: &mut Vec<egui::Color32>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| fills(s, out)),
            Shape::Rect(r) => out.push(r.fill),
            _ => {}
        }
    }
    let busy = State::Busy {
        word: "saving".into(),
        share: None,
    };
    for (state, is_turned) in [(State::Ready, true), (busy, false)] {
        let h = harness::<()>(state, |ui, state| {
            let tile = ve_device::Tile::new("SWD", "Debug", ve_device::Kind::Sideband, &[]);
            ui.add(tile.picked(true).state(state.clone()));
            let _ = Choice::new("At power-on", "What the plug does", Some(0))
                .item("off", "No power")
                .item("auto", "As before")
                .state(state.clone())
                .show(ui);
            None
        });
        let tokens = ve_theme::Tokens::of(&h.ctx, h.ctx.theme());
        let mut seen = Vec::new();
        for clipped in &h.output().shapes {
            fills(&clipped.shape, &mut seen);
        }
        let turned = seen.iter().filter(|c| **c == tokens.turned().0).count();
        assert_eq!(turned, if is_turned { 2 } else { 0 });
        assert!(!seen.contains(&tokens.colors.primary), "no red mark");
    }
}

#[test]
fn a_choice_is_one_tab_stop_and_the_arrows_skip_what_is_off() {
    let mut h = choice(Some(0));
    press(&mut h, Key::Tab);
    assert!(h.get_by_label("At power-on").is_focused());
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowLeft);
    assert_eq!(h.state().asked, [2]);
}

#[test]
fn a_text_is_asked_for_on_enter_and_taken_back_on_escape() {
    let mut h = harness(State::Ready, |ui, state| {
        TextEntry::new("Name", "Kept in the dongle", "board")
            .state(state.clone())
            .show(ui)
            .wanted
    });
    for (key, asked) in [
        (Key::Escape, vec![]),
        (Key::Enter, vec!["board2".to_owned()]),
    ] {
        h.get_by_label("Name").focus();
        h.run_steps(2);
        press(&mut h, Key::End);
        h.get_by_label("Name").type_text("2");
        h.run_steps(2);
        press(&mut h, key);
        h.run_steps(2);
        assert_eq!(h.state().asked, asked);
    }
}

#[test]
fn a_busy_button_says_how_far_and_takes_no_click() {
    let mut h = harness(State::busy("42 %").at(0.42), |ui, state| {
        ui.add(PanelButton::new("Update", "Writes the firmware").state(state.clone()))
            .clicked()
            .then_some(())
    });
    h.get_by_label("Update").click();
    h.run_steps(3);
    assert_eq!(h.state().asked, []);
    assert_eq!(h.get_by_label("Update").value().as_deref(), Some("42 %"));
}

#[test]
fn a_value_keeps_its_unit_while_it_is_unknown_and_its_width_always() {
    let mut widths = Vec::new();
    for (amps, state, said) in [
        (Some(0.069), State::Ready, "69.0 mA"),
        (Some(1.39), State::Ready, "1.390 A"),
        (Some(0.069), State::unread("Not read yet"), "– mA"),
        (Some(9.04), State::trouble("high", "Too much"), "9.040 A"),
    ] {
        let h = harness(state, move |ui, state| {
            ui.add(Value::new("Current", "To the device", Number::amps(amps)).state(state.clone()));
            None::<()>
        });
        let value = h.get_by_label("Current");
        assert_eq!(value.value().as_deref(), Some(said));
        widths.push(value.rect().width());
    }
    assert!(widths.iter().all(|w| *w == widths[0]), "{widths:?}");
}

#[test]
fn two_values_of_one_name_keep_a_width_each() {
    let width = |live: f64| {
        let h = harness(State::Ready, move |ui, _| {
            let now = Value::new("Power", "At the plug", Number::watts(Some(live)));
            ui.add(now.digits_width(0.0));
            let limit = Value::new("Power", "Cuts above this", Number::watts(Some(2.0)));
            ui.add(limit.digits_width(0.0));
            None::<()>
        });
        let widths = h.get_all_by_label("Power").map(|v| v.rect().width());
        widths.collect::<Vec<_>>()
    };
    let (short, long) = (width(1.5), width(12_345.6));
    assert!(long[0] > short[0], "{long:?} {short:?}");
    assert_eq!(long[1], short[1], "the limit's width");
}

#[test]
fn a_total_keeps_its_width_from_mah_to_ah() {
    let mut widths = Vec::new();
    for (coulombs, said) in [
        (Some(45.288), "12.58 mAh"),
        (Some(5_148.0), "1.430 Ah"),
        (Some(-2_160.0), "−600.00 mAh"),
        (None, "– mAh"),
    ] {
        let h = harness(State::Ready, move |ui, _| {
            let number = Number::amp_hours(coulombs);
            ui.add(Value::new("Charge", "Since the reset", number));
            None::<()>
        });
        let value = h.get_by_label("Charge");
        assert_eq!(value.value().as_deref(), Some(said));
        widths.push(value.rect().width());
    }
    assert!(widths.iter().all(|w| *w == widths[0]), "{widths:?}");
}

/// The heights of the level lines a lane of these samples paints.
fn level_lines(samples: &'static [f32], bottom: f32) -> Vec<f32> {
    let h = harness(State::Ready, move |ui, _| {
        let lane = Lane::new("Current", "The last 8 s").trace(Kind::Current, samples, 0.5);
        ui.add(lane.bottom(bottom));
        None::<()>
    });
    let shapes = &h.output().shapes;
    let level = shapes.iter().filter_map(|s| match &s.shape {
        Shape::LineSegment { points: [a, b], .. } if a.y == b.y => Some(a.y),
        _ => None,
    });
    level.collect()
}

#[test]
fn a_lane_below_zero_keeps_its_zero_line_while_the_values_move() {
    let small = level_lines(&[0.01, -0.02, 0.01], -0.5);
    assert_eq!(small.len(), 1, "{small:?}");
    assert_eq!(level_lines(&[0.4, 0.45, 0.4], -0.5), small);
    assert_eq!(level_lines(&[-0.1, -9.0, -0.3], -0.5), small);
    assert!(level_lines(&[0.1, 0.2, 0.1], 0.0).is_empty());
}

/// A card whose own number is the button of its head that was clicked.
fn card(state: State) -> Harness<'static, Asks<usize>> {
    harness(state, |ui, state| {
        PanelCard::new("board", "Portwright rev B")
            .state(state.clone())
            .action(ve_device::sign::FIND, "Find it", "Both lights blink")
            .action(ve_device::sign::GEAR, "Device", "Opens the Device panel")
            .not_here("SBU as USB", "Only the Plus hub has a port wired to SBU")
            .show(ui, |ui| {
                Section::new(ve_device::sign::PINS, "Header").show(ui, |_| ());
            })
            .action
    })
}

#[test]
fn a_card_says_which_button_of_its_head_was_clicked() {
    let mut h = card(State::Ready);
    h.get_by_label("Device").click();
    h.run_steps(3);
    assert_eq!(h.state().asked, [1]);
    h.get_by_label("Find it").click();
    h.run_steps(3);
    assert_eq!(h.state().asked, [1, 0]);
}

#[test]
fn a_button_of_the_head_that_is_off_takes_no_click_and_keeps_its_number() {
    let mut h = harness(State::Ready, |ui, _| {
        PanelCard::new("board", "Portwright rev B")
            .action_off(ve_device::sign::LOCKED, "Arrange", "Nothing here moves")
            .action(ve_device::sign::GEAR, "Device", "Opens the Device panel")
            .show(ui, |_| ())
            .action
    });
    assert!(h.get_by_label("Arrange").accesskit_node().is_disabled());
    h.get_by_label("Arrange").click();
    h.run_steps(3);
    assert!(h.state().asked.is_empty());
    h.get_by_label("Device").click();
    h.run_steps(3);
    assert_eq!(h.state().asked, [1]);
}

#[test]
fn a_switch_of_the_head_says_whether_it_is_on() {
    for (is_on, toggled) in [(true, Toggled::True), (false, Toggled::False)] {
        let mut h = harness(State::Ready, move |ui, _| {
            let words = ("Arrange", "Drag a part by any place");
            PanelCard::new("board", "Portwright rev B")
                .action_switch(ve_device::sign::UNLOCKED, words, is_on)
                .show(ui, |_| ())
                .action
        });
        let button = h.get_by_label("Arrange");
        assert_eq!(button.accesskit_node().toggled(), Some(toggled));
        button.click();
        h.run_steps(3);
        assert_eq!(h.state().asked, [0]);
    }
}

#[test]
fn a_card_names_its_connection_and_its_sections() {
    let h = card(State::trouble("gone 8 s", "The dongle left USB"));
    let link = h.get_by_label("board");
    assert_eq!(link.value().as_deref(), Some("gone 8 s"));
    assert_eq!(
        h.get_by_label("Header").accesskit_node().role(),
        Role::Heading
    );
}

#[test]
fn what_a_device_never_offers_gives_its_reason_on_hover() {
    let mut h = card(State::Ready);
    h.get_by_label("Not here: SBU as USB").hover();
    h.run_steps(40);
    let why = "SBU as USB: Only the Plus hub has a port wired to SBU";
    assert!(h.query_by_label(why).is_some());
}

#[test]
fn a_foot_line_that_comes_moves_nothing() {
    let height = |note: &'static str| {
        let h = harness(State::Ready, move |ui, _| {
            let card = PanelCard::new("board", "Portwright rev B").note(note);
            Some(card.show(ui, |_| ()).response.rect.height())
        });
        h.state().asked[0]
    };
    assert!((height("") - height("Reads the state of every part.")).abs() < 0.01);
}

#[test]
fn a_tick_and_a_contact_box_ask_for_the_other_position() {
    let mut h = harness(State::Ready, |ui, state| {
        let tick = Tick::new("SBU", "Cut with VBUS", false).state(state.clone());
        let contact = ContactBox::new("Relay", "Pins 11 and 12", Some(true));
        let tick = tick.show(ui).wanted.map(|on| ("tick", on));
        tick.or(contact
            .state(state.clone())
            .show(ui)
            .wanted
            .map(|on| ("contact", on)))
    });
    let tick = h.get_by_label("SBU");
    assert_eq!(tick.accesskit_node().role(), Role::CheckBox);
    tick.click();
    h.run_steps(3);
    h.get_by_label("Relay").click();
    h.run_steps(3);
    assert_eq!(h.state().asked, [("tick", true), ("contact", false)]);
}

/// A line whose own click is 0 and its control's 1.
fn line(width: f32) -> Harness<'static, Asks<usize>> {
    harness(State::Ready, move |ui, _| {
        ui.set_max_width(width);
        let line = PanelLine::new(sign::POWER, "Power", "VBUS in", Number::volts(Some(5.08)));
        let shown = line.fact("no limit").show(ui, |ui| {
            let room = ui.available_width();
            let switch = WordSwitch::new("Plug VBUS", "", Some(false)).width(room);
            switch.show(ui).wanted.map(|_| 1)
        });
        shown.inner.or(shown.response.clicked().then_some(0))
    })
}

#[test]
fn a_line_opens_its_panel_and_its_control_stays_its_own() {
    for width in [380.0, 236.0] {
        let mut h = line(width);
        let own = h.get_by_label("Power");
        assert_eq!(own.value().as_deref(), Some("5.080 V"), "{width}");
        own.click();
        h.run_steps(3);
        h.get_by_label("Plug VBUS").click();
        h.run_steps(3);
        assert_eq!(h.state().asked, [0, 1], "{width}");
    }
}

#[test]
fn a_strip_opens_its_panel_and_its_switch_asks() {
    let mut h = harness(State::Ready, |ui, state| {
        let shown = Strip::new("board", "Portwright rev B").show(ui, |ui| {
            let switch = StripSwitch::new("VBUS", "Power to the device", Some(true));
            switch.state(state.clone()).show(ui).wanted
        });
        let opened = shown.response.clicked().then_some("open");
        shown
            .inner
            .map(|on| if on { "on" } else { "off" })
            .or(opened)
    });
    for label in ["VBUS", "board"] {
        h.get_by_label(label).click();
        h.run_steps(3);
    }
    assert_eq!(h.state().asked, ["off", "open"]);
}

#[test]
fn a_pin_of_a_board_has_a_name_and_a_tooltip() {
    let board = Board::new("M0 0H40V20H0Z")
        .expect("a path")
        .part(BoardPart::header("J3", [5.0, 3.0], 2.54, 4));
    let mut h = harness::<()>(State::Ready, move |ui, _| {
        let shown = BoardPicture::new("Board", "From above.", &board).show(ui);
        shown.contact(ui, ("J3", "2"), "H1", "The UART sends here.");
        assert!(shown.contact(ui, ("J3", "9"), "none", "").is_none());
        None
    });
    h.get_by_label("H1").hover();
    h.run_steps(60);
    assert!(h.query_by_label("The UART sends here.").is_some());
}

#[test]
fn a_header_of_two_rows_has_a_name_on_each_pin() {
    let header = BoardPart::chip("J4", [4.0, 4.0, 6.0, 6.0])
        .first_pin("1", [5.5, 5.5], 1.7)
        .pin("2", [5.5, 8.0], 1.7);
    let board = Board::new("M0 0H40V20H0Z").expect("a path").part(header);
    let h = harness::<()>(State::Ready, move |ui, _| {
        let shown = BoardPicture::new("Board", "From above.", &board).show(ui);
        shown.contact(ui, ("J4", "1"), "IO", "");
        shown.contact(ui, ("J4", "2"), "Inhibit", "");
        None
    });
    let place = |label| h.get_by_label(label).rect().center();
    let (first, second) = (place("IO"), place("Inhibit"));
    assert!((first.x - second.x).abs() < 0.5, "one is under the other");
    assert!(
        (second.y - first.y - 15.0).abs() < 0.5,
        "2.5 mm at 6 points a millimetre"
    );
}

#[test]
fn a_turned_plug_has_its_contacts_on_the_other_side() {
    let place = |turned| {
        let h = harness::<()>(State::Ready, move |ui, _| {
            let row = [PlugContact::new("CC", "Finds the device."); 12];
            PlugFront::new("Plug", "", row, row).turned(turned).show(ui);
            None
        });
        h.get_by_label("A5, CC").rect().center()
    };
    let (normal, turned) = (place(false), place(true));
    assert!(normal.y < turned.y, "A is the lower row once turned");
    assert!(normal.x < turned.x, "and runs from right to left");
}

/// How many controls have the ground of the pointer: the choices of the test are 200 points wide, their grounds wider.
fn grounds<T>(h: &Harness<'_, Asks<T>>) -> usize {
    let is_ground =
        |shape: &Shape| matches!(shape, Shape::Rect(r) if (201.0..240.0).contains(&r.rect.width()));
    let shapes = h.output().shapes.iter();
    shapes.filter(|clipped| is_ground(&clipped.shape)).count()
}

#[test]
fn the_light_of_linked_choices_does_not_change_while_a_request_is_on_its_way() {
    let mut h = harness(State::Ready, |ui, state| {
        let mode = Choice::new("H0 mode", "", Some(0))
            .item("Off", "")
            .item("In", "");
        let mode = mode
            .width(200.0)
            .link("H0")
            .state(state.clone())
            .show(ui)
            .wanted;
        let speed = Choice::new("H0 speed", "", Some(0))
            .item("Slow", "")
            .item("Fast", "");
        let speed = speed.width(200.0).link("H0").show(ui).wanted;
        mode.or(speed)
    });
    assert_eq!(grounds(&h), 0, "the pointer is elsewhere");
    h.get_by_label("In").hover();
    h.run_steps(3);
    assert_eq!(
        grounds(&h),
        2,
        "the choice under the pointer and the linked one"
    );
    h.state_mut().state = State::busy("asked");
    h.run_steps(3);
    assert_eq!(grounds(&h), 2, "as before");
    h.state_mut().state = State::Ready;
    h.run_steps(3);
    assert_eq!(grounds(&h), 2, "as before");
}

#[test]
fn notes_that_wrap_grow_and_enter_still_sends_them() {
    let long =
        "Bench 2, left shelf. The header is wired to the board under test, so leave VIO at 1.8 V.";
    let notes = |state| {
        let mut h = harness(state, move |ui, state| {
            let entry = TextEntry::new("notes", "", long).width(180.0).wrapped();
            entry.state(state.clone()).show(ui).wanted
        });
        h.run_steps(2);
        h
    };
    let mut h = notes(State::Ready);
    let height = h.get_by_label("notes").rect().height();
    assert!(height > 50.0, "a line is 24 points high at most: {height}");
    let still = notes(State::gone("away"))
        .get_by_label("notes")
        .rect()
        .height();
    assert!(
        (still - height).abs() < 2.0,
        "{still}, {height}: nothing moves when the device leaves"
    );
    h.get_by_label("notes").focus();
    h.run_steps(2);
    h.get_by_label("notes").type_text(" Ask first.");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().asked, [format!("{long} Ask first.")]);
}

#[test]
fn a_trace_is_not_drawn_where_it_has_no_value() {
    let samples = [f32::NAN, f32::NAN, f32::NAN, 0.5, 0.6];
    let h = harness::<()>(State::Ready, move |ui, _| {
        let lane = Lane::new("Current", "").trace(Kind::Current, &samples, 1.0);
        ui.add(lane.size(vec2(200.0, 40.0)));
        None
    });
    let lane = h.get_by_label("Current").rect();
    let shapes = h.output().shapes.iter();
    let traces: Vec<_> = shapes
        .filter_map(|clipped| match &clipped.shape {
            Shape::Path(path) => Some(path.visual_bounding_rect()),
            _ => None,
        })
        .collect();
    assert_eq!(traces.len(), 1, "one line");
    assert!(
        traces[0].left() > lane.center().x,
        "{:?} in {lane:?}",
        traces[0]
    );
}
