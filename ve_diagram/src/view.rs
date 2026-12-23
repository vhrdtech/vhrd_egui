//! The canvas (DIAG-3): draws the picture and takes the input. Camera, calm hover and overlay are `ve_graph`'s.

use std::sync::Arc;

use egui::accesskit::Role;
use egui::epaint::{CornerRadius, StrokeKind};
use egui::{
    Align2, FontFamily, FontId, Id, Key, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2,
    WidgetInfo, WidgetType, vec2,
};
use ve_device::State;
use ve_graph::canvas::{
    Camera, HOVER_DELAY, HOVER_FADE, HOVER_STICK, Hover, Overlay, Viewport, distance_to_line,
};
use ve_i18n::t;
use ve_theme::Tokens;

use crate::boxes::Font;
use crate::layout::Layout;
use crate::model::{Diagram, EdgeId, FrameId, NodeId, Side, Switch};
use crate::picture::{Align, Emphasis, Part, Picture, Round, Shape, fold_rect};
use crate::style::Style;

/// Distance from an edge, in screen points, that still hits it.
const EDGE_HIT: f32 = 5.0;
/// Texts smaller than this on the screen are left out: they would only be specks.
const TEXT_MIN: f32 = 4.5;
/// The least side of the fold mark on the screen that takes a click.
const FOLD_MIN: f32 = 8.0;

/// Something on the canvas.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    /// A node.
    Node(NodeId),
    /// An edge.
    Edge(EdgeId),
    /// A frame.
    Frame(FrameId),
}

/// What the person did on the canvas this frame.
#[derive(Clone, Debug)]
pub struct DiagramResponse {
    /// The canvas's own.
    pub response: Response,
    /// The item under the pointer.
    pub hovered: Option<Item>,
    /// The item clicked this frame.
    pub clicked: Option<Item>,
    /// Whether the selection changed this frame.
    pub selection_changed: bool,
    /// The node whose fold mark was clicked: flip its [`folded`](crate::Node::folded) for the next frame.
    pub fold_clicked: Option<NodeId>,
    /// The edge whose switch was clicked and whether it is asked to close. Ask whoever holds it, and change the
    /// edge's [`switch`](crate::Edge::switch) once it has answered.
    pub switch_wanted: Option<(EdgeId, bool)>,
}

/// What was drawn last: laid out again only when something changed.
#[derive(Clone, Debug)]
struct Drawn {
    diagram: Diagram,
    style: Style,
    tokens: Arc<Tokens>,
    /// The widths of a sample text: other fonts need another layout.
    fonts: [f32; 3],
    layout: Layout,
}

/// The canvas of a [`Diagram`]. Keep it with the app's state.
#[derive(Debug)]
pub struct DiagramView {
    id_salt: Id,
    title: Option<String>,
    style: Style,
    controls: bool,
    min_size: Vec2,
    viewport: Viewport,
    overlay: Overlay,
    hover: Hover<Item>,
    hover_delay: f32,
    hover_fade: f32,
    selected: Option<Item>,
    highlight: Option<Item>,
    dimming: f32,
    drawn: Option<Drawn>,
}

