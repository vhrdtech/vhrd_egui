//! Smith charts, S-parameters, constellations and spectral masks.

use ve_chart_kinds::Value;
use ve_chart_kinds::radio::network::Network;
use ve_chart_kinds::radio::twoport::{End, Noise, TwoPort};
use ve_chart_kinds::radio::{
    self, Ask, Complex, Level, Scheme, SmithChart, SmithError, SmithReading, SweepChart,
    SweepError, Trace, View, WaterfallError, touchstone,
};

use super::{Input, Made, at_most, same_length};
use crate::error::{DocError, RadioError, Why};
use crate::limits::NUMBERS_MAX;
use crate::read::{Read, ReadCell};
use crate::take::{
    At, Beside, BesideColumn, LongText, Numbers, Shape, Take, Text, Units, choices, inputs,
};
use crate::tree::Tree;

/// What a circle on a Smith chart is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CircleOf {
    Swr,
    Noise,
    Gain,
    Matching,
    Stability,
}

/// A modulation by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Modulation {
    Psk(usize),
    Qam(usize),
}

/// What the levels of a spectral mask count from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum From {
    Absolute,
    Highest,
}

choices! {
    End {
        "source" => End::Source, "port 1";
        "load" => End::Load, "port 2";
    }
    CircleOf {
        "swr" => Self::Swr, "one standing wave ratio, the `value`";
        "noise" => Self::Noise, "the sources of one noise figure, `value` in dB";
        "gain" => Self::Gain, "one available gain of a source or operating gain of a load, `value` in dB";
        "matching" => Self::Matching, "what matching this end alone adds to the gain, `value` in dB";
        "stability" => Self::Stability, "the edge of stability, without a `value`";
    }
    View {
        "magnitude" => View::Magnitude, "decibels";
        "phase" => View::Phase, "degrees";
        "delay" => View::Delay, "group delay";
        "smith" => View::Smith, "the reflections on a Smith chart, always last";
    }
    Modulation {
        "bpsk" => Self::Psk(2), "2 points";
        "qpsk" => Self::Qam(4), "4 points on the diagonals";
        "8psk" => Self::Psk(8), "8 points on a circle";
        "16qam" => Self::Qam(16), "16 points in a square";
        "64qam" => Self::Qam(64), "64 points in a square";
        "256qam" => Self::Qam(256), "256 points in a square";
        "1024qam" => Self::Qam(1024), "1024 points in a square";
    }
    From {
        "absolute" => Self::Absolute, "levels in the unit of the spectrum";
        "highest" => Self::Highest, "levels under the highest one of the spectrum within the mask";
    }
}

