//! Colour along a run: n-stop gradients, OKLCH colours and hue ramps, and the maps from a point to a place on
//! the run (linear, radial, conic).

use egui::ecolor::{gamma_u8_from_linear_f32, linear_f32_from_gamma_u8};
use egui::{Color32, Pos2, Vec2};

/// Binary-search steps of the gamut clip: chroma ends within 0.4 / 2^16 of the gamut's edge.
const GAMUT_STEPS: usize = 16;

/// A colour at a place `t` of a run, `0.0..=1.0`: what the mesh painters sample. Implemented by [`Gradient`],
/// [`HueRamp`] and any `Fn(f32) -> Color32`.
pub trait ColorRamp {
    /// The colour at `t`; values outside `0.0..=1.0` take the nearer end.
    fn at(&self, t: f32) -> Color32;
}

impl<F: Fn(f32) -> Color32> ColorRamp for F {
    fn at(&self, t: f32) -> Color32 {
        self(t.clamp(0.0, 1.0))
    }
}

/// One stop of a [`Gradient`]: a colour at a place of the run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// Place on the run, `0.0..=1.0`.
    pub at: f32,
    /// Colour there; premultiplied, so [`additive`] colours mix as light.
    pub color: Color32,
}

/// The space a [`Gradient`] mixes its stops in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mix {
    /// Straight between the premultiplied sRGB bytes, as egui mixes between two vertices. Keeps alpha 0
    /// ([`additive`]) colours additive.
    #[default]
    Gamma,
    /// Through OKLab, so the middle of a run keeps its lightness and does not turn muddy. Alpha mixes
    /// linearly; an additive stop counts as transparent.
    Oklab,
}

/// A run of colours with any number of stops.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    stops: Vec<Stop>,
    mix: Mix,
}

impl Gradient {
    /// Stops at the given places, sorted by place; places are clamped into `0.0..=1.0`. Mixed in [`Mix::Gamma`].
    ///
    /// # Panics
    ///
    /// With no stop at all.
    pub fn new(stops: impl IntoIterator<Item = Stop>) -> Self {
        let mut stops: Vec<Stop> = stops
            .into_iter()
            .map(|s| Stop {
                at: s.at.clamp(0.0, 1.0),
                color: s.color,
            })
            .collect();
        assert!(!stops.is_empty(), "a gradient needs at least one stop");
        stops.sort_by(|a, b| a.at.total_cmp(&b.at));
        Self {
            stops,
            mix: Mix::Gamma,
        }
    }

    /// The colours spread evenly from `0.0` to `1.0`.
    ///
    /// # Panics
    ///
    /// With no colour at all.
    pub fn even(colors: &[Color32]) -> Self {
        let last = colors.len().saturating_sub(1).max(1) as f32;
        Self::new(colors.iter().enumerate().map(|(i, &color)| Stop {
            at: i as f32 / last,
            color,
        }))
    }

    /// The same stops mixed in another space.
    #[must_use]
    pub fn mix(mut self, mix: Mix) -> Self {
        self.mix = mix;
        self
    }

    /// The stops, sorted by place.
    pub fn stops(&self) -> &[Stop] {
        &self.stops
    }
}

impl ColorRamp for Gradient {
    fn at(&self, t: f32) -> Color32 {
        let t = t.clamp(0.0, 1.0);
        let after = self.stops.partition_point(|s| s.at <= t);
        let (Some(a), Some(b)) = (
            self.stops.get(after.saturating_sub(1)),
            self.stops.get(after),
        ) else {
            // Before the first stop or past the last: the end's colour.
            let end = if after == 0 {
                self.stops.first()
            } else {
                self.stops.last()
            };
            return end.map_or(Color32::TRANSPARENT, |s| s.color);
        };
        let f = if b.at > a.at {
            (t - a.at) / (b.at - a.at)
        } else {
            0.0
        };
        match self.mix {
            Mix::Gamma => a.color.lerp_to_gamma(b.color, f),
            Mix::Oklab => lerp_oklab(a.color, b.color, f),
        }
    }
}

fn lerp_oklab(a: Color32, b: Color32, f: f32) -> Color32 {
    let (la, lb) = (Oklab::from(a), Oklab::from(b));
    let alpha = |c: Color32| f32::from(c.a()) / 255.0;
    let mixed = Oklab {
        l: la.l + (lb.l - la.l) * f,
        a: la.a + (lb.a - la.a) * f,
        b: la.b + (lb.b - la.b) * f,
    };
    mixed.to_color32(alpha(a) + (alpha(b) - alpha(a)) * f)
}

