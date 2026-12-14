//! [`UiExt`]: the styles egui's `Style` cannot express (THM-4).
//!
//! Every interactive helper takes its tooltip as an argument, so the AGENTS.md UI guide rule "generous
//! tooltips" holds by construction: say what it is, its unit, what clicking it does.

use egui::{
    Align2, Color32, CornerRadius, Frame, InnerResponse, Margin, Response, RichText, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, WidgetText, WidgetType, vec2,
};
use std::sync::Arc;

use crate::contrast::{AAA_TEXT, ensure_contrast};
use crate::typography::{Face, TypeStep};
use crate::{ActionButton, Tokens};

/// What a [`UiExt::badge`] says, which picks its color. Status tones are never the only carrier of meaning:
/// the badge text is the label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Versions, variants, counts: hairline box, muted text.
    Neutral,
    /// Something to notice or going on, not a problem: the teal of `accent`, the first series. Not `focus`, the
    /// brand red, which beside `Crit` would read as an error.
    Accent,
    /// Healthy / online.
    Good,
    /// Degraded / needs attention.
    Warn,
    /// Failing / critical.
    Crit,
    /// Offline / disabled.
    Off,
}

impl Tone {
    /// The tone's base color in `tokens`.
    pub fn color(self, tokens: &Tokens) -> Color32 {
        let c = &tokens.colors;
        match self {
            Self::Neutral => c.line_strong,
            Self::Accent => c.accent,
            Self::Good => c.good,
            Self::Warn => c.warn,
            Self::Crit => c.crit,
            Self::Off => c.off,
        }
    }

    /// The colour of text or a glyph drawn in this tone (THM-16): [`Tone::color`], except `Neutral`, whose base
    /// colour is a hairline's (`line_strong`, a badge's border) and too faint for ink: there the muted text
    /// colour, as a neutral badge's text.
    pub fn ink(self, tokens: &Tokens) -> Color32 {
        match self {
            Self::Neutral => tokens.colors.text_muted,
            _ => self.color(tokens),
        }
    }
}

/// How a [`UiExt::badge`] in a [`Tone`] is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadgeColors {
    /// The background: the tone's opaque soft fill.
    pub fill: Color32,
    /// The outline: the tone's line, 3:1 on the surfaces.
    pub line: Color32,
    /// The caption: the tone's solid, nudged toward `text` until it is AAA on `fill`.
    pub text: Color32,
}

impl Tone {
    /// The badge colours of this tone in `tokens`. The states take their brand status ramp (soft, line, solid);
    /// `Accent` takes the teal figure fill under `accent`; `Neutral` is a hairline box with muted text on no
    /// fill. The caption of a filled badge is AAA ([`AAA_TEXT`]): it is small mono text.
    pub fn badge_colors(self, tokens: &Tokens) -> BadgeColors {
        let c = &tokens.colors;
        let (fill, line, solid) = match self {
            Self::Neutral => {
                return BadgeColors {
                    fill: Color32::TRANSPARENT,
                    line: c.line_strong,
                    text: c.text_muted,
                };
            }
            Self::Accent => (c.figure.teal.fill, c.accent, c.accent),
            Self::Good => (c.status.ok.soft, c.status.ok.line, c.status.ok.solid),
            Self::Warn => (
                c.status.warning.soft,
                c.status.warning.line,
                c.status.warning.solid,
            ),
            Self::Crit => (
                c.status.error.soft,
                c.status.error.line,
                c.status.error.solid,
            ),
            Self::Off => (
                c.status.neutral.soft,
                c.status.neutral.line,
                c.status.neutral.solid,
            ),
        };
        BadgeColors {
            fill,
            line,
            text: ensure_contrast(solid, fill, c.text, AAA_TEXT),
        }
    }
}

/// VHRD styles on top of egui. `use ve_theme::UiExt as _;` then `ui.primary_button(..)`.
pub trait UiExt {
    /// The `Ui` the helpers draw into.
    fn ui_mut(&mut self) -> &mut Ui;

    /// The tokens for this `Ui`'s current theme (dark or light), as installed by [`crate::setup`].
    fn tokens(&mut self) -> Arc<Tokens> {
        Tokens::of_ui(self.ui_mut())
    }

