//! The widget: a [`View3d`] shows a [`Scene`] through a [`Camera`], takes the pointer and the SpaceMouse, picks
//! what is under the pointer, highlights hover and selection and draws the marks (V3D-1).

use egui::{Align2, Color32, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use glam::Vec3;
use ve_theme::{Tokens, UiExt};

use crate::camera::{Camera, Projection, Projector, ViewPreset};
use crate::gpu::{self, DrawList, Gpu, Lit, MAX_SELECTED, Stats, Uniforms};
use crate::model::Model;
use crate::part::Part;
use crate::pick::{Item, Pick, Picker};
use crate::scene::{Bounds, Mark, MarkShape, Scene};
use crate::snap::{Release, SnapAnim, SnapSettings};

/// How the view looks and how picky it is.
#[derive(Clone, Debug, PartialEq)]
pub struct View3dStyle {
    /// The colour mixed into a hovered face or edge; `None`: the theme's hovered stroke.
    pub hover: Option<Color32>,
    /// The colour mixed into selected faces and edges; `None`: the theme's mark of what is picked.
    pub selection: Option<Color32>,
    /// How near the pointer an edge must be to pick it, in points.
    pub edge_tolerance: f32,
    /// The radius of a mark's dot in points.
    pub mark_radius: f32,
    /// The width of a mark's segment in points.
    pub mark_width: f32,
    /// How X-ray draws the edges behind the faces (V3D-4).
    pub hidden_edges: HiddenEdges,
    /// A hidden edge's width over a visible one's, in X-ray.
    pub hidden_width: f32,
    /// The faces' opacity in X-ray, 0 to 1 (kept below 1: at 1 nothing behind would show).
    pub xray_opacity: f32,
}

impl Default for View3dStyle {
    fn default() -> Self {
        Self {
            hover: None,
            selection: None,
            edge_tolerance: 5.0,
            mark_radius: 3.5,
            mark_width: 1.5,
            hidden_edges: HiddenEdges::Dashed,
            hidden_width: 0.6,
            xray_opacity: 0.25,
        }
    }
}

/// How X-ray draws an edge that a face hides (V3D-4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HiddenEdges {
    /// A thinner solid line.
    Thin,
    /// A thinner dashed line, as a drawing shows hidden lines.
    #[default]
    Dashed,
}

impl HiddenEdges {
    /// Both, for a choice.
    pub const ALL: [HiddenEdges; 2] = [HiddenEdges::Thin, HiddenEdges::Dashed];

    /// A word for a menu.
    pub fn name(self) -> &'static str {
        match self {
            HiddenEdges::Thin => "thin",
            HiddenEdges::Dashed => "dashed",
        }
    }
}

/// Dash and gap of a hidden edge, in points.
const DASH: [f32; 2] = [5.0, 3.5];

/// What happened in the view this frame.
#[derive(Clone, Debug)]
pub struct View3dResponse {
    /// The egui response of the whole view.
    pub response: Response,
    /// What is under the pointer.
    pub hovered: Option<Pick>,
    /// What a click (without a drag) landed on; `None` also for a click on empty space, which clears the
    /// selection.
    pub clicked: Option<Pick>,
}

