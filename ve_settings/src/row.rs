//! The control of one row: a switch for a yes or no, buttons for one of a few texts, a text field for the rest, a
//! label where nothing can be typed.

use crate::choices::{self, Choice};
use egui::Ui;
use vc_settings::{Entry, Shown};
use ve_theme::props::{Switch, TextField, TextFieldResponse};

/// The width of a value's text field, in points: a number, a short name or an address.
const FIELD_WIDTH: f32 = 160.0;

/// What the person did to a row this frame.
pub(crate) enum Changed {
    Nothing,
    Switched(bool),
    /// One of the setting's texts.
    Picked(String),
    /// The text field, whose `committed` holds a text entered this frame.
    Typed(TextFieldResponse),
}

/// The control of `entry`, which is one of `choices` unless there are none, its hover naming `origin`; off with `why` on
/// hover while `why` is `Some`.
pub(crate) fn control(
    ui: &mut Ui,
    (entry, choices): (&Entry, &[Choice]),
    origin: &str,
    why: Option<&str>,
) -> Changed {
    let from = format!("From the {origin}");
    let value = match &entry.value {
        Shown::Value(value) => value,
        Shown::Unset => return label(ui, "not set", &from),
        Shown::Secret => return label(ui, "set, not shown", &from),
        Shown::Held(held) => return label(ui, &format!("held, none of it is used: {held}"), &from),
    };
    if let Some(mut on) = value.as_bool() {
        // the row names the setting; the switch carries no label of its own
        let switch = Switch::new(&mut on, "").tooltip(from).disabled_because(why);
        return if ui.add(switch).changed() {
            Changed::Switched(on)
        } else {
            Changed::Nothing
        };
    }
    if let Some(now) = value
        .as_str()
        .filter(|now| choices.iter().any(|choice| choice.text == *now))
    {
        let picked = choices::buttons(ui, (&entry.key, now), choices, why);
        return picked.map_or(Changed::Nothing, Changed::Picked);
    }
    let shown = value
        .as_str()
        .map_or_else(|| value.to_string(), ToOwned::to_owned);
    let field = TextField::new(&shown)
        .id_salt(("ve_settings", &entry.key))
        .width(FIELD_WIDTH)
        .tooltip(from)
        .disabled_because(why)
        .show(ui);
    Changed::Typed(field)
}

fn label(ui: &mut Ui, text: &str, from: &str) -> Changed {
    ui.label(text).on_hover_text(from);
    Changed::Nothing
}
