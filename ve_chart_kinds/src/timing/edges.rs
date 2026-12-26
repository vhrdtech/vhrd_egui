//! Edge timing: how steady a clock is.

use ve_chart::{
    Axis, AxisOf, Bins, Chart, Column, Flow, GAPS_MAX, Gap, GapWhy, Grow, Layer, Look, Mark, Name,
    Pane, Role, Series, Span, Unit, Xy,
};

use super::TimingError;
use super::grid::{Fit, fit};
use super::said::said;
use super::stats::{bin_width, mean_of, rms};
use crate::Value;

/// The most bins of a histogram.
const BINS_MAX: usize = 200;
/// The fewest bins, unless all values are the same.
const BINS_MIN: usize = 8;

/// How much of a period is shown to both sides of 0 where there is no jitter to show.
const STILL: f64 = 1e-3;

/// Edges of a clock or of data, to be compared with an even clock.
///
/// The clock is the straight line through all edges, by least squares: one period, and one phase for each run of
/// edges. Slow wander is therefore a part of the error.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EdgeTiming {
    /// The moments of the edges in seconds, rising. Of a clock those of one direction, so that its duty cycle is no
    /// jitter.
    pub edges: Vec<f64>,
    /// What clock they belong to.
    pub clock: Clock,
    /// After more than this many periods without an edge the clock starts anew, with a phase of its own.
    pub pause: f64,
    /// What its chart shows.
    pub quantity: Quantity,
}

/// What clock edges belong to.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Clock {
    /// One edge a period, as a rule: the middle interval is the period.
    EachPeriod,
    /// Of about this period in seconds, with any whole number of periods between two edges, as data have. It may be
    /// wrong by a few percent.
    Near(f64),
}

impl EdgeTiming {
    /// The `edges` of a clock in seconds, one a period.
    pub fn new(edges: impl Into<Vec<f64>>) -> Self {
        Self {
            edges: edges.into(),
            clock: Clock::EachPeriod,
            pause: 64.0,
            quantity: Quantity::Error,
        }
    }

    /// On `clock`.
    #[must_use]
    pub fn clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    /// With a new phase after more than `periods` without an edge.
    #[must_use]
    pub fn pause(mut self, periods: f64) -> Self {
        self.pause = periods;
        self
    }

    /// With a chart of `quantity`.
    #[must_use]
    pub fn show(mut self, quantity: Quantity) -> Self {
        self.quantity = quantity;
        self
    }

    /// The chart of its quantity, and what was read.
    pub fn draw(&self) -> Result<(Chart, EdgeReading), TimingError> {
        let reading = self.read()?;
        Ok((reading.chart(self.quantity)?, reading))
    }

    /// Reads the clock and the jitter.
    pub fn read(&self) -> Result<EdgeReading, TimingError> {
        let near = match self.clock {
            Clock::EachPeriod => None,
            Clock::Near(period) => Some(period),
        };
        let fit = fit(&self.edges, near, self.pause)?;
        let late = Track::late(&self.edges, &fit);
        let period = Track::periods(&self.edges, &fit);
        let change = Track::changes(&period);
        let few = |what, track: &Track| TimingError::TooFew {
            what,
            got: track.values.len(),
            want: 2,
        };
        let spread = |what, track: &Track, middle: Option<f64>| {
            let is_enough = track.values.len() >= 2;
            is_enough
                .then(|| Spread::of(&track.values, middle, 1))
                .ok_or_else(|| few(what, track))
        };
        let skipped = fit
            .runs
            .iter()
            .map(|run| fit.index[run.end - 1] - (run.len() - 1) as f64)
            .sum::<f64>();
        Ok(EdgeReading {
            period: fit.period,
            runs: fit.runs.len(),
            skipped: skipped as usize,
            error: Spread::of(&late.values, Some(0.0), fit.runs.len() + 1),
            period_jitter: spread("single periods", &period, None),
            cycle_to_cycle: spread("pairs of periods", &change, Some(0.0)),
            tracks: [late, period, change],
            resolution: fit.resolution,
        })
    }
}

/// One value for an edge each, with the edge it came from.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Track {
    /// When, in seconds: the moment of the edge that ends it.
    pub times: Vec<f64>,
    /// The values in seconds.
    pub values: Vec<f64>,
    /// The row in [`EdgeTiming::edges`] of the edge that ends each. Row `n` of the chart's trace is entry `n` here.
    pub edges: Vec<usize>,
    /// The rows that begin after a pause.
    pub breaks: Vec<usize>,
}

impl Track {
    fn late(edges: &[f64], fit: &Fit) -> Self {
        Self {
            times: edges.to_vec(),
            values: fit.late.clone(),
            edges: (0..edges.len()).collect(),
            breaks: fit.runs.iter().skip(1).map(|run| run.start).collect(),
        }
    }

