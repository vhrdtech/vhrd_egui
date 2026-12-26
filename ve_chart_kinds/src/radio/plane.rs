//! Circles and regions within the unit circle of a Smith chart, and the points of a curve over frequency.

use std::f64::consts::{PI, TAU};

use libm::{acos, atan2, cos, sin};
use ve_chart::{DataError, Series};

use super::Complex;
use super::twoport::{GammaCircle, Unstable};

/// How much of the Smith chart something covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Nothing.
    None,
    /// A part.
    Some,
    /// All of it.
    All,
}

/// The parts of a full turn that a circle is drawn with.
const STEPS: f64 = 180.0;

/// Points on a circle from one angle to another.
fn arc(circle: &GammaCircle, from: f64, to: f64) -> impl Iterator<Item = Complex> + use<> {
    let GammaCircle { center, radius } = *circle;
    let count = ((to - from).abs() / TAU * STEPS).ceil().max(16.0) as u32;
    (0..=count).map(move |k| {
        let a = from + (to - from) * f64::from(k) / f64::from(count);
        center + Complex::new(radius * cos(a), radius * sin(a))
    })
}

/// Where a circle crosses the unit circle.
struct Crossing {
    /// Which way its middle is.
    toward: f64,
    /// The crossings as angles about its middle, away from `toward`.
    own: f64,
    /// The same as angles about the middle of the chart.
    rim: f64,
}

/// How a circle lies to the unit circle.
enum Lies {
    Within,
    Across(Crossing),
    /// The chart is inside the circle.
    About,
    /// The chart is outside the circle.
    Apart,
}

fn lies(circle: &GammaCircle) -> Lies {
    let (d, r) = (circle.center.abs(), circle.radius);
    if d + r <= 1.0 {
        return Lies::Within;
    }
    if r >= 1.0 + d {
        return Lies::About;
    }
    if d >= 1.0 + r {
        return Lies::Apart;
    }
    // by products of sums, as the squares of a large circle would eat the digits
    let own = (1.0 - (d - r) * (d - r)) / (2.0 * d * r) - 1.0;
    let rim = 1.0 - (r - (d - 1.0)) * (r + (d - 1.0)) / (2.0 * d);
    Lies::Across(Crossing {
        toward: atan2(circle.center.im, circle.center.re),
        own: acos(own.clamp(-1.0, 1.0)),
        rim: acos(rim.clamp(-1.0, 1.0)),
    })
}

/// The part of a circle on the chart; `None` where there is none.
pub(super) fn on_chart(circle: &GammaCircle) -> Option<Vec<Complex>> {
    match lies(circle) {
        Lies::Within => Some(arc(circle, 0.0, TAU).collect()),
        Lies::Across(c) => Some(arc(circle, c.toward + c.own, c.toward + TAU - c.own).collect()),
        Lies::About | Lies::Apart => None,
    }
}

/// How much of the chart is unstable, and the outline of that part unless a ring is.
pub(super) fn unstable(circle: &GammaCircle, side: Unstable) -> (Part, Option<Vec<Complex>>) {
    let rim = GammaCircle {
        center: Complex::ZERO,
        radius: 1.0,
    };
    let is_inside = side == Unstable::Inside;
    match lies(circle) {
        Lies::Within if is_inside => (Part::Some, on_chart(circle)),
        Lies::Within => (Part::Some, None),
        Lies::Across(c) => {
            let (from, to) = if is_inside {
                (c.toward - c.rim, c.toward + c.rim)
            } else {
                (c.toward - c.rim, c.toward + c.rim - TAU)
            };
            let own = arc(circle, c.toward + c.own, c.toward + TAU - c.own);
            (Part::Some, Some(own.chain(arc(&rim, from, to)).collect()))
        }
        Lies::About if !is_inside => (Part::None, None),
        Lies::Apart if is_inside => (Part::None, None),
        Lies::About | Lies::Apart => (Part::All, Some(arc(&rim, -PI, PI).collect())),
    }
}

