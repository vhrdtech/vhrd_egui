//! The vertical parts of the wires, on tracks between two columns.
//!
//! In a channel a net is one vertical line, its trunk, with a horizontal line to each slot it joins. Trunks that
//! share heights get tracks of their own, ordered for the fewest crossings. Where one net comes in from the left at
//! the height another goes out to the right, the first one's trunk has to be on the left, or the two would lie on
//! each other. When such rules form a ring, one trunk is parted into two with a free height between them.

use std::collections::BTreeMap;
use std::ops::Range;

use super::level::Web;
use crate::model::Side;
use crate::style::Style;

/// Heights nearer than this look like one line.
const NEAR: f32 = 4.0;

#[derive(Clone, Debug, Default)]
struct Trunk {
    net: usize,
    /// The heights it is joined to at the left and at the right wall, from the top.
    walls: [Vec<f32>; 2],
    low: f32,
    high: f32,
    track: usize,
}

impl Trunk {
    fn new(net: usize, mut walls: [Vec<f32>; 2]) -> Self {
        for w in &mut walls {
            w.sort_by(f32::total_cmp);
            w.dedup();
        }
        let all = || walls.iter().flatten().copied();
        let low = all().fold(f32::INFINITY, f32::min);
        let high = all().fold(f32::NEG_INFINITY, f32::max);
        Self {
            net,
            walls,
            low,
            high,
            track: 0,
        }
    }

    /// Whether a line at `y` would cross it.
    fn crosses(&self, y: f32) -> bool {
        self.low < y && y < self.high
    }

    /// The crossings between the two with `self` left of `other`.
    fn crossings_before(&self, other: &Self) -> i32 {
        let count = |walls: &[f32], t: &Self| {
            let inside: Range<usize> =
                walls.partition_point(|&y| y <= t.low)..walls.partition_point(|&y| y < t.high);
            inside.len() as i32
        };
        count(&self.walls[1], other) + count(&other.walls[0], self)
    }

    fn is_beside(&self, other: &Self, gap: f32) -> bool {
        self.low < other.high + gap && other.low < self.high + gap
    }
}

/// How a net gets through a channel.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// On this trunk.
    One(usize),
    /// Parted: the trunk at the left wall, the one at the right wall, the height between them.
    Two(usize, usize, f32),
}

/// The routes between two columns.
#[derive(Clone, Debug, Default)]
pub(super) struct Channel {
    trunks: Vec<Trunk>,
    /// Of each net that does not go straight through.
    ways: BTreeMap<usize, Way>,
    tracks: usize,
}

/// The routes of every channel, with the slots' tops at `y`.
pub(super) fn channels(web: &Web, y: &[f32], style: &Style) -> Vec<Channel> {
    let mut nets: Vec<BTreeMap<usize, [Vec<f32>; 2]>> = vec![BTreeMap::new(); web.columns - 1];
    for (net, s) in &web.shared {
        let walls = nets[s.channel].entry(*net).or_default();
        for j in [&s.from, &s.to] {
            walls[usize::from(j.wall == Side::Right)].push(y[j.slot] + j.y);
        }
    }
    nets.into_iter()
        .map(|nets| Channel::new(nets, style))
        .collect()
}

impl Channel {
    fn new(nets: BTreeMap<usize, [Vec<f32>; 2]>, style: &Style) -> Self {
        let mut heights: Vec<f32> = nets.values().flatten().flatten().copied().collect();
        let trunks: Vec<Trunk> = nets
            .into_iter()
            .map(|(net, walls)| Trunk::new(net, walls))
            .filter(|t| t.low < t.high)
            .collect();
        let mut channel = Self {
            ways: trunks
                .iter()
                .enumerate()
                .map(|(i, t)| (t.net, Way::One(i)))
                .collect(),
            trunks,
            tracks: 0,
        };
        let before = channel.part_rings(&mut heights, style);
        channel.assign_tracks(&before, style);
        channel
    }

