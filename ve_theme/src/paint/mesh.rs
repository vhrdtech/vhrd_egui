//! The meshes: a rounded rectangle filled in columns, a strip along a polyline, and the outlines they follow.
//! Every vertex gets its colour from the caller; a feather ring with alpha 0 outside antialiases the edge, as
//! egui's tessellator does.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use egui::epaint::CornerRadiusF32;
use egui::{Color32, Mesh, Pos2, Rect, Vec2, pos2, vec2};

/// The widest gap between two vertices inside a shape, in points. egui mixes vertex colours in gamma space; at
/// 4 pt a hue ramp shows no bands.
pub const STEP_PT_MAX: f32 = 4.0;

/// How far a curve may stray from the true arc, in points.
const ARC_TOLERANCE_PT: f32 = 0.1;

/// Most segments for one arc of a corner or an [`arc_points`] call per quarter turn.
const QUARTER_SEGMENTS_MAX: usize = 64;

/// The longest miter at a sharp corner of a strip, in half widths.
const MITER_MAX: f32 = 2.0;

/// Points closer than this count as one, in points.
const SAME_PT: f32 = 1e-3;

/// A point of a [`strip_mesh`] handed to its colour closure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Where the vertex sits.
    pub pos: Pos2,
    /// How far along the strip, `0.0` at its first point to `1.0` at its end (a closed strip: back at the first
    /// point, which itself has `0.0`).
    pub along: f32,
    /// Which edge: `1.0` on the left of travel as seen on screen, `-1.0` on the right. For a clockwise outline
    /// such as [`rounded_rect_outline`], `1.0` is the outside.
    pub across: f32,
}

/// Whether a strip closes on itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    /// The last point joins the first: a ring along an outline.
    Closed,
    /// Two free ends, each with a feathered cap: an arc, a line.
    Open,
}

/// Segments for an arc of `angle` radians and `radius` points that stays within [`ARC_TOLERANCE_PT`] of the
/// true curve and keeps vertices at most [`STEP_PT_MAX`] apart.
fn arc_segments(radius: f32, angle: f32) -> usize {
    let angle = angle.abs();
    if radius <= SAME_PT || angle <= f32::EPSILON {
        return 1;
    }
    let by_error = if radius > ARC_TOLERANCE_PT {
        angle / (1.0 - ARC_TOLERANCE_PT / radius).acos()
    } else {
        1.0
    };
    let by_step = radius * angle / STEP_PT_MAX;
    let max = (QUARTER_SEGMENTS_MAX as f32 * angle / FRAC_PI_2)
        .ceil()
        .max(1.0);
    by_error.max(by_step).ceil().clamp(1.0, max) as usize
}

/// The corner radii fitted into `rect`: none negative, none past half the shorter side.
fn fit_radius(rect: Rect, radius: CornerRadiusF32) -> CornerRadiusF32 {
    let max = 0.5 * rect.width().min(rect.height());
    let fit = |r: f32| r.clamp(0.0, max.max(0.0));
    CornerRadiusF32 {
        nw: fit(radius.nw),
        ne: fit(radius.ne),
        sw: fit(radius.sw),
        se: fit(radius.se),
    }
}

/// How far a rounded corner pulls the edge in at `x`: `left_r` a left corner's radius, `right_r` a right one's.
fn corner_drop(rect: Rect, x: f32, left_r: f32, right_r: f32) -> f32 {
    let drop = |r: f32, d: f32| r - (r * r - d * d).max(0.0).sqrt();
    if x < rect.left() + left_r {
        drop(left_r, rect.left() + left_r - x)
    } else if x > rect.right() - right_r {
        drop(right_r, x - (rect.right() - right_r))
    } else {
        0.0
    }
}

