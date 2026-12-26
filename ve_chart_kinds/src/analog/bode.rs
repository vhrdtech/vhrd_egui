//! The Bode plot of a loop or a filter: gain and phase over one frequency axis, with the margins of the loop.

use std::fmt;

use libm::{atan2, exp10, hypot, log10};
use ve_chart::{
    AngleUnit, Axis, AxisOf, Chart, Column, Dash, DecibelOf, Gap, GapWhy, Layer, Look, Mark, Name,
    Pane, Role, Rule, Scale, Series, Xy,
};

use super::numbers::{AnalogError, at, rising, same_length, short, tenths};

/// The largest step of the phase from one row to the next, in degrees, that is believed. A larger one may as well go the
/// other way round.
const STEP_MAX: f64 = 90.0;
/// The most margins drawn as arrows, the smallest first.
const DRAWN_MAX: usize = 6;
/// The most doubts and hidden crossings that the chart names.
const NAMED_MAX: usize = 3;
/// The least coherence that is trusted, unless told otherwise.
const COHERENCE_MIN: f64 = 0.8;

/// Where the loop would ring: the phase at which a gain of 0 dB is the edge of stability.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Critical {
    /// −180°: the gain of the loop without the minus sign of its feedback, as textbooks and simulators give it.
    #[default]
    HalfTurn,
    /// 0°: the minus sign is in the data, as an analyzer measures a loop that a signal is injected in.
    Zero,
}

impl Critical {
    /// Its phase in degrees.
    pub fn phase(self) -> f64 {
        match self {
            Self::HalfTurn => -180.0,
            Self::Zero => 0.0,
        }
    }
}

/// How the phase is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PhaseGiven {
    /// Within one turn, or anyhow: whole turns are added so that each step is the shortest one.
    #[default]
    Folded,
    /// With all its turns: it is drawn as it is.
    Whole,
}

/// Gain and phase over frequency, and how to read them.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Bode {
    /// The frequencies in hertz, above 0 and rising.
    pub frequency: Column,
    /// The gain at each, in decibels.
    pub gain: Column,
    /// The phase at each, in degrees.
    pub phase: Column,
    /// How the phase is given.
    pub phase_given: PhaseGiven,
    /// The first phase is put in the turn about this one, in degrees; `None` leaves it as it is.
    pub phase_near: Option<f64>,
    /// The coherence at each frequency, from 0 to 1.
    pub coherence: Option<Column>,
    /// Rows of a lower coherence are not trusted: a gap.
    pub coherence_min: f64,
    /// Where the loop would ring; `None` for a filter, which has no margins.
    pub critical: Option<Critical>,
}

impl Bode {
    /// A loop with a gain in decibels and a phase in degrees at each `frequency` in hertz.
    pub fn new(
        frequency: impl Into<Column>,
        gain: impl Into<Column>,
        phase: impl Into<Column>,
    ) -> Self {
        Self {
            frequency: frequency.into(),
            gain: gain.into(),
            phase: phase.into(),
            phase_given: PhaseGiven::Folded,
            phase_near: None,
            coherence: None,
            coherence_min: COHERENCE_MIN,
            critical: Some(Critical::HalfTurn),
        }
    }

    /// A loop with a complex gain `[re, im]` at each `frequency` in hertz.
    pub fn from_complex(frequency: impl Into<Column>, gain: &[[f64; 2]]) -> Self {
        let decibels = gain.iter().map(|[re, im]| 20.0 * log10(hypot(*re, *im)));
        let degrees = gain.iter().map(|[re, im]| atan2(*im, *re).to_degrees());
        Self::new(
            frequency,
            decibels.collect::<Column>(),
            degrees.collect::<Column>(),
        )
    }

    /// With a phase that has all its turns already.
    #[must_use]
    pub fn whole_phase(mut self) -> Self {
        self.phase_given = PhaseGiven::Whole;
        self
    }

    /// With the first phase in the turn about `degrees`: −180 for a loop that starts with two integrators.
    #[must_use]
    pub fn phase_near(mut self, degrees: f64) -> Self {
        self.phase_near = Some(degrees);
        self
    }

    /// With the `coherence` at each frequency, trusted from `least` on.
    #[must_use]
    pub fn coherence(mut self, coherence: impl Into<Column>, least: f64) -> Self {
        self.coherence = Some(coherence.into());
        self.coherence_min = least;
        self
    }

