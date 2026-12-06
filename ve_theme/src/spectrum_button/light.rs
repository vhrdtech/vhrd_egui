//! The light of the spectrum button (THM-29): Cauchy dispersion, the CIE 1931 colour of a wavelength, and the
//! fan of bands a prism face casts over the button.
//!
//! White light enters through the slanted prism face as a beam [`BEAM_PT`] wide and travels left, toward the
//! far end. Glass bends short wavelengths more (Cauchy's law), so each of [`SAMPLES`] wavelengths leaves the
//! face at its own angle: near the face the bands overlap and add up to white, further away they separate
//! into a spectrum, red on top and violet at the bottom, which fills the button's height at the far end. The
//! face rests beyond the right end, so the button shows the parted fan, not the white overlap.

use egui::{Color32, Pos2, Rect, pos2};

use crate::SLANT;
use crate::paint::{Oklab, Oklch};

/// Wavelength samples from red to violet: each one band of the fan.
pub(crate) const SAMPLES: usize = 12;

/// Colour groups of the split label (red, orange, yellow, green, blue, violet): neighbouring samples in pairs.
pub(crate) const GROUPS: usize = 6;

/// The long end of the visible spectrum, in nm: the first sample.
const NM_RED: f32 = 700.0;

/// The short end, in nm: the last sample.
const NM_VIOLET: f32 = 400.0;

/// The sodium D line, in nm: the wavelength whose ray goes straight on.
const NM_D: f32 = 589.0;

/// Cauchy's law n(λ) = A + B / λ² for a BK7-like crown glass: A.
const CAUCHY_A: f32 = 1.5046;

/// Cauchy's B, in nm².
const CAUCHY_B_NM2: f32 = 4200.0;

/// Longest wavelength whose colour is taken from the fit, in nm. Past it the true chromaticity hardly changes,
/// while the fit's tail drifts toward orange; longer samples take this one's colour.
const NM_FIT_MAX: f32 = 680.0;

/// Lightness steps searched for a hue's cusp, from 0 to 1.
const CUSP_STEPS: usize = 100;

/// Width of the beam and of each band, in points: a band's light falls off from its middle to 0 at its edges.
pub(crate) const BEAM_PT: f32 = 4.0;

/// Room left dark above and below the spectrum at the far end, in points.
const MARGIN_PT: f32 = 1.0;

/// How far beyond the right end the face rests, as a share of the button's width.
const REST_OUT: f32 = 1.0;

/// The refractive index of the glass at `nm`.
pub(crate) fn refractive_index(nm: f32) -> f32 {
    CAUCHY_A + CAUCHY_B_NM2 / (nm * nm)
}

/// How far `nm` is bent off the D line's ray, as a share of the whole spectrum's spread: about 0.8 for violet,
/// 0 at 589 nm, about −0.2 for red.
pub(crate) fn dispersion(nm: f32) -> f32 {
    (refractive_index(nm) - refractive_index(NM_D))
        / (refractive_index(NM_VIOLET) - refractive_index(NM_RED))
}

/// The wavelength of sample `i`, red (0) to violet (`SAMPLES - 1`), in nm.
pub(crate) fn sample_nm(i: usize) -> f32 {
    NM_RED + (NM_VIOLET - NM_RED) * i as f32 / (SAMPLES - 1) as f32
}

/// The mean wavelength of label group `g` (a pair of samples), in nm.
pub(crate) fn group_nm(g: usize) -> f32 {
    0.5 * (sample_nm(2 * g) + sample_nm(2 * g + 1))
}

/// One lobe of the CIE fit: a Gaussian with its own width below and above `mu`, given as inverse widths.
fn lobe(nm: f32, mu: f32, inv_below: f32, inv_above: f32) -> f32 {
    let t = (nm - mu) * if nm < mu { inv_below } else { inv_above };
    (-0.5 * t * t).exp()
}

