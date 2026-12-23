//! The painter: grounds, text, cursor, selection and chips of a snapshot (TERM-2).
//!
//! Each character is laid out by egui once and kept as a small mesh. A row is put together from those meshes, every
//! one at its own column, so no font can shift it. A row is one shape: its grounds, its text and box characters, its
//! lines. It is kept while the row is the same one.

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use egui::emath::GuiRounding as _;
use egui::epaint::text::RowVisuals;
use egui::output::IMEOutput;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Color32, CornerRadius, FontId, Galley, IMEPurpose, Mesh, Painter, Pos2, Rangef, Rect, Shape,
    Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use ve_theme::{Tokens, UiExt as _};

use crate::fonts::{self, Font};
use crate::links::{Chip, Links, Target};
use crate::snapshot::{At, Cell, CursorShape, Ink, Row, Snapshot};

mod glyphs;

use glyphs::Glyphs;

/// How often the painter looks whether the system's CJK font is there.
const CJK_WAIT: Duration = Duration::from_millis(50);

/// What the painter keeps between frames.
#[derive(Debug, Default)]
pub(crate) struct Paint {
    /// Per visible row, the row it was laid out from and its picture.
    rows: Vec<(Arc<Row>, Arc<Galley>)>,
    glyphs: Glyphs,
    /// What the kept pictures were made with; another font or theme makes them again.
    kept_for: Option<KeptFor>,
    /// Where the cursor was last seen: composed text goes there while the program hides it.
    wrote_at: At,
}

#[derive(Debug)]
struct KeptFor {
    font: Font,
    tokens: Arc<Tokens>,
    /// A letter laid out by egui, which hands out the same one until it builds its fonts again: at another scale, for
    /// a new font or a full atlas. Then the kept meshes point at the wrong places of the atlas.
    sample: Arc<Galley>,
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

/// What every row of a frame is drawn with.
struct Style<'a> {
    ui: &'a Ui,
    font: &'a Font,
    tokens: &'a Tokens,
    sample: Arc<Galley>,
    /// Where the underline and the strikeout lie in a row.
    underline: Rangef,
    strikeout: Rangef,
}

impl Paint {
    /// Draws `shot` as `frame` says.
    pub(crate) fn show(&mut self, ui: &mut Ui, shot: &Snapshot, frame: &Frame<'_>) {
        let tokens = ui.tokens();
        let ui = &*ui;
        let origin = frame.origin.round_to_pixels(ui.pixels_per_point());
        let frame = &Frame { origin, ..*frame };
        let sample = self.keep_for(ui, frame.font, &tokens);
        let style = Style::new(ui, frame.font, &tokens, sample);
        self.rows.truncate(shot.rows.len());
        for (at, row) in (0u16..).zip(&shot.rows) {
            let galley = self.galley(&style, usize::from(at), row);
            let corner = frame.cell(At { row: at, column: 0 }, 1).min;
            if galley.num_vertices > 0 {
                ui.painter()
                    .add(Shape::galley(corner, galley, tokens.colors.text));
            }
            chips(ui.painter(), frame, (at, row), &tokens);
        }
        self.cursor(&style, shot, frame);
        if self.glyphs.wants_cjk {
            self.glyphs.wants_cjk = fonts::is_loading_cjk(ui.ctx());
            if self.glyphs.wants_cjk {
                ui.ctx().request_repaint_after(CJK_WAIT);
            }
        }
    }

    /// Drops what was made with another font, theme or atlas, and gives the sample of the present one.
    fn keep_for(&mut self, ui: &Ui, font: &Font, tokens: &Arc<Tokens>) -> Arc<Galley> {
        let sample = lay_out(ui, "M".to_owned(), font.id.clone(), false);
        let is_same = self.kept_for.as_ref().is_some_and(|kept| {
            Arc::ptr_eq(&kept.sample, &sample)
                && kept.font == *font
                && kept.tokens.colors == tokens.colors
        });
        if !is_same {
            self.rows.clear();
            self.glyphs = Glyphs::new(ui, font);
            self.kept_for = Some(KeptFor {
                font: font.clone(),
                tokens: Arc::clone(tokens),
                sample: Arc::clone(&sample),
            });
        }
        sample
    }

