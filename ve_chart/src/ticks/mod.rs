//! The ticks of an axis: round values, main ones with a number and fine ones between, as many as the length has room
//! for.
//!
//! Every main line is a step of the fine ones, and a number has room or is not written. The numbers step by 1, 2 and 5, so
//! that a short axis has more than one; the ticks of the ruler between the lines are those of a timeline ([`ve_ruler`]):
//! 1, 5 and 10, or the seconds, minutes and hours of a clock.

pub(crate) mod calendar;
mod even;
mod names;
pub(crate) mod time;
mod uneven;

#[cfg(test)]
mod tests;

use ve_ruler::comb::Lengths;
use ve_ruler::ladder::{APPEAR_PX, TICK_LEN_MAX, tick_len};

use crate::math::decimal;
use crate::scale::{AngleUnit, DecibelOf, Placed, Scale, TimeOrigin};
use crate::text::{Measure, Words};
use crate::unit::{Numbers, Unit, write_alone};

pub use uneven::Relation;

/// The least distance between two main lines across and up, in points.
const MAIN_ACROSS: f64 = 64.0;
const MAIN_UP: f64 = 34.0;
/// The least distance between two fine lines, in points.
const FINE: f64 = 9.0;
/// The room between two numbers across and up, in points.
const GAP_ACROSS: f32 = 10.0;
const GAP_UP: f32 = 2.0;
/// An axis shorter than this has no ticks, in points.
const LENGTH_MIN: f64 = 12.0;
/// The most ticks of an axis, whatever its length.
const TICKS_MAX: usize = 2_000;
/// The most ticks of the ruler between those with a line, whatever its length.
const NOTCHES_MAX: u32 = 6_000;

/// How much a line of the grid stands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    /// The line of the value 0.
    Zero,
    /// A line with a number.
    Main,
    /// A line between two of those.
    Fine,
}

/// One tick of an axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// Its value on the axis.
    pub value: f64,
    /// Where it is along the axis, in points.
    pub at: f32,
    /// How much its line stands out.
    pub weight: Weight,
    /// What its number says: decibels of a ratio, degrees of an angle, percent of a share, else the value.
    shown: f64,
    /// Its number in the ticks' texts.
    label: Option<Label>,
}

/// A tick of the ruler at an axis: at every line of the grid, and finer ones between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Notch {
    /// Where it is along the axis, in points.
    pub at: f32,
    /// How long it is by [`tick_len`], up to [`TICK_LEN_MAX`].
    pub len: f32,
}

/// What the numbers of a stretch have in common, for a row under them: the day of times of day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    /// Where the stretch is along the axis, in points, rising.
    pub ends: [f32; 2],
    /// Whether the stretch starts within the axis, not before it.
    pub has_start: bool,
    label: Label,
}

/// The finest even step that the list has, for the ruler's finer ones.
#[derive(Clone, Copy, Debug)]
struct Finest {
    step: even::Step,
    /// Whether the ruler counts seconds, minutes and hours, not decades.
    is_time: bool,
    /// How much of the shown number is in a point.
    per_px: f64,
    /// The least step that says something.
    least: f64,
    /// Where the steps count from, in the shown number.
    zero: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Label {
    from: u32,
    to: u32,
    width: f32,
    /// Where its middle is along the axis.
    at: f32,
}

/// Which way an axis runs, which decides the room of its numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    /// Across: the numbers stand beside each other.
    Across,
    /// Up: the numbers stand over each other.
    Up,
}

/// The room of an axis' ticks, and how their numbers are measured.
#[derive(Clone, Copy)]
pub struct Room<'a> {
    /// Which way the axis runs.
    pub along: Along,
    /// The size of the numbers in points.
    pub size: f32,
    /// Between which points a number must stay.
    pub within: [f32; 2],
    /// Whether fine lines are wanted.
    pub fine: bool,
    /// The font.
    pub measure: &'a dyn Measure,
    /// The words of a time axis.
    pub words: &'a Words,
}

