//! The lowest and highest value of any stretch of rows without reading them all: extremes of 16 rows, of 16 of those,
//! and so on. This is what makes a frame cost by its pixels.

use std::ops::Range;

use super::Column;

/// How many rows, or nodes of the level below, a node holds.
pub(crate) const RADIX: usize = 16;

/// The lowest and the highest of some values, and whether one of them is missing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Extremes {
    pub(crate) lo: f64,
    pub(crate) hi: f64,
    pub(crate) holes: bool,
}

impl Extremes {
    const NONE: Self = Self {
        lo: f64::INFINITY,
        hi: f64::NEG_INFINITY,
        holes: false,
    };

    fn add(&mut self, v: f64) {
        if v.is_finite() {
            self.lo = self.lo.min(v);
            self.hi = self.hi.max(v);
        } else {
            self.holes = true;
        }
    }

    fn join(&mut self, other: Self) {
        self.lo = self.lo.min(other.lo);
        self.hi = self.hi.max(other.hi);
        self.holes |= other.holes;
    }

    /// Whether there is a value at all.
    pub(crate) fn is_some(&self) -> bool {
        self.lo <= self.hi
    }
}

/// How the x of a series runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    /// Never down.
    Rising,
    /// Never up.
    Falling,
    /// Any way.
    Free,
}

/// The extremes of a series, level by level.
#[derive(Debug)]
pub(crate) struct Levels {
    order: Order,
    /// Of y: level 0 over [`RADIX`] rows a node.
    y: Vec<Vec<Extremes>>,
    /// Of x, for a free order; the others have it from their first and last row.
    x: Vec<Vec<Extremes>>,
    /// How far the rows of a node are from a straight way at an even pace to the next one: for a free order.
    bends: Vec<Vec<[f64; 2]>>,
    /// Where the nodes start, level by level: the x, and for a free order the y. The rows themselves lie so far apart
    /// in memory that reading them would be most of a frame.
    starts: [Vec<Vec<f64>>; 2],
}

impl Levels {
    pub(crate) fn new(x: &Column, y: &Column) -> Self {
        let order = order_of(x);
        Self {
            order,
            y: pyramid(y, y.len()),
            x: if order == Order::Free {
                pyramid(x, y.len())
            } else {
                Vec::new()
            },
            bends: if order == Order::Free {
                bends(x, y)
            } else {
                Vec::new()
            },
            starts: [
                if matches!(x, Column::Even { .. }) {
                    Vec::new()
                } else {
                    starts(x)
                },
                if order == Order::Free {
                    starts(y)
                } else {
                    Vec::new()
                },
            ],
        }
    }

    pub(crate) fn order(&self) -> Order {
        self.order
    }

    /// The x of the row `at · 16^power` of `x`, the column it was made from.
    pub(crate) fn x_at(&self, x: &Column, power: usize, at: usize) -> f64 {
        let thin = power
            .checked_sub(1)
            .and_then(|level| self.starts[0].get(level)?.get(at));
        thin.copied()
            .unwrap_or_else(|| x.at(at * RADIX.pow(power as u32)))
    }

    /// The first point of node `at` of `level`, for a free order; `None` past the last.
    pub(crate) fn start(&self, level: usize, at: usize) -> Option<[f64; 2]> {
        let [x, y] = &self.starts;
        Some([*x.get(level)?.get(at)?, *y.get(level)?.get(at)?])
    }

    /// How far in x and in y the line from node `at` of `level` to the next one is from a straight one, at most.
    pub(crate) fn bend(&self, level: usize, at: usize) -> [f64; 2] {
        let bend = self.bends.get(level).and_then(|nodes| nodes.get(at));
        bend.copied().unwrap_or([f64::INFINITY; 2])
    }

    /// How many levels there are over the rows.
    pub(crate) fn depth(&self) -> usize {
        self.y.len()
    }

    /// How many nodes `level` has.
    pub(crate) fn count(&self, level: usize) -> usize {
        self.y.get(level).map_or(0, Vec::len)
    }

    /// The rows of node `at` of `level`, of `len` in all.
    pub(crate) fn rows(level: usize, at: usize, len: usize) -> Range<usize> {
        let size = 1 << (RADIX.trailing_zeros() as usize * (level + 1));
        at * size..((at + 1) * size).min(len)
    }

