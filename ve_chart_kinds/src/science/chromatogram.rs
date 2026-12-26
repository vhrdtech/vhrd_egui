//! A chromatogram: peaks with their time, area and baseline, and how well neighbours are apart.

use std::fmt;
use std::ops::Range;

use libm::log;
use ve_chart::{
    Axis, Band, Chart, Column, Dash, Layer, Look, Mark, Name, Pane, Role, Rule, Series, Unit, Xy,
};

use super::input::{InputError, Quantity, check_curve, check_values, is_positive};
use super::peaks::{Peak, falls_to, find, noise};
use super::stats::rough;
use crate::value::Value;

/// A peak stands out by this many times the noise, or more.
const OVER_NOISE: f64 = 10.0;
/// The signal is back at the baseline under this many times the noise over the lowest line below the curve, which runs
/// along the lower edge of the noise.
const BACK_NOISE: f64 = 5.0;
/// The part of a peak's height that counts as back at the baseline.
const BACK_PART: f64 = 0.002;
/// How much further out than that the baseline is taken, in distances from the top.
const FURTHER: f64 = 1.5;
/// How much further the run has to go on at least: a run that ends on a slope looks as if it came back there.
const GOES_ON: f64 = 1.25;
/// Over how much of that distance it is averaged.
const AVERAGED: f64 = 0.3;

/// A chromatogram to draw.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Chromatogram {
    /// The times in minutes, from the injection, rising.
    // spirit-level: allow(C0033) minutes, in the plain numbers of a chart's columns
    pub minutes: Vec<f64>,
    /// The signal of the detector.
    pub signal: Quantity,
    /// When something comes out that the column does not hold back, in minutes.
    pub void: Option<f64>,
    /// Names of substances and when each is expected, in minutes.
    pub substances: Vec<(String, f64)>,
    /// How far a peak has to stand out, in the unit of the signal; `None` for ten times the noise and 1 % of the
    /// highest.
    pub least: Option<f64>,
}

/// What was read from a chromatogram.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChromatogramRead {
    /// Its peaks, first to last.
    pub peaks: Vec<PeakRead>,
    /// The standard deviation of the noise from point to point.
    pub noise: f64,
    /// Substances that no peak lies at.
    pub absent: Vec<String>,
    /// The unit of the signal.
    pub unit: Unit,
}

/// A peak of a chromatogram.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PeakRead {
    /// The substance expected there.
    pub name: Option<String>,
    /// When its top comes, in minutes.
    pub time: f64,
    /// Its height over the baseline.
    pub height: f64,
    /// Its area over the baseline in minutes times the unit of the signal, with the error that the noise makes; or why
    /// there is none.
    pub area: Result<Value, NoArea>,
    /// Its part of the area of all peaks, from 0 to 1.
    pub part: Option<f64>,
    /// Whether it runs into a neighbour, so that the area is cut at the valley between them.
    pub is_cut: bool,
    /// Its width at half height, in minutes; `None` where the valley beside it lies higher.
    pub width: Option<f64>,
    /// The number of theoretical plates, from the width at half height.
    pub plates: Option<f64>,
    /// How much longer than half its width it runs out, at 5 % of its height: 1 for a symmetric peak.
    pub tailing: Option<f64>,
    /// How long it was held back, in void times; needs the void time.
    pub retention: Option<f64>,
    /// Its resolution from the peak before, from the widths at half height. 1.5 is apart down to the baseline.
    pub resolution: Option<f64>,
}

/// Why a peak has no area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoArea {
    /// The run begins or ends before the signal is back at the baseline.
    CutOff,
}

impl fmt::Display for NoArea {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CutOff => write!(f, "no area, the run cuts it off"),
        }
    }
}

impl std::error::Error for NoArea {}

/// Peaks that share a straight baseline.
struct Cluster {
    /// Which peaks.
    peaks: Range<usize>,
    /// The baseline from its left to its right end; `None` where the run cuts it off.
    base: Option<[Anchor; 2]>,
    /// The first and the last row, and the valleys between the peaks.
    cuts: Vec<usize>,
}

/// An end of a baseline: the mean of some points.
#[derive(Clone, Copy)]
struct Anchor {
    row: usize,
    at: [f64; 2],
    count: usize,
}

struct Curve {
    x: Vec<f64>,
    y: Vec<f64>,
    noise: f64,
    /// The signal over the lowest line below it.
    above: Vec<f64>,
}

