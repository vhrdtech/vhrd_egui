//! [`ChartPainter`]: a scene as shapes of egui.

use std::sync::Arc;

use egui::epaint::TextShape;
use egui::text::LayoutJob;
use egui::{
    Color32, ColorImage, Context, FontId, Galley, Mesh, Painter, Pos2, Rect, Shape, TextureHandle,
    TextureOptions, Vec2, pos2, vec2,
};
use ve_chart::{Form, Measure, Palette, Part, Run, Scene, Text};

use crate::colours::paint;
use crate::pencil::{Pencil, Tools, empty};

/// How strong the layers are that are not looked at while another is.
const DIMMED: f32 = 0.25;
/// How strong the pattern of a gap is.
const HATCH_STRENGTH: f32 = 0.6;
/// How far the ground about a text reaches, in points.
const HALO: f32 = 1.5;

/// Measures with the fonts of a window.
pub struct Fonts<'a>(pub &'a Context);

impl Measure for Fonts<'_> {
    fn width(&self, text: &str, size: f32) -> f32 {
        let font = FontId::proportional(size);
        self.0
            .fonts_mut(|f| text.chars().map(|c| f.glyph_width(&font, c)).sum())
    }
}

/// How a scene is painted.
#[derive(Clone, Copy, Debug)]
pub struct Paint<'a> {
    /// The colours, of [`palette`](crate::palette()) mostly.
    pub palette: &'a Palette,
    /// The layers that stand out, by their pane and their number; none for all alike.
    pub lit: &'a [[usize; 2]],
}

/// Paints scenes. It keeps its triangles, texts and pictures from frame to frame, so a warm frame allocates nothing.
#[derive(Default)]
pub struct ChartPainter {
    pieces: Vec<Piece>,
    meshes: Vec<Arc<Mesh>>,
    meshes_used: usize,
    tools: Tools,
    words: Vec<Words>,
    words_used: usize,
    rasters: Vec<Raster>,
    rasters_used: usize,
    /// A galley that is another one once the fonts were made anew, and the pixels in a point.
    fonts: Option<(Arc<Galley>, f32)>,
}

/// What is drawn at once, in the order of the scene.
enum Piece {
    /// A mesh, cut at a rectangle.
    Mesh(usize, Option<Rect>),
    /// A text, whether with ground about it.
    Words {
        at: usize,
        pos: Pos2,
        colour: Color32,
        halo: Option<Color32>,
        /// Whether it is a number of an axis.
        is_number: bool,
    },
    Raster {
        at: usize,
        rect: Rect,
        clip: Rect,
        tint: Color32,
    },
}

struct Words {
    text: String,
    size: f32,
    galley: Arc<Galley>,
}

/// A picture of colours, in tiles no larger than a texture may be.
#[derive(Default)]
struct Raster {
    bytes: Vec<u8>,
    size: [u32; 2],
    heat: Vec<ve_chart::Rgb>,
    tiles: Vec<(TextureHandle, [usize; 4])>,
}

impl ChartPainter {
    /// Makes the shapes of `scene`, whose corner is at `origin`.
    pub fn build(&mut self, ctx: &Context, scene: &Scene, how: Paint<'_>, origin: Pos2) {
        self.pieces.clear();
        (self.meshes_used, self.words_used, self.rasters_used) = (0, 0, 0);
        let pixel = 1.0 / ctx.pixels_per_point();
        // an empty text allocates nothing, and its galley is a new one once the fonts are
        let sample = ctx.fonts_mut(|f| f.layout_job(LayoutJob::default()));
        let is_same = |(kept, px): &(Arc<Galley>, f32)| Arc::ptr_eq(kept, &sample) && *px == pixel;
        if !self.fonts.as_ref().is_some_and(is_same) {
            self.words.clear();
            self.fonts = Some((sample, pixel));
        }
        let origin = origin.to_vec2();
        for shape in scene.shapes() {
            let pane = scene.panes().get(shape.pane);
            let clip = pane.filter(|_| matches!(shape.part, Part::Layer(_)));
            let clip = clip.map(|p| screen(&p.rect, origin));
            let strength = match shape.part {
                Part::Layer(l) | Part::Name(l) | Part::Gap(l) | Part::Outside(l)
                    if !how.lit.is_empty() && !how.lit.contains(&[shape.pane, l]) =>
                {
                    DIMMED
                }
                _ => 1.0,
            };
            match &shape.form {
                Form::Text(text) => {
                    let is_number = matches!(shape.part, Part::Number(_));
                    self.text(ctx, scene, (text, is_number), (&how, strength), origin);
                }
                Form::Raster { rect, size, bytes } => {
                    let rect = screen(rect, origin);
                    let at = self.raster(ctx, scene.bytes(*bytes), *size, how.palette);
                    let clip = clip.unwrap_or(rect);
                    let tint = Color32::WHITE.gamma_multiply(strength);
                    self.pieces.push(Piece::Raster {
                        at,
                        rect,
                        clip,
                        tint,
                    });
                }
                form => {
                    let mesh = self.mesh(clip);
                    let mut pencil = Pencil {
                        mesh: mesh.0,
                        tools: mesh.1,
                        origin,
                        pixel,
                    };
                    let is_ruled =
                        matches!(shape.part, Part::Grid(_) | Part::Frame | Part::Axis(_));
                    draw(&mut pencil, scene, form, (how.palette, strength), is_ruled);
                }
            }
        }
    }

