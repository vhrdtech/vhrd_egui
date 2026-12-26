//! Charts of the sciences: fits, spectra, decays, diffraction (CHART-8).
//!
//! Every kind is a plain struct made with its constructor. Its `draw` gives the chart and what was read. A reading that
//! the data do not allow is an `Err` that says why, and the chart says it too.

mod calibration;
mod cell;
mod chromatogram;
mod crystal;
mod decay;
mod diffraction;
mod distribution;
mod dual;
mod elements;
mod fit;
mod formula;
mod gamma;
mod groups;
mod input;
mod least;
mod mass;
mod model;
mod peaks;
mod spectrum;
mod stats;
mod voltammogram;

pub use calibration::{Calibration, CalibrationRead, NoAmount, Unknown, UnknownRead};
pub use cell::{CellImpedance, CellRead, Circuit, CircuitRead, NoCircuit};
pub use chromatogram::{Chromatogram, ChromatogramRead, NoArea, PeakRead};
pub use crystal::{Centring, Reflection, UnitCell};
pub use decay::{Background, Decay, DecayRead, HalfLife, NoHalfLife};
pub use diffraction::{
    Agreement, COPPER_K_ALPHA_1, Computed, Diffraction, DiffractionPeak, DiffractionRead, Phase,
};
pub use distribution::{NoVerdict, Normality, Sample, SampleRead};
pub use fit::{Errors, Fit, FitRead, Fitted, NoFit, Parameter, Quality};
pub use formula::{Ion, IsotopePeak};
pub use gamma::{
    CountScale, EnergyScale, Gamma, GammaLine, GammaRead, LineRead, NoPeak, Resolution, Shape,
};
pub use groups::{Five, GroupRead, Groups, GroupsRead};
pub use input::{InputError, Quantity, VALUES_MAX};
pub use mass::{MassRead, MassSpectrum, NoPattern, PatternPeak, PatternRead};
pub use model::{Model, POWER_MAX};
pub use spectrum::{
    Light, Spectrum, SpectrumBand, SpectrumCurve, SpectrumCurveRead, SpectrumPeak, SpectrumRead,
    Technique,
};
pub use voltammogram::{Convention, NoWave, Voltammogram, VoltammogramRead, Wave};
