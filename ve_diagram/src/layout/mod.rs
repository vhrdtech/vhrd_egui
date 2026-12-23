//! The layered layout (DIAG-2): columns from left to right, few crossings, edges at right angles that keep clear
//! of every node and frame.
//!
//! A frame is laid out on its own first and then stands in the one around it as a single box; an edge that crosses
//! its line does so at a pin, which is a port of that box. So nothing of one frame can overlap another, and a
//! change inside a frame leaves the inside of the others alone. One level takes these steps:
//!
//! 1. `columns`: a column for every box, by the longest way that leads to it.
//! 2. `order`: an order in every column, with an edge's bends as places of their own.
//! 3. `place`: the heights, as straight as the order allows.
//! 4. `route`: the vertical parts of the edges, on tracks of their own between the columns.
//!
//! Everything follows the order of the input and plain arithmetic, so the same diagram gives the same picture on
//! every machine.

mod columns;
mod level;
mod order;
mod place;
mod route;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::Arc;

use egui::{Pos2, Rect, Vec2, pos2, vec2};

use crate::boxes::{Fitted, Font, Measure, NodeBox, round_up};
use crate::model::{Column, Diagram, EdgeId, FrameId, Node, NodeId, PortPlace, Resolved, Side};
use crate::style::Style;
use level::{At, Item, Level, Solved, Tip, Wire};

/// A port as the layout sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Socket {
    side: Side,
    /// Below the node's top.
    y: f32,
    /// Its place among the node's ports from top to bottom, within 0 to 1; the same while the node is folded.
    rank: f32,
}

/// A node as the layout sees it.
#[derive(Clone, Debug, PartialEq)]
struct Shape {
    size: Vec2,
    column: Column,
    frame: Option<usize>,
    sockets: Vec<Socket>,
}

type Ending = (usize, Option<usize>);

/// All the layout depends on. While it stays the same, so does the placing.
#[derive(Clone, Debug, PartialEq)]
struct Input {
    style: Style,
    nodes: Vec<Shape>,
    /// The parent and the width of the title.
    frames: Vec<(Option<usize>, f32)>,
    links: Vec<(Ending, Ending)>,
    /// The straight piece each link needs at its end for its switch.
    rooms: Vec<f32>,
}

/// A mark on the ways of a bundle: where they part, or a pin where they cross a frame's line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mark {
    pub at: Pos2,
    pub is_pin: bool,
    /// The links that pass it.
    pub links: Vec<usize>,
}

/// Where everything went.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Placing {
    pub nodes: Vec<Rect>,
    pub frames: Vec<Rect>,
    /// The corners of each link's way; empty for one there was no room for.
    pub ways: Vec<Vec<Pos2>>,
    /// The bundle each link belongs to: the links from one port.
    pub nets: Vec<usize>,
    pub marks: Vec<Mark>,
    pub bounds: Option<Rect>,
}

/// A diagram laid out: where its nodes, frames and edges are, in points at 100 % zoom.
#[derive(Clone, Debug)]
pub struct Layout {
    pub(crate) resolved: Resolved,
    pub(crate) boxes: Vec<NodeBox>,
    pub(crate) frame_titles: Vec<Fitted>,
    pub(crate) placing: Arc<Placing>,
    input: Input,
    node_ids: Vec<NodeId>,
    frame_ids: Vec<FrameId>,
    edge_ids: Vec<EdgeId>,
}

impl Layout {
    /// Lays `diagram` out; `measure` says how wide its texts are.
    pub fn new(diagram: &Diagram, style: &Style, measure: &mut impl Measure) -> Self {
        Self::build(diagram, style, measure, None)
    }

    /// Lays `diagram` out after `self`: a node that stays keeps at least the width it had, so a number that gets
    /// shorter moves nothing. When only texts and colours changed, everything stays where it is.
    #[must_use]
    pub fn next(&self, diagram: &Diagram, style: &Style, measure: &mut impl Measure) -> Self {
        Self::build(diagram, style, measure, Some(self))
    }

