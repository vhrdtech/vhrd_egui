//! Picking on the CPU: a ray against the triangles, a bounding volume hierarchy for big meshes, edges within a few
//! pixels of the pointer (V3D-1).
//!
//! Deterministic and testable without a GPU. A mesh up to [`Picker::BVH_THRESHOLD`] triangles is tested triangle by
//! triangle (the median model has 600); a bigger one gets a BVH (the largest seen has 176,000).
//! A ray is taken into the frame of a moved part, so a mesh is indexed once wherever its parts are (V3D-6).

use egui::Pos2;
use glam::{Affine3A, Vec3};

use crate::camera::{Projector, Ray};
use crate::part::Part;
use crate::scene::{Bounds, LineSet, Scene};

/// A hit on a mesh's surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FacePick {
    /// The part, an index into the parts picked from; `None` for a scene at rest.
    pub part: Option<usize>,
    /// The mesh, an index into [`Scene::meshes`].
    pub mesh: usize,
    /// The face id of the triangle hit ([`crate::Mesh::face_of_triangle`]).
    pub face: u32,
    /// The triangle hit.
    pub triangle: usize,
    /// The triangle's unit normal, turned toward the viewer.
    pub normal: Vec3,
    /// The point hit.
    pub point: Vec3,
    /// Distance along the ray.
    pub t: f32,
}

/// An edge near the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgePick {
    /// The part, an index into the parts picked from; `None` for a scene at rest.
    pub part: Option<usize>,
    /// The line set, an index into [`Scene::lines`].
    pub set: usize,
    /// The edge, an index into the set's polylines.
    pub edge: usize,
    /// The point on the edge closest to the pointer's ray.
    pub point: Vec3,
    /// How far from the pointer it is on the screen, in points.
    pub distance: f32,
}

/// What is under the pointer: a face, an edge, or both (an edge wins the point: it is what the person aimed at).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    /// The surface hit, if any.
    pub face: Option<FacePick>,
    /// The edge within the tolerance, if any (not one hidden behind a face).
    pub edge: Option<EdgePick>,
    /// The picked point: on the edge when there is one, else on the face.
    pub point: Vec3,
}

/// Which thing a pick refers to, for hover and selection: a face of a mesh or an edge of a line set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Item {
    /// Mesh index and face id.
    Face { mesh: usize, face: u32 },
    /// Line set index and edge index.
    Edge { set: usize, edge: usize },
}

impl Pick {
    /// The part the person aimed at, as [`Pick::item`] says; `None` for a scene at rest.
    pub fn part(&self) -> Option<usize> {
        match self.edge {
            Some(e) => e.part,
            None => self.face.and_then(|f| f.part),
        }
    }

    /// The item the person aimed at: the edge when there is one, else the face.
    pub fn item(&self) -> Option<Item> {
        if let Some(e) = self.edge {
            Some(Item::Edge {
                set: e.set,
                edge: e.edge,
            })
        } else {
            self.face.map(|f| Item::Face {
                mesh: f.mesh,
                face: f.face,
            })
        }
    }
}

/// A ray against a triangle, two-sided (Möller–Trumbore): the distance along the ray, `None` for a miss.
pub fn ray_triangle(ray: &Ray, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let e1 = b - a;
    let e2 = c - a;
    let p = ray.dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = ray.origin - a;
    let u = s.dot(p) * inv;
    if !(-1e-6..=1.0 + 1e-6).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = ray.dir.dot(q) * inv;
    if v < -1e-6 || u + v > 1.0 + 1e-6 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t >= 0.0).then_some(t)
}

/// The slab test: the ray's entry distance into the box, `None` for a miss or a box beyond `max_t`.
fn ray_box(origin: Vec3, inv_dir: Vec3, b: &Bounds, max_t: f32) -> Option<f32> {
    let t0 = (b.min - origin) * inv_dir;
    let t1 = (b.max - origin) * inv_dir;
    let near = t0.min(t1).max_element().max(0.0);
    let far = t0.max(t1).min_element().min(max_t);
    (near <= far).then_some(near)
}

/// A node of the hierarchy: a box with two children or a range of triangles.
#[derive(Clone, Debug)]
struct Node {
    bounds: Bounds,
    /// Leaf: first index into `order`; inner: the index of the second child (the first follows the node).
    start: u32,
    /// Leaf: the number of triangles; 0 marks an inner node.
    count: u32,
}

