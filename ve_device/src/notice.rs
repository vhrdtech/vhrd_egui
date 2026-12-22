//! Something the person should know, with what to do about it.

use egui::{Align, Frame, Layout, Margin, Response, RichText, Stroke, Ui};
use ve_theme::{ActionButton, Tokens, Tone, UiExt as _};

/// How strong a notice's fill is.
const FILL_ALPHA: f32 = 0.12;

/// The button of a [`Notice`].
pub struct NoticeAction {
    text: String,
    tooltip: String,
    disabled_because: Option<String>,
}

impl NoticeAction {
    /// A button that puts the matter right; `tooltip` says what it does.
    pub fn new(text: impl Into<String>, tooltip: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tooltip: tooltip.into(),
            disabled_because: None,
        }
    }

    /// Off while there is a reason, shown on hover.
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.disabled_because = why.map(Into::into);
        self
    }
}

/// What a [`Notice`] gives back.
pub struct NoticeResponse {
    /// Its button was clicked this frame.
    pub clicked: bool,
    /// The whole notice.
    pub response: Response,
}

/// A notice in a device panel: a bar in the tone at the left, a tag for what it is about, what is the matter, what to
/// do about it, a button that does it. For one plain line use [`ve_theme::props::notice`].
pub struct Notice {
    tone: Tone,
    text: String,
    tag: Option<String>,
    advice: Option<String>,
    action: Option<NoticeAction>,
}

impl Notice {
    /// A notice saying `text`: [`Tone::Crit`] when something is stopped by it, [`Tone::Warn`] when not.
    pub fn new(tone: Tone, text: impl Into<String>) -> Self {
        Self {
            tone,
            text: text.into(),
            tag: None,
            advice: None,
            action: None,
        }
    }

    /// What the notice is about, in a word (`gain`).
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// What the person can do, on a line of its own.
    pub fn advice(mut self, advice: impl Into<String>) -> Self {
        self.advice = Some(advice.into());
        self
    }

    /// The button at the right.
    pub fn action(mut self, action: NoticeAction) -> Self {
        self.action = Some(action);
        self
    }

    /// Draws the notice over the panel's width.
    pub fn show(self, ui: &mut Ui) -> NoticeResponse {
        let t = Tokens::of_ui(ui);
        let color = self.tone.color(&t);
        let margin = Margin {
            left: (t.space.s + t.space.xs) as i8,
            right: t.space.s as i8,
            top: t.space.xs as i8,
            bottom: t.space.xs as i8,
        };
        let fill = color.gamma_multiply(FILL_ALPHA);
        let ink = t.legible(self.tone.ink(&t), fill.blend(ui.visuals().panel_fill));
        let out = Frame::new().fill(fill).inner_margin(margin).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let clicked = self.action.is_some_and(|action| {
                    let button = ActionButton::new(action.text, action.tooltip);
                    ui.add(button.disabled_because(action.disabled_because))
                        .clicked()
                });
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(tag) = self.tag {
                            ui.badge(tag, self.tone, self.text.as_str());
                        }
                        ui.label(RichText::new(self.text).color(ink));
                    });
                    if let Some(advice) = self.advice {
                        ui.label(RichText::new(advice).small().color(t.colors.text_muted));
                    }
                });
                clicked
            })
            .inner
        });
        let rect = out.response.rect;
        let x = rect.left() + t.stroke.thick / 2.0;
        ui.painter()
            .vline(x, rect.y_range(), Stroke::new(t.stroke.thick, color));
        NoticeResponse {
            clicked: out.inner,
            response: out.response,
        }
    }
}
