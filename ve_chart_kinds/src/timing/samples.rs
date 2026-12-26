//! Samples of a signal of two levels: its levels, and when it goes from one to the other.

use super::TimingError;

/// How far past the threshold a signal must go to have changed its level, as a share of their distance. Noise at the
/// threshold is then no edge.
const PAST: f64 = 0.1;
/// How many of their own deviations the levels must lie apart. Noise alone, cut in the middle, has 2.7.
const APART: f64 = 3.0;

/// Even samples.
#[derive(Clone, Copy)]
pub(super) struct Samples<'a> {
    pub(super) start: f64,
    pub(super) step: f64,
    pub(super) values: &'a [f64],
}

impl Samples<'_> {
    /// Which sample `t` falls on, with a fraction.
    pub(super) fn place(&self, t: f64) -> f64 {
        (t - self.start) / self.step
    }

    /// The moment of sample `row`.
    pub(super) fn time(&self, row: usize) -> f64 {
        self.start + self.step * row as f64
    }

    /// The value at `t` on the straight line between two samples; `None` outside, and beside a missing one.
    pub(super) fn at(&self, t: f64) -> Option<f64> {
        let place = self.place(t);
        // a bit that ends on the last sample may miss it by rounding
        let last = self.values.len() as f64 - 1.0;
        if !(place > -1e-6 && place < last + 1e-6) {
            return None;
        }
        let place = place.clamp(0.0, last);
        let row = place as usize;
        let part = place - row as f64;
        let a = self.values[row];
        let v = if part > 0.0 {
            a + (self.values[row + 1] - a) * part
        } else {
            a
        };
        v.is_finite().then_some(v)
    }

    /// The rows strictly between two moments.
    pub(super) fn between(&self, from: f64, to: f64) -> std::ops::Range<usize> {
        let first = (self.place(from).floor() + 1.0).max(0.0) as usize;
        let end = self.place(to).ceil().max(0.0) as usize;
        first..end.min(self.values.len()).max(first)
    }
}

/// The mean of the values under and above the threshold, and the threshold: midway unless `given`.
pub(super) fn levels(values: &[f64], given: Option<f64>) -> Result<[f64; 3], TimingError> {
    let finite = || values.iter().copied().filter(|v| v.is_finite());
    let low = finite().fold(f64::INFINITY, f64::min);
    let high = finite().fold(f64::NEG_INFINITY, f64::max);
    if low.partial_cmp(&high) != Some(std::cmp::Ordering::Less) {
        return Err(TimingError::OneLevel);
    }
    let mut threshold = given.unwrap_or(f64::midpoint(low, high));
    let mut found = [low, high];
    for _ in 0..50 {
        // count, sum and sum of squares of each side
        let mut sides = [[0.0f64; 3]; 2];
        for v in finite() {
            let side = &mut sides[usize::from(v > threshold)];
            let d = v - low;
            side[0] += 1.0;
            side[1] += d;
            side[2] += d * d;
        }
        if sides.iter().any(|s| s[0] == 0.0) {
            return Err(TimingError::OneLevel);
        }
        found = sides.map(|s| low + s[1] / s[0]);
        let next = f64::midpoint(found[0], found[1]);
        let is_done = given.is_some() || (next - threshold).abs() <= (high - low) * 1e-9;
        if is_done {
            let deviations = sides.map(|s| {
                (s[2] / s[0] - (s[1] / s[0]) * (s[1] / s[0]))
                    .max(0.0)
                    .sqrt()
            });
            let widest = deviations[0].max(deviations[1]);
            if found[1] - found[0] < APART * widest {
                return Err(TimingError::OneLevel);
            }
            break;
        }
        threshold = next;
    }
    Ok([found[0], found[1], threshold])
}

/// When the signal crosses the threshold on its way from one level to the other. Where noise makes it cross more than
/// once on the way, the middle between the first and the last time.
pub(super) fn crossings(samples: &Samples<'_>, [low, high, threshold]: [f64; 3]) -> Vec<f64> {
    let past = PAST * (high - low);
    let mut found = Vec::new();
    // the level it came from, and the first and last crossing since
    let mut level: Option<bool> = None;
    let mut seen: Option<[f64; 2]> = None;
    let mut before = f64::NAN;
    for (row, v) in samples.values.iter().copied().enumerate() {
        if !v.is_finite() {
            (level, seen, before) = (None, None, f64::NAN);
            continue;
        }
        if before.is_finite() && (before > threshold) != (v > threshold) {
            let part = (threshold - before) / (v - before);
            let t = samples.time(row - 1) + part * samples.step;
            seen = Some([seen.map_or(t, |s| s[0]), t]);
        }
        before = v;
        if (v - threshold).abs() < past {
            continue;
        }
        let is_high = v > threshold;
        if level.is_some_and(|from| from != is_high)
            && let Some([first, last]) = seen
        {
            found.push(f64::midpoint(first, last));
        }
        (level, seen) = (Some(is_high), None);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_edge_with_noise_is_one_edge() {
        let values = [0.0, 0.0, 0.45, 0.55, 0.45, 0.55, 1.0, 1.0, 0.0];
        let samples = Samples {
            start: 10.0,
            step: 1.0,
            values: &values,
        };
        // up between 12.5 and 14.5, down at 17.5
        let found = crossings(&samples, [0.0, 1.0, 0.5]);
        assert_eq!(found.len(), 2);
        assert!((found[0] - 13.5).abs() < 1e-12);
        assert!((found[1] - 17.5).abs() < 1e-12);
    }

    #[test]
    fn a_missing_sample_hides_its_edge() {
        let values = [0.0, 0.0, f64::NAN, 1.0, 1.0, 0.0];
        let samples = Samples {
            start: 0.0,
            step: 1.0,
            values: &values,
        };
        assert_eq!(crossings(&samples, [0.0, 1.0, 0.5]), [4.5]);
        assert_eq!(samples.at(1.5), None);
        assert_eq!(samples.at(5.0), Some(0.0));
        assert_eq!(samples.at(5.5), None);
    }
}