/// A 3D view of meshes, edges and marks.
///
/// Create it once with the app's wgpu render state ([`View3d::new`]; eframe gives it as `cc.wgpu_render_state`),
/// set a scene, then call [`View3d::show`] each frame. Without wgpu ([`View3d::without_gpu`]) it says so in the
/// view, and the camera, picking and marks still work.
///
/// A view that goes to another OS window with an egui renderer of its own needs [`View3d::moved`] there, before it is
/// shown.
///
/// Pointer: drag turns the model, right or middle drag (or shift + drag) pans, scroll or pinch zooms about the
/// point under the pointer, double-click centres the view on the point under it and turns about it from then on, click selects (ctrl or
/// shift + click adds), click on empty space clears; right-click opens the view menu. The SpaceMouse goes through
/// [`View3d::navigate`]. With [`View3d::snap`] on, a turn that lets go finishes onto the nearest side (Alt held:
/// the free angle).
pub struct View3d {
    /// Where the camera is; keep it as view state (it is `serde`).
    pub camera: Camera,
    /// The selected faces and edges, in the order picked.
    pub selection: Vec<Item>,
    /// The scene's meshes and line sets at places of their own, each as often as wanted (V3D-6); change them every
    /// frame, no triangle is uploaded for it. `None`: everything in the scene once, at rest.
    pub parts: Option<Vec<Part>>,
    /// The selected parts, indices into [`View3d::parts`], in the order picked. A click selects a part where there
    /// are parts, and a face or an edge ([`View3d::selection`]) where there are none.
    pub selected_parts: Vec<usize>,
    /// Overlay marks, drawn over the model with their labels; change them freely.
    pub marks: Vec<Mark>,
    /// Look and pickiness.
    pub style: View3dStyle,
    /// Finish a turn onto the nearest of the 24 axis-aligned orientations when it lets go (V3D-3); off by default.
    pub snap: SnapSettings,
    /// See through the model (V3D-4): the faces faded to [`View3dStyle::xray_opacity`] and every edge drawn, those
    /// behind a face as [`View3dStyle::hidden_edges`] says; a hidden edge picks too. Off by default.
    pub xray: bool,
    release: Release,
    snap_anim: Option<SnapAnim>,
    model: Model,
    gpu: Option<Gpu>,
    uploaded: bool,
    hovered: Option<Pick>,
    nav: ve_spacemouse::Nav,
    fit_pending: bool,
    last: Option<(Uniforms, [u32; 2])>,
    texture: Option<egui::TextureId>,
    rect: Option<Rect>,
}

impl View3d {
    /// A view rendering through the app's wgpu render state.
    pub fn new(render_state: &egui_wgpu::RenderState) -> Self {
        Self::with_gpu(Some(Gpu::new(render_state)))
    }

    /// A view without a GPU (glow, or tests of picking): it shows why there is no picture.
    pub fn without_gpu() -> Self {
        Self::with_gpu(None)
    }

    fn with_gpu(gpu: Option<Gpu>) -> Self {
        Self {
            camera: Camera::default(),
            selection: Vec::new(),
            parts: None,
            selected_parts: Vec::new(),
            marks: Vec::new(),
            style: View3dStyle::default(),
            snap: SnapSettings::OFF,
            xray: false,
            release: Release::default(),
            snap_anim: None,
            model: Model::default(),
            gpu,
            uploaded: false,
            hovered: None,
            nav: ve_spacemouse::Nav::default(),
            fit_pending: false,
            last: None,
            texture: None,
            rect: None,
        }
    }

    /// Whether the view renders (it has a wgpu render state).
    pub fn has_gpu(&self) -> bool {
        self.gpu.is_some()
    }

    /// Take the view to another window: `render_state` is that window's (a widget calls it in `Widget::moved` with
    /// `ve_native::render_state(ctx)`), `None` when it has no wgpu. The scene, camera, selection, marks and settings
    /// stay, and on the same device so does everything uploaded; a finishing turn ends at once. In the window it is
    /// in already it does nothing.
    pub fn moved(&mut self, render_state: Option<&egui_wgpu::RenderState>) {
        if let (Some(gpu), Some(rs)) = (&self.gpu, render_state)
            && gpu.is_in(rs)
        {
            return;
        }
        // its clock is the old window's
        if let Some(anim) = self.snap_anim.take() {
            self.camera.rotation = anim.target();
        }
        self.hovered = None;
        self.rect = None;
        let stays = match (&mut self.gpu, render_state) {
            (Some(gpu), Some(rs)) => gpu.move_to(rs),
            (None, None) => true,
            _ => false,
        };
        if !stays {
            self.gpu = render_state.map(Gpu::new);
            self.uploaded = false;
            self.last = None;
        }
        self.texture = self.gpu.as_ref().and_then(Gpu::texture);
    }

