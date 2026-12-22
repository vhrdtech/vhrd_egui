//! A setting of the device, with who set it.

use egui::Ui;
use ve_i18n::t;
use ve_theme::{ActionButton, Tone, UiExt as _, props};

use crate::{row, toned};

/// Where a setting's value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetBy<'a> {
    /// Nobody set it.
    Default,
    /// Somebody or something set it.
    Other {
        /// Who: a person, a project, the device itself.
        who: &'a str,
        /// The default as text (`10 ms`), named by the reset button.
        default: &'a str,
    },
}

/// What a [`SettingRow`] gives back.
#[must_use = "read `reset`: the row only reports it"]
pub struct SettingRowResponse<R> {
    /// What the control returned.
    pub inner: R,
    /// The person asked for the default this frame.
    pub reset: bool,
}

/// A row of a device's settings form: the name, the control, who set the value, and a reset while it is not the
/// default. Below it the problem with the value and why it cannot be changed.
///
/// For an app's own settings use `ve_settings`, whose rows come from the settings' schema.
pub struct SettingRow<'a> {
    name: &'a str,
    about: &'a str,
    set_by: SetBy<'a>,
    problem: Option<&'a str>,
    disabled_because: Option<&'a str>,
}

impl<'a> SettingRow<'a> {
    /// The row of the setting `name`; `about` says what it changes, on hover.
    pub fn new(name: &'a str, about: &'a str, set_by: SetBy<'a>) -> Self {
        Self {
            name,
            about,
            set_by,
            problem: None,
            disabled_because: None,
        }
    }

    /// What is wrong with the value, in red under the row.
    pub fn problem(mut self, problem: Option<&'a str>) -> Self {
        self.problem = problem;
        self
    }

    /// Turns the control and the reset off while there is a reason, written under the row.
    pub fn disabled_because(mut self, why: Option<&'a str>) -> Self {
        self.disabled_because = why;
        self
    }

    /// Draws the row; `control` draws the setting's control.
    pub fn show<R>(self, ui: &mut Ui, control: impl FnOnce(&mut Ui) -> R) -> SettingRowResponse<R> {
        row(ui, self.name, self.about, |ui| {
            ui.vertical(|ui| {
                let out = ui.horizontal_wrapped(|ui| {
                    let enabled = self.disabled_because.is_none();
                    let inner = ui.add_enabled_ui(enabled, control).inner;
                    SettingRowResponse {
                        inner,
                        reset: self.origin(ui),
                    }
                });
                if let Some(problem) = self.problem {
                    toned(ui, Tone::Crit, problem);
                }
                if let Some(why) = self.disabled_because {
                    props::hint(ui, why);
                }
                out.inner
            })
            .inner
        })
    }

    /// Who set the value and the reset; whether the reset was clicked.
    fn origin(&self, ui: &mut Ui) -> bool {
        match self.set_by {
            SetBy::Default => {
                ui.muted_label(t!("set-by-default"))
                    .on_hover_text(t!("set-by-default.tooltip"));
                false
            }
            SetBy::Other { who, default } => {
                ui.muted_label(t!("set-by", who = who)).on_hover_text(t!(
                    "set-by.tooltip",
                    who = who,
                    default = default
                ));
                let reset = ActionButton::new(t!("reset"), t!("reset.tooltip", default = default));
                ui.add(reset.disabled_because(self.disabled_because))
                    .clicked()
            }
        }
    }
}
