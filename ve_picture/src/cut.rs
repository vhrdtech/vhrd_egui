//! Cutting a picture out of a frame: crop, blank, scale, mask, PNG.

use egui::{Color32, ColorImage, Pos2, Rect, Vec2, pos2, vec2};

#[cfg(feature = "png")]
use crate::PictureError;
use crate::blank::Grid;
use crate::shot::Part;
use crate::{Blank, Holds, Outline, Place, Shot};

/// What a blanked spot is filled with: a grey no theme uses for a surface of its own.
const BLANK: Color32 = Color32::from_rgb(110, 110, 118);

/// What to cut out of a [`Shot`].
#[derive(Clone, Copy, Debug)]
pub enum What<'a> {
    /// The whole window.
    Window,
    /// One tile or a part of one: only its own widgets, and what floats over it is blanked.
    Place(&'a Place),
    /// What a tool drew: everything outside its shape is blanked.
    Outline(&'a Outline),
}

/// Why a spot of a picture is blanked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// A password field.
    Secret,
    /// Something that is not part of the tile floats over it.
    Over,
    /// A widget that told it holds this ([`crate::tell`]), of a kind that was to be blanked.
    Holds(Holds),
}

/// A blanked spot of a [`Picture`], in its pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blanked {
    pub rect: Rect,
    pub why: Why,
}

/// A picture to give out: blanked, cut and scaled, with the widgets on it.
#[derive(Clone, Debug)]
pub struct Picture {
    pub image: ColorImage,
    /// Pixels of the picture per pixel of the frame, at most 1.
    pub scale: f32,
    /// The widgets on it, rectangles in the picture's pixels.
    pub parts: Vec<Part>,
    /// How many widgets of the frame are not looked at ([`crate::PARTS_MAX`]).
    pub left_out: usize,
    pub blanked: Vec<Blanked>,
    /// Whether some of it is blanked because no widget told what it holds ([`crate::tell`]). It has no entry in
    /// [`Self::blanked`].
    pub untold: bool,
    /// The picture's area in the window, in points.
    area: Rect,
}

impl Shot {
    /// Cuts `what` out, scaled down by `scale` (0 to 1) and further until it has at most `pixels_max` pixels.
    /// `None` when nothing of it is inside the window.
    ///
    /// Only passwords are blanked. For a picture that leaves the person's hands take [`Self::picture_without`].
    pub fn picture(&self, what: What<'_>, scale: f32, pixels_max: usize) -> Option<Picture> {
        self.picture_without(Blank::NOTHING, what, scale, pixels_max)
    }

    /// As [`Self::picture`], with everything of the kinds in `blank` covered, and without the names and texts of
    /// the widgets there.
    ///
    /// It goes by what the widgets told with [`crate::tell`]; a widget that told nothing holds
    /// [`Holds::Terminal`]. Something private is covered where it shows through what lies over it, and what is
    /// over it is shown where that is opaque.
    pub fn picture_without(
        &self,
        blank: Blank,
        what: What<'_>,
        scale: f32,
        pixels_max: usize,
    ) -> Option<Picture> {
        let wanted = match what {
            What::Window => self.rect(),
            What::Place(place) => place.rect,
            What::Outline(outline) => outline.bounds(),
        };
        let crop = Crop::of(self, wanted)?;
        let scale = crop.scale(scale, pixels_max);
        let mut image = crop.cut(&self.image);
        let blanks = self.blanks(what);
        for (rect, _) in &blanks {
            crop.blank(&mut image, *rect);
        }
        let mask = self
            .grounds
            .mask(crop.grid(), self.image.resolution(), blank);
        for (pixel, is_blank) in image.pixels_mut().iter_mut().zip(mask.bits()) {
            if *is_blank {
                *pixel = BLANK;
            }
        }
        let told = self.grounds.told(blank).into_iter();
        let told = told.filter(|(rect, _)| mask.hits(*rect));
        let blanks = blanks
            .into_iter()
            .chain(told.map(|(rect, holds)| (rect, Why::Holds(holds))));
        let image = shrink(&image, scale);
        let mut picture = Picture {
            image,
            scale,
            parts: Vec::new(),
            left_out: self.left_out(),
            blanked: Vec::new(),
            untold: mask.untold,
            area: crop.area(self.pixels_per_point()),
        };
        picture.blanked = blanks
            .filter_map(|(rect, why)| {
                let rect = picture.at(rect)?;
                Some(Blanked { rect, why })
            })
            .collect();
        picture.parts = self.parts_of(what, blank, &picture);
        if let What::Outline(outline) = what {
            picture.mask(outline);
        }
        Some(picture)
    }

