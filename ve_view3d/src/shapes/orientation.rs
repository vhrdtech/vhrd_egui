//! The model an orientation shows on when there is no other (V3D-8).

use egui::Color32;
use glam::{Affine3A, Vec3};

use super::{axes, cuboid};
use crate::scene::{LineSet, Mesh, Scene};

/// The body.
const BODY: Color32 = Color32::from_rgb(0xb4, 0xba, 0xc4);
/// The nose and the fin.
const NOSE: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf2);
/// The left side, toward +Y.
const LEFT: Color32 = Color32::from_rgb(0xf0, 0x92, 0x28);
/// The right side, toward -Y.
const RIGHT: Color32 = Color32::from_rgb(0x7a, 0x48, 0xc0);
/// The outline.
const OUTLINE: Color32 = Color32::from_rgb(0x24, 0x28, 0x30);

/// Mesh of the thing itself in [`orientation`]: the body, its two sides, the nose and the fin.
pub const ORIENTATION_BODY: usize = 0;
/// Mesh of the axes in [`orientation`].
pub const ORIENTATION_AXES: usize = 1;

/// A thing that shows at a glance how it is turned: a flat body with a long nose along +X, a fin on top (+Z), its
/// left side (+Y) orange and its right side violet, and axes with X red, Y green and Z blue.
///
/// No turn looks like another one, as it would with a cube. It is about 2 long, X forward and Z up. The scene has the
/// meshes [`ORIENTATION_BODY`] and [`ORIENTATION_AXES`] and one line set, the outline.
pub fn orientation() -> Scene {
    let (back, front, tip) = (-0.8, 0.5, 1.25);
    let (inner, outer, thick) = (0.3, 0.75, 0.11);
    let rest = Affine3A::IDENTITY;
    let slab = |y0: f32, y1: f32, color| {
        cuboid(
            Vec3::new(back, y0, -thick),
            Vec3::new(front, y1, thick),
            color,
        )
    };
    let mut body = slab(-inner, inner, BODY);
    body.append(&slab(inner, outer, LEFT), &rest);
    body.append(&slab(-outer, -inner, RIGHT), &rest);
    let nose = [
        Vec3::new(front, -inner, -thick),
        Vec3::new(front, inner, -thick),
        Vec3::new(front, inner, thick),
        Vec3::new(front, -inner, thick),
    ];
    let point = Vec3::new(tip, 0.0, 0.0);
    body.append(&pyramid(nose, point, NOSE), &rest);
    // a triangle on the back half, leaning backward
    let (half, foot, top) = (0.05, -0.1, 0.75);
    let fin = [
        Vec3::new(foot, 0.0, thick),
        Vec3::new(back, 0.0, thick),
        Vec3::new(back, 0.0, top),
        Vec3::new(back + 0.3, 0.0, top),
    ];
    body.append(&plate(fin, half, NOSE), &rest);

    let side = |y: f32| {
        vec![
            Vec3::new(front, y, thick),
            Vec3::new(back, y, thick),
            Vec3::new(back, y, -thick),
            Vec3::new(front, y, -thick),
            Vec3::new(front, y, thick),
        ]
    };
    let across = |x: f32, z: f32| vec![Vec3::new(x, -outer, z), Vec3::new(x, outer, z)];
    let mut polylines = vec![side(outer), side(-outer)];
    for z in [-thick, thick] {
        polylines.extend([across(back, z), across(front, z)]);
    }
    polylines.extend(nose.map(|corner| vec![corner, point]));
    for y in [-half, half] {
        let around = fin.into_iter().chain([fin[0]]);
        polylines.push(around.map(|p| p + Vec3::Y * y).collect());
    }
    Scene {
        meshes: vec![body, axes(Vec3::new(1.55, 1.15, 1.0), 0.09)],
        lines: vec![LineSet {
            polylines,
            color: OUTLINE,
            width: 1.0,
        }],
    }
}

/// The four sides of a pyramid on `base`, given counterclockwise seen from the tip, shaded flat; the base is open.
fn pyramid(base: [Vec3; 4], tip: Vec3, color: Color32) -> Mesh {
    let sides = (0..4).map(|i| [base[i], base[(i + 1) % 4], tip]);
    flat(sides, color)
}

/// A plate of four corners in the XZ plane, `half` thick to each side.
fn plate(corners: [Vec3; 4], half: f32, color: Color32) -> Mesh {
    let left = corners.map(|p| p + Vec3::Y * half);
    let right = corners.map(|p| p - Vec3::Y * half);
    let mut triangles = Vec::new();
    // which way round the corners go decides which side is out
    for i in 0..4 {
        let j = (i + 1) % 4;
        triangles.extend([[left[i], left[j], right[j]], [left[i], right[j], right[i]]]);
    }
    for i in 1..3 {
        triangles.push([left[0], left[i + 1], left[i]]);
        triangles.push([right[0], right[i], right[i + 1]]);
    }
    let middle = corners.iter().sum::<Vec3>() / 4.0;
    let outward = triangles.into_iter().map(|[a, b, c]| {
        let out = (b - a).cross(c - a).dot(a + b + c - middle * 3.0) >= 0.0;
        if out { [a, b, c] } else { [a, c, b] }
    });
    flat(outward, color)
}

/// Triangles with a normal each, one face.
fn flat(triangles: impl IntoIterator<Item = [Vec3; 3]>, color: Color32) -> Mesh {
    let mut mesh = Mesh {
        face_colors: vec![color],
        ..Mesh::default()
    };
    for corners in triangles {
        let [a, b, c] = corners;
        let base = mesh.positions.len() as u32;
        mesh.positions.extend(corners);
        mesh.normals
            .extend([(b - a).cross(c - a).normalize_or(Vec3::Z); 3]);
        mesh.triangles.push([base, base + 1, base + 2]);
        mesh.face_of_triangle.push(0);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_sound_and_each_way_is_its_own() {
        let scene = orientation();
        let body = &scene.meshes[ORIENTATION_BODY];
        for m in &scene.meshes {
            assert_eq!(m.problems(), Vec::<String>::new());
            assert_eq!(m.normals.len(), m.positions.len());
        }
        assert!(scene.triangle_count() < 500, "small enough for an icon");
        // left is one colour, right another, by their middles
        let mean = |color: Color32| {
            let of = |t: &usize| body.color(body.face(*t)) == color;
            let points: Vec<_> = (0..body.triangles.len())
                .filter(of)
                .filter_map(|t| body.corners(t))
                .flatten()
                .collect();
            points.iter().sum::<Vec3>() / points.len() as f32
        };
        assert!(mean(LEFT).y > 0.4 && mean(RIGHT).y < -0.4);
        let b = body.bounds();
        assert!(b.max.z > 2.0 * -b.min.z, "the fin is on top: {b:?}");
        assert!(b.max.x > -b.min.x, "the nose is long: {b:?}");
    }

    #[test]
    fn its_triangles_face_outward() {
        let scene = orientation();
        let body = &scene.meshes[ORIENTATION_BODY];
        for (i, t) in body.triangles.iter().enumerate() {
            let [a, b, c] = body.corners(i).expect("sound");
            let flat = (b - a).cross(c - a);
            assert!(flat.dot(body.normals[t[0] as usize]) > 0.0, "triangle {i}");
        }
        let tip = Vec3::new(1.25, 0.0, 0.0);
        let nose = body.positions.iter().zip(&body.normals);
        for (_, n) in nose.filter(|(p, _)| **p == tip) {
            assert!(n.x > 0.0, "a side of the nose looks backward: {n}");
        }
    }
}