/// The CIE 1931 2° colour matching functions at `nm`: the multi-lobe Gaussian fit of Wyman, Sloan and Shirley
/// (2013, "Simple Analytic Approximations to the CIE XYZ Color Matching Functions").
pub(crate) fn cie_xyz(nm: f32) -> [f32; 3] {
    let x = 1.056 * lobe(nm, 599.8, 0.0264, 0.0323) + 0.362 * lobe(nm, 442.0, 0.0624, 0.0374)
        - 0.065 * lobe(nm, 501.1, 0.0490, 0.0382);
    let y = 0.821 * lobe(nm, 568.8, 0.0213, 0.0247) + 0.286 * lobe(nm, 530.9, 0.0613, 0.0322);
    let z = 1.217 * lobe(nm, 437.0, 0.0845, 0.0278) + 0.681 * lobe(nm, 459.0, 0.0385, 0.0725);
    [x, y, z]
}

/// CIE XYZ to linear sRGB (D65), unclipped.
fn xyz_to_linear_srgb([x, y, z]: [f32; 3]) -> [f32; 3] {
    [
        3.240_6 * x - 1.537_2 * y - 0.498_6 * z,
        -0.968_9 * x + 1.875_8 * y + 0.041_5 * z,
        0.055_7 * x - 0.204_0 * y + 1.057_0 * z,
    ]
}

/// The hue of `nm` as the most saturated sRGB colour of that hue (the gamut's cusp): a spectral colour lies
/// outside the gamut, and moving its lightness to the cusp keeps the most chroma without shifting its hue.
pub(crate) fn hue_of(nm: f32) -> Color32 {
    let xyz = cie_xyz(nm.min(NM_FIT_MAX));
    let h = Oklch::from(Oklab::from_linear_srgb(xyz_to_linear_srgb(xyz))).h;
    let at = |step: usize| {
        let l = step as f32 / CUSP_STEPS as f32;
        let c = Oklch::from(Oklch { l, c: 0.4, h }.to_color32()).c;
        (l, c)
    };
    let (l, c) = (1..CUSP_STEPS)
        .map(at)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0.6, 0.0));
    Oklch { l, c, h }.to_color32()
}

/// Additive colours of the samples, red first, that sum to `target` (gamma channels, above 255 allowed). Each
/// channel is weighted on its own (a white balance), then rounded so the integer sum is exact: overlapping bands
/// add up to the target's grey, no tint.
fn balanced(target: [f32; 3]) -> [Color32; SAMPLES] {
    let hues: [[f32; 3]; SAMPLES] = std::array::from_fn(|i| {
        let [r, g, b, _] = hue_of(sample_nm(i)).to_array();
        [f32::from(r), f32::from(g), f32::from(b)]
    });
    let mut out = [[0_u8; 3]; SAMPLES];
    for (c, &want) in target.iter().enumerate() {
        let sum: f32 = hues.iter().map(|h| h[c]).sum();
        let scale = want.max(0.0) / sum.max(f32::EPSILON);
        let mut placed = 0.0_f32;
        let mut given = 0_u32;
        for (i, h) in hues.iter().enumerate() {
            placed += h[c] * scale;
            let upto = (placed.round() as u32).max(given);
            let share = upto - given;
            debug_assert!(share <= 255, "a band brighter than full: lower the peak");
            out[i][c] = share.min(255) as u8;
            given = upto;
        }
    }
    out.map(|[r, g, b]| Color32::from_rgba_premultiplied(r, g, b, 0))
}

/// Additive colours of the samples, red first, whose sum is a grey of `peak` (1: full white; above 1 a white no
/// screen shows, of which only parted bands are ever seen).
pub(crate) fn sample_colors(peak: f32) -> [Color32; SAMPLES] {
    balanced([peak * 255.0; 3])
}

/// Additive colours of the label's groups, red first, that sum to `white`: the samples in pairs.
pub(crate) fn group_colors(white: Color32) -> [Color32; GROUPS] {
    let s = balanced([white.r(), white.g(), white.b()].map(f32::from));
    std::array::from_fn(|g| s[2 * g] + s[2 * g + 1])
}

/// One band of light: a straight stripe from `from` to `to`, [`BEAM_PT`] wide, `color` along its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Band {
    pub from: Pos2,
    pub to: Pos2,
    pub color: Color32,
}

