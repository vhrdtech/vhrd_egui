//! What every canvas of a graph shares (GRAPH-7): the camera that pans, zooms and follows, the calm hover, the
//! overlay with the controls and the problems.
//!
//! [`GraphView`](crate::GraphView) stands on it, and so does `ve_diagram`'s layered diagram.

mod hover;

use std::ops::RangeInclusive;

use egui::{Id, Pos2, Rect, Response, Sense, Ui, UiBuilder, Vec2};
use ve_theme::Tokens;

pub use hover::{HOVER_DELAY, HOVER_FADE, HOVER_STICK, Hover, Lit};

/// Where a canvas looks: the point of the picture at its centre and the zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Camera {
    /// The canvas point drawn at the canvas's centre, in points at 100 % zoom.
    pub center: Pos2,
    /// Screen points per canvas point, within [`ZOOM_RANGE`].
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            center: Pos2::ZERO,
            zoom: 1.0,
        }
    }
}

impl Camera {
    /// The screen position of canvas point `p` on a canvas at `rect`.
    pub fn to_screen(&self, rect: Rect, p: Pos2) -> Pos2 {
        rect.center() + (p - self.center) * self.zoom
    }

    /// The canvas point under screen position `p` on a canvas at `rect`.
    pub fn to_layout(&self, rect: Rect, p: Pos2) -> Pos2 {
        self.center + (p - rect.center()) / self.zoom
    }

    /// The camera that shows all of `bounds` on a canvas of `size`, at no more than [`FIT_ZOOM_MAX`].
    pub fn fitting(bounds: Rect, size: Vec2) -> Self {
        if !bounds.is_positive() {
            return Self::default();
        }
        let b = bounds.expand(FIT_MARGIN);
        let zoom = (size.x / b.width()).min(size.y / b.height());
        Self {
            center: b.center(),
            zoom: zoom.clamp(*ZOOM_RANGE.start(), FIT_ZOOM_MAX),
        }
    }

    /// Zooms by `factor` keeping canvas point under screen position `at` where it is.
    pub fn zoom_at(&mut self, rect: Rect, at: Pos2, factor: f32) {
        let fixed = self.to_layout(rect, at);
        self.zoom = (self.zoom * factor).clamp(*ZOOM_RANGE.start(), *ZOOM_RANGE.end());
        self.center = fixed - (at - rect.center()) / self.zoom;
    }
}

/// The zoom the canvas allows.
pub const ZOOM_RANGE: RangeInclusive<f32> = 0.05..=8.0;

/// Largest zoom a fit picks, so a small graph is not blown up.
pub const FIT_ZOOM_MAX: f32 = 1.5;

/// Room around the graph when it is fitted, in canvas points: for labels under nodes.
const FIT_MARGIN: f32 = 24.0;

/// Zoom from which every node shows its label; below it only the lit ones do.
pub const LABELS_ZOOM_MIN: f32 = 0.5;

/// Screen points from its fit at which a following camera snaps onto it and stops repainting.
const FOLLOW_NEAR: f32 = 0.25;

/// The camera with what moves it: the person's zoom and pan, or the picture it follows.
#[derive(Clone, Debug)]
pub struct Viewport {
    camera: Camera,
    follow: bool,
    fitted_once: bool,
}

impl Default for Viewport {
    /// Follows the picture until the person pans or zooms.
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            follow: true,
            fitted_once: false,
        }
    }
}

impl Viewport {
    /// Where the canvas looks.
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// Looks at `camera` and stops following the picture.
    pub fn set_camera(&mut self, camera: Camera) {
        self.camera = Camera {
            zoom: camera.zoom.clamp(*ZOOM_RANGE.start(), *ZOOM_RANGE.end()),
            ..camera
        };
        self.follow = false;
        self.fitted_once = true;
    }

    /// Fits the picture into the canvas and follows it, until the person pans or zooms.
    pub fn fit(&mut self) {
        self.follow = true;
    }

    /// Whether the camera follows the picture.
    pub fn is_following(&self) -> bool {
        self.follow
    }

