//! What a scene is read by: a ground grid, axes, straight and curved arrows (V3D-8).

use std::f32::consts::{PI, TAU};

use egui::Color32;
use glam::{Affine3A, Quat, Vec3};

use crate::scene::{LineSet, Mesh};

/// The colours of X, Y and Z: red, green, blue.
pub const AXIS_COLORS: [Color32; 3] = [
    Color32::from_rgb(0xd8, 0x3a, 0x3a),
    Color32::from_rgb(0x3c, 0xa8, 0x48),
    Color32::from_rgb(0x3a, 0x6c, 0xe0),
];

/// Lines of a grid on either side of the middle one, at most.
const GRID_LINES_MAX: f32 = 500.0;
/// Segments around an arrow.
const AROUND: usize = 16;
/// An arrow's head over the width of its shaft: its length and its own width.
const HEAD: (f32, f32) = (4.0, 3.0);

/// A square grid on the ground (z = 0) about the origin: lines `step` apart, reaching `half` to each side at most
/// (rounded down to whole steps, and to 500 lines). Show it as a guide ([`crate::Part::as_guide`]).
pub fn grid(half: f32, step: f32, color: Color32) -> LineSet {
    let steps = (half / step).floor();
    let mut polylines = Vec::new();
    if step > 0.0 && steps >= 1.0 {
        let n = steps.min(GRID_LINES_MAX) as i32;
        let end = n as f32 * step;
        for i in -n..=n {
            let at = i as f32 * step;
            polylines.push(vec![Vec3::new(at, -end, 0.0), Vec3::new(at, end, 0.0)]);
            polylines.push(vec![Vec3::new(-end, at, 0.0), Vec3::new(end, at, 0.0)]);
        }
    }
    LineSet {
        polylines,
        color,
        width: 1.0,
    }
}

/// Three arrows from the origin, X red, Y green and Z blue ([`AXIS_COLORS`]), a face each in this order, each as long
/// as `lengths` says for its axis.
pub fn axes(lengths: Vec3, width: f32) -> Mesh {
    let mut all = Mesh::default();
    for (i, color) in AXIS_COLORS.into_iter().enumerate() {
        let axis = Vec3::AXES[i];
        let turn = Affine3A::from_quat(Quat::from_rotation_arc(Vec3::Z, axis));
        all.append(&arrow(lengths[i], width, color), &turn);
    }
    all
}

/// An arrow from the origin along +Z, one face: a shaft `width` thick and a head, `length` in all.
///
/// Its length is part of the mesh. One that changes from frame to frame is [`crate::Part::arrow`].
pub fn arrow(length: f32, width: f32, color: Color32) -> Mesh {
    let (head_length, head_width) = head_size(length, width);
    let neck = length - head_length;
    let (thin, thick) = (width * 0.5, head_width * 0.5);
    let mut profile = vec![(0.0, 0.0), (thin, 0.0), (thin, neck)];
    if neck <= 0.0 {
        profile.clear();
        profile.push((0.0, 0.0));
    }
    profile.extend([(thick, neck), (0.0, length)]);
    lathe(&profile, AROUND, color)
}

/// The shaft of [`crate::Part::arrow`]: 1 thick and 1 long along +Z.
pub fn arrow_shaft(color: Color32) -> Mesh {
    lathe(
        &[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (0.0, 1.0)],
        AROUND,
        color,
    )
}

/// The head of [`crate::Part::arrow`]: a cone 1 wide and 1 long, its tip at +Z.
pub fn arrow_head(color: Color32) -> Mesh {
    lathe(&[(0.0, 0.0), (0.5, 0.0), (0.0, 1.0)], AROUND, color)
}

/// How long and how wide the head of an arrow is that is `length` long with a shaft of `width`.
pub(crate) fn head_size(length: f32, width: f32) -> (f32, f32) {
    let whole = width * HEAD.0;
    let long = whole.min(length);
    // a short arrow has a smaller head of the same shape
    (
        long,
        width * HEAD.1 * if whole > 0.0 { long / whole } else { 0.0 },
    )
}