/// A bounding volume hierarchy over one mesh's triangles: median splits on the longest axis, four triangles a leaf.
#[derive(Clone, Debug, Default)]
pub struct Bvh {
    nodes: Vec<Node>,
    /// Triangle indices, leaves pointing at runs of them.
    order: Vec<u32>,
}

impl Bvh {
    const LEAF: usize = 4;

    /// Build over the given triangle corners (a triangle with an index out of range is left out).
    fn build(tris: &[Option<[Vec3; 3]>]) -> Self {
        let mut order: Vec<u32> = (0..tris.len() as u32)
            .filter(|&i| tris[i as usize].is_some())
            .collect();
        let centroid = |i: u32| {
            let [a, b, c] = tris[i as usize].unwrap_or_default();
            (a + b + c) / 3.0
        };
        let mut nodes = Vec::with_capacity(order.len() / 2 + 1);
        if !order.is_empty() {
            Self::split(tris, &centroid, &mut order, 0, &mut nodes);
        }
        Self { nodes, order }
    }

    fn split(
        tris: &[Option<[Vec3; 3]>],
        centroid: &impl Fn(u32) -> Vec3,
        order: &mut [u32],
        offset: usize,
        nodes: &mut Vec<Node>,
    ) {
        let mut bounds = Bounds::EMPTY;
        for &i in order.iter() {
            if let Some(c) = tris[i as usize] {
                c.iter().for_each(|p| bounds.add(*p));
            }
        }
        let me = nodes.len();
        nodes.push(Node {
            bounds,
            start: offset as u32,
            count: order.len() as u32,
        });
        if order.len() <= Self::LEAF {
            return;
        }
        let c = Bounds::from_points(order.iter().map(|&i| centroid(i)));
        let axis = (c.max - c.min).max_position();
        let mid = order.len() / 2;
        order.select_nth_unstable_by(mid, |&a, &b| {
            centroid(a)[axis].total_cmp(&centroid(b)[axis])
        });
        let (left, right) = order.split_at_mut(mid);
        Self::split(tris, centroid, left, offset, nodes);
        let second = nodes.len() as u32;
        Self::split(tris, centroid, right, offset + mid, nodes);
        nodes[me].start = second;
        nodes[me].count = 0;
    }

    /// The nearest hit as `(triangle, t)`.
    fn hit(&self, tris: &[Option<[Vec3; 3]>], ray: &Ray) -> Option<(usize, f32)> {
        let inv = ray.dir.recip();
        let mut best: Option<(usize, f32)> = None;
        let mut stack = Vec::with_capacity(64);
        if !self.nodes.is_empty() {
            stack.push(0usize);
        }
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            let max_t = best.map_or(f32::INFINITY, |b| b.1);
            if ray_box(ray.origin, inv, &node.bounds, max_t).is_none() {
                continue;
            }
            if node.count > 0 {
                let run = &self.order[node.start as usize..(node.start + node.count) as usize];
                for &i in run {
                    if let Some(t) = tris[i as usize].and_then(|c| ray_triangle(ray, c))
                        && best.is_none_or(|b| t < b.1)
                    {
                        best = Some((i as usize, t));
                    }
                }
            } else {
                // Visit the nearer child first so the farther one is mostly culled by `max_t`.
                let (a, b) = (n + 1, node.start as usize);
                let ta = ray_box(ray.origin, inv, &self.nodes[a].bounds, max_t);
                let tb = ray_box(ray.origin, inv, &self.nodes[b].bounds, max_t);
                match (ta, tb) {
                    (Some(x), Some(y)) if x <= y => stack.extend([b, a]),
                    (Some(_), Some(_)) => stack.extend([a, b]),
                    (Some(_), None) => stack.push(a),
                    (None, Some(_)) => stack.push(b),
                    (None, None) => {}
                }
            }
        }
        best
    }
}

/// The picking index of one mesh: its triangles' corners, and a BVH when it is big.
#[derive(Clone, Debug)]
struct MeshIndex {
    tris: Vec<Option<[Vec3; 3]>>,
    bvh: Option<Bvh>,
    /// The box around it, a little wider so that a hit on a side of it counts.
    around: Bounds,
}

