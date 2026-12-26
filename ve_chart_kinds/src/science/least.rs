//! Least squares: the parameters with which a curve lies closest to its points, and how sure they are.
//!
//! The way of Levenberg and Marquardt on an orthogonal factor, which keeps the digits that normal equations lose. The
//! variance of a point may follow from the curve itself: with that of a count, the solution is the one of greatest
//! likelihood, right for few counts too, where weights from the counts themselves pull a fit down.

use libm::hypot;

/// The most parameters of a curve.
pub(crate) const PARAMETERS_MAX: usize = 7;
/// A row of an orthogonal factor: the parameters and what is left over.
const WIDE: usize = PARAMETERS_MAX + 1;
const STEPS_MAX: u32 = 500;
/// A direction shorter than this part of its column says nothing about its parameter.
const DETERMINED_MIN: f64 = 1e-11;

/// Points and a curve through them.
pub(crate) trait Curve {
    /// How many parameters it has.
    fn parameters(&self) -> usize;
    /// How many points it has.
    fn rows(&self) -> usize;
    /// The measured value of `row`.
    fn measured(&self, row: usize) -> f64;
    /// The value of the curve at `row` for `p`, and into `slopes` its change with each parameter.
    fn at(&self, row: usize, p: &[f64], slopes: &mut [f64]) -> f64;
    /// The variance of `row` where the curve has `value` there.
    fn variance(&self, row: usize, value: f64) -> f64;
}

/// Why no solution was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unsolved {
    /// Fewer points than parameters.
    TooFew,
    /// The steps came to no rest.
    NoRest,
    /// The points say nothing about this parameter.
    Undetermined(usize),
}

/// The solution.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Solved {
    pub(crate) p: Vec<f64>,
    /// The inverse of the factor, by rows: the covariance is it times its transpose.
    inverse: Vec<[f64; PARAMETERS_MAX]>,
    /// The squares of what is left over, each by its variance.
    pub(crate) chi_square: f64,
    /// Points less parameters.
    pub(crate) freedom: usize,
}

impl Solved {
    /// The standard error of a value that changes by `slopes` with the parameters.
    pub(crate) fn error_of(&self, slopes: &[f64]) -> f64 {
        let n = self.p.len();
        let of = |column: usize| {
            (0..=column)
                .map(|row| slopes[row] * self.inverse[row][column])
                .sum::<f64>()
        };
        (0..n).map(|c| of(c) * of(c)).sum::<f64>().sqrt()
    }

    /// The standard error of parameter `k`.
    pub(crate) fn error(&self, k: usize) -> f64 {
        let mut slopes = [0.0; PARAMETERS_MAX];
        slopes[k] = 1.0;
        self.error_of(&slopes)
    }

    /// With the errors that the scatter of the points gives, for points whose own errors nobody knows. `None` where no
    /// point is left over to tell it.
    pub(crate) fn by_scatter(mut self) -> Option<Self> {
        if self.freedom == 0 {
            return None;
        }
        let scatter = (self.chi_square / self.freedom as f64).sqrt();
        self.inverse
            .iter_mut()
            .flatten()
            .for_each(|v| *v *= scatter);
        Some(self)
    }
}

/// An upper triangle that takes in rows one by one.
#[derive(Clone, Copy)]
struct Factor([[f64; WIDE]; WIDE]);

impl Factor {
    fn new() -> Self {
        Self([[0.0; WIDE]; WIDE])
    }

    /// Takes in `row`, whose place `n` is the measured value.
    fn take(&mut self, row: &mut [f64; WIDE], n: usize) {
        for k in 0..=n {
            if row[k] == 0.0 {
                continue;
            }
            let own = self.0[k][k];
            let long = hypot(own, row[k]);
            let (c, s) = (own / long, row[k] / long);
            for j in k..=n {
                let (a, b) = (self.0[k][j], row[j]);
                self.0[k][j] = c * a + s * b;
                row[j] = c * b - s * a;
            }
        }
    }

    /// How long column `k` is.
    fn column(&self, k: usize) -> f64 {
        (0..=k).fold(0.0, |sum, i| hypot(sum, self.0[i][k]))
    }

    /// The first parameter about which the rows say nothing.
    fn undetermined(&self, n: usize) -> Option<usize> {
        (0..n).find(|k| {
            let long = self.column(*k);
            // not finite counts as nothing said
            !long.is_finite() || self.0[*k][*k].abs() <= long * DETERMINED_MIN
        })
    }

    fn solution(&self, n: usize) -> [f64; PARAMETERS_MAX] {
        let mut out = [0.0; PARAMETERS_MAX];
        for k in (0..n).rev() {
            let known: f64 = (k + 1..n).map(|j| self.0[k][j] * out[j]).sum();
            out[k] = (self.0[k][n] - known) / self.0[k][k];
        }
        out
    }

    fn inverse(&self, n: usize) -> Vec<[f64; PARAMETERS_MAX]> {
        let mut out = vec![[0.0; PARAMETERS_MAX]; n];
        for column in 0..n {
            for row in (0..=column).rev() {
                let unit = if row == column { 1.0 } else { 0.0 };
                let known: f64 = (row + 1..=column)
                    .map(|j| self.0[row][j] * out[j][column])
                    .sum();
                out[row][column] = (unit - known) / self.0[row][row];
            }
        }
        out
    }
}