    /// With another critical phase.
    #[must_use]
    pub fn critical(mut self, critical: Critical) -> Self {
        self.critical = Some(critical);
        self
    }

    /// A filter: no margins are read or drawn.
    #[must_use]
    pub fn filter(mut self) -> Self {
        self.critical = None;
        self
    }

    /// The chart, and what was read.
    pub fn draw(&self) -> Result<(Chart, BodeReading), AnalogError> {
        self.check()?;
        let curve = Curve::new(self);
        let reading = curve.read(self.critical);
        let chart = curve.chart(self, &reading)?;
        Ok((chart, reading))
    }

    fn check(&self) -> Result<(), AnalogError> {
        same_length(&self.frequency, &self.gain)?;
        same_length(&self.frequency, &self.phase)?;
        if let Some(coherence) = &self.coherence {
            same_length(&self.frequency, coherence)?;
        }
        if !(0.0..=1.0).contains(&self.coherence_min) {
            return Err(AnalogError::Setting("the least coherence is not in 0 to 1"));
        }
        if self.phase_near.is_some_and(|near| !near.is_finite()) {
            return Err(AnalogError::Setting("the phase to start near is no number"));
        }
        rising(&self.frequency)?;
        match self.frequency.get(0) {
            Some(first) if first <= 0.0 => Err(AnalogError::NotPositive { row: 0 }),
            _ => Ok(()),
        }
    }
}

/// A frequency at which the gain passes 0 dB, or the phase the critical one.
///
/// It is read on a straight line between two rows, over the logarithm of the frequency.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Crossing {
    /// The frequency in hertz.
    pub frequency: f64,
    /// The gain there in decibels.
    pub gain: f64,
    /// The phase there in degrees, with its turns.
    pub phase: f64,
    /// Where the gain passes 0 dB: the phase over the critical one, in degrees from −180 to 180. Where the phase passes
    /// the critical one: how many decibels the gain can rise before it is 0 dB there; negative for how far it can fall.
    pub margin: f64,
}

/// What is passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// The gain passes 0 dB.
    Gain,
    /// The phase passes the critical one.
    Phase,
}

/// A crossing that the data hide: it is there, but its margin cannot be read.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Hidden {
    /// What is passed.
    pub what: What,
    /// Between which frequencies, in hertz.
    pub between: [f64; 2],
    /// Whether rows are missing there or not trusted. Otherwise the phase makes too large a step.
    pub in_gap: bool,
}

/// A step of the phase that may as well go the other way round, as the frequencies are too far apart there. From it on,
/// the phase may be off by whole turns, which changes no margin.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Doubt {
    /// Between which frequencies, in hertz.
    pub between: [f64; 2],
    /// The step as it is drawn, in degrees.
    pub step: f64,
}

/// Why there is no margin.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum NoMargin {
    /// It is a filter, not a loop.
    NoLoop,
    /// No row can be used.
    NoData,
    /// The gain never comes down to 0 dB in these data.
    GainOver,
    /// The gain never comes up to 0 dB in these data.
    GainUnder,
    /// The phase never passes the critical one in these data.
    PhaseOff(Critical),
    /// The only crossings are hidden; this is the first.
    Hidden(Hidden),
}

impl fmt::Display for NoMargin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoLoop => write!(f, "not a loop"),
            Self::NoData => write!(f, "no usable data"),
            Self::GainOver => write!(f, "gain over 0 dB"),
            Self::GainUnder => write!(f, "gain under 0 dB"),
            Self::PhaseOff(critical) => {
                write!(f, "{} not reached", tenths(critical.phase(), "°"))
            }
            Self::Hidden(hidden) => write!(f, "{hidden}"),
        }
    }
}

impl fmt::Display for Hidden {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match (self.what, self.in_gap) {
            (What::Gain, true) => "0 dB lies in a gap",
            (What::Phase, true) => "it lies in a gap",
            (What::Gain, false) => "phase unsure at 0 dB",
            (What::Phase, false) => "phase steps past it",
        })
    }
}

