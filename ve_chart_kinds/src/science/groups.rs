//! Groups of values side by side: a box, its whiskers and every single point.

use ve_chart::{
    Axis, Chart, Column, Layer, Look, Mark, Name, Pane, Role, Series, Symbol, Unit, Xy,
};

use super::input::{InputError, Quantity, check_values};
use super::stats::coverage;
use crate::value::Value;

/// The fewest values with quartiles that say something.
const BOX_MIN: usize = 5;
/// Half the width of a box, of the step from group to group.
const HALF: f64 = 0.34;
/// How far apart points of one height lie.
const APART: f64 = 0.05;
/// How many heights points are sorted into.
const HEIGHTS: f64 = 50.0;
/// How far whiskers reach at most, in heights of the box.
const WHISKER: f64 = 1.5;

/// Groups of values to compare: each a box with all its points.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Groups {
    /// What is compared, without its unit.
    pub title: String,
    /// The unit of the values.
    pub unit: Unit,
    /// The name and the values of each group. A value that is not finite is missing.
    pub groups: Vec<(String, Vec<f64>)>,
}

/// What was read from groups of values, in their order.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GroupsRead {
    /// Each group.
    pub groups: Vec<GroupRead>,
    /// Their unit.
    pub unit: Unit,
}

/// What was read from one group.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GroupRead {
    /// Its name.
    pub name: String,
    /// How many values it has.
    pub count: usize,
    /// How many are missing.
    pub missing: usize,
    /// The mean with its standard error; `None` without values.
    pub mean: Option<Value>,
    /// The standard deviation of the values; `None` for fewer than two.
    pub deviation: Option<f64>,
    /// The quartiles and the whiskers. `None` for fewer than five values, where they would only repeat the points.
    pub five: Option<Five>,
}

/// The five numbers of a box.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Five {
    /// The lowest value within one and a half heights of the box from it.
    pub low: f64,
    /// A quarter of the values lies below.
    pub quarter: f64,
    /// Half of them.
    pub median: f64,
    /// Three quarters of them.
    pub three_quarters: f64,
    /// The highest value within one and a half heights of the box from it.
    pub high: f64,
    /// How many values lie past the whiskers.
    pub outside: usize,
}

impl Groups {
    /// Groups of `title` in `unit`, none yet.
    pub fn new(title: impl Into<String>, unit: impl Into<Unit>) -> Self {
        Self {
            title: title.into(),
            unit: unit.into(),
            groups: Vec::new(),
        }
    }

    /// With the group `name` of `values`.
    #[must_use]
    pub fn group(mut self, name: impl Into<String>, values: impl Into<Vec<f64>>) -> Self {
        self.groups.push((name.into(), values.into()));
        self
    }

