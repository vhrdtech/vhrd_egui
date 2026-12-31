//! The rules of a ruler, for a timeline and for the axes of a chart: exact time on a [`Grid`], the ladder of steps, how
//! long a tick is, which level has labels and where they stand, and the tag at the pointer.
//!
//! Nothing here knows a recording, a chart or a painter: a clock is its rate, a tick a number, and what is laid out is in
//! points along an axis. A tick's time and its text are exact, on integers; an `f64` is only where a thing is drawn.
//!
//! ```
//! use ve_ruler::{Grid, text::{WallShape, fmt_wall}};
//!
//! let clock = Grid::of_rate(1_000, 1).expect("a rate above 0");
//! let time = clock.tick(1_795_003_394_452);
//! assert_eq!(fmt_wall(time, &clock, WallShape::Fraction(3), true), "2026-11-18 12:03:14.452");
//! ```

pub mod comb;
pub mod date;
pub mod exact;
pub mod fit;
pub mod labels;
pub mod ladder;
pub mod tag;
pub mod text;

pub use exact::{Grid, Instant};
pub use fit::{LabelFit, Orientation};
pub use ladder::{Level, Rung};

use exact_units::{Fixed, MaybeNan, prefix::One, units::Second};

/// Seconds as a float: what is drawn from an exact time.
pub type FloatSecs = Fixed<Second, One, f64, MaybeNan>;