    /// Show another scene: upload it, index it for picking, clear the parts, the selection and hover. The camera
    /// stays; call [`View3d::fit`] to frame the new scene.
    pub fn set_scene(&mut self, scene: Scene) {
        self.set_model(&Model::new(scene));
    }

    /// [`View3d::set_scene`] with a scene that is prepared already, such as one another view or [`crate::Cells`]
    /// shows too: its triangles are on the graphics device once.
    pub fn set_model(&mut self, model: &Model) {
        self.model = model.clone();
        self.uploaded = false;
        self.parts = None;
        self.selected_parts.clear();
        self.selection.clear();
        self.hovered = None;
        self.last = None;
    }

    /// The scene shown.
    pub fn scene(&self) -> &Scene {
        self.model.scene()
    }

    /// The scene shown, to show it elsewhere too.
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// The box around what is shown, its parts where they are now, guides left out.
    pub fn bounds(&self) -> Bounds {
        self.bounds_with(false)
    }

    fn bounds_with(&self, guides: bool) -> Bounds {
        match &self.parts {
            Some(parts) => self.model.bounds_of(parts, guides),
            None => self.model.bounds(),
        }
    }

    /// What this view gave to the GPU so far; zeros without one.
    pub fn stats(&self) -> Stats {
        self.gpu.as_ref().map_or_else(Stats::default, |g| g.stats)
    }

    /// Frame the whole scene at the next [`View3d::show`] (which knows the view's shape).
    pub fn fit(&mut self) {
        self.fit_pending = true;
    }

    /// Look from a preset direction and frame the scene.
    pub fn view(&mut self, preset: ViewPreset) {
        self.snap_anim = None;
        self.camera.rotation = preset.rotation();
        self.fit();
    }

    /// Hand the SpaceMouse's motion to the view; it is applied at the next [`View3d::show`] for that frame's
    /// time, and the view keeps asking for frames while the puck is pushed. Call it every frame with
    /// `mapping.apply(&mouse.axes())`.
    pub fn navigate(&mut self, nav: ve_spacemouse::Nav) {
        self.nav = nav;
    }

    /// A finishing turn onto a side is under way.
    pub fn snapping(&self) -> bool {
        self.snap_anim.is_some()
    }

    /// What was under the pointer at the last [`View3d::show`].
    pub fn hovered(&self) -> Option<Pick> {
        self.hovered
    }

    /// The picking index, for picks of the app's own (a ray from [`View3d::projector`]).
    pub fn picker(&self) -> &Picker {
        self.model.picker()
    }

    /// Where the view was on the screen at the last [`View3d::show`].
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// The projection of the camera in a screen rectangle.
    pub fn projector(&self, rect: Rect) -> Projector {
        self.camera.projector(rect, &self.bounds_with(true))
    }

    /// The view menu: preset views, fit, projection. The right-click menu shows it; an app can put it in its own
    /// menus too.
    pub fn menu_ui(&mut self, ui: &mut Ui) {
        if ui
            .button("Fit all")
            .on_hover_text("Frame the whole model")
            .clicked()
        {
            self.fit();
            ui.close();
        }
        ui.separator();
        for preset in ViewPreset::ALL {
            if ui
                .button(format!("{} view", capitalize(preset.name())))
                .clicked()
            {
                self.view(preset);
                ui.close();
            }
        }
        ui.separator();
        self.projection_ui(ui);
        ui.separator();
        self.snap.ui(ui);
        ui.separator();
        self.xray_ui(ui);
        ui.separator();
        let clear = ui.add_enabled(
            !(self.selection.is_empty() && self.selected_parts.is_empty()),
            egui::Button::new("Clear selection"),
        );
        let clear = clear
            .on_disabled_hover_text("Nothing is selected: click a face or an edge to select it");
        if clear.clicked() {
            self.selection.clear();
            self.selected_parts.clear();
            ui.close();
        }
    }

