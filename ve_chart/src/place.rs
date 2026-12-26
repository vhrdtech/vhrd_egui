//! Where a pane's points are on screen, and which point a place on screen is.

use std::f64::consts::PI;

use crate::chart::{Side, Zero};
use crate::math::{atan2, cos, hypot, sin};
use crate::scale::{AngleUnit, Placed, near};

/// A rectangle on screen, in points, y down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Its left upper corner.
    pub min: [f32; 2],
    /// Its right lower corner.
    pub max: [f32; 2],
}

impl Rect {
    /// About `middle`, `size` across and up.
    pub(crate) fn about(middle: [f32; 2], size: [f32; 2]) -> Self {
        let [w, h] = size.map(|s| s / 2.0);
        Self {
            min: [middle[0] - w, middle[1] - h],
            max: [middle[0] + w, middle[1] + h],
        }
    }

    /// Its width and height.
    pub fn size(&self) -> [f32; 2] {
        [self.max[0] - self.min[0], self.max[1] - self.min[1]]
    }

    /// Its middle.
    pub fn middle(&self) -> [f32; 2] {
        [
            self.min[0].midpoint(self.max[0]),
            self.min[1].midpoint(self.max[1]),
        ]
    }

    /// Grown by `by` on every side.
    pub fn grown(&self, by: f32) -> Self {
        Self {
            min: self.min.map(|v| v - by),
            max: self.max.map(|v| v + by),
        }
    }

    /// The point of it nearest to `p`.
    pub(crate) fn near(&self, p: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|i| p[i].max(self.min[i]).min(self.max[i]))
    }

    /// Whether `p` lies in it or on its edge.
    pub fn holds(&self, p: [f32; 2]) -> bool {
        (0..2).all(|i| self.min[i] <= p[i] && p[i] <= self.max[i])
    }

    /// Whether all of `other` lies in it.
    pub(crate) fn holds_all(&self, other: &Self) -> bool {
        self.holds(other.min) && self.holds(other.max)
    }

    /// Whether the two share more than an edge.
    pub fn overlaps(&self, other: &Self) -> bool {
        (0..2).all(|i| self.min[i] < other.max[i] && other.min[i] < self.max[i])
    }
}

/// The plane of a pane, placed on screen.
#[cfg_attr(
    not(target_arch = "wasm32"),
    expect(
        clippy::large_enum_variant,
        reason = "a scene has one a pane, and a box would allocate in every frame"
    )
)]
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// Two axes at a right angle, and the second one at the right.
    Xy {
        /// Across.
        x: Placed,
        /// Up, at the left.
        y: Placed,
        /// Up, at the right.
        right: Option<Placed>,
    },
    /// The unit circle of a Smith chart.
    Smith {
        /// Its middle.
        center: [f64; 2],
        /// Its radius in points.
        radius: f64,
    },
    /// An angle and a radius.
    Polar {
        /// The middle.
        center: [f64; 2],
        /// The axis from the middle, at 0 points, outwards.
        out: Placed,
        /// The unit of the angles.
        angle: AngleUnit,
        /// Where the angle 0 is.
        zero: Zero,
    },
    /// Three parts of a whole.
    Triangle {
        /// The corners on screen: right, top, left.
        corners: [[f64; 2]; 3],
        /// What the parts add up to.
        whole: f64,
    },
}

impl Place {
    /// Where a point of the plane is; `None` where it has no place.
    pub fn px(&self, side: Side, [x, y]: [f64; 2]) -> Option<[f64; 2]> {
        let at = match self {
            Self::Xy {
                x: across,
                y: up,
                right,
            } => {
                let up = match side {
                    Side::Left => up,
                    Side::Right => right.as_ref()?,
                };
                [across.px(x)?, up.px(y)?]
            }
            Self::Smith { center, radius } => [center[0] + x * radius, center[1] - y * radius],
            Self::Polar {
                center,
                out,
                angle,
                zero,
            } => {
                let r = if y < out.span().lo() { 0.0 } else { out.px(y)? };
                let [a, b] = direction(x * angle.degrees(), *zero);
                [center[0] + r * a, center[1] + r * b]
            }
            Self::Triangle { corners, whole } => {
                let (a, b) = (x / whole, y / whole);
                let c = 1.0 - a - b;
                let at = |i: usize| corners[0][i] * a + corners[1][i] * b + corners[2][i] * c;
                [at(0), at(1)]
            }
        };
        (!at.iter().any(|v| v.is_nan())).then(|| at.map(near))
    }

