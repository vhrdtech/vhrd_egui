//! The characters of the painter as meshes, and a row put together from them (TERM-2).

use std::collections::HashMap;
use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::epaint::Vertex;
use egui::{Color32, FontId, Galley, Mesh, Pos2, Rangef, Rect, Ui, Vec2, pos2, vec2};

use super::colors::{Inks, ground};
use super::{Style, lay_out, runs};
use crate::boxes;
use crate::fonts::{self, Font};
use crate::snapshot::{Cell, Row};

/// How many characters outside [`COMMON`] are kept; a program can print any of them.
const GLYPHS_MAX: usize = 8192;
/// The characters kept in a plain table, for speed: Latin with its accents.
const COMMON: usize = 0x250;

/// The face of a character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Face {
    is_bold: bool,
    is_italic: bool,
}

impl Face {
    /// The font of the face; egui slants the italic one.
    fn font(self, font: &Font) -> FontId {
        if self.is_bold { &font.bold } else { &font.id }.clone()
    }
}

/// Whether a cell has a line of one kind.
type HasLine = fn(&Cell) -> bool;

/// Where a glyph lies in the font atlas: its first and last corner.
type Place = ([u16; 2], [u16; 2]);

/// The meshes of the characters drawn so far, each from the top left of its cell.
#[derive(Debug, Default)]
pub(super) struct Glyphs {
    /// The characters below [`COMMON`], a table per face.
    common: Vec<Option<Mesh>>,
    /// All others, with the marks that combine with them.
    others: HashMap<(Face, char, Option<Arc<str>>), Mesh>,
    /// The colours of the text.
    inks: Inks,
    /// What egui draws for a character no font has, in the regular and in the bold face.
    missing: [Option<Place>; 2],
    /// A CJK character was asked for and no font has it.
    pub(super) wants_cjk: bool,
}

impl Glyphs {
    pub(super) fn new(ui: &Ui, font: &Font) -> Self {
        // No font has U+FFFE, which is no character.
        let missing = [&font.id, &font.bold]
            .map(|font| place(&lay_out(ui, '\u{FFFE}'.to_string(), font.clone(), false)));
        let mut common = Vec::new();
        common.resize_with(4 * COMMON, || None);
        Self {
            common,
            missing,
            ..Self::default()
        }
    }

    /// The picture of `row`: its grounds, then its characters, then its lines.
    pub(super) fn row(&mut self, style: &Style<'_>, row: &Row) -> Mesh {
        if self.others.len() > GLYPHS_MAX {
            self.others.clear();
        }
        let tokens = style.tokens;
        let mut mesh = Mesh::default();
        // A quad per cell, and half as much for grounds, lines and box characters.
        mesh.reserve_vertices(6 * row.cells.len());
        mesh.reserve_triangles(3 * row.cells.len());
        let whole = Rangef::new(0.0, style.font.cell.y);
        runs(
            &row.cells,
            |cell| ground(cell, tokens),
            |columns, color| mesh.add_colored_rect(style.span(&columns, whole), color),
        );
        let mut has_line = false;
        for (column, cell) in (0u16..).zip(&row.cells) {
            has_line |= cell.look.underline || cell.look.strikeout;
            if cell.width > 0 && (cell.symbol != ' ' || cell.marks.is_some()) {
                let ink = self.inks.of(cell, tokens);
                self.put(style, &mut mesh, (column, cell), ink);
            }
        }
        if has_line {
            let lines: [(HasLine, Rangef); 2] = [
                (|cell| cell.look.underline, style.underline),
                (|cell| cell.look.strikeout, style.strikeout),
            ];
            for (has, y) in lines {
                runs(
                    &row.cells,
                    |cell| has(cell).then(|| self.inks.of(cell, tokens)),
                    |columns, color| mesh.add_colored_rect(style.span(&columns, y), color),
                );
            }
        }
        mesh
    }

