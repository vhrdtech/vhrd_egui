use egui::{Id, LayerId, Rect, Ui, ViewportId};

/// Where something was drawn: its window, its visible rectangle, its layer and the `Ui` that holds its widgets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The OS window.
    pub window: ViewportId,
    /// The visible part, in the window's points.
    pub rect: Rect,
    /// The layer it is on: what floats above it is not part of it.
    pub layer: LayerId,
    /// The `Ui` whose widgets belong to it (`Ui::unique_id`).
    pub root: Id,
    pass: u64,
}

impl Place {
    /// The place of `rect` in `ui`, as drawn in this pass; `root` is the `Ui` that holds its widgets.
    pub fn of(ui: &Ui, rect: Rect, root: Id) -> Self {
        let window = ui.ctx().viewport_id();
        Self {
            window,
            rect: rect.intersect(ui.clip_rect()),
            layer: ui.layer_id(),
            root,
            pass: ui.ctx().cumulative_pass_nr_for(window),
        }
    }

    /// Whether it was drawn in its window's last pass or the one running, so it is on the screen now.
    pub fn is_shown(&self, ctx: &egui::Context) -> bool {
        self.rect.is_positive() && ctx.cumulative_pass_nr_for(self.window) <= self.pass + 1
    }

    /// The part of it inside `rect`, in the window's points.
    pub fn part(self, rect: Rect) -> Self {
        Self {
            rect: self.rect.intersect(rect),
            ..self
        }
    }

    /// Whether `later` is the same spot: a [`crate::Shot`] taken between the two shows this and nothing else.
    pub fn stayed(&self, later: &Self) -> bool {
        (self.window, self.rect, self.layer, self.root)
            == (later.window, later.rect, later.layer, later.root)
    }
}