inputs! {
    /// Reflections and circles on a Smith chart.
    struct Smith {
        /// The resistance of its middle.
        reference: f64 ["Ω"] = 50.0;
        /// Which end of the network it shows.
        end: End = End::Source;
        /// Curves of reflection coefficients.
        traces: Option<Vec<SmithTrace>>;
        /// A Touchstone file, whose reflections of `parameters` are curves.
        touchstone: Option<File>;
        /// Which reflections of the file: `S11`.
        parameters: Option<Vec<Text>>;
        /// The frequency at which the file gives the network and its noise for the circles.
        at: Option<f64> ["Hz"];
        /// The network that the circles belong to.
        network: Option<Ports>;
        /// Its noise.
        noise: Option<NoiseOf>;
        /// The circles.
        circles: Option<Vec<Circle>>;
        /// Frequencies at which every curve is read.
        markers: Option<Numbers> ["Hz"];
    }

    /// A curve of reflection coefficients: `real` and `imaginary`, or `magnitude` or `decibels` with `degrees`.
    struct SmithTrace {
        /// Its name.
        name: Text;
        /// The frequencies, rising.
        frequency: Numbers ["Hz"];
        /// The real parts.
        real: Option<Numbers>;
        /// The imaginary parts.
        imaginary: Option<Numbers>;
        /// The magnitudes.
        magnitude: Option<Numbers>;
        /// The magnitudes in decibels.
        decibels: Option<Numbers> ["dB"];
        /// The phases.
        degrees: Option<Numbers> ["°"];
    }

    /// A circle.
    struct Circle {
        /// What it is of.
        of: CircleOf;
        /// Its value.
        value: Option<f64>;
    }

    /// The S-parameters of a network at one frequency, each `[real, imaginary]`.
    struct Ports {
        /// The reflection of port 1.
        s11: [f64; 2];
        /// From port 2 to port 1.
        s12: [f64; 2];
        /// From port 1 to port 2.
        s21: [f64; 2];
        /// The reflection of port 2.
        s22: [f64; 2];
    }

    /// The noise of a network at one frequency.
    struct NoiseOf {
        /// The least noise figure.
        minimum: f64 ["dB"];
        /// The reflection coefficient of the source that gives it, `[real, imaginary]`.
        optimum: [f64; 2];
        /// The equivalent noise resistance.
        resistance: f64 ["Ω"];
    }

    /// A Touchstone file.
    struct File {
        /// Its name, as `amplifier.s2p`.
        file: Option<Text>;
        /// Its text itself.
        text: Option<LongText>;
        /// How many ports it has, where its name does not say it.
        ports: Option<u32>;
    }

    /// S-parameters over frequency.
    struct SParameters {
        /// A Touchstone file.
        touchstone: Option<File>;
        /// Which parameters of the file: `["S21", "S11"]`.
        parameters: Option<Vec<Text>>, else "all of the file, at most 9";
        /// The frequencies, rising, for `curves`.
        frequency: Option<Numbers> ["Hz"];
        /// The parameters, where there is no file.
        curves: Option<Vec<SCurve>>;
        /// The panes from the top down.
        views: Vec<View> = vec![View::Magnitude, View::Phase];
        /// Frequencies at which every curve is read.
        markers: Option<Numbers> ["Hz"];
    }

    /// An S-parameter: `real` and `imaginary`, or `magnitude` or `decibels` with `degrees`.
    struct SCurve {
        /// Its name, as `S21`.
        name: Text;
        /// The reference resistance of a reflection; left out for what passes from port to port.
        reference: Option<f64> ["Ω"];
        /// The real parts.
        real: Option<Numbers>;
        /// The imaginary parts.
        imaginary: Option<Numbers>;
        /// The magnitudes.
        magnitude: Option<Numbers>;
        /// The magnitudes in decibels.
        decibels: Option<Numbers> ["dB"];
        /// The phases.
        degrees: Option<Numbers> ["°"];
    }

    /// Received symbols over the points they should be at.
    struct Constellation {
        /// The part in phase of each symbol, one sample at its middle.
        i: Numbers;
        /// The part a quarter turn ahead.
        q: Numbers;
        /// The modulation.
        scheme: Option<Modulation>;
        /// The points that can be sent, `[i, q]` each, instead of a `scheme`.
        points: Option<Vec<[f64; 2]>>;
        /// Which point was sent for each symbol, counted from 0.
        sent: Option<Numbers>, else "the nearest point, which hides errors that reach the next one";
        /// Whether the symbols are first brought to the mean power of the scheme.
        levelled: bool = false;
        /// Whether errors are in parts of the outermost point instead of the mean power.
        of_peak: bool = false;
    }

    /// A spectrum and the limit it has to keep to.
    struct SpectralMask {
        /// The frequencies, rising.
        frequency: Numbers ["Hz"];
        /// The level at each; `null` for one not measured.
        level: BesideColumn ["*"];
        /// The unit of the levels: decibels of something.
        unit: Text = Text("dBm".to_owned());
        /// The mask: `[frequency in Hz from center, highest level]`, rising; the same frequency twice is a step.
        mask: Vec<[f64; 2]>;
        /// Where the frequencies of the mask count from.
        center: f64 ["Hz"] = 0.0;
        /// Whether the mask is one side only and holds for the other one too.
        mirrored: bool = false;
        /// What the levels of the mask count from.
        reference: From = From::Absolute;
        /// The level that the mask counts from, instead of `reference`.
        reference_level: Option<Beside> ["*"];
    }

    /// Levels over frequency and time.
    struct Waterfall {
        /// The levels, a list for each moment from the first on, each from the lowest frequency up; `null` for a
        /// missing one.
        levels: Option<Grid> ["*"], else "every row of the data is a moment";
        /// The unit of the levels: decibels of something.
        unit: Text = Text("dBm".to_owned());
        /// The frequency of the first level of a row.
        frequency_start: f64 ["Hz"];
        /// From one level to the next.
        frequency_step: f64 ["Hz"];
        /// When the first row starts.
        time_start: f64 ["s"] = 0.0;
        /// How long a row is.
        time_step: f64 ["s"];
        /// The row whose spectrum is shown, counted from 0.
        row: Option<u32>;
        /// The levels with the faintest and the strongest colour.
        colours: Option<[Beside; 2]> ["*"], else "from the middle level to the highest";
    }
}

