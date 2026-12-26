//! Many boxes, with the bounds of ever larger groups of them.

use std::sync::Arc;

use super::Extent;

/// How many boxes or groups are in a group.
const GROUP: usize = 4;

/// Filled boxes, two corners each: the frames of a bus, the tasks of a plan.
///
/// They keep the bounds of groups that lie at one height beside each other, so that a frame reads about as many as it has
/// pixels.
#[derive(Clone, Debug)]
pub struct Boxes(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    /// As they were given.
    list: Vec<[[f64; 2]; 2]>,
    /// Their rows by height, then from left to right; without those that are not finite.
    order: Vec<usize>,
    /// Groups of boxes, then groups of those, until there is one.
    levels: Vec<Vec<Hull>>,
    extent: [Extent; 2],
}

/// What a group of boxes covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hull {
    pub(crate) lo: [f64; 2],
    pub(crate) hi: [f64; 2],
    /// Whether all of them have the same lower and upper side.
    pub(crate) is_lane: bool,
}

impl Hull {
    fn of([a, b]: [[f64; 2]; 2]) -> Self {
        Self {
            lo: [a[0].min(b[0]), a[1].min(b[1])],
            hi: [a[0].max(b[0]), a[1].max(b[1])],
            is_lane: true,
        }
    }

    fn join(self, other: Self) -> Self {
        let is_one = self.lo[1] == other.lo[1] && self.hi[1] == other.hi[1];
        let ends =
            |f: fn(f64, f64) -> f64, a: [f64; 2], b: [f64; 2]| [f(a[0], b[0]), f(a[1], b[1])];
        Self {
            lo: ends(f64::min, self.lo, other.lo),
            hi: ends(f64::max, self.hi, other.hi),
            is_lane: self.is_lane && other.is_lane && is_one,
        }
    }
}

impl PartialEq for Boxes {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.list == other.0.list
    }
}

impl From<Vec<[[f64; 2]; 2]>> for Boxes {
    fn from(list: Vec<[[f64; 2]; 2]>) -> Self {
        Self::new(list)
    }
}

impl Boxes {
    /// The boxes of `list`, each between two opposite corners. One that is not finite is not drawn.
    pub fn new(list: Vec<[[f64; 2]; 2]>) -> Self {
        let is_there = |row: &usize| list[*row].iter().flatten().all(|v| v.is_finite());
        let mut order: Vec<usize> = (0..list.len()).filter(is_there).collect();
        let key = |row: &usize| {
            let hull = Hull::of(list[*row]);
            [hull.lo[1], hull.hi[1], hull.lo[0]]
        };
        order.sort_by(|a, b| {
            let (a, b) = (key(a), key(b));
            let by = |i: usize| a[i].total_cmp(&b[i]);
            by(0).then(by(1)).then(by(2))
        });
        let join = |all: &[Hull]| all.iter().copied().reduce(Hull::join);
        let hulls: Vec<Hull> = order.iter().map(|row| Hull::of(list[*row])).collect();
        let mut extent = [Extent::default(); 2];
        for hull in &hulls {
            for (i, extent) in extent.iter_mut().enumerate() {
                extent.add(hull.lo[i]);
                extent.add(hull.hi[i]);
            }
        }
        let mut levels: Vec<Vec<Hull>> = vec![hulls.chunks(GROUP).filter_map(join).collect()];
        while let Some(last) = levels.last()
            && last.len() > 1
        {
            let next = last.chunks(GROUP).filter_map(join).collect();
            levels.push(next);
        }
        Self(Arc::new(Inner {
            list,
            order,
            levels,
            extent,
        }))
    }

    /// The boxes as they were given.
    pub fn list(&self) -> &[[[f64; 2]; 2]] {
        &self.0.list
    }

    /// What they cover, x and y.
    pub(crate) fn extent(&self) -> [Extent; 2] {
        self.0.extent
    }

    /// How many levels of groups there are.
    pub(crate) fn depth(&self) -> usize {
        self.0.levels.len()
    }

    /// What group `at` of `level` covers; `None` past the last.
    pub(crate) fn hull(&self, level: usize, at: usize) -> Option<&Hull> {
        self.0.levels.get(level)?.get(at)
    }

    /// The groups within group `at` of `level`, one level down.
    pub(crate) fn under(at: usize) -> std::ops::Range<usize> {
        at * GROUP..(at + 1) * GROUP
    }

    /// The rows in group `at` of `level`.
    pub(crate) fn rows(&self, level: usize, at: usize) -> &[usize] {
        let len = GROUP.pow(level as u32 + 1);
        let order = &self.0.order;
        &order[(at * len).min(order.len())..((at + 1) * len).min(order.len())]
    }

    /// What box `row` covers.
    pub(crate) fn one(&self, row: usize) -> Hull {
        Hull::of(self.0.list[row])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_cover_their_boxes_and_lanes_stay_apart() {
        let list = (0..1_000).map(|i| {
            let (x, y) = (f64::from(i / 2), f64::from(i % 2));
            [[x + 0.5, y], [x, y + 0.5]]
        });
        let mut list: Vec<_> = list.collect();
        list[3][0][0] = f64::NAN;
        let boxes = Boxes::new(list);
        assert_eq!(boxes.depth(), 5);
        let mut count = 0;
        for at in 0.. {
            let Some(hull) = boxes.hull(0, at) else { break };
            for row in boxes.rows(0, at) {
                let one = boxes.one(*row);
                assert!((0..2).all(|i| hull.lo[i] <= one.lo[i] && one.hi[i] <= hull.hi[i]));
                count += 1;
            }
        }
        assert_eq!(count, 999, "the one that is not finite is left out");
        assert!(boxes.hull(3, 0).unwrap().is_lane && !boxes.hull(4, 0).unwrap().is_lane);
        let [x, y] = boxes.extent();
        assert_eq!([x.lo, x.hi, y.lo, y.hi], [0.0, 499.5, 0.0, 1.5]);
        assert_eq!(Boxes::new(vec![]).depth(), 1);
    }
}
