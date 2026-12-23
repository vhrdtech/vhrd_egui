//! One level: boxes and the wires between them, without knowing what is inside a box.

use std::collections::{BTreeMap, BTreeSet};

use egui::{Pos2, Vec2, pos2, vec2};

use super::{columns, order, place, route};
use crate::model::{Column, Side};
use crate::style::Style;

/// The most bends of a level: the places where its edges pass a column. Edges over it are left out.
pub const BENDS_MAX: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum At {
    Item(usize),
    /// The level's own border.
    Pin,
}

/// Where a wire ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tip {
    pub at: At,
    /// The side of the item. A wire from the border starts at its left, on the side that faces right.
    pub side: Side,
    /// Below the item's top.
    pub y: f32,
    /// Within 0 to 1, from the item's top.
    pub rank: f32,
    /// The straight piece it needs beside the item, on top of the usual one.
    pub room: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Wire {
    pub net: usize,
    pub from: Tip,
    pub to: Tip,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Item {
    pub size: Vec2,
    pub column: Column,
}

pub(super) struct Level<'a> {
    pub style: &'a Style,
    pub items: Vec<Item>,
    pub wires: Vec<Wire>,
    /// The least room between the level's border and its first and last column.
    pub border: f32,
    pub min_width: f32,
}

/// A level laid out, its top left at zero.
#[derive(Clone, Debug, Default)]
pub(super) struct Solved {
    pub size: Vec2,
    pub places: Vec<Pos2>,
    /// The corners of each wire; empty for one over the limit.
    pub ways: Vec<Vec<Pos2>>,
    /// Where the wires of a net part.
    pub dots: Vec<(usize, Pos2)>,
    /// The net and height of the wires at the left and the right border, from the top.
    borders: [Vec<(usize, f32)>; 2],
}

impl Solved {
    pub fn pins(&self, side: Side) -> &[(usize, f32)] {
        &self.borders[usize::from(side == Side::Right)]
    }
}

/// A place in a column's order: an item, or where a net passes the column. The first and the last column hold only
/// the wires at the border.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slot {
    pub column: usize,
    pub item: Option<usize>,
    pub height: f32,
}

/// Where a wire meets a slot, seen from the channel between two columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Joint {
    pub slot: usize,
    /// The channel's wall it is on: the left one for a slot in the column before the channel.
    pub wall: Side,
    pub y: f32,
    pub rank: f32,
}

/// The part of a wire in one channel. Channel `c` lies between the columns `c` and `c + 1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Step {
    pub channel: usize,
    pub from: Joint,
    pub to: Joint,
}

/// The slots and the steps between them.
#[derive(Debug, Default)]
pub(super) struct Web {
    pub slots: Vec<Slot>,
    /// How many columns there are, both borders included.
    pub columns: usize,
    /// Of each wire, from end to end.
    pub steps: Vec<Vec<Step>>,
    /// Every step once, with its net: wires of a net share theirs.
    pub shared: Vec<(usize, Step)>,
    bends: BTreeMap<(usize, usize), usize>,
}

impl Web {
    fn new(level: &Level, columns: &[usize]) -> Self {
        let count = columns.iter().copied().max().unwrap_or(0) + 2;
        let mut web = Self {
            slots: level
                .items
                .iter()
                .zip(columns)
                .enumerate()
                .map(|(i, (item, &column))| Slot {
                    column,
                    item: Some(i),
                    height: item.size.y,
                })
                .collect(),
            columns: count,
            ..Self::default()
        };
        let mut seen = BTreeSet::new();
        for wire in &level.wires {
            let steps = web.walk(wire, columns);
            for s in &steps {
                let key = |j: &Joint| (j.slot, j.wall, j.y.to_bits());
                if seen.insert((wire.net, s.channel, key(&s.from), key(&s.to))) {
                    web.shared.push((wire.net, *s));
                }
            }
            web.steps.push(steps);
        }
        web
    }

    /// The steps of `wire`: through the channel at its start, across the columns between, to the channel at its
    /// end. A wire that starts on the left or ends on the right of a box turns around it on the way.
    fn walk(&mut self, wire: &Wire, columns: &[usize]) -> Vec<Step> {
        let last = self.columns - 1;
        let column = |tip: &Tip, border: usize| match tip.at {
            At::Item(i) => columns[i],
            At::Pin => border,
        };
        let (a, b) = (column(&wire.from, 0), column(&wire.to, last));
        let channel = |column: usize, side: Side| match side {
            Side::Right => column,
            Side::Left => column - 1,
        };
        let start = channel(a, wire.from.side);
        let end = channel(b, wire.to.side);
        if self.bends.len() + start.abs_diff(end) + 2 > BENDS_MAX {
            return Vec::new();
        }
        let mut joint = |tip: &Tip, column: usize| Joint {
            slot: match tip.at {
                At::Item(i) => i,
                At::Pin => self.bend(wire.net, column),
            },
            wall: tip.side.other(),
            y: tip.y,
            rank: tip.rank,
        };
        let mut from = joint(&wire.from, a);
        let to = joint(&wire.to, b);
        let mut steps = Vec::new();
        let mut pass = |web: &mut Self, column: usize, channel: usize, wall: Side| {
            let slot = web.bend(wire.net, column);
            let at = |wall| Joint {
                slot,
                wall,
                y: 0.0,
                rank: 0.5,
            };
            steps.push(Step {
                channel,
                from,
                to: at(wall),
            });
            from = at(wall.other());
        };
        for c in start + 1..=end {
            pass(self, c, c - 1, Side::Right);
        }
        for c in (end + 1..=start).rev() {
            pass(self, c, c, Side::Left);
        }
        steps.push(Step {
            channel: end,
            from,
            to,
        });
        steps
    }

