//! [`Tiles`]: a grid of things to start.

use egui::{Rect, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::look::Look;
use super::picture::Picture;
use super::say::{Say, says};

/// Height of a tile, points.
const HEIGHT: f32 = 46.0;
/// Between two tiles, points.
const GAP: f32 = 4.0;
/// Between a tile's picture and its name, points.
const NAME_GAP: f32 = 3.0;
/// Room above the grid, points.
const TOP: f32 = 3.0;

/// One tile: a picture over a name.
#[must_use = "add it with Tiles::tile"]
pub struct Tile {
    name: String,
    picture: Picture,
    say: Say,
}

impl Tile {
    /// A tile called `name`.
    pub fn new(picture: Picture, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            picture,
            say: Say::default(),
        }
    }

    says!();
}

/// A grid of [`Tile`]s over the width on offer. A click, Enter or Space starts one.
#[must_use = "call .show()"]
pub struct Tiles {
    columns: usize,
    height: f32,
    tiles: Vec<Tile>,
}

impl Tiles {
    /// A grid `columns` wide, at least one.
    pub fn new(columns: usize) -> Self {
        Self {
            columns: columns.max(1),
            height: HEIGHT,
            tiles: Vec::new(),
        }
    }

    /// The height of a tile in points.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Adds `tile`.
    pub fn tile(mut self, tile: Tile) -> Self {
        self.tiles.push(tile);
        self
    }

    /// Draws the grid; the index of the tile started this frame.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let look = Look::of(ui);
        let rows = self.tiles.len().div_ceil(self.columns);
        let width = ui.available_width();
        let side = (width - GAP * (self.columns - 1) as f32) / self.columns as f32;
        let height = TOP + rows as f32 * (self.height + GAP) - if rows > 0 { GAP } else { 0.0 };
        let (id, rect) = ui.allocate_space(vec2(width, height));
        let mut started = None;
        for (i, tile) in self.tiles.into_iter().enumerate() {
            let (row, column) = (i / self.columns, i % self.columns);
            let min = pos2(
                rect.left() + column as f32 * (side + GAP),
                rect.top() + TOP + row as f32 * (self.height + GAP),
            );
            let at = Rect::from_min_size(min, vec2(side, self.height));
            if show_tile(ui, &look, tile, at, id.with(i)) {
                started = Some(i);
            }
        }
        started
    }
}

/// Draws one tile; true when it was started.
fn show_tile(ui: &Ui, look: &Look, tile: Tile, rect: Rect, id: egui::Id) -> bool {
    let part = tile.say.place(ui, rect, id, Sense::click());
    let radius = look.tokens.radius.m;
    let (line, ink) = if part.hot() {
        (look.muted, look.ink)
    } else {
        (look.line, look.label)
    };
    part.painter.rect_filled(
        rect,
        radius,
        if part.hot() { look.raised } else { look.well },
    );
    part.painter
        .rect_stroke(rect, radius, look.thin(line), egui::StrokeKind::Inside);
    let font = look.tokens.type_scale.small.font_id();
    let name = part.painter.layout_no_wrap(tile.name.clone(), font, ink);
    let picture = tile.picture.size();
    let top = rect.center().y - (picture.y + NAME_GAP + name.size().y) * 0.5;
    let at = Rect::from_min_size(pos2(rect.center().x - picture.x * 0.5, top), picture);
    let picture_ink = if part.on { look.second } else { look.muted };
    tile.picture
        .paint(&part.painter, &look.tokens, at, picture_ink);
    let name_at = pos2(
        rect.center().x - name.size().x * 0.5,
        at.bottom() + NAME_GAP,
    );
    part.painter.galley(name_at, name, ink);
    look.focus_ring(&part.painter, rect, radius, &part.r);
    part.r
        .widget_info(|| WidgetInfo::labeled(WidgetType::Button, part.on, &tile.name));
    let clicked = part.r.clicked();
    tile.say.on(part.r, &tile.name);
    clicked && part.on
}
