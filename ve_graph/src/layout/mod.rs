//! The force-directed layout (GRAPH-2): springs on edges, repulsion between nodes, clusters pulled together and
//! kept apart, cooled until it settles.
//!
//! The step follows d3-force's scheme: forces change velocities scaled by a temperature `alpha` that cools
//! towards a target, velocities decay by friction, then positions move. Collisions between nodes and the
//! separation of clusters correct positions directly, apart from `alpha`, so they still hold once it is cold.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::hash::{DefaultHasher, Hash, Hasher};

use egui::{Pos2, Rect, Vec2, pos2};

use crate::model::{ClusterId, Graph, NodeId, Resolved};

/// The forces of the layout and how fast it cools.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct Params {
    /// Rest length of an edge inside a cluster, in points.
    pub link_length: f32,
    /// Rest length of an edge between clusters or to a node outside them, in points.
    pub link_length_across: f32,
    /// Pull of an edge inside a cluster towards its rest length, per step at full heat (0 to 1).
    pub link_strength: f32,
    /// Pull of an edge between clusters, weaker so it does not drag clusters into each other (0 to 1).
    pub link_strength_across: f32,
    /// Repulsion between any two nodes: the velocity one gives the other at distance `d` is
    /// `repulsion / d` per step at full heat, in points.
    pub repulsion: f32,
    /// Pull of each node towards its cluster's centre, per step at full heat (0 to 1).
    pub cluster_pull: f32,
    /// Pull of every node towards the origin, so parts with no edge between them stay near (0 to 1).
    pub gravity: f32,
    /// Free space between the circles of two nodes, in points.
    pub node_gap: f32,
    /// Free space between the outlines of two clusters, in points.
    pub cluster_gap: f32,
    /// Free space inside a cluster's outline around its nodes, in points.
    pub cluster_padding: f32,
    /// Share of its velocity a node loses each step (0 to 1).
    pub velocity_decay: f32,
    /// Share of the gap between the heat and its target closed each step (0 to 1).
    pub alpha_decay: f32,
    /// Heat under which the layout may settle.
    pub alpha_min: f32,
    /// Moves of all nodes in a step together, in points, under which the layout counts as still.
    pub settle_motion: f32,
    /// Steps a second the view runs while the layout moves.
    pub steps_per_second: f32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            link_length: 46.0,
            link_length_across: 140.0,
            link_strength: 0.35,
            link_strength_across: 0.04,
            repulsion: 160.0,
            cluster_pull: 0.06,
            gravity: 0.012,
            node_gap: 8.0,
            cluster_gap: 36.0,
            cluster_padding: 14.0,
            velocity_decay: 0.4,
            alpha_decay: 0.035,
            alpha_min: 0.004,
            settle_motion: 1.0,
            steps_per_second: 600.0,
        }
    }
}

/// Most steps the layout runs after a start before it gives up settling and stops as it is; not while its heat
/// is held.
pub const STEPS_MAX: u32 = 3_000;

/// Most steps the view runs in one frame.
pub const STEPS_PER_FRAME_MAX: usize = 16;

/// Most node pairs the view compares in one frame; a large graph takes fewer steps a frame.
pub const PAIRS_PER_FRAME_MAX: usize = 2_000_000;

/// Heat while a node is dragged, so the rest follows it.
const ALPHA_DRAG: f32 = 0.3;

/// Heat after nodes come or go: enough to make room, little enough to keep the rest in place.
const ALPHA_CHANGE: f32 = 0.25;

/// Share of an overlap removed per step by the corrections.
const OVERLAP_SHARE: f32 = 0.6;

/// A cluster's outline: the circle around its nodes and padding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hull {
    /// The mean of its nodes' positions.
    pub center: Pos2,
    /// Distance from the centre to the outline, in points.
    pub radius: f32,
    /// How many nodes it holds.
    pub members: usize,
}

/// An edge as the layout pulls it.
#[derive(Clone, Copy, Debug)]
struct Link {
    a: usize,
    b: usize,
    length: f32,
    strength: f32,
    /// Share of the correction `b` takes; `a` takes the rest.
    bias: f32,
}

/// Where the layout is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Nodes still move: the view steps it each frame.
    Moving,
    /// Cold and still: nothing moves until the graph changes or a node is dragged.
    Settled,
    /// Ran [`STEPS_MAX`] steps without coming to rest and stopped where it was.
    Stopped,
}

