//! The mask of an eye: where no trace may go.

use super::TimingError;
use super::samples::Samples;
use crate::Value;

/// Outlines in the eye that no trace may touch.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Mask {
    /// Closed outlines of points: the place in the bit from 0 to 1, and the level in the unit of the signal.
    ///
    /// Every moment belongs to one bit, from its start to its end, so each hit has one bit.
    pub parts: Vec<Vec<[f64; 2]>>,
}

impl Mask {
    /// Of `parts`, each a closed outline of `[place in the bit, level]`.
    pub fn new(parts: impl Into<Vec<Vec<[f64; 2]>>>) -> Self {
        Self {
            parts: parts.into(),
        }
    }

    /// A hexagon between two levels: its tips at `tips[0]` and `tips[1]` of the bit, its flat sides between `flat[0]`
    /// and `flat[1]`.
    pub fn hexagon(tips: [f64; 2], flat: [f64; 2], [low, high]: [f64; 2]) -> Self {
        let middle = f64::midpoint(low, high);
        Self::new([vec![
            [tips[0], middle],
            [flat[0], high],
            [flat[1], high],
            [tips[1], middle],
            [flat[1], low],
            [flat[0], low],
        ]])
    }

    /// With a forbidden stretch of levels over the whole bit: too high, or too low.
    #[must_use]
    pub fn forbid(mut self, [low, high]: [f64; 2]) -> Self {
        self.parts
            .push(vec![[0.0, low], [0.0, high], [1.0, high], [1.0, low]]);
        self
    }

    pub(super) fn check(&self) -> Result<(), TimingError> {
        let is_shape = |part: &Vec<[f64; 2]>| {
            let is_in = |p: &[f64; 2]| (0.0..=1.0).contains(&p[0]) && p[1].is_finite();
            part.len() >= 3 && part.iter().all(is_in)
        };
        if self.parts.is_empty() || !self.parts.iter().all(is_shape) {
            return Err(TimingError::Setting(
                "a part of the mask is no outline within the bit",
            ));
        }
        Ok(())
    }

    /// The first touch of each part by the bit from `start` on, `period` long.
    pub(super) fn hits(
        &self,
        samples: &Samples<'_>,
        (bit, start): (usize, f64),
        period: f64, // spirit-level: allow(C0033) seconds, in the plain numbers of a chart's columns
        hits: &mut Vec<Hit>,
    ) {
        let end = start + period;
        let ends = [start, end].map(|t| samples.at(t));
        let [Some(first), Some(last)] = ends else {
            return;
        };
        let inner = samples
            .between(start, end)
            .map(|row| [(samples.time(row) - start) / period, samples.values[row]]);
        let path: Vec<[f64; 2]> = std::iter::once([0.0, first])
            .chain(inner)
            .chain([[1.0, last]])
            .collect();
        for (part, outline) in self.parts.iter().enumerate() {
            let found = path
                .windows(2)
                .find_map(|w| first_touch(outline, w[0], w[1]));
            hits.extend(found.map(|[place, level]| Hit {
                bit,
                part,
                time: start + place * period,
                place,
                level,
            }));
        }
    }
}

/// Where the line from `a` to `b` first touches `outline` or its inside.
fn first_touch(outline: &[[f64; 2]], a: [f64; 2], b: [f64; 2]) -> Option<[f64; 2]> {
    if holds(outline, a) {
        return Some(a);
    }
    let d = [b[0] - a[0], b[1] - a[1]];
    let cross = |u: [f64; 2], v: [f64; 2]| u[0] * v[1] - u[1] * v[0];
    let sides = outline.iter().zip(outline.iter().cycle().skip(1));
    let first = sides
        .filter_map(|(p, q)| {
            let side = [q[0] - p[0], q[1] - p[1]];
            let to = [p[0] - a[0], p[1] - a[1]];
            let under = cross(d, side);
            // along a side: its ends touch the two others
            if under == 0.0 {
                return None;
            }
            let (along, on) = (cross(to, side) / under, cross(to, d) / under);
            ((0.0..=1.0).contains(&along) && (0.0..=1.0).contains(&on)).then_some(along)
        })
        .fold(f64::INFINITY, f64::min);
    first
        .is_finite()
        .then(|| [a[0] + d[0] * first, a[1] + d[1] * first])
}

/// Whether `p` lies inside, by counting the sides above it.
fn holds(outline: &[[f64; 2]], p: [f64; 2]) -> bool {
    let sides = outline.iter().zip(outline.iter().cycle().skip(1));
    let above = sides.filter(|(a, b)| {
        (a[0] > p[0]) != (b[0] > p[0])
            && p[1] < a[1] + (b[1] - a[1]) * (p[0] - a[0]) / (b[0] - a[0])
    });
    above.count() % 2 == 1
}

/// A bit that touches the mask.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Hit {
    /// Which bit: its row in [`EyeReading::bits`](super::EyeReading::bits).
    pub bit: usize,
    /// Which part of the mask.
    pub part: usize,
    /// The moment of the first touch, in seconds, as the samples count them.
    pub time: f64,
    /// Where in the bit, from 0 to 1.
    pub place: f64,
    /// The level there.
    pub level: f64,
}

/// What a mask found.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MaskReading {
    /// How many bits were tested.
    pub tested: usize,
    /// How many of them touch the mask.
    pub failed: usize,
    /// The first touch of each part by each bit, in the order of the bits.
    pub hits: Vec<Hit>,
}

impl MaskReading {
    pub(super) fn new(tested: usize, hits: Vec<Hit>) -> Self {
        let is_new = |i: &usize| *i == 0 || hits[i - 1].bit != hits[*i].bit;
        let failed = (0..hits.len()).filter(is_new).count();
        Self {
            tested,
            failed,
            hits,
        }
    }

    /// The share of bits that touch the mask, for bits that fail independently. Without a hit there is no error: see
    /// [`Self::below`].
    pub fn share(&self) -> Value {
        let count = self.tested as f64;
        let share = self.failed as f64 / count;
        if self.failed == 0 {
            return Value::exact(0.0);
        }
        Value::new(share, (share * (1.0 - share) / count).sqrt())
    }

    /// Without a hit: the share that would have shown one with a confidence of 95 %.
    pub fn below(&self) -> Option<f64> {
        (self.failed == 0 && self.tested > 0)
            .then(|| -libm::expm1(libm::log(0.05) / self.tested as f64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_touches_where_it_enters() {
        let square = [[0.4, 1.0], [0.6, 1.0], [0.6, 2.0], [0.4, 2.0]];
        let touch = |a, b| first_touch(&square, a, b);
        // between two samples that both lie outside
        let through = touch([0.0, 1.5], [1.0, 1.5]).unwrap();
        assert!((through[0] - 0.4).abs() < 1e-12);
        assert_eq!(through[1], 1.5);
        assert_eq!(touch([0.5, 1.5], [0.9, 1.5]), Some([0.5, 1.5]));
        assert_eq!(touch([0.0, 0.9], [1.0, 0.9]), None);
        // a corner is touched
        assert!(touch([0.3, 1.1], [0.5, 0.9]).is_some());
    }

    #[test]
    fn no_hit_is_a_limit() {
        let none = MaskReading::new(1000, Vec::new());
        assert!((none.below().unwrap() - 0.002_991).abs() < 1e-6);
        assert_eq!(none.share().value, 0.0);
    }
}