/// What a Bode plot tells of a loop.
///
/// The signs of the margins are no proof of stability: a loop that passes 0 dB or the critical phase several times can
/// be stable with a negative gain margin.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BodeReading {
    /// Every place where the gain passes 0 dB, by frequency; the margin is a phase margin in degrees.
    pub crossovers: Vec<Crossing>,
    /// Every place where the phase passes the critical one, by frequency; the margin is a gain margin in decibels.
    pub phase_crossings: Vec<Crossing>,
    /// Of `crossovers`, the one with the smallest margin, whatever its sign.
    pub phase_margin: Result<Crossing, NoMargin>,
    /// Of `phase_crossings`, the one with the smallest margin, whatever its sign.
    pub gain_margin: Result<Crossing, NoMargin>,
    /// Crossings that the data hide. With any of them, a smaller margin may be hidden too.
    pub hidden: Vec<Hidden>,
    /// Steps of the phase that may go the other way round.
    pub doubts: Vec<Doubt>,
}

/// A row that is there and trusted.
#[derive(Clone, Copy)]
struct Point {
    row: usize,
    frequency: f64,
    gain: f64,
    /// With its turns.
    phase: f64,
}

/// The usable rows of a [`Bode`], the phase unwrapped.
struct Curve {
    points: Vec<Point>,
}

/// Whether the phase makes too large a step from `a` to `b`.
fn is_doubtful(a: &Point, b: &Point) -> bool {
    (b.phase - a.phase).abs() > STEP_MAX
}

/// `degrees` between −180, not included, and 180.
fn within_turn(degrees: f64) -> f64 {
    let rest = degrees - 360.0 * (degrees / 360.0).round();
    if rest <= -180.0 { rest + 360.0 } else { rest }
}

/// The critical phase in the turn that `phase` is nearest to.
fn nearest_turn(critical: Critical, phase: f64) -> f64 {
    phase - within_turn(phase - critical.phase())
}

/// Where values pass a whole multiple of `every`, or 0 where there is none.
fn is_on(value: f64, every: Option<f64>) -> bool {
    match every {
        Some(every) => (value / every).round() * every == value,
        None => value == 0.0,
    }
}

/// How far on the way from `a` to `b`, neither of them on it, the first multiple is passed.
fn passed(a: f64, b: f64, every: Option<f64>) -> Option<f64> {
    let level = match every {
        Some(every) if b > a => (a / every).ceil() * every,
        Some(every) => (a / every).floor() * every,
        None => 0.0,
    };
    let is_between = (a < level && level < b) || (b < level && level < a);
    is_between.then(|| (level - a) / (b - a))
}

impl Curve {
    fn new(bode: &Bode) -> Self {
        let mut points: Vec<Point> = Vec::new();
        for row in 0..bode.frequency.len() {
            let (gain, phase) = (at(&bode.gain, row), at(&bode.phase, row));
            if !(gain.is_finite() && phase.is_finite()) || !is_trusted(bode, row) {
                continue;
            }
            let near = match (points.last(), bode.phase_given) {
                (None, _) => bode.phase_near,
                (Some(last), PhaseGiven::Folded) => Some(last.phase),
                (Some(_), PhaseGiven::Whole) => None,
            };
            // counted in whole turns, so that no rounding adds up
            let turns = near.map_or(0.0, |near| ((near - phase) / 360.0).round());
            points.push(Point {
                row,
                frequency: at(&bode.frequency, row),
                gain,
                phase: phase + 360.0 * turns,
            });
        }
        if let (PhaseGiven::Whole, Some(first)) = (bode.phase_given, points.first()) {
            // a whole phase moves as one: the first point has moved already
            let moved = first.phase - at(&bode.phase, first.row);
            points.iter_mut().skip(1).for_each(|p| p.phase += moved);
        }
        Self { points }
    }

