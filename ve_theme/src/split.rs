//! A resizable split between two areas (CHR-12): side by side or one above the other, the share of the first
//! kept as a ratio in [`SplitState`], so it survives a restart and follows the window as it is resized.
//!
//! The divider is a 1 px `line`; its handle reaches `space.s` to each side. On hover, while dragged and with the
//! keyboard focus it shows the side panel's handle (a `focus` line and a grip) and while dragged the first
//! area's share in a small box. Double click resets to the default ratio; with the handle focused the arrows
//! along the split step by `space.xl`. Each area keeps its minimum size while there is room for both; with less,
//! the room is shared by the ratio.
//!
//! ```ignore
//! Split::vertical("review")
//!     .names("Frames", "Timeline")
//!     .default_ratio(0.4)
//!     .show(ui, &mut state.split, |ui| frames(ui), |ui| timeline(ui));
//! ```

use egui::{
    CursorIcon, Id, Key, LayerId, Order, Pos2, Rect, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::Tokens;
use crate::panel::paint::{fill, mono_font, text_in};

/// Which way the two areas sit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitAxis {
    /// Side by side, the first on the left; the divider is vertical.
    Horizontal,
    /// One above the other, the first on top; the divider is horizontal.
    Vertical,
}

/// What a split keeps: the first area's share of the room. Serde with the `serde` feature.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SplitState {
    /// The first area's share, 0 to 1; `None` (or a stored `NaN`) for the split's default.
    pub ratio: Option<f32>,
}

impl SplitState {
    /// The share in force: the stored one when it is a number, else `default`; within 0 to 1.
    pub fn ratio_or(&self, default: f32) -> f32 {
        self.ratio
            .filter(|r| r.is_finite())
            .unwrap_or(default)
            .clamp(0.0, 1.0)
    }
}

/// What happened to a split this frame.
#[derive(Clone, Copy, Debug)]
pub struct SplitResponse {
    /// The first area.
    pub first: Rect,
    /// The second area.
    pub second: Rect,
    /// The handle, the divider and the room either side of it that takes the pointer.
    pub handle: Rect,
    /// The ratio changed this frame (a drag, a key, a reset).
    pub changed: bool,
}

/// A split between two areas; build it each frame and [`Split::show`] it in the room it should fill.
pub struct Split {
    id: Id,
    axis: SplitAxis,
    default_ratio: f32,
    min: Option<[f32; 2]>,
    names: [String; 2],
}

impl Split {
    /// Two areas side by side, the first on the left.
    pub fn horizontal(id_salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self::new(id_salt, SplitAxis::Horizontal)
    }

    /// Two areas one above the other, the first on top.
    pub fn vertical(id_salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self::new(id_salt, SplitAxis::Vertical)
    }

