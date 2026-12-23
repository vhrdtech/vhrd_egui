//! The painter: grounds, text, cursor, selection and chips of a snapshot (TERM-2).

use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat};
use egui::{Align2, Color32, Galley, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use ve_theme::{Tokens, UiExt as _};

use crate::boxes;
use crate::fonts::Font;
use crate::links::{Links, Target};
use crate::snapshot::{At, Cell, Cursor, CursorShape, Ink, Row, Snapshot};

/// What the painter keeps between frames.
#[derive(Debug, Default)]
pub(crate) struct Paint {
    /// Per visible row, the row it was laid out from and its text.
    rows: Vec<(Arc<Row>, Arc<Galley>)>,
    /// What the kept texts were laid out with; another font or theme lays them out again.
    kept_for: Option<(Font, Color32)>,
}

/// What a frame shows beside the snapshot.
pub(crate) struct Frame<'a> {
    /// The top left of the screen.
    pub(crate) origin: Pos2,
    /// The font and the cell.
    pub(crate) font: &'a Font,
    /// Whether the terminal has the keyboard: the cursor is full, otherwise an outline.
    pub(crate) has_focus: bool,
    /// Text the person composes with an input method, drawn at the cursor.
    pub(crate) composing: &'a str,
    /// The app's names for its links.
    pub(crate) links: &'a dyn Links,
}

impl Frame<'_> {
    /// The rectangle of the `width` cells from `at` on.
    pub(crate) fn cell(&self, at: At, width: u8) -> Rect {
        let cell = self.font.cell;
        let corner = vec2(f32::from(at.column) * cell.x, f32::from(at.row) * cell.y);
        Rect::from_min_size(
            self.origin + corner,
            vec2(cell.x * f32::from(width), cell.y),
        )
    }
}

impl Paint {
    /// Draws `shot` as `frame` says.
    // TODO(TERM-2): dim, italic, underline and strikeout, the names on chips, one run per ground, wide cells kept on
    // the grid, a ground under `composing`.
    pub(crate) fn show(&mut self, ui: &mut Ui, shot: &Snapshot, frame: &Frame<'_>) {
        let tokens = ui.tokens();
        let text = tokens.colors.text;
        let kept_for = Some((frame.font.clone(), text));
        if self.kept_for != kept_for {
            self.kept_for = kept_for;
            self.rows.clear();
        }
        self.rows.truncate(shot.rows.len());
        let painter = ui.painter();
        for (at, row) in (0u16..).zip(&shot.rows) {
            grounds(painter, frame, (at, row), &tokens);
            let galley = self.galley(ui, usize::from(at), row, (frame.font, &tokens));
            let corner = frame.cell(At { row: at, column: 0 }, 1).min;
            painter.galley(corner, galley, text);
            chips(painter, frame, (at, row), &tokens);
        }
        if let Some(cursor) = shot.cursor {
            let at = frame.cell(cursor.at, 1).min;
            let font = frame.font.id.clone();
            painter.text(at, Align2::LEFT_TOP, frame.composing, font, text);
            draw_cursor(painter, frame, cursor, tokens.colors.accent);
        }
    }

    /// The laid-out text of the row at `at`, kept while the row is the same one.
    fn galley(
        &mut self,
        ui: &Ui,
        at: usize,
        row: &Arc<Row>,
        (font, tokens): (&Font, &Tokens),
    ) -> Arc<Galley> {
        if let Some((kept, galley)) = self.rows.get(at)
            && Arc::ptr_eq(kept, row)
        {
            return Arc::clone(galley);
        }
        let mut job = LayoutJob::default();
        let mut buffer = [0; 4];
        for cell in row.cells.iter().filter(|cell| cell.width > 0) {
            let color = ink(cell, tokens);
            let format = TextFormat::simple(font.id.clone(), color);
            job.append(cell.symbol.encode_utf8(&mut buffer), 0.0, format);
        }
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
        let kept = (Arc::clone(row), Arc::clone(&galley));
        match self.rows.get_mut(at) {
            Some(slot) => *slot = kept,
            None => self.rows.push(kept),
        }
        galley
    }
}

