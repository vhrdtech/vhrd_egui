//! Covering what is private on a picture, by what the widgets told of themselves ([`crate::tell`]).
//!
//! It goes by what was painted, layer by layer from the back to the front, not by where areas are:
//!
//! - A pixel is shown when a widget of a kind that is not blanked speaks for it, on every layer that painted there.
//! - An opaque rectangle hides what is under it. A see-through one, a round corner or a shadow does not.
//! - What nobody told about counts as [`Holds::Terminal`].
//! - Whatever is unsure is blanked: a pixel a rectangle only touches, the pixels next to a blanked one, a frame
//!   that could not be read.

use std::ops::Range;
use std::sync::Arc;

use egui::epaint::{ClippedShape, PaintCallback, RectShape};
use egui::{Context, LayerId, Order, Rect, Shape, StrokeKind, emath::TSTransform, vec2};

use crate::Holds;
use crate::context::{Spot, Spots};
use crate::cut::{down, up};

/// The most rectangles kept of what a layer painted; with more, the one around them stands for them.
const PAINTED_MAX: usize = 512;

/// The most opaque rectangles looked at per layer; what further ones hide counts as seen.
const OPAQUE_MAX: usize = 64;

/// The most different frames between asking for the pixels and having them; with more, all is blanked.
const GROUNDS_MAX: usize = 32;

/// The kinds of content to blank on a picture. By default [`Holds::Terminal`], which is also what a widget that
/// told nothing holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blank(u8);

/// What a layer painted, in points of the window.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Sheet {
    /// `None` for one that no widget and no area is on.
    layer: Option<LayerId>,
    painted: Vec<Rect>,
    opaque: Vec<Rect>,
    spots: Vec<Patch>,
}

/// A told rectangle, in points of the window.
#[derive(Clone, Debug, PartialEq)]
struct Patch {
    rect: Rect,
    holds: Holds,
    /// Those of the same layer that speak for themselves inside it.
    inner: Vec<usize>,
}

/// The frames a picture may be of: the layers of each, back to front.
#[derive(Clone, Debug, Default)]
pub(crate) struct Grounds {
    list: Vec<Vec<Sheet>>,
    /// Some of them could not be read, or there were more than [`GROUNDS_MAX`].
    is_lost: bool,
}

/// The layers of a pass that ended, until its shapes come with the output.
pub(crate) struct Marked {
    layers: Vec<(LayerId, usize)>,
    spots: Spots,
}

/// The end of a layer's shapes. egui gives the output's shapes in one list without their layers; this one is taken
/// out again before the backend sees them.
struct End(usize);

/// A part of a frame, in its pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Grid {
    pub min: [usize; 2],
    pub end: [usize; 2],
    pub pixels_per_point: f32,
}

/// Which pixels of a [`Grid`] to blank.
pub(crate) struct Mask {
    grid: Grid,
    bits: Vec<bool>,
    /// Whether some of them are blanked because nobody told about them.
    pub untold: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pixel {
    /// Nothing painted, or nothing told, yet.
    Empty,
    Shown,
    Private,
    Untold,
}

impl Default for Blank {
    fn default() -> Self {
        Self::NOTHING.with(Holds::Terminal)
    }
}

impl Blank {
    /// Blanks no kind: only passwords are covered.
    pub const NOTHING: Self = Self(0);

    /// Blanks `kind` too.
    #[must_use]
    pub const fn with(self, kind: Holds) -> Self {
        Self(self.0 | Self::bit(kind))
    }

    /// Shows `kind`.
    #[must_use]
    pub const fn without(self, kind: Holds) -> Self {
        Self(self.0 & !Self::bit(kind))
    }

    /// Whether `kind` is blanked.
    pub const fn has(self, kind: Holds) -> bool {
        self.0 & Self::bit(kind) != 0
    }