    /// The one main action of a view: filled with `primary`, text in the matching on-color. A button that can be
    /// off is an [`ActionButton`] with `.primary().disabled_because(why)`.
    fn primary_button(
        &mut self,
        text: impl Into<String>,
        tooltip: impl Into<WidgetText>,
    ) -> Response {
        self.ui_mut()
            .add(ActionButton::new(text, tooltip).primary())
    }

    /// A destructive action (delete, reset, disconnect): filled with `crit`. Say in the tooltip what is lost. A
    /// button that can be off is an [`ActionButton`] with `.danger().disabled_because(why)`.
    fn danger_button(
        &mut self,
        text: impl Into<String>,
        tooltip: impl Into<WidgetText>,
    ) -> Response {
        self.ui_mut().add(ActionButton::new(text, tooltip).danger())
    }

    /// A section title in the `title` style with a hairline running to the right edge. Returns the title's
    /// response (with `tooltip`), e.g. for `ve_basics::hover_link`.
    fn section_header(
        &mut self,
        title: impl Into<String>,
        tooltip: impl Into<WidgetText>,
    ) -> Response {
        let ui = self.ui_mut();
        let t = Tokens::of_ui(ui);
        ui.add_space(t.space.s);
        let response = ui
            .horizontal(|ui| {
                let r = ui.label(
                    RichText::new(title.into())
                        .font(t.type_scale.title.font_id())
                        .color(t.colors.title),
                );
                let y = r.rect.center().y;
                let x0 = r.rect.right() + t.space.m;
                let x1 = ui.max_rect().right();
                if x1 > x0 {
                    ui.painter()
                        .hline(x0..=x1, y, Stroke::new(t.stroke.thin, t.colors.line));
                }
                r
            })
            .inner;
        ui.add_space(t.space.xs);
        response.on_hover_text(tooltip)
    }

