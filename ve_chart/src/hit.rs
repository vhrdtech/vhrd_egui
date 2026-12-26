//! What is under the pointer, what a layer reads at an x, and a chart told in words.

use std::fmt::Write as _;
use std::ops::Range;

use crate::chart::{Chart, Circle, Grow, Layer, Mark, Rule, Side};
use crate::data::{Band, Bins, Cells, Contours, Gap, GapWhy, Levels, Order, RADIX, Series};
use crate::draw::cell_of;
use crate::draw::sweep::Sweep;
use crate::layout::{ACROSS, RIGHT, UP, axis_of};
use crate::math::hypot;
use crate::place::Place;
use crate::scale::Placed;
use crate::scene::Scene;
use crate::unit::Unit;

/// A mark under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// Its pane.
    pub pane: usize,
    /// Its layer.
    pub layer: usize,
    /// Its row: the point of a series, the bin, the cell counted row by row from the lowest y, the name. `None` for a
    /// mark without rows.
    pub row: Option<usize>,
    /// Its values on the axes of the layer. A bar has the middle of its bin.
    pub values: [f64; 2],
    /// Where it is on screen.
    pub at: [f32; 2],
    /// How far from the pointer that is, in points; 0 within an area.
    pub distance: f32,
}

/// What a layer has at an x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reading {
    /// The point nearest to it.
    Point {
        /// Its row.
        row: usize,
        /// Its values.
        values: [f64; 2],
    },
    /// Nothing, for this reason.
    Gap(GapWhy),
}

/// The mark at `px`, or the nearest within `reach` points of it. Points and lines come before the areas under them, and
/// upper layers before lower ones.
pub fn hit(chart: &Chart, scene: &Scene, px: [f32; 2], reach: f32) -> Option<Hit> {
    let pane = scene
        .panes()
        .iter()
        .position(|p| p.rect.grown(reach).holds(px))?;
    let layers = &chart.panes.get(pane)?.layers;
    let mut best: Option<Hit> = None;
    for (layer, l) in layers.iter().enumerate().rev() {
        // an area under the pointer gives way to a line close by
        let most = best
            .filter(|b| !b.is_area(layers))
            .map_or(reach, |b| b.distance);
        let probe = Probe {
            place: scene.panes()[pane].place,
            side: l.side,
            lift: l.lift,
            px: px.map(f64::from),
        };
        let Some(found) = probe.nearest(&l.mark, f64::from(most)) else {
            continue;
        };
        let is_better = best.is_none_or(|b| match (b.is_area(layers), is_area(&l.mark)) {
            (true, false) => true,
            (true, true) | (false, true) => false,
            (false, false) => found.distance < f64::from(b.distance),
        });
        if is_better {
            best = Some(Hit {
                pane,
                layer,
                row: found.row,
                values: found.values,
                at: found.at.map(|v| v as f32),
                distance: found.distance as f32,
            });
        }
    }
    best
}

impl Hit {
    fn is_area(&self, layers: &[Layer]) -> bool {
        layers.get(self.layer).is_some_and(|l| is_area(&l.mark))
    }
}

fn is_area(mark: &Mark) -> bool {
    matches!(
        mark,
        Mark::Bars { .. } | Mark::Cells { .. } | Mark::Region { .. } | Mark::Band(_)
    )
}

/// What `layer` has at `x`; `None` past its ends, for marks without a value at each x, and where x is not sorted.
pub fn read(layer: &Layer, x: f64) -> Option<Reading> {
    let s = match &layer.mark {
        Mark::Line(s) | Mark::Points(s) | Mark::Sticks(s) | Mark::Area(s) => s,
        Mark::Band(band) => band.low(),
        Mark::Bars {
            bins,
            grow: Grow::Up,
        } => {
            let row = cell_of(bins.series().x(), x)?;
            let ([a, b], height) = bins.bin(row)?;
            let values = [a.midpoint(b), height];
            return Some(Reading::Point { row, values });
        }
        _ => return None,
    };
    let row = nearest_row(s, x)?;
    // between two points on both sides of a gap there is the gap, not the nearer one
    let next = if (s.point(row)[0] < x) == (s.levels().order() == Order::Rising) {
        row
    } else {
        row.checked_sub(1)?
    };
    let is_crossed =
        |g: &&Gap| g.rows.start <= next + 1 && g.rows.end > next && s.point(row)[0] != x;
    if let Some(gap) = s.gap_at(row).or_else(|| s.gaps().iter().find(is_crossed)) {
        return Some(Reading::Gap(gap.why));
    }
    let values = s.point(row);
    Some(if values[1].is_finite() {
        Reading::Point { row, values }
    } else {
        Reading::Gap(GapWhy::NotRecorded)
    })
}