    /// Orthographic or perspective, and the field of view, for the view menu or an app's own panel (V3D-5). The
    /// scale at the target is kept through both, so the model stays the size it was and only the depth changes.
    /// Returns whether either changed (an app that keeps them as settings saves them then).
    pub fn projection_ui(&mut self, ui: &mut Ui) -> bool {
        projection_ui(&mut self.camera, ui)
    }

    /// The X-ray switch and how hidden edges look, for the view menu or an app's own panel (V3D-4).
    pub fn xray_ui(&mut self, ui: &mut Ui) {
        ui.check(&mut self.xray, "X-ray").on_hover_text(
            "See through the model: the faces faded, the edges behind them drawn too",
        );
        ui.horizontal(|ui| {
            ui.label("Hidden edges");
            for h in HiddenEdges::ALL {
                ui.radio_value(&mut self.style.hidden_edges, h, capitalize(h.name()))
                    .on_hover_text(match h {
                        HiddenEdges::Thin => "Thinner solid lines",
                        HiddenEdges::Dashed => {
                            "Thinner dashed lines, as a drawing shows hidden lines"
                        }
                    });
            }
        });
    }

    /// Show the view in all the space left.
    pub fn show(&mut self, ui: &mut Ui) -> View3dResponse {
        let size = ui.available_size().max(vec2(16.0, 16.0));
        self.show_sized(ui, size)
    }

    /// Show the view at a size.
    pub fn show_sized(&mut self, ui: &mut Ui, size: Vec2) -> View3dResponse {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        self.rect = Some(rect);
        if self.fit_pending {
            self.camera.fit(&self.bounds(), rect.aspect_ratio());
            self.fit_pending = false;
        }
        let clicked = self.input(ui, rect, &response);
        let projector = self.projector(rect);
        let hover_pos = response.hover_pos().filter(|_| !response.dragged());
        self.hovered =
            hover_pos.and_then(|p| self.pick_at(&projector, p, self.style.edge_tolerance));

        if ui.is_rect_visible(rect) {
            let painter = ui.painter_at(rect);
            self.paint(ui, &painter, rect, &projector, Color32::WHITE);
            self.paint_marks(ui, &painter, &projector);
        }
        let response = response
            .context_menu(|ui| {
                self.menu_ui(ui);
                ui.separator();
                ui.weak(HELP);
            })
            .map_or(response.clone(), |r| r.response);
        View3dResponse {
            response,
            hovered: self.hovered,
            clicked,
        }
    }

    /// Render the scene through [`View3d::camera`] into `rect` and paint it with `painter`, `tint` multiplying
    /// it (white: as is; a lower alpha: see-through). No input, hover or marks: for a layer over other content,
    /// such as a drawing, turned by the app. Without wgpu it paints nothing.
    pub fn paint_overlay(&mut self, ui: &Ui, painter: &egui::Painter, rect: Rect, tint: Color32) {
        self.rect = Some(rect);
        self.hovered = None;
        let projector = self.projector(rect);
        if self.gpu.is_some() {
            self.paint(ui, painter, rect, &projector, tint);
        }
    }

    /// Render the scene through [`View3d::camera`] into a picture `size` points large (at `ctx`'s pixels per
    /// point, at most the GPU's texture limit) without showing it: its egui texture and its wgpu view, for an app
    /// that composites it itself (a blend pass over a drawing). The picture is gamma-encoded RGBA, transparent where
    /// there is nothing, its colour premultiplied by coverage at the edges. `None` without wgpu.
    pub fn render_offscreen(
        &mut self,
        ctx: &egui::Context,
        size: Vec2,
    ) -> Option<(egui::TextureId, egui_wgpu::wgpu::TextureView)> {
        self.gpu.as_ref()?;
        let rect = Rect::from_min_size(Pos2::ZERO, size.max(vec2(1.0, 1.0)));
        let projector = self.projector(rect);
        let visuals = ctx.global_style().visuals.clone();
        let looks = (&visuals, Tokens::of(ctx, ctx.theme()).colors.primary);
        let tex = self.render(ctx.pixels_per_point(), looks, rect, &projector)?;
        let view = self.gpu.as_ref()?.picture()?;
        Some((tex, view))
    }

