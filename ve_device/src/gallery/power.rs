//! A whole panel made of the parts, to copy from: the power of a USB plug with its guard, its power cycle and the
//! header.
//!
//! A panel is three things. [`Dongle`] is what the device last said, plain data without egui. [`panel`] draws it and
//! collects what the person asked for as [`Ask`]s. The app sends each ask to the device, and the panel changes when
//! the device answers; here [`Dongle::answer`] stands in for the device.

use egui::{Align, Id, Label, Rect, RichText, Ui, UiBuilder, Vec2, vec2};
use exact_units::units::{Ampere, Volt, Watt};
use exact_units::{Prefix, Unit as _};
use ve_theme::Tokens;

use crate::{
    ContactBox, Dip, Flow, Kind, LimitBar, Live, Number, PanelButton, PanelCard, PlugEnd, Section,
    State, Tick, Value, Wire, WireSwitch, block, row_with, sign, wire_row,
};

/// The size of [`power`], points.
pub const POWER_SIZE: Vec2 = vec2(3.0 * CARD.x + 4.0 * GAP, 2.0 * CARD.y + 3.0 * GAP);
/// The room of one panel.
const CARD: Vec2 = vec2(402.0, 556.0);
/// Between the panels.
const GAP: f32 = 20.0;
/// The room of the names in the guard's rows.
const NAMES: f32 = 50.0;

/// Draws the Power panel six times: live, live with a limit, in a power cycle, tripped, before the first answer and
/// with its dongle away. The first one works.
pub fn power(ui: &mut Ui) {
    let slot = Id::unique("ve_device::gallery::power");
    let mut first = ui.data(|d| d.get_temp(slot)).unwrap_or_else(board);
    let from = ui.cursor().min + vec2(GAP, GAP);
    let others = [phone(), cycling(), tripped(), reading(), gone()];
    for (index, dongle) in std::iter::once(&first.clone()).chain(&others).enumerate() {
        let step = vec2((index % 3) as f32, (index / 3) as f32) * (CARD + vec2(GAP, GAP));
        let place = Rect::from_min_size(from + step, CARD);
        let builder = UiBuilder::new().max_rect(place).id_salt(("power", index));
        let asks = ui.scope_builder(builder, |ui| panel(ui, dongle)).inner;
        if index == 0 {
            asks.into_iter().for_each(|ask| first.answer(ask));
        }
    }
    ui.data_mut(|d| d.insert_temp(slot, first));
    ui.allocate_space(POWER_SIZE);
}

/// How the computer reaches the dongle.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Link {
    Live,
    Reading,
    Gone,
}

/// What the plug's switch does.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Plug {
    On,
    Off,
    /// Off for a time, with the share of it that has passed.
    Cycling(f32),
    Tripped,
}

/// What one dongle last said, in volts, amperes, watts and seconds.
#[derive(Clone)]
pub(super) struct Dongle {
    pub(super) link: Link,
    pub(super) name: &'static str,
    pub(super) plug: Plug,
    pub(super) volts: f64,
    pub(super) amps: f64,
    /// The lowest and the highest current of the last 8 s.
    pub(super) span: (f64, f64),
    peak: Option<f64>,
    max_volts: f64,
    pub(super) max_amps: Option<f64>,
    max_watts: Option<f64>,
    /// Which lines a power cycle cuts: VBUS, USB data, SBU.
    cuts: [bool; 3],
    off_secs: f64,
    pulse_secs: f64,
    header_vbus: bool,
    relay: bool,
}

/// What the person asked for on the panel.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Ask {
    Plug(bool),
    /// The limit of this kind, in its unit.
    Limit(Kind, f64),
    Cycle,
    /// Whether the power cycle cuts the line of this index.
    Cuts(usize, bool),
    OffSecs(f64),
    Pulse,
    PulseSecs(f64),
    HeaderVbus(bool),
    Relay(bool),
}

impl Dongle {
    /// The state of every part that only depends on the dongle being there.
    pub(super) fn state(&self) -> State {
        match self.link {
            Link::Live => State::Ready,
            Link::Reading => State::unread("Not read from the dongle yet."),
            Link::Gone => State::gone("The dongle is not on USB."),
        }
    }

    /// The state of the plug's switch.
    pub(super) fn plug_state(&self) -> State {
        match self.plug {
            _ if self.link != Link::Live => self.state(),
            Plug::Cycling(share) => {
                let passed = Number::secs(Some(self.off_secs * f64::from(share)));
                State::busy(format!("off {passed}")).at(share)
            }
            Plug::Tripped => State::trouble("tripped", "Over-current: 1.412 A for 15 ms."),
            Plug::On | Plug::Off => State::Ready,
        }
    }