    /// Which trunks have to be left of others: pairs of the left one and the right one.
    fn rules(&self) -> Vec<(usize, usize)> {
        let mut ends: Vec<(f32, usize)> = Vec::new();
        for (i, t) in self.trunks.iter().enumerate() {
            ends.extend(t.walls[1].iter().map(|&y| (y, i)));
        }
        ends.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut rules = Vec::new();
        for (i, t) in self.trunks.iter().enumerate() {
            for &y in &t.walls[0] {
                let from = ends.partition_point(|e| e.0 <= y - NEAR);
                let near = ends[from..].iter().take_while(|e| e.0 < y + NEAR);
                let others = near.filter(|e| self.trunks[e.1].net != t.net);
                rules.extend(others.map(|e| (i, e.1)));
            }
        }
        rules.extend(self.ways.values().filter_map(|w| match *w {
            Way::One(_) => None,
            Way::Two(left, right, _) => Some((left, right)),
        }));
        rules.sort_unstable();
        rules.dedup();
        rules
    }

    /// Parts trunks until the rules have no ring, and gives the rules.
    fn part_rings(&mut self, heights: &mut Vec<f32>, style: &Style) -> Vec<(usize, usize)> {
        loop {
            let rules = self.rules();
            let Some(ring) = find_ring(self.trunks.len(), &rules) else {
                return rules;
            };
            let middle = free_height(heights, &self.trunks[ring], style);
            heights.push(middle);
            let net = self.trunks[ring].net;
            let [left, right] = std::mem::take(&mut self.trunks[ring].walls);
            self.trunks[ring] = Trunk::new(net, [left, vec![middle]]);
            self.trunks.push(Trunk::new(net, [vec![middle], right]));
            self.ways
                .insert(net, Way::Two(ring, self.trunks.len() - 1, middle));
        }
    }

    /// Orders the trunks from left to right, the one that crosses the least first, and gives each the first track
    /// that is free beside it.
    fn assign_tracks(&mut self, rules: &[(usize, usize)], style: &Style) {
        let count = self.trunks.len();
        let mut waits = vec![0_usize; count];
        let mut then: Vec<Vec<usize>> = vec![Vec::new(); count];
        for &(a, b) in rules {
            waits[b] += 1;
            then[a].push(b);
        }
        // What it costs to put a trunk left of all others that are left.
        let mut cost = vec![0_i32; count];
        let gain = |t: &[Trunk], a: usize, b: usize| {
            t[a].crossings_before(&t[b]) - t[b].crossings_before(&t[a])
        };
        for a in 0..count {
            for b in a + 1..count {
                if self.trunks[a].is_beside(&self.trunks[b], 0.0) {
                    let g = gain(&self.trunks, a, b);
                    cost[a] += g;
                    cost[b] -= g;
                }
            }
        }
        let mut left: Vec<usize> = (0..count).collect();
        let mut done: Vec<usize> = Vec::with_capacity(count);
        while let Some(at) = (0..left.len())
            .filter(|&i| waits[left[i]] == 0)
            .min_by_key(|&i| (cost[left[i]], left[i]))
        {
            let next = left.swap_remove(at);
            for &b in &left {
                if self.trunks[next].is_beside(&self.trunks[b], 0.0) {
                    cost[b] -= gain(&self.trunks, b, next);
                }
            }
            for &b in &then[next] {
                waits[b] -= 1;
            }
            let after = |&&d: &&usize| {
                self.trunks[d].is_beside(&self.trunks[next], style.edge_gap)
                    || then[d].contains(&next)
            };
            let track = done
                .iter()
                .filter(after)
                .map(|&d| self.trunks[d].track + 1)
                .max()
                .unwrap_or(0);
            self.trunks[next].track = track;
            self.tracks = self.tracks.max(track + 1);
            done.push(next);
        }
    }

    /// The least width that holds its tracks.
    pub fn width(&self, style: &Style) -> f32 {
        if self.tracks == 0 {
            0.0
        } else {
            (self.tracks - 1) as f32 * style.edge_gap + 2.0 * style.edge_end
        }
    }

