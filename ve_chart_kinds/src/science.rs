//! Charts of the sciences: fits, spectra, decays, diffraction (CHART-8).
//!
//! Every kind is a plain struct made with its constructor. Its `draw` gives the chart and what was read. A reading that
//! the data do not allow is an `Err` that says why, and the chart says it too.

mod calibration;
mod decay;
mod fit;
mod gamma;
mod input;
mod least;
mod model;
mod stats;

pub use calibration::{Calibration, CalibrationRead, NoAmount, Unknown, UnknownRead};
pub use decay::{Background, Decay, DecayRead, HalfLife, NoHalfLife};
pub use fit::{Errors, Fit, FitRead, Fitted, NoFit, Parameter, Quality};
pub use gamma::{
    CountScale, EnergyScale, Gamma, GammaLine, GammaRead, LineRead, NoPeak, Resolution, Shape,
};
pub use input::{InputError, Quantity, VALUES_MAX};
pub use model::{Model, POWER_MAX};