/// A rounded rectangle as a mesh of columns at most [`STEP_PT_MAX`] apart, with a column through every corner
/// point so the curve is exact, each column cut into rows at most [`STEP_PT_MAX`] high. `color` gives each
/// vertex its colour from its position; `feather` (points, one physical pixel for a crisp edge) is the width of
/// the antialiased edge, half inside and half outside `rect` as egui draws it. A `rect` narrower than `feather`
/// gives an empty mesh: never vertices without triangles, which wgpu refuses.
pub fn fill_mesh(
    rect: Rect,
    radius: impl Into<CornerRadiusF32>,
    feather: f32,
    color: impl Fn(Pos2) -> Color32,
) -> Mesh {
    let mut mesh = Mesh::default();
    if !rect.is_positive() {
        return mesh;
    }
    let half = 0.5 * feather.max(0.0);
    let inner = rect.shrink(half.min(0.5 * rect.width().min(rect.height())));
    let r = radius.into();
    let r = fit_radius(
        inner,
        CornerRadiusF32 {
            nw: r.nw - half,
            ne: r.ne - half,
            sw: r.sw - half,
            se: r.se - half,
        },
    );

    let mut xs = vec![inner.left(), inner.right()];
    let cols = (inner.width() / STEP_PT_MAX).ceil().max(1.0) as usize;
    xs.extend((1..cols).map(|i| inner.left() + inner.width() * i as f32 / cols as f32));
    for (radius, left) in [(r.nw, true), (r.sw, true), (r.ne, false), (r.se, false)] {
        let n = arc_segments(radius, FRAC_PI_2);
        xs.extend((1..n).map(|i| {
            let x = radius * (1.0 - (FRAC_PI_2 * i as f32 / n as f32).cos());
            if left {
                inner.left() + x
            } else {
                inner.right() - x
            }
        }));
        xs.push(if left {
            inner.left() + radius
        } else {
            inner.right() - radius
        });
    }
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < SAME_PT);
    if xs.len() < 2 {
        // Narrower than the feather: the columns meet, no triangle fits between them.
        return mesh;
    }

    let rows = (inner.height() / STEP_PT_MAX).ceil().max(1.0) as usize;
    let per_col = rows + 1;
    mesh.reserve_vertices(xs.len() * per_col + 2 * (xs.len() + rows) + 4);
    for &x in &xs {
        let top = inner.top() + corner_drop(inner, x, r.nw, r.ne);
        let bottom = inner.bottom() - corner_drop(inner, x, r.sw, r.se);
        for j in 0..per_col {
            let p = pos2(x, top + (bottom - top) * j as f32 / rows as f32);
            mesh.colored_vertex(p, color(p));
        }
    }
    for i in 0..xs.len() - 1 {
        for j in 0..rows {
            let a = (i * per_col + j) as u32;
            let (b, c) = (a + 1, a + per_col as u32);
            mesh.add_triangle(a, c, b);
            mesh.add_triangle(b, c, c + 1);
        }
    }

    if half > 0.0 {
        // Clockwise on screen: up the left column, along the top, down the right column, back along the bottom.
        let last = xs.len() - 1;
        let at = |i: usize, j: usize| (i * per_col + j) as u32;
        let mut ring: Vec<u32> = (0..per_col).rev().map(|j| at(0, j)).collect();
        ring.extend((1..last).map(|i| at(i, 0)));
        ring.extend((0..per_col).map(|j| at(last, j)));
        ring.extend((1..last).rev().map(|i| at(i, rows)));
        feather_ring(&mut mesh, &ring, 2.0 * half);
    }
    mesh
}

/// Adds a band of `width` outside the closed, clockwise loop of vertices `ring`, fading to transparent.
fn feather_ring(mesh: &mut Mesh, ring: &[u32], width: f32) {
    let pos = |i: u32| mesh.vertices.get(i as usize).map_or(Pos2::ZERO, |v| v.pos);
    let mut loop_: Vec<u32> = Vec::with_capacity(ring.len());
    for &i in ring {
        if loop_
            .last()
            .is_none_or(|&l| pos(l).distance(pos(i)) >= SAME_PT)
        {
            loop_.push(i);
        }
    }
    while loop_.len() > 1
        && loop_
            .first()
            .zip(loop_.last())
            .is_some_and(|(&a, &b)| pos(a).distance(pos(b)) < SAME_PT)
    {
        loop_.pop();
    }
    if loop_.len() < 3 {
        return;
    }
    let points: Vec<Pos2> = loop_.iter().map(|&i| pos(i)).collect();
    let normals = miter_normals(&points, Ends::Closed);
    let first_outer = mesh.vertices.len() as u32;
    for (p, n) in points.iter().zip(&normals) {
        mesh.colored_vertex(*p + *n * width, Color32::TRANSPARENT);
    }
    let n = loop_.len();
    for k in 0..n {
        let k1 = (k + 1) % n;
        let (Some(&i0), Some(&i1)) = (loop_.get(k), loop_.get(k1)) else {
            continue;
        };
        let (o0, o1) = (first_outer + k as u32, first_outer + k1 as u32);
        mesh.add_triangle(i0, o0, i1);
        mesh.add_triangle(i1, o0, o1);
    }
}