/// The prism face beside a button: where the beam meets it and how fast the bands fan out.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Prism {
    rect: Rect,
    entry: Pos2,
    /// Offset of a band per point travelled and per unit of [`dispersion`].
    spread: f32,
}

impl Prism {
    /// The rest place of the face's top end for `rect`: [`REST_OUT`] of the width beyond the right end, so the
    /// bands have parted a little before they reach the button.
    pub(crate) fn rest_x(rect: Rect) -> f32 {
        rect.right() + REST_OUT * rect.width()
    }

    /// The face for `rect` whose slanted line meets the top edge's height at `face_x` and leans [`SLANT`] to the
    /// right toward the bottom, as THM-28's cover edge. The spread is fixed by the face at its rest place: there
    /// the spectrum fills the button's height at the far end; a face further out fans wider.
    pub(crate) fn new(rect: Rect, face_x: f32) -> Self {
        let half = 0.5 * BEAM_PT;
        let h = rect.height().max(f32::EPSILON);
        let fan = (h - BEAM_PT - 2.0 * MARGIN_PT).max(0.0);
        // The D line goes straight; red rises a fifth of the fan and violet falls the rest, so the beam comes in
        // where red's band touches the top margin at the far end.
        let y = rect.top() + MARGIN_PT + half - fan * dispersion(NM_RED);
        let lean = SLANT * (y - rect.top()) / h;
        let rest_run = (Self::rest_x(rect) + lean) - (rect.left() + half);
        Self {
            rect,
            entry: pos2(face_x + lean, y),
            spread: fan / rest_run.max(f32::EPSILON),
        }
    }

    /// The point of the ray of dispersion `d` above or below `x`.
    fn ray_at(&self, d: f32, x: f32) -> Pos2 {
        pos2(x, self.entry.y + self.spread * (self.entry.x - x) * d)
    }