    /// The picture of the row at `at`, kept while the row is the same one.
    fn galley(&mut self, style: &Style<'_>, at: usize, row: &Arc<Row>) -> Arc<Galley> {
        if let Some((kept, galley)) = self.rows.get(at)
            && Arc::ptr_eq(kept, row)
        {
            return Arc::clone(galley);
        }
        let columns = u16::try_from(row.cells.len()).unwrap_or(u16::MAX);
        let whole = Rangef::new(0.0, style.font.cell.y);
        let rect = style.span(&(0..columns), whole);
        let galley = style.galley(self.glyphs.row(style, row), rect);
        let kept = (Arc::clone(row), Arc::clone(&galley));
        match self.rows.get_mut(at) {
            Some(slot) => *slot = kept,
            None => self.rows.push(kept),
        }
        galley
    }

    /// Draws the cursor, or the text being composed in its place, and tells the input method where that is.
    fn cursor(&mut self, style: &Style<'_>, shot: &Snapshot, frame: &Frame<'_>) {
        if let Some(cursor) = shot.cursor {
            self.wrote_at = cursor.at;
        }
        let at = self.wrote_at;
        let row = shot.rows.get(usize::from(at.row));
        let cell = row.and_then(|row| row.cells.get(usize::from(at.column)));
        let rect = frame.cell(at, cell.map_or(1, |cell| cell.width.max(1)));
        let (ui, colors) = (style.ui, &style.tokens.colors);
        if frame.has_focus {
            tell_input_method(ui, rect);
        }
        if !frame.composing.is_empty() {
            self.glyphs.wants_cjk |= frame.composing.chars().any(fonts::is_cjk);
            composing(style, frame, rect);
            return;
        }
        let Some(cursor) = shot.cursor else {
            return;
        };
        let painter = ui.painter();
        if !frame.has_focus {
            let line = Stroke::new(style.underline.span(), colors.accent);
            painter.rect_stroke(rect, 0.0, line, StrokeKind::Inside);
            return;
        }
        let thick = 2.0 * style.underline.span();
        let mut mesh = Mesh::default();
        let whole = Rect::from_min_size(Pos2::ZERO, rect.size());
        let part = match cursor.shape {
            CursorShape::Block => whole,
            CursorShape::Underline => whole.with_min_y(whole.max.y - thick),
            CursorShape::Beam => whole.with_max_x(thick),
        };
        mesh.add_colored_rect(part, colors.accent);
        if cursor.shape == CursorShape::Block
            && let Some(cell) = cell
        {
            // The character again, in a colour that reads on the block.
            let ink = style.tokens.on(colors.accent);
            self.glyphs.put(style, &mut mesh, (0, cell), ink);
        }
        painter.add(Shape::galley(
            rect.min,
            style.galley(mesh, whole),
            colors.text,
        ));
    }
}

/// Asks for an input method, with its window at the cell `rect`: egui gives composed text only while asked each frame.
fn tell_input_method(ui: &Ui, rect: Rect) {
    let to_global = ui.ctx().layer_transform_to_global(ui.layer_id());
    let to_global = to_global.unwrap_or_default();
    ui.output_mut(|output| {
        output.ime = Some(IMEOutput {
            purpose: IMEPurpose::Terminal,
            rect: to_global * rect,
            cursor_rect: to_global * rect.with_max_x(rect.min.x),
            should_interrupt_composition: false,
        });
    });
}

/// Draws the text being composed from the cell `rect` on, on its own ground, moved left where the screen ends.
fn composing(style: &Style<'_>, frame: &Frame<'_>, rect: Rect) {
    let painter = style.ui.painter();
    let colors = &style.tokens.colors;
    let text = frame.composing.to_owned();
    let galley = painter.layout_no_wrap(text, style.font.id.clone(), colors.text);
    let size = vec2(galley.size().x, rect.height());
    let left = rect.min.x.min(painter.clip_rect().max.x - size.x);
    let start = pos2(left.max(frame.origin.x), rect.min.y);
    let ground = Rect::from_min_size(start, size);
    painter.rect_filled(ground, 0.0, colors.surface_raised);
    painter.galley(start, galley, colors.text);
    let line = Rect::from_x_y_ranges(
        ground.x_range(),
        Rangef::new(start.y + style.underline.min, start.y + style.underline.max),
    );
    painter.rect_filled(line, 0.0, colors.accent);
}

/// Draws the name of each of the app's own links over its cells.
fn chips(painter: &Painter, frame: &Frame<'_>, (row, cells): (u16, &Row), tokens: &Tokens) {
    for link in &cells.links {
        let Target::App(target) = &link.target else {
            continue;
        };
        let Range { start, end } = link.columns;
        let Some(covered) = cells.cells.get(usize::from(start)..usize::from(end)) else {
            continue;
        };
        if covered.is_empty() {
            continue;
        }
        if let Some(chip) = frame.links.chip(target) {
            let [first, last] = [start, end - 1].map(|column| frame.cell(At { row, column }, 1));
            let rect = first.union(last);
            let is_selected = covered.iter().any(|cell| cell.is_selected);
            let ground = if is_selected {
                tokens.colors.selection
            } else {
                tokens.colors.surface_raised
            };
            draw_chip(painter, (rect, ground), &chip, (frame.font, tokens));
        }
    }
}