/// A colour in OKLab: `l` lightness `0..=1`, `a` green to red, `b` blue to yellow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklab {
    /// Lightness, `0.0..=1.0`.
    pub l: f32,
    /// Green (negative) to red (positive).
    pub a: f32,
    /// Blue (negative) to yellow (positive).
    pub b: f32,
}

impl From<Color32> for Oklab {
    /// The colour's own hue and lightness, alpha left out (an additive colour reads as its light).
    fn from(c: Color32) -> Self {
        let [r, g, b, a] = c.to_array();
        let un = |v: u8| {
            if a == 0 || a == 255 {
                linear_f32_from_gamma_u8(v)
            } else {
                linear_f32_from_gamma_u8(
                    ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8,
                )
            }
        };
        Self::from_linear_srgb([un(r), un(g), un(b)])
    }
}

impl Oklab {
    /// The colour of linear sRGB channels, which may lie outside `0.0..=1.0` (a colour out of the sRGB gamut,
    /// such as a spectral colour).
    pub fn from_linear_srgb([r, g, b]: [f32; 3]) -> Self {
        let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        Self {
            l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
            b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        }
    }

    /// Linear sRGB, unclipped: a channel outside `0.0..=1.0` means the colour is out of the sRGB gamut.
    pub fn to_linear_srgb(self) -> [f32; 3] {
        let l = (self.l + 0.396_337_78 * self.a + 0.215_803_76 * self.b).powi(3);
        let m = (self.l - 0.105_561_346 * self.a - 0.063_854_17 * self.b).powi(3);
        let s = (self.l - 0.089_484_18 * self.a - 1.291_485_5 * self.b).powi(3);
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
    }

    /// The colour with straight alpha `alpha`, clipped into the sRGB gamut by lowering chroma at the same
    /// lightness and hue.
    pub fn to_color32(self, alpha: f32) -> Color32 {
        Oklch::from(self).to_color32_alpha(alpha)
    }
}

/// A colour in OKLCH: OKLab's lightness, chroma and hue, the space where a hue ramp keeps an even lightness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    /// Lightness, `0.0..=1.0`.
    pub l: f32,
    /// Chroma, `0.0` grey to about `0.37` the most saturated sRGB colour.
    pub c: f32,
    /// Hue in degrees, `0.0..360.0`; 30 red, 110 yellow, 145 green, 265 blue.
    pub h: f32,
}

impl From<Oklab> for Oklch {
    fn from(lab: Oklab) -> Self {
        Self {
            l: lab.l,
            c: lab.a.hypot(lab.b),
            h: lab.b.atan2(lab.a).to_degrees().rem_euclid(360.0),
        }
    }
}

impl From<Oklch> for Oklab {
    fn from(lch: Oklch) -> Self {
        let (sin, cos) = lch.h.to_radians().sin_cos();
        Self {
            l: lch.l,
            a: lch.c * cos,
            b: lch.c * sin,
        }
    }
}

impl From<Color32> for Oklch {
    fn from(c: Color32) -> Self {
        Oklab::from(c).into()
    }
}

impl Oklch {
    /// Whether the colour lies in the sRGB gamut (within a rounding error).
    pub fn in_gamut(self) -> bool {
        Oklab::from(self)
            .to_linear_srgb()
            .iter()
            .all(|v| (-1e-4..=1.0 + 1e-4).contains(v))
    }

    /// The opaque sRGB colour, clipped into the gamut by lowering chroma at the same lightness and hue.
    pub fn to_color32(self) -> Color32 {
        self.to_color32_alpha(1.0)
    }

