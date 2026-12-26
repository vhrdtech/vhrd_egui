//! Answer times: how long answers take, how often one is late, and which.

use libm::{ceil, exp10, floor, log10};
use ve_chart::{
    Axis, AxisOf, Bins, Chart, Dash, Grow, Layer, Look, Mark, Name, Pane, Role, Rule, Scale,
    Series, Span, Symbol, Unit, Xy,
};

use super::ProtocolError;
use super::error::count;
use super::ladder::{Ladder, TEXT_MAX};
use crate::value::short;

/// The most answers.
pub const ANSWERS_MAX: usize = 1_000_000;
/// The most percentiles.
pub const PERCENTILES_MAX: usize = 8;

/// The most answers named, the slowest ones.
const NAMED_MAX: usize = 20;
/// About how many bins the histogram has at most.
const BINS_MAX: f64 = 60.0;
/// Times that reach over more than this ratio are drawn over decades.
const LOG_FROM: f64 = 20.0;
/// The room for names over the bars, in heights of the highest.
const HEADROOM: f64 = 1.5;

/// How long one answer took.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AnswerTime {
    /// When the question ended, in seconds.
    pub at: f64,
    /// How long the answer took, in seconds.
    // spirit-level: allow(exact-units-quantity) a kind reads plain numbers, as the f64 columns of a chart hold them
    pub wait: f64,
    /// What was asked.
    pub name: String,
}

impl AnswerTime {
    /// The answer to `name`, asked at `at`, after `wait` seconds.
    pub fn new(at: f64, wait: f64, name: impl Into<String>) -> Self {
        Self {
            at,
            wait,
            name: name.into(),
        }
    }
}

/// Answer times as a distribution.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AnswerTimes {
    /// The answers, in any order.
    pub answers: Vec<AnswerTime>,
    /// How many questions had no answer. They are told beside the percentiles, which cannot hold them.
    pub unanswered: usize,
    /// The longest wait allowed, in seconds.
    // spirit-level: allow(exact-units-quantity) a kind reads plain numbers, as the f64 columns of a chart hold them
    pub limit: Option<f64>,
    /// Which percentiles are read, each above 0 and under 100.
    pub percentiles: Vec<f64>,
    /// How many of the slowest answers are named.
    pub named: usize,
}

/// The wait that a part of the answers does not exceed.
#[derive(Clone, Debug, PartialEq)]
pub struct Percentile {
    /// Which part, in percent.
    pub percent: f64,
    /// The shortest wait that so many do not exceed, in seconds: one of the waits given. An error where there are too
    /// few answers for one of them to lie beyond it.
    // spirit-level: allow(exact-units-quantity) a kind reads plain numbers, as the f64 columns of a chart hold them
    pub wait: Result<f64, ProtocolError>,
}

/// What answer times tell.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AnswerReading {
    /// How many answers there are.
    pub count: usize,
    /// The shortest and the longest wait, in seconds.
    pub range: [f64; 2],
    /// The percentiles asked for.
    pub percentiles: Vec<Percentile>,
    /// The slowest answers by their row, the slowest first. Rows of the points in the chart are the same.
    pub slowest: Vec<usize>,
    /// How many answers are over the limit; `None` without one.
    pub late: Option<usize>,
}

impl AnswerTimes {
    /// `answers` with the median, 90 % and 99 %, and the five slowest named.
    pub fn new(answers: Vec<AnswerTime>) -> Self {
        Self {
            answers,
            unanswered: 0,
            limit: None,
            percentiles: vec![50.0, 90.0, 99.0],
            named: 5,
        }
    }

    /// Those of a ladder, with its limit. An answer that starts before its question ends has no time and is left out.
    pub fn of(ladder: &Ladder) -> Result<Self, ProtocolError> {
        let reading = ladder.read()?;
        let time = |a: &super::Answer| {
            let asked = &ladder.messages[a.asked];
            Some(AnswerTime::new(asked.span[1], a.wait.ok()?, &asked.name))
        };
        let mut times = Self::new(reading.answers.iter().filter_map(time).collect());
        times.unanswered = reading.unanswered.len();
        times.limit = ladder.limit;
        Ok(times)
    }

    /// With so many questions that had no answer.
    #[must_use]
    pub fn unanswered(mut self, count: usize) -> Self {
        self.unanswered = count;
        self
    }

    /// With the longest wait allowed, in seconds.
    #[must_use]
    pub fn limit(mut self, wait: f64) -> Self {
        self.limit = Some(wait);
        self
    }

    /// With these percentiles, each above 0 and under 100.
    #[must_use]
    pub fn percentiles(mut self, percentiles: impl Into<Vec<f64>>) -> Self {
        self.percentiles = percentiles.into();
        self
    }

    /// With the `count` slowest answers named.
    #[must_use]
    pub fn named(mut self, count: usize) -> Self {
        self.named = count;
        self
    }

