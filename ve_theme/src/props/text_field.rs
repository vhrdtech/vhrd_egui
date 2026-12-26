//! [`TextField`]: a text set on Enter or a click elsewhere, taken back with Escape (THM-48).
//!
//! The field shows a value the caller keeps and changes nothing itself: what was typed comes back in
//! [`TextFieldResponse::committed`] once, and the caller sets it (a file, a device, a command). Until then the
//! text being typed is a draft in egui memory under the field's id, so a new read of the value underneath (a
//! device polled, a settings file loaded again) does not overwrite it.

use egui::{Align, Color32, Context, Id, Key, Margin, Response, TextEdit, Ui, WidgetText, vec2};

use super::{field_height, input_fill, theme_of};
use crate::Tokens;

/// The longest text the field takes, in characters, unless [`TextField::char_limit`] says otherwise.
pub const TEXT_CHARS_MAX: usize = 4096;

/// What the tooltip adds to say how the field works.
const HOW: &str = "Enter or a click elsewhere sets it, Escape takes it back";

/// A text set on Enter or a click elsewhere, taken back with Escape.
///
/// - Typing makes a draft; the value underneath may change meanwhile and the draft stays as typed.
/// - Enter, Tab or a click elsewhere commits the draft: [`TextFieldResponse::committed`] holds it this frame when
///   it differs from the value shown. Escape drops it and the field shows the value again
///   ([`TextFieldResponse::taken_back`]).
/// - A caller that cannot take the text (it does not parse, the write failed) calls
///   [`TextFieldResponse::refuse`]: the text stays in the field as a draft, to be fixed or taken back.
///
/// ```ignore
/// let r = TextField::new(&device.label)
///     .label(format!("Label of {}", device.serial))
///     .hint("bench left")
///     .tooltip("The name shown in the device list; stored on the device")
///     .disabled_because((!device.writable).then_some("The device is read-only"))
///     .show(ui);
/// if let Some(label) = r.committed {
///     commands.set_label(device.serial, label);
/// }
/// ```
pub struct TextField<'a> {
    current: &'a str,
    label: Option<String>,
    hint: Option<WidgetText>,
    tooltip: Option<WidgetText>,
    disabled_because: Option<String>,
    width: Option<f32>,
    id_salt: Option<Id>,
    char_limit: usize,
    trim: bool,
    height: Option<f32>,
    fill: Option<Color32>,
    focus_edge: Option<Color32>,
    has_tooltip: bool,
    is_wrapped: bool,
}

/// What a [`TextField`] did this frame.
#[derive(Debug)]
#[must_use = "read `committed`: the field sets nothing itself"]
pub struct TextFieldResponse {
    /// The text box.
    pub response: Response,
    /// The text typed in place of the value, once, in the frame it was committed; `None` when it was taken back
    /// or is the value already.
    pub committed: Option<String>,
    /// Escape dropped a draft this frame.
    pub taken_back: bool,
    draft_id: Id,
}

impl TextFieldResponse {
    /// The caller did not take [`Self::committed`]: the text stays in the field as a draft, shown until it is
    /// committed again or taken back with Escape. Takes the context, so a caller may decide after the frame's
    /// drawing.
    pub fn refuse(&self, ctx: &Context) {
        if let Some(text) = &self.committed {
            let draft = Draft {
                text: text.clone(),
                focused: false,
            };
            ctx.data_mut(|d| d.insert_temp(self.draft_id, draft));
        }
    }
}

/// The text typed and not yet committed, in egui memory under the field's id.
#[derive(Clone, Default)]
struct Draft {
    text: String,
    /// The field had the focus in the last frame it was drawn: losing it commits.
    focused: bool,
}

impl<'a> TextField<'a> {
    /// A field showing `current`, the value the caller keeps.
    pub fn new(current: &'a str) -> Self {
        Self {
            current,
            label: None,
            hint: None,
            tooltip: None,
            disabled_because: None,
            width: None,
            id_salt: None,
            char_limit: TEXT_CHARS_MAX,
            trim: false,
            height: None,
            fill: None,
            focus_edge: None,
            has_tooltip: true,
            is_wrapped: false,
        }
    }

    /// Its name for a screen reader and a test, where no label beside it names it: `Label of 0A1B`.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// What it says while empty.
    pub fn hint(mut self, hint: impl Into<WidgetText>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// What the text is and what setting it does, on hover; how to set it is added.
    pub fn tooltip(mut self, tooltip: impl Into<WidgetText>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Off when `why` is `Some`: greyed, the value shown, `why` on hover; a draft is dropped.
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.disabled_because = why.map(Into::into);
        self
    }

    /// The width; default: the width on offer.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Key the field and its draft by this, so the draft stays with its value when rows move.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id_salt = Some(Id::new(salt));
        self
    }

    /// The longest text it takes, in characters (default [`TEXT_CHARS_MAX`]).
    pub fn char_limit(mut self, chars: usize) -> Self {
        self.char_limit = chars;
        self
    }

    /// Blanks at both ends of the typed text are dropped before it is compared and committed.
    pub fn trim(mut self) -> Self {
        self.trim = true;
        self
    }