    const fn bit(kind: Holds) -> u8 {
        match kind {
            Holds::Plain => 1,
            Holds::Recorded => 2,
            Holds::Terminal => 4,
        }
    }
}

/// Marks where each layer's shapes end, at the end of a pass.
pub(crate) fn mark(ctx: &Context) -> Marked {
    let spots = crate::context::spots(ctx);
    let mut known = vec![LayerId::background()];
    known.extend(ctx.memory(|m| m.layer_ids().collect::<Vec<_>>()));
    known.extend(ctx.viewport(|v| {
        v.this_pass
            .widgets
            .layers()
            .map(|l| *l.0)
            .collect::<Vec<_>>()
    }));
    known.extend(spots.list.iter().map(|s| s.layer));
    let mut layers: Vec<(LayerId, usize)> = Vec::new();
    ctx.graphics_mut(|graphics| {
        for layer in known {
            let Some(list) = graphics.get_mut(layer) else {
                continue;
            };
            if list.is_empty() || layers.iter().any(|(l, _)| *l == layer) {
                continue;
            }
            let end = PaintCallback {
                rect: Rect::NOTHING,
                callback: Arc::new(End(layers.len())),
            };
            layers.push((layer, list.next_idx().0));
            list.add(Rect::NOTHING, Shape::Callback(end));
        }
    });
    Marked { layers, spots }
}

fn end_of(shape: &ClippedShape) -> Option<usize> {
    match &shape.shape {
        Shape::Callback(call) => call.callback.downcast_ref::<End>().map(|end| end.0),
        _ => None,
    }
}

impl Marked {
    /// Takes the marks out of `shapes` and reads the layers; `None` when that cannot be done for sure.
    pub(crate) fn read(self, ctx: &Context, shapes: &mut Vec<ClippedShape>) -> Option<Vec<Sheet>> {
        let sheets = self.sheets(ctx, shapes);
        shapes.retain(|shape| end_of(shape).is_none());
        sheets.filter(|_| !self.spots.is_over)
    }

    fn sheets(&self, ctx: &Context, shapes: &[ClippedShape]) -> Option<Vec<Sheet>> {
        let ends = shapes.iter().enumerate();
        let ends: Vec<_> = ends.filter_map(|(at, s)| Some((at, end_of(s)?))).collect();
        if ends.len() != self.layers.len() {
            return None;
        }
        let pixel = 1.0 / ctx.pixels_per_point();
        let mut sheets = Vec::new();
        let mut from = 0;
        for (at, index) in ends {
            let (layer, count) = *self.layers.get(index)?;
            let start = at.checked_sub(count).filter(|start| *start >= from)?;
            // painted on a layer that has neither an area nor a widget
            sheets.push(Sheet::of(&shapes[from..start], pixel));
            let mut sheet = Sheet::of(&shapes[start..at], pixel);
            sheet.layer = Some(layer);
            let to_global = ctx.layer_transform_to_global(layer).unwrap_or_default();
            sheet.spots = patches(&self.spots.list, layer, to_global);
            sheets.push(sheet);
            from = at + 1;
        }
        sheets.push(Sheet::of(&shapes[from..], pixel));
        sheets.retain(|sheet| !(sheet.painted.is_empty() && sheet.spots.is_empty()));
        Some(sheets)
    }
}

fn patches(spots: &[Spot], layer: LayerId, to_global: TSTransform) -> Vec<Patch> {
    let own: Vec<&Spot> = spots.iter().filter(|s| s.layer == layer).collect();
    let inner = |outer: &Spot| {
        let inside = own.iter().enumerate().filter(|(_, s)| s.is_in(outer));
        inside.map(|(at, _)| at).collect()
    };
    own.iter()
        .map(|spot| Patch {
            rect: to_global * spot.rect,
            holds: spot.holds,
            inner: inner(spot),
        })
        .collect()
}

/// The opaque rectangles of each layer that has any, back to front, while a pass ends.
pub(crate) fn covers(ctx: &Context) -> Vec<(LayerId, Vec<Rect>)> {
    let mut layers: Vec<LayerId> = ctx.memory(|m| m.layer_ids().collect());
    if !layers.contains(&LayerId::background()) {
        layers.insert(0, LayerId::background());
    }
    layers.sort_by_key(|layer| layer.order);
    let pixel = 1.0 / ctx.pixels_per_point();
    let opaque = |layer: LayerId| {
        let mut opaque = ctx.graphics(|graphics| {
            let shapes = graphics
                .get(layer)
                .into_iter()
                .flat_map(|l| l.all_entries());
            let mut sheet = Sheet::default();
            shapes.for_each(|s| sheet.hide(s, pixel));
            sheet.opaque
        });
        let to_global = ctx.layer_transform_to_global(layer).unwrap_or_default();
        opaque.iter_mut().for_each(|rect| *rect = to_global * *rect);
        (layer, opaque)
    };
    layers.into_iter().map(opaque).collect()
}

/// Whether something opaque on a layer over `layer` hides all of `rect`.
pub(crate) fn is_under(covers: &[(LayerId, Vec<Rect>)], layer: LayerId, rect: Rect) -> bool {
    let own = covers.iter().position(|(l, _)| *l == layer);
    let above = match own {
        Some(own) => &covers[own + 1..],
        // one without an area is over all others of its order
        None => {
            let from = covers.partition_point(|(l, _)| l.order <= layer.order);
            &covers[from..]
        }
    };
    above
        .iter()
        .filter(|(l, _)| l.order != Order::Debug)
        .any(|(_, opaque)| opaque.iter().any(|o| o.contains_rect(rect)))
}

impl Sheet {
    /// `pixel` is the size of one, in points.
    fn of(shapes: &[ClippedShape], pixel: f32) -> Self {
        let mut sheet = Self::default();
        for shape in shapes {
            sheet.paint(shape);
            sheet.hide(shape, pixel);
        }
        if sheet.painted.len() > PAINTED_MAX {
            let around = sheet.painted.iter().copied().reduce(Rect::union);
            sheet.painted = around.into_iter().collect();
        }
        sheet
    }