    /// The state of an action that needs the plug to be on.
    pub(super) fn action_state(&self) -> State {
        if self.link == Link::Live && self.plug != Plug::On {
            State::not_now("Plug VBUS is off, so there is nothing to cut.")
        } else {
            self.state()
        }
    }

    /// `value`, unless nothing has been read yet.
    fn read(&self, value: f64) -> Option<f64> {
        (self.link != Link::Reading).then_some(value)
    }

    /// What the device would do.
    pub(super) fn answer(&mut self, ask: Ask) {
        match ask {
            Ask::Plug(on) => {
                self.plug = if on { Plug::On } else { Plug::Off };
                self.amps = if on { 0.069 } else { 0.0 };
            }
            Ask::Limit(Kind::Voltage, volts) => self.max_volts = volts.clamp(4.0, 21.0),
            Ask::Limit(Kind::Current, amps) => self.max_amps = Some(amps),
            Ask::Limit(_, watts) => self.max_watts = Some(watts),
            Ask::Cuts(line, cuts) => self.cuts[line] = cuts,
            Ask::OffSecs(secs) => self.off_secs = secs,
            Ask::PulseSecs(secs) => self.pulse_secs = secs,
            Ask::HeaderVbus(on) => self.header_vbus = on,
            Ask::Relay(closed) => self.relay = closed,
            // over before the next frame
            Ask::Cycle | Ask::Pulse => {}
        }
    }
}

/// Draws the panel of `dongle` and gives back what was asked for.
fn panel(ui: &mut Ui, dongle: &Dongle) -> Vec<Ask> {
    let mark = Kind::Current.color(&Tokens::of(ui.ctx(), ui.theme()));
    let find = "Both lights of this dongle blink for 5 s.";
    let card = PanelCard::new(dongle.name, "Portwright rev B")
        .mark(mark)
        .action(sign::FIND, "Find it on the bench", find)
        .action(sign::GEAR, "Device", "Opens the Device panel.");
    let card = match dongle.link {
        Link::Live if dongle.plug == Plug::Tripped => card.trouble(
            "Cut: over-current, 1.412 A, 14 s ago.",
            "A click on the switch arms it.",
        ),
        Link::Live => card,
        Link::Reading => card
            .state(State::busy("reading").at(0.3))
            .note("Reads the state of every part."),
        Link::Gone => card
            .state(State::trouble("gone 8 s", "The dongle left USB."))
            .trouble("Not on USB since 8 s.", "The last values stay, greyed."),
    };
    let mut asks = Vec::new();
    card.show(ui, |ui| {
        block(ui, |ui| path(ui, dongle, &mut asks));
        guard(ui, dongle, &mut asks);
        cycle(ui, dongle, &mut asks);
        pulse(ui, dongle, &mut asks);
        header(ui, dongle, &mut asks);
    });
    asks
}

/// The way of the power from the computer to the device.
fn path(ui: &mut Ui, dongle: &Dongle, asks: &mut Vec<Ask>) {
    let state = dongle.state();
    let volts = volts(dongle.read(dongle.volts));
    let amps = Number::amps(dongle.read(dongle.amps));
    let is_on = dongle.plug == Plug::On;
    let live = |on| {
        if on && state == State::Ready {
            Flow::Live
        } else {
            Flow::Idle
        }
    };
    wire_row(ui, |ui| {
        let from = Wire::new(live(true)).from(&volts).state(&state);
        ui.add(from.length(90.0).caption("computer"));
        let asked = WireSwitch::new(
            "Plug VBUS",
            "Power to the device behind the plug.",
            Some(is_on),
        )
        .caption("plug VBUS")
        .state(dongle.plug_state())
        .show(ui);
        asks.extend(asked.wanted.map(Ask::Plug));
        let to = Wire::new(live(is_on)).number(&amps).state(&state);
        ui.add(to.length(152.0).arrow());
        ui.add(PlugEnd::new(live(is_on)).caption("device"));
    });
}

/// One row of the guard: a live value and the limit on it.
struct Limit {
    name: &'static str,
    kind: Kind,
    /// The value at the right end of the bar.
    top: f64,
    live: Live,
    limit: Option<f64>,
    /// How a reading and how a limit is written.
    reading: fn(Option<f64>) -> Number,
    setting: fn(Option<f64>) -> Number,
    state: State,
}

