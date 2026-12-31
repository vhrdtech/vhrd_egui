//! Parts: the meshes and line sets of a [`Scene`] shown at places of their own, any number of times (V3D-6).
//!
//! A mesh is uploaded once; what a part adds is a few bytes, so moving one costs no triangle.

use egui::Color32;
use glam::{Affine3A, Quat, Vec3};

use crate::scene::Scene;

/// A colour mixed over a part's own colours; the shading stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    /// The colour, its alpha ignored.
    pub color: Color32,
    /// How much of it: 0 leaves the part's own colours, 1 replaces them.
    pub amount: f32,
}

/// One mesh of a scene, one of its line sets, or both, at a place.
///
/// A point `p` of the mesh shows at `position + turn * (scale * p)`. A part whose numbers give no place (a value that
/// is not finite, a turn of length 0, a scale of 0) is neither drawn nor picked, and so is one of opacity 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// The mesh, an index into [`Scene::meshes`]; one that is not there draws nothing.
    pub mesh: Option<usize>,
    /// The edges, an index into [`Scene::lines`]; they keep their width on the screen at every scale.
    pub lines: Option<usize>,
    /// Where the mesh's origin is.
    pub position: Vec3,
    /// How it is turned; the length is taken as 1.
    pub turn: Quat,
    /// The scale along the mesh's own axes.
    pub scale: Vec3,
    /// A colour over its own.
    pub tint: Option<Tint>,
    /// 1 is solid. Below, the part draws after the solid ones and shows its nearest surface only, never its inside.
    pub opacity: f32,
    /// Something to look at things by, such as a grid: not picked, and [`crate::View3d::fit`] leaves it out.
    pub guide: bool,
}

impl Default for Part {
    fn default() -> Self {
        Self {
            mesh: None,
            lines: None,
            position: Vec3::ZERO,
            turn: Quat::IDENTITY,
            scale: Vec3::ONE,
            tint: None,
            opacity: 1.0,
            guide: false,
        }
    }
}

impl Part {
    /// Mesh `mesh` at rest, as the scene has it.
    pub fn mesh(mesh: usize) -> Self {
        Self {
            mesh: Some(mesh),
            ..Self::default()
        }
    }

    /// Line set `lines` at rest, without a mesh.
    pub fn lines(lines: usize) -> Self {
        Self {
            lines: Some(lines),
            ..Self::default()
        }
    }

    /// Every mesh and line set of `scene` at rest, a part each: what a view without parts shows.
    pub fn at_rest(scene: &Scene) -> Vec<Self> {
        (0..scene.meshes.len())
            .map(Self::mesh)
            .chain((0..scene.lines.len()).map(Self::lines))
            .collect()
    }

    /// An arrow from `from` to `to` that changes its length without an upload: the shaft and the head of width
    /// `width`, on the meshes [`crate::shapes::arrow_shaft`] and [`crate::shapes::arrow_head`] made.
    ///
    /// An arrow shorter than its head is all head; one of no length draws nothing.
    pub fn arrow(shaft: usize, head: usize, from: Vec3, to: Vec3, width: f32) -> [Self; 2] {
        let way = to - from;
        let length = way.length();
        let dir = way.normalize_or_zero();
        let turn = Quat::from_rotation_arc(Vec3::Z, if dir == Vec3::ZERO { Vec3::Z } else { dir });
        let (head_length, head_width) = crate::shapes::head_size(length, width);
        [
            Self::mesh(shaft).at(from).turned(turn).scaled(Vec3::new(
                width,
                width,
                length - head_length,
            )),
            Self::mesh(head)
                .at(to - dir * head_length)
                .turned(turn)
                .scaled(Vec3::new(head_width, head_width, head_length)),
        ]
    }

    /// The same part with the edges of line set `lines`.
    pub fn with_lines(mut self, lines: usize) -> Self {
        self.lines = Some(lines);
        self
    }

    /// The same part at `position`.
    pub fn at(mut self, position: Vec3) -> Self {
        self.position = position;
        self
    }

    /// The same part turned by `turn` about its mesh's origin.
    pub fn turned(mut self, turn: Quat) -> Self {
        self.turn = turn;
        self
    }