impl DiagramView {
    /// A canvas that fills the space it is given.
    pub fn new(id_salt: impl egui::AsId) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            title: None,
            style: Style::default(),
            controls: true,
            min_size: vec2(160.0, 120.0),
            viewport: Viewport::default(),
            overlay: Overlay::default(),
            hover: Hover::default(),
            hover_delay: HOVER_DELAY,
            hover_fade: HOVER_FADE,
            selected: None,
            highlight: None,
            dimming: 0.0,
            drawn: None,
        }
    }

    /// What the diagram shows, for a screen reader.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Other sizes and distances.
    #[must_use]
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// Without the controls at the top left. Problems in the data still show there.
    #[must_use]
    pub fn without_controls(mut self) -> Self {
        self.controls = false;
        self
    }

    /// The least size it takes.
    #[must_use]
    pub fn min_size(mut self, size: Vec2) -> Self {
        self.min_size = size;
        self
    }

    /// How long the pointer rests on an item before the rest fades, in seconds.
    #[must_use]
    pub fn hover_delay(mut self, seconds: f32) -> Self {
        self.hover_delay = seconds;
        self
    }

    /// How long that fade takes, in seconds.
    #[must_use]
    pub fn hover_fade(mut self, seconds: f32) -> Self {
        self.hover_fade = seconds;
        self
    }

    /// Changes the sizes and distances.
    pub fn set_style(&mut self, style: Style) {
        self.style = style;
    }

    /// Where the canvas looks.
    pub fn camera(&self) -> Camera {
        self.viewport.camera()
    }

    /// Looks at `camera` and stops following the diagram.
    pub fn set_camera(&mut self, camera: Camera) {
        self.viewport.set_camera(camera);
    }

    /// Fits the diagram into the canvas and follows it, until the person pans or zooms.
    pub fn fit(&mut self) {
        self.viewport.fit();
    }

    /// Whether the camera follows the diagram.
    pub fn is_following(&self) -> bool {
        self.viewport.is_following()
    }

    /// The selected item.
    pub fn selected(&self) -> Option<&Item> {
        self.selected.as_ref()
    }

    /// Selects `item`, or nothing.
    pub fn select(&mut self, item: Option<Item>) {
        self.selected = item;
    }

    /// Lights `item` with what it is joined to in the next frame, as if it were hovered: call it every frame, for
    /// example while the pointer is on the item's row in a table.
    pub fn highlight(&mut self, item: Item) {
        self.highlight = Some(item);
    }

    /// How far the rest has faded behind the lit item, 0 to 1.
    pub fn dimming(&self) -> f32 {
        self.dimming
    }

    /// The layout drawn last.
    pub fn layout(&self) -> Option<&Layout> {
        self.drawn.as_ref().map(|d| &d.layout)
    }

    /// The whole diagram as drawn last, as an SVG document: its folds, dimmed items, sizes and colours, without the
    /// marks of hover and selection. `None` before the first frame.
    pub fn to_svg(&self) -> Option<String> {
        let d = self.drawn.as_ref()?;
        Some(Picture::new(&d.diagram, &d.layout, &d.style, &d.tokens).to_svg())
    }

    /// Draws `diagram` and takes the input.
    pub fn show(&mut self, ui: &mut Ui, diagram: &Diagram) -> DiagramResponse {
        let size = ui.available_size().max(self.min_size);
        let (rect, mut response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let before = self.drawn.take();
        let drawn = self.lay_out(ui, diagram, before);
        let layout = &drawn.layout;
        response.widget_info(|| {
            let title = self.title.clone().unwrap_or_else(|| t!("canvas-title"));
            let text = t!(
                "canvas",
                title = title,
                nodes = layout.boxes.len(),
                edges = layout.resolved.links.len(),
                frames = layout.frame_titles.len()
            );
            WidgetInfo::labeled(WidgetType::Other, true, text)
        });
        let dt = ui.input(|i| i.stable_dt);
        let bounds = layout.bounds().unwrap_or(Rect::NOTHING);
        let is_moving = self.viewport.show(ui, rect, &response, dt, bounds);
        let sight = Sight {
            rect,
            camera: self.viewport.camera(),
        };

        let mut touched = Touched::default();
        for at in 0..layout.boxes.len() {
            touched.node(ui, &drawn, &sight, at, response.id);
        }
        for at in 0..layout.resolved.links.len() {
            touched.switch(ui, &drawn, &sight, at, response.id);
        }
        let pointer = response.hover_pos();
        let raw = touched
            .hovered
            .or_else(|| drawn.item_at(sight.to_layout(pointer?), EDGE_HIT / sight.camera.zoom));
        let now = ui.input(|i| i.time);
        let hovered =
            self.hover
                .track(now, raw.map(|p| drawn.item(p)), pointer.is_some(), |item| {
                    pointer.is_some_and(|p| {
                        // A frame gives way at once to what is in it.
                        drawn.part(item).is_some_and(|part| {
                            drawn.distance(part, sight.to_layout(p)) * sight.camera.zoom
                                <= HOVER_STICK
                        })
                    })
                });

        let mut clicked = touched.clicked.map(|p| drawn.item(p));
        let mut changed = false;
        if response.clicked() {
            clicked.clone_from(&hovered);
        }
        if response.clicked() || clicked.is_some() {
            changed = self.selected != clicked;
            self.selected.clone_from(&clicked);
        }
        if response.double_clicked() && hovered.is_none() {
            self.viewport.fit();
        }
        let is_over = response.hovered() || hovered.is_some();
        if is_over && self.selected.is_some() && ui.input(|i| i.key_pressed(Key::Escape)) {
            changed = true;
            self.selected = None;
        }
        if let Some(part @ (Part::Edge(_) | Part::Frame(_))) =
            hovered.as_ref().and_then(|i| drawn.part(i))
        {
            response = response.on_hover_ui_at_pointer(|ui| drawn.tooltip(ui, part, None));
        }

        let lit = self.hover.lit(
            now,
            dt,
            self.hover_delay,
            self.hover_fade,
            self.highlight.take(),
        );
        self.dimming = lit.level;
        let emphasis = Emphasis {
            lit: lit.item.and_then(|i| drawn.part(i)),
            level: lit.level,
            selected: self.selected.as_ref().and_then(|i| drawn.part(i)),
            pointed: hovered.as_ref().and_then(|i| drawn.part(i)),
            focused: touched.focused,
        };
        if is_moving {
            ui.ctx().request_repaint();
        } else if let Some(wait) = lit.repaint {
            ui.ctx().request_repaint_after(wait);
        }
        let picture = Picture::with_emphasis(
            &drawn.diagram,
            &drawn.layout,
            &drawn.style,
            &drawn.tokens,
            &emphasis,
        );
        sight.paint(&ui.painter_at(rect), &picture);
        self.show_overlay(ui, rect, &drawn);
        let switch_wanted = touched
            .wanted
            .map(|(e, on)| (drawn.layout.edge_id(e).clone(), on));
        let fold_clicked = touched
            .fold_clicked
            .map(|n| drawn.layout.node_id(n).clone());
        self.drawn = Some(drawn);
        DiagramResponse {
            response,
            hovered,
            clicked,
            selection_changed: changed,
            fold_clicked,
            switch_wanted,
        }
    }

    /// The layout of `diagram`: the one before when nothing changed.
    fn lay_out(&mut self, ui: &Ui, diagram: &Diagram, before: Option<Drawn>) -> Drawn {
        let style = self.style;
        let mut measure = |text: &str, font: Font| {
            ui.fonts_mut(|f| {
                let id = font_id(font, font.size(&style));
                f.layout_no_wrap(text.to_owned(), id, egui::Color32::PLACEHOLDER)
                    .size()
                    .x
            })
        };
        let fonts = [Font::Title, Font::Label, Font::Value].map(|f| measure("Hamburg 0123", f));
        let tokens = Tokens::of_ui(ui);
        let Some(mut before) = before else {
            return Drawn {
                diagram: diagram.clone(),
                style,
                tokens,
                fonts,
                layout: Layout::new(diagram, &style, &mut measure),
            };
        };
        before.tokens = tokens;
        if before.diagram == *diagram && before.style == style && before.fonts == fonts {
            return before;
        }
        let layout = if before.style == style && before.fonts == fonts {
            before.layout.next(diagram, &style, &mut measure)
        } else {
            Layout::new(diagram, &style, &mut measure)
        };
        if !self.viewport.is_following() && !layout.is_placed_as(&before.layout) {
            self.hold_still(&before.layout, &layout);
        }
        Drawn {
            diagram: diagram.clone(),
            style,
            tokens: before.tokens,
            fonts,
            layout,
        }
    }

    /// Moves the camera along with the node nearest to where it looks, so what the person sees stays there when the
    /// layout changes.
    fn hold_still(&mut self, before: &Layout, after: &Layout) {
        let camera = self.viewport.camera();
        let mut nearest: Vec<(&NodeId, Rect)> = before.nodes().collect();
        nearest.sort_by(|a, b| {
            let far = |r: Rect| r.distance_sq_to_pos(camera.center);
            far(a.1).total_cmp(&far(b.1))
        });
        let moved = nearest.iter().find_map(|(id, old)| {
            let (_, new) = after.nodes().find(|(n, _)| n == id)?;
            Some(new.min - old.min)
        });
        if let Some(by) = moved {
            self.viewport.set_camera(Camera {
                center: camera.center + by,
                ..camera
            });
        }
    }

    /// The controls, and what is wrong with the data.
    fn show_overlay(&mut self, ui: &mut Ui, rect: Rect, drawn: &Drawn) {
        let mut problems: Vec<String> = drawn
            .layout
            .resolved
            .problems
            .iter()
            .map(ToString::to_string)
            .collect();
        let left_out = drawn.layout.left_out();
        if left_out > 0 {
            problems.push(t!("problem-crowded", n = left_out));
        }
        let zoom = (self.viewport.camera().zoom * 100.0).round();
        let mut fit = false;
        let controls = self.controls.then_some(|ui: &mut Ui| {
            fit = ui
                .button(t!("fit"))
                .on_hover_text(t!("fit.tooltip"))
                .clicked();
            ui.weak(t!("zoom", percent = zoom))
                .on_hover_text(t!("zoom.tooltip"));
        });
        let header = t!("problems", n = problems.len());
        self.overlay
            .show(ui, rect, self.id_salt, controls, header, &problems);
        if fit {
            self.viewport.fit();
        }
    }
}

