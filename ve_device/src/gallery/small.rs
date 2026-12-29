//! The small forms of a device's panels: a line of 28 points per panel, and a strip of 64 points for a narrow edge.

use egui::{Frame, Id, Rect, Stroke, Ui, UiBuilder, Vec2, vec2};
use ve_theme::Tokens;

use super::power::{Ask, Dongle, Link, Plug, board, gone, phone, reading, tripped, volts};
use crate::{
    Band, BandTone, Kind, Lane, Number, PanelButton, PanelLine, State, Strip, StripButton,
    StripSwitch, StripTag, StripValue, WordSwitch, sign,
};

/// The size of [`lines`], points.
pub const LINES_SIZE: Vec2 = vec2(2.0 * 642.0 + 3.0 * GAP, 3.0 * LINES_HEIGHT + 4.0 * GAP);
/// The size of [`strips`], points.
pub const STRIPS_SIZE: Vec2 = vec2(5.0 * 66.0 + 6.0 * GAP, 378.0 + 2.0 * GAP);
/// Six lines and their edge.
const LINES_HEIGHT: f32 = 6.0 * 28.0 + 2.0;
/// Between the pictures.
const GAP: f32 = 20.0;

/// Draws a device as lines: live, tripped, before the first answer and gone, then the live one with less and less room.
pub fn lines(ui: &mut Ui) {
    let from = ui.cursor().min + vec2(GAP, GAP);
    let (x2, y2) = (642.0 + GAP, LINES_HEIGHT + GAP);
    let shown = [
        (board(), vec2(0.0, 0.0), 640.0),
        (tripped(), vec2(x2, 0.0), 640.0),
        (reading(), vec2(0.0, y2), 640.0),
        (gone(), vec2(x2, y2), 640.0),
        (phone(), vec2(0.0, 2.0 * y2), 440.0),
        (phone(), vec2(460.0, 2.0 * y2), 280.0),
        (phone(), vec2(760.0, 2.0 * y2), 236.0),
    ];
    for (index, (dongle, at, width)) in shown.into_iter().enumerate() {
        let place = Rect::from_min_size(from + at, vec2(width + 2.0, LINES_HEIGHT));
        let builder = UiBuilder::new().max_rect(place).id_salt(("lines", index));
        ui.scope_builder(builder, |ui| device_lines(ui, &dongle));
    }
    ui.allocate_space(LINES_SIZE);
}

/// Draws a device as a strip: live, with a limit, tripped, before the first answer and gone. The first one works.
pub fn strips(ui: &mut Ui) {
    let slot = Id::unique("ve_device::gallery::strips");
    let mut first = ui.data(|d| d.get_temp(slot)).unwrap_or_else(board);
    let from = ui.cursor().min + vec2(GAP, GAP);
    let others = [phone(), tripped(), reading(), gone()];
    for (index, dongle) in std::iter::once(&first.clone()).chain(&others).enumerate() {
        let at = vec2(index as f32 * (66.0 + GAP), 0.0);
        let place = Rect::from_min_size(from + at, vec2(66.0, STRIPS_SIZE.y));
        let builder = UiBuilder::new().max_rect(place).id_salt(("strip", index));
        let ask = ui.scope_builder(builder, |ui| strip(ui, dongle)).inner;
        if let (0, Some(ask)) = (index, ask) {
            first.answer(ask);
        }
    }
    ui.data_mut(|d| d.insert_temp(slot, first));
    ui.allocate_space(STRIPS_SIZE);
}

/// The current of the last 8 s, a sample every 125 ms.
fn trace(dongle: &Dongle) -> Vec<f32> {
    (0_u16..64)
        .map(|i| match dongle.plug {
            _ if dongle.link == Link::Reading => 0.0,
            Plug::Tripped if i > 23 => 0.0,
            Plug::Off => 0.0,
            _ if dongle.max_amps.is_some() => 1.39 + f32::from(i * 7 % 5) * 0.012,
            _ => 0.052 + if i % 13 < 3 { 0.05 } else { 0.0 } + f32::from(i * 7 % 3) * 0.003,
        })
        .collect()
}

/// The plug over the last 8 s.
fn plug_bands(dongle: &Dongle) -> Vec<Band<'static>> {
    let band = |span, tone, word| Band { span, tone, word };
    match dongle.plug {
        Plug::On => vec![band(0.0..=1.0, BandTone::On, "on")],
        Plug::Off | Plug::Cycling(_) => vec![band(0.0..=1.0, BandTone::Off, "off")],
        Plug::Tripped => vec![
            band(0.0..=0.375, BandTone::On, "on"),
            band(0.375..=1.0, BandTone::Trouble, "tripped"),
        ],
    }
}

