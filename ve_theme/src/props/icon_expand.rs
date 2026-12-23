//! [`IconExpandButton`] (THM-27): a 24 pt icon button that widens into icon and label on hover or focus.
//!
//! Collapsed it takes 24 × 24 pt in the layout. Hovered or focused it grows to the right (or the left) on a
//! foreground layer, over its neighbours, so nothing moves: the fill runs to `primary` and the label fades in.
//! Times come from [`crate::motion`], so slow and reduced motion apply (reduced shows the end at once).

use egui::{
    Align2, Color32, CornerRadius, CursorIcon, LayerId, Order, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, Widget, WidgetInfo, WidgetText, WidgetType, pos2, vec2,
};

use super::caption_font;
use crate::Tokens;
use crate::icons::{Icon, IconImage};
use crate::motion;

/// Side of the collapsed button, points.
pub const SIDE: f32 = 24.0;
/// Room between the icon square and the label, and after the label, points.
const LABEL_PAD: f32 = 8.0;

/// A square icon button that opens into icon and label when hovered or focused.
///
/// The label is the button's accessible name; collapsed it is not visible, so give a [`tooltip`](Self::tooltip)
/// only for what the label does not say. A disabled button still opens, to show its label, and says why on hover.
///
/// ```ignore
/// if ui.add(IconExpandButton::new(ph::GEAR_SIX, "Settings")).clicked() { /* ... */ }
/// ```
#[must_use = "add it with ui.add()"]
pub struct IconExpandButton {
    icon: Icon,
    label: String,
    tooltip: Option<WidgetText>,
    disabled_because: Option<String>,
    leftwards: bool,
}

impl IconExpandButton {
    /// A button with `icon` that shows `label` when open.
    pub fn new(icon: impl Into<Icon>, label: impl Into<String>) -> Self {
        Self {
            icon: icon.into(),
            label: label.into(),
            tooltip: None,
            disabled_because: None,
            leftwards: false,
        }
    }

    /// Hover text beyond the label.
    pub fn tooltip(mut self, text: impl Into<WidgetText>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Disable the button; `reason` is what hovering says.
    pub fn disabled_because(mut self, reason: impl Into<String>) -> Self {
        self.disabled_because = Some(reason.into());
        self
    }

    /// Open to the left, for a button at the right edge of a toolbar.
    pub fn leftwards(mut self, leftwards: bool) -> Self {
        self.leftwards = leftwards;
        self
    }
}

impl Widget for IconExpandButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = Tokens::of_ui(ui);
        let enabled = self.disabled_because.is_none();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (id, rect) = ui.allocate_space(vec2(SIDE, SIDE));
        let base = ui.interact(rect, id, sense);

        let font = caption_font(&t);
        let galley = ui
            .painter()
            .layout_no_wrap(self.label.clone(), font, Color32::WHITE);
        let open_w = SIDE + galley.size().x + LABEL_PAD;
        let wide_rect = if self.leftwards {
            Rect::from_min_max(pos2(rect.right() - open_w, rect.top()), rect.right_bottom())
        } else {
            Rect::from_min_size(rect.min, vec2(open_w, SIDE))
        };

        // The open part lies over the neighbours: it needs its own hit area on a layer above them.
        let layer = LayerId::new(Order::Foreground, id.with("open"));
        let was_open = ui
            .data(|d| d.get_temp::<bool>(id.with("was_open")))
            .unwrap_or(false);
        let wide = (was_open || base.hovered() || base.has_focus()).then(|| {
            let over = ui.new_child(UiBuilder::new().layer_id(layer).max_rect(wide_rect));
            over.interact(wide_rect, id.with("wide"), sense)
        });
        let hovered = base.hovered() || wide.as_ref().is_some_and(Response::hovered);
        let open = hovered || base.has_focus();
        ui.data_mut(|d| d.insert_temp(id.with("was_open"), open));
        let e = motion::fade(ui, id, open);
        let down = base.is_pointer_button_down_on()
            || wide
                .as_ref()
                .is_some_and(Response::is_pointer_button_down_on);