/// What the pointer does to the nodes in a frame.
#[derive(Debug, Default)]
struct Touched {
    hovered: Option<Part>,
    clicked: Option<Part>,
    fold_clicked: Option<usize>,
    /// The switch of a link, and whether to close it.
    wanted: Option<(usize, bool)>,
    /// What the keyboard is on.
    focused: Option<Part>,
}

impl Touched {
    /// Makes node `at` a button of its own, and its fold mark another.
    fn node(&mut self, ui: &Ui, drawn: &Drawn, sight: &Sight, at: usize, canvas: Id) {
        let hit = sight.to_screen(drawn.layout.placing.nodes[at]);
        if !sight.rect.intersects(hit) {
            return;
        }
        let node = &drawn.diagram.nodes[drawn.layout.resolved.nodes[at].0];
        let id = canvas.with(("node", &node.id));
        let response = ui.interact(hit.intersect(sight.rect), id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &*node.title));
        if response.clicked() {
            self.clicked = Some(Part::Node(at));
        }
        if response.hovered() {
            self.hovered = Some(Part::Node(at));
        }
        if ve_theme::shows_focus(&response) {
            self.focused = Some(Part::Node(at));
        }
        response.on_hover_ui(|ui| {
            let pointer = ui.input(|i| i.pointer.hover_pos());
            drawn.tooltip(ui, Part::Node(at), pointer.map(|p| sight.to_layout(p)));
        });
        let Some(folded) = node.folded else {
            return;
        };
        let mark = fold_rect(drawn.layout.placing.nodes[at], &drawn.style);
        let mark = sight.to_screen(mark).intersect(sight.rect);
        if mark.width() < FOLD_MIN || mark.height() < FOLD_MIN {
            return;
        }
        let response = ui.interact(mark, id.with("fold"), Sense::click());
        let (label, tooltip) = if folded {
            (t!("unfold", title = &*node.title), t!("unfold-tooltip"))
        } else {
            (t!("fold", title = &*node.title), t!("fold-tooltip"))
        };
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &label));
        if response.clicked() {
            self.fold_clicked = Some(at);
        }
        if response.hovered() {
            self.hovered = Some(Part::Node(at));
        }
        response.on_hover_text(tooltip);
    }
}