/// Positions of a graph's nodes, kept by node id across changes of the graph.
#[derive(Clone, Debug)]
pub struct Layout {
    params: Params,
    ids: Vec<NodeId>,
    index: HashMap<NodeId, usize>,
    pos: Vec<Pos2>,
    vel: Vec<Vec2>,
    radius: Vec<f32>,
    cluster: Vec<Option<usize>>,
    pinned: Vec<Option<Pos2>>,
    links: Vec<Link>,
    cluster_ids: Vec<ClusterId>,
    hulls: Vec<Hull>,
    alpha: f32,
    alpha_target: f32,
    steps: u32,
    motion: f32,
    /// Steps owed to the frames so far, the fraction carried to the next frame.
    owed: f32,
    phase: Phase,
    structure: Option<u64>,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new(Params::default())
    }
}

impl Layout {
    /// An empty layout with these forces.
    pub fn new(params: Params) -> Self {
        Self {
            params,
            ids: Vec::new(),
            index: HashMap::new(),
            pos: Vec::new(),
            vel: Vec::new(),
            radius: Vec::new(),
            cluster: Vec::new(),
            pinned: Vec::new(),
            links: Vec::new(),
            cluster_ids: Vec::new(),
            hulls: Vec::new(),
            alpha: 0.0,
            alpha_target: 0.0,
            steps: 0,
            motion: 0.0,
            owed: 0.0,
            phase: Phase::Settled,
            structure: None,
        }
    }

    /// The forces.
    pub fn params(&self) -> &Params {
        &self.params
    }

    /// Changes the forces and lets the layout move to them.
    pub fn set_params(&mut self, params: Params) {
        if params != self.params {
            self.params = params;
            self.structure = None;
            self.heat(ALPHA_CHANGE);
        }
    }

    /// Takes the nodes, edges and clusters of `graph`: a node already laid out keeps its place, a new one starts
    /// near its cluster or its neighbours. Returns whether anything changed; a change warms the layout up.
    pub fn sync(&mut self, graph: &Graph) -> bool {
        self.sync_resolved(graph, &Resolved::new(graph))
    }

    pub(crate) fn sync_resolved(&mut self, graph: &Graph, r: &Resolved) -> bool {
        let structure = structure_hash(graph, r);
        if self.structure == Some(structure) {
            return false;
        }
        self.structure = Some(structure);
        let old: HashMap<NodeId, (Pos2, Vec2, Option<Pos2>)> = self
            .ids
            .drain(..)
            .zip(
                self.pos
                    .drain(..)
                    .zip(self.vel.drain(..))
                    .zip(self.pinned.drain(..)),
            )
            .map(|(id, ((p, v), pin))| (id, (p, v, pin)))
            .collect();
        let fresh = old.is_empty();
        let n = r.nodes.len();
        self.index.clear();
        self.radius.clear();
        self.cluster.clear();
        self.cluster_ids = r
            .clusters
            .iter()
            .map(|&c| graph.clusters()[c].id.clone())
            .collect();
        let mut placed = vec![false; n];
        let mut added = 0;
        for (i, &gi) in r.nodes.iter().enumerate() {
            let node = &graph.nodes()[gi];
            self.ids.push(node.id.clone());
            self.index.insert(node.id.clone(), i);
            self.radius.push(node.drawn_radius());
            self.cluster.push(r.cluster_of[i]);
            if let Some(&(p, v, pin)) = old.get(&node.id) {
                self.pos.push(p);
                self.vel.push(v);
                self.pinned.push(pin);
                placed[i] = true;
            } else {
                self.pos.push(Pos2::ZERO);
                self.vel.push(Vec2::ZERO);
                self.pinned.push(None);
                added += 1;
            }
        }
        let removed = old.len() + added - n;
        self.links = links(graph, r, &self.params);
        self.place(&placed);
        self.update_hulls();
        if fresh {
            self.alpha = 1.0;
            self.steps = 0;
            self.phase = Phase::Moving;
        } else if added + removed > 0 {
            self.heat(ALPHA_CHANGE);
        } else {
            // Only edges, sizes or clusters changed: let the layout follow them.
            self.heat(ALPHA_CHANGE * 0.5);
        }
        true
    }

    /// Throws the positions away and lays the graph out again from the start.
    pub fn restart(&mut self) {
        let placed = vec![false; self.ids.len()];
        self.vel.fill(Vec2::ZERO);
        self.pinned.fill(None);
        self.place(&placed);
        self.update_hulls();
        self.alpha = 1.0;
        self.alpha_target = 0.0;
        self.steps = 0;
        self.phase = Phase::Moving;
    }