    fn paint(&mut self, shape: &ClippedShape) {
        let to_screen = shape.transform_after_tessellation;
        self.paint_shape(&shape.shape, shape.clip_rect, to_screen);
    }

    fn paint_shape(&mut self, shape: &Shape, clip: Rect, to_screen: TSTransform) {
        let rect = match shape {
            Shape::Vec(shapes) => {
                return shapes
                    .iter()
                    .for_each(|s| self.paint_shape(s, clip, to_screen));
            }
            // a shadow tells nothing
            Shape::Rect(rect) if rect.blur_width > 0.0 && rect.brush.is_none() => return,
            shape => to_screen * shape.visual_bounding_rect(),
        };
        let rect = if rect.any_nan() || clip.any_nan() {
            Rect::EVERYTHING
        } else {
            rect.intersect(clip)
        };
        // the last few are enough to look at: a row of cells on its ground, text on its button
        let is_known = |rect: Rect| {
            let first = self.painted.iter().take(8);
            let last = self.painted.iter().rev().take(8);
            first.chain(last).any(|p| p.contains_rect(rect))
        };
        if rect.is_positive() && !is_known(rect) {
            self.painted.push(rect);
        }
    }

    fn hide(&mut self, shape: &ClippedShape, pixel: f32) {
        let to_screen = shape.transform_after_tessellation;
        self.hide_shape(&shape.shape, shape.clip_rect, to_screen, pixel);
    }

    fn hide_shape(&mut self, shape: &Shape, clip: Rect, to_screen: TSTransform, pixel: f32) {
        match shape {
            Shape::Vec(shapes) => shapes
                .iter()
                .for_each(|s| self.hide_shape(s, clip, to_screen, pixel)),
            Shape::Rect(rect) => {
                let room = OPAQUE_MAX.saturating_sub(self.opaque.len());
                let parts =
                    opaque(rect, pixel).map(|r| (to_screen * r).intersect(clip.shrink(pixel)));
                let seen = parts
                    .into_iter()
                    .filter(|r| r.is_positive() && !r.any_nan());
                self.opaque.extend(seen.take(room));
            }
            _ => {}
        }
    }

    /// Whether some of `rect`, a widget's, is private or untold.
    fn is_private(&self, rect: Rect, blank: Blank) -> bool {
        /// How far a widget may reach out of what was told for it, in points: a frame's line, a rounding.
        const OUT: f32 = 1.0;
        let covers = |patch: &Patch| patch.rect.expand(OUT).contains_rect(rect);
        let shown = |patch: &Patch| !blank.has(patch.holds) && covers(patch);
        let is_told = !blank.has(Holds::Terminal) || self.spots.iter().any(shown);
        let is_hit = self.spots.iter().any(|patch| {
            blank.has(patch.holds)
                && patch.rect.intersect(rect).is_positive()
                && !patch.inner.iter().any(|at| shown(&self.spots[*at]))
        });
        !is_told || is_hit
    }

