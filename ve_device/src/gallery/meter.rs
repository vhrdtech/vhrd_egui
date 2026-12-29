//! The Meter panel: a current that can flow back as a lane around zero, and the totals in ampere hours and watt hours.

use egui::{Id, Rect, Ui, UiBuilder, Vec2, vec2};
use ve_theme::Tokens;

use crate::{
    Kind, Lane, Number, PanelButton, PanelCard, Section, State, Value, block, row, row_with, sign,
};

/// The size of [`meter`], points.
pub const METER_SIZE: Vec2 = vec2(3.0 * CARD.x + 4.0 * GAP, 2.0 * CARD.y + 3.0 * GAP);
/// The room of one panel.
const CARD: Vec2 = vec2(402.0, 280.0);
/// Between the panels.
const GAP: f32 = 20.0;
/// The room of the names of the lanes.
const NAMES: f32 = 56.0;
/// The samples of a lane: 8 s, one every 125 ms.
const SAMPLES: u16 = 64;

/// How the computer reaches the meter.
#[derive(Clone, Copy, PartialEq)]
enum Link {
    Live,
    Reading,
    Gone,
}

/// What a meter last said, in SI units.
#[derive(Clone)]
struct Meter {
    link: Link,
    name: &'static str,
    /// The current of the last 8 s, amperes, positive to the device.
    amps: Vec<f32>,
    volts: f64,
    /// The largest current its lane shows, amperes; the app keeps it while the values move.
    full: f32,
    /// Whether current has flowed back since the panel opened, so the lanes go below zero.
    flows_back: bool,
    coulombs: f64,
    joules: f64,
}

/// Draws the Meter panel six times: to the device in mA, to it in A, back from it, turning round, before the first
/// answer and with its dongle away. The first one's totals can be reset.
pub fn meter(ui: &mut Ui) {
    let slot = Id::unique("ve_device::gallery::meter");
    let mut first = ui.data(|d| d.get_temp(slot)).unwrap_or_else(board);
    let from = ui.cursor().min + vec2(GAP, GAP);
    let others = [phone(), battery(), turning(), reading(), gone()];
    for (index, shown) in std::iter::once(&first.clone()).chain(&others).enumerate() {
        let step = vec2((index % 3) as f32, (index / 3) as f32) * (CARD + vec2(GAP, GAP));
        let place = Rect::from_min_size(from + step, CARD);
        let builder = UiBuilder::new().max_rect(place).id_salt(("meter", index));
        let wants_reset = ui.scope_builder(builder, |ui| panel(ui, shown)).inner;
        if index == 0 && wants_reset {
            (first.coulombs, first.joules) = (0.0, 0.0);
        }
    }
    ui.data_mut(|d| d.insert_temp(slot, first));
    ui.allocate_space(METER_SIZE);
}

/// Draws the panel of `meter`; true when the totals are to start again.
fn panel(ui: &mut Ui, meter: &Meter) -> bool {
    let mark = Kind::Current.color(&Tokens::of(ui.ctx(), ui.theme()));
    let card = PanelCard::new(meter.name, "Portwright rev B").mark(mark);
    let (card, state) = match meter.link {
        Link::Live => (card, State::Ready),
        Link::Reading => (
            card.state(State::busy("reading").at(0.3))
                .note("Reads the state of every part."),
            State::unread("Not read from the dongle yet."),
        ),
        Link::Gone => (
            card.state(State::trouble("gone 8 s", "The dongle left USB."))
                .trouble("Not on USB since 8 s.", "The last values stay, greyed."),
            State::gone("The dongle is not on USB."),
        ),
    };
    let shown = card.show(ui, |ui| {
        block(ui, |ui| lanes(ui, meter, &state));
        totals(ui, meter, &state)
    });
    shown.inner
}

