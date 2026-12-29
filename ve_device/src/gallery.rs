//! Every kind of control in every state, for the demo app, the pictures and the style book.
//!
//! A panel is made of these. The first column can be tried; the others hold still.

mod board;
mod cards;
mod meter;
mod power;
mod small;

pub use board::{BOARD_SIZE, board};
pub use cards::{CARDS_SIZE, cards};
pub use meter::{METER_SIZE, meter};
pub use power::{POWER_SIZE, power};
pub use small::{LINES_SIZE, STRIPS_SIZE, lines, strips};

use egui::{Align2, Id, Pos2, Rect, Sense, Stroke, Ui, UiBuilder, pos2, vec2};

use crate::look::{Font, Look};
use crate::{
    Choice, Dip, Kind, Lane, LimitBar, Live, Number, PanelButton, Pin, Shown, State, Steps,
    TextEntry, Tile, Traces, Value, WireSwitch, WordSwitch, show_as,
};

/// From one state's column to the next.
const COLUMN: f32 = 112.0;
/// The room of the controls' names.
const NAMES: f32 = 142.0;
/// The height of the row of the states' names.
const HEAD: f32 = 26.0;
/// The size of [`states`], points.
pub const STATES_SIZE: egui::Vec2 = vec2(NAMES + 10.0 * COLUMN + 10.0, 510.0);

/// Clock and data, the picture of SWD.
const SWD: Traces = &[
    &[
        (0.0, 8.0),
        (4.0, 8.0),
        (4.0, 1.0),
        (9.0, 1.0),
        (9.0, 8.0),
        (14.0, 8.0),
        (14.0, 1.0),
        (19.0, 1.0),
        (19.0, 8.0),
        (24.0, 8.0),
        (24.0, 1.0),
        (29.0, 1.0),
        (29.0, 8.0),
        (34.0, 8.0),
    ],
    &[
        (0.0, 18.0),
        (9.0, 18.0),
        (9.0, 12.0),
        (21.0, 12.0),
        (21.0, 18.0),
        (34.0, 18.0),
    ],
];

/// The columns: what a control is in, and what it is shown as.
#[derive(Clone, Copy, PartialEq)]
enum At {
    Rest,
    Pointed,
    Focused,
    On,
    Busy,
    Unread,
    NotNow,
    Gone,
    Warning,
    Trouble,
}