    /// Lays this layer over `below`.
    fn lay(&self, below: &mut [Pixel], own: &mut [Pixel], grid: &Grid, blank: Blank) {
        own.fill(Pixel::Empty);
        let shown = |patch: &Patch| !blank.has(patch.holds);
        for patch in self.spots.iter().filter(|p| shown(p)) {
            grid.fill(own, grid.inside(patch.rect), |_| Pixel::Shown);
        }
        for patch in self.spots.iter().filter(|p| !shown(p)) {
            let inner = patch.inner.iter().map(|at| &self.spots[*at]);
            let holes: Vec<_> = inner
                .filter(|p| shown(p))
                .map(|p| grid.inside(p.rect))
                .collect();
            grid.fill_around(own, grid.touched(patch.rect), &holes, Pixel::Private);
        }
        let untold = if blank.has(Holds::Terminal) {
            Pixel::Untold
        } else {
            Pixel::Shown
        };
        for rect in &self.painted {
            grid.fill(own, grid.touched(*rect), |was| match was {
                Pixel::Empty => untold,
                was => was,
            });
        }
        for rect in &self.opaque {
            grid.fill(below, grid.inside(*rect), |_| Pixel::Empty);
        }
        for (below, own) in below.iter_mut().zip(own) {
            *below = match (*below, *own) {
                (was, Pixel::Empty) => was,
                (_, Pixel::Private) | (Pixel::Private, _) => Pixel::Private,
                (_, Pixel::Untold) | (Pixel::Untold, _) => Pixel::Untold,
                (_, Pixel::Shown) => Pixel::Shown,
            };
        }
    }
}

/// What `shape` hides for sure: two rectangles that leave its corners out, or empty ones.
fn opaque(shape: &RectShape, pixel: f32) -> [Rect; 2] {
    let is_opaque = shape.fill.a() == u8::MAX
        && shape.brush.is_none()
        && shape.blur_width <= 0.0
        && shape.angle == 0.0;
    if !is_opaque {
        return [Rect::NOTHING; 2];
    }
    let line = match shape.stroke_kind {
        StrokeKind::Outside => 0.0,
        StrokeKind::Middle | StrokeKind::Inside => shape.stroke.width,
    };
    let radius = shape.corner_radius;
    let corner = radius.nw.max(radius.ne).max(radius.sw).max(radius.se);
    let (side, corner) = (pixel + line, f32::from(corner));
    [
        shape.rect.shrink2(vec2(side + corner, side)),
        shape.rect.shrink2(vec2(side, side + corner)),
    ]
}

impl Grounds {
    pub(crate) fn add(&mut self, ground: Option<Vec<Sheet>>) {
        match ground {
            Some(ground) if self.list.last() == Some(&ground) => {}
            Some(ground) if self.list.len() < GROUNDS_MAX => self.list.push(ground),
            _ => self.is_lost = true,
        }
    }

    fn is_unsure(&self) -> bool {
        self.is_lost || self.list.is_empty()
    }

    /// Whether the text of a widget at `rect` on `layer` is private, going by the newest frame.
    pub(crate) fn is_private(&self, layer: LayerId, rect: Rect, blank: Blank) -> bool {
        if blank == Blank::NOTHING {
            return false;
        }
        let Some(ground) = self.list.last().filter(|_| !self.is_unsure()) else {
            return true;
        };
        match ground.iter().find(|sheet| sheet.layer == Some(layer)) {
            Some(sheet) => sheet.is_private(rect, blank),
            None => blank.has(Holds::Terminal),
        }
    }

    /// The told rectangles of a blanked kind, in every frame, each once.
    pub(crate) fn told(&self, blank: Blank) -> Vec<(Rect, Holds)> {
        let mut told = Vec::new();
        let patches = self.list.iter().flatten().flat_map(|sheet| &sheet.spots);
        for patch in patches.filter(|p| blank.has(p.holds)) {
            let one = (patch.rect, patch.holds);
            if !told.contains(&one) {
                told.push(one);
            }
        }
        told
    }

    /// What to blank of `grid` in a frame of `size` pixels: what is private in any of the frames.
    pub(crate) fn mask(&self, grid: Grid, size: [usize; 2], blank: Blank) -> Mask {
        // one pixel more on each side: what is just outside blanks its neighbours too
        let wide = Grid {
            min: grid.min.map(|at| at.saturating_sub(1)),
            end: [0, 1].map(|axis| (grid.end[axis] + 1).min(size[axis])),
            ..grid
        };
        let count = wide.width() * wide.height();
        let mut mask = Mask {
            grid: wide,
            bits: vec![false; count],
            untold: false,
        };
        if blank == Blank::NOTHING {
            return mask.within(grid);
        }
        if self.is_unsure() {
            mask.bits.fill(true);
            mask.untold = true;
            return mask.within(grid);
        }
        let mut own = vec![Pixel::Empty; count];
        for ground in &self.list {
            let mut pixels = vec![Pixel::Empty; count];
            for sheet in ground {
                sheet.lay(&mut pixels, &mut own, &wide, blank);
            }
            mask.add(&pixels, blank);
        }
        mask.spread();
        mask.within(grid)
    }
}

impl Mask {
    fn add(&mut self, pixels: &[Pixel], blank: Blank) {
        for (bit, pixel) in self.bits.iter_mut().zip(pixels) {
            let is_untold = match pixel {
                Pixel::Shown => continue,
                Pixel::Private => false,
                Pixel::Untold | Pixel::Empty => true,
            };
            if is_untold && !blank.has(Holds::Terminal) {
                continue;
            }
            *bit = true;
            self.untold |= is_untold;
        }
    }