    /// Pointer, scroll and SpaceMouse; returns the click's pick.
    fn input(&mut self, ui: &Ui, rect: Rect, response: &Response) -> Option<Pick> {
        let (dt, now, modifiers, scroll, zoom) = ui.input(|i| {
            (
                i.stable_dt.min(0.1),
                i.time,
                i.modifiers,
                i.smooth_scroll_delta,
                i.zoom_delta(),
            )
        });
        if !self.nav.is_zero() {
            self.camera.apply_nav(&self.nav, dt, rect.height());
            ui.ctx().request_repaint();
        }
        let pan_drag = response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
            || (response.dragged_by(egui::PointerButton::Primary) && modifiers.shift);
        if pan_drag {
            self.camera.pan(response.drag_delta(), rect.height());
        } else if response.dragged_by(egui::PointerButton::Primary) {
            self.camera.orbit(response.drag_delta());
        }
        // A turn by the puck or an orbit drag: when it lets go, finish onto the nearest side.
        let turning = self.nav.rotate.iter().any(|r| *r != 0.0)
            || (response.dragged_by(egui::PointerButton::Primary) && !pan_drag);
        if turning {
            self.snap_anim = None;
        }
        if self.release.update(turning) && self.snap.enabled && !modifiers.alt {
            self.snap_anim = SnapAnim::new(self.camera.rotation, now, self.snap.duration);
        }
        if let Some(anim) = self.snap_anim {
            let (q, done) = anim.at(now);
            self.camera.rotation = q;
            if done {
                self.snap_anim = None;
            } else {
                ui.ctx().request_repaint();
            }
        }
        let projector = self.projector(rect);
        if let Some(pos) = response.hover_pos() {
            let factor = zoom * (scroll.y / 200.0).exp();
            if (factor - 1.0).abs() > 1e-4 {
                let anchor = self.anchor(&projector, pos);
                self.camera.zoom_about(anchor, factor);
            }
        }
        if response.double_clicked()
            && let Some(pos) = response.interact_pointer_pos()
            && let Some(p) = self.pick_at(&projector, pos, self.style.edge_tolerance)
        {
            // Centre the view on the picked point and turn about it from now on, at the same depth.
            let depth = (p.point - self.camera.eye())
                .dot(-self.camera.back())
                .max(1e-4);
            self.camera.target = p.point;
            self.camera.distance = depth;
            return None;
        }
        if response.clicked_by(egui::PointerButton::Primary) {
            let pos = response.interact_pointer_pos()?;
            let pick = self.pick_at(&projector, pos, self.style.edge_tolerance);
            let add = modifiers.command || modifiers.shift;
            if self.parts.is_some() {
                select(&mut self.selected_parts, pick.and_then(|p| p.part()), add);
            } else {
                select(&mut self.selection, pick.and_then(|p| p.item()), add);
            }
            return pick;
        }
        None
    }

    /// What is under a screen point; in X-ray an edge behind a face too.
    fn pick_at(&self, projector: &Projector, pos: Pos2, tolerance: f32) -> Option<Pick> {
        let (picker, scene) = (self.model.picker(), self.model.scene());
        match &self.parts {
            Some(parts) => picker.pick_parts(scene, parts, projector, pos, tolerance, self.xray),
            None => picker.pick_through(scene, projector, pos, tolerance, self.xray),
        }
    }

    /// The point zooming keeps still: what is under the pointer, else the pointer on the target's plane.
    fn anchor(&self, projector: &Projector, pos: Pos2) -> Vec3 {
        let (picker, scene, ray) = (self.picker(), self.scene(), projector.ray(pos));
        let hit = match &self.parts {
            Some(parts) => picker.ray_parts(scene, parts, &ray),
            None => picker.ray(scene, &ray),
        };
        if let Some(p) = hit {
            return p.point;
        }
        projector
            .ray(pos)
            .plane(self.camera.target, self.camera.back())
            .unwrap_or(self.camera.target)
    }

