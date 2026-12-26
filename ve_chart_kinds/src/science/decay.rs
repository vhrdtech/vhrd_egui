//! A decay curve: counts over time, the half-life with its error, the background and the dead time told.
//!
//! The fit describes the counts themselves: the decay within each count, the counts lost in the dead time and the
//! variance of a count are part of the curve. So long counts and empty ones are right too.

use std::fmt;
use std::time::Duration;

use ve_chart::{
    Axis, Band, Chart, Column, Dash, Error, Layer, Look, Mark, Pane, Role, Rule, Scale, Series,
    Span, TimeOrigin, Unit, Xy,
};

use super::fit::{POOR, residuals, told};
use super::input::{InputError, check_length, check_values, is_count, is_positive};
use super::least::{Curve, PARAMETERS_MAX, Solved, Unsolved, linear, solve};
use super::stats::{chi_square_above, coverage, mean_of_decay, rough};
use crate::value::Value;

const CURVE_POINTS: u32 = 256;
/// How sure a limit to one side is: 95 %.
const ONE_SIDED: f64 = 1.644_853_627;
/// The seconds of a day and of a year of 365.2422 days.
const DAY: f64 = 86_400.0;
const YEAR: f64 = 365.242_2 * DAY;

/// A decay to draw.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Decay {
    /// When each count began, in seconds.
    pub starts: Vec<f64>,
    /// How long each count took by the clock, in seconds.
    pub lengths: Vec<f64>,
    /// What was counted, before any correction.
    pub counts: Vec<f64>,
    /// How long the detector sees nothing after each count. It is not made longer by what it misses.
    pub dead_time: Duration,
    /// The background.
    pub background: Background,
}

/// What is counted without the source.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Background {
    /// Nothing, or it was taken off before.
    None,
    /// Measured by itself.
    Known {
        /// Counts in a second.
        rate: f64,
        /// Its standard error, 0 for none.
        error: f64,
    },
    /// Read from the tail of the curve.
    Fitted,
}

/// What was read from a decay.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DecayRead {
    /// The half-life in seconds, or why there is none.
    pub half_life: Result<HalfLife, NoHalfLife>,
    /// The largest part of a count that fell into the dead time.
    pub dead_most: f64,
}

/// A half-life with what belongs to it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct HalfLife {
    /// The half-life in seconds.
    pub seconds: Value,
    /// The rate of the source at the time 0, in counts a second, without background and dead time.
    pub rate: Value,
    /// The background in counts a second.
    pub background: Value,
    /// The squares left over, each by its variance.
    pub chi_square: f64,
    /// Counts less parameters.
    pub freedom: usize,
    /// How often chance alone leaves more over.
    pub probability: f64,
}

/// Why there is no half-life.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum NoHalfLife {
    /// Fewer counts than parameters.
    TooFew {
        /// How many there are.
        have: usize,
        /// How many it takes.
        need: usize,
    },
    /// The rate falls by no more than chance.
    NoFall {
        /// The half-life is longer than this in 95 % of all cases, in seconds. `None` where the rate rises.
        longer_than: Option<f64>,
    },
    /// No decay comes near the counts, or they do not tell it from the background.
    NoRest,
}

impl fmt::Display for NoHalfLife {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFew { have, need } => {
                write!(f, "no half-life: too few counts, {have} of {need}")
            }
            Self::NoFall {
                longer_than: Some(seconds),
            } => {
                let text = time_text(Value::exact(*seconds));
                write!(f, "no half-life: no fall seen, longer than {text}")
            }
            Self::NoFall { longer_than: None } => write!(f, "no half-life: the rate does not fall"),
            Self::NoRest => write!(
                f,
                "no half-life: the counts do not tell a decay from background"
            ),
        }
    }
}

impl std::error::Error for NoHalfLife {}

/// A time in seconds, written in s, min, h, d or years; three digits where it has no error.
pub(crate) fn time_text(seconds: Value) -> String {
    let (one, unit) = match seconds.value.abs() {
        v if v < 120.0 => (1.0, "s"),
        v if v < 7_200.0 => (60.0, "min"),
        v if v < 2.0 * DAY => (3_600.0, "h"),
        v if v < 2.0 * YEAR => (DAY, "d"),
        _ => (YEAR, "years"),
    };
    let scaled = match seconds.error {
        Some(error) => Value::new(seconds.value / one, error / one),
        None => Value::exact(rough(seconds.value / one)),
    };
    scaled.text(&Unit::new(unit))
}

/// The counts as a curve of the rate at 0, the decay constant and, where it is not fixed, the background.
struct Counted<'a> {
    of: &'a Decay,
    /// The background where it is no parameter.
    fixed: Option<f64>,
    /// A background measured by itself, with its error.
    measured: Option<[f64; 2]>,
}