    /// Adds the character of `cell` to `mesh`, at `column` of its row.
    pub(super) fn put(
        &mut self,
        style: &Style<'_>,
        mesh: &mut Mesh,
        (column, cell): (u16, &Cell),
        ink: Color32,
    ) {
        let corner = pos2(f32::from(column) * style.font.cell.x, 0.0);
        if cell.marks.is_none() {
            let rect = Rect::from_min_size(corner, style.size(cell));
            let pixels = style.ui.pixels_per_point();
            if cell.symbol == ' ' || boxes::draw(mesh, rect, cell.symbol, ink, pixels) {
                return;
            }
        }
        // A row's mesh is far from the end of u32.
        let Ok(first) = u32::try_from(mesh.vertices.len()) else {
            return;
        };
        let glyph = self.glyph(style, cell);
        let vertices = glyph.vertices.iter().map(|vertex| Vertex {
            pos: vertex.pos + corner.to_vec2(),
            uv: vertex.uv,
            color: ink,
        });
        mesh.vertices.extend(vertices);
        mesh.indices
            .extend(glyph.indices.iter().map(|index| first + index));
    }

    /// The mesh of the character of `cell`, made when it is not kept.
    fn glyph(&mut self, style: &Style<'_>, cell: &Cell) -> &Mesh {
        let Self {
            common,
            others,
            missing: [regular, bold],
            wants_cjk,
            ..
        } = self;
        let face = Face {
            is_bold: cell.look.bold,
            is_italic: cell.look.italic,
        };
        let make = || {
            let missing = if face.is_bold { *bold } else { *regular };
            glyph(style, cell, face, missing).unwrap_or_else(|| {
                *wants_cjk |= fonts::is_cjk(cell.symbol);
                hollow(style, style.size(cell))
            })
        };
        let table = usize::from(face.is_bold) * 2 + usize::from(face.is_italic);
        let place = usize::try_from(u32::from(cell.symbol)).ok();
        if let Some(place) = place.filter(|place| *place < COMMON && cell.marks.is_none())
            && let Some(slot) = common.get_mut(table * COMMON + place)
        {
            return slot.get_or_insert_with(make);
        }
        others
            .entry((face, cell.symbol, cell.marks.clone()))
            .or_insert_with(make)
    }
}

/// Where the first glyph of `galley` lies in the atlas.
fn place(galley: &Galley) -> Option<Place> {
    let glyph = galley.rows.first()?.glyphs.first()?;
    Some((glyph.uv_rect.min, glyph.uv_rect.max))
}

/// The mesh of the character of `cell` with its marks, fitted into its cells; `None` when no font has it, which shows
/// as the place `missing`.
fn glyph(style: &Style<'_>, cell: &Cell, face: Face, missing: Option<Place>) -> Option<Mesh> {
    let mut text = String::from(cell.symbol);
    text.push_str(cell.marks.as_deref().unwrap_or_default());
    let galley = lay_out(style.ui, text, face.font(style.font), face.is_italic);
    // egui draws one of these two for a missing character, so they are never missing themselves.
    let is_stand_in = matches!(cell.symbol, '◻' | '?');
    if !is_stand_in && !cell.symbol.is_whitespace() && place(&galley) == missing {
        return None;
    }
    let Some(placed) = galley.rows.first() else {
        return Some(Mesh::default());
    };
    let mut mesh = placed.visuals.mesh.clone();
    mesh.translate(placed.pos.to_vec2());
    let advance = placed
        .glyphs
        .iter()
        .fold(0.0, |end: f32, glyph| end.max(glyph.max_x()));
    fit(
        &mut mesh,
        advance,
        style.size(cell),
        style.ui.pixels_per_point(),
    );
    Some(mesh)
}

/// Moves a glyph `advance` wide to the middle of a cell of `size`, on whole pixels, and shrinks one that is wider.
fn fit(mesh: &mut Mesh, advance: f32, size: Vec2, pixels_per_point: f32) {
    // The cell is rounded to whole pixels, so the font's own letters may be a part of a pixel wider.
    if advance > size.x + 1.0 / pixels_per_point {
        let scale = size.x / advance;
        let middle = size.y / 2.0;
        for vertex in &mut mesh.vertices {
            vertex.pos = pos2(
                vertex.pos.x * scale,
                middle + (vertex.pos.y - middle) * scale,
            );
        }
    } else {
        let shift = ((size.x - advance) / 2.0).round_to_pixels(pixels_per_point);
        mesh.translate(vec2(shift, 0.0));
    }
}