    /// A full-width title bar at the top of a panel: `title` on the left (in the `title` style, with
    /// `tooltip`), whatever `add_right` adds (buttons, a badge) on the right, a hairline below.
    /// The returned response is the title's.
    fn panel_title_bar<R>(
        &mut self,
        title: impl Into<String>,
        tooltip: impl Into<WidgetText>,
        add_right: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        let ui = self.ui_mut();
        let t = Tokens::of_ui(ui);
        let title = title.into();
        let tooltip = tooltip.into();
        let frame = Frame::new()
            .fill(t.colors.surface_raised)
            .inner_margin(Margin::symmetric(t.space.m as i8, t.space.s as i8));
        let inner = frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let height = t
                .type_scale
                .title
                .line_height
                .max(ui.spacing().interact_size.y);
            egui::Sides::new().height(height).show(
                ui,
                |ui| {
                    ui.label(
                        RichText::new(title)
                            .font(t.type_scale.title.font_id())
                            .color(t.colors.title),
                    )
                    .on_hover_text(tooltip)
                },
                add_right,
            )
        });
        let rect = inner.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(t.stroke.thin, t.colors.line),
        );
        let (title_response, right) = inner.inner;
        InnerResponse::new(right, title_response)
    }

    /// A compact horizontal strip for tool buttons on a `surface` fill. Give each button its tooltip.
    fn toolbar<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let ui = self.ui_mut();
        let t = Tokens::of_ui(ui);
        Frame::new()
            .fill(t.colors.surface)
            .stroke(Stroke::new(t.stroke.thin, t.colors.line))
            .corner_radius(CornerRadius::same(t.radius.m))
            .inner_margin(Margin::same(t.space.s as i8))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = t.space.s;
                ui.spacing_mut().button_padding = vec2(t.space.s + t.space.xs, t.space.xs);
                ui.horizontal(add_contents).inner
            })
    }

    /// A check box (THM-26, THM-45): `ui.check(&mut on, "Pads")`, the one check box of every app; egui's
    /// `ui.checkbox` is a disallowed method in the workspace. Chain `.on_hover_text` for what ticking it
    /// does and `.on_disabled_hover_text` for why it is off, as on egui's; [`crate::props::Checkbox`] has the
    /// indeterminate bar and `disabled_because`.
    fn check(&mut self, on: &mut bool, label: impl Into<WidgetText>) -> Response {
        self.ui_mut().add(crate::props::Checkbox::new(on, label))
    }

    /// An on/off switch (THM-25, THM-45): `ui.switch(&mut live, "Live")`, for a setting that takes effect at
    /// once; it replaces egui's `toggle_value`. Chain the hover texts as on [`UiExt::check`].
    fn switch(&mut self, on: &mut bool, label: impl Into<WidgetText>) -> Response {
        self.ui_mut().add(crate::props::Switch::new(on, label))
    }

    /// Secondary text (hints, units, explanations) in `text_muted`. Still AA on every background.
    fn muted_label(&mut self, text: impl Into<RichText>) -> Response {
        let ui = self.ui_mut();
        let color = Tokens::of_ui(ui).colors.text_muted;
        ui.label(text.into().color(color))
    }

    /// A small mono badge: a version, a variant, or a state. `tone` picks the color; the text is always the
    /// label (status is never color alone), `tooltip` says what it means.
    fn badge(
        &mut self,
        text: impl Into<String>,
        tone: Tone,
        tooltip: impl Into<WidgetText>,
    ) -> Response {
        let ui = self.ui_mut();
        let t = Tokens::of_ui(ui);
        let text = text.into();
        let BadgeColors {
            fill,
            line,
            text: text_color,
        } = tone.badge_colors(&t);
        let step = TypeStep {
            face: Face::Mono,
            ..t.type_scale.caption
        };
        // A state badge's caption is bold: 11 pt strokes of the regular face are a pixel thin and read pale.
        #[cfg(feature = "fonts")]
        let font = match tone {
            Tone::Neutral => step.font_id(),
            _ => crate::number_font(ui.ctx(), step.size),
        };
        #[cfg(not(feature = "fonts"))]
        let font = step.font_id();
        let galley = ui.painter().layout_no_wrap(text.clone(), font, text_color);
        let pad = vec2(t.space.s + t.space.xs, t.space.xs);
        let size = galley.size() + 2.0 * pad;
        let (rect, response) = ui.allocate_exact_size(size.max(Vec2::ZERO), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &text));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let radius = CornerRadius::same(t.radius.s);
            painter.rect(
                rect,
                radius,
                fill,
                Stroke::new(t.stroke.thin, line),
                StrokeKind::Inside,
            );
            painter.galley(
                Align2::CENTER_CENTER
                    .anchor_size(rect.center(), galley.size())
                    .min,
                galley,
                text_color,
            );
        }
        response.on_hover_text(tooltip)
    }
}

impl UiExt for Ui {
    fn ui_mut(&mut self) -> &mut Ui {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::{AA_TEXT, contrast};
    use crate::hue::is_alert_hue;

    /// A filled badge is an opaque fill with an AAA caption and a 3:1 outline, in both themes.
    #[test]
    fn badges_read_in_both_themes() {
        for (name, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            for tone in [Tone::Accent, Tone::Good, Tone::Warn, Tone::Crit, Tone::Off] {
                let b = tone.badge_colors(&t);
                assert!(b.fill.is_opaque(), "{name} {tone:?}: fill {:?}", b.fill);
                let k = contrast(b.text, b.fill);
                assert!(k >= AAA_TEXT, "{name} {tone:?}: caption {k:.2}");
                let k = contrast(b.line, t.colors.bg);
                assert!(k >= 3.0, "{name} {tone:?}: outline on bg {k:.2}");
            }
            let n = Tone::Neutral.badge_colors(&t);
            assert!(
                contrast(n.text, t.colors.bg) >= AA_TEXT,
                "{name} neutral caption"
            );
        }
    }

    /// The accent tone is no red or orange: beside `Crit` it would read as an error, whatever `focus` is.
    #[test]
    fn the_accent_tone_is_no_alert_hue() {
        for (name, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            let b = Tone::Accent.badge_colors(&t);
            for (what, c) in [
                ("color", Tone::Accent.color(&t)),
                ("badge line", b.line),
                ("badge text", b.text),
            ] {
                assert!(!is_alert_hue(c), "{name} accent {what}: {c:?}");
            }
        }
    }
}