impl Counted<'_> {
    /// What `row` counts of a source of 1 a second at 0 with the decay constant `k`, and its change with `k`.
    fn source(&self, row: usize, k: f64) -> [f64; 2] {
        let (t, d) = (self.of.starts[row], self.of.lengths[row]);
        let fall = libm::exp(-k * t);
        let value = fall * d * mean_of_decay(k * d);
        let x = k * d;
        // the middle of the decay within the count, by e^(-x)
        let within = if x.abs() < 1e-3 {
            d * d * (0.5 - x / 3.0 + x * x / 8.0)
        } else {
            (-libm::expm1(-x) - x * libm::exp(-x)) / (k * k)
        };
        [value, -t * value - fall * within]
    }
}

impl Curve for Counted<'_> {
    fn parameters(&self) -> usize {
        2 + usize::from(self.fixed.is_none())
    }

    fn rows(&self) -> usize {
        self.of.counts.len() + usize::from(self.measured.is_some())
    }

    fn measured(&self, row: usize) -> f64 {
        match (self.of.counts.get(row), self.measured) {
            (Some(count), _) => *count,
            (None, Some([rate, _])) => rate,
            (None, None) => f64::NAN,
        }
    }

    fn at(&self, row: usize, p: &[f64], slopes: &mut [f64]) -> f64 {
        slopes.fill(0.0);
        let background = self.fixed.unwrap_or_else(|| p[2]);
        let Some(length) = self.of.lengths.get(row) else {
            slopes[2] = 1.0;
            return background;
        };
        let [source, change] = self.source(row, p[1]);
        let sent = p[0] * source + background * length;
        // of a rate n, a detector with the dead time τ sees n / (1 + n·τ)
        let seen = 1.0 / (1.0 + sent * self.of.dead_time.as_secs_f64() / length);
        slopes[0] = source * seen * seen;
        slopes[1] = p[0] * change * seen * seen;
        if self.fixed.is_none() {
            slopes[2] = length * seen * seen;
        }
        sent * seen
    }

    fn variance(&self, row: usize, value: f64) -> f64 {
        match (self.of.lengths.get(row), self.measured) {
            (None, Some([_, error])) => error * error,
            (Some(length), _) => {
                // the dead time makes counts more even than chance
                let live = 1.0 - value * self.of.dead_time.as_secs_f64() / length;
                value * live * live
            }
            (None, None) => f64::NAN,
        }
    }
}

impl Decay {
    /// `counts` that began at `starts` and took `lengths`, both in seconds.
    pub fn new(
        starts: impl Into<Vec<f64>>,
        lengths: impl Into<Vec<f64>>,
        counts: impl Into<Vec<f64>>,
    ) -> Self {
        Self {
            starts: starts.into(),
            lengths: lengths.into(),
            counts: counts.into(),
            dead_time: Duration::ZERO,
            background: Background::None,
        }
    }

    /// With this dead time after each count.
    #[must_use]
    pub fn dead_time(mut self, dead_time: Duration) -> Self {
        self.dead_time = dead_time;
        self
    }

    /// With this background.
    #[must_use]
    pub fn background(mut self, background: Background) -> Self {
        self.background = background;
        self
    }

    fn check(&self) -> Result<(), InputError> {
        check_values("count", &self.counts, is_count)?;
        check_length("starts", self.counts.len(), &self.starts)?;
        check_length("lengths", self.counts.len(), &self.lengths)?;
        check_values("start", &self.starts, f64::is_finite)?;
        check_values("length", &self.lengths, is_positive)?;
        let is_from_0 = |v: f64| v.is_finite() && v >= 0.0;
        if let Background::Known { rate, error } = self.background {
            check_values("background", &[rate, error], is_from_0)?;
        }
        // more counts than fit between their dead times
        let is_full = |row: &usize| self.dead_part(*row) >= 1.0;
        match (0..self.counts.len()).find(is_full) {
            Some(at) => Err(InputError::Value {
                what: "count, for its dead time,",
                at,
                value: self.counts[at],
            }),
            None => Ok(()),
        }
    }

    /// The part of count `row` that the detector was dead.
    fn dead_part(&self, row: usize) -> f64 {
        self.counts[row] * self.dead_time.as_secs_f64() / self.lengths[row]
    }

    /// The rate of count `row` with what the dead time took, and its standard error.
    fn rate(&self, row: usize) -> [f64; 2] {
        let count = self.counts[row];
        let by = 1.0 / (self.lengths[row] * (1.0 - self.dead_part(row)));
        [count * by, count.sqrt() * by]
    }