    /// Warms the layout to at least `alpha` (0 to 1) so it moves again.
    pub fn heat(&mut self, alpha: f32) {
        self.alpha = self.alpha.max(alpha.clamp(0.0, 1.0));
        self.steps = 0;
        self.phase = Phase::Moving;
    }

    /// Keeps the heat at `alpha` (0 to 1) instead of cooling to rest; 0 lets it cool and settle from here.
    pub fn hold_heat(&mut self, alpha: f32) {
        self.alpha_target = alpha.clamp(0.0, 1.0);
        self.heat(self.alpha_target);
    }

    /// Holds node `id` at `at` while the rest moves around it (a drag); `None` lets it go.
    pub fn pin(&mut self, id: &NodeId, at: Option<Pos2>) {
        let Some(&i) = self.index.get(id) else {
            return;
        };
        self.pinned[i] = at;
        if let Some(p) = at {
            self.pos[i] = p;
            self.vel[i] = Vec2::ZERO;
            self.alpha_target = ALPHA_DRAG;
            self.heat(ALPHA_DRAG);
        } else if self.pinned.iter().all(Option::is_none) {
            self.alpha_target = 0.0;
        }
    }

    /// Where the layout is: moving, settled or stopped.
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Whether nodes still move.
    pub fn is_moving(&self) -> bool {
        self.phase == Phase::Moving
    }

    /// Steps run since the last start, change or drag.
    pub fn steps(&self) -> u32 {
        self.steps
    }

    /// The moves of all nodes in the last step together, in points.
    pub fn motion(&self) -> f32 {
        self.motion
    }

    /// The heat, 1 hot to 0 cold.
    pub fn alpha(&self) -> f32 {
        self.alpha
    }

    /// The position of node `id`, in points at 100 % zoom.
    pub fn position(&self, id: &NodeId) -> Option<Pos2> {
        self.index.get(id).map(|&i| self.pos[i])
    }

    /// Every node with its position, in the graph's order.
    pub fn positions(&self) -> impl Iterator<Item = (&NodeId, Pos2)> {
        self.ids.iter().zip(self.pos.iter().copied())
    }

    /// The outline of cluster `id`, if it holds a node.
    pub fn hull(&self, id: &ClusterId) -> Option<Hull> {
        self.cluster_ids
            .iter()
            .position(|c| c == id)
            .map(|i| self.hulls[i])
            .filter(|h| h.members > 0)
    }

    /// Every cluster with its outline, in the graph's order; a cluster without nodes has 0 members.
    pub fn hulls(&self) -> impl Iterator<Item = (&ClusterId, Hull)> {
        self.cluster_ids.iter().zip(self.hulls.iter().copied())
    }

    /// The box around every node and cluster outline; `Rect::NOTHING` for an empty layout.
    pub fn bounds(&self) -> Rect {
        let mut r = Rect::NOTHING;
        for (p, &rad) in self.pos.iter().zip(&self.radius) {
            r = r.union(Rect::from_center_size(*p, Vec2::splat(rad * 2.0)));
        }
        for h in self.hulls.iter().filter(|h| h.members > 0) {
            r = r.union(Rect::from_center_size(
                h.center,
                Vec2::splat(h.radius * 2.0),
            ));
        }
        r
    }

    /// Steps for a frame of `dt` seconds: as many as [`Params::steps_per_second`] asks, at most
    /// [`STEPS_PER_FRAME_MAX`] and [`PAIRS_PER_FRAME_MAX`] pairs, none once settled. Returns how many ran.
    pub fn advance(&mut self, dt: f32) -> usize {
        if !self.is_moving() {
            self.owed = 0.0;
            return 0;
        }
        let n = self.ids.len().max(2);
        let cap = (PAIRS_PER_FRAME_MAX / (n * (n - 1) / 2)).clamp(1, STEPS_PER_FRAME_MAX);
        let owed = (self.owed + dt.max(0.0) * self.params.steps_per_second).min(cap as f32);
        // Within 0 to the cap, so the cast is exact.
        let steps = (owed.floor() as usize).max(1);
        self.owed = (owed - steps as f32).max(0.0);
        let mut ran = 0;
        while ran < steps && self.is_moving() {
            self.step();
            ran += 1;
        }
        ran
    }

