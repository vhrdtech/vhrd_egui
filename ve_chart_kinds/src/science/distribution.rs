//! The distribution of one sample: a histogram, and a normal plot under it on the same axis.

use std::fmt;

use libm::{erfc, exp, log, pow};
use ve_chart::{
    Axis, AxisOf, Bins, Chart, Column, Distribution as Scales, Grow, Layer, Look, Mark, Pane, Role,
    Scale, Series, Span, Symbol, Unit, Xy,
};

use super::fit::told;
use super::groups::{beside_error, mean_and_deviation, quantile, sorted_values};
use super::input::{InputError, Quantity};
use super::stats::{normal_place, rank_share};
use crate::value::Value;

/// The most bins of a histogram.
const BINS_MAX: f64 = 200.0;
/// The most points of the band of a normal plot, at each side.
const BAND_POINTS: usize = 64;
/// The fewest values that can be judged.
const JUDGED_MIN: usize = 8;
/// Under this probability the values are not normal.
const POOR: f64 = 0.05;
/// Points of the normal curve.
const CURVE_POINTS: i32 = 128;

/// One sample of values: how they spread, and whether they are normal.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Sample {
    /// The values. One that is not finite is missing.
    pub values: Quantity,
}

/// What was read from a sample.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SampleRead {
    /// How many values there are.
    pub count: usize,
    /// How many are missing.
    pub missing: usize,
    /// The mean with its standard error.
    pub mean: Value,
    /// The standard deviation; `None` for one value.
    pub deviation: Option<f64>,
    /// Half of the values lie below.
    pub median: f64,
    /// Whether they are normal, or why nobody can say.
    pub normal: Result<Normality, NoVerdict>,
    /// The unit.
    pub unit: Unit,
}

/// The test of Anderson and Darling for a normal distribution whose mean and deviation come from the values.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Normality {
    /// Its measure, corrected for the number of values.
    pub measure: f64,
    /// How often normal values give a larger one.
    pub probability: f64,
}

/// Why nobody can say whether a sample is normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoVerdict {
    /// Too few values.
    TooFew {
        /// How many there are.
        have: usize,
    },
    /// All values are the same.
    Alike,
}

impl fmt::Display for NoVerdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFew { have } => write!(
                f,
                "too few values to judge the distribution, {have} of {JUDGED_MIN}"
            ),
            Self::Alike => write!(f, "all values are the same"),
        }
    }
}

impl std::error::Error for NoVerdict {}

impl Normality {
    /// The test on `sorted` values with this `mean` and `deviation`.
    fn new(sorted: &[f64], mean: f64, deviation: f64) -> Self {
        let n = sorted.len() as f64;
        // both shares from the tail, which keeps their digits
        let tail = |z: f64| log(0.5 * erfc(z * std::f64::consts::FRAC_1_SQRT_2));
        let sum: f64 = (0..sorted.len())
            .map(|i| {
                let [low, high] =
                    [sorted[i], sorted[sorted.len() - 1 - i]].map(|v| (v - mean) / deviation);
                (2 * i + 1) as f64 * (tail(-low) + tail(high))
            })
            .sum();
        let measure = (-n - sum / n) * (1.0 + 0.75 / n + 2.25 / (n * n));
        Self {
            measure,
            probability: probability(measure),
        }
    }
}

/// How often normal values give a measure over `a`, after D'Agostino and Stephens, 1986.
fn probability(a: f64) -> f64 {
    match a {
        _ if a < 0.2 => 1.0 - exp(-13.436 + 101.14 * a - 223.73 * a * a),
        _ if a < 0.34 => 1.0 - exp(-8.318 + 42.796 * a - 59.938 * a * a),
        _ if a < 0.6 => exp(0.9177 - 4.279 * a - 1.38 * a * a),
        _ if a < 13.0 => exp(1.2937 - 5.709 * a + 0.0186 * a * a),
        // the formula ends there, under 1e-30
        _ => 0.0,
    }
}

