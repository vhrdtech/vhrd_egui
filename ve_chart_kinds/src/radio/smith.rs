//! The Smith chart with its circles: standing wave ratio, noise, gain, stability.

use std::fmt;

use ve_chart::{Chart, Dash, DataError, Layer, Look, Mark, Name, Pane, Role, Smith, Symbol, Unit};

use super::Complex;
use super::complex::amplitude_level;
use super::plane::{self, Part, between, find, is_rising, series};
use super::twoport::{CircleError, End, GammaCircle, Noise, TwoPort, Unstable, swr, swr_circle};

/// A reflection coefficient over frequency.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Trace {
    /// Its name.
    pub name: String,
    /// The frequencies in hertz, rising.
    pub frequency: Vec<f64>,
    /// The reflection coefficient at each.
    pub gamma: Vec<Complex>,
}

impl Trace {
    /// `gamma` at each `frequency` in hertz, called `name`.
    pub fn new(name: impl Into<String>, frequency: Vec<f64>, gamma: Vec<Complex>) -> Self {
        Self {
            name: name.into(),
            frequency,
            gamma,
        }
    }
}

/// A circle asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Ask {
    /// All of one standing wave ratio.
    Swr(f64),
    /// The sources of one noise figure in decibels.
    Noise(f64),
    /// The available gain of a source, or the operating gain of a load, in decibels.
    Gain(f64),
    /// What matching this end alone adds to the gain, in decibels, as if the network passed nothing back.
    Matching(f64),
    /// The edge of stability.
    Stability,
}

/// A Smith chart of the sources or of the loads of a network.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SmithChart {
    /// The end of the network whose reflection coefficients it shows.
    pub end: End,
    /// The resistance of its middle, in ohms.
    pub reference: f64,
    /// The curves.
    pub traces: Vec<Trace>,
    /// The network that the circles belong to, at one frequency.
    pub network: Option<TwoPort>,
    /// Its noise at that frequency.
    pub noise: Option<Noise>,
    /// The circles.
    pub circles: Vec<Ask>,
    /// Frequencies in hertz at which every curve is read.
    pub markers: Vec<f64>,
}

impl SmithChart {
    /// An empty chart about `reference` ohms, of sources.
    pub fn new(reference: f64) -> Self {
        Self {
            end: End::Source,
            reference,
            traces: Vec::new(),
            network: None,
            noise: None,
            circles: Vec::new(),
            markers: Vec::new(),
        }
    }

    /// Of `end`.
    #[must_use]
    pub fn end(mut self, end: End) -> Self {
        self.end = end;
        self
    }

    /// With a curve.
    #[must_use]
    pub fn trace(mut self, trace: Trace) -> Self {
        self.traces.push(trace);
        self
    }

    /// With circles of `network`, which has `noise` where that is known.
    #[must_use]
    pub fn network(mut self, network: TwoPort, noise: Option<Noise>) -> Self {
        self.network = Some(network);
        self.noise = noise;
        self
    }

    /// With a circle.
    #[must_use]
    pub fn circle(mut self, ask: Ask) -> Self {
        self.circles.push(ask);
        self
    }

    /// Read at `frequency` in hertz.
    #[must_use]
    pub fn marker(mut self, frequency: f64) -> Self {
        self.markers.push(frequency);
        self
    }
}

/// What a reflection coefficient means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GammaReading {
    /// The reflection coefficient.
    pub gamma: Complex,
    /// The impedance in ohms; `None` for the open end.
    pub impedance: Option<Complex>,
    /// The standing wave ratio; `None` where more comes back than goes in.
    pub swr: Option<f64>,
    /// How far what comes back is under what goes in, in decibels; infinite for a match.
    pub return_loss: f64,
}

impl GammaReading {
    /// Of `gamma` about `reference` ohms.
    pub fn new(gamma: Complex, reference: f64) -> Self {
        let impedance = (Complex::ONE + gamma) / (Complex::ONE - gamma);
        let impedance = impedance.times(reference);
        Self {
            gamma,
            impedance: impedance.is_finite().then_some(impedance),
            swr: swr(gamma),
            return_loss: -amplitude_level(gamma.abs()),
        }
    }
}

