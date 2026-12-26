//! The response to a step: rise time, overshoot and settling into a band.

use std::fmt;
use std::ops::Range;

use libm::log;
use ve_chart::{
    Axis, Chart, Column, Dash, Gap, Layer, Look, Mark, Name, Pane, Role, Rule, Scale, Series,
    TimeOrigin, Xy,
};

use super::numbers::{AnalogError, at, rising, same_length, short};

/// The part of the recording at its end that gives the last level, and at its start where the moment is not known.
const END_PART: f64 = 0.1;
/// The fewest samples that give a level at an end of the recording.
const LEVEL_ROWS_MIN: usize = 4;
/// The fewest samples within the rise: with fewer, its time is that of the samples.
const RISE_ROWS_MIN: usize = 2;
/// How far a level may drift from one half of its samples to the other, as a part of the band.
const DRIFT_MAX: f64 = 0.05;
/// How many times its own error a drift must be to count.
const DRIFT_SURE: f64 = 4.0;
/// How many times its noise a step must be high.
const STEP_SURE: f64 = 3.0;

/// A step response over time, and how to read it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Step {
    /// The time of each sample in seconds, rising.
    pub time: Column,
    /// The value at each, NaN for a missing one.
    pub value: Column,
    /// Stretches that were not recorded or are not trusted.
    pub gaps: Vec<Gap>,
    /// What the value is.
    pub title: String,
    /// The unit of the value, by its symbol.
    pub unit: String,
    /// The moment at which the step was asked for, in seconds. Settling counts from it.
    pub start: Option<f64>,
    /// The level before the step; `None` for the mean before `start`, or of the first tenth.
    pub from: Option<f64>,
    /// The level it settles to; `None` for the mean of the last tenth.
    pub to: Option<f64>,
    /// How far from its last level a settled value may be, as a part of the step.
    pub band: f64,
    /// Between which parts of the step the rise time is.
    pub rise: [f64; 2],
    /// Other responses, drawn quietly under this one and not measured.
    pub others: Vec<Series>,
}

impl Step {
    /// The `value` called `title` in `unit` at each `time` in seconds, with a band of 2 % and a rise from 10 to 90 %.
    pub fn new(
        title: impl Into<String>,
        unit: impl Into<String>,
        time: impl Into<Column>,
        value: impl Into<Column>,
    ) -> Self {
        Self {
            time: time.into(),
            value: value.into(),
            gaps: Vec::new(),
            title: title.into(),
            unit: unit.into(),
            start: None,
            from: None,
            to: None,
            band: 0.02,
            rise: [0.1, 0.9],
            others: Vec::new(),
        }
    }

    /// Asked for at `moment`, in seconds.
    #[must_use]
    pub fn start(mut self, moment: f64) -> Self {
        self.start = Some(moment);
        self
    }

    /// From one known level to another, in the unit of the value.
    #[must_use]
    pub fn levels(mut self, from: f64, to: f64) -> Self {
        (self.from, self.to) = (Some(from), Some(to));
        self
    }

    /// Settled within `band`, a part of the step: 0.02 for ±2 %.
    #[must_use]
    pub fn band(mut self, band: f64) -> Self {
        self.band = band;
        self
    }

    /// With the rise time between two parts of the step: 0.2 and 0.8.
    #[must_use]
    pub fn rise(mut self, from: f64, to: f64) -> Self {
        self.rise = [from, to];
        self
    }

    /// With stretches that were not recorded or are not trusted, in order.
    #[must_use]
    pub fn gaps(mut self, gaps: Vec<Gap>) -> Self {
        self.gaps = gaps;
        self
    }

    /// With other responses under it.
    #[must_use]
    pub fn over(mut self, others: impl IntoIterator<Item = Series>) -> Self {
        self.others.extend(others);
        self
    }

    /// The chart, and what was read.
    pub fn draw(&self) -> Result<(Chart, StepReading), AnalogError> {
        self.check()?;
        // it checks the gaps too
        let series = Series::with_gaps(self.time.clone(), self.value.clone(), self.gaps.clone())?;
        let reading = Samples::new(self).read();
        let chart = self.chart(series, &reading)?;
        Ok((chart, reading))
    }

