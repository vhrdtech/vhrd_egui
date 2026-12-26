//! Folded stretches of an axis: a pause where nothing happens takes a few points, whatever its length.

use std::sync::Arc;

use crate::data::DataError;
use crate::scale::Span;

/// How wide a folded stretch is drawn, in points.
const WIDTH: f64 = 16.0;

/// Stretches of an axis that are drawn as one short mark each, for [`Axis::folded`](crate::Axis::folded).
#[derive(Clone, Debug, PartialEq)]
pub struct Folds(Arc<[Fold]>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Fold {
    from: f64,
    to: f64,
    /// How much is folded before it.
    before: f64,
}

impl Fold {
    /// Where it starts, counted without what is folded.
    fn open(&self) -> f64 {
        self.from - self.before
    }
}

impl Folds {
    /// The `stretches`, each from a value to a higher one, in order and apart.
    pub fn new(stretches: impl IntoIterator<Item = [f64; 2]>) -> Result<Self, DataError> {
        let mut list: Vec<Fold> = Vec::new();
        let mut before = 0.0;
        for (at, [from, to]) in stretches.into_iter().enumerate() {
            let is_after = list.last().is_none_or(|last| from > last.to);
            if !(is_after && from < to && from.is_finite() && to.is_finite()) {
                return Err(DataError::Fold { at });
            }
            list.push(Fold { from, to, before });
            before += to - from;
        }
        Ok(Self(list.into()))
    }

    /// The stretches.
    pub fn list(&self) -> impl ExactSizeIterator<Item = [f64; 2]> + '_ {
        self.0.iter().map(|f| [f.from, f.to])
    }

    /// How much of `span` is folded.
    pub(crate) fn within(&self, span: Span) -> f64 {
        let open = |v: f64| self.place(v)[0];
        span.hi() - span.lo() - (open(span.hi()) - open(span.lo()))
    }

    /// Where `v` is: its value without what is folded before it, and how many folds are before it. Within a fold the
    /// second number is a part of one.
    fn place(&self, v: f64) -> [f64; 2] {
        let count = self.0.partition_point(|f| f.from <= v);
        let Some(f) = count.checked_sub(1).and_then(|i| self.0.get(i)) else {
            return [v, 0.0];
        };
        let share = ((v - f.from) / (f.to - f.from)).min(1.0);
        [f.open() + (v - f.to).max(0.0), (count - 1) as f64 + share]
    }
}

/// Folds on a placed axis.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Folded {
    folds: Folds,
    /// The place of the low end.
    start: [f64; 2],
    /// Points on screen a step of 1 in the value, and a fold.
    each: [f64; 2],
    /// 1 or −1: which way values grow on screen.
    way: f64,
}

impl Folded {
    /// `folds` on an axis `len` points long over `span`, negative where it runs the other way; `None` where the span has
    /// no fold.
    pub(crate) fn new(folds: &Folds, span: Span, len: f64) -> Option<Self> {
        let (start, end) = (folds.place(span.lo()), folds.place(span.hi()));
        let [open, count] = [end[0] - start[0], end[1] - start[1]];
        if count <= 0.0 || len == 0.0 || !len.is_finite() {
            return None;
        }
        let all = len.abs();
        // many folds give way to what is between them
        let fold = if open > 0.0 {
            WIDTH.min(all / 2.0 / count)
        } else {
            all / count
        };
        let value = if open > 0.0 {
            (all - fold * count) / open
        } else {
            0.0
        };
        Some(Self {
            folds: folds.clone(),
            start,
            each: [value, fold],
            way: len.signum(),
        })
    }

    /// All folds of the axis.
    pub(crate) fn folds(&self) -> &Folds {
        &self.folds
    }

    /// How far `v` is from the low end, in points.
    pub(crate) fn px(&self, v: f64) -> f64 {
        self.way * self.along(self.folds.place(v))
    }

    fn along(&self, [open, count]: [f64; 2]) -> f64 {
        (open - self.start[0]) * self.each[0] + (count - self.start[1]) * self.each[1]
    }

