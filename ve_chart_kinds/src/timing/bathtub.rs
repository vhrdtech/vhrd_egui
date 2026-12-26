//! The bathtub: the share of wrong bits over the moment at which they are sampled.

use ve_chart::{
    Axis, Chart, Column, Dash, Layer, Look, Mark, Pane, Role, Rule, Scale, Series, Span, Unit, Xy,
};

use super::said::said;
use super::stats::{BLOCKS, above, blocks, is_poor, mean_of};
use super::{EdgeReading, Quantity, TimingError};
use crate::Value;

/// The fewest edges whose ends can be fitted.
const EDGES_MIN: usize = 1000;
/// The share of the edges at each end that is fitted, and the most of them: with more edges the fit lies further out,
/// where only random jitter is left.
const TAIL: f64 = 0.05;
const TAIL_MAX: usize = 2000;
/// The bins of an end, and the fewest that a fit takes.
const BINS_MAX: usize = 24;
const BINS_MIN: usize = 4;
/// The points of a fitted line.
const POINTS: usize = 120;

/// How far edges are from their places, to be turned into the share of wrong bits.
///
/// Beyond the counted part the ends are fitted as two equal normal distributions of one width (the dual-Dirac model):
/// their width is the random jitter, their distance the bounded one. The fit takes only the outermost edges.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Bathtub {
    /// How much later than its place each edge comes, in seconds, in the order of time.
    pub late: Vec<f64>,
    /// The time of a bit, in seconds.
    pub period: f64, // spirit-level: allow(C0033) seconds, in the plain numbers of a chart's columns
    /// How often a bit ends with an edge: 1 for a clock, about 0.5 for data. Without an edge no bit is wrong.
    pub edges_a_bit: f64,
    /// The share of wrong bits that the margin is asked for.
    pub target: f64,
}

impl Bathtub {
    /// Edges `late` by so many seconds, for bits of `period` seconds of which every second ends with an edge, down to
    /// one wrong bit in 10¹².
    // spirit-level: allow(C0033) seconds, in the plain numbers of a chart's columns
    pub fn new(late: impl Into<Vec<f64>>, period: f64) -> Self {
        Self {
            late: late.into(),
            period,
            edges_a_bit: 0.5,
            target: 1e-12,
        }
    }

    /// The edges of `reading`, with as many edges a bit as they have.
    pub fn of(reading: &EdgeReading) -> Self {
        let late = reading.track(Quantity::Error).values.clone();
        let steps = late.len() - reading.runs;
        let edges_a_bit = steps as f64 / (steps + reading.skipped) as f64;
        Self::new(late, reading.period.value).edges_a_bit(edges_a_bit)
    }

    /// With `share` of the bits ending with an edge.
    #[must_use]
    pub fn edges_a_bit(mut self, share: f64) -> Self {
        self.edges_a_bit = share;
        self
    }

    /// Down to a share `target` of wrong bits.
    #[must_use]
    pub fn target(mut self, target: f64) -> Self {
        self.target = target;
        self
    }

    /// The chart, and what was read.
    pub fn draw(&self) -> Result<(Chart, BathtubReading), TimingError> {
        let reading = self.read()?;
        Ok((reading.chart()?, reading))
    }

    /// Counts the edges, fits their ends and reads the margin.
    pub fn read(&self) -> Result<BathtubReading, TimingError> {
        if let Some(at) = self.late.iter().position(|v| !v.is_finite()) {
            return Err(TimingError::NotFinite { at });
        }
        if !(self.period > 0.0 && self.period.is_finite()) {
            return Err(TimingError::Setting("the time of a bit is not above 0"));
        }
        if !(self.edges_a_bit > 0.0 && self.edges_a_bit <= 1.0) {
            return Err(TimingError::Setting(
                "the edges a bit are not above 0 up to 1",
            ));
        }
        if !(self.target >= 1e-30 && self.target <= 0.1 * self.edges_a_bit) {
            return Err(TimingError::Setting(
                "the target is not between 10⁻³⁰ and a tenth of the edges a bit",
            ));
        }
        if self.late.len() < 2 {
            return Err(TimingError::TooFew {
                what: "edges",
                got: self.late.len(),
                want: 2,
            });
        }
        let mut sorted = self.late.clone();
        sorted.sort_unstable_by(f64::total_cmp);
        Ok(BathtubReading {
            margin: self.margin(&sorted),
            sorted,
            period: self.period,
            edges_a_bit: self.edges_a_bit,
            target: self.target,
        })
    }