    fn check(&self) -> Result<(), AnalogError> {
        same_length(&self.time, &self.value)?;
        let given = [self.start, self.from, self.to];
        if given.iter().flatten().any(|v| !v.is_finite()) {
            return Err(AnalogError::Setting("a level or the start is no number"));
        }
        if !(self.band > 0.0 && self.band < 1.0) {
            return Err(AnalogError::Setting("the band is not between 0 and 1"));
        }
        let [low, high] = self.rise;
        if !(0.0 < low && low < high && high < 1.0) {
            return Err(AnalogError::Setting(
                "the rise is not between two rising parts of the step",
            ));
        }
        rising(&self.time)
    }

    fn chart(&self, series: Series, reading: &StepReading) -> Result<Chart, AnalogError> {
        let [x, y] = series.extent();
        let quiet = Look::role(Role::Quiet).width(1.0).unnamed();
        let thin = Look::role(Role::Outline).width(1.0).unnamed();
        let mut layers = Vec::new();
        let step = reading.from.as_ref().ok().zip(reading.to.as_ref().ok());
        if let Some((from, to)) = step {
            let half = self.band * (to.value - from.value).abs();
            let band = Mark::Region {
                x: Some([self.start.unwrap_or(x.lo), x.hi]),
                y: Some([to.value - half, to.value + half]),
            };
            layers.push(Layer::new("band", band, thin));
        }
        let others = self.others.iter().cloned();
        layers.extend(others.map(|s| Layer::new("other", Mark::Line(s), quiet)));
        let rule = |name: &str, rule, dash| Layer::new(name, Mark::Rule(rule), thin.dash(dash));
        for level in [&reading.from, &reading.to].into_iter().flatten() {
            layers.push(rule("level", Rule::Y(level.value), Dash::Dashed));
        }
        let moments = [self.start, reading.settling.as_ref().ok().map(|s| s.at)];
        for moment in moments.into_iter().flatten() {
            layers.push(rule("moment", Rule::X(moment), Dash::Dotted));
        }
        layers.push(Layer::new(
            self.title.clone(),
            Mark::Line(series),
            Look::series(0).unnamed(),
        ));
        if let (Ok(rise), Some((from, to))) = (&reading.rise, step) {
            let on = |part: f64| from.value + part * (to.value - from.value);
            let dots = Series::new(rise.between.to_vec(), self.rise.map(on).to_vec())?;
            let look = Look::role(Role::Outline).unnamed();
            layers.push(Layer::new("rise", Mark::Points(dots), look));
        }
        if let (Ok(over), Ok(to)) = (&reading.overshoot, &reading.to)
            && over.part > 0.0
        {
            let arrow = Mark::Arrows(vec![[[over.at, to.value], [over.at, over.value]]]);
            let look = Look::role(Role::Outline).width(2.0).unnamed();
            layers.push(Layer::new("overshoot", arrow, look));
        }
        if x.lo < x.hi && y.lo <= y.hi {
            let look = Look::role(Role::Outline).unnamed();
            let names = self.names(reading, [x.lo, x.hi], [y.lo, y.hi]);
            layers.push(Layer::new("measures", Mark::Names(names), look));
        }
        let time = Axis::new("Time", "s").scale(Scale::Time(TimeOrigin::Start));
        let value = Axis::new(self.title.clone(), self.unit.as_str());
        Ok(Chart::new([Pane::new(Xy::new(time, value), layers)]))
    }

    /// Every measure at its place; where there is none, why.
    fn names(&self, reading: &StepReading, [x0, x1]: [f64; 2], [y0, y1]: [f64; 2]) -> Vec<Name> {
        let on = |a: f64, b: f64, part: f64| a + (b - a) * part;
        // places in the pane for what has none of its own, going down
        let free = |part: f64| [on(x0, x1, 0.6), on(y0, y1, part)];
        let percent = |part: f64| short(part * 100.0, "%");
        let bare = |part: f64| short(part * 100.0, "");
        let (rise, over, settled) = (&reading.rise, &reading.overshoot, &reading.settling);
        let half = match (&reading.from, &reading.to) {
            (Ok(from), Ok(to)) => on(from.value, to.value, 0.5),
            (Err(why), _) | (_, Err(why)) => {
                return vec![Name::new(free(0.5), format!("no measures: {why}"))];
            }
        };
        let [low, high] = self.rise.map(bare);
        let rise = match rise {
            Ok(r) => Name::new(
                [on(r.between[0], r.between[1], 0.5), half],
                format!("rise {} ({low} to {high} %)", short(r.time, "s")),
            ),
            Err(why) => Name::new(free(0.5), format!("no rise time: {why}")),
        };
        let over = match over {
            Ok(o) if o.part > 0.0 => {
                Name::new([o.at, o.value], format!("overshoot {}", percent(o.part)))
            }
            Ok(_) => Name::new(free(0.65), "no overshoot"),
            Err(why) => Name::new(free(0.65), format!("no overshoot read: {why}")),
        };
        let band = percent(self.band);
        let settled = match settled {
            Ok(s) => Name::new(
                [s.at, half],
                format!("settled to ±{band} after {}", short(s.time, "s")),
            ),
            Err(why) => Name::new(free(0.35), format!("no settling time: {why}")),
        };
        vec![rise, over, settled]
    }
}

