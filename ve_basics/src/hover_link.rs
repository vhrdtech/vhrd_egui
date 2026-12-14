//! Cross-reference highlight: hover one item, see every related item light up.

use egui::{CornerRadius, Id, Rect, Response, Stroke, StrokeKind, Ui};
use std::{fmt::Debug, hash::Hash};

/// Register `response` under `key`. While it is hovered, every item registered under the same key (this
/// widget included) is highlighted from the next frame on; returns whether this item is highlighted now.
///
/// ```ignore
/// let r = ui.label("eth0");
/// hover_link(ui, "iface-eth0", &r);   // elsewhere: the rx chart and the status light of eth0
/// ```
///
/// Keys are global to the egui context. The hovered key lives in ctx memory (with the hovering item) and is
/// dropped when that item stops being hovered; nothing repaints while the pointer rests.
///
/// The highlight is an outline in the selection stroke's colour; [`hover_link_outline`] draws it in a stroke of
/// the caller's instead.
pub fn hover_link(ui: &Ui, key: impl Hash + Debug, response: &Response) -> bool {
    let lit = link(ui, key, response);
    if lit {
        let stroke = Stroke::new(1.5, ui.visuals().selection.stroke.color);
        outline(ui, response.rect.expand(2.0), stroke, CornerRadius::same(3));
    }
    lit
}

/// [`hover_link`], with the highlight drawn as an outline in `stroke` with corners of `radius`, one stroke width
/// off the item, instead of the default one: in a theme's accent, a status tone. Returns whether this item is
/// highlighted now.
///
/// ```ignore
/// let t = ve_theme::Tokens::of_ui(ui);
/// let stroke = egui::Stroke::new(t.stroke.medium, t.colors.accent);
/// hover_link_outline(ui, ("actor", id), &r, stroke, t.radius.s); // the same key on its calls and grants
/// ```
pub fn hover_link_outline(
    ui: &Ui,
    key: impl Hash + Debug,
    response: &Response,
    stroke: Stroke,
    radius: impl Into<CornerRadius>,
) -> bool {
    let lit = link(ui, key, response);
    if lit {
        outline(
            ui,
            response.rect.expand(stroke.width),
            stroke,
            radius.into(),
        );
    }
    lit
}

/// Registers `response` under `key`; whether the key is lit now.
fn link(ui: &Ui, key: impl Hash + Debug, response: &Response) -> bool {
    let key = Id::new(key);
    let slot = Id::new("ve_basics::hover_link");
    let current = ui.data(|d| d.get_temp::<Option<(Id, Id)>>(slot)).flatten(); // (key, hovering item)
    if response.hovered() {
        if current != Some((key, response.id)) {
            ui.data_mut(|d| d.insert_temp(slot, Some((key, response.id))));
            ui.ctx().request_repaint(); // the others light up next frame
        }
    } else if current.is_some_and(|(_, owner)| owner == response.id) {
        ui.data_mut(|d| d.insert_temp(slot, None::<(Id, Id)>));
        ui.ctx().request_repaint(); // the others go dark next frame
    }
    current.is_some_and(|(k, _)| k == key)
}

fn outline(ui: &Ui, rect: Rect, stroke: Stroke, radius: CornerRadius) {
    ui.painter()
        .rect_stroke(rect, radius, stroke, StrokeKind::Outside);
}
