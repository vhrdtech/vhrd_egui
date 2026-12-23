//! [`ActionButton`]: a button with its tooltip that is off for a reason it says (THM-49).
//!
//! The plain, primary, danger and icon buttons of every view in one builder, so "disabled things say why" is
//! one call: `ui.add(ActionButton::new("Save", "Writes the file").disabled_because(why_not))`.

use egui::{
    Button, Color32, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextStyle, TextWrapMode,
    Ui, Widget, WidgetInfo, WidgetText, WidgetType,
};

use crate::hatch::disabled_hatch;
use crate::{Tokens, Tone};

/// How an [`ActionButton`] stands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonRole {
    /// egui's own button: most actions.
    #[default]
    Plain,
    /// The one main action of a view: filled with `primary`. Never a Save: that is a plain button.
    Primary,
    /// A destructive action (delete, reset, disconnect): filled with `crit`.
    Danger,
}

/// A button that says on hover what it does, or why it is off (THM-49).
///
/// - [`ActionButton::new`] takes the tooltip, so no button goes without one; [`ActionButton::icon`] is a glyph
///   with a name for screen readers and tests.
/// - [`primary`](ActionButton::primary) and [`danger`](ActionButton::danger) fill it as
///   [`UiExt::primary_button`](crate::UiExt::primary_button) and
///   [`UiExt::danger_button`](crate::UiExt::danger_button) do.
/// - [`takes_enter`](ActionButton::takes_enter) makes a plain button the answer of Enter in a [`crate::Dialog`]: Save.
/// - [`disabled_because`](ActionButton::disabled_because) turns it off while the reason is `Some`: then it wears
///   the one disabled look of THM-41 whatever its role (no fill, hatched, muted label), takes no click and says
///   why on hover. A button inside a disabled `Ui` looks the same and keeps its tooltip.
///
/// ```ignore
/// let why_not = busy.then_some("The last command for this role is still on its way");
/// if ui.add(ActionButton::new("Remove…", "Takes the role out of the session").disabled_because(why_not)).clicked() {
///     arm();
/// }
/// ```
#[must_use = "a widget does nothing until added to a Ui"]
#[derive(Clone, Debug)]
pub struct ActionButton {
    text: String,
    name: Option<String>,
    tooltip: WidgetText,
    role: ButtonRole,
    tone: Option<Tone>,
    takes_enter: bool,
    key: String,
    disabled_because: Option<String>,
}

impl ActionButton {
    /// A plain button labelled `text` (a verb: "Save", "Remove…"); `tooltip` says what a click does.
    pub fn new(text: impl Into<String>, tooltip: impl Into<WidgetText>) -> Self {
        Self {
            text: text.into(),
            name: None,
            tooltip: tooltip.into(),
            role: ButtonRole::Plain,
            tone: None,
            takes_enter: false,
            key: String::new(),
            disabled_because: None,
        }
    }

    /// A button showing `glyph` (a Phosphor icon or a symbol), named `name` for screen readers and tests;
    /// `tooltip` says what a click does.
    pub fn icon(
        glyph: impl Into<String>,
        name: impl Into<String>,
        tooltip: impl Into<WidgetText>,
    ) -> Self {
        Self {
            name: Some(name.into()),
            ..Self::new(glyph, tooltip)
        }
    }

    /// Filled with `primary`: the one main action of a view.
    pub fn primary(self) -> Self {
        self.role(ButtonRole::Primary)
    }

    /// Filled with `crit`: a destructive action. Say in the tooltip what is lost.
    pub fn danger(self) -> Self {
        self.role(ButtonRole::Danger)
    }

    /// Enter in a [`crate::Dialog`] answers with it, as with a primary button, and it looks as it did: for a Save,
    /// which is the likely answer and never red.
    pub fn takes_enter(mut self) -> Self {
        self.takes_enter = true;
        self
    }

    /// Stands out as `role`.
    pub fn role(mut self, role: ButtonRole) -> Self {
        self.role = role;
        self
    }