    /// The chart and what was read from it.
    ///
    /// The groups stand side by side with how many values each has. A box holds the middle half of the values, its line
    /// is the median, and every value is a point: beside others of its height, by a rule and not by chance.
    pub fn draw(&self) -> Result<(Chart, GroupsRead), InputError> {
        if self.groups.is_empty() {
            return Err(InputError::Empty { what: "groups" });
        }
        let mut sorted = Vec::new();
        for (_, values) in &self.groups {
            check_values("value", values, |_| true)?;
            sorted.push(sort(values));
        }
        let (low, high) = ends(sorted.iter().flatten().copied());
        if low > high {
            return Err(InputError::Empty { what: "values" });
        }
        let mut read = Vec::new();
        let (mut boxes, mut medians, mut whiskers) = (Vec::new(), Path::default(), Path::default());
        let (mut points, mut names) = (Path::default(), Vec::new());
        for (at, ((name, values), sorted)) in self.groups.iter().zip(&sorted).enumerate() {
            let group = GroupRead::new(name, values, sorted);
            let at = at as f64;
            if let Some(five) = &group.five {
                boxes.push(outline([
                    [at - HALF, five.quarter],
                    [at + HALF, five.three_quarters],
                ])?);
                medians.line([[at - HALF, five.median], [at + HALF, five.median]]);
                for (from, to) in [(five.quarter, five.low), (five.three_quarters, five.high)] {
                    whiskers.line([[at, from], [at, to]]);
                    whiskers.line([[at - HALF / 3.0, to], [at + HALF / 3.0, to]]);
                }
            } else if let Some(top) = sorted.last() {
                let why = format!("no box: {} of {BOX_MIN} values", sorted.len());
                names.push(Name::new([at, *top], why));
            }
            beside(at, sorted, (high - low) / HEIGHTS, &mut points);
            read.push(group);
        }
        let mut layers = Vec::new();
        if !boxes.is_empty() {
            let look = || Look::series(1).unnamed();
            // faint, so that the points in them are seen
            let boxes = boxes.into_iter().map(Mark::Outline);
            layers.extend(boxes.map(|b| Layer::new("middle half", b, look().width(1.0))));
            let whiskers = Mark::Line(whiskers.series()?);
            layers.push(Layer::new("whiskers", whiskers, look().width(1.0)));
            let medians = Mark::Line(medians.series()?);
            layers.push(Layer::new("median", medians, look().width(2.5)));
        }
        let look = Look::series(0).symbol(Symbol::Ring).size(4.0).unnamed();
        layers.push(Layer::new("values", Mark::Points(points.series()?), look));
        if !names.is_empty() {
            layers.push(Layer::new(
                "",
                Mark::Names(names),
                Look::role(Role::Warning),
            ));
        }
        let told = read.iter().map(|g| format!("{}, n = {}", g.name, g.count));
        let plane = Xy::new(
            Axis::of_names("", told),
            Axis::new(self.title.clone(), self.unit.clone()),
        );
        let read = GroupsRead {
            groups: read,
            unit: self.unit.clone(),
        };
        let chart = Chart::new([Pane::new(plane, layers)]).notes(read.notes());
        Ok((chart, read))
    }
}

/// The box between two corners.
fn outline([[a, b], [c, d]]: [[f64; 2]; 2]) -> Result<Series, InputError> {
    Ok(Series::new(vec![a, c, c, a], vec![b, b, d, d])?)
}

/// `value` with one digit less than its `error` has room for, to be read beside a mean with that error.
pub(crate) fn beside_error(value: f64, error: Option<f64>) -> f64 {
    let Some(error) = error.filter(|e| *e > 0.0) else {
        return value;
    };
    let digits = 1.0 - libm::log10(error).floor();
    if !(0.0..=15.0).contains(&digits) {
        return value;
    }
    // Rust rounds decimals the same on every target
    let digits = digits as usize;
    format!("{value:.digits$}").parse().unwrap_or(value)
}

/// Points of a line with breaks, or of a cloud.
#[derive(Default)]
struct Path([Vec<f64>; 2]);

impl Path {
    fn point(&mut self, point: [f64; 2]) {
        self.0.iter_mut().zip(point).for_each(|(to, v)| to.push(v));
    }

    /// A line from one point to another, apart from the one before.
    fn line(&mut self, ends: [[f64; 2]; 2]) {
        if !self.0[0].is_empty() {
            self.point([f64::NAN; 2]);
        }
        ends.into_iter().for_each(|p| self.point(p));
    }

    fn series(self) -> Result<Series, InputError> {
        let [x, y] = self.0.map(Column::from);
        Ok(Series::new(x, y)?)
    }
}

/// Puts the `sorted` points of the group at `at` beside each other where they are closer than `height`.
fn beside(at: f64, sorted: &[f64], height: f64, out: &mut Path) {
    let mut rest = sorted;
    while let Some(first) = rest.first() {
        let len = rest.partition_point(|v| *v <= first + height);
        let (row, after) = rest.split_at(len);
        let apart = APART.min(2.0 * HALF / len as f64);
        // the middle first, then right and left in turn: a row reads as symmetric at any count
        for (k, v) in row.iter().enumerate() {
            let side = if k % 2 == 1 { 1.0 } else { -1.0 };
            let middle = if len.is_multiple_of(2) { 0.5 } else { 0.0 };
            let steps = (k as f64 / 2.0).ceil();
            out.point([at + apart * (side * steps - middle), *v]);
        }
        rest = after;
    }
}

pub(crate) fn sort(values: &[f64]) -> Vec<f64> {
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    sorted.sort_by(f64::total_cmp);
    sorted
}

/// The lowest and the highest of `values`; the low end is above the high one where there are none.
pub(crate) fn ends(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
        (lo.min(v), hi.max(v))
    })
}