    /// What the times tell.
    pub fn read(&self) -> Result<AnswerReading, ProtocolError> {
        self.check()?;
        let mut order: Vec<usize> = (0..self.answers.len()).collect();
        // of equal waits the earlier row is the slower one, so that the order is the same each time
        order.sort_unstable_by(|a, b| {
            let wait = |row: usize| self.answers[row].wait;
            wait(*a).total_cmp(&wait(*b)).then(b.cmp(a))
        });
        let wait = |rank: usize| self.answers[order[rank]].wait;
        let len = order.len();
        let percentile = |percent: &f64| {
            let share = percent / 100.0;
            // so many answers that one lies beyond it, as far as a float tells
            let want = ceil(1.0 / (1.0 - share) - 1e-9) as usize;
            let rank = ceil(share * len as f64 - 1e-9).max(1.0) as usize;
            Percentile {
                percent: *percent,
                wait: if len < want {
                    let what = "answers for the percentile";
                    Err(ProtocolError::TooFew {
                        what,
                        got: len,
                        want,
                    })
                } else {
                    Ok(wait(rank - 1))
                },
            }
        };
        let over = |limit: f64| self.answers.iter().filter(|a| a.wait > limit).count();
        Ok(AnswerReading {
            count: len,
            range: [wait(0), wait(len - 1)],
            percentiles: self.percentiles.iter().map(percentile).collect(),
            slowest: order.iter().rev().take(self.named).copied().collect(),
            late: self.limit.map(over),
        })
    }

    fn check(&self) -> Result<(), ProtocolError> {
        count("answers", self.answers.len(), [1, ANSWERS_MAX])?;
        count("percentiles", self.percentiles.len(), [0, PERCENTILES_MAX])?;
        count("named answers", self.named, [0, NAMED_MAX])?;
        if !self.percentiles.iter().all(|p| *p > 0.0 && *p < 100.0) {
            return Err(ProtocolError::Setting(
                "a percentile is not between 0 and 100",
            ));
        }
        if self.limit.is_some_and(|l| !(l > 0.0 && l.is_finite())) {
            return Err(ProtocolError::Setting("the limit is not above 0"));
        }
        for (at, a) in self.answers.iter().enumerate() {
            count("bytes in a name", a.name.len(), [0, TEXT_MAX])?;
            let what = "answer";
            if !a.at.is_finite() || !a.wait.is_finite() {
                return Err(ProtocolError::NotFinite { what, at });
            }
            if a.wait < 0.0 {
                return Err(ProtocolError::Order { what, at });
            }
        }
        Ok(())
    }

    /// The chart and what was read: the distribution over the answers one by one, with one axis of waits.
    pub fn draw(&self) -> Result<(Chart, AnswerReading), ProtocolError> {
        let reading = self.read()?;
        let is_log = reading.range[0] > 0.0 && reading.range[1] > LOG_FROM * reading.range[0];
        let edges = if is_log {
            decades(reading.range)
        } else {
            steps(reading.range)
        };
        let (bins, highest) = self.bins(&edges)?;
        let mark = Mark::Bars {
            bins,
            grow: Grow::Up,
        };
        let bars = Layer::new("answers", mark, Look::series(0).unnamed());
        let axis = Axis::new("Answer time", "s");
        let axis = if is_log { axis.scale(Scale::Log) } else { axis };
        let shown = self.shown(&edges, is_log);
        let axis = shown.map_or(axis.clone(), |span| axis.over(span));
        let up = Axis::new("Answers", "");
        let up = Span::new(0.0, highest * HEADROOM).map_or(up.clone(), |span| up.over(span));
        let rules = self.rules(&reading, highest);
        let top = Pane::new(Xy::new(axis, up), std::iter::once(bars).chain(rules));
        let below = Pane::new(
            Xy::new(AxisOf::Before, Axis::new("Asked at", "s").reversed()),
            self.points(&reading)?,
        );
        let chart = Chart::new([top, below]).notes(self.notes(&reading));
        Ok((chart, reading))
    }

    /// What is shown of the waits: the bins, and the limit where it lies further.
    fn shown(&self, edges: &[f64], is_log: bool) -> Option<Span> {
        let (first, last) = (*edges.first()?, *edges.last()?);
        let limit = self.limit.unwrap_or(first);
        let (more, less) = if is_log {
            (limit * 1.2, limit / 1.2)
        } else {
            (limit * 1.05, limit)
        };
        let high = if limit > last { more } else { last };
        let low = if limit < first { less } else { first };
        Span::new(low, high)
    }

    fn bins(&self, edges: &[f64]) -> Result<(Bins, f64), ProtocolError> {
        let mut heights = vec![0.0; edges.len() - 1];
        for answer in &self.answers {
            let above = edges.partition_point(|e| *e <= answer.wait);
            heights[above.clamp(1, edges.len() - 1) - 1] += 1.0;
        }
        let highest = heights.iter().copied().fold(0.0, f64::max);
        Ok((Bins::new(edges.to_vec(), heights)?, highest))
    }

