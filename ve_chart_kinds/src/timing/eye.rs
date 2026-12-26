//! The eye: every bit of a signal over the others.

use ve_chart::{
    Axis, Cells, Chart, Column, Dash, Layer, Look, Mark, Pane, Role, Rule, Scale, Series, Span,
    Symbol, Unit, Xy,
};

use super::TimingError;
use super::edges::Spread;
use super::grid::{check_order, fit};
use super::mask::{Mask, MaskReading};
use super::samples::{Samples, crossings, levels};
use super::stats::median;
use crate::Value;

/// The fewest samples of a bit that show its shape.
const SAMPLES_MIN: f64 = 4.0;
/// The fewest bits of an eye.
const BITS_MIN: usize = 3;
/// The cells of the density, across and up.
const COLUMNS: usize = 160;
const ROWS: usize = 100;
/// What is shown, in bits: the whole one and half of its neighbours.
const SHOWN: [f64; 2] = [-0.5, 1.5];
/// The most hits that are drawn. The reading has them all.
const HITS_DRAWN_MAX: usize = 10_000;
/// Periods without an edge after which a recovered clock starts anew.
const PAUSE: f64 = 64.0;

/// A signal of two levels, to be laid bit over bit.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Eye {
    /// The moment of the first sample, in seconds.
    pub start: f64,
    /// From one sample to the next, in seconds.
    pub step: f64,
    /// The samples. One that is not finite is missing: its bits are left out.
    pub values: Vec<f64>,
    /// The unit of the samples.
    pub unit: Unit,
    /// Where its bits begin.
    pub clock: BitClock,
    /// The level between 0 and 1; `None` for midway between the two.
    pub threshold: Option<f64>,
    /// Where no trace may go.
    pub mask: Option<Mask>,
}

/// Where bits begin.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum BitClock {
    /// From the edges of the signal: the even clock that fits them best, about this many seconds a bit. After 64 bits
    /// without an edge it starts anew.
    Recovered(f64),
    /// One bit begins at `start`, each takes `period`, in seconds.
    Known {
        /// The begin of a bit.
        start: f64,
        /// The time of a bit.
        period: f64, // spirit-level: allow(C0033) seconds, in the plain numbers of a chart's columns
    },
    /// The moments in seconds at which a clock line takes each bit, rising: each is the middle of its bit.
    Sampled(Vec<f64>),
}

impl Eye {
    /// The `values` from the moment `start` on, `step` seconds apart, in volts, with the bits of `clock`.
    pub fn new(start: f64, step: f64, values: impl Into<Vec<f64>>, clock: BitClock) -> Self {
        Self {
            start,
            step,
            values: values.into(),
            unit: Unit::new("V"),
            clock,
            threshold: None,
            mask: None,
        }
    }

    /// With samples in `unit`.
    #[must_use]
    pub fn unit(mut self, unit: impl Into<Unit>) -> Self {
        self.unit = unit.into();
        self
    }

    /// With 0 under `threshold` and 1 above it.
    #[must_use]
    pub fn threshold(mut self, threshold: f64) -> Self {
        self.threshold = Some(threshold);
        self
    }

    /// With `mask`.
    #[must_use]
    pub fn mask(mut self, mask: Mask) -> Self {
        self.mask = Some(mask);
        self
    }

    /// The chart, and what was read.
    pub fn draw(&self) -> Result<(Chart, EyeReading), TimingError> {
        let reading = self.read()?;
        Ok((reading.chart()?, reading))
    }

    /// Finds the bits, reads their levels and edges, and tests the mask.
    pub fn read(&self) -> Result<EyeReading, TimingError> {
        self.check()?;
        let samples = Samples {
            start: self.start,
            step: self.step,
            values: &self.values,
        };
        let found = levels(&self.values, self.threshold)?;
        let edges = crossings(&samples, found);
        let (starts, period) = self.starts(&samples, &edges)?;

        let is_whole = |start: &f64| {
            let inner = samples.between(*start, start + period.value);
            samples.at(*start).is_some()
                && samples.at(start + period.value).is_some()
                && self.values[inner].iter().all(|v| v.is_finite())
        };
        let all = starts.len();
        let bits: Vec<f64> = starts.into_iter().filter(is_whole).collect();
        if bits.len() < BITS_MIN {
            return Err(TimingError::TooFew {
                what: "whole bits",
                got: bits.len(),
                want: BITS_MIN,
            });
        }
        let mask = self.mask.as_ref().map(|mask| {
            let mut hits = Vec::new();
            for bit in bits.iter().copied().enumerate() {
                mask.hits(&samples, bit, period.value, &mut hits);
            }
            MaskReading::new(bits.len(), hits)
        });
        let [_, _, threshold] = found;
        let (levels, opening) = heights(&samples, &bits, period.value, threshold);
        Ok(EyeReading {
            period,
            left_out: all - bits.len(),
            crossings: Crossings::of(&edges, &bits, period),
            density: density(&samples, &bits, period.value, self.mask.as_ref())?,
            clock: match self.clock {
                BitClock::Recovered(_) => "clock recovered",
                BitClock::Known { .. } => "clock given",
                BitClock::Sampled(_) => "clock line",
            },
            unit: self.unit.clone(),
            outlines: self
                .mask
                .as_ref()
                .map_or_else(Vec::new, |m| m.parts.clone()),
            threshold,
            levels,
            opening,
            mask,
            bits,
        })
    }

