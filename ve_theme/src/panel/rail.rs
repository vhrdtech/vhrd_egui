//! The rail: a column of icons, one per group (the panel collapsed, or form B3) or per panel view (form B1),
//! each with its light, its unread count and a hover card. Tool panels sit in a group at its foot, drawn
//! pressed while open (CHR-37).

use egui::{
    CursorIcon, Id, Rect, Response, RichText, Sense, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};

use super::glide;
use super::model::Icon;
use super::paint::{self, Ink, fill, focus_ring, key_chip};
use super::state::Side;
use crate::{LightStyle, Tokens, Tone};

/// One rail item.
pub(crate) struct RailItem<'a> {
    pub icon: Option<&'a Icon>,
    pub name: &'a str,
    pub summary: Option<&'a str>,
    pub key: Option<&'a str>,
    pub light: Option<Tone>,
    pub unread: u32,
    pub active: bool,
    /// A toggle that is on (an open tool panel): drawn pressed, with no marker.
    pub pressed: bool,
    /// Why it is off: drawn in `colors.off`, the reason on its hover card.
    pub off: Option<&'a str>,
}

/// Draw `items` top down in `ui` (a rail-wide column); returns the index clicked.
pub(crate) fn items(
    ui: &mut Ui,
    t: &Tokens,
    id: Id,
    lights: LightStyle,
    side: Side,
    items: &[RailItem<'_>],
) -> Option<usize> {
    let button = button_side(t);
    let mut clicked = None;
    ui.add_space(t.space.s);
    // The active item's marker, under the items, glides from the first item's top (CHR-20).
    let slot = glide::reserve(ui.painter());
    let top = ui.cursor().top();
    let mut active = None;
    for (i, item) in items.iter().enumerate() {
        let row = ui
            .allocate_space(vec2(ui.available_width(), button + t.space.s))
            .1;
        let rect = Rect::from_center_size(
            pos2(row.center().x, row.top() + button * 0.5),
            Vec2::splat(button),
        );
        if item.active {
            active = Some((i, rect.top() - top));
        }
        let r = ui.interact(rect, id.with(("rail", i)), Sense::click());
        paint_item(ui, t, lights, item, (row, rect), &r);
        let name = item.name.to_owned();
        let on = item.active || item.pressed;
        r.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, &name));
        let r = r
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_ui(|ui| card(ui, t, item));
        if r.clicked() {
            clicked = Some(i);
        }
    }
    let marker_id = id.with("rail marker");
    if let Some(y) = glide::offset(
        ui,
        marker_id,
        active.map(|a| a.0),
        active.map_or(0.0, |a| a.1),
        false,
    ) {
        let x = ui.max_rect().x_range();
        let plate = Rect::from_center_size(
            pos2(x.center(), top + y + button * 0.5),
            Vec2::splat(button),
        );
        let bar_x = match side {
            Side::Left => x.min,
            Side::Right => x.max - t.stroke.thick,
        };
        glide::paint(ui.painter(), slot, t, plate, t.radius.m, Some(bar_x));
    }
    clicked
}