    fn blanks(&self, what: What<'_>) -> Vec<(Rect, Why)> {
        let secrets = self.secrets.iter().map(|r| (r.expand(1.0), Why::Secret));
        let over = match what {
            What::Place(place) => self.above(place.layer),
            What::Window | What::Outline(_) => Vec::new(),
        };
        secrets
            .chain(over.into_iter().map(|r| (r, Why::Over)))
            .collect()
    }

    fn parts_of(&self, what: What<'_>, blank: Blank, picture: &Picture) -> Vec<Part> {
        let is_on = |part: &&Part| {
            let is_of = match what {
                What::Window => true,
                What::Place(place) => self.is_in(part.id, place.root),
                What::Outline(outline) => outline.touches(part.rect),
            };
            is_of && !self.is_covered(part) && !self.is_private(part, blank)
        };
        let cut = |part: &Part| {
            let rect = picture.at(part.rect)?;
            let mut part = part.clone();
            // a long text of which the picture shows a corner is not on the picture
            if part.rect.intersect(picture.area).area() < 0.5 * part.rect.area() {
                part.value.clear();
            }
            part.rect = rect;
            Some(part)
        };
        self.parts().iter().filter(is_on).filter_map(cut).collect()
    }
}

impl Picture {
    /// Width and height in pixels.
    pub fn size(&self) -> [usize; 2] {
        self.image.resolution()
    }

    /// Where `rect`, in points of the window, is on the picture, in its pixels; `None` when it is not.
    pub fn at(&self, rect: Rect) -> Option<Rect> {
        let seen = rect.intersect(self.area);
        if !seen.is_positive() {
            return None;
        }
        let per_point = self.pixels() / self.area.size();
        let to = |p: Pos2| ((p - self.area.min) * per_point).to_pos2();
        Some(Rect::from_min_max(to(seen.min), to(seen.max)))
    }

    fn pixels(&self) -> Vec2 {
        let [w, h] = self.image.resolution();
        vec2(float(w), float(h))
    }

    /// Blanks everything outside the drawn shape.
    fn mask(&mut self, outline: &Outline) {
        let [w, h] = self.image.resolution();
        let points_per = self.area.size() / self.pixels();
        let inside = outline.raster([w, h], self.area.min, points_per);
        for (pixel, inside) in self.image.pixels_mut().iter_mut().zip(inside) {
            if !inside {
                *pixel = BLANK;
            }
        }
    }

    /// The same picture, `by` (0 to 1) as wide and high.
    #[cfg(feature = "png")]
    fn smaller(mut self, by: f32) -> Self {
        let was = self.pixels();
        self.image = shrink(&self.image, by);
        let ratio = self.pixels() / was;
        let fit = |r: Rect| {
            Rect::from_min_max(
                (r.min.to_vec2() * ratio).to_pos2(),
                (r.max.to_vec2() * ratio).to_pos2(),
            )
        };
        self.parts.iter_mut().for_each(|p| p.rect = fit(p.rect));
        self.blanked.iter_mut().for_each(|b| b.rect = fit(b.rect));
        self.scale *= by;
        self
    }

    /// The picture as a PNG of at most `bytes_max` bytes, made smaller until it fits.
    #[cfg(feature = "png")]
    pub fn png(self, bytes_max: usize) -> Result<(Self, Vec<u8>), PictureError> {
        /// A picture that is still too big after so many steps is asked to fit a limit no picture fits.
        const STEPS_MAX: usize = 8;
        let mut picture = self;
        for _ in 0..STEPS_MAX {
            let bytes = encode(&picture.image).map_err(|_| PictureError::Encode)?;
            if bytes.len() <= bytes_max {
                return Ok((picture, bytes));
            }
            let by = (float(bytes_max) / float(bytes.len())).sqrt() * 0.9;
            picture = picture.smaller(by.clamp(0.1, 0.9));
        }
        Err(PictureError::TooBig)
    }
}

#[cfg(feature = "png")]
fn encode(image: &ColorImage) -> Result<Vec<u8>, png::EncodingError> {
    let side = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut bytes,
        side(image.resolution()[0]),
        side(image.resolution()[1]),
    );
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    let rgb: Vec<u8> = image
        .pixels()
        .iter()
        .flat_map(|c| [c.r(), c.g(), c.b()])
        .collect();
    writer.write_image_data(&rgb)?;
    writer.finish()?;
    Ok(bytes)
}

/// The pixels of a frame a picture is made of.
struct Crop {
    min: [usize; 2],
    size: [usize; 2],
    pixels_per_point: f32,
}