impl Touched {
    /// Makes the switch of link `at` a control of its own.
    fn switch(&mut self, ui: &mut Ui, drawn: &Drawn, sight: &Sight, at: usize, canvas: Id) {
        let edge = &drawn.diagram.edges[drawn.layout.resolved.links[at].edge];
        let Some(switch) = edge.switch else {
            return;
        };
        let [.., before, last] = drawn.layout.placing.ways[at][..] else {
            return;
        };
        let style = &drawn.style;
        let back = (before - last).normalized();
        let end = last + back * style.arrow_room();
        let area = Rect::from_two_pos(end, end + back * style.switch);
        let hit = sight.to_screen(area.expand2(vec2(2.0, style.line / 2.0)));
        let hit = hit.intersect(sight.rect);
        if hit.width() < FOLD_MIN || hit.height() < FOLD_MIN {
            return;
        }
        let is_usable = edge.state.takes_input();
        let sense = if is_usable {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(hit, canvas.with(("switch", &edge.id)), sense);
        let label = t!("switch", edge = drawn.name(at));
        let is_closed = switch == Switch::Closed;
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::Checkbox, is_usable, is_closed, &label)
        });
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(Role::Switch);
            node.set_value(position(switch, &edge.state));
        });
        if response.hovered() {
            self.hovered = Some(Part::Edge(at));
        }
        if ve_theme::shows_focus(&response) {
            self.focused = Some(Part::Edge(at));
        }
        match switch {
            Switch::Closed | Switch::Open => {
                if response.clicked() {
                    self.wanted = Some((at, !is_closed));
                }
            }
            // There is no position to flip, so a click offers both.
            Switch::Unknown if is_usable => {
                egui::Popup::menu(&response).show(|ui| {
                    for (on, label) in [(true, t!("switch-close")), (false, t!("switch-break"))] {
                        if ui.button(label).clicked() {
                            self.wanted = Some((at, on));
                        }
                    }
                });
            }
            Switch::Unknown => {}
        }
        response.on_hover_ui(|ui| {
            drawn.tooltip(ui, Part::Edge(at), None);
            if is_usable {
                ui.weak(match switch {
                    Switch::Closed => t!("switch-does-open"),
                    Switch::Open => t!("switch-does-close"),
                    Switch::Unknown => t!("switch-does-choose"),
                });
            }
        });
    }
}