/// Rows of numbers, all of one length.
#[derive(Debug)]
pub(crate) struct Grid {
    columns: usize,
    values: Vec<f64>,
}

impl Take for Grid {
    const SHAPE: Shape = Shape::Grid;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        let rows = tree
            .entries()
            .ok_or_else(|| at.wrong("a list of rows", tree))?;
        let mut grid = Self {
            columns: 0,
            values: Vec::new(),
        };
        for (i, row) in rows.enumerate() {
            let at = at.entry(i);
            let row = Numbers::take(&row, &at)?.0;
            if i == 0 {
                grid.columns = row.len();
            } else if row.len() != grid.columns {
                let (want, got) = (grid.columns, row.len());
                return Err(at.fail(Why::Lengths { want, got }));
            }
            grid.values.extend(row);
        }
        Ok(grid)
    }
}

impl Grid {
    /// The rows of the table of the document.
    fn of_data(at: &At<'_>) -> Result<Self, DocError> {
        let Some(table) = at.around.data.as_ref() else {
            let columns = Vec::new();
            return Err(at.field("levels", "").fail(Why::Missing { columns }));
        };
        let cells = table.columns.len().saturating_mul(table.rows);
        at_most(at, "levels", "levels", cells, NUMBERS_MAX)?;
        let columns = (0..table.columns.len()).map(|c| at.around.values(table, c));
        let columns = columns.collect::<Result<Vec<_>, _>>();
        let columns = columns.map_err(|why| at.field("levels", "").fail(why))?;
        let row = |row: usize| columns.iter().map(move |c| c.get(row));
        let values = (0..table.rows)
            .flat_map(row)
            .map(|v| v.copied().unwrap_or(f64::NAN));
        Ok(Self {
            columns: table.columns.len(),
            values: values.collect(),
        })
    }
}

impl Input for Waterfall {
    fn make(self, at: &At<'_>) -> Made {
        let grid = match self.levels {
            Some(grid) => grid,
            None => Grid::of_data(at)?,
        };
        let unit = self.unit.0;
        let frequency = [self.frequency_start, self.frequency_step];
        let time = [self.time_start, self.time_step];
        let mut waterfall =
            radio::Waterfall::new(frequency, time, grid.columns, grid.values, unit.as_str());
        waterfall.row = self.row.map(|r| r as usize);
        let colours = at.field("colours", "");
        let colours = self
            .colours
            .map(|c| Beside::all(&c, &Units::kept(&unit), &colours));
        waterfall.colours = colours.transpose()?;
        let (chart, got) = waterfall.draw().map_err(|e| match e {
            WaterfallError::Row(_) => wrong(at, "row", e),
            WaterfallError::Colours => wrong(at, "colours", e),
            WaterfallError::Axis => wrong(at, "", e),
            _ => wrong(at, "levels", e),
        })?;
        let mut read = Read::default();
        read.number("strongest level", got.strongest.level, &unit);
        read.number("its frequency", got.strongest.frequency, "Hz");
        read.number("its time", got.strongest.time, "s");
        read.number("middle level", got.middle, &unit);
        read.count("moments without a value", got.missing);
        Ok((chart, read))
    }
}