/// `items` as a group at the rail's foot, `foot_room` above its bottom (room for its open button), under a
/// divider; returns the index clicked. Its items are toggles ([`RailItem::pressed`]), never marked active.
pub(crate) fn foot_items(
    ui: &mut Ui,
    t: &Tokens,
    id: Id,
    lights: LightStyle,
    side: Side,
    items: &[RailItem<'_>],
    foot_room: f32,
) -> Option<usize> {
    let full = ui.max_rect();
    let n = items.len() as f32;
    // A divider's row, the items' rows and the space `items` adds above them.
    let height = t.space.s * 2.0 + n * (button_side(t) + t.space.s);
    let bottom = full.bottom() - foot_room;
    let rect = Rect::from_min_max(
        pos2(full.left(), bottom - height),
        pos2(full.right(), bottom),
    );
    let mut group = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    divider(&mut group, t);
    let body = Rect::from_min_max(pos2(rect.left(), group.cursor().top()), rect.max);
    let mut group = ui.new_child(egui::UiBuilder::new().max_rect(body));
    // `items` starts with `space.s`: the divider's row already holds it.
    group.add_space(-t.space.s);
    self::items(&mut group, t, id, lights, side, items)
}

/// A line across the rail between two runs of items, inset like the items' squares.
pub(crate) fn divider(ui: &mut Ui, t: &Tokens) {
    let row = ui.allocate_space(vec2(ui.available_width(), t.space.s)).1;
    let inset = (row.width() - button_side(t)) * 0.5;
    let y = row.center().y;
    let stroke = egui::Stroke::new(t.stroke.thin, t.colors.line);
    let p = ui.painter();
    let a = paint::snap_pos(p, pos2(row.left() + inset, y));
    let b = paint::snap_pos(p, pos2(row.right() - inset, y));
    p.line_segment([a, b], stroke);
}

/// A rail item's square: the bar's buttons' side, or more where the rail's icon needs it.
pub(crate) fn button_side(t: &Tokens) -> f32 {
    t.chrome
        .bar_button
        .max(t.chrome.rail_icon + 2.0 * t.space.xs)
}

/// One item: its ground, the active bar on the window's edge of the rail, the icon, then its unread pill or
/// light in the top corner. `rects` the item's row and button.
fn paint_item(
    ui: &Ui,
    t: &Tokens,
    lights: LightStyle,
    item: &RailItem<'_>,
    rects: (Rect, Rect),
    r: &Response,
) {
    let (row, rect) = rects;
    if !ui.is_rect_visible(row) {
        return;
    }
    let p = ui.painter();
    // The active item's plate and bar are the glided marker's, painted under the items.
    if item.pressed {
        pressed_plate(p, t, rect);
    } else if !item.active && r.hovered() {
        fill(p, rect, t.radius.m, t.colors.hover);
    }
    // The top bar's buttons' inks (`topbar::parts::icon_button`), so an icon here reads as the panel's switch.
    let ink = if item.off.is_some() {
        Ink::Whole(t.colors.off)
    } else if item.active || item.pressed || r.hovered() {
        Ink::Slots(t.colors.text)
    } else {
        Ink::Slots(t.colors.text_muted)
    };
    match item.icon {
        Some(icon) => paint::icon(p, t, icon, rect.center(), t.chrome.rail_icon, ink),
        None => {
            let (Ink::Slots(color) | Ink::Whole(color)) = ink;
            let letter: String = item.name.chars().take(1).collect();
            paint::text_in(p, rect, &letter, paint::text_font(t), color);
        }
    }
    if item.unread > 0 {
        // Inside the rail's top: the pill's top meets the button's.
        let cy = rect.top() + t.space.xl * 0.5;
        paint::pill(p, t, rect.right() + t.space.s, cy, item.unread);
    } else if let Some(tone) = item.light {
        let s = lights.side(t, p.pixels_per_point());
        lights.paint(
            p,
            t,
            tone,
            pos2(rect.right() - s * 0.5, rect.top() + s * 0.5),
        );
    }
    if r.has_focus() {
        focus_ring(p, t, rect);
    }
}

/// A toggle that is on, as the top bar's pressed buttons: a `line` plate, sunk by a `line_strong` edge along
/// its top.
fn pressed_plate(p: &egui::Painter, t: &Tokens, rect: Rect) {
    fill(p, rect, t.radius.m, t.colors.line);
    let inset = f32::from(t.radius.m);
    let edge = Rect::from_min_max(
        pos2(rect.left() + inset, rect.top()),
        pos2(rect.right() - inset, rect.top() + t.stroke.thin),
    );
    fill(p, edge, 0, t.colors.line_strong);
}

/// The hover card: the item's name and its key, then its summary.
fn card(ui: &mut Ui, t: &Tokens, item: &RailItem<'_>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(item.name).strong().color(t.colors.text));
        if let Some(key) = item.key {
            ui.add_space(t.space.m);
            key_chip(ui, t, key);
        }
    });
    if let Some(s) = item.summary {
        ui.label(RichText::new(s).color(t.colors.text_muted));
    }
    if let Some(why) = item.off {
        ui.label(RichText::new(why).color(t.colors.warn));
    }
}

/// A square button at the rail's foot (expand); returns its response.
pub(crate) fn foot(ui: &mut Ui, t: &Tokens, glyph: &str, name: &str, tip: &str) -> Response {
    let side = t.chrome.bar_button;
    let full = ui.max_rect();
    let rect = Rect::from_center_size(
        pos2(full.center().x, full.bottom() - t.space.s - side * 0.5),
        Vec2::splat(side),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    paint::bar_button(&mut child, t, glyph, name, tip)
}
