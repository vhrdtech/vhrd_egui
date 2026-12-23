//! The picture as a list of shapes: the canvas and the SVG export draw the same one (DIAG-3, DIAG-4).

use std::sync::Arc;

use std::collections::BTreeMap;

use egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};
use ve_device::{Flow, State};
use ve_theme::Tokens;
use ve_theme::contrast::contrast;

use crate::boxes::{Fitted, Font, lead};
use crate::layout::Layout;
use crate::model::{Arrow, Diagram, Edge, Link, Side, Switch};
use crate::style::Style;

/// The pale ground under the pointer: this much of the text's ink.
const POINTED: f32 = 0.07;
/// Between the lines of the hatch of what cannot be used now.
const HATCH_GAP: f32 = 8.0;
/// A dot of a dotted line, and the gap after it.
const DOTS: (f32, f32) = (2.0, 4.0);

/// Which corners of a rectangle are round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    /// All four.
    All,
    /// The upper two.
    Top,
}

/// The side a text keeps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// It starts at its place.
    Left,
    /// It ends there.
    Right,
}

/// One shape of a [`Picture`], in points at 100 % zoom.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A rectangle, filled, with a line around it, or both.
    Rect {
        /// Its place.
        rect: Rect,
        /// Its corner radius.
        radius: f32,
        /// The round corners.
        round: Round,
        /// Its inside.
        fill: Option<Color32>,
        /// Its line's width and colour.
        line: Option<(f32, Color32)>,
    },
    /// A line through some points.
    Line {
        /// Its corners.
        points: Vec<Pos2>,
        /// Its width.
        width: f32,
        /// Its colour.
        color: Color32,
        /// The lengths of its dashes and of the gaps; none when whole.
        dash: Option<(f32, f32)>,
    },
    /// A filled triangle.
    Triangle {
        /// Its corners.
        points: [Pos2; 3],
        /// Its colour.
        color: Color32,
    },
    /// A filled circle.
    Dot {
        /// Its middle.
        center: Pos2,
        /// Its radius.
        radius: f32,
        /// Its colour.
        color: Color32,
    },
    /// A line of text.
    Text {
        /// The middle of the side it keeps to.
        at: Pos2,
        /// That side.
        align: Align,
        /// What it says.
        text: Arc<str>,
        /// The kind of text.
        font: Font,
        /// Its size.
        size: f32,
        /// How wide it is.
        width: f32,
        /// Its colour.
        color: Color32,
    },
}

impl Shape {
    /// What it covers.
    pub fn bounds(&self) -> Rect {
        match self {
            Self::Rect { rect, line, .. } => rect.expand(line.map_or(0.0, |l| l.0)),
            Self::Line { points, width, .. } => Rect::from_points(points).expand(*width),
            Self::Triangle { points, .. } => Rect::from_points(points),
            Self::Dot { center, radius, .. } => {
                Rect::from_center_size(*center, Vec2::splat(2.0 * radius))
            }
            Self::Text {
                at,
                align,
                size,
                width,
                ..
            } => {
                let left = match align {
                    Align::Left => at.x,
                    Align::Right => at.x - width,
                };
                Rect::from_min_size(pos2(left, at.y - size), vec2(*width, 2.0 * size))
            }
        }
    }
}

/// An item of the diagram by index, as the layout holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Node(usize),
    Edge(usize),
    Frame(usize),
}

/// What stands out: an item with all that belongs to it, the selected one, and where pointer and keyboard are.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Emphasis {
    pub lit: Option<Part>,
    /// How far the rest has faded, 0 to 1.
    pub level: f32,
    pub selected: Option<Part>,
    pub pointed: Option<Part>,
    pub focused: Option<Part>,
}

/// A diagram as drawn: shapes from the lowest to the topmost.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Behind everything.
    pub ground: Color32,
    /// Around everything.
    pub bounds: Rect,
    /// From the lowest to the topmost.
    pub shapes: Vec<Shape>,
}

impl Picture {
    /// The picture of `diagram`, laid out as `layout`, in the colours of `tokens`, with nothing hovered or selected.
    pub fn new(diagram: &Diagram, layout: &Layout, style: &Style, tokens: &Tokens) -> Self {
        Self::with_emphasis(diagram, layout, style, tokens, &Emphasis::default())
    }

