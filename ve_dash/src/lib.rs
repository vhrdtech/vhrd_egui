//! btop-style dashboard building blocks for egui.
//!
//! Small, composable pieces for status dashboards: a dark [`Theme`] with
//! CVD-validated colors, a [`History`] ring buffer, a [`Decay`]
//! VU-style value smoother, and widgets —
//! [`Sparkline`] (filled line chart with hover readout, optional load colors), [`Meter`]
//! (segmented block meter with a heat gradient and a [`Blocks`] count, 10 by default), [`StatusLight`]
//! (glowing dot + label), [`StatTile`] (headline number); the frame around them is `ve_frame::WidgetFrame`. A number that changes is a [`Reading`], drawn by a
//! [`Readout`], a [`StatTile`] or an [`ActionChip`]: its digits, sign and unit keep their places. [`steady_width`] does
//! that for text that is no number, [`Settle`] and [`settled`] show a short-lived state only once it lasted, [`StatusSlot`]
//! is the reserved line it goes to instead, and [`SteadyColumn`] aligns the first cell of list rows without a hard-coded width.
//!
//! Charts over calendar days: [`Burndown`] (open work per day, closed bars, ideal and trend) and [`Gantt`]
//! (grouped rows of bars and milestones with dependency arrows, zoom and pan), both on a [`Day`] axis.
//!
//! `SegBar` and `Segments` are deprecated: folded into [`Meter`] and [`Blocks`].
//!
//! Colors come from `ve_theme`'s design tokens ([`Theme::from_tokens`]); apps turn the whole
//! look on with `ve_theme::setup(ctx)`, which also installs the brand fonts. ve_dash's own
//! `install_fonts` is deprecated and forwards to `ve_theme::install_fonts`.
//!
//! Run the demo: `cargo run -p ve_demo -- --page dash`.

mod bar;
mod burndown;
mod chip;
mod column;
mod day;
mod decay;
mod gantt;
mod glyph;
mod history;
mod info;
mod meter;
mod reading;
mod readout;
mod segbar;
mod settle;
mod sparkline;
mod stat;
mod status;
mod steady;
mod theme;

pub use bar::{
    BarOutput, BarSettings, BarStyle, BottomBar, Clock, Item, Job, Jobs, MESSAGES_MAX, Message,
    MessageAction, MessageHandle, Messages, ProgressStrip, wall_clock,
};
pub use burndown::{BurnSeries, Burndown, BurndownResponse, BurndownStyle, Ideal, Trend};
pub use chip::ActionChip;
pub use column::SteadyColumn;
pub use day::{AxisStyle, Day, Tick, TickKind, day_ticks};
pub use decay::Decay;
pub use gantt::{
    Gantt, GanttBar, GanttLink, GanttMarker, GanttMilestone, GanttResponse, GanttRow, GanttStyle,
    GanttView,
};
pub use glyph::Glyph;
pub use history::History;
pub use info::{ICON, ICON_STROKE, icon_center, icon_ink, info_icon, paint_info, paint_menu};
pub use meter::{Blocks, Meter};
pub use reading::{Reading, ReadingText};
pub use readout::Readout;
#[allow(deprecated)]
pub use segbar::{SegBar, Segments, lit_segments};
pub use settle::{
    HOLD_S, Settle, SlotLine, StatusSlot, release_settled, settled, settled_in, settled_with,
};
pub use sparkline::{Sparkline, age_label};
pub use stat::StatTile;
pub use status::{Status, StatusLight};
pub use steady::{reset_steady, steady_of, steady_width};
pub use theme::{DARK, Theme, heat, load_color};

/// IBM Plex Sans Regular, TTF bytes.
#[cfg(feature = "fonts")]
#[deprecated(since = "0.9.0", note = "moved to ve_theme::PLEX_SANS")]
pub const PLEX_SANS: &[u8] = ve_theme::PLEX_SANS;

/// IBM Plex Mono Regular, TTF bytes.
#[cfg(feature = "fonts")]
#[deprecated(since = "0.9.0", note = "moved to ve_theme::PLEX_MONO")]
pub const PLEX_MONO: &[u8] = ve_theme::PLEX_MONO;

/// Install the brand fonts. Moved to `ve_theme`; prefer `ve_theme::setup`, which installs them together
/// with the dark and light styles.
#[cfg(feature = "fonts")]
#[deprecated(
    since = "0.9.0",
    note = "use ve_theme::setup (fonts + styles) or ve_theme::install_fonts"
)]
pub fn install_fonts(ctx: &egui::Context) {
    ve_theme::install_fonts(ctx);
}