    fn paint(
        &mut self,
        ui: &Ui,
        painter: &egui::Painter,
        rect: Rect,
        projector: &Projector,
        tint: Color32,
    ) {
        let visuals = ui.visuals().clone();
        let looks = (&visuals, Tokens::of_ui(ui).colors.primary);
        match self.render(ui.ctx().pixels_per_point(), looks, rect, projector) {
            Some(tex) => {
                painter.image(
                    tex,
                    rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    tint,
                );
            }
            None => {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "The 3D view needs the wgpu renderer\n(eframe: renderer: Renderer::Wgpu)",
                    FontId::proportional(13.0),
                    visuals.weak_text_color(),
                );
            }
        }
    }

    /// Render into the view's texture when something changed; `None` without wgpu.
    fn render(
        &mut self,
        ppp: f32,
        (visuals, select): (&egui::Visuals, Color32),
        rect: Rect,
        projector: &Projector,
    ) -> Option<egui::TextureId> {
        let hover_color = self
            .style
            .hover
            .unwrap_or(visuals.widgets.hovered.fg_stroke.color);
        let select_color = self.style.selection.unwrap_or(select);
        let gpu = self.gpu.as_mut()?;
        if !self.uploaded {
            gpu.set_model(&self.model);
            self.uploaded = true;
            self.last = None;
        }
        let px = [
            (rect.width() * ppp).round().max(1.0) as u32,
            (rect.height() * ppp).round().max(1.0) as u32,
        ];
        let keys = self.model.keys();
        let key = |item: Item| match item {
            Item::Face { mesh, face } => keys.face(mesh, face),
            Item::Edge { set, edge } => keys.edge(set, edge),
        };
        let mut selected = [[0u32; 4]; 4];
        for (i, item) in self.selection.iter().take(MAX_SELECTED).enumerate() {
            selected[i / 4][i % 4] = key(*item);
        }
        // a hovered part lights up as a whole, by its instance
        let hovered = self.hovered.filter(|p| p.part().is_none());
        let (hover_face, hover_edge) = match hovered.and_then(|p| p.item()) {
            Some(i @ Item::Face { .. }) => (key(i), 0),
            Some(i @ Item::Edge { .. }) => (0, key(i)),
            None => (0, 0),
        };
        let u = Uniforms {
            hover: [hover_face, hover_edge, 0, 0],
            selected,
            hover_color: gpu::linear(hover_color),
            select_color: gpu::linear(select_color),
            xray: if self.xray {
                let dash = match self.style.hidden_edges {
                    HiddenEdges::Thin => [0.0, 0.0],
                    HiddenEdges::Dashed => DASH.map(|d| d * ppp),
                };
                [
                    self.style.xray_opacity.clamp(0.0, 0.99),
                    self.style.hidden_width.max(0.0),
                    dash[0],
                    dash[1],
                ]
            } else {
                [1.0, 1.0, 0.0, 0.0]
            },
            ..Uniforms::of(projector, px.map(|p| p as f32), ppp)
        };
        let list = match &self.parts {
            Some(parts) => {
                let hovered = self.hovered.and_then(|p| p.part());
                DrawList::parts(parts, |i| Lit {
                    hovered: hovered == Some(i),
                    selected: self.selected_parts.contains(&i),
                })
            }
            None => DrawList::at_rest(),
        };
        let moved = gpu.set_parts(list);
        // Render only when something changed: an idle view costs nothing on the GPU.
        if moved || self.last != Some((u, px)) || self.texture.is_none() {
            self.texture = Some(gpu.render(px, &u));
            self.last = Some((u, px));
        }
        self.texture
    }

    fn paint_marks(&self, ui: &Ui, painter: &egui::Painter, projector: &Projector) {
        let visuals = ui.visuals();
        let accent = Tokens::of_ui(ui).colors.primary;
        let bg = visuals.extreme_bg_color.gamma_multiply(0.85);
        let font = FontId::proportional(12.0);
        for mark in &self.marks {
            let color = mark.color.unwrap_or(accent);
            let (anchor, offset) = match &mark.shape {
                MarkShape::Point(p) => {
                    let Some((s, _)) = projector.project(*p) else {
                        continue;
                    };
                    painter.circle_filled(s, self.style.mark_radius, color);
                    (s, vec2(8.0, -8.0))
                }
                MarkShape::Segment(a, b) => {
                    let (Some((sa, _)), Some((sb, _))) =
                        (projector.project(*a), projector.project(*b))
                    else {
                        continue;
                    };
                    painter.line_segment([sa, sb], Stroke::new(self.style.mark_width, color));
                    painter.circle_filled(sa, self.style.mark_radius, color);
                    painter.circle_filled(sb, self.style.mark_radius, color);
                    (sa.lerp(sb, 0.5), vec2(6.0, -6.0))
                }
            };
            if !mark.label.is_empty() {
                let galley =
                    painter.layout_no_wrap(mark.label.clone(), font.clone(), visuals.text_color());
                let at = anchor + offset - vec2(0.0, galley.size().y);
                let r = Rect::from_min_size(at, galley.size()).expand(3.0);
                painter.rect_filled(r, 3.0, bg);
                painter.galley(at, galley, visuals.text_color());
            }
        }
    }
}

