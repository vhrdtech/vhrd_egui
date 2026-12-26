//! The constellation of a digital modulation: its symbols over the ideal points, the error of each, and which fault it
//! comes from.

use std::fmt;

use libm::sin;
use ve_chart::{
    Axis, Chart, Column, DataError, Flow, Layer, Look, Mark, Pane, Role, Rule, Symbol, Unit, Xy,
};

use super::complex::{amplitude_level, divide};
use super::plane::series;
use super::{Complex, Scheme};

/// The fewest symbols that faults are told apart from.
pub const SYMBOLS_MIN: usize = 16;
/// The most arrows drawn. Each point has one, to its symbol with the largest error.
const ARROWS_MAX: usize = 64;

/// Received symbols over the points they should be at.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Constellation {
    /// The symbols, one sample at the middle of each.
    pub received: Vec<Complex>,
    /// The points that can be sent.
    pub scheme: Scheme,
    /// Which point was sent for each symbol. Without it the nearest one is taken, and an error that leads past the
    /// middle to the next point is read as a small one.
    pub sent: Option<Vec<usize>>,
    /// Whether the symbols are first brought to the mean power of the scheme, for a receiver without a scale.
    pub levelled: bool,
    /// Whether errors are in parts of the outermost point, instead of the root of the mean power.
    pub of_peak: bool,
}

impl Constellation {
    /// The symbols `received` of a `scheme`.
    pub fn new(received: Vec<Complex>, scheme: Scheme) -> Self {
        Self {
            received,
            scheme,
            sent: None,
            levelled: false,
            of_peak: false,
        }
    }

    /// With the point that was sent for each symbol.
    #[must_use]
    pub fn sent(mut self, sent: Vec<usize>) -> Self {
        self.sent = Some(sent);
        self
    }

    /// With the symbols brought to the mean power of the scheme first.
    #[must_use]
    pub fn levelled(mut self) -> Self {
        self.levelled = true;
        self
    }

    /// With errors in parts of the outermost point.
    #[must_use]
    pub fn of_peak(mut self) -> Self {
        self.of_peak = true;
        self
    }
}

/// A fault of a transmitter or a receiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    /// All points too far out or in.
    Gain,
    /// All points turned about the middle.
    Rotation,
    /// All points moved: the carrier leaks through.
    Offset,
    /// Q is larger or smaller than I.
    Imbalance,
    /// Q is not at a right angle to I.
    Skew,
    /// The points spread along circles about the middle.
    PhaseNoise,
    /// The points spread evenly.
    Noise,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Gain => "gain",
            Self::Rotation => "rotation",
            Self::Offset => "offset",
            Self::Imbalance => "imbalance of I and Q",
            Self::Skew => "skew of I and Q",
            Self::PhaseNoise => "phase noise",
            Self::Noise => "noise",
        })
    }
}

/// A fault and how much of the error it makes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Named {
    /// The fault.
    pub fault: Fault,
    /// The error it makes alone, as a part of the reference: 0.05 for 5 %.
    pub share: f64,
}

/// Why the faults are not told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FitError {
    /// Fewer than [`SYMBOLS_MIN`] symbols.
    TooFew,
    /// The points sent lie on one line, so I and Q cannot be told apart.
    OnALine,
}

impl fmt::Display for FitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFew => write!(f, "fewer than {SYMBOLS_MIN} symbols"),
            Self::OnALine => write!(f, "all points sent lie on one line"),
        }
    }
}

impl std::error::Error for FitError {}

/// The symbols as `gain · turn(rotation) · (I + j·m·Q) + offset`, fitted by least squares.
///
/// `m` has the magnitude of `imbalance` and the angle `skew`. Each value comes with its standard error.
#[derive(Clone, Debug, PartialEq)]
pub struct Faults {
    /// The gain of I as a ratio, 1 without a fault.
    pub gain: [f64; 2],
    /// The rotation of I in degrees. From nearest points it is known only up to a turn that maps the scheme to itself.
    pub rotation: [f64; 2],
    /// The offset, in the scale of the scheme.
    pub offset: Complex,
    /// The standard error of each part of the offset.
    pub offset_error: f64,
    /// How much larger Q is than I, in decibels.
    pub imbalance: [f64; 2],
    /// How far Q is from a right angle to I, in degrees.
    pub skew: [f64; 2],
    /// The root mean square error that is left, as a part of the reference.
    pub left: f64,
    /// What is more than chance, the largest first.
    pub named: Vec<Named>,
}