    fn margin(&self, sorted: &[f64]) -> Result<Margin, TimingError> {
        if sorted.len() < EDGES_MIN {
            return Err(TimingError::TooFew {
                what: "edges",
                got: sorted.len(),
                want: EDGES_MIN,
            });
        }
        let ends = Ends::new(sorted)?;
        // in the unit of the deviation, so that the search has one size for all data
        let middle = mean_of(sorted, |v| v).value;
        let scale = mean_of(sorted, |v| (v - middle) * (v - middle))
            .value
            .sqrt();
        let counts = ends.count(&self.late);
        let model = ends.fit(&counts, Model::first(middle, scale), scale);
        if ends.is_poor(&counts, &model) {
            return Err(TimingError::NotRandom);
        }
        // each block left out in turn: the errors hold for jitter that neighbours share
        let share = self.target / self.edges_a_bit;
        let read = |m: &Model| [m.width, m.apart, m.total(share)];
        let fits: Vec<[f64; 3]> = blocks(self.late.len())
            .map(|rows| {
                let left: Vec<f64> = ends
                    .count(&self.late[rows])
                    .iter()
                    .zip(&counts)
                    .map(|(out, all)| all - out)
                    .collect();
                read(&ends.fit(&left, model, scale))
            })
            .collect();
        let found = read(&model);
        let value = |i: usize| {
            let count = BLOCKS as f64;
            let mean = fits.iter().map(|f| f[i]).sum::<f64>() / count;
            let square: f64 = fits.iter().map(|f| (f[i] - mean) * (f[i] - mean)).sum();
            Value::new(found[i], (square * (count - 1.0) / count).sqrt())
        };
        let total = value(2);
        Ok(Margin {
            random: value(0),
            bounded: value(1),
            total,
            open: Value {
                value: self.period - total.value,
                error: total.error,
            },
            model,
        })
    }
}

/// What the fit says at the target.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Margin {
    /// The deviation of the random jitter, in seconds.
    pub random: Value,
    /// The distance between the two halves of the bounded jitter in the model, in seconds. It is mostly less than the
    /// true distance from peak to peak.
    pub bounded: Value,
    /// How much of the bit the jitter takes at the target, in seconds.
    pub total: Value,
    /// How much of the bit is left at the target, in seconds. Not above 0: the eye is closed.
    pub open: Value,
    model: Model,
}

/// Two normal distributions of one width, half of the edges each.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Model {
    middle: f64,
    apart: f64,
    width: f64,
}

impl Model {
    fn first(middle: f64, deviation: f64) -> Self {
        // half of the variance is each kind of jitter
        Self {
            middle,
            apart: deviation * std::f64::consts::SQRT_2,
            width: deviation * std::f64::consts::FRAC_1_SQRT_2,
        }
    }

    /// The share of edges beyond `x` on the `side`: -1 for earlier ones, 1 for later ones.
    fn beyond(&self, x: f64, side: f64) -> f64 {
        let at = side * (x - self.middle);
        let half = self.apart / 2.0;
        0.5 * (above((at - half) / self.width) + above((at + half) / self.width))
    }

    /// Where a `share` under a half of the edges lies further out on the `side`.
    fn place(&self, share: f64, side: f64) -> f64 {
        // the middle has a half beyond it, 40 widths past the last half nothing
        let (mut near, mut far) = (0.0, self.apart / 2.0 + 40.0 * self.width);
        for _ in 0..80 {
            let at = f64::midpoint(near, far);
            if self.beyond(self.middle + side * at, side) > share {
                near = at;
            } else {
                far = at;
            }
        }
        self.middle + side * f64::midpoint(near, far)
    }

    /// The distance between the places with a `share` of the edges beyond them.
    fn total(&self, share: f64) -> f64 {
        self.place(share, 1.0) - self.place(share, -1.0)
    }
}

/// The two ends of the distribution in bins. All between them is one bin more.
struct Ends {
    /// The borders of the lower end from the middle outwards, then those of the upper one.
    borders: [Vec<f64>; 2],
}

const SIDES: [f64; 2] = [-1.0, 1.0];

impl Ends {
    fn new(sorted: &[f64]) -> Result<Self, TimingError> {
        let len = sorted.len();
        let tail = ((len as f64 * TAIL) as usize).min(TAIL_MAX);
        let each = (tail / BINS_MAX).max(10);
        // the value `i` places from the end
        let find = |from_end: &dyn Fn(usize) -> f64| {
            let mut borders: Vec<f64> = Vec::new();
            let mut i = tail;
            while i >= each {
                // midway between two values: a border never lies on one
                let (inner, outer) = (from_end(i), from_end(i - 1));
                if inner != outer {
                    let border = f64::midpoint(inner, outer);
                    borders.push(border);
                    i = i.saturating_sub(each);
                } else {
                    // equal values stay together
                    i -= 1;
                }
            }
            borders
        };
        let borders = [find(&|i| sorted[i]), find(&|i| sorted[len - 1 - i])];
        if borders.iter().any(|b| b.len() < BINS_MIN) {
            return Err(TimingError::Resolution);
        }
        Ok(Self { borders })
    }

