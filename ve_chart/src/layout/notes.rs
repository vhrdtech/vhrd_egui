//! The foot of a chart: lines of plain text under its panes.

use super::{Canvas, Layout};
use crate::chart::Chart;
use crate::scene::{Form, Ink, LeftOut, Part, Text};

/// The size of the text beside the font of the chart, and the height of a row beside its size.
const SIZE: f32 = 0.9;
const ROW: f32 = 1.4;
/// The most of the picture's height that the foot takes; what is over is noted as left out.
const SHARE_MAX: f32 = 0.4;

/// The edge of the picture that stays free.
pub(super) fn pad(canvas: &Canvas<'_>) -> f32 {
    canvas.font * 0.6
}

impl Layout {
    /// Writes the notes at the foot. Gives how high they are.
    pub(super) fn notes(&mut self, chart: &Chart, canvas: &Canvas<'_>) -> f32 {
        if chart.notes.is_empty() {
            return 0.0;
        }
        let (pad, size) = (pad(canvas), canvas.font * SIZE);
        let row = size * ROW;
        let width = canvas.size[0] - 2.0 * pad;
        let most = (canvas.size[1] * SHARE_MAX / row) as usize;
        let from = self.scene.shapes.len();
        let mut count = 0;
        for (at, note) in chart.notes.iter().enumerate() {
            let mut rest = note.trim_end();
            loop {
                if count == most {
                    let or = LeftOut {
                        pane: 0,
                        part: Part::Note,
                        row: Some(at),
                    };
                    self.scene.left_out.push(or);
                    break;
                }
                let (line, after) = split(rest, width, |t| canvas.measure.width(t, size));
                let line_width = canvas.measure.width(line, size);
                let run = self.scene.add_text(line);
                let text = Text {
                    // from the top of the foot, whose height is known at the end
                    at: [pad + line_width / 2.0, (count as f32 + 0.5) * row],
                    run,
                    size,
                    width: line_width,
                    ink: Ink::Text,
                    halo: false,
                };
                self.scene.add(0, Part::Note, Form::Text(text));
                count += 1;
                rest = after;
                if rest.is_empty() {
                    break;
                }
            }
        }
        let height = count as f32 * row;
        let top = canvas.size[1] - pad - height;
        for shape in &mut self.scene.shapes[from..] {
            if let Form::Text(text) = &mut shape.form {
                text.at[1] += top;
                self.taken.text(text.rect());
            }
        }
        height + pad
    }
}

/// The words of `text` that `width` holds, and what is left. A word longer than that is cut.
pub(super) fn split(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> (&str, &str) {
    if measure(text) <= width {
        return (text, "");
    }
    let mut end = 0;
    for (at, _) in text.match_indices(' ') {
        if measure(&text[..at]) > width {
            break;
        }
        end = at;
    }
    if end == 0 {
        let ends = text.char_indices().map(|(i, c)| i + c.len_utf8());
        end = ends
            .clone()
            .take_while(|i| measure(&text[..*i]) <= width)
            .last()
            .or_else(|| ends.clone().next())
            .unwrap_or(text.len());
    }
    (text[..end].trim_end(), text[end..].trim_start())
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn a_note_breaks_between_words_and_never_loses_one() {
        let measure = |t: &str| t.chars().count() as f32;
        assert_eq!(split("one two three", 8.0, measure), ("one two", "three"));
        assert_eq!(split("one", 8.0, measure), ("one", ""));
        assert_eq!(split("µµµµµµ two", 4.0, measure), ("µµµµ", "µµ two"));
        assert_eq!(split("µµ", 0.0, measure), ("µ", "µ"));
    }
}