/// The three limits, each a mark on its live value.
fn guard(ui: &mut Ui, dongle: &Dongle, asks: &mut Vec<Ask>) {
    let columns = [
        (100.0, Align::Max, "now"),
        (140.0, Align::Min, "last 8 s and peak"),
        (376.0, Align::Max, "cuts above"),
    ];
    let (lo, hi) = dongle.span;
    let has_tripped = dongle.link == Link::Live && dongle.plug == Plug::Tripped;
    let current_state = if has_tripped {
        State::trouble("", "Cut at 1.412 A.")
    } else {
        dongle.state()
    };
    let top = (1.25 * dongle.max_amps.unwrap_or(0.0)).max(1.2 * hi);
    let rows = [
        Limit {
            name: "voltage",
            kind: Kind::Voltage,
            top: 6.5,
            live: Live {
                now: dongle.read(dongle.volts),
                ..Live::default()
            },
            limit: Some(dongle.max_volts),
            reading: volts,
            setting: |v| Number::of(v, Volt::EXPR, Prefix::Unit, 1),
            state: dongle.state(),
        },
        Limit {
            name: "current",
            kind: Kind::Current,
            top,
            live: Live {
                now: dongle.read(dongle.amps),
                span: Some((lo, hi)),
                peak: dongle.peak,
            },
            limit: dongle.max_amps,
            reading: Number::amps,
            setting: |a| Number::of(a, Ampere::EXPR, Prefix::Unit, 2),
            state: current_state,
        },
        Limit {
            name: "power",
            kind: Kind::Power,
            top: top * 5.5,
            live: Live {
                now: dongle.read(dongle.amps * dongle.volts),
                span: Some((lo * dongle.volts, hi * dongle.volts)),
                peak: None,
            },
            limit: dongle.max_watts,
            reading: Number::watts,
            setting: |w| Number::of(w, Watt::EXPR, Prefix::Unit, 1),
            state: dongle.state(),
        },
    ];
    Section::new(sign::METER, "Guard")
        .columns(&columns)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in rows {
                let kind = row.kind;
                asks.extend(limit(ui, row).map(|v| Ask::Limit(kind, v)));
            }
        });
}

/// Draws one row of the guard; gives back the limit asked for.
fn limit(ui: &mut Ui, row: Limit) -> Option<f64> {
    let about = "The dongle cuts the power above this.";
    row_with(ui, row.name, NAMES, |ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        // the reading is right, what tripped is the limit beside it
        let reading_state = match &row.state {
            State::Trouble { .. } => State::Ready,
            state => state.clone(),
        };
        let now = (row.reading)(row.live.now);
        let now = Value::new(row.name, "Measured at the plug.", now).state(reading_state);
        // the place of a sign and `1.390`: the row holds still from mA to A
        ui.add(now.digits_width(47.0));
        let asked = LimitBar::new(row.name, about, row.kind, 0.0..=row.top)
            .live(row.live)
            .limit(row.limit)
            .written(|v| (row.setting)(Some(v)))
            .width(150.0)
            .state(row.state.clone())
            .show(ui);
        let set = match row.limit {
            Some(_) => Value::new(row.name, about, (row.setting)(row.limit)),
            None => Value::new(row.name, about, Number::text(Some("none"), "")).quiet(),
        };
        ui.add(set.digits_width(40.0).state(row.state));
        asked.wanted
    })
}

/// The lines a power cycle can cut: the name, the colour, and what cutting it does.
const LINES: [(&str, Option<Kind>, &str); 3] = [
    ("VBUS", None, "The power of the plug."),
    (
        "D+ D−",
        Some(Kind::Data),
        "The device leaves USB and comes back.",
    ),
    (
        "SBU",
        Some(Kind::Sideband),
        "Lets the SBU pins go, so they do not feed the device.",
    ),
];

/// The power cycle: which lines it cuts and for how long.
fn cycle(ui: &mut Ui, dongle: &Dongle, asks: &mut Vec<Ask>) {
    let is_cycling = matches!(dongle.plug, Plug::Cycling(_));
    let under_way = |else_state| {
        if is_cycling {
            dongle.plug_state()
        } else {
            else_state
        }
    };
    let label = format!("Cut {}", length(dongle.off_secs));
    let about = "Cuts the lines marked below for this long.";
    let button = PanelButton::new(&label, about)
        .width(104.0)
        .state(under_way(dongle.action_state()));
    let ticks = [
        (0.01, "10 ms"),
        (0.1, "100 ms"),
        (1.0, "1 s"),
        (10.0, "10 s"),
        (60.0, "60 s"),
    ];
    let mut dip = Dip::new("Off time", "How long.", dongle.off_secs, 0.01..=60.0)
        .width(314.0)
        .ticks(&ticks)
        .state(under_way(dongle.state()));
    for ((_, kind, _), cuts) in LINES.into_iter().zip(dongle.cuts) {
        dip = dip.line(kind, cuts);
    }
    let mut ticked = None;
    let (button, dip) = Section::new(sign::CYCLE, "Power cycle").show_with(
        ui,
        |ui| ui.add(button),
        |ui| {
            dip.show_with(ui, |ui| {
                for (index, (name, kind, about)) in LINES.into_iter().enumerate() {
                    let mut tick = Tick::new(name, about, dongle.cuts[index]);
                    if let Some(kind) = kind {
                        tick = tick.kind(kind);
                    }
                    let asked = tick.state(dongle.state()).show(ui);
                    ticked = asked.wanted.map(|cuts| Ask::Cuts(index, cuts)).or(ticked);
                }
            })
        },
    );
    asks.extend(button.clicked().then_some(Ask::Cycle));
    asks.extend(dip.wanted.map(Ask::OffSecs));
    asks.extend(ticked);
}

