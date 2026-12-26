//! Charts of edges and bits in time: edge timing, eyes, bathtubs (CHART-6).
//!
//! Each kind is a plain struct of its inputs. Its `draw` gives the chart and what was read; `read` gives the reading
//! alone, and the chart follows from it. Times are seconds from a moment near the data: seconds since 1970 have no digits left for picoseconds.
//!
//! - [`EdgeTiming`]: how far each edge is from its place, how long each period is, how much it differs from the next.
//! - [`Eye`]: all bits of a signal over each other, with a [`Mask`] whose hits name their bits.
//! - [`Bathtub`]: the share of wrong bits over the moment of sampling, counted and fitted parts apart.

mod bathtub;
mod edges;
mod error;
mod eye;
mod grid;
mod mask;
mod said;
mod samples;
mod stats;

pub use bathtub::{Bathtub, BathtubReading, Margin};
pub use edges::{Clock, EdgeReading, EdgeTiming, Quantity, Spread, Track};
pub use error::TimingError;
pub use eye::{BitClock, Crossings, Eye, EyeReading, Level, Opening};
pub use mask::{Hit, Mask, MaskReading};
