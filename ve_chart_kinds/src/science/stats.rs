//! Distributions that judge a fit: normal, chi-square, Student's t.

use libm::{erfc, exp, expm1, lgamma, log, log1p};

/// The share that every interval of this module holds.
const LEVEL: f64 = 0.95;
/// The most terms of a series or a fraction.
const TERMS_MAX: u32 = 10_000;

/// The share of a chi-square distribution of `freedom` degrees above `chi_square`: how often chance alone gives a worse
/// fit.
pub(crate) fn chi_square_above(chi_square: f64, freedom: usize) -> f64 {
    let (a, x) = (freedom as f64 / 2.0, chi_square / 2.0);
    if x <= 0.0 {
        return 1.0;
    }
    let front = exp(a * log(x) - x - lgamma(a));
    if x < a + 1.0 {
        let (mut term, mut sum) = (1.0 / a, 1.0 / a);
        for k in 1..TERMS_MAX {
            term *= x / (a + f64::from(k));
            sum += term;
            if term < sum * 1e-16 {
                break;
            }
        }
        return (1.0 - front * sum).clamp(0.0, 1.0);
    }
    let step = |k: u32| {
        let k = f64::from(k);
        (-k * (k - a), x + 1.0 - a + 2.0 * k)
    };
    (front * fraction(x + 1.0 - a, step)).clamp(0.0, 1.0)
}

/// `1 / (first + a₁ / (b₁ + a₂ / (b₂ + …)))`, by Lentz' way.
fn fraction(first: f64, step: impl Fn(u32) -> (f64, f64)) -> f64 {
    const TINY: f64 = 1e-300;
    let apart = |v: f64| if v.abs() < TINY { TINY } else { v };
    let mut c = 1.0 / TINY;
    let mut d = 1.0 / apart(first);
    let mut out = d;
    for k in 1..TERMS_MAX {
        let (a, b) = step(k);
        d = 1.0 / apart(a * d + b);
        c = apart(b + a / c);
        out *= c * d;
        if (c * d - 1.0).abs() < 1e-15 {
            break;
        }
    }
    out
}

/// The regularized incomplete beta function.
fn beta_share(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - beta_share(b, a, 1.0 - x);
    }
    let front = exp(lgamma(a + b) - lgamma(a) - lgamma(b) + a * log(x) + b * log1p(-x)) / a;
    let step = |k: u32| {
        let m = f64::from(k / 2);
        let over = if k.is_multiple_of(2) {
            m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m))
        } else {
            -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0))
        };
        (over, 1.0)
    };
    front * fraction(1.0, step)
}

/// The share of Student's t beyond `t` standard errors, both sides together. `freedom` is `None` for the normal
/// distribution: errors that are known.
fn beyond(t: f64, freedom: Option<usize>) -> f64 {
    match freedom {
        None => erfc(t * std::f64::consts::FRAC_1_SQRT_2),
        Some(n) => {
            let n = n as f64;
            beta_share(n / 2.0, 0.5, n / (n + t * t))
        }
    }
}

/// How many standard errors hold 95 % of all cases: 1.96 where the errors are known, more where they come from the
/// scatter of few points.
pub(crate) fn coverage(freedom: Option<usize>) -> f64 {
    let (mut low, mut high) = (0.0, 1e3);
    for _ in 0..80 {
        let middle = 0.5 * (low + high);
        if beyond(middle, freedom) > 1.0 - LEVEL {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// Where a normal distribution has the share `p` below it, in standard deviations from its mean.
pub(crate) fn normal_place(p: f64) -> f64 {
    let (mut low, mut high) = (-38.0, 38.0);
    for _ in 0..70 {
        let middle = 0.5 * (low + high);
        if normal_share(middle) < p {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// The share of a normal distribution below `z` standard deviations from its mean.
pub(crate) fn normal_share(z: f64) -> f64 {
    0.5 * erfc(-z * std::f64::consts::FRAC_1_SQRT_2)
}

/// Under which the value `rank`, counted from 1, of `n` even random numbers from 0 to 1 lies in the part `level` of all
/// cases.
pub(crate) fn rank_share(rank: f64, n: f64, level: f64) -> f64 {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if beta_share(rank, n + 1.0 - rank, middle) < level {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// `value` to three digits: a limit is known no better.
pub(crate) fn rough(value: f64) -> f64 {
    // Rust rounds decimals the same on every target
    format!("{value:.2e}").parse().unwrap_or(value)
}

/// `(1 − e^(−x)) / x`, 1 at 0.
pub(crate) fn mean_of_decay(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0 - 0.5 * x
    } else {
        -expm1(-x) / x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chi_square_agrees_with_its_table() {
        // upper 5 % and 1 % points of any table
        for (x, freedom, share) in [
            (3.841_458_820_694_124, 1, 0.05),
            (5.991_464_547_107_979, 2, 0.05),
            (18.307_038_053_275_14, 10, 0.05),
            (6.634_896_601_021_214, 1, 0.01),
            (124.342_113_404_004_1, 100, 0.05),
        ] {
            let got = chi_square_above(x, freedom);
            assert!((got - share).abs() < 1e-10, "{x} of {freedom}: {got}");
        }
        // of 2 degrees it is e^(-x/2)
        assert!((chi_square_above(1.0, 2) - exp(-0.5)).abs() < 1e-14);
        assert_eq!(chi_square_above(0.0, 5), 1.0);
    }

    #[test]
    fn ranks_and_normal_places_agree_with_known_ones() {
        assert!((normal_place(0.975) - 1.959_963_984_540_054).abs() < 1e-12);
        assert!(normal_place(0.5).abs() < 1e-12);
        // the largest of n is under u in uⁿ of all cases, the least of n over u in (1 − u)ⁿ
        assert!((rank_share(5.0, 5.0, 0.5) - libm::pow(0.5, 0.2)).abs() < 1e-12);
        assert!((rank_share(1.0, 5.0, 0.5) - (1.0 - libm::pow(0.5, 0.2))).abs() < 1e-12);
    }

    #[test]
    fn coverage_agrees_with_the_table_of_t() {
        for (freedom, t) in [
            (Some(1), 12.706_204_736),
            (Some(4), 2.776_445_105),
            (Some(10), 2.228_138_852),
            (Some(30), 2.042_272_456),
            (None, 1.959_963_985),
        ] {
            let got = coverage(freedom);
            assert!((got - t).abs() < 1e-8, "{freedom:?}: {got}");
        }
    }
}