    /// Checks the settings, and that the times of the samples have digits enough.
    fn check(&self) -> Result<(), TimingError> {
        if !(self.step > 0.0 && self.step.is_finite() && self.start.is_finite()) {
            return Err(TimingError::Setting("the samples have no even times"));
        }
        if self.threshold.is_some_and(|t| !t.is_finite()) {
            return Err(TimingError::Setting("the threshold is not a number"));
        }
        if let Some(mask) = &self.mask {
            mask.check()?;
        }
        let end = self.start + self.step * self.values.len() as f64;
        if 4.0 * f64::EPSILON * self.start.abs().max(end.abs()) > 0.01 * self.step {
            return Err(TimingError::Resolution);
        }
        Ok(())
    }

    /// Where the bits begin, and how long one is.
    fn starts(
        &self,
        samples: &Samples<'_>,
        edges: &[f64],
    ) -> Result<(Vec<f64>, Value), TimingError> {
        let is_fine = |period: f64| {
            if !(period > 0.0 && period.is_finite()) {
                return Err(TimingError::Setting("the time of a bit is not above 0"));
            }
            let samples = period / self.step;
            if samples < SAMPLES_MIN {
                return Err(TimingError::Coarse { samples });
            }
            Ok(())
        };
        match &self.clock {
            BitClock::Recovered(near) => {
                is_fine(*near)?;
                let fit = fit(edges, Some(*near), PAUSE)?;
                let period = fit.period.value;
                let bits = fit.runs.iter().flat_map(|run| {
                    let first = edges[run.start] - fit.late[run.start];
                    let count = fit.index[run.end - 1] as usize;
                    (0..count).map(move |k| first + k as f64 * period)
                });
                Ok((bits.collect(), fit.period))
            }
            BitClock::Known { start, period } => {
                is_fine(*period)?;
                if !start.is_finite() {
                    return Err(TimingError::Setting("no bit begins at a number"));
                }
                // from the first whole bit on
                let first = ((samples.start - start) / period - 1e-6).ceil();
                let end = samples.time(samples.values.len().saturating_sub(1));
                let count = ((end - start) / period + 1e-6).floor() - first;
                let bits =
                    (0..count.max(0.0) as usize).map(|k| start + (first + k as f64) * period);
                Ok((bits.collect(), Value::exact(*period)))
            }
            BitClock::Sampled(moments) => {
                check_order(moments)?;
                let steps = moments.windows(2).map(|w| w[1] - w[0]);
                let period = median(steps).ok_or(TimingError::TooFew {
                    what: "edges of the clock",
                    got: moments.len(),
                    want: 2,
                })?;
                is_fine(period)?;
                let bits = moments.iter().map(|t| t - period / 2.0);
                Ok((bits.collect(), Value::exact(period)))
            }
        }
    }
}

/// One of the two levels, read in the middle of its bits.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Level {
    /// The spread of the samples nearest to the middle of each bit.
    pub spread: Spread,
}

/// How far the levels are apart in the middle of a bit.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Opening {
    /// Between the levels, less three of the deviations of each. It is below 0 where noise closes the eye.
    pub height: Value,
    /// Between the lowest 1 and the highest 0 that were seen. It shrinks with more bits.
    pub seen: f64,
}

/// How the edges lie about the ends of the bits.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Crossings {
    /// How much later than the nearest end of a bit each edge comes, in seconds. A [`Bathtub`](super::Bathtub) takes
    /// them.
    pub late: Vec<f64>,
    /// Their spread, about their mean.
    pub spread: Spread,
    /// The time of a bit less six deviations.
    pub width: Value,
    /// The time of a bit less the distance between the earliest and the latest edge that were seen.
    pub seen: f64,
}