/// Draws `chip` into `rect`: grey when its target is gone, lit when the app says so.
fn draw_chip(
    painter: &Painter,
    (rect, ground): (Rect, Color32),
    chip: &Chip,
    (font, tokens): (&Font, &Tokens),
) {
    let colors = &tokens.colors;
    let (ink, line) = match (chip.is_gone, chip.is_lit) {
        (true, _) => (colors.text_muted, colors.line),
        (false, true) => (colors.title, colors.accent),
        (false, false) => (colors.text, colors.line_strong),
    };
    let stroke = Stroke::new(tokens.stroke.thin, line);
    let corner = CornerRadius::same(tokens.radius.s);
    painter.rect(rect, corner, ground, stroke, StrokeKind::Inside);
    let mut job = LayoutJob::simple_singleline(chip.name.clone(), font.id.clone(), ink);
    job.wrap = TextWrapping::truncate_at_width((rect.width() - font.cell.x).max(0.0));
    let name = painter.layout_job(job);
    let start = rect.center() - name.size() / 2.0;
    painter
        .with_clip_rect(painter.clip_rect().intersect(rect))
        .galley(start, name, ink);
}

impl<'a> Style<'a> {
    fn new(ui: &'a Ui, font: &'a Font, tokens: &'a Tokens, sample: Arc<Galley>) -> Self {
        let pixels = ui.pixels_per_point();
        let whole = |points: f32| (points * pixels).round() / pixels;
        let thick = (font.id.size * pixels / 14.0).round().max(1.0) / pixels;
        // A glyph stands on its baseline.
        let baseline = sample
            .rows
            .first()
            .and_then(|row| row.glyphs.first().map(|glyph| row.pos.y + glyph.pos.y))
            .unwrap_or(font.cell.y * 0.8);
        let under = (whole(baseline) + thick).min(font.cell.y - thick);
        let strike = whole(baseline - font.id.size * 0.3);
        Self {
            ui,
            font,
            tokens,
            sample,
            underline: Rangef::new(under, under + thick),
            strikeout: Rangef::new(strike, strike + thick),
        }
    }

    /// The size of `cell`.
    fn size(&self, cell: &Cell) -> Vec2 {
        vec2(
            self.font.cell.x * f32::from(cell.width.max(1)),
            self.font.cell.y,
        )
    }

    /// The part `y` of the `columns` of a row.
    fn span(&self, columns: &Range<u16>, y: Rangef) -> Rect {
        let [start, end] =
            [columns.start, columns.end].map(|column| f32::from(column) * self.font.cell.x);
        Rect::from_x_y_ranges(Rangef::new(start, end), y)
    }

    /// `mesh`, drawn over the cells `rect`, as text egui paints, with its places in the font atlas in texels. A galley
    /// cannot be made from its parts, so this one takes the place of the sample's text.
    fn galley(&self, mesh: Mesh, rect: Rect) -> Arc<Galley> {
        let mut galley = Galley::clone(&self.sample);
        // egui only asks whether the text is on the screen. A glyph may reach a little out of its cell.
        let bounds = rect.expand2(self.font.cell);
        galley.num_vertices = mesh.vertices.len();
        galley.num_indices = mesh.indices.len();
        galley.rect = bounds;
        galley.mesh_bounds = bounds;
        galley.rows.truncate(1);
        if let Some(placed) = galley.rows.first_mut() {
            placed.pos = Pos2::ZERO;
            let row = Arc::make_mut(&mut placed.row);
            row.glyphs.clear();
            row.size = self.font.cell;
            row.visuals = RowVisuals {
                glyph_index_start: 0,
                glyph_vertex_range: 0..mesh.vertices.len(),
                mesh_bounds: bounds,
                mesh,
            };
        }
        Arc::new(galley)
    }
}

/// Lays `text` out in white; the row gives the colour.
fn lay_out(ui: &Ui, text: String, font_id: FontId, italics: bool) -> Arc<Galley> {
    let format = TextFormat {
        font_id,
        italics,
        color: Color32::WHITE,
        ..TextFormat::default()
    };
    ui.fonts_mut(|fonts| fonts.layout_job(LayoutJob::simple_format(text, format)))
}