    /// One band per sample, red first, from where the ray enters the button to the far end. A band stops half a
    /// beam inside the button, or earlier where its middle would come nearer than half a beam to the top or
    /// bottom: its faded end then reaches the edge and no light falls past the rounded corners.
    pub(crate) fn bands(&self, colors: &[Color32; SAMPLES]) -> Vec<Band> {
        let half = 0.5 * BEAM_PT;
        let r = self.rect;
        let start = self.entry.x.min(r.right() - half);
        let (y_min, y_max) = (r.top() + MARGIN_PT + half, r.bottom() - MARGIN_PT - half);
        colors
            .iter()
            .enumerate()
            .filter_map(|(i, &color)| {
                let d = dispersion(sample_nm(i));
                let rise = self.spread * d;
                let mut end = r.left() + half;
                if rise.abs() > f32::EPSILON {
                    let bound = if rise > 0.0 { y_max } else { y_min };
                    end = end.max(self.entry.x - (bound - self.entry.y) / rise);
                }
                (end < start).then(|| Band {
                    from: self.ray_at(d, start),
                    to: self.ray_at(d, end),
                    color,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn glass_bends_violet_most_and_red_least() {
        assert!(refractive_index(400.0) > refractive_index(589.0));
        assert!(refractive_index(589.0) > refractive_index(700.0));
        assert!((dispersion(NM_D)).abs() < 1e-6, "the D line goes straight");
        assert!(
            (dispersion(NM_VIOLET) - dispersion(NM_RED) - 1.0).abs() < 1e-5,
            "red to violet is the whole spread"
        );
        assert!(dispersion(NM_RED) < 0.0);
        for i in 1..SAMPLES {
            assert!(dispersion(sample_nm(i)) > dispersion(sample_nm(i - 1)));
        }
    }

    #[test]
    fn cie_fit_peaks_where_the_tables_do() {
        let peak = |c: usize| {
            (380..=780)
                .max_by(|&a, &b| cie_xyz(a as f32)[c].total_cmp(&cie_xyz(b as f32)[c]))
                .unwrap()
        };
        assert!((595..=605).contains(&peak(0)), "x̄ {}", peak(0));
        assert!((550..=560).contains(&peak(1)), "ȳ {}", peak(1));
        assert!((440..=450).contains(&peak(2)), "z̄ {}", peak(2));
        assert!((cie_xyz(555.0)[1] - 1.0).abs() < 0.03);
    }

    /// The samples run red, orange, yellow, green, blue, violet: OKLCH hue climbs from red's (about 30°) to
    /// violet's (past 265°), the reds and violets within a few degrees of each other, each at nearly the most
    /// chroma sRGB has.
    #[test]
    fn samples_run_through_the_spectrum() {
        let hues: Vec<f32> = (0..SAMPLES)
            .map(|i| Oklch::from(hue_of(sample_nm(i))).h)
            .collect();
        assert!(hues[0] < 45.0, "red first: {hues:?}");
        assert!(hues[SAMPLES - 1] > 265.0, "violet last: {hues:?}");
        for w in hues.windows(2) {
            assert!(w[1] > w[0] - 10.0, "hue climbs: {hues:?}");
        }
        for i in 0..SAMPLES {
            assert!(
                Oklch::from(hue_of(sample_nm(i))).c > 0.12,
                "sample {i} is saturated"
            );
        }
    }

    #[test]
    fn samples_and_groups_sum_to_white() {
        let sum = |c: &[Color32]| {
            c.iter().fold([0_u32; 3], |s, c| {
                [
                    s[0] + u32::from(c.r()),
                    s[1] + u32::from(c.g()),
                    s[2] + u32::from(c.b()),
                ]
            })
        };
        assert_eq!(sum(&sample_colors(80.0 / 255.0)), [80; 3]);
        assert_eq!(sum(&sample_colors(3.0)), [765; 3], "a white past full");
        assert!(sample_colors(1.0).iter().all(|c| c.a() == 0), "additive");
        let white = Color32::from_rgb(230, 228, 220);
        assert_eq!(sum(&group_colors(white)), [230, 228, 220]);
    }

    fn button() -> Rect {
        Rect::from_min_size(pos2(10.0, 20.0), vec2(120.0, 24.0))
    }

    /// At rest the fan spreads to the button's height at the far end and is narrower where it enters.
    #[test]
    fn at_rest_the_fan_fills_the_height_at_the_far_end() {
        let rect = button();
        let colors = sample_colors(1.0);
        let bands = Prism::new(rect, Prism::rest_x(rect)).bands(&colors);
        assert_eq!(bands.len(), SAMPLES);
        let half = 0.5 * BEAM_PT;
        let (red, violet) = (bands[0], bands[SAMPLES - 1]);
        assert!(
            (red.to.y - (rect.top() + MARGIN_PT + half)).abs() < 1e-3,
            "red at the top"
        );
        assert!(
            (violet.to.y - (rect.bottom() - MARGIN_PT - half)).abs() < 1e-3,
            "violet at the bottom"
        );
        assert!(
            violet.from.y - red.from.y < 0.9 * (violet.to.y - red.to.y),
            "narrower where they enter"
        );
        for b in &bands {
            assert!((b.from.x - (rect.right() - half)).abs() < 1e-3);
            assert!((b.to.x - (rect.left() + half)).abs() < 1e-3);
        }
    }

    /// A face further out fans wider: the outer bands stop where they would leave the button, the middle ones
    /// still reach the far end, and every band stays half a beam inside.
    #[test]
    fn a_face_further_out_fans_wider_and_stays_inside() {
        let rect = button();
        let colors = sample_colors(1.0);
        let bands = Prism::new(rect, Prism::rest_x(rect) + 0.5 * rect.width()).bands(&colors);
        assert_eq!(bands.len(), SAMPLES);
        let half = 0.5 * BEAM_PT;
        let (red, violet) = (bands[0], bands[SAMPLES - 1]);
        assert!(red.to.x > rect.left() + half + 1.0, "red stops early");
        assert!(violet.to.x > rect.left() + half + 1.0, "violet stops early");
        assert!(
            (bands[4].to.x - (rect.left() + half)).abs() < 1e-3,
            "yellow reaches the end"
        );
        for b in &bands {
            for p in [b.from, b.to] {
                assert!(p.y >= rect.top() + MARGIN_PT + half - 1e-3, "{b:?}");
                assert!(p.y <= rect.bottom() - MARGIN_PT - half + 1e-3, "{b:?}");
            }
        }
    }
}