impl At {
    const ALL: [(Self, &'static str); 10] = [
        (Self::Rest, "at rest"),
        (Self::Pointed, "pointed at"),
        (Self::Focused, "by keyboard"),
        (Self::On, "on or picked"),
        (Self::Busy, "under way"),
        (Self::Unread, "not read yet"),
        (Self::NotNow, "not now"),
        (Self::Gone, "dongle gone"),
        (Self::Warning, "warning"),
        (Self::Trouble, "trouble"),
    ];

    /// The state with the words a control has for work, a warning and trouble.
    fn state(self, (busy, share): (&str, f32), warning: &str, trouble: &str) -> State {
        match self {
            Self::Rest | Self::Pointed | Self::Focused | Self::On => State::Ready,
            Self::Busy => State::busy(busy).at(share),
            Self::Unread => State::unread("Not read from the dongle yet."),
            Self::NotNow => {
                State::not_now("The PD source drives plug VBUS. Switch the source off first.")
            }
            Self::Gone => State::gone("The dongle is not on USB."),
            Self::Warning => State::warning(warning, "It works, but look at it."),
            Self::Trouble => State::trouble(trouble, "It does not work."),
        }
    }

    fn is_any(self, of: &[Self]) -> bool {
        of.contains(&self)
    }

    fn shown(self) -> Shown {
        match self {
            Self::Pointed => Shown::Pointed,
            Self::Focused => Shown::Focused,
            _ => Shown::AsIs,
        }
    }
}

/// What the first column's controls are set to.
#[derive(Clone)]
struct Tried {
    closed: bool,
    limit: Option<f64>,
    pull_ups: bool,
    mode: usize,
    swd: bool,
    off_secs: f64,
    name: String,
}

impl Default for Tried {
    fn default() -> Self {
        Self {
            closed: true,
            limit: Some(0.75),
            pull_ups: false,
            mode: 1,
            swd: false,
            off_secs: secs_at(0.55),
            name: "board".to_owned(),
        }
    }
}

type Draw = fn(&mut Ui, At, &mut Tried);

/// The controls: name, height of the row, where the control starts in its cell, and how it is drawn.
const ROWS: [(&str, f32, Pos2, Draw); 12] = [
    ("Switch in a wire", 58.0, pos2(0.0, 2.0), wire_switch),
    ("Value", 34.0, pos2(0.0, 7.0), value),
    ("Limit on a live value", 40.0, pos2(0.0, 7.0), limit),
    ("Switch with a word", 36.0, pos2(0.0, 6.0), word_switch),
    ("Button", 36.0, pos2(0.0, 6.0), button),
    ("Choice of a few", 36.0, pos2(0.0, 6.0), choice),
    ("Tile with a picture", 58.0, pos2(12.0, 6.0), tile),
    ("Time as a dip", 40.0, pos2(0.0, 4.0), dip),
    ("Pin or contact", 36.0, pos2(8.0, 6.0), pin),
    ("Lane", 36.0, pos2(0.0, 11.0), lane),
    ("Steps", 36.0, pos2(0.0, 6.0), steps),
    ("Text field", 36.0, pos2(0.0, 6.0), text),
];

/// Draws every control in every state, [`STATES_SIZE`] large; the controls of the first column work.
pub fn states(ui: &mut Ui) {
    let slot = Id::unique("ve_device::gallery::states");
    let mut tried = ui.data(|d| d.get_temp::<Tried>(slot)).unwrap_or_default();
    let look = Look::of(ui);
    let (rect, _) = ui.allocate_exact_size(STATES_SIZE, Sense::hover());
    let at = |column: usize, y: f32| rect.min + vec2(NAMES + column as f32 * COLUMN, y);
    for (column, (state, name)) in At::ALL.iter().enumerate() {
        let ink = look
            .tone(&state.state(("", 0.0), "", ""))
            .unwrap_or(look.ink());
        let at = at(column, HEAD / 2.0);
        look.text(ui, at, Align2::LEFT_CENTER, name, (Font::Label, ink));
    }
    let mut y = HEAD;
    for (name, height, from, draw) in ROWS {
        let line = Stroke::new(look.t.stroke.thin, look.t.colors.line);
        ui.painter().hline(rect.x_range(), rect.top() + y, line);
        let at_name = rect.min + vec2(12.0, y + height / 2.0);
        look.text(
            ui,
            at_name,
            Align2::LEFT_CENTER,
            name,
            (Font::Label, look.ink()),
        );
        for (column, (state, state_name)) in At::ALL.iter().enumerate() {
            let cell = Rect::from_min_size(
                at(column, y) + from.to_vec2(),
                vec2(COLUMN - from.x, height - from.y),
            );
            let builder = UiBuilder::new().max_rect(cell).id_salt((name, state_name));
            ui.scope_builder(builder, |ui| {
                show_as(ui, state.shown(), |ui| draw(ui, *state, &mut tried));
            });
        }
        y += height;
    }
    ui.data_mut(|d| d.insert_temp(slot, tried));
}

fn wire_switch(ui: &mut Ui, at: At, tried: &mut Tried) {
    let closed = match at {
        At::Rest => Some(tried.closed),
        At::Unread => None,
        _ => Some(!at.is_any(&[At::Busy, At::NotNow, At::Trouble])),
    };
    let state = at.state(("off 155 ms", 0.31), "on, 5.4 V", "tripped");
    let asked = WireSwitch::new("Plug VBUS", "Power to the device behind the plug.", closed)
        .state(state)
        .show(ui);
    if at == At::Rest {
        tried.closed = asked.wanted.unwrap_or(tried.closed);
    }
}

fn value(ui: &mut Ui, at: At, _: &mut Tried) {
    let volts = match at {
        At::Warning => 5.412,
        At::Trouble => 9.04,
        _ => 5.077,
    };
    let state = at.state(("reading", 0.5), "high", "too high");
    let number = Number::volts(Some(volts));
    ui.add(Value::new("Plug VBUS", "The voltage at the plug.", number).state(state));
}

fn limit(ui: &mut Ui, at: At, tried: &mut Tried) {
    let limit = match at {
        At::Rest => tried.limit,
        At::Warning | At::Trouble => Some(0.6),
        _ => Some(0.75),
    };
    let now = match at {
        At::Trouble => 0.8,
        At::Busy => 0.0,
        _ => 0.55,
    };
    let live = Live {
        now: Some(now),
        span: Some((0.4, 0.62)),
        peak: Some(0.66),
    };
    let about = "The power goes off above this current.";
    let asked = LimitBar::new("Current limit", about, Kind::Current, 0.0..=1.0)
        .live(live)
        .limit(limit)
        .written(|a| Number::amps(Some(a)))
        .state(at.state(("measuring", 0.5), "near", "over"))
        .show(ui);
    if at == At::Rest {
        tried.limit = asked.wanted.or(tried.limit);
    }
}

fn word_switch(ui: &mut Ui, at: At, tried: &mut Tried) {
    let on = match at {
        At::Rest => tried.pull_ups,
        _ => at.is_any(&[At::On, At::Gone, At::Warning]),
    };
    let about = "4.7 kΩ to VIO on both lines.";
    let asked = WordSwitch::new("Pull-ups", about, Some(on))
        .words("pull-ups", "pull-ups")
        .state(at.state(("turning on", 0.31), "weak", "failed"))
        .show(ui);
    if at == At::Rest {
        tried.pull_ups = asked.wanted.unwrap_or(tried.pull_ups);
    }
}

fn button(ui: &mut Ui, at: At, _: &mut Tried) {
    let label = match at {
        At::Warning => "Update",
        At::Trouble => "Try again",
        _ => "Cut 500 ms",
    };
    let state = at.state(("42 %", 0.42), "old firmware", "failed");
    ui.add(PanelButton::new(label, "The power goes off for 500 ms.").state(state));
}

fn choice(ui: &mut Ui, at: At, tried: &mut Tried) {
    let picked = match at {
        At::Rest => Some(tried.mode),
        At::Unread => None,
        _ => Some(1),
    };
    let choice = Choice::new("At power-on", "What the plug does at power-on.", picked)
        .item("off", "The plug starts without power.")
        .item("on", "The plug starts with power.");
    let choice = if at == At::Warning {
        choice.item_off("auto", "Set a limit first.")
    } else {
        choice.item("auto", "As it was before.")
    };
    let asked = choice
        .width(96.0)
        .state(at.state(("saving", 0.4), "no limit", "not kept"))
        .show(ui);
    if at == At::Rest {
        tried.mode = asked.wanted.unwrap_or(tried.mode);
    }
}

fn tile(ui: &mut Ui, at: At, tried: &mut Tried) {
    let picked = match at {
        At::Rest => tried.swd,
        _ => at.is_any(&[At::On, At::Busy, At::Gone, At::Warning, At::Trouble]),
    };
    let about = "Debug over the plug: clock and data.";
    let response = ui.add(
        Tile::new("SWD", about, Kind::Sideband, SWD)
            .picked(picked)
            .state(at.state(("searching", 0.4), "slow", "no answer")),
    );
    if at == At::Rest && response.clicked() {
        tried.swd = !tried.swd;
    }
}

/// The time at a share of the scale from 10 ms to 60 s.
fn secs_at(share: f64) -> f64 {
    0.01 * 6000_f64.powf(share)
}

fn dip(ui: &mut Ui, at: At, tried: &mut Tried) {
    let secs = if at == At::Rest {
        tried.off_secs
    } else {
        secs_at(0.55)
    };
    let asked = Dip::new(
        "Off time",
        "How long the power stays off.",
        secs,
        0.01..=60.0,
    )
    .state(at.state(("off", 0.4), "short", "late"))
    .show(ui);
    if at == At::Rest {
        tried.off_secs = asked.wanted.unwrap_or(tried.off_secs);
    }
}

fn pin(ui: &mut Ui, at: At, _: &mut Tried) {
    let mut pin = Pin::new("H2", "A pin of the header.");
    if at.is_any(&[At::On, At::Busy, At::Gone]) {
        pin = pin.carries(Kind::Header, "UART");
    }
    if at == At::NotNow {
        pin = pin.carries(Kind::Header, "held");
    }
    let state = at.state(("finding", 0.32), "3.3 V only", "short");
    ui.add(pin.width(88.0).state(state));
}

fn lane(ui: &mut Ui, at: At, _: &mut Tried) {
    let samples: Vec<f32> = (0_u8..33)
        .map(|i| match at {
            At::Trouble if i > 20 => 1.0,
            _ => f32::from(9 + if i % 9 < 2 { 7 } else { 0 } + i * 7 % 3),
        })
        .collect();
    let cut = [crate::Band {
        span: 0.645..=1.0,
        tone: crate::BandTone::Trouble,
        word: "cut",
    }];
    let mut lane = Lane::new("Current", "The last 8 s, up to now at the right end.")
        .trace(Kind::Current, &samples, 18.0)
        .state(at.state(("", 0.0), "near its limit", "cut"));
    match at {
        At::Warning => lane = lane.limit(18.0),
        At::Trouble => lane = lane.bands(&cut),
        _ => {}
    }
    ui.add(lane);
}

fn steps(ui: &mut Ui, at: At, _: &mut Tried) {
    let done = match at {
        At::On => 3,
        At::Busy | At::Trouble => 1,
        At::Warning => 2,
        _ => 0,
    };
    let steps = ["cable", "contract", "power"];
    let state = at.state(("asking", 0.4), "slow", "refused");
    ui.add(Steps::new("PD", "From the cable to the contract.", &steps, done).state(state));
}

fn text(ui: &mut Ui, at: At, tried: &mut Tried) {
    let current = match at {
        At::Rest => tried.name.clone(),
        At::Trouble => "too long".to_owned(),
        _ => "board".to_owned(),
    };
    let asked = TextEntry::new("Name", "Kept in the dongle.", &current)
        .state(at.state(("saving", 0.4), "not kept", "too long"))
        .show(ui);
    if at == At::Rest
        && let Some(name) = asked.wanted
    {
        tried.name = name;
    }
}
