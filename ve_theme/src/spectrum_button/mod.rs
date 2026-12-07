//! [`SpectrumButton`] (THM-29): a variant of THM-28's gradient button whose slanted edge is a prism face. White
//! light enters there and fans out by wavelength over a dark body; on hover-in the label splits the same way
//! into coloured fringes and settles. The physics live in `light.rs`.

mod light;

use std::f32::consts::TAU;

use egui::{
    Color32, Rect, Response, Sense, Shape, Stroke, StrokeKind, TextStyle, Theme, Ui, Widget,
    WidgetInfo, WidgetText, WidgetType, vec2,
};

use crate::Tokens;
use crate::motion::{self, Glide};
use crate::paint::{Ends, additive, strip_mesh};
use light::{BEAM_PT, GROUPS, Prism, dispersion, group_colors, group_nm, sample_colors};

/// Brightness of the white all bands would add up to, as a share of full white. Only parted bands fall on the
/// button, so it may pass 1: as bright as the label stays AA on the brightest point (unit test).
const BEAM_PEAK: f32 = 0.75;

/// One drift of the face across and back while hovered, in seconds.
const DRIFT_SECS: f32 = 4.0;

/// How far the face drifts out from its rest place, as a share of the button's width.
const DRIFT_SPAN: f32 = 0.5;

/// The split label's widest offset, violet's, in physical pixels.
const LABEL_SPLIT_PX: f32 = 2.0;

/// A hero action ("Start", "Flash", "Connect") lit by a prism: white light leaves a slanted face beyond the
/// right end and fans out to the left into a spectrum, red on top and violet at the bottom, mixed additively
/// so overlapping bands stay white. Hovered, the face drifts slowly out and back, so the fan widens and
/// narrows, and the label splits into six coloured copies that settle over the panel time. At rest it stands
/// still.
///
/// The body is dark in both themes, since additive light vanishes on a light ground. Not for dense panels: a
/// playful variant of [`GradientButton`](crate::GradientButton).
#[must_use = "a widget does nothing until added to a Ui"]
pub struct SpectrumButton {
    text: String,
    tooltip: WidgetText,
    disabled_because: Option<String>,
}

impl SpectrumButton {
    /// A button with `text`; `tooltip` says what it does.
    pub fn new(text: impl Into<String>, tooltip: impl Into<WidgetText>) -> Self {
        Self {
            text: text.into(),
            tooltip: tooltip.into(),
            disabled_because: None,
        }
    }

    /// Disables the button while `why` is `Some`; the tooltip then says why.
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.disabled_because = why.map(Into::into);
        self
    }
}

/// The colours of the lit button: its dark body, the bands' light and the label.
#[derive(Clone, Copy, Debug)]
struct Inks {
    body: Color32,
    bands: [Color32; light::SAMPLES],
    label: Color32,
}

impl Inks {
    /// From the dark theme's tokens, whatever theme is shown.
    fn of(dark: &Tokens) -> Self {
        let body = dark.colors.surface_raised;
        Self {
            body,
            bands: sample_colors(BEAM_PEAK),
            label: dark.on(body),
        }
    }
}

/// Where the face's top end sits: its rest place beyond the right end, drifting further out and back while
/// hovered, so the fan widens and narrows.
fn face_x(ui: &Ui, rect: Rect, id: egui::Id, on: bool) -> f32 {
    let now = ui.input(|i| i.time);
    let start_id = id.with("spectrum_drift_start");
    let since = if on {
        now - ui.data_mut(|d| *d.get_temp_mut_or_insert_with(start_id, || now))
    } else {
        ui.data_mut(|d| d.remove::<f64>(start_id));
        0.0
    };
    let period = motion::duration(ui, DRIFT_SECS);
    let drift = if on && period > 0.0 {
        ui.ctx().request_repaint();
        let phase = (since / f64::from(period)).fract() as f32 * TAU;
        DRIFT_SPAN * rect.width() * 0.5 * (1.0 - phase.cos())
    } else {
        0.0
    };
    // A follower: each new target starts a short glide from where the face is shown, so leaving mid-drift
    // glides home and nothing jumps. It glides the offset from the button's left, so a scroll carries it.
    let left = rect.left();
    left + Glide::new(id.with("spectrum_face")).value(ui, Prism::rest_x(rect) - left + drift)
}

/// Paints the fan of the face at `face_x` over `rect`.
fn paint_light(painter: &egui::Painter, rect: Rect, face_x: f32, inks: Inks) {
    let half = 0.5 * BEAM_PT;
    for band in Prism::new(rect, face_x).bands(&inks.bands) {
        painter.add(Shape::mesh(strip_mesh(
            &[band.from, band.to],
            Ends::Open,
            half,
            half,
            |_| band.color,
        )));
    }
}

/// Paints the label at `at`: split into the spectrum's groups by `split` (1 widest, 0 merged), each copy
/// added as light so the overlap reads as one label.
fn paint_label(
    ui: &Ui,
    at: egui::Pos2,
    galley: std::sync::Arc<egui::Galley>,
    ink: Color32,
    split: f32,
) {
    let painter = ui.painter();
    if split <= 0.0 {
        painter.galley(at, galley, additive(ink, 1.0));
        return;
    }
    let px = 1.0 / ui.ctx().pixels_per_point();
    let widest = dispersion(group_nm(GROUPS - 1));
    for (g, color) in group_colors(ink).into_iter().enumerate() {
        let dy = split * LABEL_SPLIT_PX * px * dispersion(group_nm(g)) / widest;
        painter.galley(at + vec2(0.0, dy), galley.clone(), color);
    }
}

