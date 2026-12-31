//! Paints a ruler laid out by [`ve_ruler`] with egui: the ticks of a comb, a row of labels and the pointer's tag. Colours,
//! fonts and sizes are the caller's, so a timeline and a chart look alike and each keeps its theme.

mod frame;
mod paint;

pub use frame::{Frame, PixelGrid};
pub use paint::{CombAt, TagLook, TickLook, labels, tag, ticks};