/// The left normal of travel from `a` to `b` as seen on screen (y down), unit length; zero for a zero edge.
fn left_normal(a: Pos2, b: Pos2) -> Vec2 {
    let d = b - a;
    vec2(d.y, -d.x).normalized()
}

/// Per point, the left normal scaled to a miter: offsetting by it keeps both neighbouring edges parallel.
fn miter_normals(points: &[Pos2], ends: Ends) -> Vec<Vec2> {
    let n = points.len();
    (0..n)
        .map(|k| {
            let prev = match (k, ends) {
                (0, Ends::Open) => None,
                (0, Ends::Closed) => points.last(),
                _ => points.get(k - 1),
            };
            let next = match (k + 1 == n, ends) {
                (true, Ends::Open) => None,
                (true, Ends::Closed) => points.first(),
                _ => points.get(k + 1),
            };
            let p = points.get(k).copied().unwrap_or(Pos2::ZERO);
            let n_in = prev.map(|&q| left_normal(q, p));
            let n_out = next.map(|&q| left_normal(p, q));
            match (n_in, n_out) {
                (Some(a), Some(b)) => {
                    let m = (a + b).normalized();
                    let cos = m.dot(a);
                    if cos <= 1.0 / MITER_MAX {
                        m * MITER_MAX
                    } else {
                        m / cos
                    }
                }
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => Vec2::ZERO,
            }
        })
        .collect()
}

/// `points` with points inserted so no two neighbours are more than [`STEP_PT_MAX`] apart, and repeated points
/// dropped (a closed strip's closing point too).
fn densify(points: &[Pos2], ends: Ends) -> Vec<Pos2> {
    let mut clean: Vec<Pos2> = Vec::with_capacity(points.len());
    for &p in points {
        if clean.last().is_none_or(|l: &Pos2| l.distance(p) >= SAME_PT) {
            clean.push(p);
        }
    }
    if ends == Ends::Closed {
        while clean.len() > 1
            && clean
                .first()
                .zip(clean.last())
                .is_some_and(|(a, b)| a.distance(*b) < SAME_PT)
        {
            clean.pop();
        }
    }
    let mut out = Vec::with_capacity(clean.len() * 2);
    let edges = match ends {
        Ends::Closed => clean.len(),
        Ends::Open => clean.len().saturating_sub(1),
    };
    for k in 0..clean.len() {
        let Some(&a) = clean.get(k) else { continue };
        out.push(a);
        if k < edges {
            let b = clean.get((k + 1) % clean.len()).copied().unwrap_or(a);
            let parts = (a.distance(b) / STEP_PT_MAX).ceil().max(1.0) as usize;
            out.extend((1..parts).map(|i| a.lerp(b, i as f32 / parts as f32)));
        }
    }
    out
}

