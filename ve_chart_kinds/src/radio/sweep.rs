//! S-parameters over frequency: magnitude, phase, group delay and the Smith chart under each other, with markers.

use std::fmt;

use ve_chart::{
    AngleUnit, Axis, AxisOf, Chart, Column, DataError, DecibelOf, Gap, GapWhy, Layer, Look, Mark,
    Name, Pane, Role, Rule, Scale, Series, Smith, Span, Symbol, Unit, Xy,
};

use super::complex::amplitude_level;
use super::network::Network;
use super::plane::{between, find, is_rising, series};
use super::{Complex, GammaReading};

/// The widest step of the phase from one frequency to the next that a delay is read from, in degrees.
///
/// A step looks the same with a whole turn more, so a true one of up to 270° is found out.
pub const PHASE_STEP_MAX: f64 = 90.0;

/// One S-parameter over the frequencies of a chart.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Curve {
    /// Its name, such as `S21`.
    pub name: String,
    /// Its value at each frequency.
    pub values: Vec<Complex>,
    /// The reference resistance in ohms of a reflection; `None` for what passes from port to port.
    pub reflects: Option<f64>,
}

impl Curve {
    /// What passes from one port to another.
    pub fn passing(name: impl Into<String>, values: Vec<Complex>) -> Self {
        Self {
            name: name.into(),
            values,
            reflects: None,
        }
    }

    /// The reflection of a port with a reference resistance in ohms.
    pub fn reflection(name: impl Into<String>, values: Vec<Complex>, reference: f64) -> Self {
        Self {
            name: name.into(),
            values,
            reflects: Some(reference),
        }
    }
}

/// A pane of a chart of S-parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum View {
    /// Decibels.
    Magnitude,
    /// Degrees from −180 to 180.
    Phase,
    /// How long a narrow signal takes.
    Delay,
    /// The reflections on a Smith chart.
    Smith,
}

/// Charts of S-parameters under each other, over one axis of frequency.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SweepChart {
    /// The frequencies in hertz, rising.
    pub frequency: Vec<f64>,
    /// The S-parameters.
    pub curves: Vec<Curve>,
    /// The panes from the top down; the Smith chart always comes last.
    pub views: Vec<View>,
    /// Frequencies in hertz at which every curve is read.
    pub markers: Vec<f64>,
}

impl SweepChart {
    /// `curves` over `frequency` in hertz, as magnitude and phase.
    pub fn new(frequency: Vec<f64>, curves: Vec<Curve>) -> Self {
        Self {
            frequency,
            curves,
            views: vec![View::Magnitude, View::Phase],
            markers: Vec::new(),
        }
    }

    /// The parameters of a network `to` a port and `from` a port, counted from 1; `None` for a port it does not have.
    pub fn of(network: &Network, parameters: &[[usize; 2]]) -> Option<Self> {
        let curves = parameters.iter().map(|&[to, from]| {
            Some(Curve {
                name: network.name(to, from)?,
                values: network.curve(to, from)?,
                reflects: (to == from).then(|| network.reference(to)).flatten(),
            })
        });
        let curves = curves.collect::<Option<_>>()?;
        Some(Self::new(network.frequency().to_vec(), curves))
    }

    /// With these panes.
    #[must_use]
    pub fn views(mut self, views: impl IntoIterator<Item = View>) -> Self {
        self.views = views.into_iter().collect();
        self
    }

    /// Read at `frequency` in hertz.
    #[must_use]
    pub fn marker(mut self, frequency: f64) -> Self {
        self.markers.push(frequency);
        self
    }
}

/// Why there is no group delay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DelayError {
    /// It takes two frequencies.
    OnePoint,
    /// The phase turns by more than [`PHASE_STEP_MAX`] between two frequencies, or has none.
    WideStep,
}

impl fmt::Display for DelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OnePoint => write!(f, "a delay needs two frequencies"),
            Self::WideStep => write!(f, "the frequencies are too far apart for a delay"),
        }
    }
}

