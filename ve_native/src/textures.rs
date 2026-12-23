//! Textures made in a pass that is not painted (PLT-24).
//!
//! While the main window is hidden and another one is seen, eframe runs the main window's ui and paints only the
//! other. The font glyphs and images of the main pass would wait for the main window's next paint, and the other
//! window would draw with textures the GPU does not have yet. [`CarryTextures`] hands them to the next window
//! that is painted. The same goes for a hidden window that runs only to be closed.

use egui::{Context, FullOutput, Plugin, TexturesDelta, Ui, ViewportId};

use crate::window;

/// Keeps the texture changes of the hidden main window for the next painted one.
pub(crate) struct CarryTextures {
    /// The pass that ends is not painted.
    unpainted: bool,
    held: TexturesDelta,
}

impl CarryTextures {
    pub(crate) fn new() -> Self {
        Self {
            unpainted: false,
            held: TexturesDelta::default(),
        }
    }
}

impl Drop for CarryTextures {
    fn drop(&mut self) {
        // the app ends while hidden: egui complains about changes nobody applied
        self.held.clear();
    }
}

impl Plugin for CarryTextures {
    fn debug_name(&self) -> &'static str {
        "ve_native::CarryTextures"
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        let is_hidden = ctx.viewport_id() == ViewportId::ROOT
            && ctx.input(|i| i.viewport().visible() == Some(false));
        self.unpainted = is_hidden || window::is_discarded(ctx);
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut FullOutput) {
        if ctx.viewport_id() == ViewportId::ROOT {
            window::note_windows(ctx, &output.viewport_output);
        }
        self.held.append(std::mem::take(&mut output.textures_delta));
        if !self.unpainted {
            output.textures_delta = std::mem::take(&mut self.held);
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::{ColorImage, RawInput, TextureOptions, ViewportInfo};

    use super::*;

    fn pass(ctx: &Context, id: ViewportId, hidden: bool, ui: impl FnMut(&mut Ui)) -> FullOutput {
        let mut input = RawInput {
            viewport_id: id,
            ..RawInput::default()
        };
        let info = ViewportInfo {
            occluded: Some(hidden),
            ..ViewportInfo::default()
        };
        input.viewports.insert(id, info);
        ctx.run_ui(input, ui)
    }

    #[test]
    fn an_image_of_the_hidden_main_window_reaches_the_next_painted_one() {
        let ctx = Context::default();
        ctx.add_plugin(CarryTextures::new());
        let mut image = None;
        let main = pass(&ctx, ViewportId::ROOT, true, |ui| {
            let white = ColorImage::filled([1, 1], egui::Color32::WHITE);
            image
                .get_or_insert_with(|| ui.ctx().load_texture("one", white, TextureOptions::LINEAR));
        });
        let id = image.as_ref().expect("the pass ran").id();
        assert!(main.textures_delta.is_empty(), "nobody paints this pass");

        let other = pass(&ctx, ViewportId::from_hash_of("other"), false, |_| {});
        assert!(other.textures_delta.set.contains_key(&id));
        main.drop_without_applying_deltas();
        other.drop_without_applying_deltas();
    }
}