/// The row whose x is nearest; `None` past the ends.
fn nearest_row(s: &Series, x: f64) -> Option<usize> {
    if s.levels().order() == Order::Free || s.is_empty() || !x.is_finite() {
        return None;
    }
    let is_rising = s.levels().order() == Order::Rising;
    let at = |row: usize| s.point(row)[0];
    let (mut lo, mut hi) = (0, s.len());
    while lo < hi {
        let middle = lo.midpoint(hi);
        if (at(middle) >= x) == is_rising && at(middle) != x {
            hi = middle;
        } else if at(middle) == x {
            return Some(middle);
        } else {
            lo = middle + 1;
        }
    }
    if lo == 0 || lo == s.len() {
        return None;
    }
    Some(if (at(lo) - x).abs() < (x - at(lo - 1)).abs() {
        lo
    } else {
        lo - 1
    })
}

/// A mark found.
#[derive(Clone, Copy)]
struct Found {
    row: Option<usize>,
    values: [f64; 2],
    at: [f64; 2],
    distance: f64,
}

/// The pointer in a pane.
struct Probe {
    place: Place,
    side: Side,
    lift: f64,
    px: [f64; 2],
}

impl Probe {
    fn at(&self, [x, y]: [f64; 2]) -> Option<[f64; 2]> {
        self.place.px(self.side, [x, y + self.lift])
    }

    fn away(&self, at: [f64; 2]) -> f64 {
        hypot(at[0] - self.px[0], at[1] - self.px[1])
    }

    fn values(&self) -> Option<[f64; 2]> {
        let [x, y] = self.place.value(self.side, self.px)?;
        Some([x, y - self.lift])
    }

    fn nearest(&self, mark: &Mark, reach: f64) -> Option<Found> {
        match mark {
            Mark::Line(s) | Mark::Area(s) | Mark::Outline(s) => self.series(s, reach, true),
            Mark::Points(s) => self.series(s, reach, false),
            Mark::Sticks(s) => self
                .series(s, reach, false)
                .or_else(|| self.stick(s, reach)),
            Mark::Band(band) => self.on_band(band),
            Mark::Bars { bins, grow } => self.on_bar(bins, *grow, reach),
            Mark::Region { x, y } => {
                let at = self.values()?;
                let is_in = |r: &Option<[f64; 2]>, v: f64| {
                    r.is_none_or(|[a, b]| a.min(b) <= v && v <= a.max(b))
                };
                (is_in(x, at[0]) && is_in(y, at[1])).then(|| self.within(None, at))
            }
            Mark::Rule(rule) => {
                let mut at = self.values()?;
                match rule {
                    Rule::X(v) => at[0] = *v,
                    Rule::Y(v) => at[1] = *v,
                }
                self.found(None, at, reach)
            }
            Mark::Cells { cells, .. } => self.on_cell(cells),
            Mark::Contours(contours) => self.on_contour(contours, reach),
            Mark::Circles(list) => self.on_circle(list, reach),
            Mark::Arrows(list) => self.on_arrow(list, reach),
            Mark::Names(list) => nearest_of(
                list.iter()
                    .enumerate()
                    .filter_map(|(row, n)| self.found(Some(row), n.at, reach)),
            ),
        }
    }

    fn on_band(&self, band: &Band) -> Option<Found> {
        let [x, y] = self.values()?;
        let row = nearest_row(band.low(), x)?;
        let is_in = band.low().point(row)[1] <= y && y <= band.high().point(row)[1];
        is_in.then(|| self.within(Some(row), [x, y]))
    }

    fn on_bar(&self, bins: &Bins, grow: Grow, reach: f64) -> Option<Found> {
        let [x, y] = self.values()?;
        let (along, height) = if grow == Grow::Up { (x, y) } else { (y, x) };
        let row = cell_of(bins.series().x(), along)?;
        let ([a, b], tall) = bins.bin(row)?;
        let is_in = tall != 0.0 && self.is_under(height, tall, grow, reach);
        let middle = a.midpoint(b);
        let values = if grow == Grow::Up {
            [middle, tall]
        } else {
            [tall, middle]
        };
        is_in.then(|| self.within(Some(row), values))
    }

    fn on_cell(&self, cells: &Cells) -> Option<Found> {
        let [x, y] = self.values()?;
        let [xs, ys] = cells.edges();
        let (column, row) = (cell_of(xs, x)?, cell_of(ys, y)?);
        let is_there = cells.value(column, row).is_finite();
        is_there.then(|| self.within(Some(row * cells.size()[0] + column), [x, y]))
    }

