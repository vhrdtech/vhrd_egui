//! Every kind that a document can name. A new kind of `ve_chart_kinds` gets its inputs here, a line in [`KINDS`] and an
//! example in `examples/`.

mod analog;
mod lines;
mod protocol;
mod radio;
mod science;
mod timing;

use std::fmt;

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use ve_chart::Chart;

use crate::error::{DocError, KindError, Why};
use crate::read::Read;
use crate::take::{At, FieldSpec, Take, line};
use crate::tree::Tree;

/// What a kind makes of its inputs.
pub(crate) type Made = Result<(Chart, Read), DocError>;

/// A kind of chart that a document can name.
pub struct Kind {
    /// Its name.
    pub name: &'static str,
    /// The question it answers.
    pub text: &'static str,
    /// What it is for: `any`, `analog`, `timing`, `radio`, `protocol` or `science`.
    pub group: &'static str,
    pub(crate) fields: &'static [FieldSpec],
    /// A whole document of this kind, as JSON.
    pub example: &'static str,
    /// Its usual size in millimetres.
    pub(crate) size: [f32; 2],
    pub(crate) make: fn(&Tree, &At<'_>) -> Made,
}

/// Inputs that a chart is made from.
trait Input: Take {
    fn make(self, at: &At<'_>) -> Made;
}

fn make<T: Input>(tree: &Tree, at: &At<'_>) -> Made {
    T::take(tree, at)?.make(at)
}

macro_rules! kinds {
    ($($group:literal $name:literal $input:ty, [$w:literal, $h:literal], $text:literal;)+) => {
        /// Every kind, by field of use.
        pub(crate) static KINDS: &[Kind] = &[$(Kind {
            name: $name,
            text: $text,
            group: $group,
            fields: <$input>::FIELDS,
            example: include_str!(concat!("../examples/", $name, ".json")),
            size: [$w, $h],
            make: make::<$input>,
        }),+];
    };
}

kinds! {
    "any" "lines" lines::Lines, [120.0, 75.0],
        "How do one or more values run over another? Lines, points, sticks, with errors or a second axis";
    "analog" "bode" analog::Bode, [120.0, 100.0],
        "Is a loop stable, where does a filter turn? Gain and phase over frequency, with every margin";
    "analog" "step" analog::Step, [120.0, 75.0],
        "How fast and how far does a value go to its new level? Rise time, overshoot, settling";
    "timing" "edge_timing" timing::EdgeTiming, [130.0, 75.0],
        "How steady is a clock? The error of each edge or period, with its distribution";
    "timing" "eye" timing::Eye, [120.0, 85.0],
        "Can a receiver read the bits? All bits over each other, with a mask and the ones that hit it";
    "timing" "bathtub" timing::Bathtub, [120.0, 80.0],
        "How much of a bit is left at one error in 10^12? Counted and fitted shares of wrong bits";
    "radio" "smith" radio::Smith, [100.0, 100.0],
        "How do I match it? Reflections on a Smith chart, with circles of noise, gain, standing waves and stability";
    "radio" "s_parameters" radio::SParameters, [120.0, 100.0],
        "What does a network pass and reflect? S-parameters over frequency, from numbers or a Touchstone file";
    "radio" "constellation" radio::Constellation, [120.0, 85.0],
        "How good are received symbols, and is it noise, phase or gain? Symbols over their ideal points, with their error";
    "radio" "spectral_mask" radio::SpectralMask, [120.0, 75.0],
        "Does a spectrum keep to its limit? The least margin and every part over the mask";
    "radio" "waterfall" radio::Waterfall, [120.0, 110.0],
        "What was on the air, when and where? Levels over frequency and time, with the mean and the highest of each frequency";
    "protocol" "message_ladder" protocol::MessageLadder, [120.0, 110.0],
        "Who said what to whom, and how long did each answer take? Messages between partners down the time";
    "protocol" "answer_times" protocol::AnswerTimes, [130.0, 75.0],
        "How long do answers take, and how many come too late? Each wait over time, with percentiles";
    "protocol" "bus_load" protocol::BusLoad, [130.0, 95.0],
        "How full is a bus, and who fills it? The taken part of its time, by owner of the frames";
    "science" "fit" science::Fit, [120.0, 95.0],
        "Which curve describes the points? Its values with errors, how good it is, and the residuals";
    "science" "calibration" science::Calibration, [120.0, 95.0],
        "How much is in a sample? A line through standards, its detection limit, and unknowns read back";
    "science" "groups" science::Groups, [120.0, 80.0],
        "Do groups of values differ? A box for each with all its points";
    "science" "distribution" science::Distribution, [130.0, 75.0],
        "How do values spread, and are they normal? A histogram beside a normal plot";
    "science" "spectrum" science::Spectrum, [130.0, 80.0],
        "Which bands does light show? Infrared, Raman, UV-Vis and fluorescence spectra with their peaks";
    "science" "chromatogram" science::Chromatogram, [130.0, 80.0],
        "What came out when, and how much? Peaks with area, plates, tailing and resolution";
    "science" "mass_spectrum" science::MassSpectrum, [130.0, 90.0],
        "Which ion is it? Sticks of a mass spectrum, beside the isotope pattern of a formula";
    "science" "voltammogram" science::Voltammogram, [110.0, 85.0],
        "Is a reaction at an electrode reversible? A cyclic voltammogram with its peaks";
    "science" "impedance" science::Impedance, [120.0, 130.0],
        "Which circuit does a cell behave as? Its impedance as Nyquist and Bode, with a fitted circuit";
    "science" "gamma_spectrum" science::GammaSpectrum, [130.0, 80.0],
        "Which nuclides are there, and how much? Counts over energy with net areas of lines";
    "science" "decay" science::DecayCurve, [120.0, 95.0],
        "How long is a half-life? Counts over time with dead time and background taken off";
    "science" "diffraction" science::Diffraction, [130.0, 95.0],
        "Which phases are in a powder? A pattern with the lines of known crystals and a computed one";
}

impl Kind {
    /// The kind called `name`.
    pub fn named(name: &str) -> Option<&'static Self> {
        KINDS.iter().find(|k| k.name == name)
    }
}

impl fmt::Debug for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Kind").field(&self.name).finish()
    }
}