/// A curve through points of the plane.
pub(super) fn series(points: impl IntoIterator<Item = Complex>) -> Result<Series, DataError> {
    let (x, y): (Vec<f64>, Vec<f64>) = points.into_iter().map(|p| (p.re, p.im)).unzip();
    Series::new(x, y)
}

/// Where a frequency lies among rising ones: a row, and the share of the way to the next one.
pub(super) fn find(frequency: &[f64], at: f64) -> Option<(usize, f64)> {
    let row = frequency.partition_point(|f| *f < at);
    let high = *frequency.get(row)?;
    if high == at {
        return Some((row, 0.0));
    }
    let before = row.checked_sub(1)?;
    let low = frequency[before];
    Some((before, (at - low) / (high - low)))
}

/// The value of a curve there: decibels and degrees on a straight line between two points, as their charts draw it.
pub(super) fn between(values: &[Complex], (row, share): (usize, f64)) -> Complex {
    let a = values[row];
    if share == 0.0 {
        return a;
    }
    let b = values[row + 1];
    let (la, lb) = (a.abs(), b.abs());
    if la == 0.0 || lb == 0.0 {
        return a.toward(b, share);
    }
    let size = libm::exp(libm::log(la) * (1.0 - share) + libm::log(lb) * share);
    Complex::polar(size, a.degrees() + (b / a).degrees() * share)
}

/// Whether frequencies rise and all are finite.
pub(super) fn is_rising(frequency: &[f64]) -> bool {
    frequency.iter().all(|f| f.is_finite()) && frequency.windows(2).all(|w| w[0] < w[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a point is inside a closed line, by the crossings to its right.
    fn is_inside(outline: &[Complex], p: Complex) -> bool {
        let pairs = outline.iter().zip(outline.iter().cycle().skip(1));
        let crossings = pairs.filter(|(a, b)| {
            (a.im > p.im) != (b.im > p.im)
                && p.re < a.re + (b.re - a.re) * (p.im - a.im) / (b.im - a.im)
        });
        crossings.count() % 2 == 1
    }

    /// Circles in every way to lie, against each point of the chart.
    #[test]
    fn the_outline_holds_the_unstable_points() {
        let circles = [
            (0.4, 30.0, 0.3, Part::Some, Part::Some),
            (1.178, 29.9, 0.193, Part::Some, Part::Some),
            (1.178, -120.0, 0.9, Part::Some, Part::Some),
            (8.372, -57.6, 9.271, Part::Some, Part::Some),
            (900.0, 170.0, 900.2, Part::Some, Part::Some),
            (3.0, 80.0, 1.5, Part::None, Part::All),
            (3.0, 80.0, 5.0, Part::All, Part::None),
            (0.0, 0.0, 0.5, Part::Some, Part::Some),
        ];
        for (size, degrees, radius, inside, outside) in circles {
            let circle = GammaCircle {
                center: Complex::polar(size, degrees),
                radius,
            };
            for (side, part) in [(Unstable::Inside, inside), (Unstable::Outside, outside)] {
                let (got, outline) = unstable(&circle, side);
                assert_eq!(got, part, "{circle:?} {side:?}");
                let Some(outline) = outline else {
                    let is_ring = size + radius <= 1.0 && side == Unstable::Outside;
                    assert!(is_ring || part == Part::None, "{circle:?} has no outline");
                    continue;
                };
                assert!(outline.iter().all(|p| p.abs() < 1.0 + 1e-9), "{circle:?}");
                for (x, y) in (-9..=9).flat_map(|x| (-9..=9).map(move |y| (x, y))) {
                    let p = Complex::new(f64::from(x) / 10.0, f64::from(y) / 10.0 + 0.003);
                    let away = (p - circle.center).abs() - radius;
                    if p.abs() > 0.98 || away.abs() < 0.01 {
                        continue;
                    }
                    let want = (away < 0.0) == (side == Unstable::Inside);
                    assert_eq!(is_inside(&outline, p), want, "{circle:?} {side:?} {p:?}");
                }
            }
        }
    }
}
