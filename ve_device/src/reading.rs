//! A live number with its unit.

use egui::{Align2, Response, Sense, TextStyle, Ui, Widget, WidgetInfo, WidgetType, vec2};
use ve_dash::steady_of;
use ve_i18n::t;
use ve_theme::{Tokens, Tone};

/// What stands in for a missing number.
const DASH: &str = "–";

/// A live number and its unit on one line that holds still: digits in the monospace face, aligned right in the widest
/// room they needed, the unit in a column of its own. No value shows a dash and keeps the unit.
///
/// Pass a fixed number of decimals per reading, or the decimal point moves.
pub struct Reading<'a> {
    id_salt: egui::Id,
    value: Option<&'a str>,
    unit: &'a str,
    widest: Option<&'a str>,
    tone: Tone,
}

impl<'a> Reading<'a> {
    /// The formatted number `value` in `unit` (empty: none); its width is remembered under `id_salt`.
    pub fn new(id_salt: impl egui::AsIdSalt, value: Option<&'a str>, unit: &'a str) -> Self {
        Self {
            id_salt: egui::Id::new("ve_device::Reading").with(id_salt),
            value,
            unit,
            widest: None,
            tone: Tone::Neutral,
        }
    }

    /// The longest number to expect (`−120.0`), so the room is there from the first frame.
    pub fn widest(mut self, text: &'a str) -> Self {
        self.widest = Some(text);
        self
    }

    /// The number's tone, for one out of its range.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

impl Widget for Reading<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = Tokens::of_ui(ui);
        let mono = TextStyle::Monospace.resolve(ui.style());
        let body = TextStyle::Body.resolve(ui.style());
        // A real minus is as wide as the digits' plus sign and does not break the line.
        let number = self.value.unwrap_or(DASH).replacen('-', "−", 1);
        let ink = match (self.value, self.tone) {
            (None, _) => t.colors.text_muted,
            (Some(_), Tone::Neutral) => t.colors.text,
            (Some(_), tone) => t.legible(tone.ink(&t), ui.visuals().panel_fill),
        };
        let digits = ui
            .painter()
            .layout_no_wrap(number.clone(), mono.clone(), ink);
        let unit = ui
            .painter()
            .layout_no_wrap(self.unit.to_owned(), body, t.colors.text_muted);
        let expected = self.widest.map_or(0.0, |text| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), mono, ink)
                .size()
                .x
        });
        let digits_width = steady_of(
            ui,
            self.id_salt.with("digits"),
            digits.size().x.max(expected),
        );
        let unit_width = steady_of(ui, self.id_salt.with("unit"), unit.size().x);
        let gap = if self.unit.is_empty() { 0.0 } else { t.space.s };

        let height = digits.size().y.max(unit.size().y);
        let size = vec2(digits_width + gap + unit_width, height);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let spoken = self
            .value
            .map_or_else(|| t!("no-value"), |_| format!("{number} {}", self.unit));
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, spoken.trim_end()));
        if ui.is_rect_visible(rect) {
            let split = rect.left_center() + vec2(digits_width, 0.0);
            let at = Align2::RIGHT_CENTER.anchor_size(split, digits.size());
            ui.painter().galley(at.min, digits, ink);
            let at = Align2::LEFT_CENTER.anchor_size(split + vec2(gap, 0.0), unit.size());
            ui.painter().galley(at.min, unit, t.colors.text_muted);
        }
        response
    }
}