    fn build(
        diagram: &Diagram,
        style: &Style,
        measure: &mut impl Measure,
        before: Option<&Self>,
    ) -> Self {
        let resolved = diagram.resolve();
        let learned: BTreeMap<&NodeId, (f32, bool)> = before
            .into_iter()
            .flat_map(|l| l.node_ids.iter().zip(&l.boxes))
            .map(|(id, b)| (id, (b.size.x, b.is_folded)))
            .collect();
        let mut boxes = Vec::with_capacity(resolved.nodes.len());
        let mut shapes = Vec::with_capacity(resolved.nodes.len());
        for &(at, frame) in &resolved.nodes {
            let node = &diagram.nodes[at];
            let mut b = NodeBox::new(node, style, measure);
            if let Some(&(width, folded)) = learned.get(&node.id)
                && folded == b.is_folded
            {
                b.size.x = b.size.x.max(width);
            }
            shapes.push(Shape {
                size: b.size,
                column: node.column,
                frame,
                sockets: sockets(node, &b),
            });
            boxes.push(b);
        }
        let frame_titles: Vec<Fitted> = resolved
            .frames
            .iter()
            .map(|&(at, _)| Fitted::new(&diagram.frames[at].title, Font::Label, style, measure))
            .collect();
        let input = Input {
            style: *style,
            nodes: shapes,
            frames: resolved
                .frames
                .iter()
                .zip(&frame_titles)
                .map(|(&(_, parent), t)| (parent, t.width))
                .collect(),
            links: resolved.links.iter().map(|l| (l.from, l.to)).collect(),
            rooms: resolved
                .links
                .iter()
                .map(|l| match diagram.edges[l.edge].switch {
                    Some(_) => style.switch.max(0.0).ceil(),
                    None => 0.0,
                })
                .collect(),
        };
        let placing = match before {
            Some(b) if b.input == input => b.placing.clone(),
            _ => Arc::new(solve(&input)),
        };
        Self {
            node_ids: resolved
                .nodes
                .iter()
                .map(|n| diagram.nodes[n.0].id.clone())
                .collect(),
            frame_ids: resolved
                .frames
                .iter()
                .map(|f| diagram.frames[f.0].id.clone())
                .collect(),
            edge_ids: resolved
                .links
                .iter()
                .map(|l| diagram.edges[l.edge].id.clone())
                .collect(),
            resolved,
            boxes,
            frame_titles,
            placing,
            input,
        }
    }

    /// The nodes with their places, in the order given.
    pub fn nodes(&self) -> impl Iterator<Item = (&NodeId, Rect)> {
        self.node_ids.iter().zip(self.placing.nodes.iter().copied())
    }

    /// The frames with their places, in the order given.
    pub fn frames(&self) -> impl Iterator<Item = (&FrameId, Rect)> {
        self.frame_ids
            .iter()
            .zip(self.placing.frames.iter().copied())
    }

    /// The edges with the corners of their ways, from end to end. The way of an edge that was
    /// [left out](Self::left_out) is empty.
    pub fn edges(&self) -> impl Iterator<Item = (&EdgeId, &[Pos2])> {
        self.edge_ids
            .iter()
            .zip(self.placing.ways.iter().map(Vec::as_slice))
    }

    /// Around everything; `None` for an empty diagram.
    pub fn bounds(&self) -> Option<Rect> {
        self.placing.bounds
    }

    /// How many edges there was no room for: a level of the diagram takes [`BENDS_MAX`] bends.
    pub fn left_out(&self) -> usize {
        self.placing.ways.iter().filter(|w| w.is_empty()).count()
    }

    pub(crate) fn node_id(&self, at: usize) -> &NodeId {
        &self.node_ids[at]
    }

    pub(crate) fn frame_id(&self, at: usize) -> &FrameId {
        &self.frame_ids[at]
    }

    pub(crate) fn edge_id(&self, at: usize) -> &EdgeId {
        &self.edge_ids[at]
    }

    /// Whether nothing moved from `other` to `self`.
    pub(crate) fn is_placed_as(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.placing, &other.placing)
    }
}

pub use level::BENDS_MAX;