/// The share of all values that are expected under the value `rank` of `n`, counted from 1: the median of its place.
fn plotted(rank: usize, n: usize) -> f64 {
    let last = pow(0.5, 1.0 / n as f64);
    match rank {
        _ if n == 1 => 0.5,
        1 => 1.0 - last,
        _ if rank == n => last,
        _ => (rank as f64 - 0.3175) / (n as f64 + 0.365),
    }
}

impl Sample {
    /// The sample of `values`.
    pub fn new(values: Quantity) -> Self {
        Self { values }
    }

    /// The chart and what was read from it.
    ///
    /// Above is the histogram with the normal curve of the same mean and deviation. Below is the normal plot on the same
    /// axis: normal values lie along the line, and each stays in the band in 95 % of all cases.
    pub fn draw(&self) -> Result<(Chart, SampleRead), InputError> {
        let sorted = sorted_values(&self.values)?;
        let (mean, deviation) = mean_and_deviation(&sorted);
        let count = sorted.len();
        let spread = deviation.filter(|s| *s > 0.0);
        let normal = match spread {
            _ if count < JUDGED_MIN => Err(NoVerdict::TooFew { have: count }),
            None => Err(NoVerdict::Alike),
            Some(s) => Ok(Normality::new(&sorted, mean, s)),
        };
        let read = SampleRead {
            count,
            missing: self.values.values.len() - count,
            mean: Value {
                value: mean,
                error: deviation.map(|s| s / (count as f64).sqrt()),
            },
            deviation,
            median: quantile(&sorted, 0.5),
            normal,
            unit: self.values.unit.clone(),
        };
        let mut above = Vec::new();
        let (bins, width) = histogram(&sorted)?;
        let grow = Grow::Up;
        let bars = Mark::Bars { bins, grow };
        above.push(Layer::new("values", bars, Look::series(0).unnamed()));
        if let Some(s) = spread {
            let curve = curve(mean, s, count as f64 * width)?;
            above.push(Layer::new("normal curve", curve, Look::series(1)));
        }
        let mut below = Vec::new();
        if let Some(s) = spread {
            below.extend(expected(mean, s, count)?);
        }
        let shares: Column = (1..=count).map(|rank| plotted(rank, count)).collect();
        let points = Mark::Points(Series::new(sorted.clone(), shares)?);
        let look = Look::series(0).symbol(Symbol::Dot).size(4.0).unnamed();
        below.push(Layer::new("values", points, look));
        if let Err(why) = &read.normal {
            below.push(told([sorted[count / 2], 0.5], why));
        }
        let ends = [plotted(1, count) / 2.0, 1.0 - plotted(1, count) / 2.0];
        let mut share = Axis::new("Values below", "").scale(Scale::Probability(Scales::Normal));
        if let Some(span) = Span::new(ends[0], ends[1]) {
            share = share.over(span);
        }
        let panes = [
            Pane::new(
                Xy::new(self.values.axis(), Axis::new("Values per bin", "")),
                above,
            ),
            Pane::new(Xy::new(AxisOf::Before, share), below).share(1.3),
        ];
        Ok((Chart::new(panes).notes(read.notes()), read))
    }
}

/// The bins of `sorted` after Freedman and Diaconis, and their width.
fn histogram(sorted: &[f64]) -> Result<(Bins, f64), InputError> {
    let (low, high) = (sorted[0], sorted[sorted.len() - 1]);
    let n = sorted.len() as f64;
    let middle = quantile(sorted, 0.75) - quantile(sorted, 0.25);
    let wanted = 2.0 * middle / libm::cbrt(n);
    let bins = ((high - low) / wanted).ceil();
    // half of the values alike: the rule of Sturges
    let bins = if bins.is_finite() {
        bins
    } else {
        libm::log2(n).ceil() + 1.0
    };
    let bins = bins.clamp(1.0, BINS_MAX);
    let is_flat = high - low <= 1e-12 * high.abs().max(low.abs());
    let width = match () {
        () if !is_flat => (high - low) / bins,
        // one value: a bin about it
        () if high != 0.0 => 0.02 * high.abs(),
        () => 1.0,
    };
    let start = if is_flat { low - 0.5 * width } else { low };
    let bins = if is_flat { 1 } else { bins as usize };
    let mut heights = vec![0.0; bins];
    for v in sorted {
        let at = ((v - start) / width) as usize;
        heights[at.min(bins - 1)] += 1.0;
    }
    let edges = Column::Even {
        start,
        step: width,
        len: bins + 1,
    };
    Ok((Bins::new(edges, heights)?, width))
}