    /// Runs steps until the layout settles or stops, at most `steps_max`; returns how many ran.
    pub fn run(&mut self, steps_max: u32) -> u32 {
        let mut ran = 0;
        while ran < steps_max && self.is_moving() {
            self.step();
            ran += 1;
        }
        ran
    }

    /// One step: forces, motion, corrections. Returns the moves of all nodes together, in points.
    pub fn step(&mut self) -> f32 {
        if self.ids.is_empty() {
            self.phase = Phase::Settled;
            self.motion = 0.0;
            return 0.0;
        }
        let before = self.pos.clone();
        self.alpha += (self.alpha_target - self.alpha) * self.params.alpha_decay;
        self.link_forces();
        self.repulsion();
        self.update_hulls();
        self.cluster_forces();
        self.integrate();
        self.collide();
        self.update_hulls();
        self.separate_clusters();
        self.update_hulls();
        self.motion = before
            .iter()
            .zip(&self.pos)
            .map(|(a, b)| a.distance(*b))
            .sum();
        self.steps = self.steps.saturating_add(1);
        if self.alpha < self.params.alpha_min && self.motion < self.params.settle_motion {
            self.phase = Phase::Settled;
        } else if self.steps >= STEPS_MAX && self.alpha_target == 0.0 {
            // Held heat (a drag, `hold_heat`) moves on purpose and never gives up.
            self.phase = Phase::Stopped;
        }
        self.motion
    }

    fn link_forces(&mut self) {
        let alpha = self.alpha;
        for l in &self.links {
            let pa = self.pos[l.a] + self.vel[l.a];
            let pb = self.pos[l.b] + self.vel[l.b];
            let mut d = pb - pa;
            if d.length_sq() < 1e-6 {
                d = jiggle(l.a, l.b);
            }
            let len = d.length();
            let d = d * ((len - l.length) / len * alpha * l.strength);
            self.vel[l.b] -= d * l.bias;
            self.vel[l.a] += d * (1.0 - l.bias);
        }
    }

    fn repulsion(&mut self) {
        let k = self.params.repulsion * self.alpha;
        let n = self.pos.len();
        for i in 0..n {
            for j in i + 1..n {
                let mut d = self.pos[j] - self.pos[i];
                if d.length_sq() < 1e-6 {
                    d = jiggle(i, j);
                }
                let near = self.radius[i] + self.radius[j];
                let l2 = d.length_sq().max(near * near);
                let push = d * (k / l2);
                self.vel[i] -= push;
                self.vel[j] += push;
            }
        }
    }

    fn cluster_forces(&mut self) {
        let pull = self.params.cluster_pull * self.alpha;
        let gravity = self.params.gravity * self.alpha;
        for i in 0..self.pos.len() {
            if let Some(c) = self.cluster[i] {
                let to = self.hulls[c].center - self.pos[i];
                self.vel[i] += to * pull;
            }
            self.vel[i] -= self.pos[i].to_vec2() * gravity;
        }
    }

    fn integrate(&mut self) {
        let keep = 1.0 - self.params.velocity_decay.clamp(0.0, 1.0);
        for i in 0..self.pos.len() {
            if let Some(p) = self.pinned[i] {
                self.pos[i] = p;
                self.vel[i] = Vec2::ZERO;
            } else {
                self.vel[i] *= keep;
                self.pos[i] += self.vel[i];
            }
        }
    }

    /// Pushes overlapping nodes apart, each by its share: a pinned node does not move.
    fn collide(&mut self) {
        let gap = self.params.node_gap;
        let n = self.pos.len();
        for i in 0..n {
            for j in i + 1..n {
                let min = self.radius[i] + self.radius[j] + gap;
                let mut d = self.pos[j] - self.pos[i];
                let l2 = d.length_sq();
                if l2 >= min * min {
                    continue;
                }
                if l2 < 1e-6 {
                    d = jiggle(i, j);
                }
                let len = d.length();
                let shift = d * ((min - len) / len * OVERLAP_SHARE);
                let (wi, wj) = shares(self.pinned[i].is_some(), self.pinned[j].is_some());
                self.pos[i] -= shift * wi;
                self.pos[j] += shift * wj;
            }
        }
    }