    pub(crate) fn with_emphasis(
        diagram: &Diagram,
        layout: &Layout,
        style: &Style,
        tokens: &Tokens,
        emphasis: &Emphasis,
    ) -> Self {
        let mut pen = Pen {
            diagram,
            layout,
            style,
            tokens,
            emphasis,
            shapes: Vec::new(),
        };
        pen.frames();
        pen.edges();
        for at in 0..layout.boxes.len() {
            pen.node(at);
        }
        Self {
            ground: tokens.colors.bg,
            bounds: layout.bounds().unwrap_or(Rect::ZERO),
            shapes: pen.shapes,
        }
    }
}

struct Pen<'a> {
    diagram: &'a Diagram,
    layout: &'a Layout,
    style: &'a Style,
    tokens: &'a Tokens,
    emphasis: &'a Emphasis,
    shapes: Vec<Shape>,
}

/// How an edge is drawn.
struct Stroke {
    width: f32,
    /// Up to its switch, or whole.
    color: Color32,
    /// Behind an open switch.
    after: Color32,
    fade: f32,
}

impl Pen<'_> {
    /// Whether `part` belongs to what is lit.
    fn is_lit(&self, part: Part) -> bool {
        let links = &self.layout.resolved.links;
        let holds = |frame: usize, node: usize| {
            let own = self.layout.resolved.nodes[node].1;
            own.is_some_and(|f| {
                f == frame || self.layout.resolved.frames_above(f).any(|f| f == frame)
            })
        };
        let joins = |l: &Link, node: usize| l.from.0 == node || l.to.0 == node;
        match (self.emphasis.lit, part) {
            (None, _) => true,
            (Some(lit), part) if lit == part => true,
            // Frames are the ground the rest stands on: they stay.
            (_, Part::Frame(_)) => true,
            (Some(Part::Node(a)), Part::Node(b)) => {
                links.iter().any(|l| joins(l, a) && joins(l, b))
            }
            (Some(Part::Node(n)), Part::Edge(e)) | (Some(Part::Edge(e)), Part::Node(n)) => {
                joins(&links[e], n)
            }
            (Some(Part::Edge(_)), Part::Edge(_)) => false,
            (Some(Part::Frame(f)), Part::Node(n)) => holds(f, n),
            (Some(Part::Frame(f)), Part::Edge(e)) => {
                holds(f, links[e].from.0) || holds(f, links[e].to.0)
            }
        }
    }

    /// How far `part` fades to the ground.
    fn fade(&self, part: Part, dimmed: bool) -> f32 {
        let away = if self.is_lit(part) {
            0.0
        } else {
            self.emphasis.level
        };
        let own = if dimmed { 1.0 } else { 0.0 };
        self.style.dim * away.max(own)
    }

    fn faded(&self, color: Color32, fade: f32) -> Color32 {
        color.lerp_to_gamma(self.tokens.colors.bg, fade.clamp(0.0, 1.0))
    }

    /// The ring around a selected box, and the thinner one of the keyboard.
    fn ring(&mut self, part: Part, rect: Rect, radius: f32) {
        let stroke = &self.tokens.stroke;
        let c = &self.tokens.colors;
        let line = if self.emphasis.selected == Some(part) {
            (2.0 * stroke.medium, c.primary)
        } else if self.emphasis.focused == Some(part) {
            (stroke.medium, c.focus)
        } else {
            return;
        };
        self.shapes.push(Shape::Rect {
            rect: rect.expand(3.0),
            radius: radius + 3.0,
            round: Round::All,
            fill: None,
            line: Some(line),
        });
    }

    fn frames(&mut self) {
        let layout = self.layout;
        let c = &self.tokens.colors;
        // The outer ones first, so the inner ones lie on them.
        let mut order: Vec<usize> = (0..layout.frame_titles.len()).collect();
        order.sort_by_key(|&f| layout.resolved.frames_above(f).count());
        for f in order {
            let frame = &self.diagram.frames[layout.resolved.frames[f].0];
            let rect = layout.placing.frames[f];
            let title = &layout.frame_titles[f];
            let color = frame.color.unwrap_or(c.line_strong);
            let radius = 2.0 * self.style.corner;
            let tint = if self.emphasis.pointed == Some(Part::Frame(f)) {
                0.12
            } else {
                0.06
            };
            self.shapes.push(Shape::Rect {
                rect,
                radius,
                round: Round::All,
                fill: Some(c.bg.lerp_to_gamma(color, tint)),
                line: Some((self.style.line_width, color)),
            });
            self.ring(Part::Frame(f), rect, radius);
            self.shapes.push(Shape::Text {
                at: rect.min + vec2(self.style.pad, self.style.frame_title / 2.0),
                align: Align::Left,
                text: title.text.clone(),
                font: Font::Label,
                size: self.style.text,
                width: title.width,
                color: frame.color.unwrap_or(c.text_muted),
            });
        }
    }

    /// The colours of an edge: its state's, then its own, then its flow's.
    fn stroke(&self, link: usize, e: &Edge, stands_out: bool) -> Stroke {
        let c = &self.tokens.colors;
        let fade = self.fade(Part::Edge(link), e.dimmed);
        let own = e.color.or(e.flow.map(|f| f.tint(self.tokens)));
        let color = match &e.state {
            State::Unread(_) | State::NotNow(_) | State::Gone(_) => c.line_strong,
            // Work under way on a switch does not change what the wire carries.
            State::Busy { .. } if e.switch.is_some() => own.unwrap_or(c.text_muted),
            state => tone(state, self.tokens).or(own).unwrap_or(c.text_muted),
        };
        let after = match e.switch {
            Some(Switch::Open | Switch::Unknown) => c.line_strong,
            Some(Switch::Closed) | None => color,
        };
        let width = e.width.unwrap_or(self.style.edge_width).max(0.1);
        Stroke {
            width: if stands_out {
                width + self.style.edge_lit
            } else {
                width
            },
            color: self.faded(color, fade),
            after: self.faded(after, fade),
            fade,
        }
    }

    fn edges(&mut self) {
        let layout = self.layout;
        let links = &layout.resolved.links;
        let edge = |l: usize| &self.diagram.edges[links[l].edge];
        let is = |of: Option<Part>, l: usize| of == Some(Part::Edge(l));
        let stands_out = |l: usize| is(self.emphasis.selected, l) || is(self.emphasis.lit, l);
        let strokes: Vec<Stroke> = (0..links.len())
            .map(|l| self.stroke(l, edge(l), stands_out(l)))
            .collect();
        // Where a bundle shares its way one edge shows: what stands out, else the brightest, else what works, so a
        // trouble begins where its own edge parts.
        let mut order: Vec<usize> = (0..links.len()).collect();
        order.sort_by(|&a, &b| {
            let fades = strokes[b].fade.total_cmp(&strokes[a].fade);
            stands_out(a)
                .cmp(&stands_out(b))
                .then(fades)
                .then(health(edge(a)).cmp(&health(edge(b))))
        });
        let partings = partings(layout, &order);
        let mut rank = vec![0; links.len()];
        let mut shapes = Vec::new();
        for (i, &l) in order.iter().enumerate() {
            rank[l] = i;
            let way = &layout.placing.ways[l];
            let halo = if is(self.emphasis.selected, l) {
                Some((4.0, self.tokens.colors.primary))
            } else if is(self.emphasis.focused, l) {
                Some((2.0, self.tokens.colors.focus))
            } else {
                let pale = self
                    .tokens
                    .colors
                    .bg
                    .lerp_to_gamma(self.tokens.colors.text, 2.0 * POINTED);
                is(self.emphasis.pointed, l).then_some((6.0, pale))
            };
            if let Some((more, color)) = halo {
                shapes.push(Shape::Line {
                    points: way.clone(),
                    width: strokes[l].width + more,
                    color,
                    dash: None,
                });
            }
            self.edge(edge(l), way, partings[l], &strokes[l], &mut shapes);
        }
        for mark in &layout.placing.marks {
            let Some(&l) = mark.links.iter().max_by_key(|&&l| rank[l]) else {
                continue;
            };
            let color = strokes[l].color;
            let radius = self.style.dot.max(edge(l).width.unwrap_or(0.0));
            shapes.push(if mark.is_pin {
                Shape::Rect {
                    rect: Rect::from_center_size(mark.at, Vec2::splat(2.0 * radius)),
                    radius: 0.0,
                    round: Round::All,
                    fill: Some(self.tokens.colors.bg),
                    line: Some((self.style.edge_width, color)),
                }
            } else {
                Shape::Dot {
                    center: mark.at,
                    radius,
                    color,
                }
            });
        }
        self.shapes.append(&mut shapes);
    }

    /// Draws `e` along `way`, its line from `parting` on where it has one.
    fn edge(
        &self,
        e: &Edge,
        way: &[Pos2],
        parting: Option<Parting>,
        stroke: &Stroke,
        out: &mut Vec<Shape>,
    ) {
        let [first, .., last] = way else {
            return;
        };
        let (first, last) = (*first, *last);
        let count = way.len();
        let length = self.style.arrow + stroke.width;
        let mut points = way.to_vec();
        // Nothing flows in an idle edge, so it has no arrow.
        let flows = e.flow != Some(Flow::Idle);
        let is_open = matches!(e.switch, Some(Switch::Open | Switch::Unknown));
        // The line stops inside the head, so a wide one does not show beside its tip.
        let mut head = |tip: Pos2, before: Pos2, end: usize, color: Color32| {
            let back = (before - tip).normalized();
            let side = back.rot90() * length * 0.45;
            points[end] = tip + back * (length * 0.6).min((before - tip).length());
            out.push(Shape::Triangle {
                points: [tip, tip + back * length + side, tip + back * length - side],
                color,
            });
        };
        if flows && !is_open && matches!(e.arrow, Arrow::To | Arrow::Both) {
            head(last, way[count - 2], count - 1, stroke.after);
        }
        if flows && matches!(e.arrow, Arrow::From | Arrow::Both) {
            head(first, way[1], 0, stroke.color);
        }
        if let Some(Parting { corner, at }) = parting {
            points.drain(..corner);
            points[0] = at;
        }
        let end = points.len() - 1;
        let dash = match e.state {
            State::Unread(_) => Some(DOTS),
            _ => e.dashed.then_some((self.style.dash, self.style.dash)),
        };
        let mut line = |points: Vec<Pos2>, color: Color32| {
            out.push(Shape::Line {
                points,
                width: stroke.width,
                color,
                dash,
            });
        };
        let back = (way[count - 2] - last).normalized();
        let sign = if let Some(switch) = e.switch {
            // The contact, and the line on both sides of it.
            let contact = last + back * self.style.arrow_room();
            let start = contact + back * self.style.switch;
            let tail = vec![contact, points[end]];
            points[end] = start;
            line(points, stroke.color);
            line(tail, stroke.after);
            self.contact(switch, start, contact, stroke, &e.state, out);
            start + back * (self.style.mark / 2.0 + 1.0)
        } else {
            line(points, stroke.color);
            last + back * (self.style.arrow_room() + self.style.mark / 2.0)
        };
        if !matches!(e.state, State::Unread(_)) {
            self.sign(&e.state, sign, stroke.fade, out);
        }
    }

    /// The contact of a switch from `a` to `b`, as a device panel draws it.
    fn contact(
        &self,
        switch: Switch,
        a: Pos2,
        b: Pos2,
        stroke: &Stroke,
        state: &State,
        out: &mut Vec<Shape>,
    ) {
        let c = &self.tokens.colors;
        let radius = 3.0;
        let (along, ink) = ((b - a).normalized(), self.faded(c.title, stroke.fade));
        let (a, b) = (a + along * radius, b - along * radius);
        let line = |points: Vec<Pos2>, width, color, dash| Shape::Line {
            points,
            width,
            color,
            dash,
        };
        let inside = vec![a + along * radius, b - along * radius];
        out.push(match switch {
            _ if matches!(state, State::Unread(_)) => line(inside, 1.5, ink, Some(DOTS)),
            Switch::Unknown => line(inside, 1.5, ink, Some(DOTS)),
            Switch::Closed => line(inside, stroke.width, stroke.color, None),
            Switch::Open => {
                let up = vec2(0.0, -0.42 * (b - a).length());
                line(vec![a, b - along * 4.0 + up], 2.0, ink, None)
            }
        });
        let ring = match switch {
            Switch::Closed => stroke.color,
            Switch::Open | Switch::Unknown => self.faded(c.text_muted, stroke.fade),
        };
        out.extend([a, b].map(|at| Shape::Rect {
            rect: Rect::from_center_size(at, Vec2::splat(2.0 * radius)),
            radius,
            round: Round::All,
            fill: Some(self.faded(c.surface, stroke.fade)),
            line: Some((1.5, ring)),
        }));
    }

    /// The sign of `state` around `at`, for a state that has one: its form says what its colour says.
    fn sign(&self, state: &State, at: Pos2, fade: f32, out: &mut Vec<Shape>) {
        let c = &self.tokens.colors;
        let r = self.style.mark / 2.0;
        let color = self.faded(tone(state, self.tokens).unwrap_or(c.text_muted), fade);
        let ground = self.faded(c.bg, fade);
        let line = |a: Vec2, b: Vec2, color| Shape::Line {
            points: vec![at + a * r, at + b * r],
            width: 1.5,
            color,
            dash: None,
        };
        match state {
            State::Ready | State::NotNow(_) | State::Gone(_) => {}
            State::Unread(_) => out.push(line(vec2(-0.7, 0.0), vec2(0.7, 0.0), color)),
            State::Busy { .. } => {
                out.push(Shape::Rect {
                    rect: Rect::from_center_size(at, Vec2::splat(1.8 * r)),
                    radius: 0.9 * r,
                    round: Round::All,
                    fill: Some(ground),
                    line: Some((1.5, color)),
                });
                out.push(Shape::Dot {
                    center: at,
                    radius: 0.4 * r,
                    color,
                });
            }
            State::Warning { .. } => {
                out.push(Shape::Triangle {
                    points: [
                        at + vec2(0.0, -1.1) * r,
                        at + vec2(1.15, 0.9) * r,
                        at + vec2(-1.15, 0.9) * r,
                    ],
                    color,
                });
                out.push(line(vec2(0.0, -0.4), vec2(0.0, 0.3), ground));
                out.push(line(vec2(0.0, 0.45), vec2(0.0, 0.7), ground));
            }
            State::Trouble { .. } => {
                out.push(Shape::Dot {
                    center: at,
                    radius: r,
                    color,
                });
                out.push(line(vec2(-0.4, -0.4), vec2(0.4, 0.4), ground));
                out.push(line(vec2(0.4, -0.4), vec2(-0.4, 0.4), ground));
            }
        }
    }

    /// The light of a node before its title: a filled dot for what is live, a hollow one for what is not.
    fn light(&self, flow: Option<Flow>, state: &State, at: Pos2, fade: f32, out: &mut Vec<Shape>) {
        let trouble = State::trouble("", "");
        match (state, flow) {
            (State::Ready, Some(Flow::Trouble)) => self.sign(&trouble, at, fade, out),
            (State::Ready, Some(flow @ (Flow::Live | Flow::Carries(_)))) => out.push(Shape::Dot {
                center: at,
                radius: 4.0,
                color: self.faded(flow.tint(self.tokens), fade),
            }),
            (State::Ready | State::NotNow(_) | State::Gone(_), Some(_)) => out.push(Shape::Rect {
                rect: Rect::from_center_size(at, Vec2::splat(7.0)),
                radius: 3.5,
                round: Round::All,
                fill: None,
                line: Some((1.5, self.faded(self.tokens.colors.text_muted, fade))),
            }),
            (state, _) => self.sign(state, at, fade, out),
        }
    }

    fn node(&mut self, at: usize) {
        let layout = self.layout;
        let (style, c) = (self.style, &self.tokens.colors);
        let node = &self.diagram.nodes[layout.resolved.nodes[at].0];
        let b = &layout.boxes[at];
        let rect = layout.placing.nodes[at];
        let fade = self.fade(Part::Node(at), node.dimmed);
        let is_dim = node.state.is_dim();
        let is_pointed = self.emphasis.pointed == Some(Part::Node(at));
        let paint = |c: Color32| self.faded(c, fade);
        let ground = |fill: Color32| {
            let pale = if is_pointed { POINTED } else { 0.0 };
            paint(fill.lerp_to_gamma(c.text, pale))
        };
        let mut out = Vec::new();
        let header = Rect::from_min_size(rect.min, vec2(rect.width(), style.header));
        let head_only = rect.height() <= style.header;
        let own = node.color.filter(|_| !is_dim).unwrap_or(c.surface_raised);
        for (rect, round, fill) in [
            (rect, Round::All, c.surface),
            (header, if head_only { Round::All } else { Round::Top }, own),
        ] {
            out.push(Shape::Rect {
                rect,
                radius: style.corner,
                round,
                fill: Some(ground(fill)),
                line: None,
            });
        }
        if matches!(node.state, State::NotNow(_)) {
            hatch(rect.shrink(1.0), paint(c.line), &mut out);
        }
        // On a colour of the caller's, the better read of the two.
        let ink = if is_dim {
            c.text_muted
        } else if contrast(c.text, own) >= contrast(c.bg, own) {
            c.text
        } else {
            c.bg
        };
        let text_ink = if is_dim { c.text_muted } else { c.text };
        let edge = paint(tone(&node.state, self.tokens).unwrap_or(c.line_strong));
        if matches!(node.state, State::Unread(_)) {
            let corners = [
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
                rect.left_top(),
            ];
            out.push(Shape::Line {
                points: corners.to_vec(),
                width: style.line_width,
                color: edge,
                dash: Some(DOTS),
            });
        } else {
            out.push(Shape::Rect {
                rect,
                radius: style.corner,
                round: Round::All,
                fill: None,
                line: Some((style.line_width, edge)),
            });
        }
        let text = |at: Pos2, align: Align, t: &Fitted, font: Font, color| Shape::Text {
            at,
            align,
            text: t.text.clone(),
            font,
            size: font.size(style),
            width: t.width,
            color: paint(color),
        };
        let (left, right) = (rect.min.x + style.pad, rect.max.x - style.pad);
        let middle = header.center().y;
        let lead = lead(node, style);
        if lead > 0.0 {
            let at = pos2(left + style.mark / 2.0, middle);
            self.light(node.flow, &node.state, at, fade, &mut out);
        }
        let title = pos2(left + lead, middle);
        out.push(text(title, Align::Left, &b.title, Font::Title, ink));
        if node.folded.is_some() {
            out.push(Shape::Triangle {
                points: fold_mark(fold_rect(rect, style), b.is_folded),
                color: paint(ink),
            });
        }
        for p in &b.ports {
            let port = &node.ports[p.port];
            let (x, edge, align) = match port.side {
                Side::Left => (left, rect.min.x, Align::Left),
                Side::Right => (right, rect.max.x, Align::Right),
            };
            let y = rect.min.y + p.y;
            if let Some(label) = &p.label {
                out.push(text(pos2(x, y), align, label, Font::Label, c.text_muted));
            }
            let color = port.color.filter(|_| !is_dim).unwrap_or(c.text_muted);
            out.push(Shape::Dot {
                center: pos2(edge, y),
                radius: style.dot,
                color: paint(color),
            });
        }
        for (r, row) in b.rows.iter().zip(&node.rows) {
            let y = rect.min.y + r.y;
            let color = row.color.filter(|_| !is_dim).unwrap_or(text_ink);
            out.push(text(
                pos2(left, y),
                Align::Left,
                &r.label,
                Font::Label,
                c.text_muted,
            ));
            out.push(text(
                pos2(right, y),
                Align::Right,
                &r.value,
                Font::Value,
                color,
            ));
        }
        self.shapes.append(&mut out);
        self.ring(Part::Node(at), rect, style.corner);
    }
}

