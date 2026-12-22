//! What a part of a panel shows when it has no live values.

use egui::{Response, Ui};
use ve_theme::loading::Spinner;
use ve_theme::{Tone, UiExt as _, props};

use crate::toned;

/// How much a kept, no longer live value is faded.
pub const KEPT_OPACITY: f32 = 0.55;

/// Why a part of a panel has nothing live to show. Each says it in words, never as an empty space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartState<'a> {
    /// Nothing is there yet; the text says what will show here and when.
    Empty(&'a str),
    /// The first answer is on its way; the text says from whom.
    Waiting(&'a str),
    /// The device is away.
    Gone {
        /// What is away.
        text: &'a str,
        /// What brings it back.
        back: &'a str,
    },
    /// The device does not offer this; the text says what is missing. Not a fault, so not in red.
    Unsupported(&'a str),
}

impl PartState<'_> {
    /// Draws the state where the part's values would be.
    pub fn show(self, ui: &mut Ui) -> Response {
        match self {
            Self::Empty(text) | Self::Unsupported(text) => ui.muted_label(text),
            Self::Waiting(text) => {
                ui.horizontal(|ui| {
                    ui.add(Spinner::small().waiting_for(text));
                    ui.muted_label(text);
                })
                .response
            }
            Self::Gone { text, back } => {
                ui.vertical(|ui| {
                    toned(ui, Tone::Crit, text);
                    props::hint(ui, back);
                })
                .response
            }
        }
    }
}

/// Draws `body` faded while `is_kept`: the last values of a device that is away or stopped, no longer live. Say
/// beside it since when.
pub fn kept<R>(ui: &mut Ui, is_kept: bool, body: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        if is_kept {
            ui.multiply_opacity(KEPT_OPACITY);
        }
        body(ui)
    })
    .inner
}