/// Every panel of the device as a line.
fn device_lines(ui: &mut Ui, dongle: &Dongle) {
    let t = Tokens::of(ui.ctx(), ui.theme());
    let frame = Frame::new()
        .fill(t.colors.surface)
        .stroke(Stroke::new(t.stroke.thin, t.colors.line))
        .corner_radius(t.radius.l);
    frame.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        overview_line(ui, dongle);
        power_line(ui, dongle);
        meter_line(ui, dongle);
        pd_line(ui, dongle);
        pins_line(ui, dongle);
        device_line(ui, dongle);
    });
}

fn overview_line(ui: &mut Ui, dongle: &Dongle) {
    let state = dongle.state();
    let trace = trace(dongle);
    let limit = dongle
        .max_amps
        .map_or("no limit".to_owned(), |a| format!("cut at {a:.2} A"));
    let mut line = PanelLine::new(
        sign::PLUG,
        dongle.name,
        "Current to the device, the last 8 s.",
        Number::amps(Some(dongle.amps)),
    )
    .for_device()
    .lit(true)
    .state(state.clone())
    .lane(
        Lane::new("", "")
            .trace(Kind::Current, &trace, scale(&trace))
            .state(state),
    );
    let (fact, light) = match dongle.link {
        Link::Reading => ("reading", Some(State::busy("reading").at(0.3))),
        Link::Gone => ("not on USB", Some(State::trouble("gone 8 s", ""))),
        Link::Live => (limit.as_str(), None),
    };
    line = line.fact(fact);
    if let Some(light) = light {
        line = line.light(light.clone()).fact_state(light);
    } else if dongle.plug == Plug::Tripped {
        line = line.fact("over-current").fact_state(dongle.plug_state());
    }
    line.show(ui, |ui| {
        let about = "Power to the device behind the plug.";
        let width = ui.available_width();
        let _ = WordSwitch::new("Plug VBUS", about, Some(dongle.plug == Plug::On))
            .width(width)
            .state(dongle.plug_state())
            .show(ui);
    });
}

/// The value at the top of a small lane.
fn scale(trace: &[f32]) -> f32 {
    1.15 * trace.iter().copied().fold(0.05, f32::max)
}

fn power_line(ui: &mut Ui, dongle: &Dongle) {
    let state = dongle.state();
    let bands = plug_bands(dongle);
    let limits = dongle
        .max_amps
        .map_or("≤ 5.5 V".to_owned(), |a| format!("≤ 5.5 V, {a:.2} A"));
    let about = "VBUS in, and when plug VBUS was on in the last 8 s.";
    PanelLine::new(
        sign::POWER,
        "Power",
        about,
        Number::volts(Some(dongle.volts)),
    )
    .lit(dongle.plug == Plug::On)
    .light(dongle.plug_state())
    .state(state.clone())
    .lane(Lane::new("", "").bands(&bands).state(state))
    .fact(fact(dongle, &limits))
    .show(ui, |ui| {
        let about = "Cuts plug VBUS for this long.";
        let button = PanelButton::new("500 ms", about).sign(sign::CYCLE);
        ui.add(
            button
                .width(ui.available_width())
                .state(dongle.action_state()),
        );
    });
}

/// `text`, a dash until the device was read.
fn fact<'a>(dongle: &Dongle, text: &'a str) -> &'a str {
    if dongle.link == Link::Reading {
        "–"
    } else {
        text
    }
}

fn meter_line(ui: &mut Ui, dongle: &Dongle) {
    let state = dongle.state();
    let trace = trace(dongle);
    let peak = format!("peak {}", Number::amps(Some(dongle.span.1)));
    let watts = Number::watts(Some(dongle.amps * dongle.volts));
    PanelLine::new(
        sign::METER,
        "Meter",
        "Power to the device, the last 8 s.",
        watts,
    )
    .lit(true)
    .state(state.clone())
    .lane(
        Lane::new("", "")
            .trace(Kind::Power, &trace, scale(&trace))
            .state(state.clone()),
    )
    .fact(fact(dongle, &peak))
    .show(ui, |ui| {
        let button = PanelButton::new("reset peak", "The peak starts again from now.");
        ui.add(button.width(ui.available_width()).state(state));
    });
}

fn pd_line(ui: &mut Ui, dongle: &Dongle) {
    let state = dongle.state();
    let off = [Band {
        span: 0.0..=1.0,
        tone: BandTone::Off,
        word: "source off",
    }];
    let about = "The contract over the last 8 s.";
    PanelLine::new(sign::CONTRACT, "PD", about, Number::volts(None))
        .state(state.clone())
        .lane(Lane::new("", "").bands(&off).state(state.clone()))
        .fact(fact(dongle, "no contract"))
        .show(ui, |ui| {
            let about = "The dongle plays a charger for the device.";
            let width = ui.available_width();
            let _ = WordSwitch::new("PD source", about, Some(false))
                .words("source on", "source off")
                .width(width)
                .state(state)
                .show(ui);
        });
}