    fn on_contour(&self, contours: &Contours, reach: f64) -> Option<Found> {
        let lines = contours
            .list()
            .iter()
            .enumerate()
            .flat_map(|(row, c)| c.lines.iter().map(move |l| (row, l)));
        let found = lines.filter_map(|(row, l)| {
            let found = self.series(l, reach, true)?;
            Some(Found {
                row: Some(row),
                ..found
            })
        });
        nearest_of(found)
    }

    fn on_circle(&self, list: &[Circle], reach: f64) -> Option<Found> {
        let at = self.values()?;
        let found = list.iter().enumerate().filter_map(|(row, c)| {
            let d = [at[0] - c.center[0], at[1] - c.center[1]];
            let r = hypot(d[0], d[1]);
            let [a, b] = if r > 0.0 {
                d.map(|v| v / r * c.radius)
            } else {
                [c.radius, 0.0]
            };
            self.found(Some(row), [c.center[0] + a, c.center[1] + b], reach)
        });
        nearest_of(found)
    }

    fn on_arrow(&self, list: &[[[f64; 2]; 2]], reach: f64) -> Option<Found> {
        let found = list.iter().enumerate().filter_map(|(row, [a, b])| {
            let distance = self.to_line(self.at(*a)?, self.at(*b)?);
            let at = self.at(*b)?;
            (distance <= reach).then_some(Found {
                row: Some(row),
                values: *b,
                at,
                distance,
            })
        });
        nearest_of(found)
    }

    fn within(&self, row: Option<usize>, values: [f64; 2]) -> Found {
        Found {
            row,
            values,
            at: self.at(values).unwrap_or(self.px),
            distance: 0.0,
        }
    }

    fn found(&self, row: Option<usize>, values: [f64; 2], reach: f64) -> Option<Found> {
        let at = self.at(values)?;
        let distance = self.away(at);
        (distance <= reach).then_some(Found {
            row,
            values,
            at,
            distance,
        })
    }

    /// Whether the pointer is on a bar `tall` high, or close to one too low to point at.
    fn is_under(&self, height: f64, tall: f64, grow: Grow, reach: f64) -> bool {
        let Place::Xy { x, y, right } = &self.place else {
            return false;
        };
        if height.signum() == tall.signum() && height.abs() <= tall.abs() {
            return true;
        }
        let (axis, px): (&Placed, f64) = match (grow, self.side) {
            (Grow::Right, _) => (x, self.px[0]),
            (Grow::Up, Side::Left) => (y, self.px[1]),
            (Grow::Up, Side::Right) => match right {
                Some(right) => (right, self.px[1]),
                None => return false,
            },
        };
        let lift = if grow == Grow::Up { self.lift } else { 0.0 };
        axis.px(tall + lift)
            .is_some_and(|top| (top - px).abs() <= reach)
    }

    /// The stick that the pointer is beside.
    fn stick(&self, s: &Series, reach: f64) -> Option<Found> {
        let [x, y] = self.values()?;
        let row = nearest_row(s, x)?;
        let tip = s.point(row);
        let is_beside = y.signum() == tip[1].signum() && y.abs() <= tip[1].abs();
        let foot = self.at([tip[0], y])?;
        let distance = self.away(foot);
        (is_beside && distance <= reach).then(|| Found {
            row: Some(row),
            values: tip,
            at: self.at(tip).unwrap_or(foot),
            distance,
        })
    }

    fn to_line(&self, a: [f64; 2], b: [f64; 2]) -> f64 {
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = d[0] * d[0] + d[1] * d[1];
        if len == 0.0 {
            return self.away(a);
        }
        let t = ((self.px[0] - a[0]) * d[0] + (self.px[1] - a[1]) * d[1]) / len;
        let t = t.clamp(0.0, 1.0);
        self.away([a[0] + d[0] * t, a[1] + d[1] * t])
    }

    /// The nearest point of a series, or the nearer end of its nearest line. Boxes further than the best so far are
    /// left out with all they hold.
    fn series(&self, s: &Series, reach: f64, is_line: bool) -> Option<Found> {
        let mut best = Best {
            row: None,
            distance: reach,
            reads: 0,
        };
        let top = s.levels().depth() - 1;
        self.nodes(s, top, 0..s.levels().count(top), is_line, &mut best);
        let row = best.row?;
        let values = s.point(row);
        Some(Found {
            row: Some(row),
            values,
            at: self.at(values)?,
            distance: best.distance,
        })
    }