fn sockets(node: &Node, b: &NodeBox) -> Vec<Socket> {
    let key = |i: usize| match node.ports[i].place {
        PortPlace::Title => (0, 0),
        PortPlace::Row(row) if row < node.rows.len() => (2, row),
        PortPlace::Line | PortPlace::Row(_) => (1, i),
    };
    let count = b.ports.len();
    b.ports
        .iter()
        .map(|p| {
            let above = (0..count).filter(|&o| key(o) < key(p.port)).count();
            Socket {
                side: node.ports[p.port].side,
                y: p.y,
                rank: rank(above, count),
            }
        })
        .collect()
}

/// A place within 0 to 1 for something with `above` of `count` others above it.
fn rank(above: usize, count: usize) -> f32 {
    (above + 1) as f32 / (count + 2) as f32
}

/// A container of the diagram: a frame by its index, or the whole diagram.
type Holder = Option<usize>;

struct Solver<'a> {
    input: &'a Input,
    /// Each node's item in its container's level.
    node_items: Vec<usize>,
    frame_items: Vec<usize>,
    solved: Vec<Option<Solved>>,
    /// The parts of each link: the container's level and the wire in it, from end to end.
    parts: Vec<Vec<(Holder, usize)>>,
    nets: Vec<usize>,
}

fn solve(input: &Input) -> Placing {
    let mut solver = Solver::new(input);
    let mut frames: Vec<usize> = (0..input.frames.len()).collect();
    frames.sort_by_key(|&f| std::cmp::Reverse(solver.above(Some(f)).count()));
    for f in frames {
        solver.solved[f] = Some(solver.level(Some(f)));
    }
    let root = solver.level(None);
    solver.collect(&root)
}

impl<'a> Solver<'a> {
    fn new(input: &'a Input) -> Self {
        let mut counts = vec![0; input.frames.len() + 1];
        let mut next = |holder: Holder| {
            let count = &mut counts[holder.map_or(0, |f| f + 1)];
            *count += 1;
            *count - 1
        };
        let node_items = input.nodes.iter().map(|n| next(n.frame)).collect();
        let frame_items = input.frames.iter().map(|f| next(f.0)).collect();
        let mut nets = BTreeMap::new();
        Self {
            input,
            node_items,
            frame_items,
            solved: vec![None; input.frames.len()],
            parts: vec![Vec::new(); input.links.len()],
            nets: input
                .links
                .iter()
                .map(|(from, _)| {
                    let next = nets.len();
                    *nets.entry(*from).or_insert(next)
                })
                .collect(),
        }
    }

    /// The containers from `holder` outwards, the whole diagram left out.
    fn above(&self, holder: Holder) -> impl Iterator<Item = usize> {
        std::iter::successors(holder, |&f| self.input.frames[f].0)
    }

    /// Lays out what is directly in `holder`; the frames in it are done.
    fn level(&mut self, holder: Holder) -> Solved {
        let style = &self.input.style;
        let mut items: Vec<Item> = Vec::new();
        for n in self.input.nodes.iter().filter(|n| n.frame == holder) {
            items.push(Item {
                size: n.size,
                column: n.column,
            });
        }
        for (f, (parent, _)) in self.input.frames.iter().enumerate() {
            if *parent == holder {
                items.push(Item {
                    size: self.frame_size(f),
                    column: Column::Auto,
                });
            }
        }
        let mut wires: Vec<Wire> = Vec::new();
        let mut known: BTreeMap<(usize, Ends), usize> = BTreeMap::new();
        for link in 0..self.input.links.len() {
            let Some((from, to)) = self.ends_in(holder, link) else {
                continue;
            };
            let net = self.nets[link];
            let key = (net, (from, to));
            let wire = *known.entry(key).or_insert_with(|| {
                wires.push(Wire {
                    net,
                    from: self.tip(from, net, Side::Right),
                    to: self.tip(to, net, Side::Left),
                });
                wires.len() - 1
            });
            if matches!(to, Stand::Node(..)) {
                let room = &mut wires[wire].to.room;
                *room = room.max(self.input.rooms[link]);
            }
            self.parts[link].push((holder, wire));
        }
        let min_width = holder.map_or(0.0, |f| {
            round_up(self.input.frames[f].1 + 2.0 * style.pad, style)
        });
        Level {
            style,
            items,
            wires,
            border: if holder.is_some() {
                style.frame_pad
            } else {
                0.0
            },
            min_width,
        }
        .solve()
    }