    fn periods(edges: &[f64], fit: &Fit) -> Self {
        let mut rows = Vec::new();
        let mut breaks = Vec::new();
        for run in &fit.runs {
            let is_first = rows.is_empty();
            let single =
                (run.start + 1..run.end).filter(|i| fit.index[*i] - fit.index[i - 1] == 1.0);
            let before = rows.len();
            rows.extend(single);
            if !is_first && rows.len() > before {
                breaks.push(before);
            }
        }
        Self {
            times: rows.iter().map(|i| edges[*i]).collect(),
            values: rows.iter().map(|i| edges[*i] - edges[i - 1]).collect(),
            edges: rows,
            breaks,
        }
    }

    /// From one period to the next, where both follow each other.
    fn changes(periods: &Self) -> Self {
        let follows = |i: &usize| periods.edges[*i] == periods.edges[i - 1] + 1;
        let rows: Vec<usize> = (1..periods.edges.len()).filter(follows).collect();
        // how many pauses lie before a period
        let pauses = |row: usize| periods.breaks.partition_point(|b| *b <= row);
        let breaks = (1..rows.len())
            .filter(|i| pauses(rows[i - 1]) != pauses(rows[*i]))
            .collect();
        Self {
            times: rows.iter().map(|i| periods.times[*i]).collect(),
            values: rows
                .iter()
                .map(|i| periods.values[*i] - periods.values[i - 1])
                .collect(),
            edges: rows.iter().map(|i| periods.edges[*i]).collect(),
            breaks,
        }
    }
}

/// How far values lie apart.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Spread {
    /// Their mean.
    pub mean: Value,
    /// The root of their mean square about the mean; about 0 for errors and changes.
    pub rms: Value,
    /// The lowest.
    pub low: f64,
    /// The highest.
    pub high: f64,
    /// How many there are.
    pub count: usize,
}

impl Spread {
    /// Of `values` about `middle`, else about their mean, after `taken` numbers were fitted to them.
    pub(super) fn of(values: &[f64], middle: Option<f64>, taken: usize) -> Self {
        let mean = mean_of(values, |v| v);
        let taken = if middle == Some(0.0) && taken == 1 {
            0
        } else {
            taken
        };
        Self {
            mean,
            rms: rms(values, middle.unwrap_or(mean.value), taken),
            low: values.iter().copied().fold(f64::INFINITY, f64::min),
            high: values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            count: values.len(),
        }
    }

    /// From the lowest to the highest. It grows with the count, so it says nothing without it.
    pub fn peak_to_peak(&self) -> f64 {
        self.high - self.low
    }

    /// The one furthest from 0.
    pub fn largest(&self) -> f64 {
        self.high.abs().max(self.low.abs())
    }
}

/// What a chart of edge timing shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Quantity {
    /// How much later than its place on the clock each edge comes: the time interval error.
    Error,
    /// How much longer than the mean each period is.
    Period,
    /// How much longer than the one before each period is.
    CycleToCycle,
}

/// What was read from edges.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EdgeReading {
    /// The period of the fitted clock in seconds.
    pub period: Value,
    /// How many runs of edges there are between pauses, each with a phase of its own.
    pub runs: usize,
    /// How many periods within the runs have no edge at their end: missing ones of a clock, equal bits of data.
    pub skipped: usize,
    /// The time interval error.
    pub error: Spread,
    /// The length of single periods; those with a missing edge are left out.
    pub period_jitter: Result<Spread, TimingError>,
    /// The change from one period to the next.
    pub cycle_to_cycle: Result<Spread, TimingError>,
    tracks: [Track; 3],
    resolution: f64,
}

impl EdgeReading {
    /// The values of `quantity`, each with its edge. Periods are whole here, not less their mean.
    pub fn track(&self, quantity: Quantity) -> &Track {
        match quantity {
            Quantity::Error => &self.tracks[0],
            Quantity::Period => &self.tracks[1],
            Quantity::CycleToCycle => &self.tracks[2],
        }
    }