    /// Which point of the plane is at `px`; `None` outside a circle or a triangle.
    pub fn value(&self, side: Side, px: [f64; 2]) -> Option<[f64; 2]> {
        match self {
            Self::Xy { x, y, right } => {
                let up = match side {
                    Side::Left => y,
                    Side::Right => right.as_ref()?,
                };
                Some([x.value(px[0]), up.value(px[1])])
            }
            Self::Smith { center, radius } => {
                let at = [(px[0] - center[0]) / radius, (center[1] - px[1]) / radius];
                (hypot(at[0], at[1]) <= 1.0).then_some(at)
            }
            Self::Polar {
                center,
                out,
                angle,
                zero,
            } => {
                let d = [px[0] - center[0], px[1] - center[1]];
                let r = hypot(d[0], d[1]);
                let up = -atan2(d[1], d[0]) * 180.0 / PI;
                let degrees = match zero {
                    Zero::Right => up,
                    Zero::Up => 90.0 - up,
                };
                (r <= out.len())
                    .then(|| [degrees.rem_euclid(360.0) / angle.degrees(), out.value(r)])
            }
            Self::Triangle {
                corners: [a, b, c],
                whole,
            } => {
                let part = |p: &[f64; 2], q: &[f64; 2]| {
                    // the share of the corner opposite the side p–q
                    ((q[0] - p[0]) * (px[1] - p[1]) - (q[1] - p[1]) * (px[0] - p[0]))
                        / area(a, b, c)
                };
                let (of_a, of_b) = (part(b, c), part(c, a));
                let inside = of_a >= 0.0 && of_b >= 0.0 && of_a + of_b <= 1.0;
                inside.then(|| [of_a * whole, of_b * whole])
            }
        }
    }

    /// How many points on screen a step of 1 in x and in y is, where that is the same everywhere.
    pub(crate) fn per_unit(&self, side: Side) -> Option<[f64; 2]> {
        match self {
            Self::Xy { x, y, right } => {
                let up = match side {
                    Side::Left => y,
                    Side::Right => right.as_ref()?,
                };
                Some([x.per_unit()?, up.per_unit()?])
            }
            Self::Smith { radius, .. } => Some([*radius; 2]),
            Self::Polar { .. } | Self::Triangle { .. } => None,
        }
    }

    /// A box on screen that holds every point of a box of the plane; `None` where a corner has no place.
    pub(crate) fn hull(&self, side: Side, lo: [f64; 2], hi: [f64; 2]) -> Option<[[f64; 2]; 2]> {
        if let Self::Xy { .. } = self {
            // each axis by itself: two corners say it all
            let (a, b) = (self.px(side, lo)?, self.px(side, hi)?);
            let ends = |of: fn(f64, f64) -> f64| [of(a[0], b[0]), of(a[1], b[1])];
            return Some([ends(f64::min), ends(f64::max)]);
        }
        let mut spare = 0.0;
        if let Self::Polar {
            center, out, angle, ..
        } = self
        {
            let turn = (hi[0] - lo[0]).abs() * angle.degrees() * PI / 180.0;
            let far = out.px(hi[1]).unwrap_or(0.0).abs();
            if turn >= PI {
                return Some([center.map(|c| c - far), center.map(|c| c + far)]);
            }
            // how far an arc rises over its chord
            spare = far * (1.0 - cos(turn / 2.0));
        }
        let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
        let mut out = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
        for corner in corners {
            let p = self.px(side, corner)?;
            for (i, v) in p.into_iter().enumerate() {
                out[0][i] = out[0][i].min(v - spare);
                out[1][i] = out[1][i].max(v + spare);
            }
        }
        Some(out)
    }
}

/// Twice the area of a triangle, signed.
fn area(a: &[f64; 2], b: &[f64; 2], c: &[f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Which way an angle in degrees points on screen, y down.
pub(crate) fn direction(degrees: f64, zero: Zero) -> [f64; 2] {
    let up = match zero {
        Zero::Right => degrees,
        Zero::Up => 90.0 - degrees,
    };
    let a = up * PI / 180.0;
    [cos(a), -sin(a)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::{Scale, Span};

    #[test]
    fn a_place_leads_back_to_its_point() {
        let axis =
            |lo, hi, ends| Placed::new(Scale::Linear, Span::new(lo, hi).unwrap(), ends).unwrap();
        let places = [
            Place::Xy {
                x: axis(0.0, 1.0, [50.0, 450.0]),
                y: axis(-1.0, 1.0, [300.0, 20.0]),
                right: None,
            },
            Place::Smith {
                center: [200.0, 200.0],
                radius: 150.0,
            },
            Place::Polar {
                center: [200.0, 200.0],
                out: axis(-40.0, 0.0, [0.0, 150.0]),
                angle: AngleUnit::Degrees,
                zero: Zero::Up,
            },
            Place::Triangle {
                corners: [[400.0, 300.0], [200.0, 0.0], [0.0, 300.0]],
                whole: 100.0,
            },
        ];
        let points = [[0.25, 0.5], [0.3, -0.4], [75.0, -12.0], [20.0, 50.0]];
        for (place, point) in places.iter().zip(points) {
            let px = place.px(Side::Left, point).unwrap();
            let back = place.value(Side::Left, px).unwrap();
            assert!(
                (0..2).all(|i| (back[i] - point[i]).abs() < 1e-9),
                "{place:?}: {back:?}"
            );
        }
        assert_eq!(places[1].value(Side::Left, [10.0, 10.0]), None);
        assert_eq!(
            places[3].px(Side::Left, [100.0, 0.0]),
            Some([400.0, 300.0]),
            "the right corner"
        );
        let [x, y] = places[2].px(Side::Left, [90.0, 0.0]).unwrap();
        assert!(
            (x - 350.0).abs() < 1e-9 && (y - 200.0).abs() < 1e-9,
            "east is right on a compass"
        );
    }
}
