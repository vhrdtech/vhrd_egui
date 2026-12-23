//! The canvas (GRAPH-3): the layout drawn in egui, with pan, zoom, hover, selection and node drags.

mod flow;
mod paint;

use std::hash::Hash;

use egui::{Id, Key, Rect, Response, Sense, Ui, Vec2, WidgetInfo, WidgetType, vec2};
use ve_theme::Tokens;

use crate::canvas::{
    Camera, HOVER_DELAY, HOVER_FADE, HOVER_STICK, Hover, LABELS_ZOOM_MIN, Overlay, Viewport,
};
use crate::layout::{Layout, Phase};
use crate::model::{ClusterId, EdgeId, Graph, NodeId, NodeKind, Resolved};

use flow::Flow;
use paint::{Geometry, Look};

pub use flow::{FLOW_RATE_CAP, flow_motion};

/// Distance from an edge, in screen points, within which the pointer is on it.
const EDGE_HIT: f32 = 5.0;

/// Something on the canvas: a node, an edge or a cluster.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    /// A node, hyperedge hubs included.
    Node(NodeId),
    /// An edge.
    Edge(EdgeId),
    /// A cluster's outline.
    Cluster(ClusterId),
}

/// What the canvas did this frame.
#[derive(Debug)]
pub struct GraphResponse {
    /// The canvas's own response: its rect, hover and clicks on the background.
    pub response: Response,
    /// What the pointer is on.
    pub hovered: Option<Item>,
    /// What was clicked this frame; a click on the background clears the selection and gives `None` here.
    pub clicked: Option<Item>,
    /// Whether the selection changed this frame, by a click or Esc.
    pub selection_changed: bool,
    /// Layout steps run this frame.
    pub steps: usize,
    /// Whether the canvas asked for another frame: the layout or the camera moves, an edge in view flows or
    /// the dimming fades. A still graph without flow asks for none.
    pub animating: bool,
}

/// The graph canvas: keeps the layout, the camera and the selection; draws a [`Graph`] each frame.
///
/// Scroll or pinch to zoom at the pointer, drag the background to pan, drag a node to move it (the rest
/// follows), click to select, Esc to clear, double-click the background to fit.
#[derive(Debug)]
pub struct GraphView {
    id_salt: Id,
    layout: Layout,
    viewport: Viewport,
    selected: Option<Item>,
    highlight: Option<Item>,
    controls: bool,
    min_size: Vec2,
    dragging: Option<NodeId>,
    overlay: Overlay,
    /// Seconds the pointer rests on one item before the rest dims; [`HOVER_DELAY`] by default.
    pub hover_delay: f32,
    /// Seconds the dimming takes to fade in and out; [`HOVER_FADE`] by default.
    pub hover_fade: f32,
    hover: Hover<Item>,
    flow: Flow,
}