impl std::error::Error for DelayError {}

/// A curve at a marker.
#[derive(Clone, Debug, PartialEq)]
pub struct SweepMark {
    /// Its value.
    pub value: Complex,
    /// Its magnitude in decibels.
    pub level: f64,
    /// Its phase in degrees, from −180 to 180.
    pub degrees: f64,
    /// Its group delay in seconds.
    // spirit-level: allow(exact-units-quantity) a kind reads plain numbers, as the f64 columns of a chart hold them
    pub delay: Result<f64, DelayError>,
    /// What a reflection means.
    pub reflection: Option<GammaReading>,
}

/// What a curve tells as a whole.
#[derive(Clone, Debug, PartialEq)]
pub struct CurveReading {
    /// Where it is lowest: hertz and decibels.
    pub lowest: Option<[f64; 2]>,
    /// Where it is highest: hertz and decibels.
    pub highest: Option<[f64; 2]>,
    /// The frequencies without a group delay.
    pub delays_missing: usize,
}

/// What a chart of S-parameters tells.
#[derive(Clone, Debug, PartialEq)]
pub struct SweepReading {
    /// By curve.
    pub curves: Vec<CurveReading>,
    /// By marker, then by curve; `None` for a marker outside the frequencies.
    pub markers: Vec<Vec<Option<SweepMark>>>,
}

/// Why there is no chart.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum SweepError {
    /// No pane, no curve or no frequency.
    Empty,
    /// The frequencies do not rise.
    Frequency,
    /// A curve has another count of values, or one that is not finite.
    Curve {
        /// Which curve.
        at: usize,
    },
    /// A Smith chart without a reflection, or of reflections with different references.
    Smith,
    /// The core refuses the data.
    Data(DataError),
}

impl fmt::Display for SweepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "no pane, no curve or no frequency"),
            Self::Frequency => write!(f, "the frequencies do not rise"),
            Self::Curve { at } => write!(f, "curve {at} has no finite value for each frequency"),
            Self::Smith => write!(f, "a Smith chart needs reflections about one resistance"),
            Self::Data(_) => write!(f, "the points cannot be drawn"),
        }
    }
}

impl std::error::Error for SweepError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Data(e) => Some(e),
            _ => None,
        }
    }
}

impl From<DataError> for SweepError {
    fn from(e: DataError) -> Self {
        Self::Data(e)
    }
}

/// The group delay in seconds at each frequency: the slope of the phase, from the points beside it.
///
/// Inside it is exact for a phase that bends evenly, at uneven steps too.
pub(super) fn delays(frequency: &[f64], values: &[Complex]) -> Vec<Result<f64, DelayError>> {
    let steps: Vec<(f64, f64)> = values
        .windows(2)
        .zip(frequency.windows(2))
        .map(|(v, f)| {
            let turn = (v[1] / v[0]).degrees();
            let is_clear = turn.abs() <= PHASE_STEP_MAX && v[0].abs() > 0.0 && v[1].abs() > 0.0;
            // a whole turn over a hertz is a second
            let turn = if is_clear { -turn / 360.0 } else { f64::NAN };
            (f[1] - f[0], turn / (f[1] - f[0]))
        })
        .collect();
    let slope = |row: usize| {
        let before = row.checked_sub(1).and_then(|b| steps.get(b));
        let slope = match (before, steps.get(row)) {
            (Some((a, left)), Some((b, right))) => (left * b + right * a) / (a + b),
            (Some((_, only)), None) | (None, Some((_, only))) => *only,
            (None, None) => return Err(DelayError::OnePoint),
        };
        if slope.is_finite() {
            Ok(slope)
        } else {
            Err(DelayError::WideStep)
        }
    };
    (0..values.len()).map(slope).collect()
}