    /// A split along `axis`; half and half by default, each area at least `Chrome::panel_header` twice.
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, axis: SplitAxis) -> Self {
        Self {
            id: Id::unique(("ve_theme::split", id_salt)),
            axis,
            default_ratio: 0.5,
            min: None,
            names: ["first area".to_owned(), "second area".to_owned()],
        }
    }

    /// The first area's share before the person moves the divider, and after a double click (0 to 1).
    pub fn default_ratio(mut self, ratio: f32) -> Self {
        self.default_ratio = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.5
        };
        self
    }

    /// The smallest each area may be along the split, points.
    pub fn min_sizes(mut self, first: f32, second: f32) -> Self {
        self.min = Some([first.max(0.0), second.max(0.0)]);
        self
    }

    /// What the two areas are, for the handle's accessible name ("Resize Frames and Timeline").
    pub fn names(mut self, first: impl Into<String>, second: impl Into<String>) -> Self {
        self.names = [first.into(), second.into()];
        self
    }

    /// Fill the room `ui` has left with the two areas, `first` and `second` drawn in their own child `Ui`s,
    /// clipped to their rectangles.
    pub fn show(
        self,
        ui: &mut Ui,
        state: &mut SplitState,
        first: impl FnOnce(&mut Ui),
        second: impl FnOnce(&mut Ui),
    ) -> SplitResponse {
        let t = Tokens::of_ui(ui);
        let room = ui.available_rect_before_wrap();
        let ppp = ui.ctx().pixels_per_point();
        let thin = t.stroke.thin;
        let along = |r: Rect| match self.axis {
            SplitAxis::Horizontal => r.width(),
            SplitAxis::Vertical => r.height(),
        };
        let start = match self.axis {
            SplitAxis::Horizontal => room.left(),
            SplitAxis::Vertical => room.top(),
        };
        let length = (along(room) - thin).max(0.0);
        let min = self.min.unwrap_or([t.chrome.panel_header * 2.0; 2]);
        let mut ratio = state.ratio_or(self.default_ratio);
        let at = |ratio: f32| {
            let first = place(ratio, length, min);
            ((start + first) * ppp).round() / ppp
        };
        let mut divider = at(ratio);

        let (first_rect, line, second_rect) = self.areas(room, divider, thin);
        let mut child = |rect: Rect, salt: &str, add: Box<dyn FnOnce(&mut Ui) + '_>| {
            let mut c = ui.new_child(
                UiBuilder::new()
                    .id_salt(self.id.with(salt))
                    .max_rect(rect)
                    .layout(*ui.layout()),
            );
            c.set_clip_rect(rect.intersect(ui.clip_rect()));
            add(&mut c);
        };
        child(first_rect, "first", Box::new(first));
        child(second_rect, "second", Box::new(second));
        fill(ui.painter(), line, 0, t.colors.line);

        // The handle after the areas, so it wins the pointer over what they put near the divider.
        let reach = t.space.s;
        let handle = match self.axis {
            SplitAxis::Horizontal => {
                Rect::from_x_y_ranges(divider - reach..=divider + thin + reach, room.y_range())
            }
            SplitAxis::Vertical => {
                Rect::from_x_y_ranges(room.x_range(), divider - reach..=divider + thin + reach)
            }
        };
        let hid = self.id.with("handle");
        let cursor = match self.axis {
            SplitAxis::Horizontal => CursorIcon::ResizeColumn,
            SplitAxis::Vertical => CursorIcon::ResizeRow,
        };
        let (back, forth, arrows) = match self.axis {
            SplitAxis::Horizontal => (Key::ArrowLeft, Key::ArrowRight, "← →"),
            SplitAxis::Vertical => (Key::ArrowUp, Key::ArrowDown, "↑ ↓"),
        };
        let r = ui
            .interact(handle, hid, Sense::click_and_drag())
            .on_hover_cursor(cursor)
            .on_hover_text(format!(
                "Drag to share the room between {} and {}; double click resets; {arrows} step",
                self.names[0], self.names[1]
            ));
        let name = format!("Resize {} and {}", self.names[0], self.names[1]);
        r.widget_info(|| WidgetInfo::slider(true, f64::from(ratio), &name));

        let before = ratio;
        let grab_id = hid.with("grab");
        if r.drag_started() {
            // Where on the handle the press was: the divider keeps that distance to the pointer.
            let grab = ui
                .input(|i| i.pointer.press_origin())
                .map_or(0.0, |p| coord(self.axis, p) - divider);
            ui.data_mut(|d| d.insert_temp(grab_id, grab));
        }
        let double = r.contains_pointer()
            && ui.input(|i| {
                i.pointer
                    .button_double_clicked(egui::PointerButton::Primary)
            });
        if double {
            state.ratio = None;
            ratio = self.default_ratio;
        } else if r.dragged()
            && length > 0.0
            && let Some(p) = r.interact_pointer_pos()
        {
            let grab = ui.data(|d| d.get_temp::<f32>(grab_id)).unwrap_or(0.0);
            let first = place((coord(self.axis, p) - grab - start) / length, length, min);
            ratio = first / length;
            state.ratio = Some(ratio);
        }
        if r.drag_stopped() {
            ui.data_mut(|d| d.remove_temp::<f32>(grab_id));
        }
        if r.has_focus() && length > 0.0 {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    r.id,
                    egui::EventFilter {
                        horizontal_arrows: self.axis == SplitAxis::Horizontal,
                        vertical_arrows: self.axis == SplitAxis::Vertical,
                        ..Default::default()
                    },
                );
            });
            let step = t.space.xl;
            let first = place(ratio, length, min);
            let moved = ui.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, forth) {
                    Some(first + step)
                } else if i.consume_key(egui::Modifiers::NONE, back) {
                    Some(first - step)
                } else {
                    None
                }
            });
            if let Some(first) = moved {
                ratio = place(first / length, length, min) / length;
                state.ratio = Some(ratio);
            }
        }
        let changed = ratio != before || double;
        if changed {
            divider = at(ratio);
            ui.ctx().request_repaint();
        }
        if r.hovered() || r.dragged() || r.has_focus() {
            self.paint_handle(ui, &t, room, divider);
        }
        if r.dragged() {
            let p = r.interact_pointer_pos().unwrap_or(handle.center());
            readout(ui, &t, hid, p, format!("{:.0} %", ratio * 100.0));
        }
        ui.advance_cursor_after_rect(room);
        let (first, _, second) = self.areas(room, divider, thin);
        SplitResponse {
            first,
            second,
            handle,
            changed,
        }
    }

    /// The first area, the divider's line and the second area for a divider at `divider`.
    fn areas(&self, room: Rect, divider: f32, thin: f32) -> (Rect, Rect, Rect) {
        match self.axis {
            SplitAxis::Horizontal => (
                Rect::from_x_y_ranges(room.left()..=divider, room.y_range()),
                Rect::from_x_y_ranges(divider..=divider + thin, room.y_range()),
                Rect::from_x_y_ranges(divider + thin..=room.right(), room.y_range()),
            ),
            SplitAxis::Vertical => (
                Rect::from_x_y_ranges(room.x_range(), room.top()..=divider),
                Rect::from_x_y_ranges(room.x_range(), divider..=divider + thin),
                Rect::from_x_y_ranges(room.x_range(), divider + thin..=room.bottom()),
            ),
        }
    }

    /// The side panel's handle look: a `focus` line `stroke.thick + stroke.thin` wide centred on the divider,
    /// and a grip.
    fn paint_handle(&self, ui: &Ui, t: &Tokens, room: Rect, divider: f32) {
        let w = t.stroke.thick + t.stroke.thin;
        let p = ui
            .ctx()
            .layer_painter(LayerId::new(Order::Foreground, self.id.with("handle look")));
        let mid = divider + t.stroke.thin * 0.5;
        let (line, grip) = match self.axis {
            SplitAxis::Horizontal => (
                Rect::from_x_y_ranges(mid - w * 0.5..=mid + w * 0.5, room.y_range()),
                Rect::from_center_size(
                    pos2(mid, room.center().y),
                    vec2(t.space.s + t.stroke.thick, t.space.xxl),
                ),
            ),
            SplitAxis::Vertical => (
                Rect::from_x_y_ranges(room.x_range(), mid - w * 0.5..=mid + w * 0.5),
                Rect::from_center_size(
                    pos2(room.center().x, mid),
                    vec2(t.space.xxl, t.space.s + t.stroke.thick),
                ),
            ),
        };
        let p = p.with_clip_rect(room);
        fill(&p, line, 0, t.colors.focus);
        fill(&p, grip, t.radius.s, t.colors.focus);
    }
}

