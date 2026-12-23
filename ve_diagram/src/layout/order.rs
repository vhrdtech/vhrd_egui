//! The order within the columns: fewest crossings, found by moving each slot to the middle of its neighbours and by
//! swapping slots next to each other.

use super::level::{Step, Web};
use crate::model::Side;

/// Rounds over all columns, there and back. The best order of all rounds is taken.
const ROUNDS: usize = 8;
/// Passes of swaps after a sweep.
const SWAPS: usize = 8;

/// What a slot is joined to.
#[derive(Clone, Debug, Default)]
struct Joined {
    /// In the columns before and after: the slot, the rank at it, the own rank.
    sides: [Vec<(usize, f32, f32)>; 2],
    /// In the same column: what turns around a box there.
    same: Vec<usize>,
}

struct Order<'a> {
    web: &'a Web,
    joined: Vec<Joined>,
    columns: Vec<Vec<usize>>,
    /// The index in its column.
    at: Vec<usize>,
}

/// The slots of each column from top to bottom.
pub(super) fn arrange(web: &Web) -> Vec<Vec<usize>> {
    let mut order = Order::new(web);
    let mut best = (order.crossings(), order.columns.clone());
    for round in 0..ROUNDS {
        if best.0 == 0 {
            break;
        }
        order.sweep(round % 2 == 0);
        order.swap();
        let count = order.crossings();
        if count < best.0 {
            best = (count, order.columns.clone());
        }
    }
    best.1
}

impl<'a> Order<'a> {
    /// Starts with the slots in the order a walk along the edges meets them, so what belongs together starts
    /// together.
    fn new(web: &'a Web) -> Self {
        let mut joined = vec![Joined::default(); web.slots.len()];
        for (_, Step { from, to, .. }) in &web.shared {
            if from.wall == to.wall {
                joined[from.slot].same.push(to.slot);
                joined[to.slot].same.push(from.slot);
                continue;
            }
            let (l, r) = if from.wall == Side::Left {
                (from, to)
            } else {
                (to, from)
            };
            joined[l.slot].sides[1].push((r.slot, r.rank, l.rank));
            joined[r.slot].sides[0].push((l.slot, l.rank, r.rank));
        }
        let mut columns = vec![Vec::new(); web.columns];
        let mut by_column: Vec<usize> = (0..web.slots.len()).collect();
        by_column.sort_by_key(|&s| web.slots[s].column);
        let mut seen = vec![false; web.slots.len()];
        for start in by_column {
            let mut stack = vec![start];
            while let Some(s) = stack.pop() {
                if std::mem::replace(&mut seen[s], true) {
                    continue;
                }
                columns[web.slots[s].column].push(s);
                let after = joined[s].sides[1].iter().map(|n| n.0);
                stack.extend(after.chain(joined[s].same.iter().copied()).rev());
            }
        }
        let mut order = Self {
            web,
            joined,
            columns,
            at: vec![0; web.slots.len()],
        };
        for c in 0..order.columns.len() {
            order.number(c);
        }
        order
    }

    fn number(&mut self, column: usize) {
        for (i, &s) in self.columns[column].iter().enumerate() {
            self.at[s] = i;
        }
    }

    /// Where the neighbours of `slot` on `side` are, in their column.
    fn ends(&self, slot: usize, side: usize) -> impl Iterator<Item = f32> {
        self.joined[slot].sides[side]
            .iter()
            .map(|&(s, rank, _)| self.at[s] as f32 + rank)
    }

    /// Goes over the columns, each ordered by the middle of its neighbours in the one before.
    fn sweep(&mut self, forward: bool) {
        let side = usize::from(!forward);
        let count = self.columns.len();
        for i in 1..count {
            let c = if forward { i } else { count - 1 - i };
            let beside = if forward { c - 1 } else { c + 1 };
            // Columns of different lengths compare from their middles.
            let shift = (self.columns[c].len() as f32 - self.columns[beside].len() as f32) / 2.0;
            let middle = |s: usize| {
                let same = self.joined[s].same.iter().map(|&m| self.at[m] as f32 + 0.5);
                let (sum, n) = self
                    .ends(s, side)
                    .map(|e| e + shift)
                    .chain(same)
                    .fold((0.0, 0_usize), |(sum, n), e| (sum + e, n + 1));
                (n > 0).then(|| sum / n as f32)
            };
            let keys: Vec<Option<f32>> = self.columns[c].iter().map(|&s| middle(s)).collect();
            // A slot without neighbours there keeps its index; the others share the rest.
            let mut moving: Vec<(f32, usize)> = keys
                .iter()
                .zip(&self.columns[c])
                .filter_map(|(k, &s)| k.map(|k| (k, s)))
                .collect();
            moving.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut moving = moving.into_iter();
            for (slot, key) in self.columns[c].iter_mut().zip(&keys) {
                if key.is_some()
                    && let Some((_, s)) = moving.next()
                {
                    *slot = s;
                }
            }
            self.number(c);
        }
    }