/// The phase in degrees with a break where it passes ±180.
fn phase(frequency: &[f64], values: &[Complex]) -> Result<Series, DataError> {
    let (mut x, mut y) = (Vec::new(), Vec::new());
    let mut last: Option<(f64, f64)> = None;
    for (f, v) in frequency.iter().zip(values) {
        let here = if v.abs() > 0.0 { v.degrees() } else { f64::NAN };
        if let Some((before, from)) = last {
            let jump = here - from;
            if jump.abs() > 180.0 {
                let edge = 180.0 * from.signum();
                let whole = jump - 360.0 * jump.signum();
                let at = before + (f - before) * ((edge - from) / whole).clamp(0.0, 1.0);
                x.extend([at, at, at]);
                y.extend([edge, f64::NAN, -edge]);
            }
        }
        x.push(*f);
        y.push(here);
        last = here.is_finite().then_some((*f, here));
    }
    Series::new(x, y)
}

/// The rows without a delay as gaps.
fn delay_series(
    frequency: &Column,
    delays: &[Result<f64, DelayError>],
) -> Result<Series, DataError> {
    let mut gaps: Vec<Gap> = Vec::new();
    for (row, _) in delays.iter().enumerate().filter(|(_, d)| d.is_err()) {
        match gaps.last_mut() {
            Some(gap) if gap.rows.end == row => gap.rows.end = row + 1,
            _ => gaps.push(Gap {
                rows: row..row + 1,
                why: GapWhy::NotTrusted,
            }),
        }
    }
    let y = delays.iter().map(|d| *d.as_ref().unwrap_or(&f64::NAN));
    Series::with_gaps(frequency.clone(), y.collect::<Column>(), gaps)
}

impl SweepChart {
    /// The chart and what its curves and markers read.
    pub fn draw(&self) -> Result<(Chart, SweepReading), SweepError> {
        self.check()?;
        let delays: Vec<_> = self
            .curves
            .iter()
            .map(|c| delays(&self.frequency, &c.values))
            .collect();
        let curves = self.curves.iter().zip(&delays);
        let reading = SweepReading {
            curves: curves.map(|(c, d)| self.read_curve(c, d)).collect(),
            markers: self.read_markers(&delays),
        };
        let mut panes: Vec<Pane> = Vec::new();
        let is_smith = |view: &&View| **view == View::Smith;
        for view in self.views.iter().filter(|v| !is_smith(v)) {
            let pane = self.pane(*view, panes.is_empty(), &delays, &reading)?;
            panes.push(pane);
        }
        if self.views.iter().any(|v| is_smith(&v)) {
            panes.push(self.smith(&reading)?);
        }
        Ok((Chart::new(panes), reading))
    }

    fn check(&self) -> Result<(), SweepError> {
        if self.views.is_empty() || self.curves.is_empty() || self.frequency.is_empty() {
            return Err(SweepError::Empty);
        }
        if !is_rising(&self.frequency) {
            return Err(SweepError::Frequency);
        }
        let is_whole = |c: &Curve| {
            c.values.len() == self.frequency.len() && c.values.iter().all(|v| v.is_finite())
        };
        match self.curves.iter().position(|c| !is_whole(c)) {
            Some(at) => Err(SweepError::Curve { at }),
            None => Ok(()),
        }
    }

    fn read_curve(&self, curve: &Curve, delays: &[Result<f64, DelayError>]) -> CurveReading {
        let levels = self.frequency.iter().zip(&curve.values);
        let levels = levels.map(|(f, v)| [*f, amplitude_level(v.abs())]);
        let mut finite: Vec<[f64; 2]> = levels.filter(|l| l[1].is_finite()).collect();
        finite.sort_by(|a, b| a[1].total_cmp(&b[1]));
        CurveReading {
            lowest: finite.first().copied(),
            highest: finite.last().copied(),
            delays_missing: delays.iter().filter(|d| d.is_err()).count(),
        }
    }

