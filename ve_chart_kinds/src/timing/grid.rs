//! The clock that edges belong to: one period for all, and a start for each run of them.

use std::ops::Range;

use super::TimingError;
use super::stats::{BLOCKS, ERROR_FROM, blocks, median};
use crate::Value;

/// How far an edge may be from a whole number of periods after the one before.
const OFF_MAX: f64 = 0.4;
/// Up to this many periods an interval helps to find the period.
const SHORT: f64 = 4.5;

/// Edges on their clock.
pub(super) struct Fit {
    /// The period.
    pub(super) period: Value,
    /// The runs of edges between pauses. The clock starts anew in each.
    pub(super) runs: Vec<Range<usize>>,
    /// Which period of its run each edge is in, from 0.
    pub(super) index: Vec<f64>,
    /// How much later than its place each edge comes.
    pub(super) late: Vec<f64>,
    /// The digits the times have: what is less is rounding.
    pub(super) resolution: f64,
}

/// Checks that every edge is a number and later than the one before.
pub(super) fn check_order(edges: &[f64]) -> Result<(), TimingError> {
    if let Some(at) = edges.iter().position(|t| !t.is_finite()) {
        return Err(TimingError::NotFinite { at });
    }
    match edges.windows(2).position(|w| w[1] <= w[0]) {
        Some(at) => Err(TimingError::Order { at: at + 1 }),
        None => Ok(()),
    }
}

/// The straight line through `edges` over their periods, by least squares. `near` is about the period; without it
/// edges mostly come one a period. After more than `pause` periods without an edge the clock starts anew.
pub(super) fn fit(edges: &[f64], near: Option<f64>, pause: f64) -> Result<Fit, TimingError> {
    check_order(edges)?;
    let few = TimingError::TooFew {
        what: "edges",
        got: edges.len(),
        want: 4,
    };
    if edges.len() < 4 {
        return Err(few);
    }
    let steps = || edges.windows(2).map(|w| w[1] - w[0]);
    let about = near.or_else(|| median(steps())).ok_or(few.clone())?;
    if !(about.is_finite() && about > 0.0) {
        return Err(TimingError::Setting("the period is not above 0"));
    }
    if !(pause.is_finite() && pause >= 1.0) {
        return Err(TimingError::Setting("a pause is under one period"));
    }
    let farthest = edges[0].abs().max(edges[edges.len() - 1].abs());
    let resolution = 4.0 * f64::EPSILON * farthest;
    if resolution > about * 0.01 {
        return Err(TimingError::Resolution);
    }
    let period = closer(steps(), about);

    let (runs, index) = count(edges, period, pause)?;

    // each run about its own middle, so that all of them share the slope
    let mut middles = Vec::with_capacity(runs.len());
    let (mut over, mut under) = (0.0, 0.0);
    for run in &runs {
        let len = run.len() as f64;
        let first = edges[run.start];
        let n = index[run.clone()].iter().sum::<f64>() / len;
        let t = edges[run.clone()].iter().map(|t| t - first).sum::<f64>() / len;
        for i in run.clone() {
            over += (index[i] - n) * (edges[i] - first - t);
            under += (index[i] - n) * (index[i] - n);
        }
        middles.push([n, t]);
    }
    if under == 0.0 || edges.len() < runs.len() + 2 {
        return Err(TimingError::TooFew {
            what: "edges between pauses",
            got: edges.len() / runs.len(),
            want: 4,
        });
    }
    let period = over / under;
    let mut late = Vec::with_capacity(edges.len());
    let mut pulls = Vec::with_capacity(edges.len());
    for (run, [n, t]) in runs.iter().zip(&middles) {
        for i in run.clone() {
            let e = edges[i] - edges[run.start] - t - period * (index[i] - n);
            late.push(e);
            pulls.push(e * (index[i] - n) / under);
        }
    }
    let error = (edges.len() >= ERROR_FROM).then(|| {
        let count = BLOCKS as f64;
        let squares: f64 = blocks(pulls.len())
            .map(|rows| pulls[rows].iter().sum::<f64>())
            .map(|sum| sum * sum)
            .sum();
        (squares * count / (count - 1.0)).sqrt()
    });
    Ok(Fit {
        period: Value {
            value: period,
            error,
        },
        runs,
        index,
        late,
        resolution,
    })
}

/// The runs of `edges` between pauses, and which period of its run each edge is in.
fn count(
    edges: &[f64],
    period: f64, // spirit-level: allow(C0033) seconds, in the plain numbers of a chart's columns
    pause: f64,
) -> Result<(Vec<Range<usize>>, Vec<f64>), TimingError> {
    let mut runs = Vec::new();
    let mut index = vec![0.0];
    let mut from = 0;
    for (i, step) in edges.windows(2).map(|w| w[1] - w[0]).enumerate() {
        let periods = step / period;
        if periods > pause {
            runs.push(from..i + 1);
            from = i + 1;
            index.push(0.0);
            continue;
        }
        let whole = periods.round();
        if whole < 1.0 || (periods - whole).abs() > OFF_MAX {
            return Err(TimingError::OffGrid { at: i + 1, periods });
        }
        index.push(index[i] + whole);
    }
    runs.push(from..edges.len());
    Ok((runs, index))
}

/// The mean period over the short steps, which `about` counts safely.
fn closer(steps: impl Iterator<Item = f64>, about: f64) -> f64 {
    let (time, count) = steps
        .filter(|step| step / about < SHORT)
        .map(|step| (step, (step / about).round()))
        .filter(|(_, whole)| *whole >= 1.0)
        .fold((0.0, 0.0), |(t, n), (step, whole)| (t + step, n + whole));
    if count > 0.0 { time / count } else { about }
}