/// The box that stands for a character no font has.
fn hollow(style: &Style<'_>, size: Vec2) -> Mesh {
    let line = style.underline.span();
    let outer = Rect::from_min_size(Pos2::ZERO, size).shrink2(vec2(line, 2.0 * line));
    let inner = outer.shrink(line);
    let mut mesh = Mesh::default();
    for side in [
        outer.with_max_y(inner.min.y),
        outer.with_min_y(inner.max.y),
        outer.with_max_x(inner.min.x),
        outer.with_min_x(inner.max.x),
    ] {
        mesh.add_colored_rect(side, Color32::WHITE);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use egui::{Context, RawInput};
    use ve_theme::UiExt as _;

    use super::*;
    use crate::snapshot::{Ink, Look};

    fn cell(symbol: char, width: u8) -> Cell {
        Cell {
            symbol,
            marks: None,
            width,
            ink: Ink::Default,
            ground: Ink::Default,
            look: Look::default(),
            is_selected: false,
        }
    }

    /// The picture of a row of `cells`, and the size of a cell.
    fn picture(cells: Vec<Cell>) -> (Mesh, Vec2) {
        let ctx = Context::default();
        ve_theme::setup(&ctx);
        let mut found = None;
        let row = Row {
            cells,
            links: Vec::new(),
        };
        // The fonts of the theme are there from the second frame on.
        for _ in 0..2 {
            let mut output = ctx.run_ui(RawInput::default(), |ui| {
                let tokens = ui.tokens();
                let font = Font::of(ui);
                let sample = lay_out(ui, "M".to_owned(), font.id.clone(), false);
                let style = Style::new(ui, &font, &tokens, sample);
                let mesh = Glyphs::new(ui, &font).row(&style, &row);
                found = Some((mesh, font.cell));
            });
            // No renderer takes the font atlas here, and egui panics on one dropped unseen.
            output.textures_delta.clear();
        }
        found.expect("a frame ran")
    }

    /// The places of the last `count` vertices.
    fn last(mesh: &Mesh, count: usize) -> Vec<Pos2> {
        let skipped = mesh.vertices.len() - count;
        mesh.vertices.iter().skip(skipped).map(|v| v.pos).collect()
    }

    #[test]
    fn a_wide_character_never_shifts_the_ones_after_it() {
        let (alone, _) = picture(vec![cell(' ', 1), cell(' ', 1), cell('x', 1)]);
        let (after, _) = picture(vec![cell('漢', 2), cell(' ', 0), cell('x', 1)]);
        let count = alone.vertices.len();
        assert!(count > 0, "the x is drawn");
        assert_eq!(last(&after, count), last(&alone, count));
    }

    #[test]
    fn a_character_no_font_has_is_a_box_inside_its_cell() {
        let (mesh, size) = picture(vec![cell('\u{10FFFD}', 1)]);
        assert_eq!(mesh.vertices.len(), 16, "four sides");
        let bounds = mesh.calc_bounds();
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(bounds));
    }

    #[test]
    fn a_glyph_wider_than_its_cell_shrinks_into_it() {
        let mut mesh = Mesh::default();
        let glyph = Rect::from_min_size(Pos2::ZERO, vec2(20.0, 16.0));
        mesh.add_colored_rect(glyph, Color32::WHITE);
        fit(&mut mesh, 20.0, vec2(10.0, 16.0), 1.0);
        let bounds = mesh.calc_bounds();
        assert_eq!(bounds.x_range(), Rangef::new(0.0, 10.0));
        assert_eq!(bounds.y_range(), Rangef::new(4.0, 12.0));
    }

    #[test]
    fn a_narrow_glyph_stands_in_the_middle_on_a_whole_pixel() {
        let mut mesh = Mesh::default();
        let glyph = Rect::from_min_size(Pos2::ZERO, vec2(5.0, 16.0));
        mesh.add_colored_rect(glyph, Color32::WHITE);
        fit(&mut mesh, 5.0, vec2(16.0, 16.0), 1.0);
        let left = mesh.calc_bounds().min.x;
        assert!(left == 5.0 || left == 6.0, "{left}");
    }
}
