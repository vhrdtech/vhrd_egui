//! [`NotFor`]: what never applies to this kind of thing, named in one line instead of a greyed row each.

use egui::{Label, Margin, Response, RichText, Sense, Ui, WidgetInfo, WidgetType};

use super::look::Look;
use super::panel::SIDE;
use super::say::Say;

/// Between two names.
const DOT: &str = " · ";
/// Room above the line, points; the footer under it has room of its own.
const TOP: i8 = 6;

/// "Not for a series: Channels · Rows · Placed at": one greyed line of names, each saying why on hover and on keyboard
/// focus. Nothing is left out unsaid, and nothing takes a row that never does anything.
#[must_use = "call .show()"]
pub struct NotFor {
    lead: String,
    items: Vec<(String, String)>,
}

impl NotFor {
    /// A line starting with `lead`: "Not for a series:".
    pub fn new(lead: impl Into<String>) -> Self {
        Self {
            lead: lead.into(),
            items: Vec::new(),
        }
    }

    /// Adds `name`, which does not apply because of `why`.
    pub fn item(mut self, name: impl Into<String>, why: impl Into<String>) -> Self {
        self.items.push((name.into(), why.into()));
        self
    }

    /// Draws the line, wrapped; nothing without an item.
    pub fn show(self, ui: &mut Ui) -> Option<Response> {
        if self.items.is_empty() {
            return None;
        }
        let look = Look::of(ui);
        let text = |s: &str| RichText::new(s).font(look.caption_font()).color(look.muted);
        let margin = Margin {
            left: SIDE as i8,
            right: SIDE as i8,
            top: TOP,
            bottom: 0,
        };
        let shown = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                ui.spacing_mut().interact_size.y = 0.0;
                ui.add(Label::new(text(&format!("{} ", self.lead))).selectable(false));
                for (i, (name, why)) in self.items.into_iter().enumerate() {
                    if i > 0 {
                        ui.add(Label::new(text(DOT)).selectable(false));
                    }
                    let label = Label::new(text(&name))
                        .selectable(false)
                        .sense(Sense::focusable_noninteractive());
                    let r = ui.add(label);
                    look.focus_ring(ui.painter(), r.rect, 0, &r);
                    r.widget_info(|| WidgetInfo::labeled(WidgetType::Label, false, &name));
                    let say = Say {
                        tooltip: None,
                        off: Some(why),
                    };
                    say.on(r, &name);
                }
            });
        });
        Some(shown.response)
    }
}
