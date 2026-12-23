//! [`DigitsPicker`]: how many significant digits to show, picked on the number itself.

use std::ops::RangeInclusive;

use egui::{
    Align2, Color32, Rect, Response, Sense, StrokeKind, Ui, Vec2, Widget, WidgetInfo, pos2, vec2,
};

use super::look::Look;
use super::say::{Say, says};
use super::steps::{STEP_BUTTON, Step, arrow_steps, step_button, step_index};

const HEIGHT: f32 = 24.0;
/// Width of one character, points.
const CELL: f32 = 9.0;
/// Between the buttons and the number, points.
const GAP: f32 = 6.0;
/// The significant digits an `f64` can need.
pub const SIGNIFICANT_DIGITS_MAX: usize = 17;

/// A sample value whose digits are picked: a click on a digit ends the number there, − and + and the arrow keys move
/// the end by one. The last shown digit stands on the primary bar; the one after it, in the second colour, is the digit
/// a closer look adds (a cursor's readout).
#[must_use = "pass it to ui.add()"]
pub struct DigitsPicker<'a> {
    name: String,
    digits: &'a mut usize,
    sample: String,
    range: RangeInclusive<usize>,
    say: Say,
}

impl<'a> DigitsPicker<'a> {
    /// `digits` significant digits of `sample` ("3.30127"), called `name` by assistive tools.
    pub fn new(name: impl Into<String>, digits: &'a mut usize, sample: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            digits,
            sample: sample.into(),
            range: 1..=SIGNIFICANT_DIGITS_MAX,
            say: Say::default(),
        }
    }

    /// The least and the most digits to choose; 1 to 17 unless set.
    pub fn range(mut self, range: RangeInclusive<usize>) -> Self {
        self.range = range;
        self
    }

    says!();
}

/// Each character of a number with its place among the significant digits, from 1; `None` for a sign, a point and
/// leading zeros. A place counts what comes before it: a point has the place of the digit it follows, as `shown_from`.
struct Character {
    text: char,
    place: Option<usize>,
    /// The digits to show for this character to show.
    shown_from: usize,
}

fn characters(sample: &str) -> Vec<Character> {
    let mut seen = 0;
    sample
        .chars()
        .map(|text| {
            let significant = text.is_ascii_digit() && (seen > 0 || text != '0');
            if significant {
                seen += 1;
            }
            Character {
                text,
                place: significant.then_some(seen),
                // A point shows once a digit after it does.
                shown_from: if significant || seen == 0 {
                    seen
                } else {
                    seen + 1
                },
            }
        })
        .collect()
}

impl Widget for DigitsPicker<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let (id, rect) = ui.allocate_space(vec2(ui.available_width(), HEIGHT));
        let button = Vec2::splat(STEP_BUTTON);
        let y = rect.center().y - STEP_BUTTON * 0.5;
        let less = Rect::from_min_size(pos2(rect.left(), y), button);
        let more = Rect::from_min_size(pos2(rect.right() - STEP_BUTTON, y), button);
        let field = rect.shrink2(vec2(STEP_BUTTON + GAP, 0.0));
        let mut part = self.say.place(ui, field, id, Sense::click());
        let (low, high) = (*self.range.start(), *self.range.end());
        let before = *self.digits;
        let mut digits = before.max(low).min(high);

        let characters = characters(&self.sample);
        let first = field.center().x - characters.len() as f32 * CELL * 0.5;
        let cell = |i: usize| {
            let min = pos2(first + i as f32 * CELL, field.top());
            Rect::from_min_size(min, vec2(CELL, field.height()))
        };
        let pointed = part
            .r
            .hover_pos()
            .and_then(|pos| (0..characters.len()).find(|&i| cell(i).contains(pos)))
            .and_then(|i| characters[i].place);
        if part.on {
            if part.r.clicked() {
                part.r.request_focus();
                digits = pointed.unwrap_or(digits);
            }
            digits = step_index(digits, arrow_steps(ui, &part.r), high.saturating_add(1));
        }
        let ends = [!part.on || digits <= low, !part.on || digits >= high];
        if step_button(ui, less, id.with("less"), (Step::Less, &self.name), ends[0]) {
            digits -= 1;
        }
        if step_button(ui, more, id.with("more"), (Step::More, &self.name), ends[1]) {
            digits += 1;
        }
        digits = digits.max(low).min(high);
        if digits != before {
            *self.digits = digits;
            part.r.mark_changed();
        }

        let p = part
            .painter
            .with_clip_rect(part.painter.clip_rect().intersect(field));
        let radius = egui::CornerRadius {
            nw: look.tokens.radius.m,
            ne: look.tokens.radius.m,
            ..egui::CornerRadius::ZERO
        };
        p.rect(
            field,
            radius,
            look.well,
            look.thin(look.line),
            StrokeKind::Inside,
        );
        look.paint_edge(&p, field, look.line);
        let font = look.mono_font(look.tokens.type_scale.body.size);
        for (i, character) in characters.iter().enumerate() {
            let at = cell(i);
            let (ink, bar) = ink_of(character, digits, &look);
            let hot = part.on && character.place.is_some() && character.place == pointed;
            let ink = if hot { look.ink } else { ink };
            p.text(
                at.center(),
                Align2::CENTER_CENTER,
                character.text,
                font.clone(),
                ink,
            );
            if let Some(bar) = bar {
                look.paint_edge(&p, at, bar);
            }
        }
        look.focus_ring(&p, field, 0, &part.r);
        part.r
            .widget_info(|| WidgetInfo::slider(part.on, digits as f64, &self.name));
        self.say.on(part.r, &self.name)
    }
}

/// The ink of a character with `digits` shown, and the bar under it.
fn ink_of(c: &Character, digits: usize, look: &Look) -> (Color32, Option<Color32>) {
    if c.place == Some(digits) {
        (look.ink, Some(look.primary))
    } else if c.place == Some(digits + 1) {
        (look.second, Some(look.second))
    } else if c.shown_from <= digits {
        (look.ink, None)
    } else {
        (look.faint, None)
    }
}

#[cfg(test)]
mod tests {
    use super::characters;

    /// Leading zeros, the sign and the point are no significant digits; a zero after the first digit is.
    #[test]
    fn significant_digits_start_at_the_first_that_is_not_zero() {
        let places = |s: &str| characters(s).iter().map(|c| c.place).collect::<Vec<_>>();
        assert_eq!(places("3.30"), [Some(1), None, Some(2), Some(3)]);
        assert_eq!(places("-0.05"), [None, None, None, None, Some(1)]);
        assert_eq!(places("0"), [None]);
    }

    /// The point shows with the first digit after it, not with the one before.
    #[test]
    fn a_point_shows_with_the_digit_after_it() {
        let shown: Vec<_> = characters("12.5").iter().map(|c| c.shown_from).collect();
        assert_eq!(shown, [1, 2, 3, 3]);
    }
}
