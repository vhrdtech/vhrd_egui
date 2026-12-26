#![doc = include_str!("../README.md")]

mod card;
mod colours;
mod gestures;
mod painter;
mod pencil;
mod view;

ve_i18n::locales!();

pub use card::Card;
pub use colours::palette;
pub use gestures::{Gestures, HeldKey};
pub use painter::{ChartPainter, Fonts, Paint};
pub use view::{BoxDoes, Boxed, ChartResponse, ChartView};