/// A strip of `width` points centred on the polyline `points`, with vertices at most [`STEP_PT_MAX`] apart along
/// it and miters at its corners. `color` gives each edge vertex its colour from a [`Spot`]; a feather of
/// `feather` points fades both edges (and an open strip's caps) to transparent. A strip thinner than `feather`
/// is drawn `feather` wide, its colour faded by `width / feather`, as egui draws thin lines.
pub fn strip_mesh(
    points: &[Pos2],
    ends: Ends,
    width: f32,
    feather: f32,
    color: impl Fn(Spot) -> Color32,
) -> Mesh {
    let mut mesh = Mesh::default();
    let points = densify(points, ends);
    if points.len() < 2 || width <= 0.0 {
        return mesh;
    }
    let feather = feather.max(0.0);
    let (core, outer, fade) = if width >= feather {
        (0.5 * (width - feather), 0.5 * (width + feather), 1.0)
    } else {
        (0.0, feather, width / feather)
    };
    let mut lengths = Vec::with_capacity(points.len());
    let mut total = 0.0;
    for k in 0..points.len() {
        lengths.push(total);
        let next = match (k + 1 == points.len(), ends) {
            (true, Ends::Open) => None,
            (true, Ends::Closed) => points.first(),
            _ => points.get(k + 1),
        };
        if let (Some(a), Some(b)) = (points.get(k), next) {
            total += a.distance(*b);
        }
    }
    let total = total.max(f32::EPSILON);
    let normals = miter_normals(&points, ends);

    let add_section = |mesh: &mut Mesh, p: Pos2, n: Vec2, along: f32, lit: bool| {
        let edge = |across: f32| {
            let pos = p + n * (core * across);
            let c = if lit {
                color(Spot { pos, along, across })
            } else {
                Color32::TRANSPARENT
            };
            (
                pos,
                if fade < 1.0 {
                    c.gamma_multiply(fade)
                } else {
                    c
                },
            )
        };
        mesh.colored_vertex(p + n * outer, Color32::TRANSPARENT);
        let (pos, c) = edge(1.0);
        mesh.colored_vertex(pos, c);
        let (pos, c) = edge(-1.0);
        mesh.colored_vertex(pos, c);
        mesh.colored_vertex(p - n * outer, Color32::TRANSPARENT);
    };

    let cap = |k: usize, toward: usize| {
        let p = points.get(k).copied().unwrap_or(Pos2::ZERO);
        let q = points.get(toward).copied().unwrap_or(p);
        (p, (p - q).normalized())
    };
    let open = ends == Ends::Open && feather > 0.0;
    if open {
        let (p, out) = cap(0, 1);
        let n = normals.first().copied().unwrap_or(Vec2::ZERO);
        add_section(&mut mesh, p + out * feather, n, 0.0, false);
    }
    for ((&p, &n), &s) in points.iter().zip(&normals).zip(&lengths) {
        add_section(&mut mesh, p, n, s / total, true);
    }
    if open {
        let last = points.len() - 1;
        let (p, out) = cap(last, last - 1);
        let n = normals.last().copied().unwrap_or(Vec2::ZERO);
        add_section(&mut mesh, p + out * feather, n, 1.0, false);
    }

    let sections = mesh.vertices.len() as u32 / 4;
    let joins = match ends {
        Ends::Closed => sections,
        Ends::Open => sections - 1,
    };
    for s in 0..joins {
        let a = s * 4;
        let b = ((s + 1) % sections) * 4;
        for lane in 0..3 {
            mesh.add_triangle(a + lane, b + lane, a + lane + 1);
            mesh.add_triangle(a + lane + 1, b + lane, b + lane + 1);
        }
    }
    mesh
}

/// The outline of a rounded rectangle, clockwise on screen from the top of its left edge, with the corners cut
/// as finely as [`fill_mesh`] cuts them. For [`strip_mesh`] with [`Ends::Closed`].
pub fn rounded_rect_outline(rect: Rect, radius: impl Into<CornerRadiusF32>) -> Vec<Pos2> {
    let r = fit_radius(rect, radius.into());
    let corners = [
        (r.nw, pos2(rect.left() + r.nw, rect.top() + r.nw), PI),
        (r.ne, pos2(rect.right() - r.ne, rect.top() + r.ne), 1.5 * PI),
        (r.se, pos2(rect.right() - r.se, rect.bottom() - r.se), 0.0),
        (
            r.sw,
            pos2(rect.left() + r.sw, rect.bottom() - r.sw),
            FRAC_PI_2,
        ),
    ];
    let mut out = Vec::new();
    for (radius, centre, start) in corners {
        if radius <= SAME_PT {
            out.push(centre);
        } else {
            out.extend(arc_points(centre, radius, start, start + FRAC_PI_2));
        }
    }
    out
}