    fn read_markers(&self, delays: &[Vec<Result<f64, DelayError>>]) -> Vec<Vec<Option<SweepMark>>> {
        let read = |at: f64, curve: &Curve, delays: &[Result<f64, DelayError>]| {
            let place = find(&self.frequency, at)?;
            let value = between(&curve.values, place);
            let (row, share) = place;
            let delay = match delays.get(row + 1) {
                Some(next) if share > 0.0 => {
                    delays[row].and_then(|a| next.map(|b| a + (b - a) * share))
                }
                _ => delays[row],
            };
            Some(SweepMark {
                value,
                level: amplitude_level(value.abs()),
                degrees: value.degrees(),
                delay,
                reflection: curve.reflects.map(|r| GammaReading::new(value, r)),
            })
        };
        let of = |at: &f64| {
            let curves = self.curves.iter().zip(delays);
            curves.map(|(c, d)| read(*at, c, d)).collect()
        };
        self.markers.iter().map(of).collect()
    }

    /// The vertical axis of a pane.
    fn axis(
        &self,
        view: View,
        is_first: bool,
        delays: &[Vec<Result<f64, DelayError>>],
        reading: &SweepReading,
    ) -> Axis {
        let axis = match view {
            View::Phase => Axis::new("Phase", "°").scale(Scale::Angle(AngleUnit::Degrees)),
            View::Delay => Axis::new("Group delay", "s"),
            View::Magnitude | View::Smith => {
                Axis::new("Magnitude", "dB").scale(Scale::Decibel(DecibelOf::Level))
            }
        };
        let span = match view {
            View::Phase => Span::new(-180.0, 180.0),
            // room for the names of the markers over the curves
            View::Magnitude if is_first && !self.markers.is_empty() => {
                let highest = reading.curves.iter().filter_map(|c| c.highest);
                let lowest = reading.curves.iter().filter_map(|c| c.lowest);
                let high = highest.fold(f64::NEG_INFINITY, |a, b| a.max(b[1]));
                let low = lowest.fold(f64::INFINITY, |a, b| a.min(b[1]));
                Span::new(low, high + 0.15 * (high - low))
            }
            // an axis without a single delay
            View::Delay if delays.iter().flatten().all(|d| d.is_err()) => Span::new(0.0, 1e-9),
            _ => None,
        };
        match span {
            Some(span) => axis.over(span),
            None => axis,
        }
    }

    /// What the markers read from curve `at`, at its points.
    fn names(&self, view: View, at: usize, reading: &SweepReading) -> Vec<Name> {
        let marks = self.markers.iter().zip(&reading.markers);
        let name = |(f, marks): (&f64, &Vec<Option<SweepMark>>)| {
            let mark = marks[at].as_ref()?;
            let (value, unit) = match view {
                View::Phase => (mark.degrees, "°"),
                View::Delay => (mark.delay.ok()?, "s"),
                View::Magnitude | View::Smith => (mark.level, "dB"),
            };
            let text = match self.curves.len() {
                1 => short(value, unit),
                _ => format!("{} {}", self.curves[at].name, short(value, unit)),
            };
            value.is_finite().then(|| Name::new([*f, value], text))
        };
        marks.filter_map(name).collect()
    }

    fn pane(
        &self,
        view: View,
        is_first: bool,
        delays: &[Vec<Result<f64, DelayError>>],
        reading: &SweepReading,
    ) -> Result<Pane, DataError> {
        let frequency: Column = self.frequency.clone().into();
        let axis = self.axis(view, is_first, delays, reading);
        let mut layers = Vec::new();
        let is_inside = |f: &&f64| find(&self.frequency, **f).is_some();
        for at in self.markers.iter().filter(is_inside) {
            let look = Look::role(Role::Quiet).width(1.0);
            let look = if is_first { look } else { look.unnamed() };
            let name = Unit::new("Hz").text(*at);
            layers.push(Layer::new(name, Mark::Rule(Rule::X(*at)), look));
        }
        let mut names = Vec::new();
        for (at, curve) in self.curves.iter().enumerate() {
            let y = match view {
                View::Phase => phase(&self.frequency, &curve.values)?,
                View::Delay => delay_series(&frequency, &delays[at])?,
                View::Magnitude | View::Smith => {
                    let levels = curve.values.iter().map(|v| amplitude_level(v.abs()));
                    Series::new(frequency.clone(), levels.collect::<Column>())?
                }
            };
            layers.push(Layer::new(
                &curve.name,
                Mark::Line(y),
                Look::series(at as u8),
            ));
            names.extend(self.names(view, at, reading));
        }
        layers.extend(marker_layers(names)?);
        if view == View::Delay {
            layers.extend(self.no_delay(delays));
        }
        let x = if is_first {
            AxisOf::from(Axis::new("Frequency", "Hz"))
        } else {
            AxisOf::Before
        };
        Ok(Pane::new(Xy::new(x, axis), layers))
    }