/// A cut of microseconds to milliseconds.
fn pulse(ui: &mut Ui, dongle: &Dongle, asks: &mut Vec<Ask>) {
    let label = format!("Pulse {}", length(dongle.pulse_secs));
    let about = "Cuts VBUS for this long, to see how a device takes a dip.";
    let button = PanelButton::new(&label, about)
        .width(104.0)
        .state(dongle.action_state());
    let ticks = [
        (1e-5, "10 µs"),
        (1e-4, "100 µs"),
        (1e-3, "1 ms"),
        (1e-2, "10 ms"),
        (0.1, "100 ms"),
        (1.0, "1 s"),
    ];
    let fact = match dongle.link {
        Link::Live => "last 1.003 ms, 2 µs late",
        Link::Reading | Link::Gone => "",
    };
    let (button, dip) = Section::new(sign::CYCLE, "Short pulse")
        .fact(fact)
        .show_with(
            ui,
            |ui| ui.add(button),
            |ui| {
                Dip::new("Pulse length", "How long.", dongle.pulse_secs, 1e-5..=1.0)
                    .width(314.0)
                    .ticks(&ticks)
                    .state(dongle.state())
                    .show_with(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_space(15.0);
                            let name = RichText::new("VBUS").monospace().size(11.0);
                            ui.add_enabled(dongle.link == Link::Live, Label::new(name));
                        });
                    })
            },
        );
    asks.extend(button.clicked().then_some(Ask::Pulse));
    asks.extend(dip.wanted.map(Ask::PulseSecs));
}

/// The two contacts of the header.
fn header(ui: &mut Ui, dongle: &Dongle, asks: &mut Vec<Ask>) {
    Section::new(sign::PINS, "Header").show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let about = "The computer's own VBUS, not a regulated 5 V.";
            let vbus = ContactBox::new("VBUS out", about, Some(dongle.header_vbus))
                .place("pin 10")
                .rating("≤ 5.5 V")
                .state(dongle.state())
                .show(ui);
            asks.extend(vbus.wanted.map(Ask::HeaderVbus));
            let about = "An isolated contact for up to 60 V and 0.55 A.";
            let relay = ContactBox::new("Relay", about, Some(dongle.relay))
                .words("closed", "open")
                .place("pins 11 and 12")
                .rating("60 V")
                .state(dongle.state())
                .show(ui);
            asks.extend(relay.wanted.map(Ask::Relay));
        });
    });
}

/// A voltage with two decimals: the third is noise here.
pub(super) fn volts(volts: Option<f64>) -> Number {
    Number::of(volts, Volt::EXPR, Prefix::Unit, 2)
}

/// A length of time as a button says it.
fn length(secs: f64) -> String {
    Number::secs(Some(secs)).to_string()
}

pub(super) fn board() -> Dongle {
    Dongle {
        link: Link::Live,
        name: "board",
        plug: Plug::On,
        volts: 5.08,
        amps: 0.069,
        span: (0.046, 0.11),
        peak: None,
        max_volts: 5.5,
        max_amps: None,
        max_watts: None,
        cuts: [true, false, false],
        off_secs: 0.5,
        pulse_secs: 1e-3,
        header_vbus: false,
        relay: false,
    }
}

pub(super) fn phone() -> Dongle {
    Dongle {
        name: "phone",
        volts: 5.04,
        amps: 1.39,
        span: (1.25, 1.45),
        peak: Some(1.47),
        max_amps: Some(2.0),
        max_watts: Some(11.0),
        header_vbus: true,
        ..board()
    }
}

fn cycling() -> Dongle {
    Dongle {
        plug: Plug::Cycling(0.31),
        amps: 0.0,
        span: (0.0, 0.11),
        ..board()
    }
}

pub(super) fn tripped() -> Dongle {
    Dongle {
        name: "phone",
        plug: Plug::Tripped,
        amps: 0.0,
        span: (0.0, 1.41),
        peak: Some(1.412),
        max_amps: Some(1.0),
        max_watts: Some(5.5),
        ..board()
    }
}

pub(super) fn reading() -> Dongle {
    Dongle {
        link: Link::Reading,
        ..board()
    }
}

pub(super) fn gone() -> Dongle {
    Dongle {
        link: Link::Gone,
        ..board()
    }
}