    fn curve(&self) -> Counted<'_> {
        let (fixed, measured) = match self.background {
            Background::None => (Some(0.0), None),
            Background::Known { rate, error: 0.0 } => (Some(rate), None),
            Background::Known { rate, error } => (None, Some([rate, error])),
            Background::Fitted => (None, None),
        };
        Counted {
            of: self,
            fixed,
            measured,
        }
    }

    /// Parameters near the best ones: of many decay constants the one whose rates come closest.
    fn start(&self, curve: &Counted<'_>) -> Option<Vec<f64>> {
        let ends =
            (0..self.starts.len()).fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], row| {
                [
                    a.min(self.starts[row]),
                    b.max(self.starts[row] + self.lengths[row]),
                ]
            });
        let long = ends[1] - ends[0];
        let is_free = curve.fixed.is_none() && curve.measured.is_none();
        let background = curve.fixed.or(curve.measured.map(|m| m[0]));
        let mut best: Option<(f64, Vec<f64>)> = None;
        for step in -16..=24 {
            let k = libm::exp10(f64::from(step) / 8.0) / long;
            let rows = (0..self.counts.len()).map(|row| {
                let ([rate, _], length) = (self.rate(row), self.lengths[row]);
                let weight = length / (self.counts[row] + 1.0).sqrt();
                let mut values = [0.0; PARAMETERS_MAX];
                values[0] = self.source(curve, row, k) * weight;
                values[1] = weight;
                (values, (rate - background.unwrap_or(0.0)) * weight)
            });
            let Some((factors, left)) = linear(1 + usize::from(is_free), rows) else {
                continue;
            };
            // a curve under 0 has no counts
            let last = if is_free {
                factors[1].max(0.0)
            } else {
                background.unwrap_or(0.0)
            };
            if factors[0] > 0.0 && best.as_ref().is_none_or(|(least, _)| left < *least) {
                best = Some((left, vec![factors[0], k, last]));
            }
        }
        let (_, mut p) = best?;
        p.truncate(curve.parameters());
        Some(p)
    }

    fn source(&self, curve: &Counted<'_>, row: usize, k: f64) -> f64 {
        curve.source(row, k)[0] / self.lengths[row]
    }

    fn solve(&self) -> Result<(HalfLife, Solved), NoHalfLife> {
        let curve = self.curve();
        // the measured background is no count of the decay
        let need = 2 + usize::from(self.background == Background::Fitted);
        let have = self.counts.len();
        if have < need {
            return Err(NoHalfLife::TooFew { have, need });
        }
        let start = self
            .start(&curve)
            .ok_or(NoHalfLife::NoFall { longer_than: None })?;
        let solved = solve(&curve, &start).map_err(|why| match why {
            Unsolved::TooFew => NoHalfLife::TooFew { have, need },
            Unsolved::NoRest | Unsolved::Undetermined(_) => NoHalfLife::NoRest,
        })?;
        let (k, error) = (solved.p[1], solved.error(1));
        if k < 2.0 * error {
            let most = k + ONE_SIDED * error;
            let longer_than = (most > 0.0).then(|| std::f64::consts::LN_2 / most);
            return Err(NoHalfLife::NoFall { longer_than });
        }
        let half = std::f64::consts::LN_2 / k;
        let background = match curve.fixed {
            Some(rate) => Value::exact(rate),
            None => Value::new(solved.p[2], solved.error(2)),
        };
        let probability = if solved.freedom == 0 {
            1.0
        } else {
            chi_square_above(solved.chi_square, solved.freedom)
        };
        let read = HalfLife {
            seconds: Value::new(half, half * error / k),
            rate: Value::new(solved.p[0], solved.error(0)),
            background,
            chi_square: solved.chi_square,
            freedom: solved.freedom,
            probability,
        };
        Ok((read, solved))
    }

    /// The chart and what was read from it.
    ///
    /// Above are the rates on a log axis, with what the dead time took and with the background, the curve with the band
    /// that holds it in 95 % of all cases, and the background; below is what is left over of each count by its error.
    pub fn draw(&self) -> Result<(Chart, DecayRead), InputError> {
        self.check()?;
        let solved = self.solve();
        let middle = |row: usize| self.starts[row] + 0.5 * self.lengths[row];
        let rows = || 0..self.counts.len();
        let rates: Vec<[f64; 2]> = rows().map(|row| self.rate(row)).collect();
        let x: Column = rows().map(middle).collect();

        let mut layers = Vec::new();
        if let Ok((half, solved)) = &solved {
            layers.extend(self.curve_layers(half, solved)?);
        }
        let series = Series::new(x.clone(), rates.iter().map(|r| r[0]).collect::<Column>())?;
        let series = series.measured(Error::Each(rates.iter().map(|r| r[1]).collect()))?;
        layers.push(Layer::new(
            "measured",
            Mark::Points(series),
            Look::series(0),
        ));
        if let Err(why) = &solved {
            let at = self.counts.len() / 2;
            layers.push(told([middle(at), rates[at][0]], why));
        }
        let has_counts = self.counts.iter().any(|c| *c > 0.0);
        let scale = if has_counts {
            Scale::Log
        } else {
            Scale::Linear
        };
        let time = Axis::new("Time", "s").scale(Scale::Time(TimeOrigin::Start));
        let background = solved
            .as_ref()
            .map_or(0.0, |(half, _)| half.background.value);
        let mut rate = Axis::new("Rate", "counts/s").scale(scale);
        if let Some(span) = rates_shown(&rates, background) {
            rate = rate.over(span);
        }
        let above = Xy::new(time, rate);
        let mut panes = vec![Pane::new(above, layers).share(3.0)];
        if let Ok((_, solved)) = &solved {
            let curve = self.curve();
            let mut slopes = [0.0; PARAMETERS_MAX];
            let left = rows().map(|row| {
                let value = curve.at(row, &solved.p, &mut slopes[..solved.p.len()]);
                (self.counts[row] - value) / curve.variance(row, value).sqrt()
            });
            let left = left.collect::<Column>();
            panes.push(residuals(Axis::new("Residual", "σ"), Series::new(x, left)?));
        }
        let read = DecayRead {
            half_life: solved.map(|(half, _)| half),
            dead_most: rows().map(|row| self.dead_part(row)).fold(0.0, f64::max),
        };
        Ok((Chart::new(panes).notes(read.notes()), read))
    }

    /// The curve of the rate with its band, and the background.
    fn curve_layers(&self, half: &HalfLife, solved: &Solved) -> Result<Vec<Layer>, InputError> {
        let from = self.starts.iter().copied().fold(f64::INFINITY, f64::min);
        let ends = self.starts.iter().zip(&self.lengths).map(|(t, d)| t + d);
        let to = ends.fold(f64::NEG_INFINITY, f64::max);
        let coverage = coverage(None);
        let step = (to - from) / f64::from(CURVE_POINTS);
        let x = Column::Even {
            start: from,
            step,
            len: CURVE_POINTS as usize + 1,
        };
        let (mut low, mut high, mut line) = (Vec::new(), Vec::new(), Vec::new());
        for n in 0..=CURVE_POINTS {
            let t = from + step * f64::from(n);
            let fall = libm::exp(-solved.p[1] * t);
            let slopes = [fall, -t * solved.p[0] * fall, 1.0];
            let value = solved.p[0] * fall + half.background.value;
            let off = coverage * solved.error_of(&slopes[..solved.p.len()]);
            line.push(value);
            // a log axis has no place for a band that reaches 0; this is under all that it shows
            low.push((value - off).max(value * 1e-3));
            high.push(value + off);
        }
        let name = format!("half-life {}", time_text(half.seconds));
        let mut out = vec![
            Layer::new(
                "95 % band",
                Mark::Band(Band::new(x.clone(), low, high)?),
                Look::series(1).unnamed(),
            ),
            Layer::new(name, Mark::Line(Series::new(x, line)?), Look::series(1)),
        ];
        if half.background.value > 0.0 {
            let rule = Mark::Rule(Rule::Y(half.background.value));
            let look = Look::role(Role::Outline).dash(Dash::Dashed).width(1.0);
            out.push(Layer::new("background", rule, look));
        }
        Ok(out)
    }
}

