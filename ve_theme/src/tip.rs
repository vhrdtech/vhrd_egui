//! [`Tip`]: the card every button shows on hover (THM-64).

use std::borrow::Cow;

use egui::{
    Align, FontId, Frame, Label, Layout, Margin, Response, RichText, Stroke, TextStyle,
    TextWrapMode, Tooltip, Ui, WidgetText,
};
use ve_i18n::t;

use crate::Tokens;
use crate::typography::TypeStep;

/// The widest a card gets, points; a longer text wraps.
const WIDTH: f32 = 302.0;
/// Between the name and what stands at the right end of its line, points.
const NAME_GAP: f32 = 16.0;

/// What a control says while the pointer rests on it: its name in the menu's words, its key, what a click does now, and
/// while it is off the reason instead.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, selected: bool) {
/// use ve_theme::Tip;
///
/// let button = ui.add_enabled(selected, egui::Button::new("Loop"));
/// Tip::new("Loop the selection")
///     .key("Ctrl+L")
///     .text("Plays the selected stretch again and again.")
///     .off_because((!selected).then_some("nothing is selected. Drag on the ruler to select a stretch."))
///     .show(button);
/// # }
/// ```
///
/// It opens after egui's `tooltip_delay` (half a second); a control that is off shows it with the keyboard on it too.
#[must_use = "a tip shows with `show`"]
#[derive(Clone, Default)]
pub struct Tip<'a> {
    name: Cow<'a, str>,
    aside: Cow<'a, str>,
    text: Option<WidgetText>,
    off: Option<Cow<'a, str>>,
    foot: Option<Cow<'a, str>>,
}

impl<'a> Tip<'a> {
    /// The card of the control `name`.
    pub fn new(name: impl Into<Cow<'a, str>>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// The key that does the same, as [`egui::Context::format_shortcut`] writes it; empty for none.
    pub fn key(self, key: impl Into<Cow<'a, str>>) -> Self {
        self.value(key)
    }

    /// What it stands at now, in the key's place, for a control that has a value.
    pub fn value(mut self, value: impl Into<Cow<'a, str>>) -> Self {
        self.aside = value.into();
        self
    }

    /// What a click does now. A text that only repeats the name is left out.
    pub fn text(mut self, text: impl Into<WidgetText>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Off while `why` is `Some`: what stops it, and what turns it on. The card writes "Off:" before it, and it takes the
    /// place of the text.
    pub fn off_because(mut self, why: Option<impl Into<Cow<'a, str>>>) -> Self {
        self.off = why.map(Into::into);
        self
    }

    /// A quiet line at the foot, under a rule.
    pub fn foot(mut self, foot: Option<impl Into<Cow<'a, str>>>) -> Self {
        self.foot = foot.map(Into::into);
        self
    }

    /// The name, for a screen reader.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// Shows the card for `response`, and gives the response back.
    pub fn show(self, response: Response) -> Response {
        let mut tooltip = if self.off.is_some() && response.has_focus() {
            Tooltip::for_widget(&response)
        } else if response.enabled() {
            Tooltip::for_enabled(&response)
        } else {
            Tooltip::for_disabled(&response)
        };
        let style = response.ctx.global_style();
        let line = style.visuals.weak_text_color();
        let frame = Frame::popup(&style)
            .inner_margin(Margin {
                left: 9,
                right: 9,
                top: 6,
                bottom: 7,
            })
            .corner_radius(2)
            .stroke(Stroke::new(1.0, line.gamma_multiply(0.6)));
        tooltip.popup = tooltip.popup.frame(frame);
        tooltip.show(|ui| self.ui(ui));
        response
    }

    /// The card's content, for a card that something else opens.
    pub fn ui(self, ui: &mut Ui) {
        let tokens = Tokens::of_ui(ui);
        let (ink, soft) = (tokens.colors.text, tokens.colors.text_muted);
        let text = match &self.off {
            Some(why) => Some(WidgetText::from(t!("tip-off", why = why.as_ref()))),
            None => self
                .text
                .filter(|t| !t.is_empty() && t.text() != self.name.as_ref()),
        };
        let [name_font, value_font] = head_fonts(ui, &tokens.type_scale.body);
        let aside = RichText::new(self.aside).font(value_font).color(ink);
        let aside = lay_out(ui, aside.into(), WIDTH);
        let name = RichText::new(self.name).font(name_font).color(ink);
        let beside = if aside.is_empty() {
            0.0
        } else {
            NAME_GAP + aside.size().x
        };
        let name = lay_out(ui, name.into(), WIDTH - beside);
        let text = text.map(|t| {
            let t = match t {
                WidgetText::Text(t) => RichText::new(t).color(soft).into(),
                rich => rich,
            };
            lay_out(ui, t, WIDTH)
        });
        let foot = self.foot.map(|foot| {
            let font = tokens.type_scale.caption.font_id();
            lay_out(ui, RichText::new(foot).font(font).color(soft).into(), WIDTH)
        });
        let below = text.iter().chain(&foot).map(|g| g.size().x);
        ui.set_width(below.fold(name.size().x + beside, f32::max).ceil());
        ui.spacing_mut().item_spacing.y = 3.0;
        if !name.is_empty() || !aside.is_empty() {
            ui.horizontal(|ui| {
                // painted only: the control has this name already, a reader must not hear it twice
                let (_, at) = ui.allocate_space(name.size());
                ui.painter().galley(at.min, name, ink);
                if !aside.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(Label::new(aside))
                    });
                }
            });
        }
        if let Some(text) = text {
            ui.add(Label::new(text));
        }
        if let Some(foot) = foot {
            ui.separator();
            ui.add(Label::new(foot));
        }
    }
}

fn lay_out(ui: &Ui, text: WidgetText, width: f32) -> std::sync::Arc<egui::Galley> {
    text.into_galley(ui, Some(TextWrapMode::Wrap), width, TextStyle::Body)
}

/// The fonts of the name and of the key or value; the second a point smaller, since its cells look larger than letters.
#[cfg(feature = "fonts")]
fn head_fonts(ui: &Ui, step: &TypeStep) -> [FontId; 2] {
    let ctx = ui.ctx();
    [
        crate::brand_font(ctx, step.size),
        crate::number_font(ctx, step.size - 1.0),
    ]
}

/// The fonts of the name and of the key or value, without the brand's own.
#[cfg(not(feature = "fonts"))]
fn head_fonts(_: &Ui, step: &TypeStep) -> [FontId; 2] {
    [
        FontId::proportional(step.size),
        FontId::monospace(step.size - 1.0),
    ]
}
