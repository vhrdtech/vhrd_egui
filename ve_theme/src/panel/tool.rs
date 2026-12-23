//! The open tool panel (CHR-37): in a lower split under the panel's own content, its head with its name and a
//! hide button, or alone under the panel's header while the panel has no content of its own.

use std::sync::Arc;

use egui::{
    Align, Frame, Id, Layout, Margin, Rect, ScrollArea, Sense, Ui, UiBuilder, WidgetInfo,
    WidgetType, pos2, vec2,
};

use super::model::{Group, RowKey};
use super::paint::{bar_button, galley_at, line, text_font};
use super::parts;
use super::state::SidePanelState;
use super::{PanelResponse, SidePanel, ToolPart, ToolPick};
use crate::Tokens;
use crate::split::Split;

/// The panel's own content's share of the room above an open tool, before the person moves the divider.
const SPLIT_DEFAULT: f32 = 0.55;

/// The panel's content in `ui`'s whole rectangle: its own (header, then rows or free content), with the open
/// tool in a split under it, or the tool alone under the header while the panel's own content is empty.
#[expect(
    clippy::too_many_arguments,
    reason = "the panel's parts, each needed once"
)]
pub(crate) fn body<K: RowKey>(
    panel: &mut SidePanel<'_, K>,
    ui: &mut Ui,
    t: &Arc<Tokens>,
    state: &mut SidePanelState,
    groups: &[Group<K>],
    out: &mut PanelResponse<K>,
    reveal: Option<K>,
    float_bounds: Option<Rect>,
) {
    let rect = ui.max_rect();
    let Some(((i, name), part)) = panel.open_tool().zip(panel.tool_part.take()) else {
        parts::own(panel, ui, t, state, groups, out, reveal, float_bounds, rect);
        return;
    };
    let ToolPart { split, add } = part;
    let id = panel.id.with(("tool", i));
    let tip = panel.hide_tip();
    if panel.empty {
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), t.chrome.panel_header));
        if parts::header(panel, ui, t, state, head, float_bounds, Some(&name)) {
            out.tool_pick = Some(ToolPick::Close);
        }
        let below = Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max);
        content(ui, t, below, id, |ui| add(ui, i));
        return;
    }
    let upper = parts::shown_title(panel, state).to_owned();
    let mut hide = false;
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    Split::vertical(panel.id.with("tool split"))
        .names(upper, name.clone())
        .default_ratio(SPLIT_DEFAULT)
        .show(
            &mut child,
            split,
            |ui| {
                let r = ui.max_rect();
                parts::own(panel, ui, t, state, groups, out, reveal, float_bounds, r);
            },
            |ui| {
                let r = ui.max_rect();
                let head = Rect::from_min_size(r.min, vec2(r.width(), t.chrome.panel_header));
                hide = head_bar(ui, t, id, head, &name, tip);
                let below = Rect::from_min_max(pos2(r.left(), head.bottom()), r.max);
                content(ui, t, below, id, |ui| add(ui, i));
            },
        );
    if hide {
        out.tool_pick = Some(ToolPick::Close);
    }
}

/// The tool's head in the split: its name as the panel's title is drawn, and its hide button. Returns whether
/// the button was pressed.
fn head_bar(ui: &mut Ui, t: &Tokens, id: Id, rect: Rect, name: &str, tip: &str) -> bool {
    let size = t.chrome.bar_button;
    let buttons = rect.shrink2(vec2(t.space.s, 0.0));
    let p = ui.painter();
    let g = line(
        p,
        name,
        text_font(t),
        t.colors.title,
        rect.width() - t.space.l - t.space.s * 2.0 - size,
    );
    let title_rect = galley_at(
        p,
        g,
        rect.left() + t.space.l,
        rect.center().y,
        t.colors.title,
    );
    let title = ui.interact(title_rect, id.with("title"), Sense::hover());
    title.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, name));
    hide_button(ui, t, buttons, name, tip)
}

/// The hide button at the right end of `buttons`, with `tip` on hover; returns whether it was pressed.
pub(crate) fn hide_button(ui: &mut Ui, t: &Tokens, buttons: Rect, name: &str, tip: &str) -> bool {
    let size = t.chrome.bar_button;
    let mut bar = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_max(
                pos2(buttons.right() - size, buttons.top()),
                buttons.max,
            ))
            .layout(Layout::left_to_right(Align::Center)),
    );
    let tip = crate::Tip::new(format!("Hide {name}")).text(tip);
    bar_button(&mut bar, t, "\u{2212}", tip).clicked()
}

/// Free content in `rect`: scrolled, framed in the panel's ground so the scroll fade blends toward it, each
/// `salt` keeping its own scroll place.
pub(crate) fn content(ui: &mut Ui, t: &Tokens, rect: Rect, salt: Id, add: impl FnOnce(&mut Ui)) {
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    Frame::new().fill(t.colors.surface).show(&mut child, |ui| {
        ui.set_min_size(ui.available_size());
        ScrollArea::vertical()
            .id_salt(salt)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin::symmetric(t.space.l as i8, t.space.s as i8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        add(ui);
                    });
            });
    });
}
