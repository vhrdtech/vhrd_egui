//! Text to its last line: rows that wrap, of which only those in sight are painted.

use std::ops::Range;
use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Galley, Rect, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use ve_i18n::t;
use ve_theme::{Tip, Tokens, shows_focus};
use vhrd_report::{Field, visible_line, visible_text};

/// Lines of a text that are laid out as one row, so that a text of line breaks alone makes few rows.
const LINES_PER_ROW: usize = 32;

/// How much of its colour a line keeps that was taken out.
const TAKEN_OUT_OPACITY: f32 = 0.55;

/// One row: a line, a block of a text's lines, or a named value.
struct Row {
    /// Before the text and muted, empty for none.
    name: String,
    text: String,
    /// The person took it out of the report.
    is_out: bool,
}

/// What a click on a row does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Click {
    /// Nothing: the rows are only read.
    Nothing,
    /// It takes the row out, and the next one brings it back.
    TakesOut,
}

/// What the tops of the rows were measured for.
#[derive(Clone, PartialEq)]
struct Measure {
    width: f32,
    pixels_per_point: f32,
    font: FontId,
}

/// The rows of one part.
pub(crate) struct Rows {
    rows: Vec<Row>,
    /// Where each row starts, and at last where they end; for this [`Measure`].
    tops: Vec<f32>,
    measured: Option<Measure>,
}

impl Rows {
    fn new(rows: impl Iterator<Item = (String, String)>) -> Self {
        Self {
            rows: rows
                .map(|(name, text)| Row {
                    name,
                    text,
                    is_out: false,
                })
                .collect(),
            tops: Vec::new(),
            measured: None,
        }
    }

    /// A text with its line breaks, its hidden characters visible.
    pub(crate) fn of_text(text: &str) -> Self {
        let shown = visible_text(text);
        let lines: Vec<&str> = shown.split('\n').collect();
        Self::new(
            lines
                .chunks(LINES_PER_ROW)
                .map(|block| (String::new(), block.join("\n"))),
        )
    }

    /// A row per line, its hidden characters visible.
    pub(crate) fn of_lines(lines: &[String]) -> Self {
        Self::new(
            lines
                .iter()
                .map(|line| (String::new(), visible_line(line).into_owned())),
        )
    }

    /// A row per named value, its hidden characters visible.
    pub(crate) fn of_fields(fields: &[Field]) -> Self {
        Self::new(fields.iter().map(|field| {
            (
                format!("{}: ", visible_line(&field.name)),
                visible_line(&field.value).into_owned(),
            )
        }))
    }

    pub(crate) fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether row `index` was taken out.
    pub(crate) fn is_out(&self, index: usize) -> bool {
        self.rows.get(index).is_some_and(|row| row.is_out)
    }

    /// How many rows were taken out.
    pub(crate) fn out_count(&self) -> usize {
        self.rows.iter().filter(|row| row.is_out).count()
    }

    /// Everything as it is shown.
    pub(crate) fn text(&self) -> String {
        let mut text = String::new();
        for row in &self.rows {
            text.push_str(&row.name);
            text.push_str(&row.text);
            text.push('\n');
        }
        text
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, click: Click) {
        let t = Tokens::of_ui(ui);
        egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .corner_radius(t.radius.s)
            .inner_margin(t.space.s)
            .show(ui, |ui| {
                let measure = Measure {
                    width: ui.available_width(),
                    pixels_per_point: ui.pixels_per_point(),
                    font: t.type_scale.monospace.font_id(),
                };
                if self.measured.as_ref() != Some(&measure) {
                    self.measure(ui, &t, measure);
                }
                let height = self.tops.last().copied().unwrap_or(0.0);
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                for index in self.in_sight(ui.clip_rect(), rect.top()) {
                    let row_rect = Rect::from_min_max(
                        pos2(rect.left(), rect.top() + self.tops[index]),
                        pos2(rect.right(), rect.top() + self.tops[index + 1]),
                    );
                    self.row(ui, &t, index, row_rect, click);
                }
            });
    }

    fn measure(&mut self, ui: &Ui, t: &Tokens, measure: Measure) {
        self.tops.clear();
        self.tops.push(0.0);
        let mut top = 0.0;
        for row in &self.rows {
            top += row.galley(ui, t, &measure).size().y;
            self.tops.push(top);
        }
        self.measured = Some(measure);
    }

    /// The rows in `clip`, and one on each side for the keyboard to go on to.
    fn in_sight(&self, clip: Rect, top: f32) -> Range<usize> {
        let first = self
            .tops
            .partition_point(|&row| top + row <= clip.top())
            .saturating_sub(2);
        let end = self.tops.partition_point(|&row| top + row < clip.bottom()) + 1;
        first..end.min(self.rows.len())
    }

    fn row(&mut self, ui: &mut Ui, t: &Tokens, index: usize, rect: Rect, click: Click) {
        let (Some(row), Some(measure)) = (self.rows.get_mut(index), &self.measured) else {
            return;
        };
        let sense = match click {
            Click::Nothing => Sense::hover(),
            Click::TakesOut => Sense::click(),
        };
        let response = ui.interact(rect, ui.scope_id().with(("row", index)), sense);
        if response.clicked() {
            row.is_out = !row.is_out;
        }
        let painter = ui.painter();
        if click == Click::TakesOut {
            if response.hovered() {
                painter.rect_filled(rect, t.radius.s, ui.visuals().widgets.hovered.weak_bg_fill);
            }
            if shows_focus(&response) {
                painter.rect_stroke(
                    rect,
                    t.radius.s,
                    Stroke::new(t.stroke.medium, t.colors.focus),
                    egui::StrokeKind::Inside,
                );
            }
        }
        painter.galley(rect.min, row.galley(ui, t, measure), t.colors.text);
        if response.gained_focus() {
            ui.scroll_to_rect(rect, None);
        }
        let name = format!("{}{}", row.name, row.text);
        let is_out = row.is_out;
        let enabled = ui.is_enabled();
        match click {
            Click::Nothing => {
                response.widget_info(|| WidgetInfo::labeled(Role::Label, enabled, name.as_str()))
            }
            Click::TakesOut => {
                response.widget_info(|| {
                    WidgetInfo::selected(Role::CheckBox, enabled, !is_out, name.as_str())
                });
                let (title, does) = if is_out {
                    (t!("line-out"), t!("line-out.tooltip"))
                } else {
                    (t!("line-in"), t!("line-in.tooltip"))
                };
                Tip::new(title).text(does).show(response);
            }
        }
    }
}

impl Row {
    fn galley(&self, ui: &Ui, t: &Tokens, measure: &Measure) -> Arc<Galley> {
        let format = |color: Color32| {
            let color = if self.is_out {
                color.gamma_multiply(TAKEN_OUT_OPACITY)
            } else {
                color
            };
            TextFormat {
                strikethrough: if self.is_out {
                    Stroke::new(t.stroke.thin, color)
                } else {
                    Stroke::NONE
                },
                ..TextFormat::simple(measure.font.clone(), color)
            }
        };
        let mut job = LayoutJob::default();
        job.wrap.max_width = measure.width;
        job.append(&self.name, 0.0, format(t.colors.text_muted));
        job.append(&self.text, 0.0, format(t.colors.text));
        ui.painter().layout_job(job)
    }
}