impl GraphView {
    /// A canvas with the default layout forces, following the graph until the user pans or zooms. `id_salt`
    /// must be unique within the parent `ui`.
    pub fn new(id_salt: impl Hash + std::fmt::Debug) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            layout: Layout::default(),
            viewport: Viewport::default(),
            selected: None,
            highlight: None,
            controls: true,
            min_size: vec2(160.0, 120.0),
            dragging: None,
            overlay: Overlay::default(),
            hover_delay: HOVER_DELAY,
            hover_fade: HOVER_FADE,
            hover: Hover::default(),
            flow: Flow::default(),
        }
    }

    /// Without the overlay of Fit, Re-layout, zoom and layout state at the top left; problems in the graph's
    /// data still show there.
    #[must_use]
    pub fn without_controls(mut self) -> Self {
        self.controls = false;
        self
    }

    /// The smallest size the canvas takes; it fills the room it is given otherwise.
    #[must_use]
    pub fn min_size(mut self, size: Vec2) -> Self {
        self.min_size = size;
        self
    }

    /// The layout.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// The layout, to change its forces, warm it or restart it.
    pub fn layout_mut(&mut self) -> &mut Layout {
        &mut self.layout
    }

    /// Where the canvas looks.
    pub fn camera(&self) -> Camera {
        self.viewport.camera()
    }

    /// Looks at `camera` and stops following the graph.
    pub fn set_camera(&mut self, camera: Camera) {
        self.viewport.set_camera(camera);
    }

    /// Fits the graph into the canvas and follows it while it moves, until the user pans or zooms.
    pub fn fit(&mut self) {
        self.viewport.fit();
    }

    /// Whether the camera follows the graph.
    pub fn is_following(&self) -> bool {
        self.viewport.is_following()
    }

    /// What is selected.
    pub fn selected(&self) -> Option<&Item> {
        self.selected.as_ref()
    }

    /// Selects `item`, or clears the selection.
    pub fn select(&mut self, item: Option<Item>) {
        self.selected = item;
    }

    /// Lights `item` and its neighbours in the next frame, as hovering it would: for a list or card beside the
    /// canvas that refers to it.
    pub fn highlight(&mut self, item: Item) {
        self.highlight = Some(item);
    }

    /// How much of the hover dimming shows: 0 before the pointer has rested [`GraphView::hover_delay`], 1
    /// when the fade has finished.
    pub fn dimming(&self) -> f32 {
        self.hover.level()
    }

    /// The phase of edge `id`'s flow, in cycles of the distance between dots, wrapping at 4096; `None` for an
    /// edge without flow.
    pub fn flow_phase(&self, id: &EdgeId) -> Option<f32> {
        self.flow.phase(id)
    }

    /// Lays out and draws `graph` in the room left in `ui`.
    pub fn show(&mut self, ui: &mut Ui, graph: &Graph) -> GraphResponse {
        let resolved = Resolved::new(graph);
        self.layout.sync_resolved(graph, &resolved);
        let tokens = Tokens::of_ui(ui);
        let size = ui.available_size().max(self.min_size);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let summary = format!(
            "graph: {} nodes, {} edges, {} clusters",
            resolved.nodes.len(),
            resolved.edges.len(),
            resolved.clusters.len()
        );
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Other, true, &summary));
        let dt = ui.input(|i| i.stable_dt);
        let steps = self.layout.advance(dt);
        let camera_moving = self
            .viewport
            .show(ui, rect, &response, dt, self.layout.bounds());
        let camera = self.viewport.camera();

        let geometry = Geometry::new(graph, &resolved, &self.layout, camera, rect);
        let mut raw = None;
        let mut clicked = None;
        let mut changed = false;
        for (i, &gi) in resolved.nodes.iter().enumerate() {
            let node = &graph.nodes()[gi];
            let at = geometry.nodes[i];
            let r = geometry.radii[i].max(4.0);
            let hit = Rect::from_center_size(at, Vec2::splat(r * 2.0));
            if !rect.intersects(hit) {
                continue;
            }
            let resp = ui.interact(
                hit.intersect(rect),
                response.id.with(("node", &node.id)),
                Sense::click_and_drag(),
            );
            resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &node.label));
            if resp.drag_started() {
                self.dragging = Some(node.id.clone());
            }
            if resp.dragged()
                && let Some(p) = resp.interact_pointer_pos()
            {
                self.layout.pin(&node.id, Some(camera.to_layout(rect, p)));
            }
            if resp.drag_stopped() {
                self.layout.pin(&node.id, None);
                self.dragging = None;
            }
            if resp.clicked() {
                let item = Item::Node(node.id.clone());
                changed |= self.selected.as_ref() != Some(&item);
                self.selected = Some(item.clone());
                clicked = Some(item);
            }
            if resp.hovered() || self.dragging.as_ref() == Some(&node.id) {
                raw = Some(Item::Node(node.id.clone()));
            }
            let kind = if node.kind == NodeKind::Group {
                "group"
            } else {
                "node"
            };
            resp.on_hover_ui(|ui| {
                ui.strong(&node.label);
                if !node.tooltip.is_empty() {
                    ui.label(&node.tooltip);
                }
                ui.weak(format!(
                    "{kind} {}: drag to move it, click to select",
                    node.id
                ));
            });
        }
        let mut response = response;
        let pointer = response.hover_pos();
        if raw.is_none()
            && let Some(p) = pointer
        {
            raw = geometry.item_at(graph, &resolved, p);
        }
        let now = ui.input(|i| i.time);
        let hovered = self.hover.track(now, raw, pointer.is_some(), |item| {
            pointer.is_some_and(|p| geometry.off(graph, &resolved, item, p) <= HOVER_STICK)
        });
        if response.clicked() {
            changed |= self.selected != hovered;
            self.selected.clone_from(&hovered);
            clicked.clone_from(&hovered);
        }
        if response.double_clicked() {
            self.viewport.fit();
        }
        if (response.hovered() || hovered.is_some()) && ui.input(|i| i.key_pressed(Key::Escape)) {
            changed |= self.selected.is_some();
            self.selected = None;
        }
        response = match &hovered {
            Some(Item::Edge(id)) => match graph.edge_by(id) {
                Some(e) => response.on_hover_ui_at_pointer(|ui| paint::edge_tooltip(ui, graph, e)),
                None => response,
            },
            Some(Item::Cluster(id)) => match graph.cluster_by(id) {
                Some(c) => {
                    let members = graph
                        .nodes()
                        .iter()
                        .filter(|n| n.cluster.as_ref() == Some(id))
                        .count();
                    response.on_hover_ui_at_pointer(|ui| paint::cluster_tooltip(ui, c, members))
                }
                None => response,
            },
            _ => response,
        };

        let lit = self.hover.lit(
            now,
            dt,
            self.hover_delay,
            self.hover_fade,
            self.highlight.take(),
        );
        let (lit_item, level, repaint) = (lit.item.cloned(), lit.level, lit.repaint);
        let (phases, flowing) = self.flow.advance(dt, graph, &resolved, &geometry, rect);
        let look = Look::new(&tokens, ui, camera.zoom);
        geometry.paint(
            ui.painter_at(rect),
            graph,
            &resolved,
            &look,
            lit_item.as_ref(),
            level,
            &phases,
            self.selected.as_ref(),
        );
        self.overlay(ui, rect, graph);
        let animating = self.layout.is_moving() || camera_moving || flowing;
        if animating || repaint == Some(std::time::Duration::ZERO) {
            ui.ctx().request_repaint();
        } else if let Some(wait) = repaint {
            ui.ctx().request_repaint_after(wait);
        }
        GraphResponse {
            response,
            hovered,
            clicked,
            selection_changed: changed,
            steps,
            animating: animating || repaint.is_some(),
        }
    }

    /// Fit, Re-layout, the zoom and the layout's state at the top left, and the graph's problems under a fold.
    fn overlay(&mut self, ui: &mut Ui, rect: Rect, graph: &Graph) {
        let problems: Vec<String> = graph.problems().iter().map(ToString::to_string).collect();
        let header = format!(
            "{} {} in the graph's data",
            problems.len(),
            if problems.len() == 1 {
                "problem"
            } else {
                "problems"
            }
        );
        // Taken out while the row draws with the rest of the view.
        let mut overlay = std::mem::take(&mut self.overlay);
        let row = self.controls;
        overlay.show(
            ui,
            rect,
            self.id_salt,
            row.then_some(|ui: &mut Ui| self.controls_row(ui)),
            header,
            &problems,
        );
        self.overlay = overlay;
    }

    fn controls_row(&mut self, ui: &mut Ui) {
        if ui
            .small_button("Fit")
            .on_hover_text(
                "Zoom and pan so the whole graph shows; the view then follows the layout until you pan or \
                 zoom. Double-clicking the background does the same.",
            )
            .clicked()
        {
            self.viewport.fit();
        }
        if ui
            .small_button("Re-layout")
            .on_hover_text("Throws the positions away and lays the graph out again from the start")
            .clicked()
        {
            self.layout.restart();
            self.viewport.fit();
        }
        ui.label(format!("{:.0} %", self.viewport.camera().zoom * 100.0)).on_hover_text(format!(
            "Zoom: scroll or pinch over the canvas to change it, drag the background to pan. Labels show from \
             {:.0} %, and on the lit nodes below it.",
            LABELS_ZOOM_MIN * 100.0
        ));
        let l = &self.layout;
        let (state, why) = match l.phase() {
            Phase::Moving => (
                "settling",
                format!(
                    "The layout moves: step {} of this run, heat {:.3}",
                    l.steps(),
                    l.alpha()
                ),
            ),
            Phase::Settled => (
                "settled",
                format!(
                    "The layout came to rest after {} steps; it moves again when the graph changes or a node \
                     is dragged",
                    l.steps()
                ),
            ),
            Phase::Stopped => (
                "stopped",
                format!(
                    "The layout ran {} steps without coming to rest and stopped where it was; the nodes \
                     still moved {:.1} points in the last step. Re-layout starts it again.",
                    l.steps(),
                    l.motion()
                ),
            ),
        };
        ui.weak(state).on_hover_text(why);
    }
}
