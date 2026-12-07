//! Painting on the pixel grid: every quad the top bar draws starts and ends on a whole pixel, rounded corners
//! are rasterised here into per-pixel coverage and shadows are stacked whole-pixel layers, so egui's edge
//! feathering never runs.

use egui::cache::{ComputerMut, FrameCache};
use egui::epaint::{Mesh, Shadow};
use egui::{Color32, Context, Pos2, Rect, Shape, pos2, vec2};

/// Samples per pixel side when rasterising coverage (4 by 4: 17 levels of alpha).
const SAMPLES: usize = 4;

/// A mesh being built in whole pixels for one `pixels_per_point`.
pub(crate) struct Pixels {
    ppp: f32,
    mesh: Mesh,
}

impl Pixels {
    pub(crate) fn new(ppp: f32) -> Self {
        Self {
            ppp,
            mesh: Mesh::default(),
        }
    }

    /// One pixel, in points.
    pub(crate) fn px(&self) -> f32 {
        1.0 / self.ppp
    }

    /// `rect` with each edge rounded to the nearest pixel.
    pub(crate) fn snap(&self, rect: Rect) -> Rect {
        Rect::from_min_max(self.snap_pos(rect.min), self.snap_pos(rect.max))
    }

    /// `pos` rounded to the nearest pixel.
    pub(crate) fn snap_pos(&self, pos: Pos2) -> Pos2 {
        pos2(
            (pos.x * self.ppp).round() / self.ppp,
            (pos.y * self.ppp).round() / self.ppp,
        )
    }

    /// A length in points rounded to whole pixels, at least one.
    pub(crate) fn whole(&self, points: f32) -> f32 {
        (points * self.ppp).round().max(1.0) / self.ppp
    }

    /// A filled rectangle, snapped.
    pub(crate) fn rect(&mut self, rect: Rect, color: Color32) {
        let r = self.snap(rect);
        if r.width() > 0.0 && r.height() > 0.0 && color.a() > 0 {
            self.mesh.add_colored_rect(r, color);
        }
    }

    /// A one pixel line along the bottom edge inside `rect`.
    pub(crate) fn hline_bottom(&mut self, rect: Rect, color: Color32) {
        let r = self.snap(rect);
        let px = self.px();
        self.rect(
            Rect::from_min_max(pos2(r.min.x, r.max.y - px), r.max),
            color,
        );
    }

    /// A one pixel vertical rule at `x`, from `y0` to `y1`.
    pub(crate) fn vline(&mut self, x: f32, y0: f32, y1: f32, color: Color32) {
        let px = self.px();
        self.rect(Rect::from_min_max(pos2(x, y0), pos2(x + px, y1)), color);
    }

    /// A filled rectangle with rounded corners of `radius` points; the corners are rasterised.
    pub(crate) fn rounded(&mut self, rect: Rect, radius: f32, color: Color32) {
        let r = self.snap(rect);
        let (w, h) = (r.width() * self.ppp, r.height() * self.ppp);
        let rad = whole_radius(radius * self.ppp, w, h);
        if rad < 1.0 {
            self.rect(r, color);
            return;
        }
        let c = rad / self.ppp;
        self.rect(
            Rect::from_min_max(pos2(r.min.x + c, r.min.y), pos2(r.max.x - c, r.max.y)),
            color,
        );
        self.rect(
            Rect::from_min_max(pos2(r.min.x, r.min.y + c), pos2(r.min.x + c, r.max.y - c)),
            color,
        );
        self.rect(
            Rect::from_min_max(pos2(r.max.x - c, r.min.y + c), pos2(r.max.x, r.max.y - c)),
            color,
        );
        self.corners(r, rad, color, move |x, y| inside(x, y, w, h, rad, 0.0));
    }

