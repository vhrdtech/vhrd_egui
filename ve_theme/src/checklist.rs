//! The plain row of a `ve_basics::Checklist` (BAS-6): a check box over a list of picked values.

use crate::UiExt;
use egui::{Response, Ui, WidgetText};

/// One checkbox of a [`Checklist`](ve_basics::Checklist) over a `picked` list: ticked while `value` is in it, ticking adds it at the
/// end, unticking removes it. Returns the checkbox's response (`changed()` after a click).
pub fn checklist_item<T: PartialEq + Clone>(
    ui: &mut Ui,
    picked: &mut Vec<T>,
    value: &T,
    text: impl Into<WidgetText>,
) -> Response {
    let mut on = picked.contains(value);
    let response = ui.check(&mut on, text);
    if response.changed() {
        picked.retain(|p| p != value);
        if on {
            picked.push(value.clone());
        }
    }
    response
}