    /// Pushes overlapping cluster outlines apart, and nodes outside clusters out of the outlines, weighted by
    /// how many nodes each side holds.
    fn separate_clusters(&mut self) {
        let gap = self.params.cluster_gap;
        let k = self.hulls.len();
        // Moves per cluster, applied to all its members at once.
        let mut moves = vec![Vec2::ZERO; k];
        for a in 0..k {
            for b in a + 1..k {
                let (ha, hb) = (self.hulls[a], self.hulls[b]);
                if ha.members == 0 || hb.members == 0 {
                    continue;
                }
                if let Some(shift) =
                    overlap(ha.center, hb.center, ha.radius + hb.radius + gap, a, b)
                {
                    let (wa, wb) = weights(ha.members, hb.members);
                    moves[a] -= shift * wa;
                    moves[b] += shift * wb;
                }
            }
        }
        for i in 0..self.pos.len() {
            if self.cluster[i].is_some() {
                continue;
            }
            for (c, h) in self.hulls.iter().enumerate() {
                if h.members == 0 {
                    continue;
                }
                let min = h.radius + self.radius[i] + gap * 0.5;
                if let Some(shift) = overlap(h.center, self.pos[i], min, c, i) {
                    let (wc, wi) = weights(h.members, 1);
                    moves[c] -= shift * wc;
                    if self.pinned[i].is_none() {
                        self.pos[i] += shift * wi;
                    }
                }
            }
        }
        for i in 0..self.pos.len() {
            if let Some(c) = self.cluster[i]
                && self.pinned[i].is_none()
            {
                self.pos[i] += moves[c];
            }
        }
    }

    fn update_hulls(&mut self) {
        let k = self.cluster_ids.len();
        let mut sum = vec![Vec2::ZERO; k];
        let mut count = vec![0usize; k];
        for (i, c) in self.cluster.iter().enumerate() {
            if let Some(c) = *c {
                sum[c] += self.pos[i].to_vec2();
                count[c] += 1;
            }
        }
        self.hulls = (0..k)
            .map(|c| Hull {
                // A cluster of no nodes has no centre; it is skipped wherever members is 0.
                center: if count[c] > 0 {
                    (sum[c] / count[c] as f32).to_pos2()
                } else {
                    Pos2::ZERO
                },
                radius: 0.0,
                members: count[c],
            })
            .collect();
        let pad = self.params.cluster_padding;
        for (i, c) in self.cluster.iter().enumerate() {
            if let Some(c) = *c {
                let h = &mut self.hulls[c];
                h.radius = h
                    .radius
                    .max(h.center.distance(self.pos[i]) + self.radius[i] + pad);
            }
        }
    }

    /// Places the nodes not yet `placed`: in a cluster around its centre (a new cluster on a ring around the
    /// others), outside clusters at the mean of their placed neighbours or around the origin.
    fn place(&mut self, placed: &[bool]) {
        let n = self.ids.len();
        let k = self.cluster_ids.len();
        let spacing = self.params.link_length * 0.5;
        // Cluster centres: the mean of their placed nodes, or a free spot on the ring.
        let mut members = vec![0usize; k];
        let mut sum = vec![Vec2::ZERO; k];
        let mut known = vec![0usize; k];
        for i in 0..n {
            if let Some(c) = self.cluster[i] {
                members[c] += 1;
                if placed[i] {
                    sum[c] += self.pos[i].to_vec2();
                    known[c] += 1;
                }
            }
        }
        let size = |m: usize| spacing * (m as f32 + 0.5).sqrt() + spacing;
        let around: f32 = members
            .iter()
            .map(|&m| 2.0 * size(m) + self.params.cluster_gap)
            .sum();
        let ring = (around / TAU).max(members.iter().map(|&m| size(m)).fold(0.0, f32::max));
        let centers: Vec<Pos2> = (0..k)
            .map(|c| {
                if known[c] > 0 {
                    (sum[c] / known[c] as f32).to_pos2()
                } else {
                    let turn = TAU * c as f32 / k as f32 - PI * 0.5;
                    pos2(ring * turn.cos(), ring * turn.sin())
                }
            })
            .collect();
        // One counter per cluster, the last one for nodes outside clusters.
        let mut nth = known.clone();
        nth.push(0);
        for i in 0..n {
            if placed[i] {
                continue;
            }
            if let Some(c) = self.cluster[i] {
                self.pos[i] = centers[c] + phyllotaxis(nth[c], spacing);
                nth[c] += 1;
            }
        }
        // Outside clusters: after the clustered ones, so their neighbours have places.
        let mut neighbours: Vec<Vec<usize>> = vec![Vec::new(); n];
        for l in &self.links {
            neighbours[l.a].push(l.b);
            neighbours[l.b].push(l.a);
        }
        let free = k;
        for i in 0..n {
            if placed[i] || self.cluster[i].is_some() {
                continue;
            }
            let at: Vec<Pos2> = neighbours[i]
                .iter()
                .filter(|&&j| placed[j] || self.cluster[j].is_some())
                .map(|&j| self.pos[j])
                .collect();
            let base = if at.is_empty() {
                Pos2::ZERO
            } else {
                let sum = at.iter().fold(Vec2::ZERO, |s, p| s + p.to_vec2());
                (sum / at.len() as f32).to_pos2()
            };
            self.pos[i] = base + phyllotaxis(nth[free], spacing);
            nth[free] += 1;
        }
    }
}