    /// `quantity` over time, its histogram beside it. Layer 1 of the first pane is the trace: its row `n` is entry `n`
    /// of [`Self::track`].
    pub fn chart(&self, quantity: Quantity) -> Result<Chart, TimingError> {
        let (title, spread) = match quantity {
            Quantity::Error => ("Edge later than its place", Ok(&self.error)),
            Quantity::Period => ("Period less its mean", self.period_jitter.as_ref()),
            Quantity::CycleToCycle => ("Change of the period", self.cycle_to_cycle.as_ref()),
        };
        let time = Axis::new("Time", "s");
        let up = Axis::new(title, "s");
        let spread = match spread {
            Ok(spread) => spread,
            Err(why) => return self.why_chart(time, up, why),
        };
        let track = self.track(quantity);
        let middle = if quantity == Quantity::Period {
            spread.mean.value
        } else {
            0.0
        };
        let values: Vec<f64> = track.values.iter().map(|v| v - middle).collect();
        let (low, high) = (spread.low - middle, spread.high - middle);
        // under the digits of the times there is only rounding
        let is_still = high - low <= self.resolution;
        let half = self.period.value * STILL;
        let (shown, head) = if is_still {
            (about_zero(half)?, 0.85 * half)
        } else {
            // room over the trace for what was read
            let height = high - low;
            let shown = Span::new(low - 0.05 * height, high + 0.2 * height);
            (shown.ok_or(TimingError::Resolution)?, high + 0.12 * height)
        };
        let bins = if is_still {
            Bins::new(vec![-half / 10.0, half / 10.0], vec![values.len() as f64])?
        } else {
            histogram(&values, (low, high), spread.rms.value)?
        };

        let rms = spread.rms.value;
        let within = Mark::Region {
            x: None,
            y: Some([-rms, rms]),
        };
        let within = Layer::new("rms", within, Look::role(Role::Quiet).unnamed());
        let text = if is_still {
            "no jitter seen".to_owned()
        } else {
            format!("rms {}", spread.rms.text(&Unit::new("s")))
        };
        let ends = track.times.first().zip(track.times.last());
        let middle = ends.map_or(0.0, |(a, b)| f64::midpoint(*a, *b));
        let read = Mark::Names(vec![Name::new([middle, head], text)]);
        let read = Layer::new("read", read, Look::role(Role::Outline).unnamed());
        let trace = trace_of(title, track, values)?;
        let bars = Mark::Bars {
            bins,
            grow: Grow::Right,
        };
        let bars = Layer::new("histogram", bars, Look::series(0).unnamed());
        let counts = Xy::new(Axis::new("Count", ""), AxisOf::Before);
        Ok(Chart::new([
            Pane::new(Xy::new(time, up.over(shown)), [within, trace, read]).share(3.0),
            Pane::new(counts, [bars]),
        ])
        .flow(Flow::Across))
    }

    /// An empty chart over the time of the edges that says `why`.
    fn why_chart(&self, time: Axis, up: Axis, why: &TimingError) -> Result<Chart, TimingError> {
        let times = &self.track(Quantity::Error).times;
        let ends = times.first().zip(times.last());
        let shown = ends.and_then(|(a, b)| Span::new(*a, *b));
        let shown = shown.ok_or(TimingError::Resolution)?;
        let middle = f64::midpoint(shown.lo(), shown.hi());
        let half = self.period.value * STILL;
        let why = said(&why.to_string(), |share| {
            [middle, half * (2.0 * share - 1.0)]
        });
        let plane = Xy::new(time.over(shown), up.over(about_zero(half)?));
        Ok(Chart::new([Pane::new(plane, [why])]))
    }
}

/// The `values` of `track` as a line that no pause is crossed by.
fn trace_of(title: &str, track: &Track, values: Vec<f64>) -> Result<Layer, TimingError> {
    let look = Look::series(0).unnamed();
    if track.breaks.len() > GAPS_MAX {
        // more pauses than a line can leave out: no line at all
        let points = Series::new(track.times.clone(), values)?;
        return Ok(Layer::new(title, Mark::Points(points), look.size(2.0)));
    }
    let gaps = track.breaks.iter().map(|row| Gap {
        rows: *row..*row,
        why: GapWhy::NotRecorded,
    });
    let line = Series::with_gaps(track.times.clone(), values, gaps.collect())?;
    Ok(Layer::new(title, Mark::Line(line), look.width(1.0)))
}

/// As far to both sides of 0.
fn about_zero(half: f64) -> Result<Span, TimingError> {
    Span::new(-half, half).ok_or(TimingError::Resolution)
}

/// How many of `values` lie in each of even bins from `low` to `high`.
fn histogram(values: &[f64], (low, high): (f64, f64), rms: f64) -> Result<Bins, TimingError> {
    let wanted = ((high - low) / bin_width(rms, values.len())).ceil();
    let count = (wanted as usize).clamp(BINS_MIN, BINS_MAX);
    let step = (high - low) / count as f64;
    let mut heights = vec![0.0; count];
    for v in values {
        heights[(((v - low) / step) as usize).min(count - 1)] += 1.0;
    }
    let edges = Column::Even {
        start: low,
        step,
        len: count + 1,
    };
    Ok(Bins::new(edges, heights.into_iter().collect::<Column>())?)
}