/// The error of the field `name` of `at`, or of `at` itself for an empty one.
fn wrong(at: &At<'_>, name: &str, why: impl Into<RadioError>) -> DocError {
    super::wrong(at, name, why.into())
}

/// The error of one entry of the field `name`.
fn wrong_entry(at: &At<'_>, name: &str, entry: usize, why: impl Into<RadioError>) -> DocError {
    super::wrong_entry(at, name, entry, why.into())
}

/// The columns of a list of complex numbers, as a document gives them.
struct Parts {
    real: Option<Numbers>,
    imaginary: Option<Numbers>,
    magnitude: Option<Numbers>,
    decibels: Option<Numbers>,
    degrees: Option<Numbers>,
}

impl Parts {
    fn complex(self, at: &At<'_>, want: usize) -> Result<Vec<Complex>, DocError> {
        let (names, [a, b], of): (_, _, fn(f64, f64) -> Complex) = match self {
            Self {
                real: Some(a),
                imaginary: Some(b),
                magnitude: None,
                decibels: None,
                degrees: None,
            } => (["real", "imaginary"], [a, b], Complex::new),
            Self {
                real: None,
                imaginary: None,
                magnitude: Some(a),
                decibels: None,
                degrees: Some(b),
            } => (["magnitude", "degrees"], [a, b], Complex::polar),
            Self {
                real: None,
                imaginary: None,
                magnitude: None,
                decibels: Some(a),
                degrees: Some(b),
            } => (["decibels", "degrees"], [a, b], |level, degrees| {
                Complex::polar(libm::pow(10.0, level / 20.0), degrees)
            }),
            _ => {
                return Err(at.fail(Why::Value(
                    "one pair belongs here: real and imaginary, magnitude and degrees, or decibels and degrees",
                )));
            }
        };
        same_length(at, want, &[(names[0], a.0.len()), (names[1], b.0.len())])?;
        Ok(a.0.iter().zip(&b.0).map(|(a, b)| of(*a, *b)).collect())
    }
}

impl File {
    fn network(self, at: &At<'_>) -> Result<Network, DocError> {
        let name = self.file.as_ref().map(|t| t.0.to_ascii_lowercase());
        let said = name.as_deref().and_then(|name| {
            let (_, end) = name.rsplit_once('.')?;
            end.strip_prefix('s')?.strip_suffix('p')?.parse().ok()
        });
        let ports = self.ports.map(|p| p as usize).or(said);
        let text = match (self.file, self.text) {
            (Some(Text(file)), None) => {
                let field = at.field("file", "");
                at.around.file(&file).map_err(|why| field.fail(why))?
            }
            (None, Some(LongText(text))) => text,
            _ => return Err(at.fail(Why::Value("one of these belongs here: file, text"))),
        };
        let file = touchstone::read(text.as_bytes(), ports).map_err(|e| wrong(at, "", e))?;
        Network::from_file(&file).map_err(|e| wrong(at, "", e))
    }
}

/// The ports that `S21` names: to 2, from 1. More than 9 are written `S10,2`.
fn port_pair(text: &str) -> Option<[usize; 2]> {
    let digits = text.trim().strip_prefix(['S', 's'])?;
    let (to, from) = match digits.split_once(',') {
        Some(pair) => pair,
        None if digits.len() == 2 && digits.is_ascii() => digits.split_at(1),
        None => return None,
    };
    let pair = [to.parse().ok()?, from.parse().ok()?];
    pair.iter().all(|p| *p > 0).then_some(pair)
}

/// The `parameters` that are asked for of `network`.
fn asked(parameters: &[Text], network: &Network, at: &At<'_>) -> Result<Vec<[usize; 2]>, DocError> {
    let list = at.field("parameters", "");
    let ports = network.ports();
    let read = |(i, text): (usize, &Text)| {
        let pair = port_pair(&text.0).filter(|pair| pair.iter().all(|p| *p <= ports));
        pair.ok_or_else(|| {
            list.entry(i).fail(Why::Value(
                "no parameter of this network; they are named as `S21`",
            ))
        })
    };
    parameters.iter().enumerate().map(read).collect()
}