/// The colour of a state that has one.
fn tone(state: &State, tokens: &Tokens) -> Option<Color32> {
    let c = &tokens.colors;
    match state {
        State::Busy { .. } => Some(c.status.info.solid),
        State::Warning { .. } => Some(c.warn),
        State::Trouble { .. } => Some(c.crit),
        State::Ready | State::Unread(_) | State::NotNow(_) | State::Gone(_) => None,
    }
}

/// Slanted lines over `rect`: it cannot be used now.
fn hatch(rect: Rect, color: Color32, out: &mut Vec<Shape>) {
    let (w, h) = (rect.width(), rect.height());
    let count = ((w + h) / HATCH_GAP) as usize;
    out.extend((1..=count).map(|i| {
        // From the left or lower edge up to the upper or right one.
        let d = i as f32 * HATCH_GAP;
        let from = rect.min + vec2((d - h).max(0.0), d.min(h));
        let to = rect.min + vec2(d.min(w), (d - w).max(0.0));
        Shape::Line {
            points: vec![from, to],
            width: 1.0,
            color,
            dash: None,
        }
    }));
}

/// Where the fold mark of a node at `rect` is.
pub(crate) fn fold_rect(rect: Rect, style: &Style) -> Rect {
    let side = style.line;
    let center = pos2(
        rect.max.x - style.pad - style.line / 4.0,
        rect.min.y + style.header / 2.0,
    );
    Rect::from_center_size(center, Vec2::splat(side))
}