    /// A one pixel outline inside `rect` with rounded corners of `radius` points.
    pub(crate) fn outline(&mut self, rect: Rect, radius: f32, color: Color32) {
        let r = self.snap(rect);
        let w = r.width() * self.ppp;
        let h = r.height() * self.ppp;
        let rad = whole_radius(radius * self.ppp, w, h);
        let px = self.px();
        let c = rad.max(1.0) / self.ppp;
        for (a, b) in [
            (pos2(r.min.x + c, r.min.y), pos2(r.max.x - c, r.min.y + px)),
            (pos2(r.min.x + c, r.max.y - px), pos2(r.max.x - c, r.max.y)),
            (pos2(r.min.x, r.min.y + c), pos2(r.min.x + px, r.max.y - c)),
            (pos2(r.max.x - px, r.min.y + c), pos2(r.max.x, r.max.y - c)),
        ] {
            self.rect(Rect::from_min_max(a, b), color);
        }
        let ring = move |x: f32, y: f32| {
            inside(x, y, w, h, rad, 0.0) && !inside(x, y, w, h, (rad - 1.0).max(0.0), 1.0)
        };
        self.corners(r, rad.max(1.0), color, ring);
    }

    /// A one pixel dashed outline inside `rect`: `on` points drawn, `off` points left, around the edge.
    pub(crate) fn dashed(&mut self, rect: Rect, on: f32, off: f32, color: Color32) {
        let r = self.snap(rect);
        let px = self.px();
        let on = self.whole(on);
        let period = on + self.whole(off);
        let dash = |s: &mut Self, a: Pos2, horizontal: bool, len: f32| {
            let mut d = period / 2.0;
            while d < len - px {
                let e = (d + on).min(len - px);
                let q = if horizontal {
                    Rect::from_min_max(pos2(a.x + d, a.y), pos2(a.x + e, a.y + px))
                } else {
                    Rect::from_min_max(pos2(a.x, a.y + d), pos2(a.x + px, a.y + e))
                };
                s.rect(q, color);
                d += period;
            }
        };
        dash(self, r.left_top(), true, r.width());
        dash(self, pos2(r.left(), r.bottom() - px), true, r.width());
        dash(self, r.left_top(), false, r.height());
        dash(self, pos2(r.right() - px, r.top()), false, r.height());
    }

    /// A shadow under `rect` with corners of `radius` points: whole-pixel layers, one per pixel of blur, each
    /// a share of the shadow's colour, so it fades outwards without a feathered edge.
    ///
    /// The rectangle, moved by the shadow's offset, is snapped to whole pixels first. The layers are
    /// rasterised once per pixel size, radius, shadow and scale and kept in `ctx`'s caches while each frame
    /// draws them: a shadow that stays put or moves is copied, not rasterised again (CHR-27).
    pub(crate) fn shadow(&mut self, ctx: &Context, rect: Rect, radius: f32, shadow: Shadow) {
        let at = self.snap(rect.translate(vec2(
            f32::from(shadow.offset[0]),
            f32::from(shadow.offset[1]),
        )));
        let key = ShadowKey {
            size_px: [at.width(), at.height()].map(|s| (s * self.ppp).round() as u32),
            radius: radius.to_bits(),
            ppp: self.ppp.to_bits(),
            blur: shadow.blur,
            spread: shadow.spread,
            color: shadow.color.to_array(),
        };
        let shift = at.min.to_vec2() - vec2(SHADOW_AT_PX, SHADOW_AT_PX) / self.ppp;
        ctx.memory_mut(|m| {
            let layers = m.caches.cache::<ShadowCache>().get(key);
            let from = self.mesh.vertices.len();
            self.mesh.append_ref(layers);
            for v in &mut self.mesh.vertices[from..] {
                v.pos += shift;
            }
        });
    }

    /// The shadow's layers under `at`, the rectangle already moved by the shadow's offset and snapped.
    fn shadow_layers(&mut self, at: Rect, radius: f32, shadow: Shadow) {
        let layers = (f32::from(shadow.blur) * self.ppp / 2.0).round().max(1.0) as usize;
        let share = shadow.color.gamma_multiply(1.0 / layers as f32);
        let px = self.px();
        for k in 0..layers {
            let grow = (layers - k) as f32 * px + f32::from(shadow.spread);
            self.rounded(at.expand(grow), radius + grow, share);
        }
    }

    /// Rasterises the four `rad` by `rad` pixel corner boxes of `r` with `inside` in box pixel coordinates.
    fn corners(&mut self, r: Rect, rad: f32, color: Color32, inside: impl Fn(f32, f32) -> bool) {
        let n = rad as usize;
        let w = (r.width() * self.ppp).round() as usize;
        let h = (r.height() * self.ppp).round() as usize;
        for (x0, y0) in [
            (0, 0),
            (w.saturating_sub(n), 0),
            (0, h.saturating_sub(n)),
            (w.saturating_sub(n), h.saturating_sub(n)),
        ] {
            self.raster(r.min, (x0, y0), (n, n), color, &inside);
        }
    }