    fn frame_size(&self, f: usize) -> Vec2 {
        let style = &self.input.style;
        let inside = self.solved[f].as_ref().map_or(Vec2::ZERO, |s| s.size);
        vec2(
            inside.x,
            style.frame_title + inside.y + style.frame_pad.max(style.edge_gap),
        )
    }

    /// The ends of `link` as seen in `holder`, when a part of it is there.
    fn ends_in(&self, holder: Holder, link: usize) -> Option<Ends> {
        let (from, to) = self.input.links[link];
        let inside = |node: usize| {
            let mut child = Stand::Node(node, None);
            let mut at = self.input.nodes[node].frame;
            loop {
                if at == holder {
                    return Some(child);
                }
                let f = at?;
                child = Stand::Frame(f);
                at = self.input.frames[f].0;
            }
        };
        let with_port = |stand: Stand, port| match stand {
            Stand::Node(n, _) => Stand::Node(n, port),
            other => other,
        };
        match (inside(from.0), inside(to.0)) {
            // Both in the same frame here: the edge stays inside that one.
            (Some(Stand::Frame(a)), Some(Stand::Frame(b))) if a == b => None,
            (Some(a), Some(b)) => Some((with_port(a, from.1), with_port(b, to.1))),
            (Some(a), None) => Some((with_port(a, from.1), Stand::Pin)),
            (None, Some(b)) => Some((Stand::Pin, with_port(b, to.1))),
            (None, None) => None,
        }
    }

    /// Where the edge of `net` meets `stand`; at a title or a pin it does so on `side`.
    fn tip(&self, stand: Stand, net: usize, side: Side) -> Tip {
        match stand {
            Stand::Node(n, port) => {
                let node = &self.input.nodes[n];
                let socket = port.map_or(
                    Socket {
                        side,
                        y: self.input.style.header / 2.0,
                        rank: rank(0, node.sockets.len()),
                    },
                    |p| node.sockets[p],
                );
                Tip {
                    at: At::Item(self.node_items[n]),
                    side: socket.side,
                    y: socket.y,
                    rank: socket.rank,
                    room: 0.0,
                }
            }
            Stand::Frame(f) => {
                let pins = self.solved[f].as_ref().map(|s| s.pins(side));
                let (above, y, count) = pins
                    .and_then(|pins| {
                        let at = pins.iter().position(|p| p.0 == net)?;
                        Some((at, pins[at].1, pins.len()))
                    })
                    .unwrap_or_default();
                Tip {
                    at: At::Item(self.frame_items[f]),
                    side,
                    y: self.input.style.frame_title + y,
                    rank: rank(above, count),
                    room: 0.0,
                }
            }
            Stand::Pin => Tip {
                at: At::Pin,
                side,
                y: 0.0,
                rank: 0.5,
                room: 0.0,
            },
        }
    }