impl Crossings {
    fn of(edges: &[f64], bits: &[f64], period: Value) -> Result<Self, TimingError> {
        let late: Vec<f64> = edges
            .iter()
            .filter_map(|t| {
                // the last bit that begins at most half a bit after the edge
                let next = bits.partition_point(|start| *start <= t + period.value / 2.0);
                let start = bits.get(next.checked_sub(1)?)?;
                let late = t - start;
                // the end of the bit before a pause is an end too
                let late = if late > period.value / 2.0 {
                    late - period.value
                } else {
                    late
                };
                (late.abs() <= period.value / 2.0).then_some(late)
            })
            .collect();
        if late.len() < 2 {
            return Err(TimingError::TooFew {
                what: "edges",
                got: late.len(),
                want: 2,
            });
        }
        let spread = Spread::of(&late, None, 1);
        let rms = spread.rms;
        let both = |a: f64, b: f64| libm::hypot(a, 6.0 * b);
        Ok(Self {
            width: Value {
                value: period.value - 6.0 * rms.value,
                error: rms.error.map(|e| both(period.error.unwrap_or(0.0), e)),
            },
            seen: period.value - spread.peak_to_peak(),
            spread,
            late,
        })
    }
}

/// The levels 0 and 1 in the middle of the bits, and the distance between them.
fn heights(
    samples: &Samples<'_>,
    bits: &[f64],
    period: f64, // spirit-level: allow(C0033) seconds, in the plain numbers of a chart's columns
    threshold: f64,
) -> (
    [Result<Level, TimingError>; 2],
    Result<Opening, TimingError>,
) {
    let mut sides = [Vec::new(), Vec::new()];
    for start in bits {
        // a sample as it is: between two of them noise would seem less
        let row = samples.place(start + period / 2.0).round() as usize;
        let v = samples.values[row.min(samples.values.len() - 1)];
        sides[usize::from(v > threshold)].push(v);
    }
    let level = |values: &Vec<f64>, what| {
        if values.len() < 2 {
            return Err(TimingError::TooFew {
                what,
                got: values.len(),
                want: 2,
            });
        }
        Ok(Level {
            spread: Spread::of(values, None, 1),
        })
    };
    let levels = [level(&sides[0], "bits of 0"), level(&sides[1], "bits of 1")];
    let opening = match &levels {
        [Ok(zero), Ok(one)] => {
            let (zero, one) = (zero.spread, one.spread);
            let errors = [
                one.mean.error,
                zero.mean.error,
                one.rms.error.map(|e| 3.0 * e),
                zero.rms.error.map(|e| 3.0 * e),
            ];
            let sum = errors
                .into_iter()
                .try_fold(0.0, |sum, e| e.map(|e| libm::hypot(sum, e)));
            Ok(Opening {
                height: Value {
                    value: one.mean.value
                        - zero.mean.value
                        - 3.0 * (one.rms.value + zero.rms.value),
                    error: sum,
                },
                seen: one.low - zero.high,
            })
        }
        [Err(why), _] | [_, Err(why)] => Err(why.clone()),
    };
    (levels, opening)
}

/// How many bits pass each cell of the eye.
fn density(
    samples: &Samples<'_>,
    bits: &[f64],
    period: f64, // spirit-level: allow(C0033) seconds, in the plain numbers of a chart's columns
    mask: Option<&Mask>,
) -> Result<Cells, TimingError> {
    let levels = mask
        .into_iter()
        .flat_map(|m| m.parts.iter().flatten().map(|p| p[1]));
    let finite = samples.values.iter().copied().filter(|v| v.is_finite());
    let (low, high) = finite
        .chain(levels)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
            (a.min(v), b.max(v))
        });
    let room = (high - low) * 0.05;
    let (low, high) = (low - room, high + room);
    let up = (high - low) / ROWS as f64;
    let across = (SHOWN[1] - SHOWN[0]) / COLUMNS as f64;
    let row_of = |v: f64| (((v - low) / up) as usize).min(ROWS - 1);

    let mut counts = vec![0.0; COLUMNS * ROWS];
    for start in bits {
        let time = |column: usize| start + (SHOWN[0] + across * column as f64) * period;
        let mut left = samples.at(time(0));
        for column in 0..COLUMNS {
            let right = samples.at(time(column + 1));
            let ends = left.zip(right);
            left = right;
            let Some((a, b)) = ends else { continue };
            // all that the trace passes within the column, so that a steep edge has no holes
            let (least, most) = samples
                .between(time(column), time(column + 1))
                .map(|row| samples.values[row])
                .filter(|v| v.is_finite())
                .fold((a.min(b), a.max(b)), |(l, m), v| (l.min(v), m.max(v)));
            for row in row_of(least)..=row_of(most) {
                counts[row * COLUMNS + column] += 1.0;
            }
        }
    }
    let edges = |start, step, count: usize| Column::Even {
        start,
        step,
        len: count + 1,
    };
    let heat = Axis::new("Bits", "").scale(Scale::Log);
    Ok(Cells::new(
        edges(SHOWN[0], across, COLUMNS),
        edges(low, up, ROWS),
        counts,
        heat,
    )?)
}