    /// Where `track` is in a channel `width` wide.
    pub fn x(&self, track: usize, width: f32, style: &Style) -> f32 {
        let used = self.tracks.saturating_sub(1) as f32 * style.edge_gap;
        ((width - used) / 2.0 + track as f32 * style.edge_gap).round()
    }

    /// The corners a wire of `net` takes between its two ends (the wall and the height, `top` taken off): the
    /// track and the height.
    pub fn turns(&self, net: usize, ends: [(Side, f32); 2], top: f32) -> Vec<(usize, f32)> {
        let [(wall_a, a), (wall_b, b)] = ends;
        match self.ways.get(&net) {
            None => Vec::new(),
            Some(&Way::One(t)) => {
                if a == b {
                    return Vec::new();
                }
                let track = self.trunks[t].track;
                vec![(track, a), (track, b)]
            }
            Some(&Way::Two(l, r, middle)) => {
                let track = |wall: Side| match wall {
                    Side::Left => self.trunks[l].track,
                    Side::Right => self.trunks[r].track,
                };
                let (ta, tb) = (track(wall_a), track(wall_b));
                if wall_a == wall_b {
                    return vec![(ta, a), (tb, b)];
                }
                let middle = middle - top;
                vec![(ta, a), (ta, middle), (tb, middle), (tb, b)]
            }
        }
    }

    /// The heights of the lines between parted trunks.
    pub fn detours(&self) -> impl Iterator<Item = f32> {
        self.ways.values().filter_map(|w| match w {
            Way::One(_) => None,
            Way::Two(_, _, middle) => Some(*middle),
        })
    }

    /// Where three or four lines of a net meet: the net, the track, the height.
    pub fn dots(&self) -> impl Iterator<Item = (usize, usize, f32)> {
        self.trunks.iter().flat_map(|t| {
            let [left, right] = &t.walls;
            let mut all: Vec<f32> = left.iter().chain(right).copied().collect();
            all.sort_by(f32::total_cmp);
            let both = all.windows(2).filter(|p| p[0] == p[1]).map(|p| p[0]);
            let mut dots: Vec<f32> = both.collect();
            dots.extend(all.iter().filter(|&&y| t.crosses(y)));
            dots.sort_by(f32::total_cmp);
            dots.dedup();
            dots.into_iter().map(|y| (t.net, t.track, y))
        })
    }
}

/// A trunk on a ring of `rules`, or between two rings.
fn find_ring(count: usize, rules: &[(usize, usize)]) -> Option<usize> {
    let mut ends = [vec![0_usize; count], vec![0_usize; count]];
    let mut next = [vec![Vec::new(); count], vec![Vec::new(); count]];
    for &(a, b) in rules {
        ends[0][b] += 1;
        ends[1][a] += 1;
        next[0][a].push(b);
        next[1][b].push(a);
    }
    let mut gone = vec![false; count];
    for (ends, next) in ends.iter_mut().zip(&next) {
        let mut free: Vec<usize> = (0..count).filter(|&t| ends[t] == 0 && !gone[t]).collect();
        while let Some(t) = free.pop() {
            gone[t] = true;
            for &n in &next[t] {
                ends[n] -= 1;
                if ends[n] == 0 && !gone[n] {
                    free.push(n);
                }
            }
        }
    }
    gone.iter().position(|g| !g)
}

/// A height away from all `heights`: in the widest gap along `trunk`, or below everything.
fn free_height(heights: &mut [f32], trunk: &Trunk, style: &Style) -> f32 {
    heights.sort_by(f32::total_cmp);
    let along = heights
        .windows(2)
        .filter(|p| p[0] >= trunk.low && p[1] <= trunk.high);
    let widest = along.max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
    match widest {
        Some(p) if p[1] - p[0] > 2.0 * NEAR => p[0].midpoint(p[1]).round(),
        _ => heights.last().copied().unwrap_or(0.0) + style.edge_gap.max(2.0 * NEAR).ceil(),
    }
}