    fn read(&self, critical: Option<Critical>) -> BodeReading {
        let doubts = self.points.windows(2).filter(|w| is_doubtful(&w[0], &w[1]));
        let mut reading = BodeReading {
            crossovers: Vec::new(),
            phase_crossings: Vec::new(),
            phase_margin: Err(NoMargin::NoLoop),
            gain_margin: Err(NoMargin::NoLoop),
            hidden: Vec::new(),
            doubts: doubts
                .map(|w| Doubt {
                    between: [w[0].frequency, w[1].frequency],
                    step: w[1].phase - w[0].phase,
                })
                .collect(),
        };
        let Some(critical) = critical else {
            return reading;
        };
        let over = |p: &Point| p.phase - critical.phase();
        let mut hidden = Vec::new();
        reading.crossovers = self.crossings(What::Gain, |p| p.gain, None, &mut hidden);
        reading.phase_crossings = self.crossings(What::Phase, over, Some(360.0), &mut hidden);
        for c in &mut reading.crossovers {
            c.gain = 0.0;
            c.margin = within_turn(c.phase - critical.phase());
        }
        for c in &mut reading.phase_crossings {
            c.margin = -c.gain;
        }
        let why_not = |what: What| {
            let first = hidden.iter().find(|h| h.what == what);
            match (first, self.points.first(), what) {
                (Some(hidden), _, _) => NoMargin::Hidden(*hidden),
                (None, None, _) => NoMargin::NoData,
                (None, Some(p), What::Gain) if p.gain > 0.0 => NoMargin::GainOver,
                (None, Some(_), What::Gain) => NoMargin::GainUnder,
                (None, Some(_), What::Phase) => NoMargin::PhaseOff(critical),
            }
        };
        reading.phase_margin = smallest(&reading.crossovers).ok_or_else(|| why_not(What::Gain));
        reading.gain_margin =
            smallest(&reading.phase_crossings).ok_or_else(|| why_not(What::Phase));
        reading.hidden = hidden;
        reading
    }

    /// Where `value` passes 0, or a multiple of `every`. A stretch that stays on it counts by its two ends.
    fn crossings(
        &self,
        what: What,
        value: impl Fn(&Point) -> f64,
        every: Option<f64>,
        hidden: &mut Vec<Hidden>,
    ) -> Vec<Crossing> {
        let is_there = |at: usize| self.points.get(at).is_some_and(|p| is_on(value(p), every));
        let mut found = Vec::new();
        for (i, a) in self.points.iter().enumerate() {
            if is_there(i) {
                if !(i > 0 && is_there(i - 1) && is_there(i + 1)) {
                    found.push(between(a, a, 0.0));
                }
                continue;
            }
            let Some(b) = self.points.get(i + 1).filter(|_| !is_there(i + 1)) else {
                continue;
            };
            let Some(part) = passed(value(a), value(b), every) else {
                continue;
            };
            let in_gap = b.row - a.row > 1;
            if in_gap || is_doubtful(a, b) {
                hidden.push(Hidden {
                    what,
                    between: [a.frequency, b.frequency],
                    in_gap,
                });
            } else {
                found.push(between(a, b, part));
            }
        }
        found
    }

    /// The rows from one usable point to the next that are drawn as a gap: those not trusted, and with `doubts` the
    /// steps of the phase that are not believed.
    fn gaps(&self, bode: &Bode, doubts: bool) -> Vec<Gap> {
        let mut gaps = Vec::new();
        let mut add = |rows: std::ops::Range<usize>, is_sure: bool| {
            if !is_sure || rows.clone().any(|row| !is_trusted(bode, row)) {
                gaps.push(Gap {
                    rows,
                    why: GapWhy::NotTrusted,
                });
            }
        };
        let ends = self.points.first().zip(self.points.last());
        let Some((first, last)) = ends else {
            add(0..bode.frequency.len(), true);
            return gaps;
        };
        add(0..first.row, true);
        for w in self.points.windows(2) {
            add(
                w[0].row + 1..w[1].row,
                !(doubts && is_doubtful(&w[0], &w[1])),
            );
        }
        add(last.row + 1..bode.frequency.len(), true);
        gaps
    }

    /// The curve of `value` over all rows, missing where a row cannot be used.
    fn series(
        &self,
        bode: &Bode,
        value: impl Fn(&Point) -> f64,
        doubts: bool,
    ) -> Result<Series, AnalogError> {
        let mut all = vec![f64::NAN; bode.frequency.len()];
        self.points.iter().for_each(|p| all[p.row] = value(p));
        let gaps = self.gaps(bode, doubts);
        Ok(Series::with_gaps(bode.frequency.clone(), all, gaps)?)
    }