/// A level that the value rests on.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Level {
    /// The level, in the unit of the value: as given, or the mean of its samples.
    pub value: f64,
    /// The standard deviation of the samples about their mean, 0 where there are too few.
    pub noise: f64,
    /// How many samples lie in that stretch.
    pub samples: usize,
}

/// The time from one part of the step to another.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Rise {
    /// The moments of both, in seconds.
    pub between: [f64; 2],
    /// From one to the other, in seconds.
    pub time: f64,
}

/// How far the value goes past its last level.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Overshoot {
    /// The moment of the furthest sample, in seconds.
    pub at: f64,
    /// Its value.
    pub value: f64,
    /// How far it lies past the last level, as a part of the step; 0 where the value never does.
    pub part: f64,
}

/// When the value stays in the band about its last level.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Settling {
    /// The moment it comes into the band for the last time, in seconds.
    pub at: f64,
    /// From the start of the step to it, in seconds.
    pub time: f64,
}

/// Why a measure cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoReading {
    /// Too few samples before the step to know its first level.
    NoFirstLevel,
    /// Too few samples at the end to know the last level.
    NoLastLevel,
    /// The value still moves before the step.
    FirstMoves,
    /// The value still moves at the end of the recording.
    LastMoves,
    /// Both levels are the same, or noise hides the step.
    NoStep,
    /// The value never comes as far as the rise is measured.
    NotReached,
    /// The step happens before the moment given for its start, or before the recording.
    Early,
    /// Fewer than two samples within the rise.
    TooFast,
    /// A gap lies where the value has to be known.
    Gap,
    /// The value goes past its last level by no more than noise does.
    InNoise,
    /// The moment of the start is not given.
    NoStart,
    /// The value does not stay in the band for the last tenth of the time.
    NotSettled,
}

impl fmt::Display for NoReading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoFirstLevel => "too few samples before the step",
            Self::NoLastLevel => "too few samples at the end",
            Self::FirstMoves => "first level not steady",
            Self::LastMoves => "still moving at the end",
            Self::NoStep => "no step above the noise",
            Self::NotReached => "level not reached",
            Self::Early => "step before its start",
            Self::TooFast => "too few samples in it",
            Self::Gap => "hidden by a gap",
            Self::InNoise => "within the noise",
            Self::NoStart => "start not given",
            Self::NotSettled => "still leaves the band",
        })
    }
}

/// What a step response tells.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct StepReading {
    /// The level before the step.
    pub from: Result<Level, NoReading>,
    /// The level it settles to.
    pub to: Result<Level, NoReading>,
    /// The rise time, or the fall time of a step down: the last passage before the value first comes that far.
    pub rise: Result<Rise, NoReading>,
    /// How far it goes past its last level.
    pub overshoot: Result<Overshoot, NoReading>,
    /// How long it takes to stay in the band.
    pub settling: Result<Settling, NoReading>,
}

/// The samples of a [`Step`], a missing one or one in a gap as NaN.
struct Samples<'a> {
    step: &'a Step,
    value: Vec<f64>,
    /// Rows with a gap right before them, in order.
    breaks: Vec<usize>,
    /// From the start of the step on.
    from: usize,
}

/// A step from one level to another.
#[derive(Clone, Copy)]
struct Height {
    from: f64,
    height: f64,
}

impl Height {
    /// `value` as a part of the step: 0 before it, 1 after it.
    fn part(self, value: f64) -> f64 {
        (value - self.from) / self.height
    }
}