    /// Rasterises the box of `size` pixels at pixel offset `at` from `origin` (a snapped point): each pixel
    /// gets `color` at the share of its samples `inside` (box pixel coordinates) holds.
    fn raster(
        &mut self,
        origin: Pos2,
        at: (usize, usize),
        size: (usize, usize),
        color: Color32,
        inside: &impl Fn(f32, f32) -> bool,
    ) {
        let px = self.px();
        let (x0, y0) = at;
        let (w, h) = size;
        for y in y0..y0 + h {
            let mut run: Option<(usize, u8)> = None;
            for x in x0..=x0 + w {
                let a = if x < x0 + w {
                    coverage(x, y, inside)
                } else {
                    0
                };
                match run {
                    Some((start, ra)) if ra != a => {
                        let c = color.gamma_multiply(f32::from(ra) / (SAMPLES * SAMPLES) as f32);
                        self.mesh.add_colored_rect(
                            Rect::from_min_max(
                                origin + vec2(start as f32 * px, y as f32 * px),
                                origin + vec2(x as f32 * px, (y + 1) as f32 * px),
                            ),
                            c,
                        );
                        run = (a > 0).then_some((x, a));
                    }
                    None if a > 0 => run = Some((x, a)),
                    _ => {}
                }
            }
        }
    }

    /// The finished mesh as a shape.
    pub(crate) fn finish(self) -> Shape {
        Shape::mesh(self.mesh)
    }
}

/// What a shadow's layers depend on: its snapped rectangle's size in pixels, radius, blur, spread, colour and
/// the scale. Floats by their bits, so equal keys rasterise the same pixels.
#[derive(Clone, Copy, Hash)]
struct ShadowKey {
    size_px: [u32; 2],
    radius: u32,
    ppp: u32,
    blur: u8,
    spread: u8,
    color: [u8; 4],
}

/// Where a cached shadow's rectangle sits while rasterised, in pixels right of and below the origin. Every
/// layer stays at positive coordinates, which round to pixels as they do in place (a blur of 255 at 4x grows
/// 510 pixels).
const SHADOW_AT_PX: f32 = 4096.0;

/// Rasterises a shadow's layers with its rectangle's corner at pixel ([`SHADOW_AT_PX`], [`SHADOW_AT_PX`]).
#[derive(Default)]
struct RasteriseShadow;

impl ComputerMut<ShadowKey, Mesh> for RasteriseShadow {
    fn compute(&mut self, key: ShadowKey) -> Mesh {
        #[cfg(test)]
        RASTERISED.with(|n| n.set(n.get() + 1));
        let ppp = f32::from_bits(key.ppp);
        let [w, h] = key.size_px.map(|s| s as f32 / ppp);
        let at = Rect::from_min_size(pos2(SHADOW_AT_PX, SHADOW_AT_PX) / ppp, vec2(w, h));
        let shadow = Shadow {
            offset: [0, 0],
            blur: key.blur,
            spread: key.spread,
            color: Color32::from_rgba_premultiplied(
                key.color[0],
                key.color[1],
                key.color[2],
                key.color[3],
            ),
        };
        let mut p = Pixels::new(ppp);
        p.shadow_layers(at, f32::from_bits(key.radius), shadow);
        p.mesh
    }
}

/// Shadows drawn in the last frame, rasterised.
type ShadowCache = FrameCache<Mesh, RasteriseShadow>;