    /// Swaps slots next to each other while that takes crossings away.
    fn swap(&mut self) {
        for _ in 0..SWAPS {
            let mut better = false;
            for c in 0..self.columns.len() {
                for i in 1..self.columns[c].len() {
                    let (a, b) = (self.columns[c][i - 1], self.columns[c][i]);
                    let (now, then) = self.pair(a, b);
                    if then < now {
                        self.columns[c].swap(i - 1, i);
                        self.at.swap(a, b);
                        better = true;
                    }
                }
            }
            if !better {
                return;
            }
        }
    }

    /// The crossings between the edges of `a` and of `b` with `a` above `b`, and with `b` above.
    fn pair(&self, a: usize, b: usize) -> (usize, usize) {
        let (mut now, mut then) = (0, 0);
        for side in 0..2 {
            if self.joined[a].sides[side].is_empty() || self.joined[b].sides[side].is_empty() {
                continue;
            }
            let mut ends: Vec<f32> = self.ends(b, side).collect();
            ends.sort_by(f32::total_cmp);
            for e in self.ends(a, side) {
                now += ends.partition_point(|&o| o < e);
                then += ends.len() - ends.partition_point(|&o| o <= e);
            }
        }
        // What turns around a box crosses all that lies between.
        for (own, other) in [(a, b), (b, a)] {
            for &m in self.joined[own].same.iter().filter(|&&m| m != other) {
                let above = self.at[m] < self.at[own].min(self.at[other]);
                // `own` is the upper one now when it is `a`: far from what is below both.
                if above == (own == a) {
                    then += 1;
                } else {
                    now += 1;
                }
            }
        }
        (now, then)
    }

    /// All crossings between the columns, and what turns around a box and crosses others on the way.
    fn crossings(&self) -> usize {
        let mut count = 0;
        for c in 0..self.columns.len() - 1 {
            let mut lines: Vec<(f32, f32)> = Vec::new();
            for &s in &self.columns[c] {
                let own = self.at[s] as f32;
                lines.extend(
                    self.joined[s].sides[1]
                        .iter()
                        .map(|&(o, rank, own_rank)| (own + own_rank, self.at[o] as f32 + rank)),
                );
            }
            lines.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            count += inversions(lines.into_iter().map(|l| l.1).collect());
        }
        let around = self
            .web
            .shared
            .iter()
            .filter(|s| s.1.from.wall == s.1.to.wall);
        count
            + around
                .map(|(_, s)| {
                    self.at[s.from.slot]
                        .abs_diff(self.at[s.to.slot])
                        .saturating_sub(1)
                })
                .sum::<usize>()
    }
}

/// How many pairs of `values` stand in the wrong order.
fn inversions(mut values: Vec<f32>) -> usize {
    fn sort(values: &mut [f32], spare: &mut Vec<f32>) -> usize {
        if values.len() < 2 {
            return 0;
        }
        let middle = values.len() / 2;
        let (a, b) = values.split_at_mut(middle);
        let mut count = sort(a, spare) + sort(b, spare);
        spare.clear();
        let (mut i, mut j) = (0, 0);
        while i < a.len() || j < b.len() {
            if j == b.len() || (i < a.len() && a[i] <= b[j]) {
                spare.push(a[i]);
                i += 1;
            } else {
                count += a.len() - i;
                spare.push(b[j]);
                j += 1;
            }
        }
        values.copy_from_slice(spare);
        count
    }
    let mut spare = Vec::with_capacity(values.len());
    sort(&mut values, &mut spare)
}

#[cfg(test)]
mod tests {
    use super::inversions;

    #[test]
    fn inversions_count_the_pairs_in_the_wrong_order() {
        assert_eq!(
            inversions(vec![1.0, 2.0, 2.0, 3.0]),
            0,
            "sorted, with a tie"
        );
        assert_eq!(inversions(vec![3.0, 1.0, 2.0]), 2, "three before both");
        assert_eq!(inversions(vec![4.0, 3.0, 2.0, 1.0]), 6, "every pair");
    }
}