impl Room<'_> {
    /// How long a number is along the axis.
    fn length(&self, width: f32) -> f32 {
        match self.along {
            Along::Across => width,
            Along::Up => self.size,
        }
    }

    /// The middle of a number `width` wide that belongs at `at`, moved so that it stays within.
    pub(crate) fn middle(&self, at: f32, width: f32) -> f32 {
        let half = self.length(width) / 2.0;
        let [from, to] = self.within;
        at.min(to - half).max(from + half)
    }
}

/// The axis that ticks are made for: a placed axis, or a second one computed from it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line<'a> {
    placed: &'a Placed,
    relation: Option<Relation>,
    lo: f64,
    hi: f64,
    names: &'a [String],
    /// Where they stand; empty for 0, 1, 2 and on.
    names_at: &'a [f64],
    /// Whether only whole values have a tick.
    is_whole: bool,
}

impl<'a> Line<'a> {
    pub(crate) fn of(placed: &'a Placed) -> Self {
        let span = placed.span();
        Self {
            placed,
            relation: None,
            lo: span.lo(),
            hi: span.hi(),
            names: &[],
            names_at: &[],
            is_whole: false,
        }
    }

    /// An axis with its names, or with ticks at whole values only.
    pub(crate) fn named(placed: &'a Placed, axis: &'a crate::Axis) -> Self {
        Self {
            names: &axis.names,
            names_at: &axis.names_at,
            is_whole: axis.is_whole,
            ..Self::of(placed)
        }
    }

    /// The second axis that `relation` makes of `placed`; `None` where the relation breaks within its range.
    pub(crate) fn second(placed: &'a Placed, relation: Relation) -> Option<Self> {
        let span = placed.span();
        let (a, b) = relation.ends(span)?;
        Some(Self {
            placed,
            relation: Some(relation),
            lo: a.min(b),
            hi: a.max(b),
            names: &[],
            names_at: &[],
            is_whole: false,
        })
    }

    fn px(&self, v: f64) -> Option<f64> {
        match self.relation {
            Some(relation) => self.placed.px(relation.back(v)),
            None => self.placed.px(v),
        }
    }

    /// The stretch number `i` between two folds, by its lowest and highest value; `None` past the last. Without folds
    /// there is one.
    fn stretch(&self, i: usize) -> Option<[f64; 2]> {
        let folds = self.placed.folds();
        let count = folds.len();
        if count == 0 {
            return (i == 0).then_some([self.lo, self.hi]);
        }
        if i > count {
            return None;
        }
        let (lo, hi) = (self.placed.span().lo(), self.placed.span().hi());
        let mut near = folds.skip(i.saturating_sub(1));
        let from = if i == 0 { lo } else { near.next()?[1] };
        let to = near.next().map_or(hi, |f| f[0]);
        let ends = [from.clamp(lo, hi), to.clamp(from.clamp(lo, hi), hi)];
        let ends = match self.relation {
            Some(relation) => ends.map(|v| relation.of(v)),
            None => ends,
        };
        Some([ends[0].min(ends[1]), ends[0].max(ends[1])])
    }

    /// How much of the value is in a point of the screen, folds aside.
    fn per_px(&self) -> f64 {
        let whole = self.placed.span().hi() - self.placed.span().lo();
        self.placed.step() * (self.hi - self.lo) / whole
    }

    fn holds(&self, v: f64) -> bool {
        // a tick at an end of the axis counts, whatever the rounding of its step
        let slack = (self.hi - self.lo) * 1e-9;
        self.lo - slack <= v && v <= self.hi + slack
    }

    /// The scale whose steps the ticks take.
    fn scale(&self) -> Scale {
        match self.relation {
            None => self.placed.scale(),
            Some(relation) if relation.is_even() && self.placed.scale() == Scale::Linear => {
                Scale::Linear
            }
            // round values wherever they fall
            Some(_) => Scale::Reciprocal,
        }
    }
}

/// The ticks of one axis. Kept from frame to frame, it allocates nothing once warm, and a range that wanders about a
/// power of a thousand keeps its prefix.
#[derive(Clone, Debug, Default)]
pub struct Ticks {
    list: Vec<Tick>,
    texts: String,
    unit: String,
    numbers: Numbers,
    notches: Vec<Notch>,
    groups: Vec<Group>,
    finest: Option<Finest>,
}