    /// The height; default: a property row's.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// The ground; default: an input's.
    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = Some(fill);
        self
    }

    /// The edge while it has the keyboard; default: the thin red of the focus.
    pub fn focus_edge(mut self, color: Color32) -> Self {
        self.focus_edge = Some(color);
        self
    }

    /// No hover text at all, for a part that brings its own.
    pub fn without_tooltip(mut self) -> Self {
        self.has_tooltip = false;
        self
    }

    /// A text longer than the width goes on in the next line and the field grows with it; the height is that of the
    /// first line. Enter still commits; a line break comes in only with a text that is pasted or has one.
    pub fn wrapped(mut self) -> Self {
        self.is_wrapped = true;
        self
    }

    /// Draws the field and gives what was committed.
    pub fn show(self, ui: &mut Ui) -> TextFieldResponse {
        let t = Tokens::of_ui(ui);
        let enabled = ui.is_enabled() && self.disabled_because.is_none();
        let id = match self.id_salt {
            Some(salt) => ui.make_persistent_id(salt),
            None => ui.next_auto_id().with("text field"),
        };
        let draft_id = id.with("draft");
        let mut draft: Option<Draft> = ui.data(|d| d.get_temp(draft_id));
        if !enabled {
            draft = None;
        }
        let mut text = draft
            .as_ref()
            .map_or_else(|| self.current.to_owned(), |d| d.text.clone());
        let hint = self.hint.clone().unwrap_or_default();
        let edit = if self.is_wrapped {
            let edit = TextEdit::multiline(&mut text).desired_rows(1);
            edit.return_key(None)
        } else {
            TextEdit::singleline(&mut text)
        };
        let edit = edit
            .id(id)
            .hint_text(hint)
            .char_limit(self.char_limit)
            .background_color(self.fill.unwrap_or_else(|| input_fill(&t, theme_of(ui))))
            .margin(Margin::symmetric(t.space.m as i8, t.space.xs as i8))
            .vertical_align(Align::Center);
        let w = self.width.unwrap_or_else(|| ui.available_width());
        let size = vec2(w, self.height.unwrap_or_else(|| field_height(ui, &t)));
        let response = ui
            .add_enabled_ui(enabled, |ui| {
                let field = if self.is_wrapped {
                    let field = ui.add(edit.desired_width(w).min_size(size));
                    if field.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        field.surrender_focus();
                    }
                    field
                } else {
                    ui.add_sized(size, edit)
                };
                super::focus_edge(ui, &field, self.focus_edge.unwrap_or(t.colors.focus));
                field
            })
            .inner;
        if let Some(name) = self.label.clone() {
            ui.ctx()
                .accesskit_node_builder(id, |node| node.set_label(name));
        }

        if response.changed() {
            draft = Some(Draft {
                text: text.clone(),
                focused: true,
            });
        }
        let escape = ui.input(|i| i.key_pressed(Key::Escape));
        // `lost_focus` holds for two frames, and a refused draft never had the focus: a draft is left when it
        // had the focus last frame and has it no more
        let left = draft
            .as_ref()
            .is_some_and(|d| d.focused && !response.has_focus());
        let mut out = TextFieldResponse {
            response,
            committed: None,
            taken_back: false,
            draft_id,
        };
        match draft {
            Some(_) if left && escape => out.taken_back = true,
            Some(d) if left => {
                let typed = if self.trim { d.text.trim() } else { &d.text };
                out.committed = (typed != self.current).then(|| typed.to_owned());
            }
            Some(mut d) => {
                d.focused = out.response.has_focus();
                ui.data_mut(|data| data.insert_temp(draft_id, d));
                return self.finish(out);
            }
            None => {}
        }
        ui.data_mut(|data| data.remove::<Draft>(draft_id));
        self.finish(out)
    }

    /// The hover text: why it is off, else the tooltip and how to set it.
    fn finish(self, mut out: TextFieldResponse) -> TextFieldResponse {
        if !self.has_tooltip {
            return out;
        }
        let r = out.response.clone();
        out.response = match (self.disabled_because, self.tooltip) {
            (Some(why), _) => r.on_disabled_hover_text(why.clone()).on_hover_text(why),
            (None, Some(tip)) => r.on_hover_text(format!("{}\n\n{HOW}", tip.text())),
            (None, None) => r.on_hover_text(HOW),
        };
        out
    }
}

/// The text fields of the gallery (THM-48): one with a value, one empty with a hint, one off.
pub(crate) fn gallery(ui: &mut Ui, names: &mut [String; 2]) {
    let [name, empty] = names;
    super::PropertyRow::new("Name")
        .tooltip("Text field: Enter or a click elsewhere sets it, Escape takes it back")
        .show(ui, |ui| {
            let r = TextField::new(name)
                .id_salt("gallery text name")
                .tooltip("The bench's name in the device list")
                .show(ui);
            if let Some(text) = r.committed {
                *name = text;
            }
        });
    super::PropertyRow::new("Note").show(ui, |ui| {
        let r = TextField::new(empty)
            .id_salt("gallery text note")
            .hint("a note for the next person")
            .trim()
            .show(ui);
        if let Some(text) = r.committed {
            *empty = text;
        }
    });
    super::PropertyRow::new("Serial").show(ui, |ui| {
        TextField::new("0A1B-22C4")
            .id_salt("gallery text serial")
            .disabled_because(Some("The serial is set at the factory"))
            .show(ui)
            .response
    });
}
