//! What a part says on hover: its tooltip, or why it is off.

use egui::{Id, Painter, Rect, Response, Sense, Ui, WidgetText};

use super::look::OFF_OPACITY;
use crate::UiExt as _;

/// A part's tooltip and the reason it is off.
#[derive(Clone, Default)]
pub(super) struct Say {
    pub(super) tooltip: Option<WidgetText>,
    pub(super) off: Option<String>,
}

/// The two builder methods every part has, on its field `say`.
macro_rules! says {
    () => {
        /// What it does, on hover.
        #[must_use]
        pub fn tooltip(mut self, text: impl Into<egui::WidgetText>) -> Self {
            self.say.tooltip = Some(text.into());
            self
        }

        /// Off when `why` is `Some`: dimmed in its place, the reason on hover and on keyboard focus.
        #[must_use]
        pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
            self.say.off = why.map(Into::into);
            self
        }
    };
}
pub(super) use says;

/// A part of the menu placed in the `Ui`: its response, and the painter that dims it when it is off.
pub(super) struct Placed {
    pub(super) r: Response,
    pub(super) painter: Painter,
    /// It answers to the pointer and the keyboard.
    pub(super) on: bool,
}

impl Placed {
    /// The pointer is on it and it can be used.
    pub(super) fn hot(&self) -> bool {
        self.on && self.r.hovered()
    }
}

impl Say {
    /// Places a part at `rect`. An off part senses only focus, so that the keyboard reaches its reason too.
    pub(super) fn place(&self, ui: &Ui, rect: Rect, id: Id, sense: Sense) -> Placed {
        let mut painter = ui.painter().clone();
        let sense = if self.off.is_some() {
            painter.multiply_opacity(OFF_OPACITY);
            Sense::focusable_noninteractive()
        } else {
            sense
        };
        Placed {
            r: ui.interact(rect, id, sense),
            painter,
            on: ui.is_enabled() && self.off.is_none(),
        }
    }

    /// Adds the tooltip to `r`, or the reason with the tooltip under it.
    pub(super) fn on(&self, r: Response) -> Response {
        let Some(why) = &self.off else {
            return match &self.tooltip {
                Some(tip) => r.on_hover_text(tip.clone()),
                None => r,
            };
        };
        let reason = |ui: &mut Ui| {
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.label(why);
            if let Some(tip) = &self.tooltip {
                ui.muted_label(tip.text());
            }
        };
        if r.has_focus() {
            r.show_tooltip_ui(reason);
            r
        } else {
            r.on_hover_ui(reason)
        }
    }
}
