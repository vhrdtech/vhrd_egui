//! Stat tile: a small label over a big monospace value, for headline numbers
//! that don't need a chart.

use egui::accesskit::Role;
use egui::{Align, Align2, Color32, FontId, Response, Sense, Ui, Vec2, Widget, pos2};

use crate::reading::Reading;
use crate::readout::say;
use crate::steady::{remember, remembered};
use crate::theme::{DARK, Theme};

/// Between the value and its unit, points.
const UNIT_GAP: f32 = 4.0;

/// A small label over a big value: `StatTile::reading("rtt", reading)` for a number, whose digits and unit keep their
/// places; `StatTile::new("nodes online", "3/4")` for a text.
#[must_use = "pass to ui.add() or call .ui(ui)"]
pub struct StatTile {
    label: String,
    value: Shown,
    unit: Option<String>,
    value_color: Option<Color32>,
    min_width: f32,
    steady: bool,
    theme: Theme,
}

enum Shown {
    Text(String),
    Number(Box<Reading>),
}

impl StatTile {
    /// A tile of a text; its [`Self::unit`] stands after it.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self::of(label, Shown::Text(value.into()))
    }

    /// A tile of a number, with its own unit. What it remembers is kept per label within the parent ui.
    pub fn reading(label: impl Into<String>, reading: Reading) -> Self {
        Self::of(label, Shown::Number(Box::new(reading)))
    }

    fn of(label: impl Into<String>, value: Shown) -> Self {
        Self {
            label: label.into(),
            value,
            unit: None,
            value_color: None,
            min_width: 90.0,
            steady: false,
            theme: DARK.clone(),
        }
    }

    /// Unit drawn small after a text (`PCs`); a reading has its own.
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Value color, e.g. a status color for an alarming number. Default: primary text.
    pub fn value_color(mut self, color: Color32) -> Self {
        self.value_color = Some(color);
        self
    }

    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = min_width;
        self
    }

    /// Keep the widest width this tile has had (see [`crate::steady_width`]),
    /// so a live text changing length doesn't move the tiles after it.
    /// Remembered per label within the parent ui. A reading is steady without it.
    pub fn steady(mut self) -> Self {
        self.steady = true;
        self
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
}

impl Widget for StatTile {
    fn ui(self, ui: &mut Ui) -> Response {
        let label_font = FontId::proportional(11.0);
        let value_font = FontId::monospace(22.0);
        let unit_font = FontId::monospace(11.0);
        let id = ui.scope_id().with("ve_dash::StatTile").with(&self.label);
        let written = match &self.value {
            Shown::Text(text) => Err((text.as_str(), self.unit.as_deref().unwrap_or_default())),
            Shown::Number(reading) => Ok(reading.text(ui, id)),
        };
        let (value, unit) = match &written {
            Ok(w) => (w.digits(), w.unit()),
            Err(text) => *text,
        };

        let muted = self.theme.text_muted;
        let color = self.value_color.unwrap_or(self.theme.text);
        let layout = |text: &str, font: &FontId, color| {
            (ui.painter()).layout_no_wrap(text.to_owned(), font.clone(), color)
        };
        let label = layout(&self.label, &label_font, muted);
        let digits = layout(value, &value_font, color);
        let (value_width, unit_width) = match &written {
            Ok(w) => (
                w.number_width(ui, &value_font),
                w.unit_width(ui, &unit_font),
            ),
            Err(_) => (digits.size().x, layout(unit, &unit_font, muted).size().x),
        };

        let mut width = self
            .min_width
            .max(label.size().x)
            .max(value_width + unit_width + UNIT_GAP);
        if self.steady {
            remember(ui, id, width);
            width = remembered(ui, id);
        }
        let top = label.size().y + 2.0;
        let height = top + digits.size().y;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return response;
        }

        ui.painter().galley(rect.left_top(), label, muted);
        let value_pos = pos2(rect.left(), rect.top() + top);
        let end = value_pos.x + value_width;
        match &written {
            Ok(w) => {
                w.paint_digits(ui, pos2(end, value_pos.y), Align::Min, (value_font, color));
            }
            Err(_) => ui.painter().galley(value_pos, digits, color),
        }
        let unit_pos = pos2(end + UNIT_GAP, rect.bottom() - 3.0);
        ui.painter()
            .text(unit_pos, Align2::LEFT_BOTTOM, unit, unit_font, muted);
        let said = match &written {
            Ok(w) => w.to_string(),
            Err(_) => format!("{value} {unit}").trim_end().to_owned(),
        };
        // a label's name would be lost: it is read by its value alone
        say(ui, &response, (Role::Meter, &self.label), said);
        response
    }
}