        let shown = if self.leftwards {
            Rect::from_min_max(
                pos2(rect.right() - (SIDE + (open_w - SIDE) * e), rect.top()),
                rect.right_bottom(),
            )
        } else {
            Rect::from_min_size(rect.min, vec2(SIDE + (open_w - SIDE) * e, SIDE))
        };
        let c = &t.colors;
        let lift = e > 0.0;
        let painter = if lift {
            ui.ctx().layer_painter(layer)
        } else {
            ui.painter().clone()
        };
        let rest = super::control_fill(&t, super::theme_of(ui));
        let (fill, ink, edge) = if enabled {
            // filled, no edge at rest: a step over the raised pane, as the playground's icon buttons
            let mut fill = rest.lerp_to_gamma(c.primary, e);
            if down {
                fill = fill.lerp_to_gamma(c.text, 0.28);
            }
            let ink = c.text.lerp_to_gamma(t.on(c.primary), e);
            let edge = if crate::shows_focus(&base) {
                c.focus
            } else {
                Color32::TRANSPARENT.lerp_to_gamma(c.primary, e)
            };
            (fill, ink, edge)
        } else {
            (rest, c.text_muted.gamma_multiply(0.5), Color32::TRANSPARENT)
        };
        painter.rect(
            shown,
            CornerRadius::same(t.radius.m),
            fill,
            Stroke::new(t.stroke.thin, edge),
            StrokeKind::Inside,
        );
        let icon_rect = if self.leftwards {
            Rect::from_min_size(pos2(shown.right() - SIDE, shown.top()), vec2(SIDE, SIDE))
        } else {
            Rect::from_min_size(shown.min, vec2(SIDE, SIDE))
        };
        IconImage::new(self.icon)
            .ink(ink)
            .paint(&painter, &t, icon_rect);
        if e > 0.0 {
            let label_color = t.on(c.primary).gamma_multiply(e);
            let x = if self.leftwards {
                icon_rect.left() - LABEL_PAD / 2.0
            } else {
                icon_rect.right()
            };
            let align = if self.leftwards {
                Align2::RIGHT_CENTER
            } else {
                Align2::LEFT_CENTER
            };
            painter.text(
                pos2(x, shown.center().y),
                align,
                &self.label,
                caption_font(&t),
                label_color,
            );
        }

        if hovered {
            ui.ctx().set_cursor_icon(if enabled {
                CursorIcon::PointingHand
            } else {
                CursorIcon::NotAllowed
            });
        }
        let label = self.label;
        base.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label.clone()));
        // The open part's response is on the layer above, so it carries the click; its rect stays the slot.
        let mut response = match wide {
            Some(w) => w.with_new_rect(rect),
            None => base,
        };
        let tip = crate::Tip::new(label);
        if let Some(why) = self.disabled_because {
            response = tip.off_because(Some(why)).show(response);
        } else if let Some(text) = self.tooltip {
            response = tip.text(text).show(response);
        }
        response
    }
}

/// The gallery's sub-pane: icon buttons in a row, one at the right edge opening leftwards, one disabled.
pub(crate) fn gallery(ui: &mut Ui, clicks: &mut u32) {
    use crate::icons::ph;
    super::SubPane::new("Icon buttons")
        .summary(format!("{clicks} clicks"))
        .tooltip("Icon buttons that open into icon and label over their neighbours")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (icon, label) in [
                    (ph::GEAR_SIX, "Settings"),
                    (ph::MAGNIFYING_GLASS, "Search"),
                    (ph::DOWNLOAD_SIMPLE, "Download"),
                ] {
                    if ui.add(IconExpandButton::new(icon, label)).clicked() {
                        *clicks += 1;
                    }
                }
                ui.add(
                    IconExpandButton::new(ph::TRASH, "Delete").disabled_because("nothing selected"),
                );
            });
        });
}