/// What a constellation tells. Errors are parts of the reference: 0.05 for 5 %.
#[derive(Clone, Debug, PartialEq)]
pub struct ConstellationReading {
    /// The root mean square of the error vector.
    pub evm: f64,
    /// The same in decibels.
    pub level: f64,
    /// The largest error and its symbol.
    pub worst: (usize, f64),
    /// The error of each symbol.
    pub errors: Vec<f64>,
    /// The point of each symbol: the one sent, or the nearest.
    pub points: Vec<usize>,
    /// How many symbols are nearer to another point than to the one sent; `None` where that is not known.
    pub wrong: Option<usize>,
    /// What the symbols were multiplied by.
    pub scaled: f64,
    /// The faults, or why they are not told apart.
    pub faults: Result<Faults, FitError>,
}

/// Why there is no constellation.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ConstellationError {
    /// No symbols, or none with any power to be levelled.
    Empty,
    /// A symbol that is not finite.
    Symbol {
        /// Which symbol.
        at: usize,
    },
    /// The points sent are not as many as the symbols, or name a point that the scheme does not have.
    Sent,
    /// The core refuses the data.
    Data(DataError),
}

impl fmt::Display for ConstellationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "no symbols"),
            Self::Symbol { at } => write!(f, "symbol {at} is no number"),
            Self::Sent => write!(f, "the points sent do not fit the symbols"),
            Self::Data(_) => write!(f, "the points cannot be drawn"),
        }
    }
}

impl std::error::Error for ConstellationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Data(e) => Some(e),
            _ => None,
        }
    }
}

impl From<DataError> for ConstellationError {
    fn from(e: DataError) -> Self {
        Self::Data(e)
    }
}

impl Constellation {
    /// The constellation with its regions beside the error of each symbol, and what they tell.
    pub fn draw(&self) -> Result<(Chart, ConstellationReading), ConstellationError> {
        let (symbols, reading) = self.read()?;
        let panes = [self.plane(&symbols, &reading)?, error_pane(&reading)?];
        Ok((Chart::new(panes).flow(Flow::Across), reading))
    }

    fn read(&self) -> Result<(Vec<Complex>, ConstellationReading), ConstellationError> {
        if self.received.is_empty() {
            return Err(ConstellationError::Empty);
        }
        if let Some(at) = self.received.iter().position(|s| !s.is_finite()) {
            return Err(ConstellationError::Symbol { at });
        }
        let points = self.scheme.points();
        if let Some(sent) = &self.sent {
            let fits = sent.len() == self.received.len() && sent.iter().all(|k| *k < points.len());
            if !fits {
                return Err(ConstellationError::Sent);
            }
        }
        let count = self.received.len() as f64;
        let scaled = if self.levelled {
            let power = self.received.iter().map(|s| s.square()).sum::<f64>() / count;
            (self.scheme.power() / power).sqrt()
        } else {
            1.0
        };
        if !scaled.is_finite() {
            return Err(ConstellationError::Empty);
        }
        let symbols: Vec<Complex> = self.received.iter().map(|s| s.times(scaled)).collect();
        let nearest: Vec<usize> = symbols.iter().map(|s| self.scheme.nearest(*s)).collect();
        let wrong = self.sent.as_ref().map(|sent| {
            let pairs = sent.iter().zip(&nearest);
            pairs.filter(|(sent, near)| sent != near).count()
        });
        let taken = self.sent.clone().unwrap_or(nearest);
        let ideal: Vec<Complex> = taken.iter().map(|k| points[*k]).collect();
        let reference = if self.of_peak {
            self.scheme.peak().sqrt()
        } else {
            self.scheme.power().sqrt()
        };
        let errors: Vec<f64> = symbols
            .iter()
            .zip(&ideal)
            .map(|(s, p)| (*s - *p).abs() / reference)
            .collect();
        let evm = (errors.iter().map(|e| e * e).sum::<f64>() / count).sqrt();
        let worst = errors.iter().copied().enumerate();
        let worst = worst.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_default();
        let reading = ConstellationReading {
            evm,
            level: amplitude_level(evm),
            worst,
            errors,
            points: taken,
            wrong,
            scaled,
            faults: fit(&symbols, &ideal, reference),
        };
        Ok((symbols, reading))
    }