    /// The nodes under node `at` of `level`, which is above 0.
    pub(crate) fn under(&self, level: usize, at: usize) -> Range<usize> {
        at * RADIX..((at + 1) * RADIX).min(self.count(level - 1))
    }

    /// The box of node `at` of `level`: x, then y.
    pub(crate) fn bounds(&self, column: &Column, level: usize, at: usize) -> [Extremes; 2] {
        let y = self.y[level][at];
        if self.order == Order::Free {
            return [self.x[level][at], y];
        }
        let rows = Self::rows(level, at, column.len());
        let mut x = Extremes::NONE;
        x.add(column.at(rows.start));
        x.add(column.at(rows.end - 1));
        [x, y]
    }

    /// The extremes of `rows` of `y`, the column it was made from.
    pub(crate) fn extremes(&self, y: &Column, rows: Range<usize>) -> Extremes {
        let mut out = Extremes::NONE;
        let (mut from, mut to) = (rows.start, rows.end);
        while from < to && !from.is_multiple_of(RADIX) {
            out.add(y.at(from));
            from += 1;
        }
        while from < to && !to.is_multiple_of(RADIX) {
            to -= 1;
            out.add(y.at(to));
        }
        for (level, nodes) in self.y.iter().enumerate() {
            (from, to) = (from / RADIX, to / RADIX);
            let is_last = level + 1 == self.y.len();
            while from < to && (is_last || !from.is_multiple_of(RADIX)) {
                out.join(nodes[from]);
                from += 1;
            }
            while from < to && !to.is_multiple_of(RADIX) {
                to -= 1;
                out.join(nodes[to]);
            }
            if from >= to {
                break;
            }
        }
        out
    }
}

fn order_of(x: &Column) -> Order {
    let Column::Values(values) = x else {
        return match x {
            Column::Even { step, .. } if *step < 0.0 => Order::Falling,
            _ => Order::Rising,
        };
    };
    let pairs = || values.windows(2).map(|w| (w[0], w[1]));
    if values.iter().any(|v| !v.is_finite()) {
        Order::Free
    } else if pairs().all(|(a, b)| a <= b) {
        Order::Rising
    } else if pairs().all(|(a, b)| a >= b) {
        Order::Falling
    } else {
        Order::Free
    }
}

/// The levels over the first `len` values, until one has at most [`RADIX`] nodes.
fn pyramid(column: &Column, len: usize) -> Vec<Vec<Extremes>> {
    let node = |at: usize| {
        let mut out = Extremes::NONE;
        for row in at * RADIX..((at + 1) * RADIX).min(len) {
            out.add(column.at(row));
        }
        out
    };
    let first: Vec<Extremes> = (0..len.div_ceil(RADIX)).map(node).collect();
    let mut levels = vec![first];
    while let Some(last) = levels.last()
        && last.len() > RADIX
    {
        let join = |nodes: &[Extremes]| {
            let mut out = Extremes::NONE;
            nodes.iter().for_each(|n| out.join(*n));
            out
        };
        let next = last.chunks(RADIX).map(join).collect();
        levels.push(next);
    }
    levels
}

/// How far the rows of each node are from the straight way to the next node, level by level.
fn bends(x: &Column, y: &Column) -> Vec<Vec<[f64; 2]>> {
    let last = y.len().saturating_sub(1);
    // the most that `parts` of the way, which start at the rows `at` and bend by themselves, are off the way from row
    // `from` to row `to`
    let bend = |from: usize, to: usize, parts: &mut dyn Iterator<Item = (usize, [f64; 2])>| {
        let mut out = [0.0f64; 2];
        let mut before = [0.0f64; 2];
        let mut own = [0.0f64; 2];
        for (at, next) in parts.chain(std::iter::once((to, [0.0; 2]))) {
            let t = (at - from) as f64 / (to - from).max(1) as f64;
            for (i, column) in [x, y].into_iter().enumerate() {
                let (a, b) = (column.at(from), column.at(to));
                let off = (column.at(at) - (a + (b - a) * t)).abs();
                // a missing value is never on the way
                let off = if off.is_finite() { off } else { f64::INFINITY };
                out[i] = out[i].max(off.max(before[i]) + own[i]);
                before[i] = off;
            }
            own = next;
        }
        out
    };
    let mut levels: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut size = 1;
    loop {
        let under = levels.last();
        if under.is_some_and(|nodes| nodes.len() <= RADIX) {
            return levels;
        }
        let wide = size * RADIX;
        let node = |at: usize| {
            let (from, to) = (at * wide, ((at + 1) * wide).min(last));
            let part = |row: usize| (row, under.map_or([0.0; 2], |nodes| nodes[row / size]));
            bend(from, to, &mut (from..to).step_by(size).map(part))
        };
        let next = (0..y.len().div_ceil(wide)).map(node).collect();
        levels.push(next);
        size = wide;
    }
}