impl Drawn {
    /// The two ends of a link in words.
    fn name(&self, link: usize) -> String {
        let resolved = &self.layout.resolved;
        let end = |(n, port): (usize, Option<usize>)| {
            let node = &self.diagram.nodes[resolved.nodes[n].0];
            port.map_or_else(
                || node.title.to_string(),
                |p| format!("{} {}", node.title, node.ports[p].name),
            )
        };
        let link = &resolved.links[link];
        format!("{} → {}", end(link.from), end(link.to))
    }

    fn item(&self, part: Part) -> Item {
        match part {
            Part::Node(n) => Item::Node(self.layout.node_id(n).clone()),
            Part::Edge(e) => Item::Edge(self.layout.edge_id(e).clone()),
            Part::Frame(f) => Item::Frame(self.layout.frame_id(f).clone()),
        }
    }

    fn part(&self, item: &Item) -> Option<Part> {
        let l = &self.layout;
        match item {
            Item::Node(id) => l.nodes().position(|n| n.0 == id).map(Part::Node),
            Item::Edge(id) => l.edges().position(|e| e.0 == id).map(Part::Edge),
            Item::Frame(id) => l.frames().position(|f| f.0 == id).map(Part::Frame),
        }
    }

    /// The topmost item at `p`: a node, the nearest edge within `reach`, the innermost frame.
    fn item_at(&self, p: Pos2, reach: f32) -> Option<Part> {
        let placing = &self.layout.placing;
        if let Some(n) = placing.nodes.iter().position(|r| r.contains(p)) {
            return Some(Part::Node(n));
        }
        let edges = (0..placing.ways.len()).map(|e| (e, self.distance(Part::Edge(e), p)));
        let edge = edges
            .filter(|e| e.1 <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((e, _)) = edge {
            return Some(Part::Edge(e));
        }
        (0..placing.frames.len())
            .filter(|&f| placing.frames[f].contains(p))
            .max_by_key(|&f| self.layout.resolved.frames_above(f).count())
            .map(Part::Frame)
    }

    /// How far `p` is from `part`; endless for a frame, which holds others.
    fn distance(&self, part: Part, p: Pos2) -> f32 {
        let placing = &self.layout.placing;
        match part {
            Part::Node(n) => placing.nodes[n].distance_to_pos(p),
            Part::Edge(e) if !placing.ways[e].is_empty() => distance_to_line(&placing.ways[e], p),
            Part::Edge(_) | Part::Frame(_) => f32::INFINITY,
        }
    }

    /// What hovering `part` says; for a node also what its row or port under the pointer says.
    fn tooltip(&self, ui: &mut Ui, part: Part, pointer: Option<Pos2>) {
        let resolved = &self.layout.resolved;
        let node = |n: usize| &self.diagram.nodes[resolved.nodes[n].0];
        let mut says = |text: &str| {
            if !text.is_empty() {
                ui.label(text);
            }
        };
        match part {
            Part::Node(n) => {
                let (node, b) = (node(n), &self.layout.boxes[n]);
                says(&node.title);
                says(&told(&node.state));
                says(&node.tooltip);
                let Some(at) = pointer.map(|p| p - self.layout.placing.nodes[n].min) else {
                    return;
                };
                let on_line = |y: f32| (at.y - y).abs() <= self.style.line / 2.0;
                let row = b.rows.iter().position(|r| on_line(r.y));
                if let Some(row) = row.map(|r| &node.rows[r])
                    && !row.tooltip.is_empty()
                {
                    says(&format!("{}: {}", row.label, row.tooltip));
                }
                let side = if at.x < b.size.x / 2.0 {
                    Side::Left
                } else {
                    Side::Right
                };
                // A folded node's ports are all at one place.
                let ports = b.ports.iter().filter(|p| !b.is_folded && on_line(p.y));
                for port in ports.map(|p| &node.ports[p.port]) {
                    if port.side == side && !port.tooltip.is_empty() {
                        says(&format!("{}: {}", port.name, port.tooltip));
                    }
                }
            }
            Part::Edge(e) => {
                let link = &resolved.links[e];
                says(&self.name(e));
                let edge = &self.diagram.edges[link.edge];
                if let Some(switch) = edge.switch {
                    says(&position(switch, &edge.state));
                }
                says(&told(&edge.state));
                says(&edge.tooltip);
            }
            Part::Frame(f) => {
                let frame = &self.diagram.frames[resolved.frames[f].0];
                says(&frame.title);
                says(&frame.tooltip);
            }
        }
    }
}

/// What `state` says in words, for a tooltip.
fn told(state: &State) -> String {
    let mut parts: Vec<String> = Vec::new();
    parts.extend(state.word().filter(|w| !w.is_empty()).map(str::to_owned));
    if let State::Busy {
        share: Some(share), ..
    } = state
    {
        parts.push(t!("share", percent = (share * 100.0).round()));
    }
    parts.extend(state.why().filter(|w| !w.is_empty()).map(str::to_owned));
    parts.join(": ")
}

/// Where a switch in an edge is.
fn position(switch: Switch, state: &State) -> String {
    match switch {
        _ if matches!(state, State::Unread(_)) => t!("switch-unknown"),
        Switch::Closed => t!("switch-closed"),
        Switch::Open => t!("switch-open"),
        Switch::Unknown => t!("switch-unknown"),
    }
}

fn font_id(font: Font, size: f32) -> FontId {
    let family = match font {
        Font::Title | Font::Label => FontFamily::Proportional,
        Font::Value => FontFamily::Monospace,
    };
    FontId::new(size, family)
}

/// The canvas on the screen and where it looks.
struct Sight {
    rect: Rect,
    camera: Camera,
}

impl Sight {
    fn to_layout(&self, p: Pos2) -> Pos2 {
        self.camera.to_layout(self.rect, p)
    }