impl Curve {
    fn new([x, y]: [Vec<f64>; 2]) -> Self {
        let under = lowest_line(&x, &y);
        let above = y.iter().zip(under).map(|(y, u)| y - u).collect();
        Self {
            noise: noise(&y),
            above,
            x,
            y,
        }
    }

    /// The first row at which the signal is back at the baseline, from `row` to `end`.
    fn back(&self, row: usize, end: usize, height: f64) -> Option<usize> {
        let level = BACK_NOISE * self.noise + BACK_PART * height;
        let is_back = |r: &usize| self.above[*r] <= level;
        if end < row {
            (end..row).rev().find(is_back)
        } else {
            (row + 1..=end).find(is_back)
        }
    }

    /// The baseline outside of a peak whose top is at `row` and which is over at `back`, at most to `end`.
    fn anchor(&self, row: usize, back: usize, end: usize) -> Anchor {
        let far = row.abs_diff(back) as f64;
        let steps = |part: f64| (far * part).round() as usize;
        let limit = row.abs_diff(end);
        let from = steps(FURTHER).min(limit);
        let to = steps(FURTHER + AVERAGED).max(from).min(limit);
        let rows = (from..=to).map(|k| if end < row { row - k } else { row + k });
        let count = to - from + 1;
        let mut at = [0.0; 2];
        for r in rows {
            at[0] += self.x[r] / count as f64;
            at[1] += self.y[r] / count as f64;
        }
        Anchor {
            row: if end < row { row - from } else { row + from },
            at,
            count,
        }
    }

    /// The peaks that belong together: between two of them the signal does not come back to the baseline.
    fn clusters(&self, peaks: &[Peak]) -> Vec<Cluster> {
        let last = self.y.len() - 1;
        let valley = |n: usize| {
            let (from, to) = (peaks[n].row, peaks[n + 1].row);
            let lowest = (from..=to).min_by(|a, b| self.y[*a].total_cmp(&self.y[*b]));
            lowest.unwrap_or(from)
        };
        let valleys: Vec<usize> = (0..peaks.len().saturating_sub(1)).map(valley).collect();
        let end = |n: usize, is_left: bool| match (is_left, n) {
            (true, 0) => 0,
            (true, n) => valleys[n - 1],
            (false, n) => valleys.get(n).copied().unwrap_or(last),
        };
        let back =
            |n: usize, is_left: bool| self.back(peaks[n].row, end(n, is_left), peaks[n].prominence);
        let anchor = |n: usize, is_left: bool| {
            let (row, back, end) = (peaks[n].row, back(n, is_left)?, end(n, is_left));
            let is_run = end == if is_left { 0 } else { last };
            let goes_on = row.abs_diff(end) as f64 >= GOES_ON * row.abs_diff(back) as f64;
            (!is_run || goes_on).then(|| self.anchor(row, back, end))
        };
        let mut out: Vec<Cluster> = Vec::new();
        let mut from = 0;
        for n in 0..peaks.len() {
            let is_apart =
                back(n, false).is_some() && (n + 1 == peaks.len() || back(n + 1, true).is_some());
            if !is_apart && n + 1 < peaks.len() {
                continue;
            }
            let base = anchor(from, true).zip(anchor(n, false));
            let base = base.map(|(a, b)| [a, b]);
            let ends = base.map_or([end(from, true), end(n, false)], |b| b.map(|a| a.row));
            let mut cuts = vec![ends[0]];
            cuts.extend(&valleys[from..n]);
            cuts.push(ends[1]);
            out.push(Cluster {
                peaks: from..n + 1,
                base,
                cuts,
            });
            from = n + 1;
        }
        out
    }

    /// The area between the rows and a line, in minutes times the unit.
    fn area(&self, rows: [usize; 2], base: impl Fn(f64) -> f64) -> f64 {
        let over = |r: usize| self.y[r] - base(self.x[r]);
        (rows[0]..rows[1])
            .map(|r| 0.5 * (over(r) + over(r + 1)) * (self.x[r + 1] - self.x[r]))
            .sum()
    }