/// A circle asked for and what became of it.
#[derive(Clone, Debug, PartialEq)]
pub struct AskReading {
    /// The circle asked for.
    pub ask: Ask,
    /// The circle, which may lie off the chart, or why there is none.
    pub circle: Result<GammaCircle, CircleError>,
    /// For the edge of stability: its unstable side, and how much of the chart that takes.
    pub unstable: Option<(Unstable, Part)>,
}

/// What a Smith chart tells.
#[derive(Clone, Debug, PartialEq)]
pub struct SmithReading {
    /// The circles, in the order asked for.
    pub circles: Vec<AskReading>,
    /// By marker, then by curve; `None` where the curve does not reach the marker.
    pub markers: Vec<Vec<Option<GammaReading>>>,
}

/// Why there is no Smith chart.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum SmithError {
    /// The resistance of its middle is not above 0.
    Reference,
    /// The frequencies of a curve do not rise, or are not as many as its values.
    Trace {
        /// Which curve.
        at: usize,
    },
    /// The core refuses the data.
    Data(DataError),
}

impl fmt::Display for SmithError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reference => write!(f, "the reference resistance is not above 0"),
            Self::Trace { at } => write!(f, "curve {at} has no rising frequency for each value"),
            Self::Data(_) => write!(f, "the points cannot be drawn"),
        }
    }
}

impl std::error::Error for SmithError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Data(e) => Some(e),
            Self::Reference | Self::Trace { .. } => None,
        }
    }
}

impl From<DataError> for SmithError {
    fn from(e: DataError) -> Self {
        Self::Data(e)
    }
}

impl SmithChart {
    /// The chart, its circles and what its markers read.
    pub fn draw(&self) -> Result<(Chart, SmithReading), SmithError> {
        if !(self.reference > 0.0 && self.reference.is_finite()) {
            return Err(SmithError::Reference);
        }
        let mut layers = Vec::new();
        let mut circles = Vec::new();
        let mut reasons = Vec::new();
        for ask in &self.circles {
            let reading = self.ask(*ask);
            self.circle_layers(&reading, &mut layers, &mut reasons)?;
            circles.push(reading);
        }
        for (at, trace) in self.traces.iter().enumerate() {
            if trace.frequency.len() != trace.gamma.len() || !is_rising(&trace.frequency) {
                return Err(SmithError::Trace { at });
            }
            let mark = Mark::Line(series(trace.gamma.iter().copied())?);
            layers.push(Layer::new(
                &trace.name,
                mark,
                Look::series(at as u8).width(2.0),
            ));
        }
        let (markers, marks) = self.read_markers();
        layers.extend(
            marks
                .map(|(points, names)| {
                    [
                        Layer::new(
                            "markers",
                            Mark::Points(points),
                            Look::role(Role::Outline).symbol(Symbol::Ring).unnamed(),
                        ),
                        Layer::new("", Mark::Names(names), Look::role(Role::Outline)),
                    ]
                })
                .into_iter()
                .flatten(),
        );
        if !reasons.is_empty() {
            // over the labels of the rim's lower left, one over the other
            let names = reasons
                .iter()
                .enumerate()
                .map(|(row, text)| Name::new([-0.97, -0.72 + 0.13 * row as f64], text.as_str()));
            let mark = Mark::Names(names.collect());
            layers.push(Layer::new("", mark, Look::role(Role::Quiet)));
        }
        let plane = Smith::in_ohms(self.reference);
        let chart = Chart::new([Pane::new(plane, layers)]);
        Ok((chart, SmithReading { circles, markers }))
    }

