//! Peaks of a curve: where they are, how far they stand out, and how much of a curve is noise.

use super::least::{PARAMETERS_MAX, linear};

/// The top part of a peak that tells its place, as a part of how far it stands out.
const TOP: f64 = 0.15;
/// The fewest steps across the top that a curve of the fourth degree is laid through.
const LEANING_MIN: usize = 10;
/// The fewest bends that tell noise from shape.
const BENDS_MIN: usize = 8;
/// How many points to each side tell the noise at one place.
const BESIDE: usize = 24;
/// Of normal noise, the standard deviation over the median of its absolute values.
const PER_MEDIAN: f64 = 1.482_602_218_505_602;

/// A peak of a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Peak {
    /// The row of its highest point.
    pub(crate) row: usize,
    /// Its place, between points.
    pub(crate) at: f64,
    /// Its height there.
    pub(crate) height: f64,
    /// How far it stands above the higher of the two valleys beside it.
    pub(crate) prominence: f64,
}

/// The standard deviation of the noise from one point to the next. Anything that changes slowly does not count.
pub(crate) fn noise(y: &[f64]) -> f64 {
    let mut bends: Vec<f64> = y
        .windows(3)
        .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
        .collect();
    if bends.len() < BENDS_MIN {
        return 0.0;
    }
    let half = bends.len() / 2;
    let (_, middle, _) = bends.select_nth_unstable_by(half, f64::total_cmp);
    *middle * PER_MEDIAN / 6f64.sqrt()
}

/// The noise about `row`: counts have more of it where they are high.
pub(crate) fn noise_at(y: &[f64], row: usize) -> f64 {
    noise(&y[row.saturating_sub(BESIDE)..(row + BESIDE + 1).min(y.len())])
}

/// The peaks of `y` over `x` that stand out by `least` or more, in the order of `x`.
pub(crate) fn find(x: &[f64], y: &[f64], least: f64) -> Vec<Peak> {
    let mut left = lows(y.iter().copied(), |before, here| before <= here);
    let right = lows(y.iter().rev().copied(), |before, here| before < here);
    left.iter_mut()
        .zip(right.iter().rev())
        .for_each(|(l, r)| *l = l.max(*r));
    let out = left.iter().enumerate().filter_map(|(row, low)| {
        let prominence = y[row] - low;
        (prominence > 0.0 && prominence >= least).then(|| top(x, y, row, prominence))
    });
    out.collect()
}

/// For each value the lowest one since a higher one, itself included. `is_under` says which values do not hide what
/// lies before them.
fn lows(y: impl Iterator<Item = f64>, is_under: impl Fn(f64, f64) -> bool) -> Vec<f64> {
    let mut higher: Vec<[f64; 2]> = Vec::new();
    y.map(|here| {
        let mut low = here;
        while let Some([before, its_low]) = higher.pop_if(|[before, _]| is_under(*before, here)) {
            low = low.min(its_low).min(before);
        }
        higher.push([here, low]);
        low
    })
    .collect()
}

/// The peak at `row`, its place from a curve through its top: of the fourth degree where there are points for it, as many
/// peaks lean to one side.
fn top(x: &[f64], y: &[f64], row: usize, prominence: f64) -> Peak {
    let floor = y[row] - TOP * prominence;
    let from = (0..row).rev().take_while(|r| y[*r] > floor).last();
    let to = (row + 1..y.len()).take_while(|r| y[*r] > floor).last();
    // a peak has a lower point at each side
    let (from, to) = (from.unwrap_or(row - 1), to.unwrap_or(row + 1));
    let wide = (x[to] - x[from]).abs();
    let place = |r: usize| (x[r] - x[row]) / wide;
    let terms = if to - from >= LEANING_MIN { 5 } else { 3 };
    let powers = |u: f64| {
        let mut row_of = [0.0; PARAMETERS_MAX];
        let mut power = 1.0;
        for to in &mut row_of[..terms] {
            *to = power;
            power *= u;
        }
        row_of
    };
    let bare = Peak {
        row,
        at: x[row],
        height: y[row],
        prominence,
    };
    let rows = (from..=to).map(|r| (powers(place(r)), y[r]));
    let Some((factors, _)) = linear(terms, rows) else {
        return bare;
    };
    let curve = |u: f64| -> f64 { powers(u).iter().zip(factors).map(|(p, f)| p * f).sum() };
    let ends = [place(from), place(to)];
    let Some(u) = highest(curve, [ends[0].min(ends[1]), ends[0].max(ends[1])]) else {
        return bare;
    };
    Peak {
        at: x[row] + u * wide,
        height: curve(u),
        ..bare
    }
}