    /// What the noise makes of an area between the rows.
    fn area_error(&self, rows: [usize; 2], base: &[Anchor; 2]) -> f64 {
        let own: f64 = (rows[0]..rows[1])
            .map(|r| (self.x[r + 1] - self.x[r]) * (self.x[r + 1] - self.x[r]))
            .sum();
        let wide = self.x[rows[1]] - self.x[rows[0]];
        let ends: f64 = base.iter().map(|a| 0.25 / a.count as f64).sum();
        self.noise * (own + wide * wide * ends).sqrt()
    }
}

/// The highest line without a hollow below the points, at each of them.
fn lowest_line(x: &[f64], y: &[f64]) -> Vec<f64> {
    let mut corners: Vec<usize> = Vec::new();
    for r in 0..x.len() {
        let is_over =
            |a: usize, b: usize| (y[b] - y[a]) * (x[r] - x[a]) >= (y[r] - y[a]) * (x[b] - x[a]);
        while let [.., a, b] = corners[..]
            && is_over(a, b)
        {
            corners.pop();
        }
        corners.push(r);
    }
    let mut out = Vec::with_capacity(x.len());
    out.push(y[0]);
    for w in corners.windows(2) {
        let [a, b] = [w[0], w[1]];
        out.extend((a + 1..=b).map(|r| y[a] + (y[b] - y[a]) * (x[r] - x[a]) / (x[b] - x[a])));
    }
    out
}

/// The line through two points.
fn line([a, b]: [[f64; 2]; 2]) -> impl Fn(f64) -> f64 {
    let slope = if b[0] > a[0] {
        (b[1] - a[1]) / (b[0] - a[0])
    } else {
        0.0
    };
    move |x| a[1] + slope * (x - a[0])
}

impl Chromatogram {
    /// The `signal` at `minutes` after the injection.
    pub fn new(minutes: impl Into<Vec<f64>>, signal: Quantity) -> Self {
        Self {
            minutes: minutes.into(),
            signal,
            void: None,
            substances: Vec::new(),
            least: None,
        }
    }

    /// With the time of something that the column does not hold back, in minutes.
    #[must_use]
    // spirit-level: allow(C0033) minutes, in the plain numbers of a chart's columns
    pub fn void(mut self, minutes: f64) -> Self {
        self.void = Some(minutes);
        self
    }

    /// With the substance `name` expected at `minutes`.
    #[must_use]
    // spirit-level: allow(C0033) minutes, in the plain numbers of a chart's columns
    pub fn substance(mut self, name: impl Into<String>, minutes: f64) -> Self {
        self.substances.push((name.into(), minutes));
        self
    }

    /// With only the peaks that stand out by `least`, in the unit of the signal.
    #[must_use]
    pub fn least(mut self, least: f64) -> Self {
        self.least = Some(least);
        self
    }

    fn check(&self) -> Result<Curve, InputError> {
        let curve = check_curve(["time", "signal"], &self.minutes, &self.signal.values)?;
        if self.minutes.len() > 1 && self.minutes[1] < self.minutes[0] {
            return Err(InputError::Order {
                what: "time",
                at: 1,
            });
        }
        let given = self.void.into_iter().chain(self.least);
        for v in given {
            check_values("void time or least height", &[v], is_positive)?;
        }
        for (_, at) in &self.substances {
            check_values("time of substance", &[*at], is_positive)?;
        }
        Ok(Curve::new(curve))
    }

    /// One peak of a cluster.
    fn peak(&self, curve: &Curve, peak: &Peak, cluster: &Cluster, rows: [usize; 2]) -> PeakRead {
        let mut out = PeakRead {
            name: None,
            time: peak.at,
            height: peak.prominence,
            area: Err(NoArea::CutOff),
            part: None,
            is_cut: cluster.peaks.len() > 1,
            width: None,
            plates: None,
            tailing: None,
            retention: self
                .void
                .map(|void| (peak.at - void) / void)
                .filter(|k| *k >= 0.0),
            resolution: None,
        };
        let Some(base) = &cluster.base else {
            return out;
        };
        let under = line(base.map(|a| a.at));
        out.height = peak.height - under(peak.at);
        let area = curve.area(rows, &under);
        out.area = Ok(Value::new(area, curve.area_error(rows, base)));
        let over = |r: usize| curve.y[r] - under(curve.x[r]);
        let sides = |part: f64| {
            let to = |end: usize| falls_to(&curve.x, over, [peak.row, end], part * out.height);
            to(rows[0]).zip(to(rows[1]))
        };
        out.width = sides(0.5).map(|(a, b)| b - a).filter(|w| *w > 0.0);
        out.plates = out
            .width
            .map(|w| 8.0 * log(2.0) * (peak.at / w) * (peak.at / w));
        // 5 % of a small peak drowns in noise
        let is_clear = 0.05 * out.height > 3.0 * curve.noise;
        out.tailing = sides(0.05)
            .filter(|_| is_clear)
            .map(|(a, b)| (b - a) / (2.0 * (peak.at - a)));
        out
    }