    /// Zooms by scroll or pinch at the pointer, pans by dragging the background, or follows `bounds`, the
    /// picture's own. Returns whether the camera is still on its way to the picture it follows.
    pub fn show(
        &mut self,
        ui: &Ui,
        rect: Rect,
        response: &Response,
        dt: f32,
        bounds: Rect,
    ) -> bool {
        if response.hovered() {
            let (scroll, zoom, at) =
                ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
            let factor = zoom * (scroll.y / 200.0).exp();
            if (factor - 1.0).abs() > 1e-4
                && let Some(at) = at
            {
                self.camera.zoom_at(rect, at, factor);
                self.follow = false;
                ui.ctx().input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
            }
        }
        if response.dragged() {
            self.camera.center -= response.drag_delta() / self.camera.zoom;
            self.follow = false;
        }
        if self.follow {
            let target = Camera::fitting(bounds, rect.size());
            let near = (self.camera.center - target.center).length() * target.zoom < FOLLOW_NEAR
                && (self.camera.zoom / target.zoom - 1.0).abs()
                    < FOLLOW_NEAR / rect.width().max(1.0);
            if self.fitted_once && !near {
                let t = 1.0 - (-dt * 8.0).exp();
                self.camera.center = self.camera.center.lerp(target.center, t);
                self.camera.zoom += (target.zoom - self.camera.zoom) * t;
                return true;
            }
            self.camera = target;
            self.fitted_once = true;
        }
        false
    }
}

/// The controls at a canvas's top left, with the problems in its data under a fold.
///
/// The canvas under it takes no pointer.
#[derive(Clone, Copy, Debug)]
pub struct Overlay {
    /// Where it was drawn last frame.
    rect: Rect,
}

impl Default for Overlay {
    fn default() -> Self {
        Self {
            rect: Rect::NOTHING,
        }
    }
}

impl Overlay {
    /// Draws `controls` in a row and `problems` under a fold named `header`, over the canvas at `rect`; nothing
    /// without either.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        id: Id,
        controls: Option<impl FnOnce(&mut Ui)>,
        header: String,
        problems: &[String],
    ) {
        if controls.is_none() && problems.is_empty() {
            self.rect = Rect::NOTHING;
            return;
        }
        let tokens = Tokens::of_ui(ui);
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink(tokens.space.m))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        if self.rect.is_positive() {
            // Above the canvas and its nodes, under the controls: a click, drag or scroll on the overlay stays
            // there.
            let _blocker = child.interact(self.rect, id.with("overlay"), Sense::click_and_drag());
        }
        self.rect = egui::Frame::new()
            .fill(tokens.colors.surface.gamma_multiply(0.92))
            .stroke(egui::Stroke::new(tokens.stroke.thin, tokens.colors.line))
            .corner_radius(tokens.radius.l)
            .inner_margin(tokens.space.s)
            .show(&mut child, |ui| {
                if let Some(controls) = controls {
                    ui.horizontal(controls);
                }
                if !problems.is_empty() {
                    let header = egui::RichText::new(header).color(tokens.colors.warn);
                    ve_basics::fold_rest(ui, (id, "problems"), header, |ui| {
                        for p in problems {
                            ui.label(p);
                        }
                    });
                }
            })
            .response
            .rect;
    }
}

/// The distance from `p` to the nearest point of a polyline.
pub fn distance_to_line(line: &[Pos2], p: Pos2) -> f32 {
    line.windows(2)
        .map(|w| distance_to_segment(w[0], w[1], p))
        .fold(f32::INFINITY, f32::min)
}

fn distance_to_segment(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_sq();
    if l2 < 1e-6 {
        return a.distance(p);
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    #[test]
    fn the_distance_to_a_line_is_to_its_nearest_segment() {
        let line = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0)];
        assert_eq!(distance_to_line(&line, pos2(5.0, 3.0)), 3.0);
        assert_eq!(distance_to_line(&line, pos2(13.0, 5.0)), 3.0);
        assert_eq!(distance_to_line(&line, pos2(-4.0, -3.0)), 5.0);
    }
}
