//! A clickable chip: text on a rounded background that lights up under the pointer and presses in when
//! clicked, with a pointing-hand cursor and a tooltip. For the small actions of a dashboard's bar (switch the
//! language, flip a colour mode, measure again), where a full button is too heavy and bare text gives no sign
//! that it does something.

use std::sync::Arc;

use egui::{Galley, Response, Sense, TextStyle, Ui, Vec2, WidgetText};

use crate::reading::Reading;
use crate::readout::Columns;
use crate::theme::Theme;

/// A chip showing a text, or a number whose digits and unit keep their places. Check `.clicked()` on the response;
/// the tooltip is attached already.
///
/// ```ignore
/// if ActionChip::new("русский", &theme).hover("Switch the language").show(ui).clicked() {
///     toggle_language();
/// }
/// ```
#[must_use = "call .show(ui)"]
pub struct ActionChip<'a> {
    shown: Shown<'a>,
    theme: &'a Theme,
    hover: String,
    min_width: f32,
    active: bool,
}

enum Shown<'a> {
    Text(WidgetText),
    Number(&'a str, Box<Reading>),
}

impl<'a> ActionChip<'a> {
    /// A chip showing `text`.
    pub fn new(text: impl Into<WidgetText>, theme: &'a Theme) -> Self {
        Self::of(Shown::Text(text.into()), theme)
    }

    /// A chip showing the number `name`, for one that a click copies or opens: what a screen reader calls it, and under
    /// what its place is remembered within the parent ui. It keeps its width without [`Self::min_width`].
    pub fn reading(name: &'a str, reading: Reading, theme: &'a Theme) -> Self {
        Self::of(Shown::Number(name, Box::new(reading)), theme)
    }

    fn of(shown: Shown<'a>, theme: &'a Theme) -> Self {
        Self {
            shown,
            theme,
            hover: String::new(),
            min_width: 0.0,
            active: false,
        }
    }

    /// The tooltip: what the chip does.
    pub fn hover(mut self, hover: impl Into<String>) -> Self {
        self.hover = hover.into();
        self
    }

    /// At least this wide (a learned width from [`crate::steady_of`]).
    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = min_width;
        self
    }

    /// Drawn as switched on, turned round (a mode that is currently active).
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// The width the chip would have, padding included, for [`crate::steady_of`].
    pub fn natural_width(&self, ui: &Ui) -> f32 {
        self.content(ui).size().x + 2.0 * PAD.x
    }

    fn content(&self, ui: &Ui) -> Content<'a> {
        match &self.shown {
            Shown::Text(text) => {
                let wrap = Some(egui::TextWrapMode::Extend);
                let galley = (text.clone()).into_galley(ui, wrap, f32::INFINITY, TextStyle::Body);
                Content::Text(galley)
            }
            Shown::Number(name, reading) => {
                let mut font = TextStyle::Monospace.resolve(ui.style());
                font.size = TextStyle::Body.resolve(ui.style()).size;
                Content::Number(name, Columns::new(ui, (name, reading), font))
            }
        }
    }

    /// Draws it.
    pub fn show(self, ui: &mut Ui) -> Response {
        let content = self.content(ui);
        let width = (content.size().x + 2.0 * PAD.x).max(self.min_width);
        let size = Vec2::new(width, content.size().y + 2.0 * PAD.y);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let name = content.label().to_owned();
        response.widget_info(|| {
            let label = name.as_str();
            let mut info = egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label);
            info.current_text_value = content.value();
            info
        });
        if ui.is_rect_visible(rect) {
            let fill = if self.active {
                Some(self.theme.text)
            } else if response.is_pointer_button_down_on() {
                Some(self.theme.border)
            } else if response.hovered() || response.has_focus() {
                Some(self.theme.border.gamma_multiply(0.6))
            } else {
                None
            };
            let painter = ui.painter();
            if let Some(fill) = fill {
                painter.rect_filled(rect, 4.0, fill);
            }
            if response.hovered() {
                painter.rect_stroke(
                    rect,
                    4.0,
                    egui::Stroke::new(1.0, self.theme.border),
                    egui::StrokeKind::Inside,
                );
            }
            let at = rect.left_center() + Vec2::new(PAD.x, 0.0);
            content.paint(ui, at, self.theme, self.active);
        }
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if self.hover.is_empty() {
            response
        } else {
            ve_theme::Tip::new(name).text(self.hover).show(response)
        }
    }
}

/// A chip's content laid out.
enum Content<'a> {
    Text(Arc<Galley>),
    Number(&'a str, Columns),
}

impl Content<'_> {
    /// What a screen reader calls the chip.
    fn label(&self) -> &str {
        match self {
            Content::Text(galley) => galley.text(),
            Content::Number(name, _) => name,
        }
    }

    fn size(&self) -> Vec2 {
        match self {
            Content::Text(galley) => galley.size(),
            Content::Number(_, columns) => columns.size,
        }
    }

    /// The number as it is read.
    fn value(&self) -> Option<String> {
        match self {
            Content::Text(_) => None,
            Content::Number(_, columns) => Some(columns.text.to_string()),
        }
    }

    /// Draws it from `at`, the middle of its left edge; in the ink of a ground turned round while `active`.
    fn paint(self, ui: &Ui, at: egui::Pos2, theme: &Theme, active: bool) {
        match self {
            Content::Text(galley) => {
                let top = at - Vec2::new(0.0, galley.size().y / 2.0);
                if active {
                    let painter = ui.painter();
                    painter.galley_with_override_text_color(top, galley, theme.panel_bg);
                } else {
                    ui.painter().galley(top, galley, theme.text);
                }
            }
            Content::Number(_, columns) if active => {
                columns.paint(ui, at, theme.panel_bg, theme.panel_bg);
            }
            Content::Number(_, columns) => columns.paint(ui, at, theme.text, theme.text_muted),
        }
    }
}

/// Padding around the text.
const PAD: Vec2 = Vec2::new(5.0, 2.0);
