//! What one pass draws: the parts as instances, sorted into runs of one mesh each, solid ones first (V3D-6).

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::Affine3A;

use crate::part::{Part, Tint};

/// A part as the shader takes it: instance attributes, as WebGL2 has no storage buffers.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(super) struct Instance {
    /// Mesh to world, by rows.
    rows: [[f32; 4]; 3],
    /// Scale and offset in clip space: the whole target, or a cell of a page.
    cell: [f32; 4],
    /// The colour mixed in, and how much of it.
    tint: [u8; 4],
    /// Opacity, hovered, selected, and whether the edges are lit up with the part.
    look: [u8; 4],
}

/// The whole target.
pub(crate) const WHOLE: [f32; 4] = [1.0, 1.0, 0.0, 0.0];

/// How a part is lit up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Lit {
    pub(crate) hovered: bool,
    pub(crate) selected: bool,
}

fn byte(share: f32) -> u8 {
    (share.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl Instance {
    fn new(at: &Affine3A, cell: [f32; 4], tint: Option<Tint>, opacity: f32) -> Self {
        let m = at.matrix3.transpose();
        let t = at.translation;
        let [r, g, b, amount] = tint.map_or([0; 4], |t| {
            let [r, g, b, _] = t.color.to_srgba_unmultiplied();
            [r, g, b, byte(t.amount)]
        });
        Self {
            rows: [
                [m.x_axis.x, m.x_axis.y, m.x_axis.z, t.x],
                [m.y_axis.x, m.y_axis.y, m.y_axis.z, t.y],
                [m.z_axis.x, m.z_axis.y, m.z_axis.z, t.z],
            ],
            cell,
            tint: [r, g, b, amount],
            // what is shown at all is shown a little
            look: [byte(opacity).max(1), 0, 0, 0],
        }
    }

    fn lit(mut self, lit: Lit, edges: bool) -> Self {
        self.look[1] = byte(f32::from(u8::from(lit.hovered)));
        self.look[2] = byte(f32::from(u8::from(lit.selected)));
        self.look[3] = byte(f32::from(u8::from(edges)));
        self
    }
}

/// Instances that draw the same vertices.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run {
    /// The mesh or line set; `None`: all of them.
    pub(super) item: Option<usize>,
    pub(super) instances: Range<u32>,
}

/// What a pass draws, in its order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct DrawList {
    pub(super) instances: Vec<Instance>,
    pub(super) solid: Layer,
    pub(super) ghost: Layer,
}

/// The parts of one kind of opacity.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Layer {
    pub(super) meshes: Vec<Run>,
    pub(super) edges: Vec<Run>,
}

type Items = Vec<(Option<usize>, Instance)>;

#[derive(Default)]
struct Sorting {
    meshes: Items,
    edges: Items,
}

impl DrawList {
    /// The scene at rest: everything in it once.
    pub(crate) fn at_rest() -> Self {
        Self::poses([(Affine3A::IDENTITY, WHOLE, None, 1.0)])
    }

    /// The whole scene at each of `poses`: its place, its cell, its tint and its opacity.
    pub(crate) fn poses(
        poses: impl IntoIterator<Item = (Affine3A, [f32; 4], Option<Tint>, f32)>,
    ) -> Self {
        let mut sorted: [Sorting; 2] = Default::default();
        for (at, cell, tint, opacity) in poses {
            let instance = Instance::new(&at, cell, tint, opacity);
            let layer = &mut sorted[layer_of(&instance)];
            layer.meshes.push((None, instance));
            layer.edges.push((None, instance));
        }
        Self::from_sorted(sorted)
    }

    /// Every part that has a place, `lit` saying how part `i` is lit up.
    pub(crate) fn parts(parts: &[Part], lit: impl Fn(usize) -> Lit) -> Self {
        let mut sorted: [Sorting; 2] = Default::default();
        for (i, part) in parts.iter().enumerate() {
            let Some(at) = part.placement() else { continue };
            let instance = Instance::new(&at, WHOLE, part.tint, part.opacity)
                // edges beside a lit mesh stay as they are: they outline it
                .lit(lit(i), part.mesh.is_none());
            let layer = &mut sorted[layer_of(&instance)];
            if part.mesh.is_some() {
                layer.meshes.push((part.mesh, instance));
            }
            if part.lines.is_some() {
                layer.edges.push((part.lines, instance));
            }
        }
        Self::from_sorted(sorted)
    }

    fn from_sorted([solid, ghost]: [Sorting; 2]) -> Self {
        let mut list = Self::default();
        let solid = list.layer(solid);
        let ghost = list.layer(ghost);
        Self {
            solid,
            ghost,
            ..list
        }
    }

    fn layer(&mut self, sorting: Sorting) -> Layer {
        Layer {
            meshes: self.runs(sorting.meshes),
            edges: self.runs(sorting.edges),
        }
    }

    /// Adds `items` to the instances, those of one mesh beside each other.
    fn runs(&mut self, mut items: Items) -> Vec<Run> {
        items.sort_by_key(|(item, _)| *item);
        let mut runs: Vec<Run> = Vec::new();
        for (item, instance) in items {
            let at = self.instances.len() as u32;
            self.instances.push(instance);
            match runs.last_mut() {
                Some(run) if run.item == item => run.instances.end = at + 1,
                _ => runs.push(Run {
                    item,
                    instances: at..at + 1,
                }),
            }
        }
        runs
    }
}

/// 0: solid, 1: see-through.
fn layer_of(instance: &Instance) -> usize {
    usize::from(instance.look[0] < u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, Vec3};

    #[test]
    fn parts_of_one_mesh_are_one_run_and_see_through_ones_come_last() {
        let parts = [
            Part::mesh(1),
            Part::mesh(0).see_through(0.5),
            Part::mesh(0).with_lines(2),
            Part::mesh(1).at(Vec3::X),
            Part::mesh(0).turned(Quat::from_xyzw(0.0, 0.0, 0.0, 0.0)),
        ];
        let list = DrawList::parts(&parts, |_| Lit::default());
        let items = |runs: &[Run]| -> Vec<_> {
            let one = |r: &Run| (r.item, r.instances.clone());
            runs.iter().map(one).collect()
        };
        assert_eq!(
            items(&list.solid.meshes),
            [(Some(0), 0..1), (Some(1), 1..3)]
        );
        assert_eq!(items(&list.solid.edges), [(Some(2), 3..4)]);
        assert_eq!(items(&list.ghost.meshes), [(Some(0), 4..5)]);
        assert_eq!(list.instances.len(), 5);
    }

    #[test]
    fn an_instance_is_small_and_at_rest_exact() {
        assert_eq!(size_of::<Instance>(), 72);
        let rest = DrawList::at_rest();
        let one = rest.instances[0];
        assert_eq!(one.rows[0], [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(one.rows[1], [0.0, 1.0, 0.0, 0.0]);
        assert_eq!(one.look, [255, 0, 0, 0]);
    }
}