    fn read(&self, curve: &Curve) -> (ChromatogramRead, Vec<Cluster>) {
        let (low, high) = super::groups::ends(curve.above.iter().copied());
        let least = (OVER_NOISE * curve.noise).max(0.01 * (high - low));
        let found = find(&curve.x, &curve.y, self.least.unwrap_or(least));
        let clusters = if found.is_empty() {
            Vec::new()
        } else {
            curve.clusters(&found)
        };
        let mut peaks = Vec::new();
        for cluster in &clusters {
            for (n, cuts) in cluster.peaks.clone().zip(cluster.cuts.windows(2)) {
                peaks.push(self.peak(curve, &found[n], cluster, [cuts[0], cuts[1]]));
            }
        }
        let all: f64 = peaks
            .iter()
            .filter_map(|p| p.area.ok())
            .map(|a| a.value)
            .sum();
        // parts of a whole only where the whole is known
        if peaks.iter().all(|p| p.area.is_ok()) && all > 0.0 {
            for peak in &mut peaks {
                peak.part = peak.area.ok().map(|a| a.value / all);
            }
        }
        for n in 1..peaks.len() {
            let [a, b] = [&peaks[n - 1], &peaks[n]];
            let widths = a.width.zip(b.width).map(|(a, b)| a + b);
            let factor = (8.0 * log(2.0)).sqrt() / 2.0;
            peaks[n].resolution = widths.map(|w| factor * (b.time - a.time) / w);
        }
        let absent = self.name(&mut peaks);
        let read = ChromatogramRead {
            peaks,
            noise: curve.noise,
            absent,
            unit: self.signal.unit.clone(),
        };
        (read, clusters)
    }

    /// Names each peak after the nearest substance within its width. The names without a peak come back.
    fn name(&self, peaks: &mut [PeakRead]) -> Vec<String> {
        let mut absent = Vec::new();
        for (name, at) in &self.substances {
            let off = |p: &PeakRead| (p.time - at).abs();
            let nearest = peaks
                .iter_mut()
                .filter(|p| p.name.is_none())
                .min_by(|a, b| off(a).total_cmp(&off(b)));
            match nearest {
                // without a width, 2 % of the time is as near as a run repeats itself
                Some(p) if off(p) <= p.width.unwrap_or(0.02 * at) => p.name = Some(name.clone()),
                _ => absent.push(name.clone()),
            }
        }
        absent
    }

    /// The chart and what was read from it.
    ///
    /// Each area is filled down to its baseline, a straight line between the signal before and after the peak. Peaks that
    /// run into each other share one baseline, and their areas are cut at the valley between them.
    pub fn draw(&self) -> Result<(Chart, ChromatogramRead), InputError> {
        let curve = self.check()?;
        let (read, clusters) = self.read(&curve);
        let mut layers = Vec::new();
        for cluster in &clusters {
            let Some(base) = &cluster.base else { continue };
            layers.extend(filled(&curve, cluster, base)?);
        }
        let line = Mark::Line(Series::new(curve.x, curve.y.clone())?);
        layers.push(Layer::new(
            "signal",
            line,
            Look::series(0).width(1.25).unnamed(),
        ));
        if let Some(void) = self.void {
            let look = Look::role(Role::Outline).dash(Dash::Dotted).width(1.0);
            layers.push(Layer::new("void time", Mark::Rule(Rule::X(void)), look));
        }
        let rows = clusters.iter().flat_map(|c| {
            let base = c.base.map(|b| line_of(&b));
            c.peaks.clone().map(move |n| (n, base))
        });
        let (mut named, mut warned) = (Vec::new(), Vec::new());
        for (n, base) in rows {
            let peak = &read.peaks[n];
            let under = base.map_or(0.0, |b| b[0] + b[1] * peak.time);
            let top = if base.is_some() {
                under + peak.height
            } else {
                let at = |v: &&f64| (**v - peak.time).abs();
                let row = self
                    .minutes
                    .iter()
                    .enumerate()
                    .min_by(|a, b| at(&a.1).total_cmp(&at(&b.1)));
                row.map_or(0.0, |(row, _)| curve.y[row])
            };
            let list = if peak.area.is_ok() {
                &mut named
            } else {
                &mut warned
            };
            list.push(Name::new([peak.time, top], peak.text()));
        }
        for (list, role) in [(named, Role::Outline), (warned, Role::Warning)] {
            if !list.is_empty() {
                layers.push(Layer::new("", Mark::Names(list), Look::role(role)));
            }
        }
        let plane = Xy::new(Axis::new("Time", "min"), self.signal.axis());
        let chart = Chart::new([Pane::new(plane, layers)]).notes(read.notes());
        Ok((chart, read))
    }
}

