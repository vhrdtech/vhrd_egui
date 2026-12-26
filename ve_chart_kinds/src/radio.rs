//! Charts of radio: Smith charts, S-parameters, constellations, spectral masks (CHART-7), waterfalls (CHART-9).
//!
//! Each kind is an input struct whose `draw` gives the chart and what was read from it. [`touchstone`], [`network`] and
//! [`twoport`] know no chart: they read files and compute circles, gains and noise.

mod complex;
mod constellation;
mod mask;
pub mod network;
mod plane;
mod scheme;
mod smith;
mod sweep;
pub mod touchstone;
pub mod twoport;
mod waterfall;

pub use complex::Complex;
pub use constellation::{
    Constellation, ConstellationError, ConstellationReading, Fault, Faults, FitError, Named,
    SYMBOLS_MIN,
};
pub use mask::{Level, MaskError, MaskReading, Over, SpectralMask, Verdict, Worst};
pub use plane::Part;
pub use scheme::{SCHEME_POINTS_MAX, Scheme};
pub use smith::{Ask, AskReading, GammaReading, SmithChart, SmithError, SmithReading, Trace};
pub use sweep::{
    Curve, CurveReading, DelayError, PHASE_STEP_MAX, SweepChart, SweepError, SweepMark,
    SweepReading, View,
};
pub use waterfall::{CELLS_MAX, Strongest, Waterfall, WaterfallError, WaterfallReading};
