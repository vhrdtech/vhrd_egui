//! Menu building blocks (THM-55): the parts of a settings menu that opens on a thing (a lane, a track, a node), drawn
//! close together so that a dozen choices fit one panel, and three ways to arrange them.
//!
//! The arrangements, each built from the same parts:
//! - [`menu_panel`]: everything on one panel: a [`Header`], [`Group`]s of [`Row`]s, a [`footer`].
//! - [`FlyoutMenu`] (THM-56): a short menu whose rows say what holds now; each opens its controls beside it.
//! - [`SideTabs`] (THM-57): tabs down the side, the panel one size whatever the tab holds.
//!
//! The parts:
//! - [`Header`]: the thing's name, a line about it, its colour, and [`IconButton`]s; [`footer`] with
//!   [`LinkButton`]s; [`NotFor`]: one greyed line naming what never applies here, each name saying why.
//! - [`Row`]: a label and its control. The control is any widget; these are made for it:
//!   [`Segmented`](crate::props::Segmented) in its `edge` look, [`StopSlider`], [`ColorRow`], [`ColorMapRow`] with
//!   [`LevelBar`], [`SplitBar`], [`DigitsPicker`], [`CountField`].
//! - [`Tiles`]: a grid of things to start, each a picture over its name.
//! - [`StateMark`]: what a computed thing is doing, as a mark: the pie that fills while it computes, a tick after.
//! - [`Picture`]: the small drawing a segment, tile, row or button shows.
//!
//! Every part takes a tooltip and `disabled_because`: an off part stays in its place, dimmed, and gives the reason on
//! hover and, reached with the keyboard, on focus. Tab and the arrow keys reach every part; a slider, a bar and the
//! digits take the arrow keys themselves.
//!
//! ```ignore
//! menu_panel(ui, PANEL_WIDTH, |ui| {
//!     Header::new("3V3 rail").subtitle("series · f32 · V").color(lane).show(ui, |ui| {
//!         ui.add(IconButton::new(hide, "Hide lane").tooltip("Left out until it is shown again"));
//!     });
//!     Group::new("Look").show(ui, |ui| {
//!         Row::new("Channels").disabled_because(one_channel).show(ui, |ui| channels(ui, &mut look));
//!     });
//! });
//! ```

mod button;
mod color_map;
mod color_row;
mod digits;
mod flyout;
mod look;
mod not_for;
mod panel;
mod picture;
mod say;
mod side_tabs;
mod split_bar;
mod state_mark;
mod steps;
mod stop_slider;
mod tiles;

pub use button::{IconButton, LinkButton};
pub use color_map::{ColorMap, ColorMapRow, Level, LevelBar};
pub use color_row::{ColorPick, ColorRow, Swatch};
pub use digits::{DigitsPicker, SIGNIFICANT_DIGITS_MAX};
pub use flyout::{FLYOUT_WIDTH, FlyoutMenu, FlyoutRow, FlyoutRows, MENU_WIDTH};
pub(crate) use look::{Look, OFF_OPACITY};
pub use not_for::NotFor;
pub use panel::{Group, Header, PANEL_WIDTH, Row, footer, menu_panel};
pub use picture::Picture;
pub use side_tabs::{SideTab, SideTabs, TABBED_WIDTH};
pub use split_bar::SplitBar;
pub use state_mark::{MARK_SIZE, StateMark, UNKNOWN_SHARE};
pub use steps::CountField;
pub use stop_slider::StopSlider;
pub use tiles::{Tile, Tiles};
