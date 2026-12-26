#![doc = include_str!("../README.md")]

mod card;
mod colours;
mod fonts;
mod painter;
mod pencil;
mod swatch;
mod turn;
mod view;

ve_i18n::locales!();

pub use card::Card;
pub use colours::palette;
pub use painter::{ChartPainter, Fonts, Paint};
pub use swatch::swatch;
pub use turn::{ChartTurn, StripTurn, WheelTurn, holds, holds_strip, modifiers, zoom_factor};
pub use view::{Boxed, ChartResponse, ChartView, Drag, Dress, Moved};