    fn ask(&self, ask: Ask) -> AskReading {
        let network = self.network.ok_or(CircleError::Value);
        let mut unstable = None;
        let circle = match ask {
            Ask::Swr(ratio) => swr_circle(ratio),
            Ask::Noise(_) if self.end == End::Load => Err(CircleError::NoiseOfLoad),
            Ask::Noise(level) => self
                .noise
                .ok_or(CircleError::NoNoise)
                .and_then(|n| n.referred_to(self.reference).circle(level)),
            Ask::Gain(level) => network.and_then(|n| n.gain_circle(self.end, level)),
            Ask::Matching(level) => network.and_then(|n| n.matching_circle(self.end, level)),
            Ask::Stability => {
                let found = network.and_then(|n| n.stability_circle(self.end));
                unstable = found
                    .ok()
                    .map(|(circle, side)| (side, plane::unstable(&circle, side).0));
                found.map(|(circle, _)| circle)
            }
        };
        AskReading {
            ask,
            circle,
            unstable,
        }
    }

    fn circle_layers(
        &self,
        reading: &AskReading,
        layers: &mut Vec<Layer>,
        reasons: &mut Vec<String>,
    ) -> Result<(), DataError> {
        let (name, look) = self.look(reading.ask);
        let circle = match &reading.circle {
            Ok(circle) => circle,
            Err(why) => {
                reasons.push(format!("{name}: {why}"));
                return Ok(());
            }
        };
        let Some((side, part)) = reading.unstable else {
            match plane::on_chart(circle) {
                Some(points) => layers.push(Layer::new(name, Mark::Line(series(points)?), look)),
                None => reasons.push(format!("{name}: off the chart")),
            }
            return Ok(());
        };
        let end = match self.end {
            End::Source => "sources",
            End::Load => "loads",
        };
        match (part, plane::unstable(circle, side).1) {
            (Part::None, _) => reasons.push(format!("no unstable {end}")),
            (_, Some(outline)) => {
                let name = match part {
                    Part::All => format!("all {end} unstable"),
                    _ => format!("unstable {end}"),
                };
                layers.push(Layer::new(name, Mark::Outline(series(outline)?), look));
            }
            // a ring has no outline of one line
            (_, None) => {
                let points = plane::on_chart(circle).unwrap_or_default();
                let name = format!("unstable {end} outside");
                layers.push(Layer::new(name, Mark::Line(series(points)?), look));
            }
        }
        Ok(())
    }

    fn look(&self, ask: Ask) -> (String, Look) {
        let level = |v: f64| Unit::new("dB").text(v);
        let gain = match self.end {
            End::Source => "available gain",
            End::Load => "operating gain",
        };
        match ask {
            Ask::Swr(ratio) => (
                format!("SWR {}", Unit::none().text(ratio)),
                Look::role(Role::Outline).dash(Dash::Dotted),
            ),
            Ask::Noise(v) => (
                format!("noise {}", level(v)),
                Look::series(2).dash(Dash::Dashed),
            ),
            Ask::Gain(v) => (
                format!("{gain} {}", level(v)),
                Look::series(3).dash(Dash::DashDot),
            ),
            Ask::Matching(v) => (
                format!("matching {}", level(v)),
                Look::series(4).dash(Dash::DashDot),
            ),
            Ask::Stability => ("stability".into(), Look::role(Role::Warning).width(1.0)),
        }
    }

    #[expect(
        clippy::type_complexity,
        reason = "the readings, and their points with their names"
    )]
    fn read_markers(
        &self,
    ) -> (
        Vec<Vec<Option<GammaReading>>>,
        Option<(ve_chart::Series, Vec<Name>)>,
    ) {
        let mut points = Vec::new();
        let mut names = Vec::new();
        let mut read = |at: f64, trace: &Trace| {
            let gamma = between(&trace.gamma, find(&trace.frequency, at)?);
            if !gamma.is_finite() {
                return None;
            }
            points.push(gamma);
            names.push(Name::new(gamma.point(), Unit::new("Hz").text(at)));
            Some(GammaReading::new(gamma, self.reference))
        };
        let markers = self.markers.iter();
        let all = markers
            .map(|at| self.traces.iter().map(|t| read(*at, t)).collect())
            .collect();
        let points = series(points).ok().filter(|s| !s.is_empty());
        (all, points.map(|points| (points, names)))
    }
}