/// Points on the arc around `centre` from angle `start` to `end` (radians, 0 pointing right, growing clockwise
/// on screen), both ends included, as finely as the corners of [`fill_mesh`].
pub fn arc_points(centre: Pos2, radius: f32, start: f32, end: f32) -> Vec<Pos2> {
    let sweep = (end - start).clamp(-TAU, TAU);
    let n = arc_segments(radius, sweep);
    (0..=n)
        .map(|i| {
            let a = start + sweep * i as f32 / n as f32;
            centre + radius * Vec2::angled(a)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(mesh: &Mesh) -> f32 {
        mesh.triangles()
            .map(|[a, b, c]| {
                let p = |i: u32| mesh.vertices[i as usize].pos;
                let (a, b, c) = (p(a), p(b), p(c));
                0.5 * ((b - a).x * (c - a).y - (c - a).x * (b - a).y).abs()
            })
            .sum()
    }

    fn opaque_area(mesh: &Mesh) -> f32 {
        let mut solid = mesh.clone();
        solid.indices.clear();
        for [a, b, c] in mesh.triangles() {
            if [a, b, c]
                .iter()
                .all(|&i| mesh.vertices[i as usize].color != Color32::TRANSPARENT)
            {
                solid.add_triangle(a, b, c);
            }
        }
        area(&solid)
    }

    fn max_edge(mesh: &Mesh) -> f32 {
        mesh.triangles()
            .flat_map(|[a, b, c]| [(a, b), (b, c), (c, a)])
            .map(|(a, b)| {
                mesh.vertices[a as usize]
                    .pos
                    .distance(mesh.vertices[b as usize].pos)
            })
            .fold(0.0, f32::max)
    }

    #[test]
    fn fill_covers_the_rounded_rect() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(120.0, 24.0));
        let mesh = fill_mesh(rect, 6.0, 0.0, |_| Color32::WHITE);
        assert!(mesh.is_valid());
        let want = 120.0 * 24.0 - (4.0 - PI) * 36.0;
        assert!(
            (area(&mesh) - want).abs() < 1.0,
            "{} vs {want}",
            area(&mesh)
        );
        for v in &mesh.vertices {
            assert!(rect.expand(1e-3).contains(v.pos), "{:?} outside", v.pos);
        }
    }

    #[test]
    fn fill_steps_stay_small_so_ramps_do_not_band() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 40.0));
        let mesh = fill_mesh(rect, 3.0, 0.0, |_| Color32::WHITE);
        // A cell's diagonal is the longest edge: at most STEP_PT_MAX on each side.
        assert!(
            max_edge(&mesh) <= STEP_PT_MAX * 2f32.sqrt() + 1e-3,
            "{}",
            max_edge(&mesh)
        );
    }

    #[test]
    fn fill_colours_each_vertex_from_its_place() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 10.0));
        let mesh = fill_mesh(rect, 0.0, 0.0, |p| Color32::from_gray((p.x * 2.0) as u8));
        for v in &mesh.vertices {
            assert_eq!(v.color, Color32::from_gray((v.pos.x * 2.0) as u8));
        }
    }

    #[test]
    fn feather_straddles_the_edge() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(60.0, 20.0));
        let mesh = fill_mesh(rect, 4.0, 1.0, |_| Color32::WHITE);
        assert!(mesh.is_valid());
        let bounds = mesh.calc_bounds();
        assert!((bounds.width() - 61.0).abs() < 0.01 && (bounds.height() - 21.0).abs() < 0.01);
        let solid = mesh
            .vertices
            .iter()
            .filter(|v| v.color != Color32::TRANSPARENT);
        for v in solid {
            assert!(rect.shrink(0.5 - 1e-3).contains(v.pos), "{:?}", v.pos);
        }
        // Half the feather inside, half outside: the drawn area matches the shape.
        let total = area(&mesh);
        let solid = opaque_area(&mesh);
        let want = 60.0 * 20.0 - (4.0 - PI) * 16.0;
        assert!(
            (0.5 * (total + solid) - want).abs() < 1.0,
            "{total} {solid} {want}"
        );
    }

    #[test]
    fn tiny_and_empty_rects_stay_valid() {
        assert!(fill_mesh(Rect::NOTHING, 3.0, 1.0, |_| Color32::WHITE).is_empty());
        let pill = fill_mesh(
            Rect::from_min_size(Pos2::ZERO, vec2(0.8, 0.8)),
            9.0,
            1.0,
            |_| Color32::WHITE,
        );
        assert!(pill.is_valid());
        assert!(
            pill.vertices
                .iter()
                .all(|v| v.pos.x.is_finite() && v.pos.y.is_finite())
        );
    }

    #[test]
    fn slivers_are_empty_or_whole() {
        for i in 0..=300 {
            let w = i as f32 * 0.01;
            for (size, feather) in [(vec2(w, 4.0), 1.0), (vec2(4.0, w), 1.0), (vec2(w, w), 0.5)] {
                let rect = Rect::from_min_size(pos2(3.3, 7.7), size);
                let mesh = fill_mesh(rect, 2.0, feather, |_| Color32::WHITE);
                assert!(mesh.is_valid(), "{size:?}");
                assert_eq!(
                    mesh.vertices.is_empty(),
                    mesh.indices.is_empty(),
                    "{size:?} feather {feather}: {} vertices, {} indices",
                    mesh.vertices.len(),
                    mesh.indices.len()
                );
            }
        }
    }

    #[test]
    fn outline_runs_clockwise_through_the_corners() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(40.0, 20.0));
        let pts = rounded_rect_outline(rect, 5.0);
        // Shoelace in screen coordinates: positive for clockwise.
        let signed: f32 = pts
            .iter()
            .zip(pts.iter().cycle().skip(1))
            .map(|(a, b)| a.x * b.y - b.x * a.y)
            .sum();
        assert!(signed > 0.0);
        let want = 800.0 - (4.0 - PI) * 25.0;
        // Chords cut each corner by at most ARC_TOLERANCE_PT: under 1 pt² here.
        assert!(
            (0.5 * signed - want).abs() < 1.0,
            "{} vs {want}",
            0.5 * signed
        );
        for p in &pts {
            assert!(rect.expand(1e-3).contains(*p));
        }
        let square = rounded_rect_outline(rect, 0.0);
        assert_eq!(
            square,
            vec![
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom()
            ]
        );
    }

    #[test]
    fn ring_band_has_its_width_and_outside_is_plus_one() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(40.0, 20.0));
        let pts = rounded_rect_outline(rect, 0.0);
        let mesh = strip_mesh(&pts, Ends::Closed, 2.0, 0.0, |s| {
            if s.across > 0.0 {
                Color32::WHITE
            } else {
                Color32::BLACK
            }
        });
        assert!(mesh.is_valid());
        let perimeter = 120.0;
        assert!(
            (area(&mesh) - 2.0 * perimeter).abs() < 0.5,
            "{}",
            area(&mesh)
        );
        for v in &mesh.vertices {
            if v.color == Color32::WHITE {
                assert!(
                    !rect.shrink(1e-3).contains(v.pos),
                    "outside edge inside: {:?}",
                    v.pos
                );
            }
            if v.color == Color32::BLACK {
                assert!(rect.contains(v.pos), "inside edge outside: {:?}", v.pos);
            }
        }
        assert!(max_edge(&mesh) <= (STEP_PT_MAX.powi(2) + 4.0 * 4.0).sqrt() + 1e-3);
    }

    #[test]
    fn open_arc_runs_along_from_zero_to_one_with_feathered_caps() {
        let pts = arc_points(Pos2::ZERO, 10.0, 0.0, PI);
        assert!(pts.first().unwrap().distance(pos2(10.0, 0.0)) < 1e-4);
        assert!(pts.last().unwrap().distance(pos2(-10.0, 0.0)) < 1e-4);
        let seen = std::cell::RefCell::new(Vec::new());
        let mesh = strip_mesh(&pts, Ends::Open, 3.0, 1.0, |s| {
            seen.borrow_mut().push(s.along);
            Color32::WHITE
        });
        let seen = seen.into_inner();
        assert!(mesh.is_valid());
        assert_eq!(seen.first().copied(), Some(0.0));
        assert!((seen.last().copied().unwrap() - 1.0).abs() < 1e-5);
        assert!(seen.windows(2).all(|w| w[1] >= w[0]));
        // Two transparent cap sections beyond the ends.
        let first_four = &mesh.vertices[..4];
        assert!(first_four.iter().all(|v| v.color == Color32::TRANSPARENT));
        assert!(first_four.iter().all(|v| v.pos.y < 0.0));
    }

    #[test]
    fn thin_strip_fades_instead_of_vanishing() {
        let mesh = strip_mesh(&[Pos2::ZERO, pos2(10.0, 0.0)], Ends::Open, 0.5, 1.0, |_| {
            Color32::WHITE
        });
        let lit = mesh
            .vertices
            .iter()
            .find(|v| v.color != Color32::TRANSPARENT)
            .unwrap();
        assert_eq!(lit.color, Color32::WHITE.gamma_multiply(0.5));
    }

    #[test]
    fn degenerate_strips_are_empty() {
        let none = |_: Spot| Color32::WHITE;
        assert!(strip_mesh(&[], Ends::Open, 2.0, 1.0, none).is_empty());
        assert!(strip_mesh(&[Pos2::ZERO, Pos2::ZERO], Ends::Open, 2.0, 1.0, none).is_empty());
        assert!(strip_mesh(&[Pos2::ZERO, pos2(1.0, 0.0)], Ends::Open, 0.0, 1.0, none).is_empty());
    }
}