/// The most curves of one chart: each is laid out against the names of the others.
const CURVES_MAX: usize = 64;
/// The most circles, and the most markers.
const ASKED_MAX: usize = 64;

impl Input for Smith {
    fn make(self, at: &At<'_>) -> Made {
        let mut chart = SmithChart::new(self.reference).end(self.end);
        let mut names = Vec::new();
        for (i, trace) in self.traces.into_iter().flatten().enumerate() {
            at_most(at, "traces", "curves", i + 1, CURVES_MAX)?;
            let list = at.field("traces", "");
            let at = list.entry(i);
            let parts = Parts {
                real: trace.real,
                imaginary: trace.imaginary,
                magnitude: trace.magnitude,
                decibels: trace.decibels,
                degrees: trace.degrees,
            };
            let gamma = parts.complex(&at, trace.frequency.0.len())?;
            chart
                .traces
                .push(Trace::new(trace.name.0, trace.frequency.0, gamma));
        }
        if let Some(file) = self.touchstone {
            let network = file.network(&at.field("touchstone", ""))?;
            let default = [Text(
                if self.end == End::Source {
                    "S11"
                } else {
                    "S22"
                }
                .to_owned(),
            )];
            let parameters = self.parameters.as_deref().unwrap_or(&default);
            for [to, from] in asked(parameters, &network, at)? {
                at_most(
                    at,
                    "parameters",
                    "curves",
                    chart.traces.len() + 1,
                    CURVES_MAX,
                )?;
                if let (Some(name), Some(gamma)) = (network.name(to, from), network.curve(to, from))
                {
                    chart
                        .traces
                        .push(Trace::new(name, network.frequency().to_vec(), gamma));
                }
            }
            if let Some(frequency) = self.at {
                let rows = network.frequency().iter().enumerate();
                let near =
                    rows.min_by(|a, b| (a.1 - frequency).abs().total_cmp(&(b.1 - frequency).abs()));
                if let Some((row, frequency)) = near {
                    at.field("at", "").assume(&format!(
                        "the row at {}",
                        ve_chart::Unit::new("Hz").text(*frequency)
                    ));
                    chart.network = network.two_port(row);
                    chart.noise = network.noise_at(*frequency);
                }
            }
        }
        if let Some(p) = self.network {
            let [s11, s12, s21, s22] =
                [p.s11, p.s12, p.s21, p.s22].map(|[re, im]| Complex::new(re, im));
            chart.network = Some(TwoPort::new(s11, s12, s21, s22));
        }
        if let Some(n) = self.noise {
            let optimum = Complex::new(n.optimum[0], n.optimum[1]);
            chart.noise = Some(Noise::new(n.minimum, optimum, n.resistance, self.reference));
        }
        let circles = self.circles.unwrap_or_default();
        at_most(at, "circles", "circles", circles.len(), ASKED_MAX)?;
        for (i, circle) in circles.iter().enumerate() {
            let list = at.field("circles", "");
            let ask = match (circle.of, circle.value) {
                (CircleOf::Swr, Some(v)) => Ask::Swr(v),
                (CircleOf::Noise, Some(v)) => Ask::Noise(v),
                (CircleOf::Gain, Some(v)) => Ask::Gain(v),
                (CircleOf::Matching, Some(v)) => Ask::Matching(v),
                (CircleOf::Stability, None) => Ask::Stability,
                (CircleOf::Stability, Some(_)) => {
                    return Err(list
                        .entry(i)
                        .fail(Why::Value("the edge of stability has no value")));
                }
                (_, None) => {
                    let entry = list.entry(i);
                    return Err(entry.field("value", "").fail(Why::Missing {
                        columns: Vec::new(),
                    }));
                }
            };
            let name = Shown::name(circle);
            names.push(name);
            chart.circles.push(ask);
        }
        chart.markers = self.markers.map(|m| m.0).unwrap_or_default();
        at_most(at, "markers", "markers", chart.markers.len(), ASKED_MAX)?;
        let (picture, got) = chart.draw().map_err(|e| match e {
            SmithError::Reference => wrong(at, "reference", e),
            SmithError::Trace { at: i } => wrong_entry(at, "traces", i, e),
            _ => wrong(at, "", e),
        })?;
        Ok((picture, smith_read(&chart, &names, &got)))
    }
}