impl MeshIndex {
    /// The nearest hit as `(triangle, t)`.
    fn hit(&self, ray: &Ray) -> Option<(usize, f32)> {
        match &self.bvh {
            Some(bvh) => bvh.hit(&self.tris, ray),
            None => self
                .tris
                .iter()
                .enumerate()
                .filter_map(|(i, c)| Some((i, ray_triangle(ray, (*c)?)?)))
                .min_by(|a, b| a.1.total_cmp(&b.1)),
        }
    }

    /// The same for the mesh placed by `at`: the ray goes into the mesh's own frame, the distance comes back.
    fn hit_at(&self, at: &Affine3A, ray: &Ray) -> Option<(usize, f32)> {
        let inverse = at.inverse();
        let way = inverse.transform_vector3(ray.dir);
        let stretch = way.length();
        if !(stretch.is_finite() && stretch > 0.0) {
            return None;
        }
        let own = Ray {
            origin: inverse.transform_point3(ray.origin),
            dir: way / stretch,
        };
        ray_box(own.origin, own.dir.recip(), &self.around, f32::INFINITY)?;
        let (triangle, t) = self.hit(&own)?;
        Some((triangle, t / stretch))
    }
}

/// A hit before it is a pick.
#[derive(Clone, Copy)]
struct Hit {
    part: Option<usize>,
    mesh: usize,
    triangle: usize,
    t: f32,
    at: Affine3A,
}

/// Picks faces, edges and points in a [`Scene`]. Build it once per scene; it borrows nothing.
#[derive(Clone, Debug, Default)]
pub struct Picker {
    meshes: Vec<MeshIndex>,
}

impl Picker {
    /// Meshes with more triangles than this get a BVH.
    pub const BVH_THRESHOLD: usize = 10_000;

    /// Index a scene.
    pub fn new(scene: &Scene) -> Self {
        Self::with_threshold(scene, Self::BVH_THRESHOLD)
    }

    /// Index a scene, building a BVH for meshes above `threshold` triangles (tests use 0 to compare both ways).
    pub fn with_threshold(scene: &Scene, threshold: usize) -> Self {
        let meshes = scene
            .meshes
            .iter()
            .map(|m| {
                let tris: Vec<_> = (0..m.triangles.len()).map(|i| m.corners(i)).collect();
                let bvh = (tris.len() > threshold).then(|| Bvh::build(&tris));
                let mut around = m.bounds();
                let room = Vec3::splat(around.radius() * 1e-4);
                around.min -= room;
                around.max += room;
                MeshIndex { tris, bvh, around }
            })
            .collect();
        Self { meshes }
    }

    /// Whether mesh `i` has a BVH.
    pub fn has_bvh(&self, mesh: usize) -> bool {
        self.meshes.get(mesh).is_some_and(|m| m.bvh.is_some())
    }

    /// The nearest surface hit along a ray.
    pub fn ray(&self, scene: &Scene, ray: &Ray) -> Option<FacePick> {
        let hits = self.meshes.iter().enumerate().filter_map(|(mesh, index)| {
            let (triangle, t) = index.hit(ray)?;
            Some(Hit {
                part: None,
                mesh,
                triangle,
                t,
                at: Affine3A::IDENTITY,
            })
        });
        self.nearest(scene, ray, hits)
    }

    /// The nearest surface hit along a ray on `parts`, where they are now. Guides and parts without a place do not
    /// count.
    pub fn ray_parts(&self, scene: &Scene, parts: &[Part], ray: &Ray) -> Option<FacePick> {
        let hits = parts.iter().enumerate().filter_map(|(i, part)| {
            let mesh = part.mesh.filter(|_| !part.guide)?;
            let at = part.placement()?;
            let (triangle, t) = self.meshes.get(mesh)?.hit_at(&at, ray)?;
            Some(Hit {
                part: Some(i),
                mesh,
                triangle,
                t,
                at,
            })
        });
        self.nearest(scene, ray, hits)
    }

