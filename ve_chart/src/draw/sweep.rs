//! The rows of a sorted column that fall into each pixel of an axis.

use std::ops::Range;

use crate::data::{Order, RADIX, Series};
use crate::scale::Placed;

/// The pixels of an axis in the order of the rows.
#[derive(Clone)]
pub(crate) struct Sweep<'a> {
    series: &'a Series,
    order: Order,
    axis: Placed,
    /// Where the first pixel starts.
    start: f64,
    /// From one pixel to the next, negative where the rows run the other way.
    step: f64,
    count: u32,
}

impl<'a> Sweep<'a> {
    /// The pixels between `ends` on screen, `pixels` a point; `None` for a series whose x is not sorted.
    pub(crate) fn new(
        series: &'a Series,
        axis: Placed,
        ends: [f64; 2],
        pixels: f64,
    ) -> Option<Self> {
        let [low, high] = axis.ends();
        let order = series.levels().order();
        let is_forward = match order {
            Order::Rising => low < high,
            Order::Falling => low > high,
            Order::Free => return None,
        };
        let (from, to) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        Some(Self {
            series,
            order,
            axis,
            start: if is_forward { from } else { to },
            step: if is_forward {
                1.0 / pixels
            } else {
                -1.0 / pixels
            },
            count: ((to - from) * pixels).ceil().clamp(1.0, 65_536.0) as u32,
        })
    }

    /// How many pixels there are.
    pub(crate) fn count(&self) -> usize {
        self.count as usize
    }

    /// The rows between the ends.
    pub(crate) fn rows(&self) -> Range<usize> {
        let all = 0..self.series.x().len();
        let first = self.first_from(0, all.clone(), 1);
        let last = self.first_past(self.count, first..all.end, 1);
        first..last.max(first)
    }

    /// The rows of `run`, which is within [`Self::rows`], pixel by pixel with the middle of each; pixels without a row
    /// are left out.
    pub(crate) fn pixels(
        &self,
        run: Range<usize>,
    ) -> impl Iterator<Item = (f64, Range<usize>)> + 'a {
        let sweep = self.clone();
        let first = self
            .axis
            .px(self.series.x().at(run.start))
            .unwrap_or(self.start);
        let mut k = ((first - self.start) / self.step)
            .floor()
            .clamp(0.0, f64::from(self.count)) as u32;
        let mut from = run.start;
        let mut hint = 1;
        std::iter::from_fn(move || {
            while from < run.end {
                let middle = sweep.start + (f64::from(k) + 0.5) * sweep.step;
                k += 1;
                let to = if k >= sweep.count {
                    run.end
                } else {
                    sweep.first_from(k, from..run.end, hint)
                };
                if to > from {
                    let rows = from..to;
                    hint = rows.len();
                    from = to;
                    return Some((middle, rows));
                }
            }
            None
        })
    }

    fn edge(&self, k: u32) -> f64 {
        self.axis.value(self.start + f64::from(k) * self.step)
    }

    /// The first of `rows` at or after the start of pixel `k`, looked for about `hint` rows on.
    fn first_from(&self, k: u32, rows: Range<usize>, hint: usize) -> usize {
        let v = self.edge(k);
        match self.order {
            Order::Falling => self.first(rows, hint, |x| x <= v),
            _ => self.first(rows, hint, |x| x >= v),
        }
    }

    /// The first of `rows` past the start of pixel `k`.
    fn first_past(&self, k: u32, rows: Range<usize>, hint: usize) -> usize {
        let v = self.edge(k);
        match self.order {
            Order::Falling => self.first(rows, hint, |x| x < v),
            _ => self.first(rows, hint, |x| x > v),
        }
    }

    /// The first of `rows` that `is_there`, which holds for all after it, on the [`power`] of a pixel. Widens its steps
    /// from the hint, so that the next pixel of even samples costs a few reads.
    fn first(&self, rows: Range<usize>, hint: usize, is_there: impl Fn(f64) -> bool) -> usize {
        let power = power(hint);
        let grain = RADIX.pow(power);
        let at = |k: usize| {
            is_there(
                self.series
                    .levels()
                    .x_at(self.series.x(), power as usize, k),
            )
        };
        let (mut lo, mut hi) = (rows.start.div_ceil(grain), rows.end.div_ceil(grain));
        let guess = lo.saturating_add(hint / grain).min(hi);
        let mut step = (hint / grain / 64).max(1);
        if guess == hi || at(guess) {
            hi = guess;
            while hi > lo && hi - lo > step {
                if !at(hi - step) {
                    lo = hi - step + 1;
                    break;
                }
                hi -= step;
                step *= 2;
            }
        } else {
            lo = guess + 1;
            while lo < hi && hi - lo > step {
                if at(lo + step) {
                    hi = lo + step;
                    break;
                }
                lo += step + 1;
                step *= 2;
            }
        }
        while lo < hi {
            let middle = lo.midpoint(hi);
            if at(middle) {
                hi = middle;
            } else {
                lo = middle + 1;
            }
        }
        (lo * grain).min(rows.end)
    }
}

/// What the ends of a pixel of about `rows` rows are rounded to: whole nodes of the extremes, at most an eighth of the
/// pixel. As the power of [`RADIX`].
fn power(rows: usize) -> u32 {
    (rows / 8).checked_ilog(RADIX).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Column;
    use crate::scale::{Scale, Span};

    #[test]
    fn every_row_falls_into_its_own_pixel() {
        let x: Vec<f64> = (0..20_000)
            .map(|i| f64::from(i) * f64::from(i) / 4e5)
            .collect();
        let falling: Column = x.iter().rev().copied().collect();
        let rising = Column::from(x);
        for (column, order) in [(rising, Order::Rising), (falling, Order::Falling)] {
            let s = Series::new(column.clone(), column.clone()).unwrap();
            for ends in [[10.0, 110.0], [110.0, 10.0]] {
                let axis =
                    Placed::new(Scale::Linear, Span::new(100.0, 700.0).unwrap(), ends).unwrap();
                let sweep = Sweep::new(&s, axis.clone(), ends, 2.0).unwrap();
                let rows = sweep.rows();
                let inside = (0..column.len()).filter(|r| axis.span().holds(column.at(*r)));
                assert_eq!(rows.len(), inside.count(), "{order:?} {ends:?}");
                let mut next = rows.start;
                for (middle, part) in sweep.pixels(rows.clone()) {
                    assert_eq!(part.start, next);
                    next = part.end;
                    for row in [part.start, part.end - 1] {
                        let px = axis.px(column.at(row)).unwrap();
                        assert!(
                            (px - middle).abs() < 0.32,
                            "{px} in the pixel about {middle}"
                        );
                    }
                }
                assert_eq!(next, rows.end);
            }
        }
    }
}