    fn chart(&self, bode: &Bode, reading: &BodeReading) -> Result<Chart, AnalogError> {
        let line =
            |name: &str, series| Layer::new(name, Mark::Line(series), Look::series(0).unnamed());
        let mut gain = vec![line("gain", self.series(bode, |p| p.gain, false)?)];
        let mut phase = vec![line("phase", self.series(bode, |p| p.phase, true)?)];
        if let Some(critical) = bode.critical {
            self.margins(critical, reading, [&mut gain, &mut phase])?;
        }
        let doubts = reading.doubts.iter().take(NAMED_MAX).map(|d| {
            let middle = middle(d.between);
            Name::new([middle, self.phase_at(middle)], "phase unsure: large step")
        });
        phase.extend(names("doubts", doubts.collect()));
        let across = Axis::new("Frequency", "Hz").scale(Scale::Log);
        let up = Axis::new("Gain", "dB").scale(Scale::Decibel(DecibelOf::Level));
        let turn = Axis::new("Phase", "°").scale(Scale::Angle(AngleUnit::Degrees));
        Ok(Chart::new([
            Pane::new(Xy::new(across, up), gain),
            Pane::new(Xy::new(AxisOf::Before, turn), phase),
        ]))
    }

    /// The lines of 0 dB and of the critical phase, an arrow for each margin, and its name or why there is none.
    fn margins(
        &self,
        critical: Critical,
        reading: &BodeReading,
        [gain, phase]: [&mut Vec<Layer>; 2],
    ) -> Result<(), AnalogError> {
        let limit = |name: &str, y| {
            let look = Look::role(Role::Outline).dash(Dash::Dashed).width(1.0);
            Layer::new(name, Mark::Rule(Rule::Y(y)), look.unnamed())
        };
        let base = |c: &Crossing| c.phase - c.margin;
        gain.push(limit("0 dB", 0.0));
        let crossovers = drawn(&reading.crossovers);
        let turns = drawn(&reading.phase_crossings);
        let mut levels: Vec<f64> = crossovers.iter().map(base).collect();
        levels.extend(turns.iter().map(|c| c.phase));
        if levels.is_empty() {
            levels.push(nearest_turn(
                critical,
                self.points.last().map_or(critical.phase(), |p| p.phase),
            ));
        }
        levels.iter_mut().for_each(|v| *v = v.round());
        levels.sort_by(f64::total_cmp);
        levels.dedup();
        phase.extend(levels.iter().map(|v| limit("critical phase", *v)));

        // each margin's frequency also in the other pane, where nothing else marks it
        let mark = |c: &Crossing| {
            let look = Look::role(Role::Outline).dash(Dash::Dotted).width(1.0);
            Layer::new("margin", Mark::Rule(Rule::X(c.frequency)), look.unnamed())
        };
        gain.extend(reading.phase_margin.as_ref().ok().map(mark));
        phase.extend(reading.gain_margin.as_ref().ok().map(mark));
        gain.extend(dots(&reading.crossovers, |c| c.gain)?);
        gain.extend(dots(&reading.phase_crossings, |c| c.gain)?);
        phase.extend(dots(&reading.crossovers, |c| c.phase)?);
        phase.extend(dots(&reading.phase_crossings, |c| c.phase)?);
        let arrows = |list: &[Crossing], ends: &dyn Fn(&Crossing) -> [f64; 2]| {
            let one = |c: &Crossing| ends(c).map(|y| [c.frequency, y]);
            let look = Look::role(Role::Outline).width(2.0);
            Layer::new(
                "margins",
                Mark::Arrows(list.iter().map(one).collect()),
                look.unnamed(),
            )
        };
        if !turns.is_empty() {
            gain.push(arrows(&turns, &|c| [c.gain, 0.0]));
        }
        if !crossovers.is_empty() {
            phase.push(arrows(&crossovers, &|c| [base(c), c.phase]));
        }
        let mut over = name_all("phase margin", &crossovers, "°", |c| {
            f64::midpoint(base(c), c.phase)
        });
        let mut under = name_all("gain margin", &turns, "dB", |c| c.gain / 2.0);
        let [mut on_gain, mut on_phase] = self.unread(critical, reading, levels[0]);
        under.append(&mut on_gain);
        over.append(&mut on_phase);
        gain.extend(names("gain margins", under));
        phase.extend(names("phase margins", over));
        Ok(())
    }