    /// The value `px` points from the low end.
    pub(crate) fn value(&self, px: f64) -> f64 {
        let px = px * self.way;
        let [value, fold] = self.each;
        let list = &self.folds.0;
        let edge = |i: usize| self.along([list[i].open(), i as f64]);
        let (mut lo, mut hi) = (0, list.len());
        while lo < hi {
            let middle = lo.midpoint(hi);
            if edge(middle) <= px {
                lo = middle + 1;
            } else {
                hi = middle;
            }
        }
        let Some(i) = lo.checked_sub(1) else {
            return match list.first() {
                // nothing but folds is shown
                Some(first) if value == 0.0 => first.from,
                _ => self.start[0] + (px + self.start[1] * fold) / value,
            };
        };
        let (f, past) = (&list[i], px - edge(i));
        if past < fold {
            f.from + (f.to - f.from) * past / fold
        } else if value == 0.0 {
            f.to
        } else {
            f.to + (past - fold) / value
        }
    }

    /// How many points a step of 1 in the value is, folds aside.
    pub(crate) fn per_unit(&self) -> f64 {
        self.each[0]
    }

    /// The folds that `span` has a part of.
    pub(crate) fn within(&self, span: Span) -> &[impl Copy + Into<[f64; 2]> + use<>] {
        let list = &self.folds.0;
        let from = list.partition_point(|f| f.to <= span.lo());
        let to = list.partition_point(|f| f.from < span.hi());
        &list[from..to.max(from)]
    }
}

impl From<Fold> for [f64; 2] {
    fn from(f: Fold) -> Self {
        [f.from, f.to]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::{Placed, Scale};

    fn folds() -> Folds {
        Folds::new([[10.0, 1_000.0], [1_010.0, 5_000.0]]).unwrap()
    }

    #[test]
    fn a_folded_axis_rises_and_comes_back() {
        for ends in [[100.0, 432.0], [432.0, 100.0]] {
            let span = Span::new(0.0, 5_010.0).unwrap();
            let axis = Placed::folded(Scale::Linear, span, ends, Some(&folds())).unwrap();
            assert_eq!(axis.ends(), ends);
            // 332 points less two folds of 16 for 30 values
            let step = (axis.px(1.0).unwrap() - axis.px(0.0).unwrap()).abs();
            assert!((step - 10.0).abs() < 1e-9, "{step}");
            let mut before = f64::NEG_INFINITY;
            for v in [
                -5.0, 0.0, 9.0, 10.0, 500.0, 1_000.0, 1_005.0, 1_010.0, 4_000.0, 5_000.0, 5_009.0,
                6_000.0,
            ] {
                let px = axis.px(v).unwrap();
                let along = (px - ends[0]) * (ends[1] - ends[0]).signum();
                assert!(along > before, "{v}");
                before = along;
                assert!(
                    (axis.value(px) - v).abs() < 1e-6,
                    "{v} from {}",
                    axis.value(px)
                );
            }
        }
    }

    #[test]
    fn an_axis_within_a_fold_or_without_one_is_an_axis() {
        let place = |lo, hi| {
            let span = Span::new(lo, hi).unwrap();
            Placed::folded(Scale::Linear, span, [0.0, 100.0], Some(&folds())).unwrap()
        };
        let within = place(20.0, 30.0);
        assert!((within.px(25.0).unwrap() - 50.0).abs() < 1e-6);
        assert!((within.value(50.0) - 25.0).abs() < 1e-6);
        assert_eq!(place(0.0, 10.0).px(5.0), Some(50.0));
        assert_eq!(place(6_000.0, 6_010.0).px(6_005.0), Some(50.0));
    }

    #[test]
    fn folds_are_in_order_and_apart() {
        assert_eq!(
            Folds::new([[0.0, 1.0], [1.0, 2.0]]),
            Err(DataError::Fold { at: 1 })
        );
        assert!(Folds::new([[2.0, 1.0]]).is_err());
        assert!(Folds::new([[0.0, f64::INFINITY]]).is_err());
    }
}
