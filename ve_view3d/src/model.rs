//! A scene prepared once: indexed for picking, its boxes known, its triangles uploaded once per graphics device
//! (V3D-6).

use std::fmt;
use std::sync::Arc;

use egui::mutex::Mutex;
use egui_wgpu::wgpu;
use glam::Vec3;

use crate::gpu::{Keys, Uploaded};
use crate::part::Part;
use crate::pick::Picker;
use crate::scene::{Bounds, Scene};

/// A [`Scene`] ready to be shown, shared by its clones: by several views, by windows with a renderer of their own on
/// one graphics device, and by [`crate::Cells`]. Its triangles are uploaded once per device, when first drawn.
#[derive(Clone)]
pub struct Model(Arc<Inner>);

struct Inner {
    scene: Scene,
    picker: Picker,
    keys: Keys,
    meshes: Vec<Bounds>,
    lines: Vec<Bounds>,
    bounds: Bounds,
    reach: f32,
    uploads: Mutex<Vec<Arc<Uploaded>>>,
}

impl fmt::Debug for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Model")
            .field("meshes", &self.0.meshes.len())
            .field("lines", &self.0.lines.len())
            .field("bounds", &self.0.bounds)
            .finish_non_exhaustive()
    }
}

impl Default for Model {
    fn default() -> Self {
        Self::new(Scene::default())
    }
}

impl Model {
    /// Prepare `scene`: build the search trees and the boxes. Nothing is uploaded yet.
    pub fn new(scene: Scene) -> Self {
        let meshes: Vec<_> = scene.meshes.iter().map(|m| m.bounds()).collect();
        let lines: Vec<_> = scene.lines.iter().map(|l| l.bounds()).collect();
        let mut bounds = Bounds::EMPTY;
        meshes.iter().chain(&lines).for_each(|b| bounds.union(b));
        let pivot = bounds.center();
        let corners = scene
            .meshes
            .iter()
            .flat_map(|m| (0..m.triangles.len()).filter_map(|t| m.corners(t)))
            .flatten();
        let ends = scene
            .lines
            .iter()
            .flat_map(|l| l.polylines.iter().flatten().copied());
        let reach = corners
            .chain(ends)
            .map(|p| p.distance_squared(pivot))
            .fold(0.0, f32::max)
            .sqrt();
        Self(Arc::new(Inner {
            picker: Picker::new(&scene),
            keys: Keys::new(&scene),
            scene,
            meshes,
            lines,
            bounds,
            reach,
            uploads: Mutex::new(Vec::new()),
        }))
    }

    /// The scene.
    pub fn scene(&self) -> &Scene {
        &self.0.scene
    }

    /// The picking index.
    pub fn picker(&self) -> &Picker {
        &self.0.picker
    }

    /// The box around the scene at rest.
    pub fn bounds(&self) -> Bounds {
        self.0.bounds
    }

    /// The middle of the scene at rest, which [`crate::Cells`] turns it about.
    pub fn pivot(&self) -> Vec3 {
        if self.0.bounds.is_empty() {
            Vec3::ZERO
        } else {
            self.0.bounds.center()
        }
    }

    /// The radius of the smallest sphere about [`Model::pivot`] that holds the scene however it is turned about it.
    pub fn reach(&self) -> f32 {
        self.0.reach
    }

    pub(crate) fn keys(&self) -> &Keys {
        &self.0.keys
    }

    /// The box around `parts`, those without a place left out, and the guides too unless `guides` is set.
    pub(crate) fn bounds_of(&self, parts: &[Part], guides: bool) -> Bounds {
        let mut all = Bounds::EMPTY;
        for part in parts.iter().filter(|p| guides || !p.guide) {
            let Some(at) = part.placement() else { continue };
            let mesh = part.mesh.and_then(|m| self.0.meshes.get(m));
            let lines = part.lines.and_then(|l| self.0.lines.get(l));
            for b in mesh.into_iter().chain(lines).filter(|b| !b.is_empty()) {
                b.corners()
                    .into_iter()
                    .for_each(|c| all.add(at.transform_point3(c)));
            }
        }
        all
    }

    /// The triangles and edges on `device`, uploaded now if they were not yet; then the bytes it took come along.
    pub(crate) fn on(
        &self,
        instance: &wgpu::Instance,
        device: &wgpu::Device,
    ) -> (Arc<Uploaded>, Option<u64>) {
        let mut uploads = self.0.uploads.lock();
        if let Some(there) = uploads.iter().find(|u| u.is_on(instance, device)) {
            return (Arc::clone(there), None);
        }
        let new = Arc::new(Uploaded::new(instance, device, &self.0.scene, &self.0.keys));
        // on another device nobody draws it any more
        uploads.retain(|u| Arc::strong_count(u) > 1);
        uploads.push(Arc::clone(&new));
        let bytes = new.bytes();
        (new, Some(bytes))
    }
}