    /// The same part turned by `turn` so that `pivot`, a point of the mesh, stays where it was at rest.
    pub fn turned_about(mut self, turn: Quat, pivot: Vec3) -> Self {
        self.turn = turn;
        self.position = pivot - unit(turn).unwrap_or_default() * (self.scale * pivot);
        self
    }

    /// The same part scaled along its mesh's axes.
    pub fn scaled(mut self, scale: Vec3) -> Self {
        self.scale = scale;
        self
    }

    /// The same part with `color` mixed over its own by `amount` (0 to 1).
    pub fn tinted(mut self, color: Color32, amount: f32) -> Self {
        self.tint = Some(Tint { color, amount });
        self
    }

    /// The same part at an opacity of 0 to 1.
    pub fn see_through(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// The same part as a guide: not picked, left out by a fit.
    pub fn as_guide(mut self) -> Self {
        self.guide = true;
        self
    }

    /// Mesh to world; `None` when the part has no place and so is not shown.
    pub fn placement(&self) -> Option<Affine3A> {
        let turn = unit(self.turn)?;
        let at = Affine3A::from_scale_rotation_translation(self.scale, turn, self.position);
        let volume = at.matrix3.determinant();
        (at.is_finite() && volume.is_finite() && volume != 0.0 && self.opacity > 0.0).then_some(at)
    }
}

/// `turn` at length 1; `None` for one that turns nothing, such as the zeros of a sensor that has not started.
fn unit(turn: Quat) -> Option<Quat> {
    let length = turn.length();
    (length.is_finite() && length > 0.0).then(|| turn / length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_that_give_no_place_show_nothing() {
        let part = Part::mesh(0);
        assert_eq!(part.placement(), Some(Affine3A::IDENTITY));
        for lost in [
            part.at(Vec3::new(f32::NAN, 0.0, 0.0)),
            part.turned(Quat::from_xyzw(0.0, 0.0, 0.0, 0.0)),
            part.turned(Quat::from_xyzw(f32::NAN, 0.0, 0.0, 1.0)),
            part.scaled(Vec3::new(1.0, 1.0, 0.0)),
            part.scaled(Vec3::splat(f32::INFINITY)),
            part.see_through(0.0),
            part.see_through(f32::NAN),
        ] {
            assert_eq!(lost.placement(), None, "{lost:?}");
        }
    }

    #[test]
    fn a_turn_of_any_length_only_turns() {
        let turn = Quat::from_rotation_z(1.0);
        let long = Part::mesh(0)
            .turned(turn * 0.71)
            .placement()
            .expect("a place");
        let unit = Part::mesh(0).turned(turn).placement().expect("a place");
        assert!(long.abs_diff_eq(unit, 1e-6));
    }

    #[test]
    fn the_pivot_stays() {
        let pivot = Vec3::new(3.0, -2.0, 0.5);
        for scale in [Vec3::ONE, Vec3::new(2.0, 0.5, 1.0)] {
            let part = Part::mesh(0)
                .scaled(scale)
                .turned_about(Quat::from_rotation_x(1.2), pivot);
            let at = part.placement().expect("a place").transform_point3(pivot);
            assert!(at.distance(pivot) < 1e-5, "{at}");
        }
    }

    #[test]
    fn an_arrow_reaches_from_one_end_to_the_other() {
        for (from, to) in [
            (Vec3::ZERO, Vec3::new(0.0, 0.0, 5.0)),
            (Vec3::ONE, Vec3::new(-3.0, 2.0, -4.0)),
            (Vec3::ZERO, Vec3::new(0.0, 0.0, -5.0)),
            (Vec3::ZERO, Vec3::new(0.1, 0.0, 0.0)),
        ] {
            let [shaft, head] = Part::arrow(0, 1, from, to, 0.2);
            let tip = head.placement().expect("a head").transform_point3(Vec3::Z);
            assert!(tip.distance(to) < 1e-5, "{tip} for {to}");
            if let Some(shaft) = shaft.placement() {
                assert!(shaft.transform_point3(Vec3::ZERO).distance(from) < 1e-5);
                let joint = shaft.transform_point3(Vec3::Z);
                assert!(joint.distance(head.position) < 1e-5);
            } else {
                assert!((to - from).length() < 1.0, "only a short one is all head");
            }
        }
        let none = Part::arrow(0, 1, Vec3::ONE, Vec3::ONE, 0.2);
        assert!(none.iter().all(|p| p.placement().is_none()));
    }
}
