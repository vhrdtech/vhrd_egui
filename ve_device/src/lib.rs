//! The parts a device panel is made of (DEV-1): the panel of a sound card, a bus, a port or a probe.
//!
//! | Need | Part |
//! |---|---|
//! | The line at the top: role, state, name | [`PanelHeader`] |
//! | A section that closes | [`Fold`] |
//! | A name and its value | [`row`] |
//! | A live number with its unit | [`Reading`] |
//! | A level with peak, held mark and limit | [`LevelBar`] |
//! | On and off in the device itself | [`HardwareSwitch`] |
//! | Something to know or to do | [`Notice`] |
//! | A setting, who set it, back to the default | [`SettingRow`] |
//! | Pins, channels, formats | [`ChannelTable`] |
//! | Nothing here yet, waiting, gone, not offered | [`PartState`] |
//! | Values of a device that is away | [`kept`] |
//!
//! Three parts come from `ve_theme`: the state badge with its reason is [`ve_theme::UiExt::badge`], the action that
//! asks first is [`ve_theme::ConfirmButton`], the button that says why it is off is [`ve_theme::ActionButton`].
//! A whole empty view is [`ve_theme::EmptyState`].
//!
//! ```no_run
//! # fn ui(ui: &mut egui::Ui, level_db: Option<&str>) {
//! use ve_device::{Fold, Reading, row};
//! Fold::new("recording", "Recording", "What the card records")
//!     .summary("48 kHz, 2 channels")
//!     .show(ui, |ui| {
//!         row(ui, "Peak", "The loudest sample of the last second", |ui| {
//!             ui.add(Reading::new("peak", level_db, "dBFS").widest("−120.0"));
//!         });
//!     });
//! # }
//! ```
//!
//! Every part draws what the caller passes and hands back what the person asked for: none talks to a device. No
//! clock, threads or files: a web crate.

mod fold;
mod header;
mod level;
mod notice;
mod reading;
mod row;
mod setting;
mod state;
mod switch;
mod table;

pub use fold::{Fold, FoldResponse};
pub use header::PanelHeader;
pub use level::{LEVEL_HEIGHT, Level, LevelBar};
pub use notice::{Notice, NoticeAction, NoticeResponse};
pub use reading::Reading;
pub use row::{NAME_WIDTH, row};
pub use setting::{SetBy, SettingRow, SettingRowResponse};
pub use state::{KEPT_OPACITY, PartState, kept};
pub use switch::{HardwareState, HardwareSwitch, HardwareSwitchResponse};
pub use table::{Cells, ChannelTable, Column, Rows, TableRow};

use egui::{Response, RichText, Ui};
use ve_theme::{Tokens, Tone};

ve_i18n::locales!();

/// What a builder keeps to draw later.
type AddUi<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// A label of `text` in `tone`'s ink, kept legible on the panel.
fn toned(ui: &mut Ui, tone: Tone, text: impl Into<RichText>) -> Response {
    let t = Tokens::of_ui(ui);
    let ink = t.legible(tone.ink(&t), ui.visuals().panel_fill);
    ui.label(text.into().color(ink))
}