    fn plane(
        &self,
        symbols: &[Complex],
        reading: &ConstellationReading,
    ) -> Result<Pane, DataError> {
        let points = self.scheme.points();
        let sizes = symbols.iter().chain(points);
        let reach = sizes.fold(0.0f64, |most, p| most.max(p.re.abs()).max(p.im.abs())) * 1.1;
        // each line and a break after it
        let gap = Complex::new(f64::NAN, f64::NAN);
        let borders = self.scheme.borders(reach);
        let borders = borders.into_iter().flat_map(|[a, b]| [a, b, gap]);
        let mut largest: Vec<usize> = (0..symbols.len()).collect();
        largest.sort_by(|a, b| reading.errors[*b].total_cmp(&reading.errors[*a]));
        let mut has_arrow = vec![false; points.len()];
        largest.retain(|k| !std::mem::replace(&mut has_arrow[reading.points[*k]], true));
        largest.truncate(ARROWS_MAX);
        let arrows = largest.iter().map(|k| {
            let from = points[reading.points[*k]];
            [from.point(), symbols[*k].point()]
        });
        let is_wrong = |k: &usize| {
            self.sent.is_some() && self.scheme.nearest(symbols[*k]) != reading.points[*k]
        };
        let (wrong, right): (Vec<usize>, Vec<usize>) = (0..symbols.len()).partition(is_wrong);
        let at = |rows: Vec<usize>| series(rows.into_iter().map(|k| symbols[k]));
        let mut layers = vec![
            Layer::new(
                "decision regions",
                Mark::Line(series(borders)?),
                Look::role(Role::Quiet).width(1.0).unnamed(),
            ),
            Layer::new(
                "symbols",
                Mark::Points(at(right)?),
                Look::series(0).size(3.0).unnamed(),
            ),
            Layer::new(
                "largest errors",
                Mark::Arrows(arrows.collect()),
                Look::role(Role::Outline).width(1.0).unnamed(),
            ),
            Layer::new(
                "ideal points",
                Mark::Points(series(points.iter().copied())?),
                Look::role(Role::Outline)
                    .symbol(Symbol::Plus)
                    .size(7.0)
                    .unnamed(),
            ),
        ];
        if !wrong.is_empty() {
            layers.push(Layer::new(
                "wrong",
                Mark::Points(at(wrong)?),
                Look::role(Role::Fault).symbol(Symbol::Cross),
            ));
        }
        let plane = Xy::new(Axis::new("I", ""), Axis::new("Q", "")).square();
        Ok(Pane::new(plane, layers))
    }
}

/// The error of each symbol, with its root mean square.
fn error_pane(reading: &ConstellationReading) -> Result<Pane, DataError> {
    let x = Column::Even {
        start: 0.0,
        step: 1.0,
        len: reading.errors.len(),
    };
    let percent = reading.errors.iter().map(|e| e * 100.0).collect::<Column>();
    let errors = ve_chart::Series::new(x, percent)?;
    let rms = (reading.evm * 1e4).round() / 1e2;
    let layers = [
        Layer::new(
            "error",
            Mark::Points(errors),
            Look::series(0).size(3.0).unnamed(),
        ),
        Layer::new(
            format!("rms {}", Unit::new("%").text(rms)),
            Mark::Rule(Rule::Y(reading.evm * 100.0)),
            Look::role(Role::Outline),
        ),
    ];
    let plane = Xy::new(Axis::new("Symbol", ""), Axis::new("Error", "%"));
    Ok(Pane::new(plane, layers))
}