/// A triangle that points down on an open node, and left at what a folded one would show.
fn fold_mark(rect: Rect, folded: bool) -> [Pos2; 3] {
    let c = rect.center();
    let r = rect.width() / 4.0;
    if folded {
        [
            c + vec2(r * 0.7, -r),
            c + vec2(r * 0.7, r),
            c - vec2(r * 0.7, 0.0),
        ]
    } else {
        [
            c + vec2(-r, -r * 0.7),
            c + vec2(r, -r * 0.7),
            c + vec2(0.0, r * 0.7),
        ]
    }
}

/// Of one bundle, how many edges are looked at for a way in common; past it a line lies over another.
const SHARED_MAX: usize = 32;

/// Where an edge leaves the way it shares with one drawn over it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Parting {
    /// The corner of its way before the parting.
    corner: usize,
    at: Pos2,
}

/// How well an edge does: what works is shown over what does not.
fn health(e: &Edge) -> u8 {
    match (&e.state, e.flow) {
        (state, _) if state.is_dim() => 0,
        (_, Some(Flow::Idle)) => 0,
        (State::Trouble { .. }, _) | (_, Some(Flow::Trouble)) => 1,
        (State::Warning { .. }, _) => 2,
        _ => 3,
    }
}

/// Where each link parts from those drawn over it, by the `order` they are drawn in.
fn partings(layout: &Layout, order: &[usize]) -> Vec<Option<Parting>> {
    let links = &layout.resolved.links;
    let ways = &layout.placing.ways;
    let mut found = vec![None; links.len()];
    let mut over: BTreeMap<_, Vec<usize>> = BTreeMap::new();
    for &l in order.iter().rev() {
        let bundle = over.entry(links[l].from).or_default();
        found[l] = bundle
            .iter()
            .filter_map(|&o| parting(&ways[l], &ways[o]))
            .max_by(|a, b| {
                let far = |p: &Parting| ways[l][p.corner].distance(p.at);
                a.corner
                    .cmp(&b.corner)
                    .then_with(|| far(a).total_cmp(&far(b)))
            });
        if bundle.len() < SHARED_MAX {
            bundle.push(l);
        }
    }
    found
}