/// What a log axis shows of `rates` with their errors, and of the background: neither stretches it far for a value close
/// to 0.
fn rates_shown(rates: &[[f64; 2]], background: f64) -> Option<Span> {
    let seen = || rates.iter().filter(|r| r[0] > 0.0);
    let low = seen()
        .map(|[r, e]| (r - e).max(r / 3.0))
        .fold(f64::INFINITY, f64::min);
    let high = seen().map(|[r, e]| r + e).fold(0.0, f64::max);
    let low = if background > low / 10.0 && background < low {
        background * 0.7
    } else {
        low * 0.85
    };
    Span::new(low, high * 1.2)
}

impl DecayRead {
    /// What was read and what was taken for granted, a line each.
    pub fn notes(&self) -> Vec<String> {
        let rate = Unit::new("counts/s");
        let mut out = match &self.half_life {
            Err(why) => vec![why.to_string()],
            Ok(half) => {
                let judged = if half.probability < POOR {
                    "p < 0.001: one decay does not describe the counts".to_owned()
                } else {
                    format!("p = {:.3}", half.probability)
                };
                vec![
                    format!("half-life {}", time_text(half.seconds)),
                    format!(
                        "rate at 0 {}, background {}",
                        half.rate.text(&rate),
                        half.background.text(&rate)
                    ),
                    format!(
                        "χ² = {:.1} for {} degrees of freedom, {judged}",
                        half.chi_square, half.freedom
                    ),
                ]
            }
        };
        let most = 100.0 * self.dead_most;
        out.push(format!(
            "dead time took at most {most:.2} % of a count, and is corrected"
        ));
        out
    }
}