/// The circles and the markers of a Smith chart as tables.
fn smith_read(chart: &SmithChart, names: &[String], got: &SmithReading) -> Read {
    let mut read = Read::default();
    read.table(
        "circles",
        [
            ("of", ""),
            ("middle, real", ""),
            ("middle, imaginary", ""),
            ("radius", ""),
            ("why there is none", ""),
        ],
        names
            .iter()
            .zip(&got.circles)
            .map(|(name, c)| match &c.circle {
                Ok(c) => [
                    name.as_str().into(),
                    c.center.re.into(),
                    c.center.im.into(),
                    c.radius.into(),
                    ReadCell::None,
                ],
                Err(e) => [
                    name.as_str().into(),
                    ReadCell::None,
                    ReadCell::None,
                    ReadCell::None,
                    e.to_string().into(),
                ],
            }),
    );
    let marks = chart
        .markers
        .iter()
        .zip(&got.markers)
        .flat_map(|(frequency, row)| {
            chart.traces.iter().zip(row).map(|(trace, mark)| {
                let z = mark.and_then(|m| m.impedance);
                [
                    trace.name.as_str().into(),
                    (*frequency).into(),
                    z.map(|z| z.re).into(),
                    z.map(|z| z.im).into(),
                    mark.and_then(|m| m.swr).into(),
                    mark.map(|m| m.return_loss).into(),
                ]
            })
        });
    read.table(
        "markers",
        [
            ("curve", ""),
            ("frequency", "Hz"),
            ("resistance", "Ω"),
            ("reactance", "Ω"),
            ("standing wave ratio", ""),
            ("return loss", "dB"),
        ],
        marks,
    );
    read
}

/// How a list names a circle that was asked for.
struct Shown;

impl Shown {
    fn name(circle: &Circle) -> String {
        let value = circle
            .value
            .map(|v| ve_chart::Unit::none().text(v))
            .unwrap_or_default();
        match circle.of {
            CircleOf::Swr => format!("standing wave ratio {value}"),
            CircleOf::Noise => format!("noise figure {value} dB"),
            CircleOf::Gain => format!("gain {value} dB"),
            CircleOf::Matching => format!("matching {value} dB"),
            CircleOf::Stability => "edge of stability".to_owned(),
        }
    }
}