    /// The label of a plain button in `tone`'s ink, kept legible on the button's fill: `Tone::Crit` for a
    /// destructive action that must not stand out ("Delete" beside a prominent "Keep"). A filled role ignores it.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The key that does the same, as [`egui::Context::format_shortcut`] writes it; shown on hover.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// Off while `why` is `Some`: what stops it and what would turn it on. The reason shows on hover in place of
    /// the tooltip.
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.disabled_because = why.map(Into::into);
        self
    }

    /// Whether Enter in a [`crate::Dialog`] answers with it: a primary button or one that [takes
    /// Enter](Self::takes_enter), while it is on; never a destructive one.
    pub(crate) fn answers_enter(&self) -> bool {
        let is_answer = match self.role {
            ButtonRole::Primary => true,
            ButtonRole::Plain => self.takes_enter,
            ButtonRole::Danger => false,
        };
        is_answer && self.disabled_because.is_none()
    }

    /// The name a screen reader and a test find it by: the icon's name, else the text.
    fn label(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.text)
    }
}

impl Widget for ActionButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = Tokens::of_ui(ui);
        let enabled = ui.is_enabled() && self.disabled_because.is_none();
        let response = if enabled {
            match self.role {
                ButtonRole::Plain => plain(ui, &t, &self.text, self.tone),
                ButtonRole::Primary => filled(ui, &t, &self.text, t.colors.primary),
                ButtonRole::Danger => filled(ui, &t, &self.text, t.colors.crit),
            }
        } else {
            off(ui, &t, &self.text)
        };
        let label = self.label().to_owned();
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, &label));
        crate::Tip::new(label)
            .key(self.key)
            .text(self.tooltip)
            .off_because(self.disabled_because)
            .show(response)
    }
}

/// egui's own button, its label in `tone`'s ink when there is one.
fn plain(ui: &mut Ui, t: &Tokens, text: &str, tone: Option<Tone>) -> Response {
    let Some(tone) = tone else {
        return ui.add(Button::new(text));
    };
    let fill = ui.visuals().widgets.inactive.weak_bg_fill;
    let ink = t.legible(tone.ink(t), fill);
    ui.add(Button::new(RichText::new(text).color(ink)))
}

/// An egui button whose rest, hover and press fills are `fill` and whose label is the matching on-colour.
fn filled(ui: &mut Ui, t: &Tokens, text: &str, fill: Color32) -> Response {
    let on = t.on(fill);
    let hovered = fill.lerp_to_gamma(t.colors.text, 0.15);
    let pressed = fill.lerp_to_gamma(t.colors.text, 0.28);
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        for (state, f) in [
            (&mut w.inactive, fill),
            (&mut w.hovered, hovered),
            (&mut w.active, pressed),
        ] {
            state.weak_bg_fill = f;
            state.bg_fill = f;
            state.bg_stroke = Stroke::new(t.stroke.thin, f);
            state.fg_stroke.color = on;
        }
        ui.add(Button::new(text))
    })
    .inner
}

/// The button off: egui's plain rest fill whatever the role, a hairline edge, hatched (THM-41) and the label
/// muted; only a hover sense, so it takes no click and no keyboard focus. As wide and high as the button on.
fn off(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    let galley = WidgetText::from(text).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Button,
    );
    let padding = ui.spacing().button_padding;
    let mut size = galley.size() + 2.0 * padding;
    size.y = size.y.max(ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let rest = ui.visuals().widgets.inactive;
        let label = Rect::from_center_size(rect.center(), galley.size());
        let painter = ui.painter();
        painter.rect(
            rect,
            rest.corner_radius,
            rest.weak_bg_fill,
            Stroke::new(t.stroke.thin, t.colors.line),
            StrokeKind::Inside,
        );
        painter.extend(disabled_hatch(t, rect, rest.corner_radius, &[label]));
        painter.galley(label.min, galley, t.colors.text_muted.gamma_multiply(0.7));
    }
    response
}