/// An arrow curved about +Z, one face: on a circle of `radius` about the origin from +X on by `sweep` radians, a
/// positive one counterclockwise seen from +Z, as a positive torque turns. The shaft is `width` thick; a sweep past a
/// full turn counts as a full turn.
pub fn curved_arrow(radius: f32, width: f32, sweep: f32, color: Color32) -> Mesh {
    let mut mesh = Mesh {
        face_colors: vec![color],
        ..Mesh::default()
    };
    let turn = sweep.abs().min(TAU);
    if !(sweep.is_finite() && radius > 0.0 && width > 0.0 && turn > 0.0) {
        return mesh;
    }
    let (head_length, head_width) = head_size(radius * turn, width);
    let bend = head_length / radius;
    let neck = turn - bend;
    let along = ((neck / TAU * 64.0).ceil() as usize).max(1);
    if neck > 0.0 {
        tube(&mut mesh, radius, width * 0.5, neck, along);
        cap(&mut mesh, radius, width * 0.5);
    }
    // the head is straight: from the neck along the circle's chord
    let on = |angle: f32| Vec3::new(angle.cos(), angle.sin(), 0.0) * radius;
    let (base, tip) = (on(neck), on(turn));
    let along = Quat::from_rotation_arc(Vec3::Z, (tip - base).normalize_or(Vec3::Y));
    let size = Vec3::new(head_width, head_width, base.distance(tip));
    let head = Affine3A::from_scale_rotation_translation(size, along, base);
    mesh.append(&arrow_head(color), &head);
    // one face in all
    mesh.face_colors.truncate(1);
    mesh.face_of_triangle.fill(0);
    if sweep < 0.0 {
        mesh.positions.iter_mut().for_each(|p| p.y = -p.y);
        mesh.normals.iter_mut().for_each(|n| n.y = -n.y);
        // a mirror turns the triangles round
        mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    mesh
}

/// Adds a tube of radius `thin` along the circle of `radius` from +X on by `angle`.
fn tube(mesh: &mut Mesh, radius: f32, thin: f32, angle: f32, along: usize) {
    let base = mesh.positions.len() as u32;
    for i in 0..=along {
        let (sin, cos) = (angle * i as f32 / along as f32).sin_cos();
        let out = Vec3::new(cos, sin, 0.0);
        for k in 0..AROUND {
            let (up, side) = (k as f32 / AROUND as f32 * TAU).sin_cos();
            let normal = out * side + Vec3::Z * up;
            mesh.positions.push(out * radius + normal * thin);
            mesh.normals.push(normal);
        }
    }
    let ring = AROUND as u32;
    for i in 0..along as u32 {
        for k in 0..ring {
            let (a, b) = (base + i * ring + k, base + i * ring + (k + 1) % ring);
            mesh.triangles
                .extend([[a, b + ring, b], [a, a + ring, b + ring]]);
            mesh.face_of_triangle.extend([0, 0]);
        }
    }
}

/// Closes the start of a [`tube`].
fn cap(mesh: &mut Mesh, radius: f32, thin: f32) {
    let middle = Vec3::X * radius;
    let base = mesh.positions.len() as u32;
    mesh.positions.push(middle);
    for k in 0..AROUND {
        let (up, side) = (k as f32 / AROUND as f32 * TAU).sin_cos();
        mesh.positions
            .push(middle + (Vec3::X * side + Vec3::Z * up) * thin);
    }
    mesh.normals.extend([-Vec3::Y; AROUND + 1]);
    for k in 0..AROUND as u32 {
        let next = (k + 1) % AROUND as u32;
        mesh.triangles.push([base, base + 1 + k, base + 1 + next]);
        mesh.face_of_triangle.push(0);
    }
}

/// A profile of (radius, z) turned about Z, one face, each step of the profile with normals square to it.
fn lathe(profile: &[(f32, f32)], around: usize, color: Color32) -> Mesh {
    let mut mesh = Mesh {
        face_colors: vec![color],
        ..Mesh::default()
    };
    let n = around as u32;
    for step in profile.windows(2) {
        let [(r0, z0), (r1, z1)] = [step[0], step[1]];
        let slope = Vec3::new(z1 - z0, 0.0, r0 - r1).normalize_or_zero();
        if slope == Vec3::ZERO {
            continue;
        }
        let base = mesh.positions.len() as u32;
        for i in 0..around {
            let (sin, cos) = (i as f32 / around as f32 * TAU).sin_cos();
            let normal = Vec3::new(slope.x * cos, slope.x * sin, slope.z);
            for (r, z) in [(r0, z0), (r1, z1)] {
                mesh.positions.push(Vec3::new(r * cos, r * sin, z));
                mesh.normals.push(normal);
            }
        }
        for i in 0..n {
            let (a, b) = (base + 2 * i, base + 2 * ((i + 1) % n));
            // at the axis one of the two has no area
            if r0 > 0.0 {
                mesh.triangles.push([a, b, b + 1]);
            }
            if r1 > 0.0 {
                mesh.triangles.push([a, b + 1, a + 1]);
            }
        }
    }
    mesh.face_of_triangle = vec![0; mesh.triangles.len()];
    mesh
}

/// Three quarters of a turn, for a [`curved_arrow`] that shows a way to turn.
pub const THREE_QUARTERS: f32 = 1.5 * PI;

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color32 = Color32::RED;

    /// Closed, wound outward: the volume it encloses by its triangles, which holes or flipped ones would spoil.
    fn volume(m: &Mesh) -> f32 {
        assert_eq!(m.problems(), Vec::<String>::new());
        (0..m.triangles.len())
            .filter_map(|t| m.corners(t))
            .map(|[a, b, c]| a.dot(b.cross(c)) / 6.0)
            .sum()
    }

    /// Every triangle faces the way its vertex normals do.
    fn outward(m: &Mesh) {
        for (i, t) in m.triangles.iter().enumerate() {
            let [a, b, c] = m.corners(i).expect("sound");
            let flat = (b - a).cross(c - a);
            let normal: Vec3 = t.iter().map(|k| m.normals[*k as usize]).sum();
            assert!(flat.dot(normal) > 0.0, "triangle {i}: {flat} and {normal}");
        }
    }

    #[test]
    fn arrows_are_closed_and_as_long_as_asked() {
        let polygon = AROUND as f32 * 0.5 * (TAU / AROUND as f32).sin();
        let shaft = arrow_shaft(RED);
        outward(&shaft);
        assert!((volume(&shaft) - polygon * 0.25).abs() < 1e-4);
        let head = arrow_head(RED);
        outward(&head);
        assert!((volume(&head) - polygon * 0.25 / 3.0).abs() < 1e-4);
        for length in [5.0, 0.3] {
            let a = arrow(length, 0.2, RED);
            outward(&a);
            assert!(volume(&a) > 0.0);
            let b = a.bounds();
            assert!((b.max.z - length).abs() < 1e-5 && b.min.z.abs() < 1e-5);
            assert_eq!(a.face_count(), 1);
        }
    }

    #[test]
    fn a_curved_arrow_follows_its_circle_either_way() {
        let left = curved_arrow(2.0, 0.2, THREE_QUARTERS, RED);
        outward(&left);
        assert!(volume(&left) > 0.0);
        assert_eq!(left.face_count(), 1);
        // the tip: three quarters of a turn on from +X
        let near = |m: &Mesh, p: Vec3| m.positions.iter().any(|q| q.distance(p) < 1e-4);
        assert!(near(&left, Vec3::new(0.0, -2.0, 0.0)));
        let right = curved_arrow(2.0, 0.2, -THREE_QUARTERS, RED);
        outward(&right);
        assert!(near(&right, Vec3::new(0.0, 2.0, 0.0)));
        for none in [0.0, f32::NAN] {
            assert!(curved_arrow(2.0, 0.2, none, RED).triangles.is_empty());
        }
    }

    #[test]
    fn axes_are_red_green_and_blue() {
        let m = axes(Vec3::new(2.0, 2.0, 1.5), 0.1);
        outward(&m);
        assert_eq!(m.face_colors, AXIS_COLORS);
        for (face, axis) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
            let far = (0..m.triangles.len())
                .filter(|t| m.face(*t) == face as u32)
                .filter_map(|t| m.corners(t))
                .flatten()
                .map(|p| p.dot(axis))
                .fold(0.0, f32::max);
            assert!(
                (far - [2.0, 2.0, 1.5][face]).abs() < 1e-5,
                "axis {face} reaches {far}"
            );
        }
    }

    #[test]
    fn a_grid_has_whole_steps_and_an_end() {
        let g = grid(2.5, 1.0, RED);
        assert_eq!(g.polylines.len(), 10);
        assert_eq!(g.bounds().max, Vec3::new(2.0, 2.0, 0.0));
        assert_eq!(grid(1e9, 1.0, RED).polylines.len(), 2002);
        for (half, step) in [(1.0, 0.0), (1.0, -1.0), (f32::NAN, 1.0), (0.5, 1.0)] {
            assert!(grid(half, step, RED).polylines.is_empty(), "{half} {step}");
        }
    }
}