    /// Hands the shapes made last to `painter`.
    pub fn show(&self, painter: &Painter) {
        self.show_but(painter, |_| false);
    }

    /// As [`Self::show`], without the numbers of the axes that something else will cover, by where they are.
    pub fn show_but(&self, painter: &Painter, is_covered: impl Fn(Rect) -> bool) {
        for piece in &self.pieces {
            match piece {
                Piece::Mesh(at, clip) => {
                    let mesh = &self.meshes[*at];
                    if mesh.is_empty() {
                        continue;
                    }
                    let shape = Shape::Mesh(Arc::clone(mesh));
                    match clip {
                        Some(clip) => painter
                            .with_clip_rect(clip.intersect(painter.clip_rect()))
                            .add(shape),
                        None => painter.add(shape),
                    };
                }
                Piece::Words {
                    at,
                    pos,
                    colour,
                    halo,
                    is_number,
                } => {
                    let galley = &self.words[*at].galley;
                    if *is_number && is_covered(Rect::from_min_size(*pos, galley.size())) {
                        continue;
                    }
                    let text = |pos: Pos2, colour: Color32| {
                        painter.add(TextShape::new(pos, Arc::clone(galley), colour));
                    };
                    if let Some(ground) = halo {
                        const SLANT: f32 = HALO * std::f32::consts::FRAC_1_SQRT_2;
                        for (x, y) in [(HALO, 0.0), (0.0, HALO), (SLANT, SLANT), (SLANT, -SLANT)] {
                            text(*pos + vec2(x, y), *ground);
                            text(*pos - vec2(x, y), *ground);
                        }
                    }
                    text(*pos, *colour);
                }
                Piece::Raster {
                    at,
                    rect,
                    clip,
                    tint,
                } => {
                    let raster = &self.rasters[*at];
                    let whole = raster.size.map(|v| v.max(1) as f32);
                    let painter = painter.with_clip_rect(clip.intersect(painter.clip_rect()));
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    for (texture, [x, y, w, h]) in &raster.tiles {
                        let to = |x: usize, y: usize| {
                            rect.lerp_inside(vec2(x as f32 / whole[0], y as f32 / whole[1]))
                        };
                        let part = Rect::from_min_max(to(*x, *y), to(x + w, y + h));
                        painter.image(texture.id(), part, uv, *tint);
                    }
                }
            }
        }
    }

    /// How many triangles the shapes made last have.
    pub fn triangles(&self) -> usize {
        let used = self.meshes.iter().take(self.meshes_used);
        used.map(|m| m.indices.len() / 3).sum()
    }

    /// The mesh on top of all that is cut at `clip`, a new one where another shape came between.
    fn mesh(&mut self, clip: Option<Rect>) -> (&mut Mesh, &mut Tools) {
        let top = match self.pieces.last() {
            Some(Piece::Mesh(at, cut)) if *cut == clip => Some(*at),
            _ => None,
        };
        let at = top.unwrap_or_else(|| {
            let at = self.meshes_used;
            self.meshes_used += 1;
            match self.meshes.get_mut(at) {
                // egui is done with the last frame's mesh, so its memory is free again
                Some(kept) => match Arc::get_mut(kept) {
                    Some(mesh) => empty(mesh),
                    None => *kept = Arc::default(),
                },
                None => self.meshes.push(Arc::default()),
            }
            self.pieces.push(Piece::Mesh(at, clip));
            at
        });
        (Arc::make_mut(&mut self.meshes[at]), &mut self.tools)
    }