#[cfg(test)]
thread_local! {
    /// Shadows rasterised on this thread, for the tests that count them.
    static RASTERISED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A corner radius of whole pixels for a `w` by `h` pixel box: `rad` rounded, at most half the shorter side
/// rounded down, so an odd side keeps its middle pixel row or column filled.
fn whole_radius(rad: f32, w: f32, h: f32) -> f32 {
    rad.round().min((w.min(h) / 2.0).floor()).max(0.0)
}

/// How many of a pixel's samples are inside.
fn coverage(x: usize, y: usize, inside: &impl Fn(f32, f32) -> bool) -> u8 {
    let mut n = 0u8;
    for sy in 0..SAMPLES {
        for sx in 0..SAMPLES {
            let fx = x as f32 + (sx as f32 + 0.5) / SAMPLES as f32;
            let fy = y as f32 + (sy as f32 + 0.5) / SAMPLES as f32;
            if inside(fx, fy) {
                n += 1;
            }
        }
    }
    n
}

/// Whether (`x`, `y`) lies inside a `w` by `h` box shrunk by `inset` on every side, with corners of radius
/// `rad`, all in pixels.
fn inside(x: f32, y: f32, w: f32, h: f32, rad: f32, inset: f32) -> bool {
    let (x0, y0, x1, y1) = (inset, inset, w - inset, h - inset);
    if x < x0 || y < y0 || x > x1 || y > y1 {
        return false;
    }
    let cx = x.clamp(x0 + rad, (x1 - rad).max(x0 + rad));
    let cy = y.clamp(y0 + rad, (y1 - rad).max(y0 + rad));
    vec2(x - cx, y - cy).length_sq() <= rad * rad
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every vertex the painter makes sits on a whole pixel, at 1x, 1.25x, 1.5x and 2x, whatever the input.
    #[test]
    fn every_vertex_sits_on_the_pixel_grid() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let mut p = Pixels::new(ppp);
            let r = Rect::from_min_size(pos2(10.3, 4.77), vec2(57.1, 21.4));
            p.rect(r, Color32::RED);
            p.rounded(r, 3.0, Color32::RED);
            p.outline(r, 9.0, Color32::RED);
            p.dashed(r, 3.0, 2.0, Color32::RED);
            p.vline(33.3, 2.2, 30.1, Color32::RED);
            p.hline_bottom(r, Color32::RED);
            p.shadow(
                &egui::Context::default(),
                r,
                3.0,
                Shadow {
                    offset: [0, 4],
                    blur: 12,
                    spread: 0,
                    color: Color32::from_black_alpha(110),
                },
            );
            let Shape::Mesh(mesh) = p.finish() else {
                panic!("a mesh")
            };
            assert!(!mesh.vertices.is_empty());
            for v in &mesh.vertices {
                let q = v.pos.to_vec2() * ppp;
                assert!(
                    (q.x - q.x.round()).abs() < 1e-3 && (q.y - q.y.round()).abs() < 1e-3,
                    "{ppp}x: vertex {q:?} off the grid"
                );
            }
        }
    }

    /// A round shape of any whole-pixel size is solid through its middle: no empty row or column at an odd
    /// size (a 6 point dot is 7 pixels at 1.25x and 9 at 1.5x).
    #[test]
    fn a_round_shape_has_no_gap_through_its_middle() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            for side_px in 3..=12_u16 {
                let side = f32::from(side_px) / ppp;
                let mut p = Pixels::new(ppp);
                let r = Rect::from_min_size(pos2(8.0, 8.0), vec2(side, side));
                p.rounded(r, side, Color32::RED);
                let Shape::Mesh(mesh) = p.finish() else {
                    panic!("a mesh")
                };
                let covered = |q: Pos2| {
                    mesh.vertices.chunks(4).any(|quad| {
                        Rect::from_points(&quad.iter().map(|v| v.pos).collect::<Vec<_>>())
                            .contains(q)
                    })
                };
                let mid = (f32::from(side_px) / 2.0).floor();
                for i in 1..side_px - 1 {
                    let along = (f32::from(i) + 0.5) / ppp;
                    let across = (mid + 0.5) / ppp;
                    for q in [pos2(along, across), pos2(across, along)] {
                        assert!(
                            covered(r.min + q.to_vec2()),
                            "{ppp}x, {side_px} px: pixel at {:?} empty",
                            q.to_vec2() * ppp
                        );
                    }
                }
            }
        }
    }

    /// A shadow is darkest next to its rectangle and fades out: more layers cover a pixel nearer to it.
    #[test]
    fn a_shadow_fades_outwards() {
        let mut p = Pixels::new(1.0);
        let r = Rect::from_min_size(pos2(20.0, 20.0), vec2(40.0, 20.0));
        p.shadow(
            &egui::Context::default(),
            r,
            0.0,
            Shadow {
                offset: [0, 0],
                blur: 8,
                spread: 0,
                color: Color32::from_black_alpha(100),
            },
        );
        let Shape::Mesh(mesh) = p.finish() else {
            panic!("a mesh")
        };
        let layers_at = |q: Pos2| {
            mesh.vertices
                .chunks(4)
                .filter(|quad| {
                    let b = Rect::from_points(&quad.iter().map(|v| v.pos).collect::<Vec<_>>());
                    b.contains(q) && b.width() > 0.0
                })
                .count()
        };
        assert!(layers_at(pos2(40.0, 19.5)) > layers_at(pos2(40.0, 16.5)));
        assert_eq!(layers_at(pos2(40.0, 10.0)), 0, "nothing past the blur");
    }

    fn window_shadow() -> Shadow {
        Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(90),
        }
    }

    fn quads(mesh: &Mesh) -> Vec<Rect> {
        mesh.vertices
            .chunks(4)
            .map(|q| Rect::from_points(&q.iter().map(|v| v.pos).collect::<Vec<_>>()))
            .collect()
    }

    /// A shadow is rasterised once while it is drawn every frame (CHR-27): it was a few milliseconds a frame
    /// at 2x under the open command palette. Moved, it is the same shadow, moved.
    #[test]
    fn a_shadow_is_rasterised_once_while_it_stays() {
        let ctx = egui::Context::default();
        let rasterised = || RASTERISED.with(std::cell::Cell::get);
        let before = rasterised();
        let r = Rect::from_min_size(pos2(120.3, 64.7), vec2(640.0, 380.0));
        let draw = |r: Rect| {
            let mut p = Pixels::new(2.0);
            p.shadow(&ctx, r, 6.0, window_shadow());
            p.mesh
        };
        let mut first = None;
        for _ in 0..5 {
            ctx.run_ui(egui::RawInput::default(), |_| {})
                .textures_delta
                .clear();
            let m = draw(r);
            assert_eq!(first.get_or_insert_with(|| m.clone()).vertices, m.vertices);
        }
        assert_eq!(rasterised() - before, 1, "five frames, one rasterisation");
        // Seven pixels right and three down at 2x: the same quads, moved.
        let moved = draw(r.translate(vec2(3.5, 1.5)));
        assert_eq!(rasterised() - before, 1, "a whole-pixel move reuses it");
        let shifted: Vec<Rect> = quads(first.as_ref().expect("drawn"))
            .into_iter()
            .map(|q| q.translate(vec2(3.5, 1.5)))
            .collect();
        for (a, b) in quads(&moved).iter().zip(&shifted) {
            assert!(
                (a.min - b.min).length() < 1e-3 && (a.max - b.max).length() < 1e-3,
                "{a:?} is not {b:?}"
            );
        }
        // Another size is another shadow.
        draw(r.expand(1.0));
        assert_eq!(rasterised() - before, 2);
    }

    /// The cached shadow is the one rasterised in place, wherever the rectangle sits within a pixel.
    #[test]
    fn a_cached_shadow_matches_one_rasterised_in_place() {
        let ctx = egui::Context::default();
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            for at in [pos2(10.0, 4.0), pos2(10.3, 4.77), pos2(311.6, 97.25)] {
                let r = Rect::from_min_size(at, vec2(57.1, 21.4));
                let mut cached = Pixels::new(ppp);
                cached.shadow(&ctx, r, 3.0, window_shadow());
                let mut direct = Pixels::new(ppp);
                let s = window_shadow();
                let at =
                    direct.snap(r.translate(vec2(f32::from(s.offset[0]), f32::from(s.offset[1]))));
                direct.shadow_layers(at, 3.0, s);
                let (a, b) = (quads(&cached.mesh), quads(&direct.mesh));
                assert_eq!(a.len(), b.len(), "{ppp}x at {at:?}");
                for (qa, qb) in a.iter().zip(&b) {
                    assert!(
                        (qa.min - qb.min).length() < 1e-3 && (qa.max - qb.max).length() < 1e-3,
                        "{ppp}x at {at:?}: {qa:?} is not {qb:?}"
                    );
                }
                let colours = |m: &Mesh| m.vertices.iter().map(|v| v.color).collect::<Vec<_>>();
                assert_eq!(colours(&cached.mesh), colours(&direct.mesh));
            }
        }
    }
}