/// A click on `item`: it alone is selected then, or with `add` it goes in or out. A click on nothing clears.
fn select<T: PartialEq>(selection: &mut Vec<T>, item: Option<T>, add: bool) {
    match item {
        Some(item) if add => match selection.iter().position(|s| *s == item) {
            Some(i) => {
                selection.remove(i);
            }
            None => selection.push(item),
        },
        Some(item) => *selection = vec![item],
        None if !add => selection.clear(),
        None => {}
    }
}

const HELP: &str = "Drag: turn · right or middle drag: pan · scroll: zoom at the pointer\n\
Double-click: centre and turn about that point · click: select, ctrl+click: add · right-click: views\n\
Snap on: a turn finishes onto the nearest side when it lets go; hold Alt to keep the free angle";

/// Orthographic or perspective and the field of view of `camera`, as [`View3d::projection_ui`] shows them; for a
/// camera an app keeps outside a [`View3d`] too. Returns whether either changed.
pub fn projection_ui(camera: &mut Camera, ui: &mut Ui) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        for p in [Projection::Orthographic, Projection::Perspective] {
            if ui
                .radio(camera.projection == p, capitalize(p.name()))
                .on_hover_text(match p {
                    Projection::Perspective => "Farther things look smaller: for looking at depth",
                    Projection::Orthographic => {
                        "Parallel lines stay parallel, sizes don't change with depth: for measuring"
                    }
                })
                .clicked()
                && camera.projection != p
            {
                camera.projection = p;
                changed = true;
            }
        }
    });
    let perspective = camera.projection == Projection::Perspective;
    let mut deg = camera.fov_y.to_degrees();
    ui.horizontal(|ui| {
        ui.add_enabled_ui(perspective, |ui| {
            ui.label("Field of view");
            let r = ui
                .add(
                    egui::DragValue::new(&mut deg)
                        .range(Camera::FOV_MIN.to_degrees()..=Camera::FOV_MAX.to_degrees())
                        .speed(0.5)
                        .max_decimals(0)
                        .suffix("°"),
                )
                .on_hover_text(
                    "Vertical, in degrees: wider shows depth more strongly; the model keeps its size at the target",
                )
                .on_disabled_hover_text(
                    "Orthographic has no field of view: pick Perspective to set it",
                );
            if r.changed() {
                camera.set_fov_y(deg.to_radians());
                changed = true;
            }
        });
    });
    changed
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}