impl Crop {
    fn of(shot: &Shot, wanted: Rect) -> Option<Self> {
        let pixels_per_point = shot.pixels_per_point();
        let seen = wanted.intersect(shot.rect());
        if !seen.is_positive() {
            return None;
        }
        let [w, h] = shot.image.resolution();
        let min = [
            down(seen.min.x * pixels_per_point, w),
            down(seen.min.y * pixels_per_point, h),
        ];
        let max = [
            up(seen.max.x * pixels_per_point, w),
            up(seen.max.y * pixels_per_point, h),
        ];
        let size = [max[0].saturating_sub(min[0]), max[1].saturating_sub(min[1])];
        (size[0] > 0 && size[1] > 0).then_some(Self {
            min,
            size,
            pixels_per_point,
        })
    }

    fn grid(&self) -> Grid {
        Grid {
            min: self.min,
            end: [0, 1].map(|axis| self.min[axis] + self.size[axis]),
            pixels_per_point: self.pixels_per_point,
        }
    }

    /// Its area in the window, in points.
    fn area(&self, pixels_per_point: f32) -> Rect {
        let min = pos2(float(self.min[0]), float(self.min[1])) / pixels_per_point;
        let size = vec2(float(self.size[0]), float(self.size[1])) / pixels_per_point;
        Rect::from_min_size(min, size)
    }

    fn scale(&self, wanted: f32, pixels_max: usize) -> f32 {
        let pixels = float(self.size[0]) * float(self.size[1]);
        let fits = (float(pixels_max) / pixels).sqrt();
        let wanted = if wanted.is_finite() { wanted } else { 1.0 };
        wanted.min(fits).clamp(0.01, 1.0)
    }

    fn cut(&self, image: &ColorImage) -> ColorImage {
        let rows = self.min[1]..self.min[1] + self.size[1];
        let pixels = rows
            .flat_map(|y| {
                let from = y * image.resolution()[0] + self.min[0];
                image.pixels()[from..from + self.size[0]].iter().copied()
            })
            .collect();
        ColorImage::new(self.size, pixels)
    }

    /// Fills `rect`, in points of the window, in the cut picture; a pixel it only touches too.
    fn blank(&self, image: &mut ColorImage, rect: Rect) {
        let side = |axis: usize, from: f32, to: f32| {
            let end = self.min[axis] + self.size[axis];
            let from = down(from * self.pixels_per_point, end).max(self.min[axis]);
            let to = up(to * self.pixels_per_point, end).max(from);
            from - self.min[axis]..to - self.min[axis]
        };
        let columns = side(0, rect.min.x, rect.max.x);
        for y in side(1, rect.min.y, rect.max.y) {
            let row = y * self.size[0];
            image.pixels_mut()[row + columns.start..row + columns.end].fill(BLANK);
        }
    }
}

/// `image` scaled down, each pixel the mean of those it stands for.
fn shrink(image: &ColorImage, scale: f32) -> ColorImage {
    let [w, h] = image.resolution();
    let side = |n: usize| down((float(n) * scale).round(), n).max(1);
    let size = [side(w), side(h)];
    if size == image.resolution() {
        return image.clone();
    }
    let span = |i: usize, to: usize, from: usize| {
        let start = i * from / to;
        start..((i + 1) * from / to).max(start + 1)
    };
    let mut pixels = Vec::with_capacity(size[0] * size[1]);
    for y in 0..size[1] {
        let rows = span(y, size[1], h);
        for x in 0..size[0] {
            let columns = span(x, size[0], w);
            let mut sum = [0_usize; 3];
            for row in rows.clone() {
                for c in &image.pixels()[row * w + columns.start..row * w + columns.end] {
                    sum[0] += usize::from(c.r());
                    sum[1] += usize::from(c.g());
                    sum[2] += usize::from(c.b());
                }
            }
            let count = rows.len() * columns.len();
            let mean = |s: usize| u8::try_from(s / count).unwrap_or(u8::MAX);
            pixels.push(Color32::from_rgb(mean(sum[0]), mean(sum[1]), mean(sum[2])));
        }
    }
    ColorImage::new(size, pixels)
}

#[expect(clippy::cast_precision_loss, reason = "pixels and bytes of a picture")]
fn float(n: usize) -> f32 {
    n as f32
}

/// `x` rounded down to a pixel, 0 to `max`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a float cast saturates, and the sign is cut off first"
)]
pub(crate) fn down(x: f32, max: usize) -> usize {
    (x.max(0.0).floor() as usize).min(max)
}

/// `x` rounded up to a pixel, 0 to `max`.
pub(crate) fn up(x: f32, max: usize) -> usize {
    down(x.ceil(), max)
}