impl<'a> Samples<'a> {
    fn new(step: &'a Step) -> Self {
        let mut value: Vec<f64> = (0..step.value.len()).map(|r| at(&step.value, r)).collect();
        for gap in &step.gaps {
            value[gap.rows.clone()].fill(f64::NAN);
        }
        let breaks = step.gaps.iter().map(|g| g.rows.start);
        Self {
            step,
            breaks: breaks.collect(),
            from: step.start.map_or(0, |start| first_from(&step.time, start)),
            value,
        }
    }

    fn time(&self, row: usize) -> f64 {
        at(&self.step.time, row)
    }

    /// Whether something is missing in `rows` or between two of them.
    fn is_broken(&self, rows: Range<usize>) -> bool {
        let first = self.breaks.partition_point(|b| *b <= rows.start);
        self.breaks.get(first).is_some_and(|b| *b < rows.end)
            || self.value[rows].iter().any(|v| !v.is_finite())
    }

    fn read(&self) -> StepReading {
        let (first, last) = (self.first_level(), self.last_level());
        let none = |why| StepReading {
            from: first.map(|(level, _)| level),
            to: last.map(|(level, _)| level),
            rise: Err(why),
            overshoot: Err(why),
            settling: Err(why),
        };
        let ((from, first_drift), (to, last_drift)) = match (first, last) {
            (Ok(first), Ok(last)) => (first, last),
            (Err(why), _) | (_, Err(why)) => return none(why),
        };
        let height = to.value - from.value;
        // a level that moves also looks like noise, so it is told first
        let allowed = DRIFT_MAX * self.step.band * height.abs();
        if first_drift > allowed {
            let mut reading = none(NoReading::FirstMoves);
            reading.from = Err(NoReading::FirstMoves);
            return reading;
        }
        if last_drift > allowed {
            let mut reading = none(NoReading::LastMoves);
            reading.to = Err(NoReading::LastMoves);
            return reading;
        }
        let is_step = height.abs() > STEP_SURE * from.noise.max(to.noise);
        if !is_step || !height.is_finite() {
            let mut reading = none(NoReading::NoStep);
            reading.to = Err(NoReading::NoStep);
            return reading;
        }
        let step = Height {
            from: from.value,
            height,
        };
        StepReading {
            from: Ok(from),
            to: Ok(to),
            rise: self.rise(step),
            overshoot: self.overshoot(step, to.noise / height.abs()),
            settling: self.settling(step),
        }
    }

    /// The level before the step, and how far it drifts for sure.
    fn first_level(&self) -> Result<(Level, f64), NoReading> {
        let rows = match self.step.start {
            Some(start) => {
                let is_at_start = self.from == 0 && self.time(0) == start;
                // a computed response starts with the step
                0..if is_at_start { 1 } else { self.from }
            }
            // it may hold the step already, which is no noise
            None if self.step.from.is_some() => 0..0,
            None => 0..self.rows_of(END_PART, false),
        };
        let least = if self.step.start.is_some() {
            1
        } else {
            LEVEL_ROWS_MIN
        };
        self.level(rows, self.step.from, least)
            .ok_or(NoReading::NoFirstLevel)
    }

    /// The level at the end, and how far it drifts for sure.
    fn last_level(&self) -> Result<(Level, f64), NoReading> {
        let rows = self.rows_of(END_PART, true)..self.value.len();
        self.level(rows, self.step.to, LEVEL_ROWS_MIN)
            .ok_or(NoReading::NoLastLevel)
    }

    /// The first row after `part` of the time from the start on, counted from its end with `is_last`.
    fn rows_of(&self, part: f64, is_last: bool) -> usize {
        let Some(end) = self.value.len().checked_sub(1) else {
            return 0;
        };
        let (a, b) = (self.time(self.from.min(end)), self.time(end));
        let moment = if is_last {
            b - (b - a) * part
        } else {
            a + (b - a) * part
        };
        first_from(&self.step.time, moment)
    }