impl Input for SParameters {
    fn make(self, at: &At<'_>) -> Made {
        /// The most parameters that are drawn unasked.
        const ALL_MAX: usize = 9;
        let mut chart = match (self.touchstone, self.frequency, self.curves) {
            (Some(file), None, None) => {
                let network = file.network(&at.field("touchstone", ""))?;
                let ports = 1..=network.ports();
                let pairs = match &self.parameters {
                    Some(list) => asked(list, &network, at)?,
                    None => ports
                        .clone()
                        .flat_map(|to| ports.clone().map(move |from| [to, from]))
                        .take(ALL_MAX)
                        .collect(),
                };
                at_most(at, "parameters", "curves", pairs.len(), CURVES_MAX)?;
                SweepChart::of(&network, &pairs).ok_or_else(|| {
                    at.field("parameters", "")
                        .fail(Why::Value("not parameters of this network"))
                })?
            }
            (None, Some(frequency), Some(curves)) => {
                at_most(at, "curves", "curves", curves.len(), CURVES_MAX)?;
                let list = at.field("curves", "");
                let mut out = Vec::new();
                for (i, curve) in curves.into_iter().enumerate() {
                    let at = list.entry(i);
                    let parts = Parts {
                        real: curve.real,
                        imaginary: curve.imaginary,
                        magnitude: curve.magnitude,
                        decibels: curve.decibels,
                        degrees: curve.degrees,
                    };
                    let values = parts.complex(&at, frequency.0.len())?;
                    out.push(match curve.reference {
                        Some(ohms) => radio::Curve::reflection(curve.name.0, values, ohms),
                        None => radio::Curve::passing(curve.name.0, values),
                    });
                }
                SweepChart::new(frequency.0, out)
            }
            _ => {
                return Err(at.fail(Why::Value(
                    "one of these belongs here: touchstone; frequency and curves",
                )));
            }
        };
        at_most(at, "views", "panes", self.views.len(), 4)?;
        chart.views = self.views;
        chart.markers = self.markers.map(|m| m.0).unwrap_or_default();
        at_most(at, "markers", "markers", chart.markers.len(), ASKED_MAX)?;
        let (picture, got) = chart.draw().map_err(|e| match e {
            SweepError::Frequency => wrong(at, "frequency", e),
            SweepError::Curve { at: i } => wrong_entry(at, "curves", i, e),
            SweepError::Smith => wrong(at, "views", e),
            _ => wrong(at, "", e),
        })?;
        let mut read = Read::default();
        read.table(
            "curves",
            [
                ("name", ""),
                ("lowest", "dB"),
                ("at", "Hz"),
                ("highest", "dB"),
                ("at", "Hz"),
                ("rows without a delay", ""),
            ],
            chart.curves.iter().zip(&got.curves).map(|(curve, c)| {
                let (low, high) = (c.lowest, c.highest);
                [
                    curve.name.as_str().into(),
                    low.map(|l| l[1]).into(),
                    low.map(|l| l[0]).into(),
                    high.map(|h| h[1]).into(),
                    high.map(|h| h[0]).into(),
                    c.delays_missing.into(),
                ]
            }),
        );
        let marks = chart
            .markers
            .iter()
            .zip(&got.markers)
            .flat_map(|(frequency, row)| {
                chart.curves.iter().zip(row).map(|(curve, mark)| {
                    [
                        curve.name.as_str().into(),
                        (*frequency).into(),
                        mark.as_ref().map(|m| m.level).into(),
                        mark.as_ref().map(|m| m.degrees).into(),
                        mark.as_ref().and_then(|m| m.delay.ok()).into(),
                    ]
                })
            });
        let columns = [
            ("curve", ""),
            ("frequency", "Hz"),
            ("level", "dB"),
            ("phase", "°"),
            ("group delay", "s"),
        ];
        read.table("markers", columns, marks);
        Ok((picture, read))
    }
}