/// Calls `put` with each run of columns that have the same colour by `of`. The cell a wide character covers goes with
/// that character.
fn runs(
    cells: &[Cell],
    of: impl Fn(&Cell) -> Option<Color32>,
    mut put: impl FnMut(Range<u16>, Color32),
) {
    let mut run: Option<(u16, Color32)> = None;
    let mut end = 0;
    for (column, cell) in (0u16..).zip(cells) {
        end = column.saturating_add(1);
        if cell.width == 0 {
            continue;
        }
        let color = of(cell);
        if run.map(|(_, color)| color) == color {
            continue;
        }
        if let Some((start, color)) = run {
            put(start..column, color);
        }
        run = color.map(|color| (column, color));
    }
    if let Some((start, color)) = run {
        put(start..end, color);
    }
}

/// The colour under `cell`, the selection first; `None` for the view's own.
fn ground(cell: &Cell, tokens: &Tokens) -> Option<Color32> {
    if cell.is_selected {
        Some(tokens.colors.selection)
    } else if cell.look.inverse {
        Some(plain_ink(cell, tokens))
    } else {
        color(cell.ground, tokens)
    }
}

/// The colour of the text of `cell`. It is never see-through, so that shapes may lie over each other.
fn ink(cell: &Cell, tokens: &Tokens) -> Color32 {
    let full = if cell.is_selected && cell.ink == Ink::Default {
        plain_ink(cell, tokens)
    } else if cell.is_selected {
        // The program chose this colour for another ground.
        tokens.legible(plain_ink(cell, tokens), tokens.colors.selection)
    } else if cell.look.inverse {
        color(cell.ground, tokens).unwrap_or(tokens.colors.bg)
    } else {
        plain_ink(cell, tokens)
    };
    if cell.look.dim {
        let ground = ground(cell, tokens).unwrap_or(tokens.colors.bg);
        ground.lerp_to_gamma(full, 0.5)
    } else {
        full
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
pub(crate) fn color(ink: Ink, tokens: &Tokens) -> Option<Color32> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::Look;

    fn cell(width: u8, ink: Ink, ground: Ink, look: Look) -> Cell {
        Cell {
            symbol: 'x',
            marks: None,
            width,
            ink,
            ground,
            look,
            is_selected: false,
        }
    }

    #[test]
    fn cells_of_one_ground_are_one_run_and_a_wide_character_keeps_its_second_cell() {
        let tokens = Tokens::dark();
        let (red, blue) = (Ink::Rgb([200, 0, 0]), Ink::Rgb([0, 0, 200]));
        let on = |width, ground| cell(width, Ink::Default, ground, Look::default());
        let cells = [
            on(1, Ink::Default),
            on(1, red),
            on(2, red),
            on(0, Ink::Default),
            on(1, blue),
            on(1, Ink::Default),
            on(2, blue),
            on(0, Ink::Default),
        ];
        let mut found = Vec::new();
        runs(
            &cells,
            |cell| ground(cell, &tokens),
            |columns, color| found.push((columns, color)),
        );
        let (red, blue) = (Color32::from_rgb(200, 0, 0), Color32::from_rgb(0, 0, 200));
        assert_eq!(found, [(1..4, red), (4..5, blue), (6..8, blue)]);
    }

    #[test]
    fn inverse_video_swaps_text_and_ground_also_the_views_own() {
        let tokens = Tokens::dark();
        let look = Look {
            inverse: true,
            ..Look::default()
        };
        let cell = cell(1, Ink::Default, Ink::Default, look);
        assert_eq!(ground(&cell, &tokens), Some(tokens.colors.text));
        assert_eq!(ink(&cell, &tokens), tokens.colors.bg);
    }

    #[test]
    fn dim_text_lies_between_its_colour_and_its_ground_and_is_opaque() {
        let tokens = Tokens::dark();
        let look = Look {
            dim: true,
            ..Look::default()
        };
        let white = Ink::Rgb([255; 3]);
        let dim = ink(&cell(1, white, Ink::Rgb([0; 3]), look), &tokens);
        assert!((100..156).contains(&dim.r()), "{dim:?}");
        assert_eq!(dim.a(), 255);
    }

    #[test]
    fn a_selected_cell_shows_the_selection_over_its_own_ground() {
        let tokens = Tokens::dark();
        let mut cell = cell(1, Ink::Default, Ink::Ansi(1), Look::default());
        cell.is_selected = true;
        assert_eq!(ground(&cell, &tokens), Some(tokens.colors.selection));
    }
}