    /// [`Self::to_color32`] with straight alpha `alpha`, `0.0..=1.0`.
    pub fn to_color32_alpha(self, alpha: f32) -> Color32 {
        let l = self.l.clamp(0.0, 1.0);
        let mut fit = Self { l, ..self };
        if !fit.in_gamut() {
            let (mut lo, mut hi) = (0.0, self.c.max(0.0));
            for _ in 0..GAMUT_STEPS {
                let mid = 0.5 * (lo + hi);
                if (Self { c: mid, ..fit }).in_gamut() {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            fit.c = lo;
        }
        let [r, g, b] = Oklab::from(fit).to_linear_srgb();
        let a = alpha.clamp(0.0, 1.0);
        let byte = |v: f32| gamma_u8_from_linear_f32(v.clamp(0.0, 1.0));
        Color32::from_rgba_unmultiplied(byte(r), byte(g), byte(b), (a * 255.0).round() as u8)
    }
}

/// A run through the hues at one OKLCH lightness and chroma, from `from_deg` to `to_deg` (either way round,
/// over 360 for more than one turn). Colours out of gamut lose chroma, never hue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HueRamp {
    /// Lightness of every colour, `0.0..=1.0`.
    pub l: f32,
    /// Chroma of every colour, where the gamut allows it.
    pub c: f32,
    /// Hue at `t = 0`, in degrees.
    pub from_deg: f32,
    /// Hue at `t = 1`, in degrees.
    pub to_deg: f32,
}

impl HueRamp {
    /// A full turn of hues from `from_deg`, at the lightness and chroma of `like` (a token colour).
    pub fn turn_like(like: Color32, from_deg: f32) -> Self {
        let lch = Oklch::from(like);
        Self {
            l: lch.l,
            c: lch.c,
            from_deg,
            to_deg: from_deg + 360.0,
        }
    }
}

impl ColorRamp for HueRamp {
    fn at(&self, t: f32) -> Color32 {
        let t = t.clamp(0.0, 1.0);
        Oklch {
            l: self.l,
            c: self.c,
            h: (self.from_deg + (self.to_deg - self.from_deg) * t).rem_euclid(360.0),
        }
        .to_color32()
    }
}

/// The colour as light added to what lies below it: premultiplied with alpha 0, which egui's
/// `One, OneMinusSrcAlpha` blend adds on every renderer. `strength` scales the light, `0.0..=1.0`.
pub fn additive(color: Color32, strength: f32) -> Color32 {
    let s = strength.clamp(0.0, 1.0);
    let [r, g, b, _] = color.to_array();
    let scale = |v: u8| (f32::from(v) * s).round() as u8;
    Color32::from_rgba_premultiplied(scale(r), scale(g), scale(b), 0)
}

/// Colour by the place of a point along the line from `from` (`t = 0`) to `to` (`t = 1`); points beyond the
/// ends take the end colours.
pub fn linear<R: ColorRamp>(ramp: R, from: Pos2, to: Pos2) -> impl Fn(Pos2) -> Color32 {
    let d = to - from;
    let len_sq = d.length_sq().max(f32::EPSILON);
    move |p| ramp.at((p - from).dot(d) / len_sq)
}

/// Colour by the distance from `centre`: `t = 0` at the centre, `t = 1` at `radius` and beyond. A ramp that
/// ends transparent gives a falloff.
pub fn radial<R: ColorRamp>(ramp: R, centre: Pos2, radius: f32) -> impl Fn(Pos2) -> Color32 {
    let radius = radius.max(f32::EPSILON);
    move |p| ramp.at((p - centre).length() / radius)
}

/// Colour by the angle around `centre`: `t = 0` at `start` radians (0 points right, clockwise on screen), one
/// turn to `t = 1`.
pub fn conic<R: ColorRamp>(ramp: R, centre: Pos2, start: f32) -> impl Fn(Pos2) -> Color32 {
    move |p| {
        let v: Vec2 = p - centre;
        let turn = (v.y.atan2(v.x) - start).rem_euclid(std::f32::consts::TAU);
        ramp.at(turn / std::f32::consts::TAU)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Color32, b: Color32, tol: u8) -> bool {
        a.to_array()
            .iter()
            .zip(b.to_array())
            .all(|(x, y)| x.abs_diff(y) <= tol)
    }

    #[test]
    fn gradient_hits_its_stops_and_clamps_outside() {
        let (r, g, b) = (Color32::RED, Color32::GREEN, Color32::BLUE);
        let grad = Gradient::new([
            Stop { at: 1.0, color: b },
            Stop { at: 0.0, color: r },
            Stop { at: 0.25, color: g },
        ]);
        assert_eq!(grad.at(0.0), r);
        assert_eq!(grad.at(0.25), g);
        assert_eq!(grad.at(1.0), b);
        assert_eq!(grad.at(-3.0), r);
        assert_eq!(grad.at(7.0), b);
        assert!(close(grad.at(0.125), r.lerp_to_gamma(g, 0.5), 1));
    }

    #[test]
    fn stops_inside_the_run_keep_the_ends_flat() {
        let grad = Gradient::new([
            Stop {
                at: 0.4,
                color: Color32::WHITE,
            },
            Stop {
                at: 0.6,
                color: Color32::BLACK,
            },
        ]);
        assert_eq!(grad.at(0.1), Color32::WHITE);
        assert_eq!(grad.at(0.9), Color32::BLACK);
        assert_eq!(Gradient::even(&[Color32::RED]).at(0.7), Color32::RED);
    }

    #[test]
    fn oklch_round_trips_srgb() {
        for c in [
            Color32::from_rgb(0x11, 0x8e, 0xa1),
            Color32::from_rgb(0xf2, 0x4c, 0x44),
            Color32::from_rgb(0xff, 0xff, 0xff),
            Color32::from_rgb(0x12, 0x14, 0x18),
        ] {
            let back = Oklch::from(c).to_color32();
            assert!(close(back, c, 1), "{c:?} came back as {back:?}");
        }
    }

    #[test]
    fn gamut_clip_lowers_chroma_and_keeps_hue() {
        let wild = Oklch {
            l: 0.7,
            c: 0.4,
            h: 200.0,
        };
        assert!(!wild.in_gamut());
        let out = Oklch::from(wild.to_color32());
        assert!(out.c < wild.c, "chroma {}", out.c);
        assert!((out.l - wild.l).abs() < 0.01, "lightness {}", out.l);
        assert!((out.h - wild.h).abs() < 2.0, "hue {}", out.h);
    }

    #[test]
    fn hue_ramp_turns_at_even_lightness() {
        let ramp = HueRamp {
            l: 0.7,
            c: 0.12,
            from_deg: 0.0,
            to_deg: 360.0,
        };
        let mut last_h = None;
        for i in 0..=36 {
            let lch = Oklch::from(ramp.at(i as f32 / 36.0));
            assert!((lch.l - 0.7).abs() < 0.01, "step {i}: lightness {}", lch.l);
            if let Some(h) = last_h {
                let gap: f32 = (lch.h - h + 360.0) % 360.0;
                assert!(gap < 20.0, "step {i}: hue jumps by {gap}");
            }
            last_h = Some(lch.h);
        }
    }

    #[test]
    fn oklab_mix_keeps_lightness_in_the_middle() {
        let (a, b) = (
            Color32::from_rgb(0x20, 0x60, 0xff),
            Color32::from_rgb(0xff, 0xd0, 0x20),
        );
        let mid_lab = Oklab::from(Gradient::even(&[a, b]).mix(Mix::Oklab).at(0.5)).l;
        let want = 0.5 * (Oklab::from(a).l + Oklab::from(b).l);
        assert!((mid_lab - want).abs() < 0.01, "{mid_lab} vs {want}");
    }

    #[test]
    fn additive_has_alpha_zero_and_scales_light() {
        let c = additive(Color32::from_rgb(200, 100, 50), 0.5);
        assert!(c.is_additive());
        assert_eq!(c.to_array(), [100, 50, 25, 0]);
        // Over any ground egui's blend adds it: dst + src.
        let ground = Color32::from_rgb(10, 20, 30);
        assert_eq!(ground.blend(c), Color32::from_rgb(110, 70, 55));
    }

    #[test]
    fn maps_place_points_on_the_run() {
        let ramp = |t: f32| Color32::from_gray((t * 200.0).round() as u8);
        let lin = linear(ramp, Pos2::new(0.0, 0.0), Pos2::new(100.0, 0.0));
        assert_eq!(lin(Pos2::new(50.0, 33.0)), Color32::from_gray(100));
        assert_eq!(lin(Pos2::new(-5.0, 0.0)), Color32::from_gray(0));
        let rad = radial(ramp, Pos2::ZERO, 10.0);
        assert_eq!(rad(Pos2::new(0.0, 5.0)), Color32::from_gray(100));
        assert_eq!(rad(Pos2::new(30.0, 0.0)), Color32::from_gray(200));
        let con = conic(ramp, Pos2::ZERO, 0.0);
        // Clockwise on screen: straight down is a quarter turn.
        assert_eq!(con(Pos2::new(0.0, 4.0)), Color32::from_gray(50));
        assert_eq!(con(Pos2::new(-4.0, 0.0)), Color32::from_gray(100));
    }
}