    /// Looks through neighbours of `level`, at most as many as a node holds, the nearest box first.
    fn nodes(&self, s: &Series, level: usize, nodes: Range<usize>, is_line: bool, best: &mut Best) {
        let mut away = [f64::INFINITY; RADIX];
        best.reads += nodes.len();
        for (away, at) in away.iter_mut().zip(nodes.clone()) {
            *away = self.to_box(s, level, at, is_line);
        }
        while let Some((i, least)) = away
            .iter()
            .copied()
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            && least <= best.distance
            && best.reads < READS_MAX
        {
            away[i] = f64::INFINITY;
            let at = nodes.start + i;
            if level > 0 {
                self.nodes(s, level - 1, s.levels().under(level, at), is_line, best);
            } else {
                self.rows(s, Levels::rows(level, at, s.len()), is_line, best);
            }
        }
    }

    /// How far the box of a node is at least; infinite for one without a point.
    fn to_box(&self, s: &Series, level: usize, at: usize, is_line: bool) -> f64 {
        let rows = Levels::rows(level, at, s.len());
        let [mut x, mut y] = s.levels().bounds(s.x(), level, at);
        if !(x.is_some() && y.is_some()) {
            return f64::INFINITY;
        }
        if is_line && rows.end < s.len() {
            // the line that leads on to the next node
            let [a, b] = s.point(rows.end);
            if a.is_finite() && b.is_finite() {
                (x.lo, x.hi) = (x.lo.min(a), x.hi.max(a));
                (y.lo, y.hi) = (y.lo.min(b), y.hi.max(b));
            }
        }
        let hull = self.place.hull(
            self.side,
            [x.lo, y.lo + self.lift],
            [x.hi, y.hi + self.lift],
        );
        hull.map_or(0.0, |[lo, hi]| {
            let d = [0, 1].map(|i| (lo[i] - self.px[i]).max(self.px[i] - hi[i]).max(0.0));
            hypot(d[0], d[1])
        })
    }

    fn rows(&self, s: &Series, rows: Range<usize>, is_line: bool, best: &mut Best) {
        best.reads += rows.len();
        for row in rows {
            let is_drawn = |row: usize| {
                s.gap_at(row)
                    .is_none_or(|g| !is_line && g.why != GapWhy::NotRecorded)
            };
            let Some(a) = self.at(s.point(row)).filter(|_| is_drawn(row)) else {
                continue;
            };
            best.offer(row, self.away(a));
            let is_joined = is_line
                && row + 1 < s.len()
                && is_drawn(row + 1)
                && s.runs(row..row + 2).any(|r| r.len() == 2);
            if !is_joined {
                continue;
            }
            if let Some(b) = self.at(s.point(row + 1)) {
                let nearer = if self.away(a) <= self.away(b) {
                    row
                } else {
                    row + 1
                };
                best.offer(nearer, self.to_line(a, b));
            }
        }
    }
}

/// The most nodes and rows that a search of an unsorted series reads. Where lines lie over each other all over the pane
/// it ends with one that is near, not the nearest.
const READS_MAX: usize = 4_000;

struct Best {
    row: Option<usize>,
    distance: f64,
    /// How much was read.
    reads: usize,
}

impl Best {
    fn offer(&mut self, row: usize, distance: f64) {
        if distance < self.distance || (self.row.is_none() && distance <= self.distance) {
            *self = Self {
                row: Some(row),
                distance,
                reads: self.reads,
            };
        }
    }
}

fn nearest_of(found: impl Iterator<Item = Found>) -> Option<Found> {
    found.min_by(|a, b| a.distance.total_cmp(&b.distance))
}

/// The rows of a layer between two x: what a box drawn over a chart chooses. Empty for marks without rows by x.
pub fn rows_between(layer: &Layer, x: [f64; 2]) -> Range<usize> {
    let s = match &layer.mark {
        Mark::Line(s) | Mark::Points(s) | Mark::Sticks(s) | Mark::Area(s) => s,
        Mark::Band(band) => band.low(),
        Mark::Bars { bins, .. } => bins.series(),
        _ => return 0..0,
    };
    let (lo, hi) = (x[0].min(x[1]), x[0].max(x[1]));
    // on an axis of its own, a pixel long: only the ends are asked for
    let rows = crate::Span::new(lo, hi)
        .and_then(|span| Placed::new(crate::Scale::Linear, span, [0.0, 1.0]))
        .and_then(|axis| Sweep::new(s, axis, [0.0, 1.0], 1.0))
        .map_or(0..0, |sweep| sweep.rows());
    match &layer.mark {
        // a bin counts from its lower edge, and with the one that the box starts in
        Mark::Bars { bins, .. } => {
            let first = cell_of(bins.series().x(), lo).unwrap_or(rows.start);
            first.min(bins.len())..rows.end.min(bins.len())
        }
        _ => rows,
    }
}