/// The three values, each a number and its last 8 s.
fn lanes(ui: &mut Ui, meter: &Meter, state: &State) {
    let volts = meter.volts as f32;
    let now = f64::from(meter.amps.last().copied().unwrap_or_default());
    let watts: Vec<f32> = meter.amps.iter().map(|a| a * volts).collect();
    let steady = vec![volts; meter.amps.len()];
    let bottom = if meter.flows_back { -1.0 } else { 0.0 };
    let lane = |ui: &mut Ui, (name, about, number), height, lane: Lane<'_>| {
        row_with(ui, name, NAMES, |ui| {
            ui.add(Value::new(name, about, number).state(state.clone()));
            let size = vec2(ui.available_width(), height);
            ui.add(lane.size(size).state(state.clone()));
        });
    };
    let about = "Positive to the device, negative when the device feeds the computer.";
    lane(
        ui,
        ("current", about, Number::amps(Some(now))),
        56.0,
        Lane::new("Current, the last 8 s", about)
            .trace(Kind::Current, &meter.amps, meter.full)
            .bottom(bottom * meter.full),
    );
    let about = "On the computer's side of the switch.";
    lane(
        ui,
        ("VBUS in", about, Number::volts(Some(meter.volts))),
        28.0,
        Lane::new("VBUS in, the last 8 s", about).trace(Kind::Voltage, &steady, 6.5),
    );
    let about = "VBUS in times the current.";
    let full = meter.full * volts;
    lane(
        ui,
        ("power", about, Number::watts(Some(now * meter.volts))),
        28.0,
        Lane::new("Power, the last 8 s", about)
            .trace(Kind::Power, &watts, full)
            .bottom(bottom * full),
    );
}

/// The charge and the energy since the last reset; true when they are to start again.
fn totals(ui: &mut Ui, meter: &Meter, state: &State) -> bool {
    let about = "Charge and energy start again at zero.";
    let reset = PanelButton::new("Reset", about).state(state.clone());
    let head = Section::new(sign::RESET, "Totals").fact("back flow subtracted");
    let (reset, ()) = head.show_with(
        ui,
        |ui| ui.add(reset),
        |ui| {
            let about = "Every sample is counted.";
            for (name, number) in [
                ("charge", Number::amp_hours(Some(meter.coulombs))),
                ("energy", Number::watt_hours(Some(meter.joules))),
            ] {
                row(ui, name, |ui| {
                    ui.add(Value::new(name, about, number).state(state.clone()));
                });
            }
        },
    );
    reset.clicked()
}

fn board() -> Meter {
    Meter {
        link: Link::Live,
        name: "board",
        amps: (0..SAMPLES)
            .map(|i| 0.066 + if i % 13 < 3 { 0.05 } else { 0.0 } + f32::from(i * 7 % 3) * 0.003)
            .collect(),
        volts: 5.077,
        full: 0.2,
        flows_back: false,
        coulombs: 45.288,
        joules: 229.93,
    }
}

fn phone() -> Meter {
    Meter {
        name: "phone",
        amps: (0..SAMPLES)
            .map(|i| 1.366 + f32::from(i * 7 % 5) * 0.012)
            .collect(),
        volts: 5.041,
        full: 2.0,
        coulombs: 5_148.0,
        joules: 25_951.0,
        ..board()
    }
}

/// A battery that feeds the computer all the time.
fn battery() -> Meter {
    Meter {
        name: "battery pack",
        amps: (0..SAMPLES)
            .map(|i| -0.256 + f32::from(i * 7 % 5) * 0.005)
            .collect(),
        volts: 5.12,
        full: 0.5,
        flows_back: true,
        coulombs: -77.04,
        joules: -394.56,
        ..board()
    }
}

/// A battery that charges, then feeds the computer.
fn turning() -> Meter {
    Meter {
        name: "power bank",
        amps: (0..SAMPLES)
            .map(|i| (0.4 - f32::from(i.saturating_sub(16)) * 0.025).max(-0.3))
            .collect(),
        coulombs: 1.2,
        joules: 6.1,
        ..battery()
    }
}

fn reading() -> Meter {
    Meter {
        link: Link::Reading,
        ..board()
    }
}

fn gone() -> Meter {
    Meter {
        link: Link::Gone,
        ..turning()
    }
}
