//! The frame every vhrd egui widget sits in.
//!
//! One frame for dashboard panels, shell widgets and, later, bodies of a physics layout, in place of the
//! pieces that grew apart (the old `ve_dash::Panel` with its size switch, the status light, floating windows):
//!
//! - [`WidgetFrame`] draws it: a header with an optional LED, the title, an optional ⓘ (what the widget is,
//!   plus its own stats), a size switch and a ☰ menu; the body; an optional footer; optional sides — two for
//!   a rectangle, four for a hexagon ([`Shape::Hex`], items rotated along the slanted faces).
//! - Sizes on two axes ([`SizeMode`], [`Size`], [`HeightMode`], [`Height`], [`SizeHints`]): the width switch
//!   cycles auto / min / nom / wide, the height switch beside it auto / min / nom / tall (live when the hints
//!   have a tall form). *min* is a fixed size the widget provides; the others are layout hints its body reads;
//!   *auto* picks from the room given on each axis, with a hysteresis so nothing flips ([`auto_size`],
//!   [`auto_height`]). Both switches are painted glyphs that show the step.
//! - Body scroll ([`WidgetFrame::scroll`]): off by default; a body that overflows what the frame gives scrolls
//!   anyway and the header warns ([`WidgetFrame::scroll_fallback`], [`FrameResponse::overflow`]).
//! - Moves ([`FrameState`], [`Placement`], [`FrameAction`], [`Dock`]): the menu pops a widget out as an egui
//!   `Window` and back into the grid, or sends it to another OS window (egui multi-viewport) where it again
//!   sits in the grid or floats. The widget value and its [`FrameState`] travel as they are.
//! - Another machine ([`Remote`], [`Machine`], [`Parcel`]): offered when the app implements [`Remote`];
//!   otherwise the entry is there, disabled, and says why.
//!
//! - The edge ([`WidgetFrame::edge`], [`Edge`]): the plain border, or one lit by a glow that follows the
//!   pointer, runs round or stays at a corner ([`GlowMode`]).
//! - The owner band ([`WidgetFrame::band`], [`Owner`]): a thin strip in the colour of what the widget belongs
//!   to, along the top of the header.
//! - The app's own UI ([`WidgetFrame::header_item`], [`WidgetFrame::menu`], footer and sides): the frame
//!   gives it room and knows nothing of what it is (README "The app's own UI in the frame").
//!
//! The frame keeps no state and moves nothing itself: `show` returns the menu pick and the widget's owner (a
//! [`Dock`], or the app's own structure) carries it out.
//!
//! ```
//! # use ve_frame::{Dock, SizeHints, ViewportSlot, WidgetFrame};
//! # egui::__run_test_ui(|ui| {
//! let mut dock: Dock<String> = Dock::new();
//! dock.add("supply".to_owned());
//! let moves = dock.moves(None); // no transport to other machines
//! let mut picked = Vec::new();
//! for id in dock.ids(ViewportSlot::MAIN, false) {
//!     let slot = dock.get_mut(id).unwrap();
//!     let r = WidgetFrame::new(slot.widget.as_str())
//!         .sizes(SizeHints::new([80.0, 30.0], [200.0, 80.0], [360.0, 80.0]))
//!         .moves(&moves)
//!         .show(ui, &mut slot.frame, |ui, size| { ui.label(size.label()); });
//!     picked.extend(r.action.map(|action| (id, action)));
//! }
//! for (id, action) in picked {
//!     dock.apply(id, action);
//! }
//! # });
//! ```
//!
//! Try everything: `cargo run -p ve_demo -- --page frames`.

mod band;
mod dock;
mod edge;
mod frame;
mod ghost;
pub mod hex;
mod icon;
mod key;
mod menu;
mod notice;
mod remote;
mod size;
mod state;
mod switch;
mod wing;

pub use band::{BAND_H, Owner, paint_band};
pub use dock::{Applied, Dock, Slot, SlotId, window_title};
pub use edge::{Edge, GLOW_W, GlowMode};
pub use frame::{
    BodyArea, FloatLook, FrameResponse, HEADER_H, OVERFLOW_ON, Shape, WidgetFrame, forward_scroll,
    header_button_look, header_fill, header_led, menu_open_look, outer_width, quiet_fill,
    title_font,
};
pub use ghost::ghost_slot;
pub use hex::{HexFace, SideItem, Wing};
pub use icon::TitleIcon;
pub use key::{TileKey, clicked_header, drawn_root, drawn_tile, note_drawn, note_header};
pub use menu::{Moves, NO_REMOTE, tidy_ui};
pub use remote::{Machine, Parcel, Remote};
pub use size::{
    AUTO_HYSTERESIS, Height, HeightMode, Size, SizeHints, SizeMode, auto_height, auto_size,
};
pub use state::{
    AWAY_SECS, FrameAction, FrameState, GLOW_SECS, LandMode, PLUCK_SECS, Placement, Toward,
    ViewportSlot, ViewportTarget,
};
pub use wing::{DockWindows, Resident};

/// The status an LED shows, from `ve_dash`.
pub use ve_dash::Status;
