//! The backdrop page: ve_backdrop's playground (BACK-1), a slider for every setting, the shader or the CPU painter,
//! cards and windows that feed the grid their rectangles.
//!
//! Real window transparency ("Background" below 1 showing the desktop) needs a window of its own: that is
//! `cargo run -p ve_backdrop --example backdrop_playground`.

use ve_backdrop::Backdrop;
use ve_backdrop::playground::Playground;

use super::Start;

/// The playground on the shader when eframe runs on wgpu, else on the CPU painter.
pub struct Page(Playground);

impl Page {
    /// The playground on `start`'s wgpu state, if any.
    pub fn new(start: &Start) -> Self {
        let backdrop = match &start.gpu {
            Some(render_state) => Backdrop::with_wgpu(render_state),
            None => Backdrop::new(),
        };
        Self(Playground::new(backdrop))
    }
}

impl super::Page for Page {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.0.ui(ui);
    }
}
