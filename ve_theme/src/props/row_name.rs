//! The name of a row for what a screen reader and a test call the controls in it.
//!
//! egui takes a tooltip as the name of a widget that has none, so a field with a tooltip has to take its row's name
//! before that.

use egui::{Id, InnerResponse, Response, Ui, UiBuilder, UiStackInfo};

/// The tag of a row's [`Ui`] with the [`Id`] of the row's label.
const TAG: &str = "ve_theme::row_name";

/// Draws the controls of a row named by the widget `label`, off unless `enabled`.
pub(crate) fn named_row<R>(
    ui: &mut Ui,
    label: Id,
    enabled: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let info = UiStackInfo::default().with_tag_value(TAG, label);
    ui.scope_builder(UiBuilder::new().ui_stack_info(info), |ui| {
        if !enabled {
            ui.disable();
        }
        ui.label_inputs_by(label, add)
    })
}

/// `field` with the name of the row it stands in, if any. For a field without a name of its own, before its tooltip.
pub(super) fn name_by_row(ui: &Ui, field: Response) -> Response {
    let mut stack = ui.stack().iter();
    match stack.find_map(|ui| ui.info.tags.get_downcast::<Id>(TAG).copied()) {
        Some(label) => field.labelled_by(label),
        None => field,
    }
}