    /// Blanks the pixels next to a blanked one: the soft edge of a shape reaches there.
    fn spread(&mut self) {
        let (w, h) = (self.grid.width(), self.grid.height());
        for row in self.bits.chunks_exact_mut(w.max(1)) {
            let mut before = false;
            for x in 0..w {
                let was = row[x];
                row[x] = was || before || row.get(x + 1).is_some_and(|next| *next);
                before = was;
            }
        }
        let mut before = vec![false; w];
        for y in 0..h {
            let (above, below) = self.bits.split_at_mut((y + 1) * w);
            let row = &mut above[y * w..];
            for (x, bit) in row.iter_mut().enumerate() {
                let was = *bit;
                *bit = was || before[x] || below.get(x).is_some_and(|next| *next);
                before[x] = was;
            }
        }
    }

    fn within(self, grid: Grid) -> Self {
        let (from, w) = (self.grid, self.grid.width());
        let rows = grid.min[1] - from.min[1]..grid.end[1] - from.min[1];
        let columns = grid.min[0] - from.min[0]..grid.end[0] - from.min[0];
        let bits = rows
            .flat_map(|y| &self.bits[y * w + columns.start..y * w + columns.end])
            .copied()
            .collect();
        Self { grid, bits, ..self }
    }

    /// Whether each pixel is blanked, row by row.
    pub(crate) fn bits(&self) -> &[bool] {
        &self.bits
    }

    /// Whether any pixel wholly in `rect`, in points of the window, is blanked.
    pub(crate) fn hits(&self, rect: Rect) -> bool {
        let [columns, mut rows] = self.grid.inside(rect);
        let w = self.grid.width();
        rows.any(|y| self.bits[y * w + columns.start..y * w + columns.end].contains(&true))
    }
}

impl Grid {
    fn width(&self) -> usize {
        self.end[0] - self.min[0]
    }

    fn height(&self) -> usize {
        self.end[1] - self.min[1]
    }

    /// The columns and rows `rect`, in points, only touches; all of them for one that is no number.
    fn touched(&self, rect: Rect) -> [Range<usize>; 2] {
        if rect.any_nan() {
            return [0..self.width(), 0..self.height()];
        }
        self.spans(|axis, end| {
            let from = down(rect.min[axis] * self.pixels_per_point, end);
            from..up(rect.max[axis] * self.pixels_per_point, end)
        })
    }

    /// The columns and rows that are wholly in `rect`.
    fn inside(&self, rect: Rect) -> [Range<usize>; 2] {
        if rect.any_nan() {
            return [0..0, 0..0];
        }
        self.spans(|axis, end| {
            let from = up(rect.min[axis] * self.pixels_per_point, end);
            from..down(rect.max[axis] * self.pixels_per_point, end)
        })
    }

    fn spans(&self, of: impl Fn(usize, usize) -> Range<usize>) -> [Range<usize>; 2] {
        [0, 1].map(|axis| {
            let (min, end) = (self.min[axis], self.end[axis]);
            let span = of(axis, end);
            let from = span.start.max(min);
            from - min..span.end.max(from) - min
        })
    }

    fn fill<T: Copy>(
        &self,
        pixels: &mut [T],
        [columns, rows]: [Range<usize>; 2],
        with: impl Fn(T) -> T,
    ) {
        let w = self.width();
        for y in rows {
            for pixel in &mut pixels[y * w + columns.start..y * w + columns.end] {
                *pixel = with(*pixel);
            }
        }
    }

    /// Fills the span with `with`, except what is in one of `holes`.
    fn fill_around(
        &self,
        pixels: &mut [Pixel],
        [columns, rows]: [Range<usize>; 2],
        holes: &[[Range<usize>; 2]],
        with: Pixel,
    ) {
        let w = self.width();
        for y in rows {
            let mut here: Vec<&Range<usize>> = holes
                .iter()
                .filter(|[_, rows]| rows.contains(&y))
                .map(|[columns, _]| columns)
                .collect();
            here.sort_by_key(|hole| hole.start);
            let mut from = columns.start;
            for hole in here {
                if hole.start > from {
                    pixels[y * w + from..y * w + hole.start.min(columns.end)].fill(with);
                }
                from = from.max(hole.end);
            }
            if from < columns.end {
                pixels[y * w + from..y * w + columns.end].fill(with);
            }
        }
    }
}