    /// The level of `rows`; of a `given` one only the noise is read. The drift is that from their first half to the
    /// second, or 0 where noise explains it.
    fn level(&self, rows: Range<usize>, given: Option<f64>, least: usize) -> Option<(Level, f64)> {
        let kept: Vec<f64> = self.value[rows]
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .collect();
        let samples = kept.len();
        if samples < least {
            let level = |value| Level {
                value,
                noise: 0.0,
                samples,
            };
            return given.map(|value| (level(value), 0.0));
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let (mut noise, mut drift) = (0.0, 0.0);
        let all = mean(&kept);
        if samples >= LEVEL_ROWS_MIN {
            let halves = kept.split_at(samples / 2);
            let means = [mean(halves.0), mean(halves.1)];
            let square =
                |v: &[f64], mean: f64| v.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>();
            let sum = square(halves.0, means[0]) + square(halves.1, means[1]);
            noise = (sum / (samples - 2) as f64).sqrt();
            let error = noise * 2.0 / (samples as f64).sqrt();
            let moved = (means[1] - means[0]).abs();
            if given.is_none() && moved > DRIFT_SURE * error {
                drift = moved;
            }
        }
        let level = Level {
            value: given.unwrap_or(all),
            noise,
            samples,
        };
        Some((level, drift))
    }

    /// The moment between two rows at which the value is `part` of the step.
    fn moment(&self, step: Height, [a, b]: [usize; 2], part: f64) -> f64 {
        let (u, v) = (step.part(self.value[a]), step.part(self.value[b]));
        let (from, to) = (self.time(a), self.time(b));
        from + (part - u) / (v - u) * (to - from)
    }

    /// The first row from the start on that has come up to `part` of the step.
    fn reached(&self, step: Height, part: f64) -> Result<usize, NoReading> {
        let mut rows = self.from..self.value.len();
        rows.find(|row| step.part(self.value[*row]) >= part)
            .ok_or(NoReading::NotReached)
    }

    fn rise(&self, step: Height) -> Result<Rise, NoReading> {
        let [low, high] = self.step.rise;
        let last = self.reached(step, high)?;
        let below = (0..last).rev().find(|row| {
            let part = step.part(self.value[*row]);
            part <= low || part.is_nan()
        });
        let below = below.ok_or(NoReading::Early)?;
        if self.is_broken(below..last + 1) {
            return Err(NoReading::Gap);
        }
        if last - below - 1 < RISE_ROWS_MIN {
            return Err(NoReading::TooFast);
        }
        let between = [
            self.moment(step, [below, below + 1], low),
            self.moment(step, [last - 1, last], high),
        ];
        if self.step.start.is_some_and(|start| between[1] < start) {
            return Err(NoReading::Early);
        }
        Ok(Rise {
            between,
            time: between[1] - between[0],
        })
    }

    fn overshoot(&self, step: Height, noise: f64) -> Result<Overshoot, NoReading> {
        let first = self.reached(step, self.step.rise[1])?;
        if self.is_broken(first..self.value.len()) {
            return Err(NoReading::Gap);
        }
        let rows = first..self.value.len();
        let count = rows.len();
        let mut top = (first, step.part(self.value[first]));
        for row in rows {
            let part = step.part(self.value[row]);
            if part > top.1 {
                top = (row, part);
            }
        }
        let part = (top.1 - 1.0).max(0.0);
        // about the furthest of `count` samples of normal noise, and one deviation more
        let reach = (2.0 * log(count as f64)).sqrt() + 1.0;
        if part > 0.0 && part < reach * noise {
            return Err(NoReading::InNoise);
        }
        Ok(Overshoot {
            at: self.time(top.0),
            value: self.value[top.0],
            part,
        })
    }

    fn settling(&self, step: Height) -> Result<Settling, NoReading> {
        let start = self.step.start.ok_or(NoReading::NoStart)?;
        let band = self.step.band;
        let len = self.value.len();
        let is_out = |row: &usize| (step.part(self.value[*row]) - 1.0).abs() > band;
        let out = (0..len).rev().find(is_out).ok_or(NoReading::Early)?;
        if self.is_broken(out..len) {
            return Err(NoReading::Gap);
        }
        if out + 1 == len {
            return Err(NoReading::NotSettled);
        }
        let edge = if step.part(self.value[out]) > 1.0 {
            1.0 + band
        } else {
            1.0 - band
        };
        let moment = self.moment(step, [out, out + 1], edge);
        let end = self.time(len - 1);
        if moment > end - (end - start) * END_PART {
            return Err(NoReading::NotSettled);
        }
        if moment < start {
            return Err(NoReading::Early);
        }
        Ok(Settling {
            at: moment,
            time: moment - start,
        })
    }
}

/// The first row whose time is `moment` or later.
fn first_from(time: &Column, moment: f64) -> usize {
    let (mut low, mut high) = (0, time.len());
    while low < high {
        let middle = usize::midpoint(low, high);
        if at(time, middle) < moment {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}
