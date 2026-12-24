//! A PNG as it is: every pixel, decoded through [`ve_report::png`] while it is in sight.

use egui::{
    Color32, ColorImage, Rect, ScrollArea, Sense, TextureHandle, TextureOptions, Ui, Vec2,
    WidgetInfo, WidgetType, pos2, vec2,
};
use ve_i18n::t;
use ve_report::png::{self, PngError, Rgba, Size};
use ve_theme::props::notice;
use ve_theme::{Tip, Tone};

/// The longest side of a texture, pixels: what every graphics card takes. A larger picture is drawn in tiles.
const TILE_SIDE: usize = 2048;

/// One texture of a picture.
struct Tile {
    /// Its place in the picture, pixels.
    at: Rect,
    texture: TextureHandle,
}

enum Pixels {
    /// Out of sight, so not in memory.
    Unloaded,
    Loaded(Vec<Tile>),
    /// They cannot be decoded: why.
    Broken(String),
}

/// How a picture is shown; its file stays with the part.
pub(crate) struct Picture {
    size: Size,
    pixels: Pixels,
    /// A pixel of the picture is one of the screen, and it scrolls sideways; else it fits the width.
    is_full_size: bool,
}

impl Picture {
    /// The picture in the file `png`, measured but not yet decoded.
    pub(crate) fn new(png: &[u8]) -> Result<Self, PngError> {
        Ok(Self {
            size: png::size(png)?,
            pixels: Pixels::Unloaded,
            is_full_size: false,
        })
    }

    /// Draws `png`, the file this was made from.
    pub(crate) fn show(&mut self, ui: &mut Ui, png: &[u8]) {
        if let Pixels::Broken(why) = &self.pixels {
            notice(ui, Tone::Crit, t!("picture-broken", why = why.as_str()));
            return;
        }
        let full = vec2(self.size.width as f32, self.size.height as f32) / ui.pixels_per_point();
        let shrink = (ui.available_width() / full.x).min(1.0);
        if self.is_full_size && shrink < 1.0 {
            ScrollArea::horizontal()
                .id_salt("picture")
                .show(ui, |ui| self.paint(ui, png, full, Sense::click()));
        } else if shrink < 1.0 {
            self.paint(ui, png, full * shrink, Sense::click());
        } else {
            self.paint(ui, png, full, Sense::hover());
        }
    }

    fn paint(&mut self, ui: &mut Ui, png: &[u8], size: Vec2, sense: Sense) {
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let name = t!(
            "picture-size",
            width = self.size.width,
            height = self.size.height
        );
        let enabled = ui.is_enabled();
        if sense.senses_click() {
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, &name));
            if response.clicked() {
                self.is_full_size = !self.is_full_size;
            }
            let does = if self.is_full_size {
                t!("picture-size.fit")
            } else {
                t!("picture-size.full")
            };
            Tip::new(name).text(does).show(response);
        } else {
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Image, enabled, &name));
        }
        if !ui.is_rect_visible(rect) {
            self.pixels = Pixels::Unloaded;
            return;
        }
        if matches!(self.pixels, Pixels::Unloaded) {
            self.pixels = match png::rgba(png) {
                Ok(rgba) => Pixels::Loaded(tiles(ui, &rgba)),
                Err(e) => Pixels::Broken(e.to_string()),
            };
        }
        if let Pixels::Loaded(tiles) = &self.pixels {
            let scale = rect.width() / self.size.width as f32;
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            for tile in tiles {
                let at = Rect::from_min_size(
                    rect.min + tile.at.min.to_vec2() * scale,
                    tile.at.size() * scale,
                );
                ui.painter()
                    .image(tile.texture.id(), at, whole, Color32::WHITE);
            }
        }
    }
}

/// The pixels of a picture as textures, each opaque: a transparent pixel still has a colour, and it leaves too.
fn tiles(ui: &Ui, picture: &Rgba) -> Vec<Tile> {
    let (width, height) = (picture.size.width as usize, picture.size.height as usize);
    let mut tiles = Vec::new();
    for top in (0..height).step_by(TILE_SIDE) {
        for left in (0..width).step_by(TILE_SIDE) {
            let size = [TILE_SIDE.min(width - left), TILE_SIDE.min(height - top)];
            let pixels = (top..top + size[1])
                .flat_map(|y| {
                    let start = (y * width + left) * 4;
                    picture.pixels[start..start + size[0] * 4]
                        .as_chunks::<4>()
                        .0
                })
                .map(|&[r, g, b, _]| Color32::from_rgb(r, g, b))
                .collect();
            tiles.push(Tile {
                at: Rect::from_min_size(
                    pos2(left as f32, top as f32),
                    vec2(size[0] as f32, size[1] as f32),
                ),
                texture: ui.ctx().load_texture(
                    "ve_report_ui picture",
                    ColorImage::new(size, pixels),
                    TextureOptions::LINEAR,
                ),
            });
        }
    }
    tiles
}