    /// How many of `values` lie in each bin, the lower end first, that between the ends last.
    fn count(&self, values: &[f64]) -> Vec<f64> {
        let [low, high] = &self.borders;
        let mut counts = vec![0.0; low.len() + high.len() + 1];
        let last = counts.len() - 1;
        for v in values {
            let under = low.partition_point(|b| v < b);
            let over = high.partition_point(|b| v > b);
            let bin = if under > 0 {
                under - 1
            } else if over > 0 {
                low.len() + over - 1
            } else {
                last
            };
            counts[bin] += 1.0;
        }
        counts
    }

    /// The share of the edges that `model` has in each bin.
    fn shares(&self, model: &Model, mut each: impl FnMut(usize, f64)) {
        let mut bin = 0;
        let mut left = 1.0;
        for (borders, side) in self.borders.iter().zip(SIDES) {
            let mut beyond = model.beyond(borders[0], side);
            left -= beyond;
            for next in borders[1..].iter().map(Some).chain([None]) {
                let further = next.map_or(0.0, |b| model.beyond(*b, side));
                each(bin, beyond - further);
                beyond = further;
                bin += 1;
            }
        }
        each(bin, left);
    }

    /// How unlikely `counts` are under `model`: the negative logarithm of the likelihood.
    fn cost(&self, counts: &[f64], model: &Model) -> f64 {
        let mut cost = 0.0;
        self.shares(model, |bin, share| {
            cost -= counts[bin] * libm::log(share.max(1e-300));
        });
        cost
    }

    fn is_poor(&self, counts: &[f64], model: &Model) -> bool {
        let all: f64 = counts.iter().sum();
        let mut chi_square = 0.0;
        self.shares(model, |bin, share| {
            let want = (share * all).max(1e-9);
            chi_square += (counts[bin] - want) * (counts[bin] - want) / want;
        });
        // the sum is fixed, and three numbers are fitted
        is_poor(chi_square, counts.len() as f64 - 4.0)
    }

    /// The most likely model, by the simplex search of Nelder and Mead from `first` on.
    fn fit(&self, counts: &[f64], first: Model, scale: f64) -> Model {
        let model = |p: &[f64; 3]| Model {
            middle: p[0] * scale,
            apart: p[1].abs() * scale,
            width: libm::exp(p[2]) * scale,
        };
        let cost = |p: &[f64; 3]| self.cost(counts, &model(p));
        let start = [
            first.middle / scale,
            first.apart / scale,
            libm::log(first.width / scale),
        ];
        model(&search(cost, start))
    }
}

/// The place where `cost` is least, near `start`.
fn search(cost: impl Fn(&[f64; 3]) -> f64, start: [f64; 3]) -> [f64; 3] {
    const STEP: f64 = 0.2;
    const TURNS: usize = 400;
    let with_cost = |p: [f64; 3]| (cost(&p), p);
    let mut corners = [start; 4].map(with_cost);
    for i in 0..3 {
        let mut p = start;
        p[i] += STEP;
        corners[i + 1] = with_cost(p);
    }
    for _ in 0..TURNS {
        corners.sort_by(|a, b| a.0.total_cmp(&b.0));
        let [best, _, second, worst] = corners;
        let size = (0..3)
            .map(|i| (worst.1[i] - best.1[i]).abs())
            .fold(0.0, f64::max);
        if size < 1e-7 {
            break;
        }
        let middle: [f64; 3] =
            std::array::from_fn(|i| corners[..3].iter().map(|c| c.1[i]).sum::<f64>() / 3.0);
        // from the worst corner through the middle of the others
        let along = |t: f64| {
            with_cost(std::array::from_fn(|i| {
                middle[i] + t * (middle[i] - worst.1[i])
            }))
        };
        let turned = along(1.0);
        let next = if turned.0 < best.0 {
            let further = along(2.0);
            if further.0 < turned.0 {
                further
            } else {
                turned
            }
        } else if turned.0 < second.0 {
            turned
        } else {
            let nearer = along(if turned.0 < worst.0 { 0.5 } else { -0.5 });
            if nearer.0 < worst.0.min(turned.0) {
                nearer
            } else {
                for corner in &mut corners[1..] {
                    *corner = with_cost(std::array::from_fn(|i| {
                        f64::midpoint(corner.1[i], best.1[i])
                    }));
                }
                continue;
            }
        };
        corners[3] = next;
    }
    corners.sort_by(|a, b| a.0.total_cmp(&b.0));
    corners[0].1
}

/// What was read for a bathtub.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BathtubReading {
    /// The margin at the target, or why it cannot be told.
    pub margin: Result<Margin, TimingError>,
    /// The time of a bit, in seconds.
    pub period: f64, // spirit-level: allow(C0033) seconds, in the plain numbers of a chart's columns
    /// How often a bit ends with an edge.
    pub edges_a_bit: f64,
    /// The share of wrong bits of the margin.
    pub target: f64,
    sorted: Vec<f64>,
}