/// Where `way` leaves `other`, which starts at the same point; `None` where they part at once or never.
fn parting(way: &[Pos2], other: &[Pos2]) -> Option<Parting> {
    let same = way.iter().zip(other).take_while(|(a, b)| a == b).count();
    let corner = same.checked_sub(1)?;
    let (next, turn) = (way.get(same)?, other.get(same)?);
    let at = way[corner];
    let (mine, theirs) = (*next - at, *turn - at);
    let goes_along = mine.normalized().dot(theirs.normalized()) > 0.999;
    let shared = if goes_along {
        mine.length().min(theirs.length())
    } else {
        0.0
    };
    (corner > 0 || shared > 0.0).then(|| Parting {
        corner,
        at: at + mine.normalized() * shared,
    })
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    #[test]
    fn an_edge_parts_where_its_way_leaves_the_other() {
        let way = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 30.0)];
        let at = |other: &[Pos2]| parting(&way, other).map(|p| (p.corner, p.at));
        let on = [pos2(0.0, 0.0), pos2(40.0, 0.0)];
        assert_eq!(at(&on), Some((0, pos2(10.0, 0.0))), "the other goes on");
        let further = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 50.0)];
        assert_eq!(at(&further), Some((1, pos2(10.0, 30.0))));
        let up = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, -5.0)];
        assert_eq!(at(&up), Some((1, pos2(10.0, 0.0))), "opposite ways");
        assert_eq!(at(&[pos2(0.0, 0.0), pos2(0.0, 9.0)]), None, "at once");
        assert_eq!(at(&way), None, "never");
    }
}
