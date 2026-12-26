//! A complex number: a reflection coefficient, an S-parameter, a symbol.

use std::ops::{Add, Div, Mul, Neg, Sub};

use libm::{atan2, cos, hypot, sin};

/// A complex number.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex {
    /// The real part.
    pub re: f64,
    /// The imaginary part.
    pub im: f64,
}

impl Complex {
    /// 0.
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };
    /// 1.
    pub const ONE: Self = Self { re: 1.0, im: 0.0 };

    /// `re + j·im`.
    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    /// Of a magnitude and an angle in degrees.
    pub fn polar(magnitude: f64, degrees: f64) -> Self {
        // the quarter turns of a file are exact, a sine of π is not
        let (cos, sin) = match degrees.rem_euclid(360.0) {
            0.0 => (1.0, 0.0),
            90.0 => (0.0, 1.0),
            180.0 => (-1.0, 0.0),
            270.0 => (0.0, -1.0),
            _ => (cos(degrees.to_radians()), sin(degrees.to_radians())),
        };
        Self::new(magnitude * cos, magnitude * sin)
    }

    /// Its magnitude.
    pub fn abs(self) -> f64 {
        hypot(self.re, self.im)
    }

    /// The square of its magnitude.
    pub fn square(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    /// Its angle in degrees, from −180 to 180.
    pub fn degrees(self) -> f64 {
        atan2(self.im, self.re).to_degrees()
    }

    /// With the other sign of the imaginary part.
    #[must_use]
    pub fn conj(self) -> Self {
        Self::new(self.re, -self.im)
    }

    /// Times a real number.
    #[must_use]
    pub fn times(self, by: f64) -> Self {
        Self::new(self.re * by, self.im * by)
    }

    /// Whether both parts are finite.
    pub fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    /// Its parts, a point of a plane.
    pub fn point(self) -> [f64; 2] {
        [self.re, self.im]
    }

    /// The point `share` of the way to `to`.
    pub(crate) fn toward(self, to: Self, share: f64) -> Self {
        self + (to - self).times(share)
    }
}

impl Add for Complex {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.re + other.re, self.im + other.im)
    }
}

impl Sub for Complex {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.re - other.re, self.im - other.im)
    }
}

impl Mul for Complex {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        Self::new(
            self.re * other.re - self.im * other.im,
            self.re * other.im + self.im * other.re,
        )
    }
}

impl Div for Complex {
    type Output = Self;
    fn div(self, other: Self) -> Self {
        // by the larger part first, so that no square leaves the range of an f64
        if other.re.abs() >= other.im.abs() {
            let ratio = other.im / other.re;
            let under = other.re + other.im * ratio;
            Self::new(
                (self.re + self.im * ratio) / under,
                (self.im - self.re * ratio) / under,
            )
        } else {
            let ratio = other.re / other.im;
            let under = other.re * ratio + other.im;
            Self::new(
                (self.re * ratio + self.im) / under,
                (self.im * ratio - self.re) / under,
            )
        }
    }
}

impl Neg for Complex {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.re, -self.im)
    }
}

/// Decibels of a ratio of amplitudes; minus infinity for 0.
pub(crate) fn amplitude_level(ratio: f64) -> f64 {
    20.0 * libm::log10(ratio)
}

/// Decibels of a ratio of powers.
pub(crate) fn power_level(ratio: f64) -> f64 {
    10.0 * libm::log10(ratio)
}

/// The ratio of powers of a level in decibels.
pub(crate) fn power_ratio(level: f64) -> f64 {
    libm::exp10(level / 10.0)
}

/// `over · under⁻¹`, both of `n` rows; `None` where `under` has no inverse.
pub(crate) fn divide(
    mut over: Vec<Complex>,
    mut under: Vec<Complex>,
    n: usize,
) -> Option<Vec<Complex>> {
    // on columns: x · under = over
    for step in 0..n {
        let size = |column: usize| under[step * n + column].square();
        let pivot = (step..n).max_by(|a, b| size(*a).total_cmp(&size(*b)))?;
        let value = under[step * n + pivot];
        if value.square() == 0.0 || !value.is_finite() {
            return None;
        }
        for matrix in [&mut under, &mut over] {
            for row in 0..n {
                matrix.swap(row * n + step, row * n + pivot);
                matrix[row * n + step] = matrix[row * n + step] / value;
            }
        }
        for column in (0..n).filter(|c| *c != step) {
            let by = under[step * n + column];
            for matrix in [&mut under, &mut over] {
                for row in 0..n {
                    let part = matrix[row * n + step] * by;
                    matrix[row * n + column] = matrix[row * n + column] - part;
                }
            }
        }
    }
    Some(over)
}
