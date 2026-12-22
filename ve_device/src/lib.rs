//! The parts a device panel is made of (DEV-2): the panel of a power switch, a debug probe, a sound card, a bus.
//!
//! A control shows the thing it changes: a limit is a mark on the live value, an off time is the dip it makes, a
//! switch is a gap in the wire. Every part takes the same [`State`], and a state looks the same on all of them.
//!
//! | Need | Part |
//! |---|---|
//! | On and off of something with a wire | [`WireSwitch`] in a [`wire_row`] with [`Wire`] and [`PlugEnd`] |
//! | On and off of anything else | [`WordSwitch`] |
//! | A live number with its unit | [`Value`] of a [`Number`] |
//! | A limit | [`LimitBar`] |
//! | Something done once, and how far it is | [`PanelButton`] |
//! | One of a few | [`Choice`]; with a picture each, [`Tile`] |
//! | A time | [`Dip`] |
//! | A pin or a contact | [`Pin`] |
//! | The board with what its pins and copper carry | [`BoardPicture`] of a [`Board`] |
//! | The contacts of a USB-C plug | [`PlugFront`] |
//! | The last seconds | [`Lane`] |
//! | How far something got | [`Steps`] |
//! | A text the device keeps | [`TextEntry`] |
//! | A name beside any of them | [`row`] |
//! | One of several lines that an action takes along | [`Tick`] |
//! | A contact of its own: a relay | [`ContactBox`] |
//! | The panel around them | [`PanelCard`] with [`Section`]s and a [`block`] |
//! | The same panel in a line of 28 points | [`PanelLine`] |
//! | The same device at an edge, 64 points wide | [`Strip`] with [`StripValue`], [`StripSwitch`], [`StripButton`], [`StripTag`] |
//!
//! ```no_run
//! # fn ui(ui: &mut egui::Ui, on: Option<bool>, waits_for: Option<bool>) {
//! use ve_device::{State, WireSwitch};
//! let state = match (on, waits_for) {
//!     (_, Some(wanted)) => State::switching(wanted),
//!     (None, _) => State::unread("Not read from the dongle yet."),
//!     _ => State::Ready,
//! };
//! let asked = WireSwitch::new("Plug VBUS", "Power to the device", on).state(state).show(ui);
//! if let Some(on) = asked.wanted {
//!     // ask the device; `on` changes when it answered
//! }
//! # }
//! ```
//!
//! Colours: green is live or on, blue is work under way, amber and the red of trouble always come with a word or a
//! sign. The brand red is a thin mark of what is picked or where the keyboard is, never a state. A [`Kind`] of value
//! has one colour and one [`sign`] everywhere.
//!
//! Every part draws what the caller passes and hands back what the person asked for ([`Asked`]): none talks to a
//! device. No clock, threads or files: a web crate.

mod asked;
mod base;
mod board;
mod button;
mod choice;
mod dip;
pub mod gallery;
mod kind;
mod lane;
mod limit;
mod line;
mod look;
mod number;
mod panel;
mod pin;
mod plug_front;
mod row;
pub mod sign;
mod state;
mod steps;
mod strip;
mod switch;
mod text;
mod tick;
mod tile;
mod value;
mod wire;

pub use asked::Asked;
pub use base::{Shown, show_as};
pub use board::{Board, BoardPart, BoardPicture, BoardShown, Copper, PathError};
pub use button::PanelButton;
pub use choice::Choice;
pub use dip::Dip;
pub use kind::Kind;
pub use lane::{Band, BandTone, Lane};
pub use limit::{LimitBar, Live};
pub use line::{LineShown, PanelLine};
pub use number::Number;
pub use panel::{PanelCard, PanelShown, Section, block};
pub use pin::Pin;
pub use plug_front::{PlugContact, PlugFront};
pub use row::{NAME_WIDTH, row, row_with};
pub use state::State;
pub use steps::Steps;
pub use strip::{Strip, StripButton, StripSwitch, StripTag, StripValue};
pub use switch::WordSwitch;
pub use text::TextEntry;
pub use tick::Tick;
pub use tile::{Tile, Traces};
pub use value::Value;
pub use wire::{ContactBox, Flow, PlugEnd, Wire, WireSwitch, wire_row};

ve_i18n::locales!();
