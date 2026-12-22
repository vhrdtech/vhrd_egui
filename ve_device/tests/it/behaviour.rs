//! What each part asks for and when it holds still.

use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ve_device::{
    ChannelTable, Column, Fold, HardwareState, HardwareSwitch, Notice, NoticeAction, Reading,
    SetBy, SettingRow, TableRow,
};
use ve_theme::Tone;

fn harness<S: 'static>(
    state: S,
    mut add: impl FnMut(&mut egui::Ui, &mut S) + 'static,
) -> Harness<'static, S> {
    let mut h = Harness::builder()
        .with_size(vec2(420.0, 200.0))
        .build_ui_state(move |ui, state: &mut S| add(ui, state), state);
    ve_theme::setup(&h.ctx);
    h.run();
    h
}

/// A switch in a state, and what the person asked of it.
struct Asked {
    state: HardwareState,
    wanted: Vec<bool>,
}

fn switch(state: HardwareState) -> Harness<'static, Asked> {
    let asked = Asked {
        state,
        wanted: Vec::new(),
    };
    harness(asked, |ui, s: &mut Asked| {
        let switch = HardwareSwitch::new("Phantom power", "48 V on the input", &s.state);
        s.wanted.extend(switch.show(ui).wanted);
    })
}

#[test]
fn a_hardware_switch_asks_and_stays_where_the_device_is() {
    let mut h = switch(HardwareState::Known(false));
    h.get_by_label("Phantom power").click();
    h.run();
    assert_eq!(h.state().wanted, [true]);
    h.get_by_label("Phantom power").click();
    h.run();
    assert_eq!(
        h.state().wanted,
        [true, true],
        "the device still reports off, so a click asks for on again"
    );
}

#[test]
fn a_waiting_switch_takes_no_second_request() {
    let mut h = switch(HardwareState::Waiting {
        now: Some(false),
        wanted: true,
    });
    h.get_by_label("Phantom power").click();
    h.run_steps(3);
    assert!(h.state().wanted.is_empty());
    assert!(h.query_all_by_label("switching on").next().is_some());
}

#[test]
fn an_unknown_switch_offers_both_positions() {
    let mut h = switch(HardwareState::Unknown {
        why: "The card does not report it".to_owned(),
    });
    h.get_by_label("Off").click();
    h.run();
    h.get_by_label("On").click();
    h.run();
    assert_eq!(h.state().wanted, [false, true]);
}

#[test]
fn a_refused_switch_says_why_and_can_be_asked_again() {
    let mut h = switch(HardwareState::Refused {
        now: Some(true),
        why: "the card is busy".to_owned(),
    });
    h.get_by_label("Refused: the card is busy");
    h.get_by_label("Phantom power").click();
    h.run();
    assert_eq!(h.state().wanted, [false]);
}

#[test]
fn a_fold_held_closed_opens_again_as_it_was_left() {
    let mut h = harness(None::<&str>, |ui, why| {
        Fold::new("clock", "Clock", "The card's clock")
            .summary("48 kHz")
            .closed_because(*why)
            .show(ui, |ui| ui.label("body"));
    });
    h.get_by_label("body");
    *h.state_mut() = Some("Closed while the card records");
    h.run();
    assert!(h.query_by_label("body").is_none());
    h.get_by_label("48 kHz");
    h.get_by_label("Clock").click();
    h.run();
    assert!(
        h.query_by_label("body").is_none(),
        "a click does not open it"
    );
    *h.state_mut() = None;
    h.run();
    h.get_by_label("body");
    h.get_by_label("Clock").click();
    h.run();
    assert!(
        h.query_by_label("body").is_none(),
        "a click on the title closes it"
    );
}

#[test]
fn what_follows_a_reading_does_not_move() {
    let mut h = harness(Some("-120.0"), |ui, value| {
        ui.horizontal(|ui| {
            ui.add(Reading::new("peak", *value, "dBFS"));
            ui.label("after");
        });
    });
    let before = h.get_by_label("after").rect();
    h.get_by_label("−120.0 dBFS");
    for value in [Some("-6.0"), Some("0.0"), None] {
        *h.state_mut() = value;
        h.run();
        assert_eq!(h.get_by_label("after").rect(), before, "{value:?}");
    }
    h.get_by_label("no value");
}

#[test]
fn a_notice_reports_its_button() {
    let mut h = harness((None::<&str>, 0), |ui, (why, clicks)| {
        let action = NoticeAction::new("Set to 0 dB", "Sets the gain").disabled_because(*why);
        let notice = Notice::new(Tone::Warn, "The gain is up")
            .tag("gain")
            .action(action);
        *clicks += usize::from(notice.show(ui).clicked);
    });
    h.get_by_label("Set to 0 dB").click();
    h.run();
    assert_eq!(h.state().1, 1);
    h.state_mut().0 = Some("The card records");
    h.run();
    h.get_by_label("Set to 0 dB").click();
    h.run();
    assert_eq!(h.state().1, 1);
}

#[test]
fn only_a_changed_setting_can_be_reset() {
    let mut h = harness((SetBy::Default, 0), |ui, (set_by, resets)| {
        let row = SettingRow::new("Buffer", "How much is kept", *set_by);
        *resets += usize::from(row.show(ui, |ui| ui.label("20 ms")).reset);
    });
    assert!(h.query_by_label("Reset").is_none());
    h.state_mut().0 = SetBy::Other {
        who: "this project",
        default: "10 ms",
    };
    h.run();
    h.get_by_label("set by this project");
    h.get_by_label("Reset").click();
    h.run();
    assert_eq!(h.state().1, 1);
}

#[test]
fn a_click_on_a_row_picks_it_and_a_control_keeps_its_own() {
    let mut h = harness((Vec::<&str>::new(), 0), |ui, (picked, tests)| {
        let columns = [Column::new("Pin", "The pin"), Column::new("Use", "Its use")];
        ChannelTable::new("pins", &columns).show(ui, |rows| {
            for (name, why) in [("PA5", None), ("PA6", Some("Used by the clock"))] {
                let row = TableRow::new(name)
                    .pick("Use this pin")
                    .disabled_because(why);
                let row = rows.row(row, |cells| {
                    cells.add(|ui| {
                        *tests += usize::from(ui.button(format!("Test {name}")).clicked())
                    });
                });
                if row.clicked() {
                    picked.push(name);
                }
            }
        });
    });
    h.get_by_role_and_label(Role::Button, "Test PA5").click();
    h.run();
    assert_eq!(h.state(), &(vec![], 1));
    let name = |h: &Harness<'_, (Vec<&str>, usize)>, pin: &str| {
        let cell = h
            .query_all_by_label(pin)
            .find(|node| node.accesskit_node().role() == Role::Label);
        cell.expect("the row's name").rect().center()
    };
    for pin in ["PA6", "PA5"] {
        let at = name(&h, pin);
        h.hover_at(at);
        h.drag_at(at);
        h.drop_at(at);
        h.run();
    }
    assert_eq!(
        h.state().0,
        ["PA5"],
        "the row in use elsewhere takes no click"
    );
}
