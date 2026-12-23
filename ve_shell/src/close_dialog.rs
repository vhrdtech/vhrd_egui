//! Quit, and ask first while something is busy (WID-9). Both act on the viewport the shell is drawn in: the
//! app's main window, or the OS window of a second shell (CHR-39), which closes alone.

use egui::{Id, Modal, ViewportCommand, ViewportId};
use ve_theme::UiExt as _;

/// Quit handling: closes right away unless something is busy ([`crate::Body::busy`]); then a modal names what is
/// busy and asks.
#[derive(Default)]
pub(crate) struct CloseDialog {
    /// What is busy, shown in the open dialog.
    asking: Option<Vec<String>>,
    /// The user said quit anyway: let the next close request through.
    confirmed: bool,
}

/// What came of the window's close this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CloseOutput {
    /// The window closes: its close was asked for and nothing held it.
    pub(crate) closing: bool,
    /// The person cancelled the dialog.
    pub(crate) cancelled: bool,
}

impl CloseDialog {
    /// Quit from the menu: close, or ask when `busy` is not empty.
    pub(crate) fn request(&mut self, ctx: &egui::Context, busy: Vec<String>) {
        if busy.is_empty() {
            self.confirmed = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else {
            self.asking = Some(busy);
        }
    }

    /// Whether the dialog is open.
    pub(crate) fn is_asking(&self) -> bool {
        self.asking.is_some()
    }

    /// Catch the window's close button and draw the dialog, with the id `id`, when it is open.
    pub(crate) fn ui(
        &mut self,
        ctx: &egui::Context,
        id: Id,
        app_name: &str,
        busy: Vec<String>,
    ) -> CloseOutput {
        let asked = ctx.input(|i| i.viewport().close_requested());
        let mut out = CloseOutput {
            closing: asked,
            cancelled: false,
        };
        if asked && !self.confirmed && !busy.is_empty() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.asking = Some(busy);
            out.closing = false;
        }
        let Some(names) = &self.asking else {
            return out;
        };
        // A second shell's window closes alone; the app goes on in the others.
        let verb = if ctx.viewport_id() == ViewportId::ROOT {
            "Quit"
        } else {
            "Close"
        };
        let mut answer = None;
        let modal = Modal::new(id).show(ctx, |ui| {
            ui.set_max_width(320.0);
            ui.heading(format!("{verb} {app_name}?"));
            ui.add_space(8.0);
            ui.label("These are busy and may lose work:");
            for name in names {
                ui.label(format!("• {name}"));
            }
            ui.add_space(12.0);
            egui::Sides::new().show(
                ui,
                |_| {},
                |ui| {
                    if ui
                        .button("Cancel")
                        .on_hover_text("Keep it open (Esc)")
                        .clicked()
                    {
                        answer = Some(false);
                    }
                    if ui
                        .danger_button(
                            format!("{verb} anyway"),
                            "Close now; what is busy stops where it is",
                        )
                        .clicked()
                    {
                        answer = Some(true);
                    }
                },
            );
        });
        if modal.should_close() && answer.is_none() {
            answer = Some(false);
        }
        match answer {
            Some(true) => {
                self.asking = None;
                self.confirmed = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Some(false) => {
                self.asking = None;
                out.cancelled = true;
            }
            None => {}
        }
        out
    }
}