impl Ticks {
    /// The ticks of `axis` in `unit`.
    pub fn of(axis: &Placed, unit: &Unit, room: &Room<'_>) -> Self {
        let mut ticks = Self::default();
        ticks.update(&Line::of(axis), unit, room);
        ticks
    }

    /// The ticks by rising value.
    pub fn list(&self) -> &[Tick] {
        &self.list
    }

    /// The number of `tick`, for a main one.
    pub fn number(&self, tick: &Tick) -> Option<&str> {
        let label = tick.label?;
        self.texts.get(label.from as usize..label.to as usize)
    }

    /// The ticks of the ruler, in no order. They are there whether or not the fine lines are.
    pub fn notches(&self) -> &[Notch] {
        &self.notches
    }

    /// The second row of numbers, for an axis of dates across; empty for any other.
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// The text of `group`.
    pub fn group(&self, group: &Group) -> &str {
        let label = group.label;
        let text = self.texts.get(label.from as usize..label.to as usize);
        text.unwrap_or_default()
    }

    /// Where the text of `group` is along the axis: its middle and its width.
    pub fn group_at(&self, group: &Group) -> [f32; 2] {
        [group.label.at, group.label.width]
    }

    /// How the numbers are written.
    pub(crate) fn numbers(&self) -> Numbers {
        self.numbers
    }

    /// Where the middle of the number of `tick` is along the axis: at the tick, but for one that would leave its room.
    pub(crate) fn middle(&self, tick: &Tick) -> f32 {
        let Some(label) = tick.label else {
            return tick.at;
        };
        label.at
    }

    /// No ticks.
    pub(crate) fn clear(&mut self) {
        self.list.clear();
        self.texts.clear();
        self.unit.clear();
        self.notches.clear();
        self.groups.clear();
        self.finest = None;
    }

    /// The width of the number of `tick`, in points.
    pub fn width(&self, tick: &Tick) -> f32 {
        tick.label.map_or(0.0, |l| l.width)
    }

    /// What the numbers are counted in, for the title: `kHz`, `10⁶ counts`; empty where each number has its unit.
    pub fn unit(&self) -> &str {
        &self.unit
    }

    /// Makes the ticks anew.
    pub(crate) fn update(&mut self, line: &Line<'_>, unit: &Unit, room: &Room<'_>) {
        const TRIES: u32 = 16;
        self.clear();
        if line.placed.len() < LENGTH_MIN {
            return;
        }
        if !line.names.is_empty() {
            self.named(line, room);
            self.notch(line);
            if !room.fine {
                self.list.retain(|t| t.weight != Weight::Fine);
            }
            return;
        }
        let has_folds = line.placed.has_folds();
        // beside a fold two numbers can be close at any step: there one of them goes
        let tries = if has_folds { 3 } else { TRIES };
        let mut want = match room.along {
            Along::Across => MAIN_ACROSS,
            Along::Up => MAIN_UP,
        };
        let mut before = 0;
        for k in 1..=tries {
            let count = self.make(line, unit, room, want);
            if self.is_clear(room) {
                before = count;
                break;
            }
            if has_folds && k == tries {
                before = self.thin(room);
                break;
            }
            want *= 1.3;
        }
        // one number says no scale: closer lines, as long as their numbers have room
        let mut closer = want;
        while before < 2 && closer > FINE {
            closer *= 0.7;
            before = self.make(line, unit, room, closer);
            if has_folds {
                before = self.thin(room);
            } else if !self.is_clear(room) {
                self.make(line, unit, room, want);
                break;
            }
        }
        self.notch(line);
        if !room.fine {
            self.list.retain(|t| t.weight != Weight::Fine);
        }
    }

    /// Makes the ruler's ticks: one at each line, as long as its nearest neighbour of its weight is far, and finer ones
    /// where steps are even.
    fn notch(&mut self, line: &Line<'_>) {
        let is_main = |t: &Tick| t.weight != Weight::Fine;
        let mut last: [Option<usize>; 2] = [None; 2];
        self.notches.clear();
        for (i, tick) in self.list.iter().enumerate() {
            self.notches.push(Notch {
                at: tick.at,
                len: TICK_LEN_MAX as f32,
            });
            // a main line has the main ones as its neighbours, a fine one all of them
            for (rank, last) in last.iter_mut().enumerate() {
                if rank == 1 && !is_main(tick) {
                    continue;
                }
                if let Some(before) = *last {
                    let len = tick_len(f64::from((tick.at - self.list[before].at).abs())) as f32;
                    for k in [before, i] {
                        if usize::from(is_main(&self.list[k])) == rank {
                            self.notches[k].len = self.notches[k].len.min(len);
                        }
                    }
                }
                *last = Some(i);
            }
        }
        self.finer(line);
    }