/// Where `curve` is highest between two ends; `None` where that is an end.
fn highest(curve: impl Fn(f64) -> f64, [low, high]: [f64; 2]) -> Option<f64> {
    const PARTS: usize = 32;
    let step = (high - low) / PARTS as f64;
    let at = |k: usize| low + step * k as f64;
    let best = (0..=PARTS).max_by(|a, b| curve(at(*a)).total_cmp(&curve(at(*b))))?;
    if best == 0 || best == PARTS {
        return None;
    }
    let (mut from, mut to) = (at(best - 1), at(best + 1));
    for _ in 0..60 {
        let third = (to - from) / 3.0;
        if curve(from + third) < curve(to - third) {
            from += third;
        } else {
            to -= third;
        }
    }
    Some(0.5 * (from + to))
}

/// Where `y` falls to `level` when it is left from `row` towards `end`, between points; `None` where it does not.
pub(crate) fn falls_to(
    x: &[f64],
    y: impl Fn(usize) -> f64,
    [row, end]: [usize; 2],
    level: f64,
) -> Option<f64> {
    let step = |r: usize| if end > row { r + 1 } else { r - 1 };
    let mut here = row;
    while here != end {
        let next = step(here);
        let (a, b) = (y(here), y(next));
        if b <= level {
            let part = if a > b { (a - level) / (a - b) } else { 0.0 };
            return Some(x[here] + (x[next] - x[here]) * part.clamp(0.0, 1.0));
        }
        here = next;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_stand_out_from_the_higher_valley() {
        let y = [0.0, 3.0, 1.0, 5.0, 5.0, 2.0, 4.0, 4.5];
        let x: Vec<f64> = (0..8).map(f64::from).collect();
        let found = find(&x, &y, 0.0);
        let told: Vec<_> = found.iter().map(|p| (p.row, p.prominence)).collect();
        // the end is no peak: nobody knows whether it goes on
        assert_eq!(told, [(1, 2.0), (4, 3.0)]);
        assert!((found[1].at - 3.5).abs() < 0.2, "{}", found[1].at);
        assert_eq!(find(&x, &y, 2.5).len(), 1);
        assert!(find(&[], &[], 0.0).is_empty());
    }

    #[test]
    fn a_top_between_points_is_found() {
        let x: Vec<f64> = (0..60).map(|i| f64::from(i) * 0.1).collect();
        let y: Vec<f64> = x
            .iter()
            .map(|x| libm::exp(-(x - 3.033) * (x - 3.033)))
            .collect();
        let peak = find(&x, &y, 0.5)[0];
        assert!((peak.at - 3.033).abs() < 1e-3, "{}", peak.at);
        assert!((peak.height - 1.0).abs() < 1e-3, "{}", peak.height);
        // one that leans: x²·e^(−x) is highest at 2
        let lean: Vec<f64> = x.iter().map(|x| x * x * libm::exp(-x)).collect();
        let peak = find(&x, &lean, 0.1)[0];
        assert!((peak.at - 2.0).abs() < 2e-3, "{}", peak.at);
        let peak = find(&x, &y, 0.5)[0];
        let half = falls_to(&x, |r| y[r], [peak.row, 59], 0.5).unwrap() - peak.at;
        assert!((half - libm::log(2.0).sqrt()).abs() < 2e-3, "{half}");
    }

    #[test]
    fn noise_is_told_from_a_slope() {
        let y: Vec<f64> = (0..1_000).map(|i| f64::from(i) * 7.0).collect();
        assert!(noise(&y) < 1e-9);
        assert_eq!(noise(&[1.0, 2.0]), 0.0);
        let one: Vec<f64> = (0..100)
            .map(|i| f64::from(i % 2) * if i < 50 { 1.0 } else { 9.0 })
            .collect();
        assert!(noise_at(&one, 80) > 8.0 * noise_at(&one, 20));
    }
}