    fn nearest(
        &self,
        scene: &Scene,
        ray: &Ray,
        hits: impl Iterator<Item = Hit>,
    ) -> Option<FacePick> {
        let hit = hits.min_by(|a, b| a.t.total_cmp(&b.t))?;
        let corners = self.meshes[hit.mesh].tris[hit.triangle]?;
        let [a, b, c] = corners.map(|p| hit.at.transform_point3(p));
        let mut normal = (b - a).cross(c - a).normalize_or(-ray.dir);
        if normal.dot(ray.dir) > 0.0 {
            normal = -normal;
        }
        let mesh = scene.meshes.get(hit.mesh);
        Some(FacePick {
            part: hit.part,
            mesh: hit.mesh,
            face: mesh.map_or(0, |m| m.face(hit.triangle)),
            triangle: hit.triangle,
            normal,
            point: ray.at(hit.t),
            t: hit.t,
        })
    }

    /// What is under a screen point: the surface along its ray, and the edge closest to it within `tolerance`
    /// points that no face hides.
    pub fn pick(
        &self,
        scene: &Scene,
        projector: &Projector,
        pos: Pos2,
        tolerance: f32,
    ) -> Option<Pick> {
        self.pick_through(scene, projector, pos, tolerance, false)
    }

    /// [`Picker::pick`], and with `see_through` (the view in X-ray) an edge behind a face picks too, the nearest
    /// to the pointer first, as the hidden edges are drawn then.
    pub fn pick_through(
        &self,
        scene: &Scene,
        projector: &Projector,
        pos: Pos2,
        tolerance: f32,
        see_through: bool,
    ) -> Option<Pick> {
        let face = self.ray(scene, &projector.ray(pos));
        let sets = scene.lines.iter().enumerate().map(|(set, lines)| Placed {
            part: None,
            set,
            lines,
            at: Affine3A::IDENTITY,
        });
        let aim = Aim::new(projector, pos, tolerance);
        aim.pick(face, sets, see_through)
    }

    /// [`Picker::pick_through`] on `parts`, where they are now. Guides and parts without a place do not count.
    pub fn pick_parts(
        &self,
        scene: &Scene,
        parts: &[Part],
        projector: &Projector,
        pos: Pos2,
        tolerance: f32,
        see_through: bool,
    ) -> Option<Pick> {
        let face = self.ray_parts(scene, parts, &projector.ray(pos));
        let sets = parts.iter().enumerate().filter_map(|(i, part)| {
            let set = part.lines.filter(|_| !part.guide)?;
            Some(Placed {
                part: Some(i),
                set,
                lines: scene.lines.get(set)?,
                at: part.placement()?,
            })
        });
        let aim = Aim::new(projector, pos, tolerance);
        aim.pick(face, sets, see_through)
    }
}

/// A line set where it is.
struct Placed<'a> {
    part: Option<usize>,
    set: usize,
    lines: &'a LineSet,
    at: Affine3A,
}

/// The pointer over a view.
struct Aim<'a> {
    projector: &'a Projector,
    pos: Pos2,
    tolerance: f32,
    ray: Ray,
}

impl<'a> Aim<'a> {
    fn new(projector: &'a Projector, pos: Pos2, tolerance: f32) -> Self {
        Self {
            projector,
            pos,
            tolerance,
            ray: projector.ray(pos),
        }
    }