/// The value at 0 and the slope of a baseline.
fn line_of(base: &[Anchor; 2]) -> [f64; 2] {
    let at = line(base.map(|a| a.at));
    let start = at(0.0);
    [start, at(1.0) - start]
}

/// The areas of a cluster and their baseline.
fn filled(curve: &Curve, cluster: &Cluster, base: &[Anchor; 2]) -> Result<Vec<Layer>, InputError> {
    let under = line(base.map(|a| a.at));
    let mut out = Vec::new();
    for cuts in cluster.cuts.windows(2) {
        let rows = cuts[0]..cuts[1] + 1;
        let x = curve.x[rows.clone()].to_vec();
        let low: Vec<f64> = x.iter().map(|x| under(*x)).collect();
        let high: Vec<f64> = curve.y[rows].to_vec();
        let band = Mark::Band(Band::new(x, low, high)?);
        out.push(Layer::new("area", band, Look::series(1).unnamed()));
    }
    let look = Look::role(Role::Outline).width(1.0).unnamed();
    for valley in &cluster.cuts[1..cluster.cuts.len() - 1] {
        let x = curve.x[*valley];
        let line = Series::new(vec![x; 2], vec![under(x), curve.y[*valley]])?;
        out.push(Layer::new("cut", Mark::Line(line), look));
    }
    let ends = [cluster.cuts[0], cluster.cuts[cluster.cuts.len() - 1]].map(|r| curve.x[r]);
    let y: Column = ends.iter().map(|x| under(*x)).collect();
    let line = Mark::Line(Series::new(ends.iter().copied().collect::<Column>(), y)?);
    out.push(Layer::new("baseline", line, look));
    Ok(out)
}

impl PeakRead {
    /// What stands at the peak.
    fn text(&self) -> String {
        let time = format!("{:.2}", self.time);
        let head = self
            .name
            .as_ref()
            .map_or_else(|| time.clone(), |name| format!("{name} {time}"));
        match (&self.area, self.part) {
            (Err(why), _) => format!("{head}: {why}"),
            (Ok(_), Some(part)) => format!("{head}, {:.1} %", 100.0 * part),
            (Ok(_), None) => head,
        }
    }
}

impl ChromatogramRead {
    /// What was read, a line each.
    pub fn notes(&self) -> Vec<String> {
        let unit = match self.unit.symbol() {
            "" => Unit::new("min"),
            symbol => Unit::new(format!("{symbol}·min")),
        };
        let of = |p: &PeakRead| {
            let mut parts = vec![match &p.area {
                Ok(area) => format!("area {}", area.text(&unit)),
                Err(why) => why.to_string(),
            }];
            if p.is_cut {
                parts.push("cut at the valley".into());
            }
            if let Some(n) = p.plates {
                parts.push(format!("{} plates", Unit::none().text(rough(n))));
            }
            if let Some(t) = p.tailing {
                parts.push(format!("tailing {t:.2}"));
            }
            if let Some(k) = p.retention {
                parts.push(format!("retention factor {k:.2}"));
            }
            if let Some(r) = p.resolution {
                parts.push(format!("resolution from the one before {r:.2}"));
            }
            let name = p.name.as_ref().map(|n| format!("{n} ")).unwrap_or_default();
            format!("{name}{:.3} min: {}", p.time, parts.join(", "))
        };
        let mut out: Vec<String> = self.peaks.iter().map(of).collect();
        if self.peaks.is_empty() {
            out.push("no peak stands out from the noise".into());
        }
        if !self.absent.is_empty() {
            out.push(format!("no peak for {}", self.absent.join(", ")));
        }
        out
    }
}