/// The pointer's coordinate along the split.
fn coord(axis: SplitAxis, p: Pos2) -> f32 {
    match axis {
        SplitAxis::Horizontal => p.x,
        SplitAxis::Vertical => p.y,
    }
}

/// The first area's length for `ratio` of `length`: each area keeps its minimum while both fit; with less room
/// than both minimums the room is shared by the minimums' proportion.
fn place(ratio: f32, length: f32, min: [f32; 2]) -> f32 {
    let ratio = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let want = ratio * length;
    let total = min[0] + min[1];
    if total >= length {
        return if total > 0.0 {
            length * min[0] / total
        } else {
            want
        };
    }
    want.clamp(min[0], length - min[1])
}

/// The share while dragging, in a small box beside the pointer.
fn readout(ui: &Ui, t: &Tokens, id: Id, at: Pos2, text: String) {
    let p = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, id));
    let g = p.layout_no_wrap(text, mono_font(t), t.colors.text);
    let size = g.size() + vec2(t.space.m * 2.0, t.space.s * 2.0);
    let rect = Rect::from_min_size(at + vec2(t.space.m, t.space.m), size);
    fill(&p, rect, t.radius.m, t.colors.line_strong);
    fill(
        &p,
        rect.shrink(t.stroke.thin),
        t.radius.m,
        t.colors.surface_raised,
    );
    text_in(&p, rect, g.text(), mono_font(t), t.colors.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_keeps_both_minimums_while_they_fit() {
        assert_eq!(place(0.5, 1000.0, [100.0, 100.0]), 500.0);
        assert_eq!(place(0.01, 1000.0, [100.0, 100.0]), 100.0);
        assert_eq!(place(0.99, 1000.0, [100.0, 200.0]), 800.0);
    }

    #[test]
    fn place_shares_too_little_room_by_the_minimums() {
        assert_eq!(place(0.9, 150.0, [100.0, 200.0]), 50.0);
        assert_eq!(place(0.5, 0.0, [100.0, 100.0]), 0.0);
    }

    #[test]
    fn a_stored_nan_is_the_default() {
        let s = SplitState {
            ratio: Some(f32::NAN),
        };
        assert_eq!(s.ratio_or(0.3), 0.3);
        assert_eq!(place(f32::NAN, 100.0, [0.0, 0.0]), 50.0);
        assert_eq!(SplitState { ratio: Some(7.0) }.ratio_or(0.3), 1.0);
    }
}