fn pins_line(ui: &mut Ui, dongle: &Dongle) {
    let state = dongle.state();
    let band = |span, tone, word| Band { span, tone, word };
    let bands = [
        band(0.0..=0.3, BandTone::Off, ""),
        band(0.3..=1.0, BandTone::Kind(Kind::Sideband), "SWD 4.0 MHz"),
    ];
    let about = "The level of the pins, and who held SBU in the last 8 s.";
    PanelLine::new(sign::PINS, "Pins", about, volts(Some(3.3)))
        .lit(true)
        .state(state.clone())
        .lane(Lane::new("", "").bands(&bands).state(state.clone()))
        .fact(fact(dongle, "H1 H2 UART"))
        .show(ui, |ui| {
            let about = "USB data to the device.";
            let width = ui.available_width();
            let _ = WordSwitch::new("USB data", about, Some(true))
                .words("USB data", "data cut")
                .width(width)
                .state(state)
                .show(ui);
        });
}

fn device_line(ui: &mut Ui, dongle: &Dongle) {
    let is_old = dongle.max_amps.is_some() && dongle.link == Link::Live;
    let state = dongle.state();
    let version = Number::text(Some(if is_old { "0.24.0" } else { "0.25.0" }), "");
    let line = PanelLine::new(sign::CHIP, "Device", "Its firmware and health.", version)
        .lit(true)
        .state(state.clone())
        .note("button up, switch at A")
        .fact(fact(dongle, "up 3 h 12 min"));
    let update = if is_old {
        State::Ready
    } else if state == State::Ready {
        State::not_now("It runs the latest release.")
    } else {
        state
    };
    let old = State::warning("update", "A newer release is there.");
    let line = if is_old {
        line.light(old.clone())
            .fact("0.25.0 is there")
            .fact_state(old)
    } else {
        line
    };
    line.show(ui, |ui| {
        let button = PanelButton::new("update", "Takes about 45 s.");
        ui.add(button.width(ui.available_width()).state(update));
    });
}

/// The device as a strip; gives back what was asked for.
fn strip(ui: &mut Ui, dongle: &Dongle) -> Option<Ask> {
    let state = dongle.state();
    let trace = trace(dongle);
    let link = match dongle.link {
        Link::Live => State::Ready,
        Link::Reading => State::busy("reading").at(0.3),
        Link::Gone => State::trouble("gone 8 s", "The dongle left USB."),
    };
    let lane = |kind| {
        Lane::new("", "")
            .trace(kind, &trace, scale(&trace))
            .state(state.clone())
    };
    let shown = Strip::new(dongle.name, "Portwright rev B")
        .state(link)
        .show(ui, |ui| {
            let plug = match dongle.plug_state() {
                State::Trouble { why, .. } => State::trouble("trip", why),
                state => state,
            };
            let about = "Power to the device behind the plug.";
            let asked = StripSwitch::new("VBUS", about, Some(dongle.plug == Plug::On))
                .state(plug)
                .show(ui);
            let cycle = StripButton::new(sign::CYCLE, "Power cycle", "Cuts plug VBUS for 500 ms.");
            ui.add(cycle.state(dongle.action_state()));
            let value =
                |name, about, number| StripValue::new(name, about, number).state(state.clone());
            let amps = Number::amps(Some(dongle.amps));
            ui.add(value("now", "Current to the device.", amps).lane(lane(Kind::Current)));
            ui.add(value(
                "in",
                "Voltage at the computer's side.",
                volts(Some(dongle.volts)),
            ));
            let watts = Number::watts(Some(dongle.amps * dongle.volts));
            ui.add(value("power", "Power to the device.", watts).lane(lane(Kind::Power)));
            let _ = StripSwitch::new("USB data", "Data to the device.", Some(true))
                .words("data", "cut")
                .kind(Kind::Data)
                .state(state.clone())
                .show(ui);
            let tag = |name, kind, word, used| {
                StripTag::new(name, "", kind, word)
                    .used(used)
                    .state(state.clone())
            };
            ui.add(tag("Power Delivery", Kind::Contract, "off", false));
            ui.add(tag("SBU pins of the plug", Kind::Sideband, "SWD", true));
            ui.add(tag("Header H1 and H2", Kind::Header, "UART", true));
            asked.wanted.map(Ask::Plug)
        });
    shown.inner
}