/// The factors of a sum of known curves that lie closest to `rows` of their values and the measured one, each by its
/// weight, and the squares left over. `None` where the rows do not tell them.
pub(crate) fn linear(
    n: usize,
    rows: impl Iterator<Item = ([f64; PARAMETERS_MAX], f64)>,
) -> Option<([f64; PARAMETERS_MAX], f64)> {
    let mut factor = Factor::new();
    for (values, measured) in rows {
        let mut row = [0.0; WIDE];
        row[..n].copy_from_slice(&values[..n]);
        row[n] = measured;
        factor.take(&mut row, n);
    }
    let left = factor.0[n][n] * factor.0[n][n];
    (factor.undetermined(n).is_none() && left.is_finite()).then(|| (factor.solution(n), left))
}

/// Finds the parameters from `start` on.
pub(crate) fn solve(curve: &impl Curve, start: &[f64]) -> Result<Solved, Unsolved> {
    let (n, rows) = (curve.parameters(), curve.rows());
    if rows < n {
        return Err(Unsolved::TooFew);
    }
    let mut p = start.to_vec();
    let mut variances = vec![0.0; rows];
    let mut damping = 0.0;
    for _ in 0..STEPS_MAX {
        let (factor, sum, size) = take_all(curve, &p, &mut variances).ok_or(Unsolved::NoRest)?;
        // what a full step would win
        let win: f64 = (0..n).map(|k| factor.0[k][n] * factor.0[k][n]).sum();
        let is_near = win <= sum * 1e-15 + size * 1e-29;
        let mut stepped = None;
        while damping < 1e12 {
            let delta = damped(&factor, n, damping);
            let next: Vec<f64> = p.iter().zip(delta).map(|(p, d)| p + d).collect();
            let is_better = squares(curve, &next, &variances).is_some_and(|new| new <= sum);
            if is_better {
                damping = if damping < 1e-6 { 0.0 } else { damping / 10.0 };
                stepped = Some(next);
                break;
            }
            if is_near {
                break;
            }
            damping = (damping * 10.0).max(1e-4);
        }
        let is_stuck = stepped.is_none();
        p = stepped.unwrap_or(p);
        if is_near || is_stuck {
            // stuck above the rounding, but where a full step wins nothing that counts
            if !is_near && win > sum * 1e-9 {
                return Err(Unsolved::NoRest);
            }
            return finish(curve, p, &mut variances);
        }
    }
    Err(Unsolved::NoRest)
}

fn finish(curve: &impl Curve, p: Vec<f64>, variances: &mut [f64]) -> Result<Solved, Unsolved> {
    let n = p.len();
    let (factor, chi_square, _) = take_all(curve, &p, variances).ok_or(Unsolved::NoRest)?;
    if let Some(k) = factor.undetermined(n) {
        return Err(Unsolved::Undetermined(k));
    }
    Ok(Solved {
        inverse: factor.inverse(n),
        p,
        chi_square,
        freedom: variances.len() - n,
    })
}

/// Whether `v` can be the variance of a point: a curve of counts under 0 has none.
fn is_variance(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

/// The factor of all rows at `p`, the squares left over, and the squares of the measured values; the variances go to
/// `variances`. `None` where the curve has no value.
fn take_all(curve: &impl Curve, p: &[f64], variances: &mut [f64]) -> Option<(Factor, f64, f64)> {
    let n = p.len();
    let mut factor = Factor::new();
    let (mut sum, mut size) = (0.0, 0.0);
    for (row, variance) in variances.iter_mut().enumerate() {
        let mut slopes = [0.0; WIDE];
        let value = curve.at(row, p, &mut slopes[..n]);
        *variance = curve.variance(row, value);
        if !is_variance(*variance) {
            return None;
        }
        let weight = 1.0 / variance.sqrt();
        slopes[..n].iter_mut().for_each(|s| *s *= weight);
        let measured = curve.measured(row);
        slopes[n] = (measured - value) * weight;
        sum += slopes[n] * slopes[n];
        size += measured * measured * weight * weight;
        factor.take(&mut slopes, n);
    }
    (sum.is_finite() && size.is_finite()).then_some((factor, sum, size))
}

/// The squares left over at `p`, by the `variances` of a place before; `None` where the curve has no value there.
fn squares(curve: &impl Curve, p: &[f64], variances: &[f64]) -> Option<f64> {
    let mut slopes = [0.0; PARAMETERS_MAX];
    let mut sum = 0.0;
    for (row, variance) in variances.iter().enumerate() {
        let value = curve.at(row, p, &mut slopes[..p.len()]);
        if !is_variance(curve.variance(row, value)) {
            return None;
        }
        let left = curve.measured(row) - value;
        sum += left * left / variance;
    }
    sum.is_finite().then_some(sum)
}

/// The step with `damping`, which keeps it short along each parameter.
fn damped(factor: &Factor, n: usize, damping: f64) -> [f64; PARAMETERS_MAX] {
    let mut factor_damped = *factor;
    for k in 0..n {
        let mut row = [0.0; WIDE];
        row[k] = damping.sqrt() * factor.column(k);
        factor_damped.take(&mut row, n);
    }
    factor_damped.solution(n)
}