impl BathtubReading {
    /// The least share of wrong bits that was counted: one edge.
    pub fn counted_to(&self) -> f64 {
        self.edges_a_bit / self.sorted.len() as f64
    }

    /// The share of wrong bits counted for a sample taken `time` seconds after the start of the bit. 0 means less than
    /// [`Self::counted_to`].
    pub fn counted(&self, time: f64) -> f64 {
        let len = self.sorted.len();
        let later = len - self.sorted.partition_point(|v| *v <= time);
        let earlier = self.sorted.partition_point(|v| *v < time - self.period);
        self.edges_a_bit * (later + earlier) as f64 / len as f64
    }

    /// The share of wrong bits that the fit expects there.
    pub fn fitted(&self, time: f64) -> Option<f64> {
        let model = self.margin.as_ref().ok()?.model;
        let beyond = model.beyond(time, 1.0) + model.beyond(time - self.period, -1.0);
        Some(self.edges_a_bit * beyond)
    }

    /// The bathtub: solid where it was counted, dashed where it is the fit, with the margin at the target.
    pub fn chart(&self) -> Result<Chart, TimingError> {
        let lowest = self.target / 10.0;
        let mut layers = Vec::new();
        let counted = [self.counted_half(true), self.counted_half(false)];
        for (i, [x, y]) in counted.into_iter().enumerate() {
            let look = Look::series(0).width(2.0);
            let look = if i == 0 { look } else { look.unnamed() };
            let line = Mark::Line(Series::new(x, y)?);
            layers.push(Layer::new("counted", line, look));
        }
        let ui = Unit::new("UI");
        match &self.margin {
            Ok(margin) => {
                for side in [1.0, -1.0] {
                    let [x, y] = self.fitted_half(&margin.model, side, lowest);
                    let look = Look::series(1).dash(Dash::Dashed);
                    let look = if side > 0.0 { look.unnamed() } else { look };
                    let line = Mark::Line(Series::new(x, y)?);
                    layers.push(Layer::new("fitted, dual-Dirac", line, look));
                }
                let target = Unit::none().text(self.target);
                let open = margin.open.times(1.0 / self.period);
                let name = if open.value > 0.0 {
                    format!("{} open at {target}", open.text(&ui))
                } else {
                    format!("closed at {target}")
                };
                let look = Look::role(Role::Outline).dash(Dash::Dotted).width(1.0);
                layers.push(Layer::new(name, Mark::Rule(Rule::Y(self.target)), look));
            }
            Err(why) => {
                // over the decades from the lowest to 1
                let place = |share: f64| [0.5, libm::exp10(libm::log10(lowest) * (1.0 - share))];
                layers.push(said(&why.to_string(), place));
            }
        }
        let bit = Span::new(0.0, 1.0).ok_or(TimingError::Resolution)?;
        let shares = Span::new(lowest, 1.0).ok_or(TimingError::Resolution)?;
        let across = Axis::new("Sampled at", "UI").over(bit);
        let up = Axis::new("Share of wrong bits", "")
            .scale(Scale::Log)
            .over(shares);
        Ok(Chart::new([Pane::new(Xy::new(across, up), layers)]))
    }

    /// The counted edges beyond each place, from the later half at the start of the bit or the earlier one at its end.
    fn counted_half(&self, is_start: bool) -> [Column; 2] {
        let len = self.sorted.len();
        let half = len.div_ceil(2);
        let share = |count: usize| self.edges_a_bit * count as f64 / len as f64;
        if is_start {
            let rows = len - half..len;
            let x = rows.clone().map(|i| self.sorted[i] / self.period);
            [x.collect(), rows.map(|i| share(len - i)).collect()]
        } else {
            let x = (0..half).map(|i| 1.0 + self.sorted[i] / self.period);
            [x.collect(), (0..half).map(|i| share(i + 1)).collect()]
        }
    }

    /// The fitted line from the fitted end of the edges down to `lowest`.
    fn fitted_half(&self, model: &Model, side: f64, lowest: f64) -> [Column; 2] {
        let from = model.place(TAIL, side);
        let to = model.place(lowest / self.edges_a_bit, side);
        let places = (0..POINTS).map(|k| from + (to - from) * k as f64 / (POINTS - 1) as f64);
        let start = if side > 0.0 { 0.0 } else { 1.0 };
        let mut points: Vec<[f64; 2]> = places
            .map(|at| {
                [
                    start + at / self.period,
                    self.edges_a_bit * model.beyond(at, side),
                ]
            })
            .collect();
        points.sort_by(|a, b| a[0].total_cmp(&b[0]));
        [0, 1].map(|i| points.iter().map(|p| p[i]).collect())
    }
}