    /// The ticks between the lines of even steps.
    fn finer(&mut self, line: &Line<'_>) {
        let Some(finest) = self.finest else { return };
        let Finest { step, zero, .. } = finest;
        let apart = (APPEAR_PX * finest.per_px).max(finest.least);
        let mut steps = even::ruler_steps(finest.is_time, step, apart);
        let Some((small, parts)) = steps.next() else {
            return;
        };
        let mut lengths = Lengths::new(small.value() / finest.per_px);
        for (coarser, _) in steps {
            let every = coarser.parts(small).map(|n| n as u64);
            let spacing = coarser.value() / finest.per_px;
            lengths = every
                .and_then(|n| lengths.with(n, spacing))
                .unwrap_or(lengths);
        }
        let scale = line.scale();
        for ends in (0..).map_while(|i| line.stretch(i)) {
            let [lo, hi] = ends.map(|v| even::shown(scale, v) + zero);
            let first = (lo / small.value() - 1e-9).ceil();
            let last = (hi / small.value() + 1e-9).floor();
            for k in 0..NOTCHES_MAX {
                let n = first + f64::from(k);
                if n > last {
                    break;
                }
                if n.rem_euclid(parts) == 0.0 {
                    continue;
                }
                let value = even::value(scale, small.times(n) - zero);
                if let Some(px) = line.px(value) {
                    self.notches.push(Notch {
                        at: px as f32,
                        len: lengths.at(lengths.phase(n as i128)) as f32,
                    });
                }
            }
        }
    }

    /// Makes the ticks with main lines at least `want` points apart, and counts their numbers.
    fn make(&mut self, line: &Line<'_>, unit: &Unit, room: &Room<'_>, want: f64) -> usize {
        self.clear();
        let scale = line.scale();
        match scale {
            Scale::Time(TimeOrigin::Calendar { epoch }) => self.calendar(line, epoch, room, want),
            Scale::Time(TimeOrigin::Start) => self.durations(line, room, want),
            Scale::Linear | Scale::Decibel(_) | Scale::Angle(_) | Scale::Names => {
                let step = self.even(line, scale, want);
                self.even_numbers(line, scale, unit, step);
            }
            Scale::Log => {
                self.decades(line, want);
                self.alone_numbers(unit);
            }
            Scale::Probability(_) => {
                self.shares(line, want);
                self.unit.push('%');
                self.each_number(|out, tick| write_alone(out, tick.shown, &Unit::none(), false));
            }
            Scale::SquareRoot | Scale::Reciprocal => {
                self.round_values(line, want);
                self.shared_numbers(line, unit);
            }
        }
        for tick in &mut self.list {
            if let Some(label) = &mut tick.label {
                let text = &self.texts[label.from as usize..label.to as usize];
                label.width = room.measure.width(text, room.size);
                label.at = room.middle(tick.at, label.width);
            }
        }
        self.list.iter().filter(|t| t.label.is_some()).count()
    }

    fn push(&mut self, line: &Line<'_>, (value, shown): (f64, f64), weight: Weight) {
        let is_between = line.is_whole && shown.fract() != 0.0;
        if self.list.len() >= TICKS_MAX || is_between || !line.holds(value) {
            return;
        }
        if let Some(px) = line.px(value) {
            let is_zero = value == 0.0 && weight == Weight::Main;
            self.list.push(Tick {
                // no negative zero, which would write its sign
                value: value + 0.0,
                at: px as f32,
                weight: if is_zero { Weight::Zero } else { weight },
                shown: shown + 0.0,
                label: None,
            });
        }
    }

