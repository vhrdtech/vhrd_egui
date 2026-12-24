//! The characters of the painter as meshes, and a row put together from them (TERM-2).

use std::collections::HashMap;
use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::epaint::Vertex;
use egui::{Color32, FontId, Galley, Mesh, Pos2, Rangef, Rect, Ui, Vec2, pos2, vec2};

use super::colors::{Inks, ground, joined};
use super::{Style, lay_out, runs};
use crate::boxes;
use crate::fonts::{self, Font};
use crate::snapshot::{Cell, Row};
use crate::symbols;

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

/// How many cells the character at `column` of `cells` may fill. A symbol of the private use area gets the blank after
/// it too, which programs leave for it; a separator joins the cell beside it and stays in its own.
pub(super) fn room(cells: &[Cell], column: usize) -> u8 {
    let Some(cell) = cells.get(column) else {
        return 1;
    };
    let is_blank = |cell: &Cell| cell.symbol == ' ' && cell.marks.is_none() && cell.width == 1;
    let is_symbol = symbols::is_private(cell.symbol) && !symbols::is_separator(cell.symbol);
    if cell.width == 1 && is_symbol && cells.get(column + 1).is_some_and(is_blank) {
        2
    } else {
        cell.width.max(1)
    }
}

/// The meshes of the characters drawn so far, each from the top left of its cell.
#[derive(Debug, Default)]
pub(super) struct Glyphs {
    /// The characters below [`COMMON`], a table per face.
    common: Vec<Option<Mesh>>,
    /// All others, with the marks that combine with them.
    others: HashMap<(Face, char, Option<Arc<str>>), Mesh>,
    /// Those of the symbol fonts, by the cells they fill; `None` for one they do not have.
    symbols: HashMap<(char, u8), Option<Mesh>>,
    /// Whether egui has the symbol fonts.
    has_symbols: bool,
    /// The colours of the text.
    inks: Inks,
    /// What egui draws for a character no font has, in the regular and in the bold face.
    missing: [Option<Place>; 2],
    /// A CJK character was asked for and no font has it.
    pub(super) wants_cjk: bool,
    /// A symbol was asked for and egui does not have the symbol fonts yet.
    pub(super) wants_symbols: bool,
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
            has_symbols: symbols::is_installed(ui.ctx()),
            ..Self::default()
        }
    }

    /// The picture of `row`: its grounds, then its characters, then its lines.
    pub(super) fn row(&mut self, style: &Style<'_>, row: &Row) -> Mesh {
        if self.others.len() > GLYPHS_MAX {
            self.others.clear();
        }
        if self.symbols.len() > GLYPHS_MAX {
            self.symbols.clear();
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
        for (index, (column, cell)) in (0u16..).zip(&row.cells).enumerate() {
            has_line |= cell.look.underline || cell.look.strikeout;
            if cell.width > 0 && (cell.symbol != ' ' || cell.marks.is_some()) {
                let ink = if symbols::is_filled_separator(cell.symbol) {
                    joined(cell, tokens)
                } else {
                    self.inks.of(cell, tokens)
                };
                let room = room(&row.cells, index);
                self.put(style, &mut mesh, (column, cell, room), ink);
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

    /// Adds the character of `cell` to `mesh`, at `column` of its row, in as many cells as [`room`] gives it.
    pub(super) fn put(
        &mut self,
        style: &Style<'_>,
        mesh: &mut Mesh,
        (column, cell, room): (u16, &Cell, u8),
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
        let glyph = self.glyph(style, cell, room);
        let vertices = glyph.vertices.iter().map(|vertex| Vertex {
            pos: vertex.pos + corner.to_vec2(),
            uv: vertex.uv,
            color: ink,
        });
        mesh.vertices.extend(vertices);
        mesh.indices
            .extend(glyph.indices.iter().map(|index| first + index));
    }

    /// The mesh of the character of `cell`, made when it is not kept. The symbol fonts come first for a symbol of the
    /// private use area, and last for any other character.
    fn glyph(&mut self, style: &Style<'_>, cell: &Cell, room: u8) -> &Mesh {
        let Self {
            symbols: kept,
            common,
            others,
            missing: [regular, bold],
            wants_cjk,
            has_symbols,
            wants_symbols,
            ..
        } = self;
        if symbols::is_private(cell.symbol) {
            *wants_symbols |= symbols::IS_BUNDLED && !*has_symbols;
            let size = vec2(style.font.cell.x * f32::from(room), style.font.cell.y);
            let make = || {
                if symbols::IS_BUNDLED && !*has_symbols {
                    // The fonts come with the next frame; until then nothing stands here, not another font's picture.
                    Some(Mesh::default())
                } else {
                    has_symbols.then(|| symbol(style, cell.symbol, size))?
                }
            };
            if let Some(mesh) = kept.entry((cell.symbol, room)).or_insert_with(make) {
                return mesh;
            }
        }
        let face = Face {
            is_bold: cell.look.bold,
            is_italic: cell.look.italic,
        };
        let make = || {
            let missing = if face.is_bold { *bold } else { *regular };
            let size = style.size(cell);
            if let Some(glyph) = glyph(style, cell, face, missing) {
                return glyph;
            }
            if !*has_symbols {
                *wants_symbols |= symbols::IS_BUNDLED;
            } else if let Some(symbol) = symbol(style, cell.symbol, size) {
                return symbol;
            }
            *wants_cjk |= fonts::is_cjk(cell.symbol);
            hollow(style, size)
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

/// The part of a cell that stays free at each side of a symbol in two cells, so that it does not touch the text after.
const SPARE: f32 = 0.25;

/// The mesh of `symbol` in the symbol fonts, in cells of `size`; `None` when none has it.
fn symbol(style: &Style<'_>, symbol: char, size: Vec2) -> Option<Mesh> {
    if !symbols::has(style.ui, symbol) {
        return None;
    }
    let draw = |font_size| {
        let font = symbols::font(font_size);
        let galley = lay_out(style.ui, symbol.to_string(), font, false);
        let mesh = galley.rows.first()?.visuals.mesh.clone();
        let bounds = mesh.calc_bounds();
        bounds.is_positive().then_some((mesh, bounds))
    };
    let cells = Rect::from_min_size(Pos2::ZERO, size);
    if symbols::is_separator(symbol) {
        let (mut mesh, bounds) = draw(size.y)?;
        stretch(&mut mesh, bounds, cells);
        // The outermost pixel of a glyph is half covered and would show as a line beside the ground it joins.
        for vertex in &mut mesh.vertices {
            vertex.uv -= {
                let out = vertex.pos - cells.center();
                vec2(out.x.signum(), out.y.signum())
            };
        }
        return Some(mesh);
    }
    let is_wide = size.x > 1.5 * style.font.cell.x;
    let spare = if is_wide {
        SPARE * style.font.cell.x
    } else {
        0.0
    };
    let space = cells.shrink2(vec2(spare, 0.0)).size();
    let scale = |bounds: Rect| (space / bounds.size()).min_elem().min(1.0);
    let full = style.font.id.size;
    let (_, bounds) = draw(full)?;
    // Laid out at the size that fits: a picture made smaller afterwards is blurred.
    let (mut mesh, bounds) = draw(full * scale(bounds))?;
    // Its edge is on whole pixels, so it may still be a part of a pixel too large.
    let fitted = bounds.size() * scale(bounds);
    let corner = ((size - fitted) / 2.0).to_pos2();
    let corner = corner.round_to_pixels(style.ui.pixels_per_point());
    stretch(&mut mesh, bounds, Rect::from_min_size(corner, fitted));
    Some(mesh)
}

/// Moves `mesh` from the rectangle `from` to `to`.
fn stretch(mesh: &mut Mesh, from: Rect, to: Rect) {
    for vertex in &mut mesh.vertices {
        let part = (vertex.pos - from.min) / from.size();
        vertex.pos = to.min + part * to.size();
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
        symbols::install(&ctx);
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

    /// Where the ink of a row's only character is, and whether it is a glyph rather than the box.
    #[cfg(feature = "symbols")]
    fn bounds(cells: Vec<Cell>) -> (Rect, bool, Vec2) {
        let (mesh, size) = picture(cells);
        let is_glyph = mesh.vertices.iter().any(|v| v.uv != egui::epaint::WHITE_UV);
        (mesh.calc_bounds(), is_glyph, size)
    }

    #[test]
    #[cfg(feature = "symbols")]
    fn a_symbol_fills_the_blank_after_it_and_only_that() {
        // A folder, the logo of Rust, a file, a lock and a box of the plane above.
        for symbol in ['\u{f115}', '\u{e7a8}', '\u{f0f6}', '\u{f023}', '\u{f03d7}'] {
            let one = bounds(vec![cell(symbol, 1)]);
            let two = bounds(vec![cell(symbol, 1), cell(' ', 1)]);
            for ((ink, is_glyph, size), width) in [(one, 1.0), (two, 2.0)] {
                assert!(is_glyph, "{symbol:?} is a box");
                let cells = Rect::from_min_size(Pos2::ZERO, vec2(size.x * width, size.y));
                assert!(cells.expand(0.01).contains_rect(ink), "{ink} in {cells}");
                let off = (ink.center() - cells.center()).abs();
                assert!(off.max_elem() <= 0.51, "{symbol:?} is {off} off the middle");
            }
            assert!(two.0.width() > one.0.width(), "{symbol:?} takes the blank");
        }
    }

    #[test]
    fn a_symbol_never_shifts_the_text_after_it() {
        let (alone, _) = picture(vec![cell(' ', 1), cell(' ', 1), cell('x', 1)]);
        let (after, _) = picture(vec![cell('\u{f115}', 1), cell(' ', 1), cell('x', 1)]);
        let count = alone.vertices.len();
        assert_eq!(last(&after, count), last(&alone, count));
    }

    #[test]
    #[cfg(feature = "symbols")]
    fn every_separator_fills_its_own_cell_from_top_to_bottom() {
        for symbol in ('\u{e0b0}'..='\u{e0c8}').chain(['\u{e0cc}', '\u{e0d2}', '\u{e0d4}']) {
            // Outlines are lines, not grounds.
            if !symbols::is_filled_separator(symbol) {
                continue;
            }
            let (ink, _, size) = bounds(vec![cell(symbol, 1), cell(' ', 1)]);
            let whole = Rect::from_min_size(Pos2::ZERO, size);
            assert!(
                whole.expand(0.01).contains_rect(ink),
                "{symbol:?}: {ink} in {whole}"
            );
            assert!((ink.height() - size.y).abs() < 1.0, "{symbol:?}: {ink}");
        }
    }

    #[test]
    #[cfg(feature = "symbols")]
    fn signs_and_emoji_that_the_theme_lacks_are_glyphs() {
        for (symbol, width) in [('❯', 1), ('✘', 1), ('✗', 1), ('✻', 1), ('⬢', 1), ('🦀', 2)]
        {
            let (ink, is_glyph, size) = bounds(vec![cell(symbol, width)]);
            assert!(is_glyph, "{symbol} is a box");
            let cells = vec2(size.x * f32::from(width), size.y);
            let cells = Rect::from_min_size(Pos2::ZERO, cells);
            assert!(cells.expand(0.01).contains_rect(ink), "{symbol}: {ink}");
        }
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