impl Widget for SpectrumButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = Tokens::of_ui(ui);
        let enabled = ui.is_enabled() && self.disabled_because.is_none();
        let galley = WidgetText::from(self.text.as_str()).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Button,
        );
        let spacing = ui.spacing();
        // A wider pad than a plain button's, so the fan has room to open beside the label.
        let pad = vec2(t.space.l, spacing.button_padding.y);
        let size = (galley.size() + pad * 2.0).max(spacing.interact_size);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        response
            .widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, self.text.clone()));
        let radius = t.radius.s;
        let label_at = rect.center() - galley.size() / 2.0;
        if enabled {
            let on = response.hovered() || response.has_focus();
            let dark = Tokens::of(ui.ctx(), Theme::Dark);
            let inks = Inks::of(&dark);
            let face = face_x(ui, rect, response.id, on);
            let settle = Glide::new(response.id.with("spectrum_label"))
                .value(ui, if on { 1.0 } else { 0.0 });
            let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            painter.rect_filled(rect, radius, inks.body);
            paint_light(&painter, rect, face, inks);
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(t.stroke.thin, dark.colors.line),
                StrokeKind::Inside,
            );
            if response.is_pointer_button_down_on() {
                painter.rect_filled(rect, radius, Color32::from_black_alpha(48));
            }
            if response.has_focus() {
                ui.painter().rect_stroke(
                    rect.expand(t.stroke.thin),
                    radius,
                    Stroke::new(t.stroke.thick, t.colors.focus),
                    StrokeKind::Outside,
                );
            }
            let split = if on { 1.0 - settle } else { 0.0 };
            paint_label(ui, label_at, galley, inks.label, split);
        } else {
            let painter = ui.painter();
            painter.rect_filled(rect, radius, t.colors.surface_raised);
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(t.stroke.thin, t.colors.line),
                StrokeKind::Inside,
            );
            painter.galley(label_at, galley, t.colors.text_muted);
        }
        match self.disabled_because {
            Some(why) => response.on_hover_text(why),
            None => response.on_hover_text(self.tooltip),
        }
    }
}

/// The gallery's samples: the button, and one that says why it is off.
pub(crate) fn gallery(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.add(SpectrumButton::new(
            "Connect",
            "Spectrum button: a prism splits white light; hover it, the label splits too (THM-29)",
        ));
        ui.add(
            SpectrumButton::new("Connect", "Spectrum button, off")
                .disabled_because(Some("no device found to connect to")),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::{AA_TEXT, contrast};
    use egui::{Pos2, pos2};

    /// The light the bands add at `p`: each band's colour by how near `p` lies to its middle line, falling to 0
    /// half a beam away and over half a beam past either end, as `strip_mesh` fades it.
    fn light_at(bands: &[light::Band], p: Pos2) -> Color32 {
        let half = 0.5 * BEAM_PT;
        bands.iter().fold(Color32::TRANSPARENT, |sum, b| {
            let axis = b.to - b.from;
            let len = axis.length();
            let dir = axis / len;
            let along = (p - b.from).dot(dir);
            let across = (p - b.from).dot(vec2(-dir.y, dir.x)).abs();
            let past = (-along).max(along - len).max(0.0);
            let w = (1.0 - across / half).max(0.0) * (1.0 - past / half).max(0.0);
            sum + b.color.gamma_multiply(w)
        })
    }

    /// The label is AA against every point of the lit body, at rest and through a drift: the inks are the
    /// same in both themes.
    #[test]
    fn label_is_aa_across_the_whole_run() {
        let inks = Inks::of(&Tokens::dark());
        let mut worst = f32::MAX;
        for width in [56.0, 80.0, 120.0, 200.0] {
            let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 24.0));
            for step in 0..=8 {
                let face = Prism::rest_x(rect) + DRIFT_SPAN * width * step as f32 / 8.0;
                let bands = Prism::new(rect, face).bands(&inks.bands);
                for ix in 0..=(2.0 * width) as usize {
                    for iy in 0..=48 {
                        let p = pos2(0.5 * ix as f32, 0.5 * iy as f32);
                        let bg = inks.body + light_at(&bands, p);
                        let ink = bg + additive(inks.label, 1.0);
                        worst = worst.min(contrast(ink.to_opaque(), bg.to_opaque()));
                    }
                }
            }
        }
        assert!(worst >= AA_TEXT, "worst point {worst:.2}");
        assert!(
            contrast(inks.label, inks.body) >= AA_TEXT,
            "the label on the dark body"
        );
    }

    /// The light theme keeps the dark body: the inks come from the dark tokens.
    #[test]
    fn both_themes_use_the_dark_body() {
        let inks = Inks::of(&Tokens::dark());
        assert_eq!(inks.body, Tokens::dark().colors.surface_raised);
        assert!(crate::contrast::luminance(inks.body) < 0.05);
    }
}
