//! A line with fewer points that looks the same.

/// Takes the points of a line one by one and names those it needs, so that all others lie within a width of it.
///
/// It holds the directions from the last needed point that pass every point since.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sleeve {
    width: f64,
    from: [f64; 2],
    last: [f64; 2],
    /// The outermost directions, clockwise and the other way; `None` until a point is further off than the width.
    sides: Option<[[f64; 2]; 2]>,
    /// How far the furthest point is.
    reach: f64,
}

impl Sleeve {
    /// A line that starts at `from`, which it needs.
    pub(super) fn new(from: [f64; 2], width: f64) -> Self {
        Self {
            width,
            from,
            last: from,
            sides: None,
            reach: 0.0,
        }
    }

    /// Goes on to `p`. Returns the point before it where the line needs that one.
    pub(super) fn next(&mut self, p: [f64; 2]) -> Option<[f64; 2]> {
        let needed = (!self.fits(p)).then_some(self.last);
        if let Some(from) = needed {
            *self = Self::new(from, self.width);
        }
        self.take(p);
        needed
    }

    /// The last point.
    pub(super) fn last(&self) -> [f64; 2] {
        self.last
    }

    fn fits(&self, p: [f64; 2]) -> bool {
        let Some([right, left]) = self.sides else {
            return true;
        };
        let d = [p[0] - self.from[0], p[1] - self.from[1]];
        cross(right, d) >= 0.0 && cross(left, d) <= 0.0 && length(d) >= self.reach - self.width
    }

    fn take(&mut self, p: [f64; 2]) {
        self.last = p;
        let d = [p[0] - self.from[0], p[1] - self.from[1]];
        let length = length(d);
        if length <= self.width {
            return;
        }
        self.reach = self.reach.max(length);
        let by = self.width / length;
        let aside = [-d[1] * by, d[0] * by];
        let mut right = [d[0] - aside[0], d[1] - aside[1]];
        let mut left = [d[0] + aside[0], d[1] + aside[1]];
        if let Some([r, l]) = self.sides {
            // the narrower of each
            if cross(r, right) < 0.0 {
                right = r;
            }
            if cross(l, left) > 0.0 {
                left = l;
            }
        }
        self.sides = Some([right, left]);
    }
}

fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn length(d: [f64; 2]) -> f64 {
    (d[0] * d[0] + d[1] * d[1]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{cos, sin};

    /// The points that the line through `all` needs.
    fn needed(all: &[[f64; 2]], width: f64) -> Vec<[f64; 2]> {
        let mut sleeve = Sleeve::new(all[0], width);
        let mut out = vec![all[0]];
        out.extend(all[1..].iter().filter_map(|p| sleeve.next(*p)));
        out.push(sleeve.last());
        out
    }

    /// How far `p` is from the nearest part of `line`.
    fn away(line: &[[f64; 2]], p: [f64; 2]) -> f64 {
        let to = |a: [f64; 2], b: [f64; 2]| {
            let (d, e) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
            let square = d[0] * d[0] + d[1] * d[1];
            let t = ((d[0] * e[0] + d[1] * e[1]) / square.max(1e-30)).clamp(0.0, 1.0);
            length([e[0] - d[0] * t, e[1] - d[1] * t])
        };
        line.windows(2)
            .map(|w| to(w[0], w[1]))
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn a_line_keeps_its_corners_and_little_else() {
        let there = (0..100).map(|i| [f64::from(i), f64::from(i) * 0.5]);
        let back = (0..100).map(|i| [99.0 - f64::from(i), 49.5]);
        let all: Vec<_> = there.chain(back).collect();
        assert_eq!(needed(&all, 0.1), [[0.0, 0.0], [99.0, 49.5], [0.0, 49.5]]);
    }

    #[test]
    fn no_point_is_further_off_than_the_width() {
        let circle: Vec<_> = (0..3_000)
            .map(|i| f64::from(i) * 0.005)
            .map(|a| [cos(a) * 200.0, sin(a) * 200.0])
            .collect();
        let line = needed(&circle, 0.25);
        assert!(line.len() < 250, "{}", line.len());
        for p in &circle {
            assert!(away(&line, *p) <= 0.26, "{p:?} is {} off", away(&line, *p));
        }
    }

    #[test]
    fn a_line_that_turns_straight_back_keeps_its_tip() {
        let all = [
            [0.0, 0.0],
            [5.0, 0.0],
            [10.0, 0.0],
            [4.0, 0.0],
            [0.05, 0.0],
            [-3.0, 0.0],
        ];
        assert_eq!(needed(&all, 0.1), [[0.0, 0.0], [10.0, 0.0], [-3.0, 0.0]]);
    }
}