/// The whole description: its text, each field with its type, unit and default, and the example.
impl Serialize for Kind {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut out = to.serialize_map(None)?;
        out.serialize_entry("name", self.name)?;
        out.serialize_entry("group", self.group)?;
        out.serialize_entry("text", &line(self.text))?;
        out.serialize_entry("input", self.fields)?;
        let example = Tree::read(self.example).map_err(serde::ser::Error::custom)?;
        out.serialize_entry("example", &example)?;
        out.end()
    }
}

/// The error of the field `name` of `at`, or of `at` itself for an empty one.
fn wrong(at: &At<'_>, name: &str, why: impl Into<KindError>) -> DocError {
    let why = Why::Kind(why.into());
    if name.is_empty() {
        at.fail(why)
    } else {
        at.field(name, "").fail(why)
    }
}

/// The error of one entry of the field `name`.
fn wrong_entry(at: &At<'_>, name: &str, entry: usize, why: impl Into<KindError>) -> DocError {
    at.field(name, "").entry(entry).fail(Why::Kind(why.into()))
}

/// Checks that each column is as long as `want`.
fn same_length(at: &At<'_>, want: usize, columns: &[(&str, usize)]) -> Result<(), DocError> {
    match columns.iter().find(|(_, got)| *got != want) {
        Some(&(name, got)) => Err(at.field(name, "").fail(Why::Lengths { want, got })),
        None => Ok(()),
    }
}

/// Checks that a list of what costs much is short.
fn at_most(
    at: &At<'_>,
    name: &str,
    what: &'static str,
    got: usize,
    most: usize,
) -> Result<(), DocError> {
    if got > most {
        return Err(at.field(name, "").fail(Why::TooMuch { what, most }));
    }
    Ok(())
}