/// Tells the faults apart: `symbol = a·p + b·p* + c`, by least squares.
fn fit(symbols: &[Complex], ideal: &[Complex], reference: f64) -> Result<Faults, FitError> {
    /// Past this the equations say nothing about one of the three.
    const INVERSE_MAX: f64 = 1e6;
    let count = symbols.len() as f64;
    if symbols.len() < SYMBOLS_MIN {
        return Err(FitError::TooFew);
    }
    let power = ideal.iter().map(|p| p.square()).sum::<f64>() / count;
    let size = power.sqrt();
    let rows = |p: Complex| {
        [
            p.times(1.0 / size),
            p.conj().times(1.0 / size),
            Complex::ONE,
        ]
    };
    // the mean of x*·xᵀ and of x*·symbol, x being the three columns
    let mut normal = vec![Complex::ZERO; 9];
    let mut right = [Complex::ZERO; 3];
    for (s, p) in symbols.iter().zip(ideal) {
        let x = rows(*p);
        for i in 0..3 {
            for j in 0..3 {
                normal[i * 3 + j] = normal[i * 3 + j] + (x[i].conj() * x[j]).times(1.0 / count);
            }
            right[i] = right[i] + (x[i].conj() * *s).times(1.0 / count);
        }
    }
    let mut one = vec![Complex::ZERO; 9];
    (0..3).for_each(|k| one[k * 4] = Complex::ONE);
    let inverse = divide(one, normal, 3)
        .filter(|m| m.iter().all(|v| v.abs() < INVERSE_MAX))
        .ok_or(FitError::OnALine)?;
    let solve = |i: usize| (0..3).fold(Complex::ZERO, |sum, j| sum + inverse[i * 3 + j] * right[j]);
    let (a, b, c) = (
        solve(0).times(1.0 / size),
        solve(1).times(1.0 / size),
        solve(2),
    );
    let left: Vec<Complex> = symbols
        .iter()
        .zip(ideal)
        .map(|(s, p)| *s - a * *p - b * p.conj() - c)
        .collect();
    let rest = left.iter().map(|e| e.square()).sum::<f64>() / count;
    // of each part of a coefficient, three of them taken from the data
    let spread = |inverse: f64| (rest / (count - 3.0) * inverse.max(0.0) / 2.0).sqrt();
    let of_i = a + b;
    let whole = of_i.abs();
    let m = (a - b) / of_i;
    let (var_a, var_b, cross) = (inverse[0].re, inverse[4].re, inverse[1].re);
    let gain_error = spread(var_a + var_b + 2.0 * cross) / size;
    // m moves by twice what b does, seen from I
    let m_error = 2.0 * spread(var_b) / size / whole;
    let faults = Faults {
        gain: [whole, gain_error],
        rotation: [of_i.degrees(), (gain_error / whole).to_degrees()],
        offset: c,
        offset_error: spread(inverse[8].re),
        imbalance: [
            amplitude_level(m.abs()),
            m_error / m.abs() * 20.0 / std::f64::consts::LN_10,
        ],
        skew: [m.degrees(), (m_error / m.abs()).to_degrees()],
        left: rest.sqrt() / reference,
        named: Vec::new(),
    };
    let named = name(&faults, &left, ideal, reference);
    Ok(Faults { named, ..faults })
}

/// The faults that are more than chance.
fn name(faults: &Faults, left: &[Complex], ideal: &[Complex], reference: f64) -> Vec<Named> {
    /// How many standard errors chance does not reach.
    const SURE: f64 = 4.0;
    /// Less than this part of the reference is rounding.
    const LEAST: f64 = 1e-9;
    let count = ideal.len() as f64;
    let mean = |of: &dyn Fn(Complex) -> f64| ideal.iter().map(|p| of(*p)).sum::<f64>() / count;
    let size = mean(&|p| p.square()).sqrt() / reference;
    let of_q = mean(&|p| p.im * p.im).sqrt() / reference;
    let half_turn = |degrees: f64| 2.0 * sin(degrees.to_radians().abs() / 2.0);
    let sized = libm::exp10(faults.imbalance[0] / 20.0);
    let sure = |[value, error]: [f64; 2], without: f64| (value - without).abs() > SURE * error;
    let mut all = vec![
        (
            Fault::Gain,
            sure(faults.gain, 1.0),
            (faults.gain[0] - 1.0).abs() * size,
        ),
        (
            Fault::Rotation,
            sure(faults.rotation, 0.0),
            half_turn(faults.rotation[0]) * size,
        ),
        (
            Fault::Offset,
            faults.offset.abs() > SURE * faults.offset_error,
            faults.offset.abs() / reference,
        ),
        (
            Fault::Imbalance,
            sure(faults.imbalance, 0.0),
            (sized - 1.0).abs() * of_q,
        ),
        (
            Fault::Skew,
            sure(faults.skew, 0.0),
            half_turn(faults.skew[0]) * of_q,
        ),
    ];
    // what is left, along the way to the point and across it
    let turned = left.iter().zip(ideal).filter(|(_, p)| p.square() > 0.0);
    let (along, across) = turned.fold((0.0, 0.0), |(along, across), (e, p)| {
        let e = *e * p.conj().times(1.0 / p.abs());
        (along + e.re * e.re, across + e.im * e.im)
    });
    let is_phase = across > along * (1.0 + SURE * 2.0 / count.sqrt());
    let part = |sum: f64| (sum / count).sqrt() / reference;
    if is_phase {
        all.push((Fault::PhaseNoise, true, part(across - along)));
        all.push((Fault::Noise, true, part(2.0 * along)));
    } else {
        all.push((Fault::Noise, true, faults.left));
    }
    let mut named: Vec<Named> = all
        .into_iter()
        .filter(|(_, is_sure, share)| *is_sure && *share > LEAST)
        .map(|(fault, _, share)| Named { fault, share })
        .collect();
    named.sort_by(|a, b| b.share.total_cmp(&a.share));
    named
}