/// Every drawn edge as a spring: shorter and stronger inside a cluster, the correction shared by degree.
fn links(graph: &Graph, r: &Resolved, p: &Params) -> Vec<Link> {
    let mut degree = vec![0u32; r.nodes.len()];
    for &(_, a, b) in &r.edges {
        degree[a] += 1;
        degree[b] += 1;
    }
    r.edges
        .iter()
        .map(|&(e, a, b)| {
            let inside = r.cluster_of[a].is_some() && r.cluster_of[a] == r.cluster_of[b];
            let (length, strength) = if inside {
                (p.link_length, p.link_strength)
            } else {
                (p.link_length_across, p.link_strength_across)
            };
            let (da, db) = (degree[a] as f32, degree[b] as f32);
            Link {
                a,
                b,
                length: length
                    + (graph.nodes()[r.nodes[a]].drawn_radius()
                        + graph.nodes()[r.nodes[b]].drawn_radius()),
                strength: strength * graph.edges()[e].used_strength() / da.min(db),
                bias: da / (da + db),
            }
        })
        .collect()
}

/// A hash of what the layout depends on: nodes, their sizes and clusters, the drawn edges and their strengths.
fn structure_hash(graph: &Graph, r: &Resolved) -> u64 {
    let mut h = DefaultHasher::new();
    for (i, &gi) in r.nodes.iter().enumerate() {
        let n = &graph.nodes()[gi];
        n.id.hash(&mut h);
        n.drawn_radius().to_bits().hash(&mut h);
        r.cluster_of[i].hash(&mut h);
    }
    for &c in &r.clusters {
        graph.clusters()[c].id.hash(&mut h);
    }
    for &(e, a, b) in &r.edges {
        (a, b).hash(&mut h);
        graph.edges()[e].used_strength().to_bits().hash(&mut h);
    }
    h.finish()
}

/// The `i`-th point of a sunflower spiral, `spacing` apart: dense and even, the first one near the centre.
fn phyllotaxis(i: usize, spacing: f32) -> Vec2 {
    let golden = PI * (3.0 - 5.0_f32.sqrt());
    let i = i as f32;
    Vec2::angled(i * golden) * (spacing * (0.5 + i).sqrt())
}

/// A small fixed direction for two points that coincide, different per pair so they part.
fn jiggle(i: usize, j: usize) -> Vec2 {
    let mut h = DefaultHasher::new();
    (i, j).hash(&mut h);
    // The low 16 bits as an angle.
    let turn = (h.finish() & 0xffff) as f32 / 65_536.0 * TAU;
    Vec2::angled(turn) * 1e-2
}

/// The shift that parts two circles centred `min` too close, or `None` when they do not overlap.
fn overlap(a: Pos2, b: Pos2, min: f32, i: usize, j: usize) -> Option<Vec2> {
    let mut d = b - a;
    let l2 = d.length_sq();
    if l2 >= min * min {
        return None;
    }
    if l2 < 1e-6 {
        d = jiggle(i, j);
    }
    let len = d.length();
    Some(d * ((min - len) / len * OVERLAP_SHARE))
}

/// Shares of a correction for two sides of `na` and `nb` nodes: the heavier side moves less.
fn weights(na: usize, nb: usize) -> (f32, f32) {
    let (a, b) = (na as f32, nb as f32);
    (b / (a + b), a / (a + b))
}

/// Shares of a correction between two nodes: half each, all of it for the one that is not pinned.
fn shares(pinned_a: bool, pinned_b: bool) -> (f32, f32) {
    match (pinned_a, pinned_b) {
        (true, true) => (0.0, 0.0),
        (true, false) => (0.0, 1.0),
        (false, true) => (1.0, 0.0),
        (false, false) => (0.5, 0.5),
    }
}

#[cfg(test)]
mod tests;