/// What was read from an eye.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EyeReading {
    /// The time of a bit in seconds, with an error where it was recovered.
    pub period: Value,
    /// The moment each bit begins, in seconds: of the whole ones, which the eye has.
    pub bits: Vec<f64>,
    /// How many bits have missing samples or leave the recording, and are not in the eye.
    pub left_out: usize,
    /// The level between 0 and 1.
    pub threshold: f64,
    /// The levels of 0 and of 1.
    pub levels: [Result<Level, TimingError>; 2],
    /// The eye's height.
    pub opening: Result<Opening, TimingError>,
    /// The edges, and the eye's width.
    pub crossings: Result<Crossings, TimingError>,
    /// What the mask found; `None` without a mask.
    pub mask: Option<MaskReading>,
    density: Cells,
    /// How the clock was found, in words.
    clock: &'static str,
    unit: Unit,
    outlines: Vec<Vec<[f64; 2]>>,
}

impl EyeReading {
    /// The eye with its mask. The last layer, where the mask has hits, is those: its row `n` is entry `n` of
    /// [`MaskReading::hits`], for the first 10 000.
    pub fn chart(&self) -> Result<Chart, TimingError> {
        let density = Mark::Cells {
            cells: self.density.clone(),
            written: false,
        };
        let mut layers = vec![Layer::new("bits", density, Look::series(0).unnamed())];
        for (name, level) in ["0", "1"].into_iter().zip(&self.levels) {
            let text = match level {
                Ok(level) => format!("{name}: {}", level.spread.mean.text(&self.unit)),
                Err(_) => continue,
            };
            let look = Look::role(Role::Outline).dash(Dash::Dotted).width(1.0);
            let at = level
                .as_ref()
                .map_or(self.threshold, |l| l.spread.mean.value);
            layers.push(Layer::new(text, Mark::Rule(Rule::Y(at)), look));
        }
        for (part, outline) in self.outlines.iter().enumerate() {
            let points = Series::new(
                outline.iter().map(|p| p[0]).collect::<Column>(),
                outline.iter().map(|p| p[1]).collect::<Column>(),
            )?;
            let look = Look::role(Role::Warning).width(1.0);
            // the verdict stands at the first part, unless its hits say it
            let verdict = self.mask.as_ref().filter(|m| part == 0 && m.failed == 0);
            let (name, look) = match verdict {
                Some(mask) => {
                    let below = mask.below().unwrap_or(1.0) * 100.0;
                    let share = Unit::new("%").text(rounded(below));
                    (
                        format!("no hit in {} bits, <{share} at 95 %", mask.tested),
                        look,
                    )
                }
                None => ("mask".to_owned(), look.unnamed()),
            };
            layers.push(Layer::new(name, Mark::Outline(points), look));
        }
        if let Some(mask) = self.mask.as_ref().filter(|m| m.failed > 0) {
            let drawn = &mask.hits[..mask.hits.len().min(HITS_DRAWN_MAX)];
            let points = Series::new(
                drawn.iter().map(|h| h.place).collect::<Column>(),
                drawn.iter().map(|h| h.level).collect::<Column>(),
            )?;
            let name = format!("{} of {} bits hit the mask", mask.failed, mask.tested);
            let look = Look::role(Role::Fault).symbol(Symbol::Cross).size(6.0);
            layers.push(Layer::new(name, Mark::Points(points), look));
        }
        let shown = Span::new(SHOWN[0], SHOWN[1]).ok_or(TimingError::Resolution)?;
        let across = Axis::new(format!("Time in the bit, {}", self.clock), "UI").over(shown);
        let up = Axis::new("Level", self.unit.clone());
        Ok(Chart::new([Pane::new(Xy::new(across, up), layers)]))
    }
}

/// `value` with two digits.
fn rounded(value: f64) -> f64 {
    format!("{value:.1e}").parse().unwrap_or(value)
}