/// The normal curve with `area`.
fn curve(mean: f64, deviation: f64, area: f64) -> Result<Mark, InputError> {
    let place = |k: i32| 7.0 * f64::from(k) / f64::from(CURVE_POINTS) - 3.5;
    let top = area / (deviation * (2.0 * std::f64::consts::PI).sqrt());
    let x: Column = (0..=CURVE_POINTS)
        .map(|k| mean + deviation * place(k))
        .collect();
    let y: Column = (0..=CURVE_POINTS)
        .map(|k| top * exp(-0.5 * place(k) * place(k)))
        .collect();
    Ok(Mark::Line(Series::new(x, y)?))
}

/// The line on which normal values lie, and the band that holds each of them in 95 % of all cases.
fn expected(mean: f64, deviation: f64, n: usize) -> Result<[Layer; 2], InputError> {
    // ranks close at the ends and wide in the middle
    let mut ranks: Vec<usize> = (0..=BAND_POINTS)
        .flat_map(|k| {
            let off = pow(n as f64 / 2.0, k as f64 / BAND_POINTS as f64).round() as usize;
            [off.clamp(1, n), (n + 1 - off).clamp(1, n)]
        })
        .collect();
    ranks.sort_unstable();
    ranks.dedup();
    let side = |level: f64| {
        let ranks = ranks.iter().copied();
        ranks.map(move |rank| {
            let share = rank_share(rank as f64, n as f64, level);
            [mean + deviation * normal_place(share), plotted(rank, n)]
        })
    };
    // up at the left, down at the right
    let mut outline: Vec<[f64; 2]> = side(0.025).collect();
    outline.extend(side(0.975).collect::<Vec<_>>().into_iter().rev());
    let of = |points: &[[f64; 2]]| {
        let column = |i: usize| points.iter().map(|p| p[i]).collect::<Column>();
        Series::new(column(0), column(1))
    };
    let first = plotted(1, n);
    let line = [first, 1.0 - first].map(|p| [mean + deviation * normal_place(p), p]);
    Ok([
        Layer::new(
            "95 % of normal values",
            Mark::Outline(of(&outline)?),
            Look::series(1).unnamed(),
        ),
        Layer::new(
            "normal",
            Mark::Line(of(&line)?),
            Look::role(Role::Series(1)),
        ),
    ])
}

impl SampleRead {
    /// Whether the values are judged and are not normal.
    pub fn is_not_normal(&self) -> bool {
        matches!(self.normal, Ok(n) if n.probability < POOR)
    }

    /// What was read, a line each.
    pub fn notes(&self) -> Vec<String> {
        let rough = |v: f64| self.unit.text(super::stats::rough(v));
        let mut first = format!(
            "n = {}, mean {}, median {}",
            self.count,
            self.mean.text(&self.unit),
            self.unit.text(beside_error(self.median, self.mean.error))
        );
        if let Some(s) = self.deviation {
            first.push_str(&format!(", standard deviation {}", rough(s)));
        }
        if self.missing > 0 {
            first.push_str(&format!(", {} missing", self.missing));
        }
        let second = match &self.normal {
            Err(why) => why.to_string(),
            Ok(n) => {
                let p = if n.probability < 0.001 {
                    "p < 0.001".to_owned()
                } else {
                    format!("p = {:.3}", n.probability)
                };
                let verdict = if self.is_not_normal() {
                    "the values are not normal"
                } else {
                    "nothing speaks against a normal distribution"
                };
                format!("Anderson-Darling A² = {:.3}, {p}: {verdict}", n.measure)
            }
        };
        vec![first, second]
    }
}