    /// `face` and the edge of `sets` nearest to the pointer; one behind the face only with `see_through`.
    fn pick<'s>(
        &self,
        face: Option<FacePick>,
        sets: impl Iterator<Item = Placed<'s>>,
        see_through: bool,
    ) -> Option<Pick> {
        let mut nearest: Option<(EdgePick, f32)> = None;
        for placed in sets {
            for (edge, a, b) in placed.lines.segments() {
                let ends = [a, b].map(|p| placed.at.transform_point3(p));
                let Some((point, distance, depth)) = self.near(ends) else {
                    continue;
                };
                let hidden = |f: &FacePick| depth > f.t + self.slack(point);
                if !see_through && face.as_ref().is_some_and(hidden) {
                    continue;
                }
                let better = nearest.as_ref().is_none_or(|(e, d)| {
                    distance < e.distance - 1e-3 || (distance <= e.distance + 1e-3 && depth < *d)
                });
                if better {
                    let pick = EdgePick {
                        part: placed.part,
                        set: placed.set,
                        edge,
                        point,
                        distance,
                    };
                    nearest = Some((pick, depth));
                }
            }
        }
        let edge = nearest.map(|e| e.0);
        let point = edge.map(|e| e.point).or(face.map(|f| f.point))?;
        Some(Pick { face, edge, point })
    }

    /// The point of a segment nearest to the pointer, how far from it on the screen and how deep; `None` past the
    /// tolerance or behind the eye.
    fn near(&self, [a, b]: [Vec3; 2]) -> Option<(Vec3, f32, f32)> {
        let p = closest_on_segment(&self.ray, a, b);
        let (s, _) = self.projector.project(p)?;
        if self.projector.view_depth(p) <= 0.0 && !self.projector.orthographic {
            return None;
        }
        let distance = (s - self.pos).length();
        let depth = (p - self.ray.origin).dot(self.ray.dir);
        (distance <= self.tolerance).then_some((p, distance, depth))
    }

    /// How far an edge at `p` may lie behind the surface and still count as on it: a couple of the tolerance's world
    /// size there, so edges on a face's border always pick.
    fn slack(&self, p: Vec3) -> f32 {
        let a = self.projector.project(p).map(|s| s.0);
        let aside = p + projector_right(self.projector) * 1e-3;
        let b = self.projector.project(aside).map(|s| s.0);
        match (a, b) {
            (Some(a), Some(b)) => 2.0 * self.tolerance * 1e-3 / (b - a).length().max(1e-9),
            _ => 0.0,
        }
    }
}

/// Screen right in the world for a projector (from its inverse at the centre).
fn projector_right(p: &Projector) -> Vec3 {
    let c = p.rect.center();
    let a = p.ray(c).origin;
    let b = p.ray(c + egui::vec2(1.0, 0.0)).origin;
    (b - a).normalize_or(Vec3::X)
}