    /// A line at each percentile and at the limit, with its name over the bars.
    fn rules(&self, reading: &AnswerReading, highest: f64) -> Vec<Layer> {
        let unit = Unit::new("s");
        let mut layers = Vec::new();
        let mut names = [Vec::new(), Vec::new()];
        let height = highest * f64::midpoint(1.0, HEADROOM);
        let known = reading.percentiles.iter();
        for (percent, wait) in known.filter_map(|p| Some((p.percent, *p.wait.as_ref().ok()?))) {
            let look = Look::role(Role::Outline).dash(Dash::Dashed).width(1.0);
            let name = percentile_name(percent);
            layers.push(Layer::new(&name, Mark::Rule(Rule::X(wait)), look.unnamed()));
            let text = format!("{name} {}", short(wait, &unit));
            names[0].push(Name::new([wait, height], text));
        }
        if let Some(limit) = self.limit {
            let look = Look::role(Role::Warning);
            layers.push(Layer::new(
                "limit",
                Mark::Rule(Rule::X(limit)),
                look.unnamed(),
            ));
            let text = format!("limit {}", short(limit, &unit));
            names[1].push(Name::new([limit, height], text));
        }
        for (names, role) in names.into_iter().zip([Role::Outline, Role::Warning]) {
            layers.push(Layer::new("", Mark::Names(names), Look::role(role)));
        }
        layers
    }

    /// The answers one by one, the slowest ones ringed and named.
    fn points(&self, reading: &AnswerReading) -> Result<Vec<Layer>, ProtocolError> {
        let unit = Unit::new("s");
        let of = |rows: &mut dyn Iterator<Item = &AnswerTime>| {
            let (x, y): (Vec<f64>, Vec<f64>) = rows.map(|a| (a.wait, a.at)).unzip();
            Series::new(x, y)
        };
        let slowest = || reading.slowest.iter().map(|row| &self.answers[*row]);
        let name = |a: &AnswerTime| {
            let text = format!("{} {}", a.name, short(a.wait, &unit));
            Name::new([a.wait, a.at], text)
        };
        let look = Look::series(0).size(3.0).unnamed();
        let ring = Look::role(Role::Warning).symbol(Symbol::Ring).size(8.0);
        let mut layers = vec![Layer::new(
            "answers",
            Mark::Points(of(&mut self.answers.iter())?),
            look,
        )];
        if let Some(limit) = self.limit {
            let look = Look::role(Role::Warning).unnamed();
            layers.push(Layer::new("limit", Mark::Rule(Rule::X(limit)), look));
        }
        layers.push(Layer::new(
            "slowest",
            Mark::Points(of(&mut slowest())?),
            ring.unnamed(),
        ));
        let names = slowest().map(name).collect();
        layers.push(Layer::new(
            "",
            Mark::Names(names),
            Look::role(Role::Outline),
        ));
        Ok(layers)
    }

    fn notes(&self, reading: &AnswerReading) -> Vec<String> {
        let mut notes = Vec::new();
        if self.unanswered > 0 {
            notes.push(format!(
                "Questions without an answer: {}. The percentiles are of the {} answers that came.",
                self.unanswered, reading.count
            ));
        }
        for p in &reading.percentiles {
            if let Err(why) = &p.wait {
                notes.push(format!("No {}: {why}.", percentile_name(p.percent)));
            }
        }
        if let Some(late) = reading.late {
            notes.push(format!("Over the limit: {late} of {}.", reading.count));
        }
        notes
    }
}

fn percentile_name(percent: f64) -> String {
    if percent == 50.0 {
        "median".to_owned()
    } else {
        format!("{percent} %")
    }
}

/// Edges at even parts of a decade, from under the first to over the last.
fn decades([low, high]: [f64; 2]) -> Vec<f64> {
    let (from, to) = (log10(low), log10(high));
    let parts = [50.0, 20.0, 10.0, 5.0, 2.0, 1.0];
    let part = parts.into_iter().find(|p| (to - from) * p <= BINS_MAX);
    let part = part.unwrap_or(1.0);
    let first = floor(from * part) as i32;
    let last = (ceil(to * part) as i32).max(first + 1);
    (first..=last).map(|k| exp10(f64::from(k) / part)).collect()
}

/// Edges at even round steps, from under the first to over the last.
fn steps([low, high]: [f64; 2]) -> Vec<f64> {
    // equal waits lie in the middle one of a few bins
    let width = if high > low {
        high - low
    } else {
        high.max(1e-9) / 10.0
    };
    let step = round_up(width / (BINS_MAX / 2.0));
    let first = floor(low / step);
    let count = (floor(high / step) - first) as u32 + 1;
    (0..=count).map(|k| (first + f64::from(k)) * step).collect()
}

/// The next 1, 2 or 5 times a power of ten that is not under `v`, which is above 0.
pub(super) fn round_up(v: f64) -> f64 {
    let decade = exp10(floor(log10(v)));
    let factors = [1.0, 2.0, 5.0];
    let found = factors.into_iter().find(|f| f * decade >= v * (1.0 - 1e-9));
    found.unwrap_or(10.0) * decade
}
