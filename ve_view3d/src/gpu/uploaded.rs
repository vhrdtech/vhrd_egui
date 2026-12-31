//! A scene's triangles and edges in GPU buffers, written once (V3D-6).

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use egui_wgpu::wgpu;
use egui_wgpu::wgpu::util::DeviceExt as _;
use glam::Vec3;

use super::Keys;
use crate::scene::Scene;

/// Corners of an edge's quad: two triangles.
const EDGE_CORNERS: u32 = 6;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct MeshVertex {
    position: [f32; 3],
    normal: [f32; 3],
    color: [u8; 4],
    key: u32,
}

/// One of the six corners of a segment's quad; the shader tells which from the vertex index.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct EdgeVertex {
    a: [f32; 3],
    b: [f32; 3],
    color: [u8; 4],
    key: u32,
    width: f32,
}

/// The vertices of a scene's meshes, or of its line sets, one after another.
pub(super) struct Vertices {
    /// `None` without a vertex: a buffer of no bytes cannot be bound.
    pub(super) buffer: Option<wgpu::Buffer>,
    ranges: Vec<Range<u32>>,
    bytes: u64,
}

impl Vertices {
    fn new<V: Pod>(
        device: &wgpu::Device,
        label: &str,
        vertices: &[V],
        ranges: Vec<Range<u32>>,
    ) -> Self {
        let bytes: &[u8] = bytemuck::cast_slice(vertices);
        let buffer = (!bytes.is_empty()).then(|| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytes,
                usage: wgpu::BufferUsages::VERTEX,
            })
        });
        Self {
            buffer,
            ranges,
            bytes: bytes.len() as u64,
        }
    }

    /// The vertices of item `which`, or of all of them for `None`; empty for one that is not there.
    pub(super) fn range(&self, which: Option<usize>) -> Range<u32> {
        match which {
            Some(i) => self.ranges.get(i).cloned().unwrap_or_default(),
            None => 0..self.ranges.last().map_or(0, |r| r.end),
        }
    }
}

/// A scene on one graphics device.
pub(crate) struct Uploaded {
    /// Whose device it is: wgpu tells devices apart only within one instance.
    instance: wgpu::Instance,
    device: wgpu::Device,
    pub(super) meshes: Vertices,
    pub(super) edges: Vertices,
}

impl Uploaded {
    /// Upload `scene`: its meshes flattened to one vertex per corner, carrying its face's key and colour, and its
    /// edges to six per segment.
    pub(crate) fn new(
        instance: &wgpu::Instance,
        device: &wgpu::Device,
        scene: &Scene,
        keys: &Keys,
    ) -> Self {
        let (corners, mesh_ranges) = mesh_vertices(scene, keys);
        let (ends, edge_ranges) = edge_vertices(scene, keys);
        Self {
            instance: instance.clone(),
            device: device.clone(),
            meshes: Vertices::new(device, "ve_view3d mesh", &corners, mesh_ranges),
            edges: Vertices::new(device, "ve_view3d edges", &ends, edge_ranges),
        }
    }

    pub(crate) fn is_on(&self, instance: &wgpu::Instance, device: &wgpu::Device) -> bool {
        self.instance == *instance && self.device == *device
    }

    /// Bytes of triangles and edges.
    pub(crate) fn bytes(&self) -> u64 {
        self.meshes.bytes + self.edges.bytes
    }
}

fn mesh_vertices(scene: &Scene, keys: &Keys) -> (Vec<MeshVertex>, Vec<Range<u32>>) {
    let mut vertices = Vec::with_capacity(scene.triangle_count() * 3);
    let mut ranges = Vec::with_capacity(scene.meshes.len());
    for (mi, mesh) in scene.meshes.iter().enumerate() {
        let start = vertices.len() as u32;
        for (ti, t) in mesh.triangles.iter().enumerate() {
            let Some(c) = mesh.corners(ti) else { continue };
            let face = mesh.face(ti);
            let key = keys.face(mi, face);
            let color = mesh.color(face).to_srgba_unmultiplied();
            let flat = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or(Vec3::Z);
            for k in 0..3 {
                let normal = mesh.normals.get(t[k] as usize).copied().unwrap_or(flat);
                vertices.push(MeshVertex {
                    position: c[k].to_array(),
                    normal: normal.to_array(),
                    color,
                    key,
                });
            }
        }
        ranges.push(start..vertices.len() as u32);
    }
    (vertices, ranges)
}

fn edge_vertices(scene: &Scene, keys: &Keys) -> (Vec<EdgeVertex>, Vec<Range<u32>>) {
    let mut vertices = Vec::new();
    let mut ranges = Vec::with_capacity(scene.lines.len());
    for (si, set) in scene.lines.iter().enumerate() {
        let start = vertices.len() as u32;
        let color = set.color.to_srgba_unmultiplied();
        for (e, a, b) in set.segments() {
            let corner = EdgeVertex {
                a: a.to_array(),
                b: b.to_array(),
                color,
                key: keys.edge(si, e),
                width: set.width,
            };
            vertices.extend([corner; EDGE_CORNERS as usize]);
        }
        ranges.push(start..vertices.len() as u32);
    }
    (vertices, ranges)
}