/// A chart in words, a line for each layer: what it is, how much of it there is, what it reaches, where it has gaps.
/// For a reader who cannot see it, a person or a program.
pub fn describe(chart: &Chart) -> String {
    let mut out = String::new();
    for (at, pane) in chart.panes.iter().enumerate() {
        let units = [ACROSS, UP, RIGHT].map(|i| axis_of(chart, at, i));
        let title = |i: usize| units[i].map_or("", |a| a.title.as_str());
        // Writing into a `String` cannot fail.
        let _ = writeln!(out, "pane {}: {} over {}", at + 1, title(UP), title(ACROSS));
        for layer in &pane.layers {
            let up = if layer.side == Side::Right {
                units[RIGHT]
            } else {
                units[UP]
            };
            let none = Unit::none();
            let units = [units[ACROSS], up].map(|a| a.map_or(&none, |a| &a.unit));
            describe_layer(&mut out, layer, units);
        }
    }
    out
}

fn describe_layer(out: &mut String, layer: &Layer, [x, y]: [&Unit; 2]) {
    let (kind, series) = match &layer.mark {
        Mark::Line(s) => ("line", Some(s)),
        Mark::Points(s) => ("points", Some(s)),
        Mark::Bars { bins, .. } => ("bars", Some(bins.series())),
        Mark::Sticks(s) => ("sticks", Some(s)),
        Mark::Area(s) => ("area", Some(s)),
        Mark::Band(band) => ("band", Some(band.low())),
        Mark::Region { .. } => ("region", None),
        Mark::Rule(_) => ("rule", None),
        Mark::Cells { .. } => ("cells", None),
        Mark::Contours(_) => ("contours", None),
        Mark::Circles(_) => ("circles", None),
        Mark::Outline(s) => ("outline", Some(s)),
        Mark::Arrows(_) => ("arrows", None),
        Mark::Names(_) => ("names", None),
    };
    let _ = write!(out, "  {}: {kind}", layer.name);
    let rows = layer.mark.rows();
    if rows > 0 {
        let _ = write!(out, ", {rows} rows");
    }
    let is_right = matches!(
        &layer.mark,
        Mark::Bars {
            grow: Grow::Right,
            ..
        }
    );
    let units = if is_right { [y, x] } else { [x, y] };
    if let Some(s) = series {
        describe_series(out, s, units);
    }
    describe_values(out, &layer.mark, [x, y]);
    out.push('\n');
}

/// What a series reaches and its gaps.
fn describe_series(out: &mut String, s: &Series, units: [&Unit; 2]) {
    for (extent, (unit, name)) in s.extent().iter().zip(units.into_iter().zip(["x", "y"])) {
        if extent.lo <= extent.hi {
            let _ = write!(
                out,
                ", {name} {} to {}",
                unit.text(extent.lo),
                unit.text(extent.hi)
            );
        }
    }
    for why in [GapWhy::NotRecorded, GapWhy::NotTrusted, GapWhy::LeftOut] {
        let count = s.gaps().iter().filter(|g| g.why == why).count();
        let name = match why {
            GapWhy::NotRecorded => "not recorded",
            GapWhy::NotTrusted => "not trusted",
            GapWhy::LeftOut => "left out",
        };
        if count > 0 {
            let _ = write!(out, ", {count} {name}");
        }
    }
}

/// The values of marks that have few.
fn describe_values(out: &mut String, mark: &Mark, [x, y]: [&Unit; 2]) {
    match mark {
        Mark::Rule(Rule::X(v)) => out.push_str(&format!(", x {}", x.text(*v))),
        Mark::Rule(Rule::Y(v)) => out.push_str(&format!(", y {}", y.text(*v))),
        Mark::Cells { cells, .. } => {
            let (heat, _) = cells.heat();
            let extent = cells.extent();
            if extent.lo <= extent.hi {
                let _ = write!(
                    out,
                    ", {} to {}",
                    heat.unit.text(extent.lo),
                    heat.unit.text(extent.hi)
                );
            }
        }
        Mark::Names(names) => {
            for name in names {
                let _ = write!(
                    out,
                    ", {} at {} and {}",
                    name.text,
                    x.text(name.at[0]),
                    y.text(name.at[1])
                );
            }
        }
        _ => {}
    }
}