/// The grounds of a row, its selection and the characters drawn as shapes.
fn grounds(painter: &Painter, frame: &Frame<'_>, (row, cells): (u16, &Row), tokens: &Tokens) {
    for (column, cell) in (0u16..).zip(&cells.cells) {
        let rect = frame.cell(At { row, column }, cell.width.max(1));
        let ground = if cell.is_selected {
            Some(tokens.colors.selection)
        } else {
            ground(cell, tokens)
        };
        if let Some(ground) = ground {
            painter.rect_filled(rect, 0.0, ground);
        }
        boxes::draw(painter, rect, cell.symbol, ink(cell, tokens));
    }
}

/// A mark under each of the app's own links that has a chip.
fn chips(painter: &Painter, frame: &Frame<'_>, (row, cells): (u16, &Row), tokens: &Tokens) {
    for link in &cells.links {
        let Target::App(target) = &link.target else {
            continue;
        };
        let Some(chip) = frame.links.chip(target) else {
            continue;
        };
        let columns = &link.columns;
        let last = columns.end.saturating_sub(1);
        let [first, last] = [columns.start, last].map(|column| frame.cell(At { row, column }, 1));
        let color = if chip.is_gone {
            tokens.colors.text_muted
        } else {
            tokens.colors.accent
        };
        let line = Stroke::new(1.0, color);
        painter.line_segment([first.left_bottom(), last.right_bottom()], line);
    }
}

fn draw_cursor(painter: &Painter, frame: &Frame<'_>, cursor: Cursor, color: Color32) {
    let cell = frame.cell(cursor.at, 1);
    let line = 1.5;
    if !frame.has_focus {
        painter.rect_stroke(cell, 0.0, Stroke::new(1.0, color), StrokeKind::Inside);
        return;
    }
    let rect = match cursor.shape {
        CursorShape::Block => cell,
        CursorShape::Underline => Rect::from_min_max(pos2(cell.min.x, cell.max.y - line), cell.max),
        CursorShape::Beam => Rect::from_min_size(cell.min, vec2(line, cell.height())),
    };
    let color = match cursor.shape {
        CursorShape::Block => color.gamma_multiply(0.5),
        CursorShape::Underline | CursorShape::Beam => color,
    };
    painter.rect_filled(rect, 0.0, color);
}

/// The colour under `cell`; `None` for the view's own.
fn ground(cell: &Cell, tokens: &Tokens) -> Option<Color32> {
    if cell.look.inverse {
        Some(plain_ink(cell, tokens))
    } else {
        color(cell.ground, tokens)
    }
}

/// The colour of the text of `cell`.
fn ink(cell: &Cell, tokens: &Tokens) -> Color32 {
    if cell.look.inverse {
        color(cell.ground, tokens).unwrap_or(tokens.colors.bg)
    } else {
        plain_ink(cell, tokens)
    }
}

/// The colour the program gave the text of `cell`, before inverse video.
fn plain_ink(cell: &Cell, tokens: &Tokens) -> Color32 {
    let plain = if cell.look.bold {
        tokens.colors.title
    } else {
        tokens.colors.text
    };
    color(cell.ink, tokens).unwrap_or(plain)
}

/// The colour of `ink` in the theme of `tokens`: the ANSI colours as their nearest tokens, so that they follow dark
/// and light; `None` for the view's own.
fn color(ink: Ink, tokens: &Tokens) -> Option<Color32> {
    let colors = &tokens.colors;
    let ansi = |index: u8| match index % 8 {
        0 => colors.text_muted,
        1 => colors.crit,
        2 => colors.good,
        3 => colors.warn,
        4 => colors.figure.blue.ink,
        5 => colors.figure.purple.ink,
        6 => colors.figure.teal.ink,
        _ => colors.text,
    };
    match ink {
        Ink::Default => None,
        Ink::Ansi(index) => Some(ansi(index)),
        Ink::Rgb([r, g, b]) => Some(Color32::from_rgb(r, g, b)),
    }
}