    /// Why a delay is missing, in the widest gap of the first curve that has one.
    fn no_delay(&self, delays: &[Vec<Result<f64, DelayError>>]) -> Option<Layer> {
        let gaps = delays.iter().find(|d| d.iter().any(|d| d.is_err()))?;
        let mut widest = 0..0;
        let mut row = 0;
        for part in gaps.chunk_by(|a, b| a.is_err() == b.is_err()) {
            if part[0].is_err() && part.len() > widest.len() {
                widest = row..row + part.len();
            }
            row += part.len();
        }
        let why = gaps[widest.start].err()?;
        let mut known: Vec<f64> = delays.iter().flatten().filter_map(|d| d.ok()).collect();
        known.sort_by(f64::total_cmp);
        let height = known.get(known.len() / 2).copied().unwrap_or(0.5e-9);
        let ends = [widest.start, widest.end - 1].map(|k| self.frequency[k]);
        let at = [f64::midpoint(ends[0], ends[1]), height];
        let mark = Mark::Names(vec![Name::new(at, why.to_string())]);
        Some(Layer::new("", mark, Look::role(Role::Outline)))
    }

    fn smith(&self, reading: &SweepReading) -> Result<Pane, SweepError> {
        let mut references = self.curves.iter().filter_map(|c| c.reflects);
        let reference = references.next().ok_or(SweepError::Smith)?;
        if !(reference > 0.0 && reference.is_finite()) || references.any(|r| r != reference) {
            return Err(SweepError::Smith);
        }
        let mut layers = Vec::new();
        let mut names = Vec::new();
        for (at, curve) in self.curves.iter().enumerate() {
            if curve.reflects.is_none() {
                continue;
            }
            let mark = Mark::Line(series(curve.values.iter().copied())?);
            layers.push(Layer::new(&curve.name, mark, Look::series(at as u8)));
            for (f, marks) in self.markers.iter().zip(&reading.markers) {
                let text = Unit::new("Hz").text(*f);
                names.extend(marks[at].as_ref().map(|m| Name::new(m.value.point(), text)));
            }
        }
        layers.extend(marker_layers(names)?);
        Ok(Pane::new(Smith::in_ohms(reference), layers).share(2.0))
    }
}

/// A value with three digits, as many as a chart can show.
fn short(value: f64, unit: &str) -> String {
    let decade = libm::floor(libm::log10(value.abs())).clamp(-300.0, 300.0);
    let step = libm::exp10((decade - 2.0).abs());
    let rounded = if value == 0.0 {
        0.0
    } else if decade < 2.0 {
        (value * step).round() / step
    } else {
        (value / step).round() * step
    };
    Unit::new(unit).text(rounded)
}

/// Rings at the points of `names`, and the names.
fn marker_layers(names: Vec<Name>) -> Result<Vec<Layer>, DataError> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let points = names.iter().map(|n| Complex::new(n.at[0], n.at[1]));
    let look = Look::role(Role::Outline);
    Ok(vec![
        Layer::new(
            "markers",
            Mark::Points(series(points)?),
            look.symbol(Symbol::Ring).unnamed(),
        ),
        Layer::new("", Mark::Names(names), look),
    ])
}