    /// Gives every main tick the text that `write` writes.
    fn each_number(&mut self, mut write: impl FnMut(&mut String, &Tick)) {
        for tick in &mut self.list {
            if tick.weight == Weight::Fine {
                continue;
            }
            let from = self.texts.len() as u32;
            write(&mut self.texts, tick);
            tick.label = Some(Label {
                from,
                to: self.texts.len() as u32,
                width: 0.0,
                at: tick.at,
            });
        }
    }

    fn even_numbers(&mut self, line: &Line<'_>, scale: Scale, unit: &Unit, step: f64) {
        let own;
        let unit = match scale {
            Scale::Angle(_) => {
                own = Unit::new("°");
                &own
            }
            Scale::Decibel(DecibelOf::Power | DecibelOf::Amplitude) => {
                own = Unit::new("dB");
                &own
            }
            _ => unit,
        };
        let shown = |v: f64| match scale {
            Scale::Angle(AngleUnit::Degrees) | Scale::Linear | Scale::Names => v,
            _ => scale.place(v).unwrap_or(v),
        };
        let mut numbers = self.numbers;
        numbers.over(unit, (shown(line.lo), shown(line.hi)), step);
        self.each_number(|out, tick| numbers.write(out, tick.shown, unit));
        numbers.write_unit(&mut self.unit, unit);
        self.numbers = numbers;
    }

    /// Numbers of round values at uneven places: as many decimals as the closest two need.
    fn shared_numbers(&mut self, line: &Line<'_>, unit: &Unit) {
        let mut step = f64::INFINITY;
        let mut last: Option<f64> = None;
        for tick in self.list.iter().filter(|t| t.weight != Weight::Fine) {
            if let Some(last) = last {
                step = step.min(tick.value - last);
            }
            last = Some(tick.value);
        }
        if !step.is_finite() {
            step = last
                .filter(|v| *v != 0.0)
                .map_or(line.hi - line.lo, f64::abs);
        }
        let mut numbers = self.numbers;
        // a step of 1-2-5 has one digit, whatever the subtraction left behind it
        let step = decimal(1.0, crate::math::decade(step * (1.0 + 1e-9)));
        numbers.over(unit, (line.lo, line.hi), step);
        self.each_number(|out, tick| numbers.write(out, tick.shown, unit));
        numbers.write_unit(&mut self.unit, unit);
        self.numbers = numbers;
    }

    /// Numbers over decades, each with its own prefix and unit.
    fn alone_numbers(&mut self, unit: &Unit) {
        let has_unit = unit.takes_prefix();
        self.each_number(|out, tick| write_alone(out, tick.shown, unit, has_unit));
        if !has_unit {
            self.unit.push_str(unit.symbol());
        }
    }

    /// Takes the numbers away that have no room beside the one before. Gives how many are left.
    fn thin(&mut self, room: &Room<'_>) -> usize {
        let gap = match room.along {
            Along::Across => GAP_ACROSS,
            Along::Up => GAP_UP,
        };
        let mut last: Option<(f32, f32)> = None;
        let mut count = 0;
        for tick in &mut self.list {
            let Some(label) = tick.label else { continue };
            let half = room.length(label.width) / 2.0;
            if last.is_some_and(|(at, before)| (label.at - at).abs() < half + before + gap) {
                tick.label = None;
                tick.weight = Weight::Fine;
            } else {
                last = Some((label.at, half));
                count += 1;
            }
        }
        count
    }

    /// Whether every number has its room and none is there twice.
    fn is_clear(&self, room: &Room<'_>) -> bool {
        let gap = match room.along {
            Along::Across => GAP_ACROSS,
            Along::Up => GAP_UP,
        };
        let mut last: Option<(f32, f32, &str)> = None;
        for tick in &self.list {
            let Some(text) = self.number(tick) else {
                continue;
            };
            let width = self.width(tick);
            let (at, half) = (self.middle(tick), room.length(width) / 2.0);
            if let Some((before, half_before, text_before)) = last
                && ((at - before).abs() < half + half_before + gap || text == text_before)
            {
                return false;
            }
            last = Some((at, half, text));
        }
        true
    }

    fn sort(&mut self) {
        self.list
            .sort_unstable_by(|a, b| a.value.total_cmp(&b.value));
    }
}
