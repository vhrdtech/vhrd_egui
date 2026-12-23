//! What a part of a menu opens under itself: a list, a colour picker.

use egui::{Id, Key, Modifiers, Popup, PopupCloseBehavior, Response, Sense, Ui};

use super::flyout::link_popup;

/// The popup under `owner`, opened and closed by a click on it; what `add` answered while it is open. The menu `ui`
/// stands in stays open when the popup closes.
pub(super) fn drop_down<R>(
    ui: &Ui,
    owner: &Response,
    close: PopupCloseBehavior,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let open_id: Id = owner.id.with("open");
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if owner.clicked() {
        open = !open;
    }
    let popup_id = owner.id.with("popup");
    let was_open = open;
    let shown = Popup::from_response(owner)
        .id(popup_id)
        .open_bool(&mut open)
        .sense(Sense::hover()) // its ground is no stop for Tab
        .close_behavior(close)
        .show(add);
    if shown.is_some() {
        link_popup(ui, popup_id);
    }
    if was_open && !open {
        // Escape closed the popup: the panel under it stays.
        ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    }
    ui.data_mut(|d| d.insert_temp(open_id, open));
    shown.map(|s| s.inner)
}
