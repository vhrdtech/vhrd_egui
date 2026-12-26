//! Complex numbers that carry their change with each parameter of a fit.

use libm::{cos, exp, log, pow, sin};

use super::least::PARAMETERS_MAX;

/// A complex number: its real and its imaginary part.
pub(crate) type Complex = [f64; 2];

pub(crate) fn times([a, b]: Complex, [c, d]: Complex) -> Complex {
    [a * c - b * d, a * d + b * c]
}

fn inverse([a, b]: Complex) -> Complex {
    // over the larger part first: squares of small admittances would vanish
    let size = a.abs().max(b.abs());
    let (a, b) = (a / size, b / size);
    let all = (a * a + b * b) * size;
    [a / all, -b / all]
}

/// A complex number and its change with each parameter.
#[derive(Clone, Copy)]
pub(crate) struct Dual {
    pub(crate) value: Complex,
    pub(crate) slopes: [Complex; PARAMETERS_MAX],
}

impl Dual {
    fn map(self, value: Complex, slope: impl Fn(Complex) -> Complex) -> Self {
        Self {
            value,
            slopes: self.slopes.map(slope),
        }
    }

    /// `e^p` for parameter `k`: a value that is always above 0.
    pub(crate) fn above_0(k: usize, p: f64) -> Self {
        let value = [exp(p), 0.0];
        let mut slopes = [[0.0; 2]; PARAMETERS_MAX];
        slopes[k] = value;
        Self { value, slopes }
    }

    /// `(jω)^p`, for parameter `k` where there is one.
    pub(crate) fn power(k: Option<usize>, omega: f64, p: f64) -> Self {
        const QUARTER: f64 = std::f64::consts::FRAC_PI_2;
        let size = pow(omega, p);
        let value = [size * cos(QUARTER * p), size * sin(QUARTER * p)];
        let mut slopes = [[0.0; 2]; PARAMETERS_MAX];
        if let Some(k) = k {
            slopes[k] = times(value, [log(omega), QUARTER]);
        }
        Self { value, slopes }
    }

    pub(crate) fn plus(self, other: Self) -> Self {
        let add = |a: Complex, b: Complex| [a[0] + b[0], a[1] + b[1]];
        Self {
            value: add(self.value, other.value),
            slopes: std::array::from_fn(|k| add(self.slopes[k], other.slopes[k])),
        }
    }

    pub(crate) fn times(self, other: Self) -> Self {
        let left = self.map(times(self.value, other.value), |s| times(s, other.value));
        let right = other.map([0.0; 2], |s| times(s, self.value));
        left.plus(right)
    }

    pub(crate) fn inverse(self) -> Self {
        let one = inverse(self.value);
        let square = times(one, one);
        self.map(one, |s| times([-s[0], -s[1]], square))
    }
}