/// The value under which `part` of the `sorted` values lies, straight between the two nearest: the way of R's type 7
/// and of spreadsheets.
pub(crate) fn quantile(sorted: &[f64], part: f64) -> f64 {
    let at = part * (sorted.len() - 1) as f64;
    let row = at.floor() as usize;
    let next = sorted[(row + 1).min(sorted.len() - 1)];
    sorted[row] + (next - sorted[row]) * (at - row as f64)
}

/// The mean and the standard deviation of `values`; no deviation for fewer than two.
pub(crate) fn mean_and_deviation(values: &[f64]) -> (f64, Option<f64>) {
    let n = values.len() as f64;
    let rough = values.iter().sum::<f64>() / n;
    // a second pass takes away what rounding left
    let mean = rough + values.iter().map(|v| v - rough).sum::<f64>() / n;
    let squares: f64 = values.iter().map(|v| (v - mean) * (v - mean)).sum();
    (
        mean,
        (values.len() > 1).then(|| (squares / (n - 1.0)).sqrt()),
    )
}

impl GroupRead {
    fn new(name: &str, values: &[f64], sorted: &[f64]) -> Self {
        let count = sorted.len();
        let mut out = Self {
            name: name.to_owned(),
            count,
            missing: values.len() - count,
            mean: None,
            deviation: None,
            five: (count >= BOX_MIN).then(|| Five::new(sorted)),
        };
        if count > 0 {
            let (mean, deviation) = mean_and_deviation(sorted);
            out.deviation = deviation;
            out.mean = Some(Value {
                value: mean,
                error: deviation.map(|s| s / (count as f64).sqrt()),
            });
        }
        out
    }
}

impl Five {
    fn new(sorted: &[f64]) -> Self {
        let [quarter, median, three_quarters] = [0.25, 0.5, 0.75].map(|p| quantile(sorted, p));
        let reach = WHISKER * (three_quarters - quarter);
        let from = sorted.partition_point(|v| *v < quarter - reach);
        let to = sorted.partition_point(|v| *v <= three_quarters + reach);
        Self {
            // a whisker never ends inside of the box
            low: sorted[from].min(quarter),
            quarter,
            median,
            three_quarters,
            high: sorted[to - 1].max(three_quarters),
            outside: from + sorted.len() - to,
        }
    }
}

impl GroupsRead {
    /// What was read, a line each.
    pub fn notes(&self) -> Vec<String> {
        let of = |g: &GroupRead| {
            let mut parts = Vec::new();
            if let Some(five) = &g.five {
                parts.push(format!(
                    "median {}",
                    self.unit
                        .text(beside_error(five.median, g.mean.and_then(|m| m.error)))
                ));
            }
            if let Some(mean) = &g.mean {
                parts.push(format!("mean {}", mean.text(&self.unit)));
            }
            if let Some(s) = g.deviation {
                parts.push(format!(
                    "standard deviation {}",
                    self.unit.text(super::stats::rough(s))
                ));
            }
            if let Some(five) = g.five.filter(|five| five.outside > 0) {
                parts.push(format!("{} past the whiskers", five.outside));
            }
            if g.missing > 0 {
                parts.push(format!("{} missing", g.missing));
            }
            format!("{}: {}", g.name, parts.join(", "))
        };
        let mut out: Vec<String> = self.groups.iter().map(of).collect();
        if self.groups.iter().any(|g| g.five.is_some()) {
            out.push(
                "A box holds the middle half of the values, its line is the median. Whiskers reach to the last value \
                 within 1.5 heights of the box."
                    .into(),
            );
        }
        out
    }
}

impl GroupRead {
    /// How far the mean may be off to each side in 95 % of all cases, by Student's t.
    pub fn mean_within(&self) -> Option<f64> {
        let error = self.mean?.error?;
        Some(error * coverage(Some(self.count - 1)))
    }
}

/// The finite values of `quantity`, sorted; refused where there are none.
pub(crate) fn sorted_values(quantity: &Quantity) -> Result<Vec<f64>, InputError> {
    check_values("value", &quantity.values, |_| true)?;
    let sorted = sort(&quantity.values);
    if sorted.is_empty() {
        return Err(InputError::Empty { what: "values" });
    }
    Ok(sorted)
}