/// Every 16th value, every 16th of those and so on.
fn starts(column: &Column) -> Vec<Vec<f64>> {
    let thin = |values: &[f64]| -> Vec<f64> { values.iter().step_by(RADIX).copied().collect() };
    let mut levels = match column {
        Column::Values(values) => vec![thin(values)],
        Column::Even { len, .. } => {
            vec![(0..*len).step_by(RADIX).map(|row| column.at(row)).collect()]
        }
    };
    while let Some(last) = levels.last()
        && last.len() > RADIX
    {
        let next = thin(last);
        levels.push(next);
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extremes_are_those_of_reading_every_row() {
        let values: Vec<f64> = (0..10_007u64)
            .map(|i| {
                if i % 911 == 0 {
                    f64::NAN
                } else {
                    ((i * 7_919) % 10_007) as f64
                }
            })
            .collect();
        let y = Column::from(values.clone());
        let levels = Levels::new(
            &Column::Even {
                start: 0.0,
                step: 1.0,
                len: values.len(),
            },
            &y,
        );
        for (a, b) in [
            (0, 10_007),
            (5, 6),
            (15, 17),
            (16, 32),
            (3, 4_099),
            (256, 8_192),
            (9_999, 10_007),
            (912, 1_822),
            (7, 7),
        ] {
            let mut want = Extremes::NONE;
            values[a..b].iter().for_each(|v| want.add(*v));
            assert_eq!(levels.extremes(&y, a..b), want, "{a}..{b}");
        }
    }

    #[test]
    fn the_order_of_x_is_known() {
        let order = |v: Vec<f64>| order_of(&v.into());
        assert_eq!(order(vec![1.0, 1.0, 2.0]), Order::Rising);
        assert_eq!(order(vec![3.0, 2.0, 2.0]), Order::Falling);
        assert_eq!(order(vec![1.0, 2.0, 1.5]), Order::Free);
        assert_eq!(order(vec![1.0, f64::NAN, 2.0]), Order::Free);
    }

    #[test]
    fn a_bend_is_never_less_than_the_rows_are_off() {
        let turn = |i: usize| f64::from(i as u32) * 0.0013;
        let x: Column = (0..5_003)
            .map(|i| crate::math::sin(turn(i)) * 3.0)
            .collect();
        let y: Column = (0..5_003)
            .map(|i| crate::math::cos(turn(i) * 1.7))
            .collect();
        let levels = Levels::new(&x, &y);
        assert_eq!(levels.order(), Order::Free);
        for level in 0..levels.depth() {
            for at in 0..levels.count(level) {
                let rows = Levels::rows(level, at, y.len());
                let (from, to) = (rows.start, rows.end.min(y.len() - 1));
                for (column, bend) in [&x, &y].into_iter().zip(levels.bend(level, at)) {
                    let way = |row: usize| (row - from) as f64 / (to - from).max(1) as f64;
                    let line =
                        |row: usize| column.at(from) + (column.at(to) - column.at(from)) * way(row);
                    let off = (from..=to)
                        .map(|row| (column.at(row) - line(row)).abs())
                        .fold(0.0, f64::max);
                    assert!(
                        bend >= off - 1e-12,
                        "level {level} node {at}: {bend} < {off}"
                    );
                    assert!(
                        bend <= off * 3.0 + 1e-9,
                        "level {level} node {at}: {bend} for {off}"
                    );
                }
            }
        }
        let straight: Column = (0..5_003)
            .map(|i| if i == 700 { f64::NAN } else { 1.0 })
            .collect();
        let levels = Levels::new(&x, &straight);
        assert_eq!(
            [
                levels.bend(0, 42)[1],
                levels.bend(0, 43)[1],
                levels.bend(2, 0)[1]
            ],
            [0.0, f64::INFINITY, f64::INFINITY]
        );
    }
}