    fn bend(&mut self, net: usize, column: usize) -> usize {
        *self.bends.entry((net, column)).or_insert_with(|| {
            self.slots.push(Slot {
                column,
                item: None,
                height: 0.0,
            });
            self.slots.len() - 1
        })
    }
}

impl Level<'_> {
    pub fn solve(&self) -> Solved {
        let columns = columns::assign(&self.items, &self.wires);
        let web = Web::new(self, &columns);
        let order = order::arrange(&web);
        let mut y = place::heights(&web, &order, self.style);
        let routes: Vec<route::Channel> = route::channels(&web, &y, self.style);

        // A way around others can reach above or below every box.
        let ends = (0..web.slots.len()).flat_map(|s| [y[s], y[s] + web.slots[s].height]);
        let ends = ends.chain(routes.iter().flat_map(route::Channel::detours));
        let (top, bottom) = ends.fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), y| {
            (a.min(y), b.max(y))
        });
        let (top, height) = if top <= bottom {
            (top, bottom - top)
        } else {
            (0.0, 0.0)
        };

        let last = web.columns - 1;
        let mut widths = vec![0.0_f32; web.columns];
        for (item, &c) in self.items.iter().zip(&columns) {
            widths[c] = widths[c].max(item.size.x);
        }
        // What the ends of wires need at the left and the right wall of each channel.
        let mut rooms = vec![[0.0_f32; 2]; last];
        for (wire, steps) in self.wires.iter().zip(&web.steps) {
            let ends = [(&wire.from, steps.first()), (&wire.to, steps.last())];
            for (tip, step) in ends {
                if let Some(s) = step {
                    // An item's right side is a channel's left wall.
                    let room = &mut rooms[s.channel][usize::from(tip.side == Side::Left)];
                    *room = room.max(tip.room);
                }
            }
        }
        let mut starts = vec![0.0; web.columns];
        let mut gaps = Vec::with_capacity(last);
        for c in 0..last {
            let least = if c == 0 || c + 1 == last {
                self.border
            } else {
                self.style.column_gap
            };
            let gap = routes[c].width(self.style).max(least);
            let [left, right] = rooms[c];
            gaps.push((starts[c] + widths[c] + left, gap));
            starts[c + 1] = starts[c] + widths[c] + left + gap + right;
        }
        let width = starts[last].max(self.min_width);
        starts[last] = width;

        let lefts: Vec<f32> = web
            .slots
            .iter()
            .map(|s| {
                let own = s.item.map_or(0.0, |i| self.items[i].size.x);
                starts[s.column] + ((widths[s.column] - own) / 2.0).round()
            })
            .collect();
        for v in &mut y {
            *v -= top;
        }
        let tip = |j: &Joint| {
            let slot = &web.slots[j.slot];
            // A joint on a channel's left wall is on the right side of its item.
            let own = match (slot.item, j.wall) {
                (Some(i), Side::Left) => self.items[i].size.x,
                _ => 0.0,
            };
            pos2(lefts[j.slot] + own, y[j.slot] + j.y)
        };
        let ways = self
            .wires
            .iter()
            .zip(&web.steps)
            .map(|(wire, steps)| {
                let (Some(first), Some(last)) = (steps.first(), steps.last()) else {
                    return Vec::new();
                };
                let mut way = vec![tip(&first.from)];
                for s in steps {
                    let (left, gap) = gaps[s.channel];
                    let ends = [&s.from, &s.to].map(|j| (j.wall, y[j.slot] + j.y));
                    let turns = routes[s.channel].turns(wire.net, ends, top);
                    way.extend(turns.into_iter().map(|(track, y)| {
                        pos2(left + routes[s.channel].x(track, gap, self.style), y)
                    }));
                }
                way.push(tip(&last.to));
                way
            })
            .collect();
        let dots = routes
            .iter()
            .zip(&gaps)
            .flat_map(|(r, &(left, gap))| {
                r.dots().map(move |(net, track, y)| {
                    (net, pos2(left + r.x(track, gap, self.style), y - top))
                })
            })
            .collect();
        let border = |column: usize| {
            let mut pins: Vec<(usize, f32)> = web
                .bends
                .iter()
                .filter(|((_, c), _)| *c == column)
                .map(|(&(net, _), &slot)| (net, y[slot]))
                .collect();
            pins.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
            pins
        };
        Solved {
            size: vec2(width, height),
            places: (0..self.items.len())
                .map(|i| pos2(lefts[i], y[i]))
                .collect(),
            ways,
            dots,
            borders: [border(0), border(last)],
        }
    }
}
