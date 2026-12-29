//! An ordered list of strings to edit in a settings row: Up, Remove with Undo, Add with a checked field.

use egui::{Button, Id, Response, TextEdit, Ui};

use crate::Tone;
use crate::props::{hint, notice};

/// Checks a new item: `Err` says why it is refused.
type Check<'a> = Box<dyn Fn(&str) -> Result<(), String> + 'a>;

/// An ordered list of strings: each item with Up and Remove, Undo of the last removal, and a field that adds one
/// at the end. What `validate` refuses is said under the field while it is typed, and Add says why it is off.
///
/// ```ignore
/// ListEditor::new("tv.addresses", &mut addresses)
///     .validate(|s| if s.contains(':') { Ok(()) } else { Err(format!("{s:?} is not HOST:PORT")) })
///     .hint("HOST:PORT")
///     .show(ui);
/// ```
pub struct ListEditor<'a> {
    id: Id,
    items: &'a mut Vec<String>,
    validate: Option<Check<'a>>,
    hint: String,
    item_tooltip: String,
    empty: String,
}

/// What the editor keeps between frames: the field's text and the last removal.
#[derive(Clone, Default)]
struct Draft {
    text: String,
    removed: Option<(usize, String)>,
}

impl<'a> ListEditor<'a> {
    /// An editor of `items`, keyed by `id_salt` (its field and its Undo).
    pub fn new(
        id_salt: impl std::hash::Hash + std::fmt::Debug,
        items: &'a mut Vec<String>,
    ) -> Self {
        Self {
            id: Id::unique(("ve_theme::ListEditor", id_salt)),
            items,
            validate: None,
            hint: String::new(),
            item_tooltip: String::new(),
            empty: "The list is empty".to_owned(),
        }
    }

    /// Checks a new item before Add takes it: `Err` says why not, under the field.
    pub fn validate(mut self, check: impl Fn(&str) -> Result<(), String> + 'a) -> Self {
        self.validate = Some(Box::new(check));
        self
    }

    /// The field's hint while it is empty: the form an item takes.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// What an item is, on hover of each.
    pub fn item_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.item_tooltip = tooltip.into();
        self
    }

    /// The line in place of the items when there are none: what to add.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }

    /// Draws the list and the field; `true` when the list changed this frame.
    pub fn show(self, ui: &mut Ui) -> bool {
        let Self {
            id,
            items,
            validate,
            hint: field_hint,
            item_tooltip,
            empty,
        } = self;
        let mut draft: Draft = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        let mut changed = false;
        let enabled = ui.is_enabled();
        let mut raise = None;
        let mut remove = None;
        for (i, item) in items.iter().enumerate() {
            ui.horizontal(|ui| {
                let first = (i == 0).then_some("it is first already");
                if button(ui, first, "Up", "Move this item one place earlier").clicked() {
                    raise = Some(i);
                }
                // spirit-level: allow(ui-destructive-unconfirmed) Undo below puts it back
                if button(ui, None, "Remove", "Remove this item; Undo puts it back").clicked() {
                    remove = Some(i);
                }
                let r = ve_basics::copyable_label(ui, item.as_str());
                if !item_tooltip.is_empty() {
                    r.on_hover_text(&item_tooltip);
                }
            });
        }
        if let Some(i) = raise {
            items.swap(i - 1, i);
            changed = true;
        }
        if let Some(i) = remove {
            draft.removed = Some((i, items.remove(i)));
            changed = true;
        }
        if items.is_empty() {
            hint(ui, &empty);
        }
        if let Some((at, item)) = draft.removed.clone() {
            let label = format!("Undo removing {item}");
            if button(ui, None, &label, "Put the removed item back where it was").clicked() {
                items.insert(at.min(items.len()), item);
                draft.removed = None;
                changed = true;
            }
        }
        let typed = draft.text.trim().to_owned();
        let problem = if typed.is_empty() {
            None
        } else if items.contains(&typed) {
            Some("the list has it already".to_owned())
        } else {
            validate.as_ref().and_then(|check| check(&typed).err())
        };
        let why_not = if typed.is_empty() {
            Some("type an item first".to_owned())
        } else {
            problem.clone()
        };
        let mut add = false;
        ui.horizontal(|ui| {
            add = button(
                ui,
                why_not.as_deref(),
                "Add",
                "Add the typed item at the end",
            )
            .clicked();
            let field = ui
                .add(
                    TextEdit::singleline(&mut draft.text)
                        .id(id.with("field"))
                        .hint_text(&field_hint)
                        .desired_width(ui.available_width()),
                )
                .accessible_name("A new item");
            crate::props::focus_edge(ui, &field, crate::Tokens::of_ui(ui).colors.focus);
            let field = if field_hint.is_empty() {
                field.on_hover_text("A new item")
            } else {
                field.on_hover_text(format!("A new item: {field_hint}"))
            };
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            add |= entered && why_not.is_none() && enabled;
        });
        if let Some(problem) = &problem {
            notice(ui, Tone::Warn, problem);
        }
        if add {
            items.push(typed);
            draft.text.clear();
            changed = true;
        }
        ui.data_mut(|d| d.insert_temp(id, draft));
        changed
    }
}

/// A button that is off with `why` said on hover.
fn button(ui: &mut Ui, why: Option<&str>, label: &str, tooltip: &str) -> Response {
    let r = ui.add_enabled(why.is_none(), Button::new(label));
    crate::Tip::new(label)
        .text(tooltip)
        .off_because(why)
        .show(r)
}
