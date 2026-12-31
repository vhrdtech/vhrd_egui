#![doc = include_str!("../README.md")]

#[cfg(feature = "view")]
mod card;
#[cfg(feature = "view")]
mod colours;
#[cfg(feature = "view")]
mod fonts;
#[cfg(feature = "view")]
mod motion;
#[cfg(feature = "view")]
mod painter;
#[cfg(feature = "view")]
mod pencil;
#[cfg(feature = "view")]
mod swatch;
mod turn;
#[cfg(feature = "view")]
mod view;

#[cfg(feature = "view")]
ve_i18n::locales!();

#[cfg(feature = "view")]
pub use card::Card;
#[cfg(feature = "view")]
pub use colours::palette;
#[cfg(feature = "view")]
pub use motion::Motion;
#[cfg(feature = "view")]
pub use painter::{ChartPainter, Fonts, Paint};
#[cfg(feature = "view")]
pub use swatch::swatch;
pub use turn::{ChartTurn, StripTurn, WheelTurn, holds, holds_strip, modifiers, zoom_factor};
#[cfg(feature = "view")]
pub use view::{AxisSpot, Boxed, ChartResponse, ChartView, Drag, Dress, Moved};