    fn to_screen(&self, r: Rect) -> Rect {
        let at = |p| self.camera.to_screen(self.rect, p);
        Rect::from_min_max(at(r.min), at(r.max))
    }

    fn paint(&self, painter: &Painter, picture: &Picture) {
        painter.rect_filled(self.rect, 0.0, picture.ground);
        let seen = Rect::from_min_max(self.to_layout(self.rect.min), self.to_layout(self.rect.max));
        for shape in &picture.shapes {
            if shape.bounds().intersects(seen) {
                self.paint_shape(painter, shape);
            }
        }
    }

    fn paint_shape(&self, painter: &Painter, shape: &Shape) {
        let zoom = self.camera.zoom;
        let at = |p: Pos2| self.camera.to_screen(self.rect, p);
        match shape {
            Shape::Rect {
                rect,
                radius,
                round,
                fill,
                line,
            } => {
                let r = (radius * zoom).round().clamp(0.0, 255.0) as u8;
                let corners = match round {
                    Round::All => CornerRadius::same(r),
                    Round::Top => CornerRadius {
                        nw: r,
                        ne: r,
                        sw: 0,
                        se: 0,
                    },
                };
                // Lines around boxes stay visible when zoomed out.
                let line = line.map_or(Stroke::NONE, |(w, c)| Stroke::new((w * zoom).max(0.75), c));
                painter.rect(
                    self.to_screen(*rect),
                    corners,
                    fill.unwrap_or_default(),
                    line,
                    StrokeKind::Middle,
                );
            }
            Shape::Line {
                points,
                width,
                color,
                dash,
            } => {
                let points: Vec<Pos2> = points.iter().map(|&p| at(p)).collect();
                let stroke = Stroke::new((width * zoom).max(0.75), *color);
                match dash
                    .map(|(on, off)| (on * zoom, off * zoom))
                    .filter(|d| d.0 >= 1.0)
                {
                    Some((on, off)) => {
                        painter.extend(egui::Shape::dashed_line(&points, stroke, on, off));
                    }
                    None => {
                        painter.line(points, stroke);
                    }
                }
            }
            Shape::Triangle { points, color } => {
                painter.add(egui::Shape::convex_polygon(
                    points.map(at).to_vec(),
                    *color,
                    Stroke::NONE,
                ));
            }
            Shape::Dot {
                center,
                radius,
                color,
            } => {
                painter.circle_filled(at(*center), radius * zoom, *color);
            }
            Shape::Text {
                at: place,
                align,
                text,
                font,
                size,
                color,
                ..
            } => {
                if size * zoom < TEXT_MIN {
                    return;
                }
                let anchor = match align {
                    Align::Left => Align2::LEFT_CENTER,
                    Align::Right => Align2::RIGHT_CENTER,
                };
                painter.text(
                    at(*place),
                    anchor,
                    text,
                    font_id(*font, size * zoom),
                    *color,
                );
            }
        }
    }
}