    /// Puts the levels together, each frame's at its place.
    fn collect(self, root: &Solved) -> Placing {
        let input = self.input;
        let mut out = Placing {
            nets: self.nets.clone(),
            ..Placing::default()
        };
        let title = vec2(0.0, input.style.frame_title);
        // Where each frame's inside starts; the outer ones first.
        let mut origins = vec![Vec2::ZERO; input.frames.len()];
        out.frames = vec![Rect::ZERO; input.frames.len()];
        let mut frames: Vec<usize> = (0..input.frames.len()).collect();
        frames.sort_by_key(|&f| self.above(Some(f)).count());
        let level = |holder: Holder| holder.map_or(Some(root), |f| self.solved[f].as_ref());
        let place = |origins: &[Vec2], holder: Holder, item: usize| {
            let origin = holder.map_or(Vec2::ZERO, |f| origins[f]);
            level(holder).map_or(Pos2::ZERO, |l| l.places[item] + origin)
        };
        for f in frames {
            let at = place(&origins, input.frames[f].0, self.frame_items[f]);
            origins[f] = at.to_vec2() + title;
            out.frames[f] = Rect::from_min_size(at, self.frame_size(f));
        }
        out.nodes = input
            .nodes
            .iter()
            .zip(&self.node_items)
            .map(|(n, &item)| Rect::from_min_size(place(&origins, n.frame, item), n.size))
            .collect();
        for (link, parts) in self.parts.iter().enumerate() {
            out.ways.push(self.way(link, parts, root, &origins));
        }
        for holder in std::iter::once(None).chain((0..input.frames.len()).map(Some)) {
            let origin = holder.map_or(Vec2::ZERO, |f| origins[f]);
            let Some(level) = level(holder) else {
                continue;
            };
            let pins = [(Side::Left, 0.0), (Side::Right, level.size.x)];
            let pins = pins.into_iter().flat_map(|(side, x)| {
                let pins = level.pins(side).iter();
                pins.map(move |&(net, y)| (net, pos2(x, y), true))
            });
            let dots = level.dots.iter().map(|&(net, at)| (net, at, false));
            for (net, at, is_pin) in pins.chain(dots) {
                let at = at + origin;
                let passes = |link: &usize| self.nets[*link] == net && is_on(&out.ways[*link], at);
                let links = (0..out.ways.len()).filter(passes).collect();
                out.marks.push(Mark { at, is_pin, links });
            }
        }
        let ways = out.ways.iter().flatten().copied();
        let points = ways.chain(
            out.nodes
                .iter()
                .chain(&out.frames)
                .flat_map(|r| [r.min, r.max]),
        );
        out.bounds = points.fold(None, |b: Option<Rect>, p| {
            Some(b.map_or(Rect::from_min_max(p, p), |b| {
                b.union(Rect::from_min_max(p, p))
            }))
        });
        out
    }

    /// The whole way of `link`: its parts from the start's frame outwards, then into the end's.
    fn way(
        &self,
        link: usize,
        parts: &[(Holder, usize)],
        root: &Solved,
        origins: &[Vec2],
    ) -> Vec<Pos2> {
        let (from, _) = self.input.links[link];
        let of_start: Vec<usize> = self.above(self.input.nodes[from.0].frame).collect();
        // The parts were added from the deepest container outwards; those around the end alone go last, inwards.
        let (mut way, mut inwards) = (Vec::new(), Vec::new());
        for &(holder, wire) in parts {
            let level = holder.map_or(Some(root), |f| self.solved[f].as_ref());
            let origin = holder.map_or(Vec2::ZERO, |f| origins[f]);
            let part: Vec<Pos2> = level
                .into_iter()
                .flat_map(|l| &l.ways[wire])
                .map(|&p| p + origin)
                .collect();
            if part.is_empty() {
                return part;
            }
            if holder.is_none_or(|f| of_start.contains(&f)) {
                way.push(part);
            } else {
                inwards.push(part);
            }
        }
        way.extend(inwards.into_iter().rev());
        let mut points: Vec<Pos2> = way.into_iter().flatten().collect();
        straighten(&mut points);
        points
    }
}

/// What an edge meets in a level: a node, at a port of it, a frame, or the level's own border.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stand {
    Node(usize, Option<usize>),
    Frame(usize),
    Pin,
}

type Ends = (Stand, Stand);

/// Whether `way` passes `p`.
fn is_on(way: &[Pos2], p: Pos2) -> bool {
    way.windows(2)
        .any(|s| Rect::from_two_pos(s[0], s[1]).contains(p))
}

/// Drops the points a line passes straight through.
fn straighten(points: &mut Vec<Pos2>) {
    let mut kept: Vec<Pos2> = Vec::with_capacity(points.len());
    for &p in points.iter() {
        if kept.last() == Some(&p) {
            continue;
        }
        if let [.., a, b] = kept[..]
            && ((a.x == b.x && b.x == p.x) || (a.y == b.y && b.y == p.y))
        {
            kept.pop();
        }
        kept.push(p);
    }
    *points = kept;
}
