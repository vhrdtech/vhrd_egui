//! The points that a transmitter can send, and the lines between them.

use super::Complex;

/// The most points of a scheme: 4096-QAM.
pub const SCHEME_POINTS_MAX: usize = 4096;

/// The ideal points of a modulation, with a mean power of 1 where they are built here.
#[derive(Clone, Debug, PartialEq)]
pub struct Scheme {
    points: Vec<Complex>,
}

impl Scheme {
    /// Points of one's own: from 2 to [`SCHEME_POINTS_MAX`], all finite and apart; `None` otherwise.
    pub fn new(points: Vec<Complex>) -> Option<Self> {
        let is_count = (2..=SCHEME_POINTS_MAX).contains(&points.len());
        let is_apart = || {
            let mut sorted = points.clone();
            sorted.sort_by(|a, b| a.re.total_cmp(&b.re).then(a.im.total_cmp(&b.im)));
            sorted.windows(2).all(|w| w[0] != w[1])
        };
        (is_count && points.iter().all(|p| p.is_finite()) && is_apart()).then_some(Self { points })
    }

    /// `count` points on a circle: 2, 4 or 8 and so on. With 2 the first one is at 0°, else half a step above it.
    pub fn psk(count: usize) -> Option<Self> {
        if !count.is_power_of_two() {
            return None;
        }
        let step = 360.0 / count as f64;
        let first = if count == 2 { 0.0 } else { step / 2.0 };
        let points = (0..count).map(|k| Complex::polar(1.0, first + step * k as f64));
        Self::new(points.collect())
    }

    /// `count` points in a square: 4, 16, 64 and so on.
    pub fn qam(count: usize) -> Option<Self> {
        let side = count.isqrt();
        if side * side != count || !side.is_power_of_two() || count > SCHEME_POINTS_MAX {
            return None;
        }
        // the mean of the squares of ±1, ±3, … on both axes
        let power = 2.0 * (count as f64 - 1.0) / 3.0;
        let at = |k: usize| (2.0 * k as f64 + 1.0 - side as f64) / power.sqrt();
        let rows = (0..side).flat_map(|i| (0..side).map(move |q| Complex::new(at(i), at(q))));
        Self::new(rows.collect())
    }

    /// The points.
    pub fn points(&self) -> &[Complex] {
        &self.points
    }

    /// The mean power of the points.
    pub fn power(&self) -> f64 {
        let sum: f64 = self.points.iter().map(|p| p.square()).sum();
        sum / self.points.len() as f64
    }

    /// The power of the outermost point.
    pub fn peak(&self) -> f64 {
        self.points.iter().map(|p| p.square()).fold(0.0, f64::max)
    }

    /// Which point is nearest to `at`.
    pub(super) fn nearest(&self, at: Complex) -> usize {
        let away = self.points.iter().map(|p| (*p - at).square());
        let least = away.enumerate().min_by(|a, b| a.1.total_cmp(&b.1));
        least.map_or(0, |(k, _)| k)
    }

    /// The lines between the regions of the points, cut at `±reach` on both axes.
    pub(super) fn borders(&self, reach: f64) -> Vec<[Complex; 2]> {
        let mut lines = Vec::new();
        for (k, own) in self.points.iter().enumerate() {
            // the region of a point: a square, cut by the middle line to each other point
            let mut corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, y)| (Complex::new(x * reach, y * reach), None))
                .to_vec();
            for (other, point) in self.points.iter().enumerate().filter(|(o, _)| *o != k) {
                let away = *point - *own;
                let edge = (point.square() - own.square()) / 2.0;
                corners = cut(&corners, away, edge, other);
            }
            for (at, (from, beside)) in corners.iter().enumerate() {
                let to = corners[(at + 1) % corners.len()].0;
                // each line has two sides, and is drawn once
                if beside.is_some_and(|other| other > k) && (to - *from).abs() > reach * 1e-9 {
                    lines.push([*from, to]);
                }
            }
        }
        lines
    }
}

/// A corner and the point whose region is beyond the side that starts at it.
type Corner = (Complex, Option<usize>);

/// The part of a region where `p · away ≤ edge`.
fn cut(corners: &[Corner], away: Complex, edge: f64, other: usize) -> Vec<Corner> {
    let over = |p: Complex| p.re * away.re + p.im * away.im - edge;
    let mut left = Vec::with_capacity(corners.len() + 1);
    for (at, &(from, beside)) in corners.iter().enumerate() {
        let to = corners[(at + 1) % corners.len()].0;
        let (a, b) = (over(from), over(to));
        if a <= 0.0 {
            left.push((from, beside));
        }
        if (a <= 0.0) != (b <= 0.0) {
            let crossing = from.toward(to, a / (a - b));
            // going out, the new side starts here; coming in, the old one goes on
            left.push((crossing, if a <= 0.0 { Some(other) } else { beside }));
        }
    }
    left
}