    /// Why there is no margin, and the hidden crossings: names for the gain and for the phase.
    fn unread(&self, critical: Critical, reading: &BodeReading, level: f64) -> [Vec<Name>; 2] {
        let ends = self.points.first().zip(self.points.last());
        let across = ends.map(|(a, b)| middle([a.frequency, b.frequency]));
        let place = |why: &NoMargin| match why {
            NoMargin::Hidden(h) => Some(middle(h.between)),
            _ => across,
        };
        let (mut on_gain, mut on_phase) = (Vec::new(), Vec::new());
        if let Err(why) = &reading.phase_margin
            && let Some(x) = place(why)
        {
            on_gain.push(Name::new([x, 0.0], format!("no phase margin: {why}")));
        }
        if let Err(why) = &reading.gain_margin
            && let Some(x) = place(why)
        {
            on_phase.push(Name::new([x, level], format!("no gain margin: {why}")));
        }
        // the first one is named already where it is why there is no margin
        let is_told = |h: &&Hidden| {
            let why = Some(NoMargin::Hidden(**h));
            reading.phase_margin.err() != why && reading.gain_margin.err() != why
        };
        for h in reading.hidden.iter().filter(is_told).take(NAMED_MAX) {
            let x = middle(h.between);
            match h.what {
                What::Gain => on_gain.push(Name::new([x, 0.0], h.to_string())),
                What::Phase => {
                    on_phase.push(Name::new(
                        [x, nearest_turn(critical, self.phase_at(x))],
                        h.to_string(),
                    ));
                }
            }
        }
        [on_gain, on_phase]
    }

    /// The phase at or before `frequency`.
    fn phase_at(&self, frequency: f64) -> f64 {
        let after = self.points.partition_point(|p| p.frequency <= frequency);
        let point = self.points.get(after.saturating_sub(1));
        point.map_or(f64::NAN, |p| p.phase)
    }
}

fn is_trusted(bode: &Bode, row: usize) -> bool {
    let coherence = bode.coherence.as_ref();
    coherence.is_none_or(|c| at(c, row) >= bode.coherence_min)
}

/// The point `part` of the way from `a` to `b`.
fn between(a: &Point, b: &Point, part: f64) -> Crossing {
    let on = |a: f64, b: f64| a + (b - a) * part;
    let frequency = if part == 0.0 {
        a.frequency
    } else {
        exp10(on(log10(a.frequency), log10(b.frequency)))
    };
    Crossing {
        frequency,
        gain: on(a.gain, b.gain),
        phase: on(a.phase, b.phase),
        margin: 0.0,
    }
}

/// The middle of two frequencies on a log axis.
fn middle([a, b]: [f64; 2]) -> f64 {
    a.sqrt() * b.sqrt()
}

fn smallest(all: &[Crossing]) -> Option<Crossing> {
    let by_size = |a: &&Crossing, b: &&Crossing| a.margin.abs().total_cmp(&b.margin.abs());
    all.iter().min_by(by_size).copied()
}

/// The crossings that get an arrow, the smallest margin first.
fn drawn(all: &[Crossing]) -> Vec<Crossing> {
    let mut all = all.to_vec();
    all.sort_by(|a, b| a.margin.abs().total_cmp(&b.margin.abs()));
    all.truncate(DRAWN_MAX);
    all
}

/// The first with its full name, the others in short.
fn name_all(what: &str, drawn: &[Crossing], unit: &str, y: impl Fn(&Crossing) -> f64) -> Vec<Name> {
    let name = |(i, c): (usize, &Crossing)| {
        let (margin, at) = (tenths(c.margin, unit), short(c.frequency, "Hz"));
        let text = if i == 0 {
            format!("{what} {margin} at {at}")
        } else {
            format!("{margin} at {at}")
        };
        Name::new([c.frequency, y(c)], text)
    };
    drawn.iter().enumerate().map(name).collect()
}

fn names(name: &str, list: Vec<Name>) -> Option<Layer> {
    let look = Look::role(Role::Outline).unnamed();
    (!list.is_empty()).then(|| Layer::new(name, Mark::Names(list), look))
}

fn dots(all: &[Crossing], y: impl Fn(&Crossing) -> f64) -> Result<Option<Layer>, AnalogError> {
    if all.is_empty() {
        return Ok(None);
    }
    let x = all.iter().map(|c| c.frequency).collect::<Column>();
    let series = Series::new(x, all.iter().map(y).collect::<Column>())?;
    let look = Look::role(Role::Outline).unnamed();
    Ok(Some(Layer::new("crossings", Mark::Points(series), look)))
}
