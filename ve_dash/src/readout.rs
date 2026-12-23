//! A live number in a line of text or a bar.

use egui::accesskit::Role;
use egui::{
    Align, Align2, Color32, FontId, Response, Sense, TextStyle, Ui, Vec2, Widget, WidgetInfo,
    WidgetType, vec2,
};

use crate::reading::Reading;

/// Between the digits and the unit, as a share of a digit's width.
const UNIT_GAP: f32 = 0.6;

/// A number with its unit, each in a column of its own: digits that come and go, a sign, another prefix and no value at
/// all move nothing beside it.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, amps: Option<f64>) {
/// use exact_units::Unit as _;
/// use exact_units::format::{Decimals, Field};
/// use exact_units::units::Ampere;
/// use ve_dash::{Reading, Readout};
///
/// const CURRENT: Field = Field::live(Decimals::significant(4));
/// let reading = Reading::new(CURRENT, amps, Ampere::EXPR).range(-2.0, 2.0);
/// ui.add(Readout::new("phase current", reading));
/// # }
/// ```
#[must_use = "add it with ui.add"]
pub struct Readout<'a> {
    name: &'a str,
    reading: Reading,
    size: Option<f32>,
    color: Option<Color32>,
}

impl<'a> Readout<'a> {
    /// The number `name`: what a screen reader calls it, and under what its place is remembered within the parent ui.
    pub fn new(name: &'a str, reading: Reading) -> Self {
        Self {
            name,
            reading,
            size: None,
            color: None,
        }
    }

    /// The size of its text, points; that of the ui's monospace text by default.
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// The colour of the digits; that of the ui's text by default. The unit stays quiet.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
}

impl Widget for Readout<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let mut font = TextStyle::Monospace.resolve(ui.style());
        font.size = self.size.unwrap_or(font.size);
        let columns = Columns::new(ui, (self.name, &self.reading), font);
        let (rect, response) = ui.allocate_exact_size(columns.size, Sense::hover());
        if ui.is_rect_visible(rect) {
            let color = self.color.unwrap_or(ui.visuals().text_color());
            columns.paint(
                ui,
                rect.left_center(),
                color,
                ui.visuals().weak_text_color(),
            );
        }
        say(
            ui,
            &response,
            (Role::Meter, self.name),
            columns.text.to_string(),
        );
        response
    }
}

/// A reading in one line, both parts in one font.
pub(crate) struct Columns {
    pub text: crate::ReadingText,
    pub size: Vec2,
    number_width: f32,
    gap: f32,
    font: FontId,
}

impl Columns {
    /// The columns of the reading `name` within `ui`.
    pub fn new(ui: &Ui, (name, reading): (&str, &Reading), font: FontId) -> Self {
        let text = reading.text(ui, ui.id().with("ve_dash::Readout").with(name));
        let number_width = text.number_width(ui, &font);
        let unit_width = text.unit_width(ui, &font);
        let (digit, height) = ui.fonts_mut(|f| (f.glyph_width(&font, '0'), f.row_height(&font)));
        let gap = if unit_width > 0.0 {
            digit * UNIT_GAP
        } else {
            0.0
        };
        Self {
            size: vec2(number_width + gap + unit_width, height),
            text,
            number_width,
            gap,
            font,
        }
    }

    /// Draws them from `at`, the middle of the left edge.
    pub fn paint(&self, ui: &Ui, at: egui::Pos2, color: Color32, unit_color: Color32) {
        let end = at + vec2(self.number_width, 0.0);
        self.text
            .paint_digits(ui, end, Align::Center, (self.font.clone(), color));
        let unit = end + vec2(self.gap, 0.0);
        ui.painter().text(
            unit,
            Align2::LEFT_CENTER,
            self.text.unit(),
            self.font.clone(),
            unit_color,
        );
    }
}

/// Names a painted value for a screen reader: `name`, and `value` as it is read.
pub(crate) fn say(ui: &Ui, response: &Response, (role, name): (Role, &str), value: String) {
    // egui gives only what takes a click its place in the tree; a painted value has one too
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Other, ui.is_enabled(), name));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(role);
        node.set_label(name);
        node.set_value(value);
    });
}