impl Input for Constellation {
    fn make(self, at: &At<'_>) -> Made {
        /// The most points of a scheme that a document lists; symbols times points is what it costs.
        const COMPARED_MAX: usize = 100_000_000;
        let want = self.i.0.len();
        same_length(at, want, &[("q", self.q.0.len())])?;
        let scheme = match (self.scheme, self.points) {
            (Some(Modulation::Psk(n)), None) => Scheme::psk(n),
            (Some(Modulation::Qam(n)), None) => Scheme::qam(n),
            (None, Some(points)) => {
                Scheme::new(points.iter().map(|p| Complex::new(p[0], p[1])).collect())
            }
            _ => {
                return Err(at
                    .field("scheme", "")
                    .fail(Why::Value("one of these belongs here: scheme, points")));
            }
        };
        let scheme = scheme.ok_or_else(|| {
            at.field("points", "").fail(Why::Value(
                "no points, two at one place, or one that is no number",
            ))
        })?;
        let compared = want.saturating_mul(scheme.points().len());
        at_most(at, "i", "symbols times points", compared, COMPARED_MAX)?;
        let points = scheme.points().to_vec();
        let received = self
            .i
            .0
            .iter()
            .zip(&self.q.0)
            .map(|(i, q)| Complex::new(*i, *q))
            .collect();
        let mut chart = radio::Constellation::new(received, scheme);
        if let Some(sent) = self.sent {
            same_length(at, want, &[("sent", sent.0.len())])?;
            let is_point = |v: &f64| *v >= 0.0 && *v < points.len() as f64 && *v == v.trunc();
            if let Some(i) = sent.0.iter().position(|v| !is_point(v)) {
                return Err(at
                    .field("sent", "")
                    .entry(i)
                    .fail(Why::Value("no point of the scheme, counted from 0")));
            }
            chart.sent = Some(sent.0.iter().map(|v| *v as usize).collect());
        }
        (chart.levelled, chart.of_peak) = (self.levelled, self.of_peak);
        let (picture, got) = chart.draw().map_err(|e| match e {
            radio::ConstellationError::Symbol { at: i } => wrong_entry(at, "i", i, e),
            _ => wrong(at, "", e),
        })?;
        let mut read = Read::default();
        read.number("error vector magnitude", 100.0 * got.evm, "%");
        read.number("error vector magnitude in decibels", got.level, "dB");
        read.number("largest error", 100.0 * got.worst.1, "%");
        read.count("symbol of the largest error, from 0", got.worst.0);
        if let Some(wrong) = got.wrong {
            read.count("symbols nearer to another point", wrong);
        }
        match &got.faults {
            Err(e) => read.words("faults", format_args!("not told apart: {e}")),
            Ok(faults) => {
                let of = |[value, error]: [f64; 2]| Value::new(value, error);
                read.value("gain", of(faults.gain), "");
                read.value("rotation", of(faults.rotation), "°");
                read.value(
                    "offset of i",
                    Value::new(faults.offset.re, faults.offset_error),
                    "",
                );
                read.value(
                    "offset of q",
                    Value::new(faults.offset.im, faults.offset_error),
                    "",
                );
                read.value("imbalance of q over i", of(faults.imbalance), "dB");
                read.value("skew of q", of(faults.skew), "°");
                let columns = [("fault", ""), ("error it makes alone", "%")];
                let row = |n: &radio::Named| [n.fault.to_string().into(), (100.0 * n.share).into()];
                read.table(
                    "faults, the largest first",
                    columns,
                    faults.named.iter().map(row),
                );
            }
        }
        Ok((picture, read))
    }
}

impl Input for SpectralMask {
    fn make(self, at: &At<'_>) -> Made {
        same_length(at, self.frequency.0.len(), &[("level", self.level.len())])?;
        let unit = self.unit.0;
        let units = Units::kept(&unit);
        let level = self.level.turned(&units, &at.field("level", ""))?;
        let reference_level = self
            .reference_level
            .map(|l| l.turned(&units, &at.field("reference_level", "")));
        let reference = match (reference_level.transpose()?, self.reference) {
            (Some(level), _) => Level::Of(level),
            (None, From::Absolute) => Level::Absolute,
            (None, From::Highest) => Level::Highest,
        };
        let mut mask = radio::SpectralMask::new(self.frequency.0, level, unit.as_str(), self.mask)
            .about(self.center)
            .from_level(reference);
        if self.mirrored {
            mask = mask.mirrored();
        }
        let (chart, got) = mask.draw().map_err(|e| match e {
            radio::MaskError::Spectrum => wrong(at, "frequency", e),
            radio::MaskError::Mask | radio::MaskError::Apart => wrong(at, "mask", e),
            _ => wrong(at, "", e),
        })?;
        let mut read = Read::default();
        read.words(
            "verdict",
            match got.verdict {
                radio::Verdict::Passes => "passes",
                radio::Verdict::Fails => "fails",
                radio::Verdict::NotAllMeasured => {
                    "not over the mask, but not all of it was measured"
                }
            },
        );
        read.number("least margin", got.worst.margin, "dB");
        read.number("frequency of the least margin", got.worst.frequency, "Hz");
        let columns = [
            ("from", "Hz"),
            ("to", "Hz"),
            ("worst at", "Hz"),
            ("level", unit.as_str()),
            ("limit", unit.as_str()),
            ("margin", "dB"),
        ];
        let row = |o: &radio::Over| {
            let w = o.worst;
            [
                o.span[0],
                o.span[1],
                w.frequency,
                w.level,
                w.limit,
                w.margin,
            ]
            .map(Into::into)
        };
        read.table("parts over the mask", columns, got.over.iter().map(row));
        Ok((chart, read))
    }
}