/// The point of segment `a`–`b` closest to the ray's line.
pub fn closest_on_segment(ray: &Ray, a: Vec3, b: Vec3) -> Vec3 {
    let u = b - a;
    let w = a - ray.origin;
    let (uu, ud) = (u.dot(u), u.dot(ray.dir));
    let (uw, dw) = (u.dot(w), ray.dir.dot(w));
    let denom = uu - ud * ud;
    let s = if uu < 1e-18 {
        0.0
    } else if denom.abs() < 1e-12 {
        // Parallel to the ray: any point does; take the nearer end.
        0.0
    } else {
        ((ud * dw - uw) / denom).clamp(0.0, 1.0)
    };
    a + u * s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Camera, Projection, ViewPreset};
    use crate::scene::Mesh;
    use crate::shapes;
    use egui::{Color32, Rect, pos2, vec2};

    fn front(projection: Projection, scene: &Scene) -> Projector {
        let mut cam = Camera {
            projection,
            ..Default::default()
        };
        cam.view(ViewPreset::Front, &scene.bounds(), 1.0);
        cam.projector(
            Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0)),
            &scene.bounds(),
        )
    }

    fn cube_scene() -> Scene {
        Scene {
            meshes: vec![shapes::cuboid(
                Vec3::splat(-1.0),
                Vec3::splat(1.0),
                shapes::PALETTE[0],
            )],
            lines: vec![shapes::cuboid_edges(Vec3::splat(-1.0), Vec3::splat(1.0))],
        }
    }

    #[test]
    fn the_front_face_is_hit_at_the_centre() {
        let scene = cube_scene();
        for projection in [Projection::Perspective, Projection::Orthographic] {
            let pr = front(projection, &scene);
            let p = Picker::new(&scene)
                .pick(&scene, &pr, pos2(100.0, 100.0), 4.0)
                .expect("hit");
            let f = p.face.expect("a face");
            assert!(p.edge.is_none());
            assert_eq!(f.mesh, 0);
            // cuboid faces: -X, +X, -Y, +Y, -Z, +Z
            assert_eq!(f.face, 2, "{projection:?}");
            assert!((f.point - Vec3::new(0.0, -1.0, 0.0)).length() < 1e-3);
            assert!((f.normal - -Vec3::Y).length() < 1e-4);
            assert_eq!(p.item(), Some(Item::Face { mesh: 0, face: 2 }));
        }
    }

    #[test]
    fn nothing_beside_the_model() {
        let scene = cube_scene();
        let pr = front(Projection::Perspective, &scene);
        assert_eq!(
            Picker::new(&scene).pick(&scene, &pr, pos2(2.0, 2.0), 4.0),
            None
        );
    }

    #[test]
    fn a_visible_edge_wins_and_a_hidden_one_does_not() {
        let scene = cube_scene();
        for projection in [Projection::Perspective, Projection::Orthographic] {
            let pr = front(projection, &scene);
            let picker = Picker::new(&scene);
            // The front face's bottom edge, from (-1,-1,-1) to (1,-1,-1).
            let edge_mid = pr.project(Vec3::new(0.3, -1.0, -1.0)).unwrap().0;
            let p = picker
                .pick(&scene, &pr, edge_mid + vec2(0.0, -2.0), 4.0)
                .expect("hit");
            let e = p.edge.expect("the edge");
            assert!(
                (e.point.y + 1.0).abs() < 1e-3 && (e.point.z + 1.0).abs() < 1e-3,
                "{e:?}"
            );
            assert!(e.distance <= 2.5);
            assert_eq!(p.point, e.point);
            // The back face's top edge sits behind the front face in perspective (its screen spot is inside the
            // front face); it must not pick through the cube.
            if projection == Projection::Perspective {
                let back = pr.project(Vec3::new(0.3, 1.0, 1.0)).unwrap().0;
                let p = picker.pick(&scene, &pr, back, 1.0).expect("the front face");
                assert!(p.edge.is_none(), "{:?}", p.edge);
                assert_eq!(p.face.unwrap().face, 2);
                // In X-ray it is drawn, so it picks; the face is still the one in front.
                let p = picker
                    .pick_through(&scene, &pr, back, 1.0, true)
                    .expect("the back edge");
                let e = p.edge.expect("the hidden edge");
                assert!(
                    (e.point.y - 1.0).abs() < 1e-3 && (e.point.z - 1.0).abs() < 1e-3,
                    "{e:?}"
                );
                assert_eq!(p.face.unwrap().face, 2);
            }
        }
    }

    #[test]
    fn bvh_agrees_with_the_brute_force() {
        let mesh = shapes::uv_sphere(Vec3::new(0.5, -0.2, 0.1), 1.3, 96, 64, Color32::WHITE);
        assert!(mesh.triangles.len() > Picker::BVH_THRESHOLD);
        let scene = Scene {
            meshes: vec![
                mesh,
                shapes::cuboid(
                    Vec3::new(-3.0, -1.0, -1.0),
                    Vec3::new(-2.0, 1.0, 1.0),
                    Color32::RED,
                ),
            ],
            lines: vec![],
        };
        let auto = Picker::new(&scene);
        assert!(auto.has_bvh(0) && !auto.has_bvh(1));
        let all = Picker::with_threshold(&scene, 0);
        let none = Picker::with_threshold(&scene, usize::MAX);
        let mut seed = 12345u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        };
        let mut hits = 0;
        for _ in 0..2000 {
            let origin = Vec3::new(rnd(), rnd(), rnd()).normalize() * 8.0;
            let aim = Vec3::new(rnd(), rnd(), rnd()) * 2.0;
            let ray = Ray {
                origin,
                dir: (aim - origin).normalize(),
            };
            let (a, b) = (all.ray(&scene, &ray), none.ray(&scene, &ray));
            assert_eq!(a.is_some(), b.is_some());
            if let (Some(a), Some(b)) = (a, b) {
                hits += 1;
                assert!((a.t - b.t).abs() < 1e-4, "{a:?} {b:?}");
                assert_eq!(a.mesh, b.mesh);
            }
        }
        assert!(hits > 500, "{hits} hits");
    }

    #[test]
    fn broken_triangles_are_skipped() {
        let mut m = Mesh::single_face(
            vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            vec![],
            vec![[0, 1, 9]],
            Color32::RED,
        );
        m.triangles.push([0, 1, 2]);
        m.face_of_triangle.push(0);
        let scene = Scene {
            meshes: vec![m],
            lines: vec![LineSet::default()],
        };
        let ray = Ray {
            origin: Vec3::new(0.2, 0.2, 5.0),
            dir: -Vec3::Z,
        };
        for t in [0, usize::MAX] {
            let hit = Picker::with_threshold(&scene, t)
                .ray(&scene, &ray)
                .expect("the sound one");
            assert_eq!(hit.triangle, 1);
        }
    }

    #[test]
    fn closest_point_on_a_segment() {
        let ray = Ray {
            origin: Vec3::new(0.5, 0.0, 5.0),
            dir: -Vec3::Z,
        };
        let p = closest_on_segment(&ray, Vec3::new(0.0, 1.0, 0.0), Vec3::new(2.0, 1.0, 0.0));
        assert!((p - Vec3::new(0.5, 1.0, 0.0)).length() < 1e-5);
        let p = closest_on_segment(&ray, Vec3::new(3.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.0));
        assert_eq!(p, Vec3::new(3.0, 0.0, 0.0));
    }

    /// A part picks as its mesh does where the part put it, whatever turns and stretches it: checked against a mesh
    /// whose corners were moved by hand, with and without a BVH.
    #[test]
    fn a_moved_part_picks_like_a_moved_mesh() {
        let mesh = shapes::uv_sphere(Vec3::new(0.3, 0.0, 0.0), 1.0, 24, 12, Color32::WHITE);
        let part = Part::mesh(0)
            .at(Vec3::new(2.0, -1.0, 0.5))
            .turned(glam::Quat::from_euler(glam::EulerRot::XYZ, 0.4, 1.1, -0.7))
            .scaled(Vec3::new(0.5, 2.0, 1.2));
        let at = part.placement().expect("a place");
        let mut moved = mesh.clone();
        for p in &mut moved.positions {
            *p = at.transform_point3(*p);
        }
        let of = |m: Mesh| Scene {
            meshes: vec![m],
            lines: vec![],
        };
        let (scene, by_hand) = (of(mesh), of(moved));
        let expected = Picker::new(&by_hand);
        let mut hits = 0;
        for threshold in [0, usize::MAX] {
            let picker = Picker::with_threshold(&scene, threshold);
            for i in 0..400 {
                let angle = i as f32 * 0.7;
                let origin = Vec3::new(angle.cos() * 9.0, angle.sin() * 9.0, (i % 13) as f32 - 6.0);
                let aim =
                    part.position + Vec3::new((i % 5) as f32 - 2.0, (i % 7) as f32 - 3.0, 0.0);
                let ray = Ray {
                    origin,
                    dir: (aim - origin).normalize(),
                };
                let a = picker.ray_parts(&scene, &[Part::lines(3), part], &ray);
                let b = expected.ray(&by_hand, &ray);
                assert_eq!(a.is_some(), b.is_some(), "ray {i}");
                if let (Some(a), Some(b)) = (a, b) {
                    hits += 1;
                    assert_eq!(a.part, Some(1));
                    assert!((a.t - b.t).abs() < 1e-3, "{a:?} {b:?}");
                    assert!(a.point.distance(b.point) < 1e-3);
                    assert!(a.normal.dot(b.normal) > 0.999, "{a:?} {b:?}");
                }
            }
        }
        assert!(hits > 100, "{hits} hits");
    }

    #[test]
    fn the_nearest_part_wins_and_guides_and_lost_ones_do_not_count() {
        let scene = cube_scene();
        let pr = front(Projection::Perspective, &scene);
        let picker = Picker::new(&scene);
        let small = Part::mesh(0).with_lines(0).scaled(Vec3::splat(0.3));
        let parts = [
            small,
            small.at(Vec3::new(0.0, -0.6, 0.0)),
            small.at(Vec3::new(0.0, -0.9, 0.0)).as_guide(),
            small.at(Vec3::new(0.0, f32::NAN, 0.0)),
            small.at(Vec3::new(0.0, -0.8, 0.0)).see_through(0.0),
        ];
        let at = |pos| picker.pick_parts(&scene, &parts, &pr, pos, 4.0, false);
        let p = at(pos2(100.0, 100.0)).expect("a part");
        assert_eq!(p.part(), Some(1));
        assert!((p.point.y - -0.9).abs() < 1e-3, "{:?}", p.point);
        // its edge, where the part has it
        let edge = pr.project(Vec3::new(0.1, -0.9, -0.3)).expect("in front").0;
        let p = at(edge).expect("the edge");
        assert_eq!(p.edge.expect("an edge").part, Some(1));
        assert_eq!(p.part(), Some(1));
        assert_eq!(at(pos2(4.0, 4.0)), None);
    }
}