    fn text(
        &mut self,
        ctx: &Context,
        scene: &Scene,
        (text, is_number): (&Text, bool),
        (how, strength): (&Paint<'_>, f32),
        origin: Vec2,
    ) {
        let words = scene.text(text.run);
        if words.is_empty() {
            return;
        }
        let at = self.words_used;
        self.words_used += 1;
        let is_same = |w: &Words| w.text == words && w.size == text.size;
        if !self.words.get(at).is_some_and(is_same) {
            let font = FontId::proportional(text.size);
            let galley =
                ctx.fonts_mut(|f| f.layout_no_wrap(words.to_owned(), font, Color32::PLACEHOLDER));
            let new = Words {
                text: words.to_owned(),
                size: text.size,
                galley,
            };
            match self.words.get_mut(at) {
                Some(slot) => *slot = new,
                None => self.words.push(new),
            }
        }
        let galley = &self.words[at].galley;
        let base = galley.rows.first().map_or(0.0, |row| {
            row.pos.y + row.glyphs.first().map_or(0.0, |g| g.pos.y)
        });
        // the middle of the figures is 0.35 of the size over their base line, as in an SVG
        let pos = pos2(
            text.at[0] - galley.size().x / 2.0,
            text.at[1] + text.size * 0.35 - base,
        );
        self.pieces.push(Piece::Words {
            at,
            pos: pos + origin,
            colour: paint(how.palette.of(text.ink), strength),
            halo: text.halo.then(|| paint(how.palette.ground, 1.0)),
            is_number,
        });
    }

    /// The number of the raster that shows `bytes`.
    fn raster(&mut self, ctx: &Context, bytes: &[u8], size: [u32; 2], palette: &Palette) -> usize {
        let at = self.rasters_used;
        self.rasters_used += 1;
        if self.rasters.len() <= at {
            self.rasters.push(Raster::default());
        }
        let raster = &mut self.rasters[at];
        if raster.bytes != bytes || raster.size != size || raster.heat != *palette.heat {
            raster.fill(ctx, bytes, size, palette);
        }
        at
    }
}

impl Raster {
    fn fill(&mut self, ctx: &Context, bytes: &[u8], size: [u32; 2], palette: &Palette) {
        self.bytes.clear();
        self.bytes.extend_from_slice(bytes);
        self.size = size;
        self.heat.clear();
        self.heat.extend_from_slice(&palette.heat);
        let side = ctx.input(|i| i.max_texture_side).max(1);
        let [w, h] = size.map(|v| v as usize);
        let mut colours = [Color32::TRANSPARENT; 256];
        for (strength, colour) in (0..=u8::MAX).zip(&mut colours).skip(1) {
            *colour = paint(palette.heat_at(strength), 1.0);
        }
        let mut old = std::mem::take(&mut self.tiles).into_iter();
        for y in (0..h).step_by(side) {
            for x in (0..w).step_by(side) {
                let tile = [x, y, side.min(w - x), side.min(h - y)];
                let rows =
                    (y..y + tile[3]).filter_map(|y| bytes.get(y * w + x..y * w + x + tile[2]));
                let pixels: Vec<Color32> =
                    rows.flatten().map(|b| colours[usize::from(*b)]).collect();
                if pixels.len() != tile[2] * tile[3] {
                    continue;
                }
                let image = ColorImage::new([tile[2], tile[3]], pixels);
                let texture = match old.next() {
                    Some((mut texture, _)) => {
                        texture.set(image, TextureOptions::NEAREST);
                        texture
                    }
                    None => ctx.load_texture("ve_chart", image, TextureOptions::NEAREST),
                };
                self.tiles.push((texture, tile));
            }
        }
    }
}

fn screen(rect: &ve_chart::Rect, origin: Vec2) -> Rect {
    let to = |[x, y]: [f32; 2]| pos2(x, y) + origin;
    Rect::from_min_max(to(rect.min), to(rect.max))
}

/// Everything that is no text and no raster.
fn draw(
    pencil: &mut Pencil<'_>,
    scene: &Scene,
    form: &Form,
    (palette, strength): (&Palette, f32),
    is_ruled: bool,
) {
    let points = |run: &Run| scene.points(*run);
    match form {
        Form::Line {
            points: run,
            stroke,
        } => {
            let look = (stroke.width, paint(palette.of(stroke.ink), strength));
            let dashes = (stroke.dash.pattern(), is_ruled);
            pencil.line(points(run).iter().copied(), look, dashes);
        }
        Form::Segments {
            points: run,
            stroke,
        } => {
            let look = (stroke.width, paint(palette.of(stroke.ink), strength));
            for pair in points(run).as_chunks::<2>().0 {
                // sticks and rules along the pixels are as sharp as the grid
                pencil.line(pair.iter().copied(), look, (stroke.dash.pattern(), true));
            }
        }
        Form::Strip {
            points: run,
            ink,
            strength: own,
        } => {
            pencil.strip(points(run), paint(palette.of(*ink), own * strength));
        }
        Form::Fill {
            points: run,
            ink,
            strength: own,
        } => {
            pencil.fill(points(run), paint(palette.of(*ink), own * strength));
        }
        Form::Rects {
            points: run,
            ink,
            strength: own,
        } => {
            let colour = paint(palette.of(*ink), own * strength);
            for [a, b] in points(run).as_chunks::<2>().0 {
                let (a, b) = (pencil.at(*a), pencil.at(*b));
                pencil.rect(a, b, colour);
            }
        }
        Form::Symbols {
            points: run,
            symbol,
            size,
            ink,
        } => {
            let colour = paint(palette.of(*ink), strength);
            pencil.symbols(points(run), (*symbol, *size), colour);
        }
        Form::Hatch { rect, why } => {
            pencil.hatch(rect, *why, paint(palette.quiet, HATCH_STRENGTH * strength));
        }
        Form::Raster { .. } | Form::Text(_) => {}
    }
}
