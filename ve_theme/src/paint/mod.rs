//! The gradient painter (THM-24): shapes whose colour changes over them, as CPU meshes with a colour per
//! vertex, so glow, wgpu, the browser and kittest snapshots all draw them the same.
//!
//! egui fills a shape with one colour. Here a closure colours every vertex instead:
//!
//! - [`fill`]: a rounded rectangle, cut into columns and rows at most [`STEP_PT_MAX`] apart with exact corners.
//! - [`ring`]: a band along any closed outline ([`rounded_rect_outline`], a hexagon's corners).
//! - [`arc`]: a band along part of a circle; with [`Spot::along`] a conic colour.
//! - [`pie`]: a share of a disc in one colour, for progress.
//! - [`strip`]: a band along any polyline, open or closed.
//!
//! The colour closures come from a [`ColorRamp`] (a [`Gradient`] of n stops, an OKLCH [`HueRamp`] or any
//! `Fn(f32) -> Color32`) placed on the shape by [`linear`], [`radial`] (a falloff from a centre) or [`conic`].
//! [`additive`] turns a colour into light that adds to what lies below it (premultiplied, alpha 0).
//!
//! ```
//! # egui::__run_test_ui(|ui| {
//! use ve_theme::paint::{self, Gradient};
//! let c = ve_theme::Tokens::dark().colors;
//! let rect = egui::Rect::from_min_size(ui.min_rect().min, egui::vec2(120.0, 24.0));
//! let ramp = Gradient::even(&[c.primary, c.accent]);
//! paint::fill(ui.painter(), rect, 3.0, paint::linear(ramp, rect.left_center(), rect.right_center()));
//! # });
//! ```
//!
//! Every edge is antialiased by a feather one physical pixel wide, as egui's own shapes are. ve_gpu's
//! `Batch::gradient` stays the choice for wgpu-only views with many shapes.

mod color;
mod demo;
mod mesh;

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use egui::epaint::{CornerRadiusF32, PathShape};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};

pub use color::{
    ColorRamp, Gradient, HueRamp, Mix, Oklab, Oklch, Stop, additive, conic, linear, radial,
};
pub use demo::demo;
pub use mesh::{Ends, STEP_PT_MAX, Spot, arc_points, fill_mesh, rounded_rect_outline, strip_mesh};

/// One physical pixel in points: the feather that keeps an edge crisp.
fn feather(painter: &Painter) -> f32 {
    1.0 / painter.pixels_per_point()
}

/// Adds `mesh` unless it is empty. wgpu panics on a mesh with vertices and no triangles, so none leaves here.
pub(crate) fn add_mesh(painter: &Painter, mesh: egui::Mesh) {
    debug_assert!(
        mesh.vertices.is_empty() == mesh.indices.is_empty(),
        "a half-empty mesh: {} vertices, {} indices",
        mesh.vertices.len(),
        mesh.indices.len()
    );
    debug_assert!(mesh.is_valid(), "a mesh indexes past its vertices");
    if !mesh.indices.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// Fills a rounded rectangle, each vertex coloured by `color` from its position ([`fill_mesh`]).
pub fn fill(
    painter: &Painter,
    rect: Rect,
    radius: impl Into<CornerRadiusF32>,
    color: impl Fn(Pos2) -> Color32,
) {
    add_mesh(painter, fill_mesh(rect, radius, feather(painter), color));
}

/// Draws a band of `width` centred on the closed `outline`, each edge vertex coloured by `color`
/// ([`strip_mesh`] with [`Ends::Closed`]).
pub fn ring(painter: &Painter, outline: &[Pos2], width: f32, color: impl Fn(Spot) -> Color32) {
    strip(painter, outline, Ends::Closed, width, color);
}

/// Draws a band of `width` along the polyline `points` ([`strip_mesh`]).
pub fn strip(
    painter: &Painter,
    points: &[Pos2],
    ends: Ends,
    width: f32,
    color: impl Fn(Spot) -> Color32,
) {
    add_mesh(
        painter,
        strip_mesh(points, ends, width, feather(painter), color),
    );
}

/// Draws a band of `width` along the circle of `radius` around `centre`, from angle `start` to `end` (radians,
/// 0 pointing right, growing clockwise on screen). [`Spot::along`] runs from 0 at `start` to 1 at `end`: a
/// conic colour, a spinner's fading tail.
pub fn arc(
    painter: &Painter,
    centre: Pos2,
    radius: f32,
    (start, end): (f32, f32),
    width: f32,
    color: impl Fn(Spot) -> Color32,
) {
    let points = arc_points(centre, radius, start, end);
    let full = (end - start).abs() >= TAU - 1e-4;
    let ends = if full { Ends::Closed } else { Ends::Open };
    strip(painter, &points, ends, width, color);
}

/// The `share` of the disc of `radius` around `centre`, 0 to 1, filled clockwise from the top; the whole disc from 1 on.
pub fn pie(centre: Pos2, radius: f32, share: f32, fill: Color32) -> Shape {
    if share >= 1.0 {
        return Shape::circle_filled(centre, radius, fill);
    }
    let sweep = share.max(0.0) * TAU;
    let slice = |from: f32, to: f32| {
        let arc = arc_points(centre, radius, from - FRAC_PI_2, to - FRAC_PI_2);
        let points = std::iter::once(centre).chain(arc).collect();
        Shape::Path(PathShape::convex_polygon(points, fill, Stroke::NONE))
    };
    // A share past half is not convex: two slices.
    if sweep > PI {
        Shape::Vec(vec![slice(0.0, PI), slice(PI, sweep)])
    } else {
        slice(0.0, sweep)
    }
}
