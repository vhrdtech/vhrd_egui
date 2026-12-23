//! The heights: each slot as near to its neighbours' heights as the order and the gaps allow.
//!
//! A column with its neighbours held still is an isotonic regression, solved exactly by pooling: first for the
//! least squares, which spreads a fan evenly, then for the least distance, which makes an edge exactly straight
//! wherever it can be.

use super::level::{Slot, Step, Web};
use crate::style::Style;

/// Rounds over all columns, there and back, for the squares and then for the distance.
const EVEN_ROUNDS: usize = 8;
const STRAIGHT_ROUNDS: usize = 3;
/// How much a straight line counts: between two bends, a bend and a box, two boxes, and around a box.
const PULL_BENDS: f32 = 8.0;
const PULL_BEND: f32 = 1.0;
const PULL_ITEMS: f32 = 1.5;
const PULL_AROUND: f32 = 0.25;
/// Holds what nothing pulls.
const PULL_STAY: f32 = 0.001;

/// What pulls a slot: another slot, how far below that one's top it wants its own, how much.
type Pull = (usize, f32, f32);

/// The top of each slot, in whole points.
pub(super) fn heights(web: &Web, order: &[Vec<usize>], style: &Style) -> Vec<f32> {
    let pulls = pulls(web);
    // The least distance from each slot's top to the first one's of its column.
    let mut offsets = vec![0.0; web.slots.len()];
    for column in order {
        for pair in column.windows(2) {
            let (a, b) = (&web.slots[pair[0]], &web.slots[pair[1]]);
            offsets[pair[1]] = offsets[pair[0]] + a.height + gap(a, b, style);
        }
    }
    let mut y = offsets.clone();
    for round in 0..2 * (EVEN_ROUNDS + STRAIGHT_ROUNDS) {
        let even = round < 2 * EVEN_ROUNDS;
        for i in 0..order.len() {
            let column = if round % 2 == 0 {
                &order[i]
            } else {
                &order[order.len() - 1 - i]
            };
            let wishes = column.iter().map(|&s| {
                let mut wishes: Vec<(f32, f32)> = pulls[s]
                    .iter()
                    .map(|&(other, below, weight)| (y[other] + below - offsets[s], weight))
                    .collect();
                if wishes.is_empty() {
                    wishes.push((y[s] - offsets[s], PULL_STAY));
                }
                wishes
            });
            let places = if even {
                pool::<Mean>(wishes)
            } else {
                pool::<Median>(wishes)
            };
            for (&s, place) in column.iter().zip(places) {
                y[s] = place + offsets[s];
            }
        }
    }
    for (y, offset) in y.iter_mut().zip(&offsets) {
        *y = (*y - offset).round() + offset;
    }
    close_gaps(web, &mut y, style);
    y
}

fn pulls(web: &Web) -> Vec<Vec<Pull>> {
    let mut pulls: Vec<Vec<Pull>> = vec![Vec::new(); web.slots.len()];
    for (_, Step { from, to, .. }) in &web.shared {
        if from.slot == to.slot {
            continue;
        }
        let weight = if from.wall == to.wall {
            PULL_AROUND
        } else {
            match (web.slots[from.slot].item, web.slots[to.slot].item) {
                (None, None) => PULL_BENDS,
                (Some(_), Some(_)) => PULL_ITEMS,
                _ => PULL_BEND,
            }
        };
        pulls[from.slot].push((to.slot, to.y - from.y, weight));
        pulls[to.slot].push((from.slot, from.y - to.y, weight));
    }
    pulls
}

fn gap(a: &Slot, b: &Slot, style: &Style) -> f32 {
    match (a.item, b.item) {
        (Some(_), Some(_)) => style.node_gap,
        (None, None) => style.edge_gap,
        _ => style.edge_node_gap,
    }
    .ceil()
}

/// Slots that move together because they would overlap otherwise.
trait Block {
    fn new(wishes: Vec<(f32, f32)>) -> Self;
    fn place(&self) -> f32;
    fn join(&mut self, other: Self);
}

struct Mean {
    sum: f32,
    weight: f32,
}

impl Block for Mean {
    fn new(wishes: Vec<(f32, f32)>) -> Self {
        Self {
            sum: wishes.iter().map(|w| w.0 * w.1).sum(),
            weight: wishes.iter().map(|w| w.1).sum(),
        }
    }

    fn place(&self) -> f32 {
        self.sum / self.weight
    }

    fn join(&mut self, other: Self) {
        self.sum += other.sum;
        self.weight += other.weight;
    }
}

/// The wishes from the highest down, and their middle.
struct Median {
    wishes: Vec<(f32, f32)>,
    place: f32,
}

impl Block for Median {
    fn new(mut wishes: Vec<(f32, f32)>) -> Self {
        wishes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let half = wishes.iter().map(|w| w.1).sum::<f32>() / 2.0;
        let mut sum = 0.0;
        let middle = wishes.iter().find(|w| {
            sum += w.1;
            sum >= half
        });
        let place = middle.or(wishes.last()).map_or(0.0, |w| w.0);
        Self { wishes, place }
    }

    fn place(&self) -> f32 {
        self.place
    }

    fn join(&mut self, other: Self) {
        let mut wishes = std::mem::take(&mut self.wishes);
        wishes.extend(other.wishes);
        *self = Self::new(wishes);
    }
}

/// The best places in order for slots with `wishes`, none above the one before.
fn pool<B: Block>(wishes: impl Iterator<Item = Vec<(f32, f32)>>) -> Vec<f32> {
    let mut blocks: Vec<(B, usize)> = Vec::new();
    for w in wishes {
        let mut block = (B::new(w), 1);
        while let Some((mut above, count)) = blocks.pop_if(|b| b.0.place() > block.0.place()) {
            above.join(block.0);
            block = (above, block.1 + count);
        }
        blocks.push(block);
    }
    blocks
        .iter()
        .flat_map(|(b, count)| std::iter::repeat_n(b.place(), *count))
        .collect()
}

/// Closes the bands that nothing stands in: an edge across one only gets shorter.
fn close_gaps(web: &Web, y: &mut [f32], style: &Style) {
    let mut slots: Vec<usize> = (0..y.len()).collect();
    slots.sort_by(|&a, &b| y[a].total_cmp(&y[b]).then(a.cmp(&b)));
    let (mut end, mut up) = (f32::NEG_INFINITY, 0.0);
    for s in slots {
        let over = y[s] - end - style.node_gap.ceil();
        if end.is_finite() && over > 0.0 {
            up += over;
        }
        end = end.max(y[s] + web.slots[s].height);
        y[s] -= up;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_that_would_overlap_move_together() {
        let wish = |v: f32| vec![(v, 1.0)];
        assert_eq!(
            pool::<Mean>([1.0, 5.0, 3.0, 9.0].map(wish).into_iter()),
            [1.0, 4.0, 4.0, 9.0],
            "the two in the wrong order meet in the middle"
        );
        assert_eq!(
            pool::<Median>([1.0, 5.0, 3.0, 9.0].map(wish).into_iter()),
            [1.0, 3.0, 3.0, 9.0],
            "for the distance they meet at one of both"
        );
    }
}
