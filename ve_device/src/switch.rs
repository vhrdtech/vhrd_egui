//! A switch whose state is the device's, not the panel's.

use egui::{Response, Ui};
use ve_i18n::t;
use ve_theme::loading::Spinner;
use ve_theme::props::Switch;
use ve_theme::{ActionButton, Tone, UiExt as _};

use crate::toned;

/// What is known about something the device switches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HardwareState {
    /// The device reported it on or off.
    Known(bool),
    /// The device does not say, with the reason.
    Unknown {
        /// Why it is not known, on hover.
        why: String,
    },
    /// A request is under way.
    Waiting {
        /// What the device last reported, if anything.
        now: Option<bool>,
        /// What was asked for.
        wanted: bool,
    },
    /// The device refused the last request.
    Refused {
        /// What the device last reported, if anything.
        now: Option<bool>,
        /// Why it refused, shown under the switch.
        why: String,
    },
}

/// What a [`HardwareSwitch`] gives back.
#[must_use = "read `wanted`: the switch only asks, it changes nothing itself"]
pub struct HardwareSwitchResponse {
    /// What the person asked for this frame: send it to the device, then pass [`HardwareState::Waiting`].
    pub wanted: Option<bool>,
    /// The whole control.
    pub response: Response,
}

/// A switch that acts on hardware. It shows what the device reported and only asks: it moves when the device
/// answers, not on the click. While a request waits it is off and says so; a refusal stays in words below it. An
/// unknown state offers both On and Off, since there is no position to flip.
pub struct HardwareSwitch<'a> {
    name: &'a str,
    about: &'a str,
    state: &'a HardwareState,
    disabled_because: Option<String>,
}

impl<'a> HardwareSwitch<'a> {
    /// The switch of `name` in `state`; `about` says what it does to the device.
    pub fn new(name: &'a str, about: &'a str, state: &'a HardwareState) -> Self {
        Self {
            name,
            about,
            state,
            disabled_because: None,
        }
    }

    /// Off while there is a reason, shown on hover.
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.disabled_because = why.map(Into::into);
        self
    }

    /// Draws the switch and, when refused, the device's reason under it.
    pub fn show(self, ui: &mut Ui) -> HardwareSwitchResponse {
        let (now, waits_for) = match self.state {
            HardwareState::Known(on) => (Some(*on), None),
            HardwareState::Unknown { .. } => (None, None),
            HardwareState::Waiting { now, wanted } => (*now, Some(*wanted)),
            HardwareState::Refused { now, .. } => (*now, None),
        };
        let off = self
            .disabled_because
            .clone()
            .or_else(|| waits_for.map(|_| t!("switch-waiting")));
        let out = ui.vertical(|ui| {
            let wanted = ui
                .horizontal(|ui| {
                    let wanted = match now {
                        Some(on) => self.position(ui, on, off),
                        None => self.both(ui, off.as_deref()),
                    };
                    if let Some(on) = waits_for {
                        let doing = if on {
                            t!("switch-waiting-on")
                        } else {
                            t!("switch-waiting-off")
                        };
                        ui.add(Spinner::small().waiting_for(doing.clone()));
                        ui.muted_label(doing);
                    }
                    wanted
                })
                .inner;
            if let HardwareState::Refused { why, .. } = self.state {
                toned(ui, Tone::Crit, t!("switch-refused", why = why.as_str()));
            }
            wanted
        });
        HardwareSwitchResponse {
            wanted: out.inner,
            response: out.response,
        }
    }

    /// The switch at the reported position; what a click asks for.
    fn position(&self, ui: &mut Ui, on: bool, off: Option<String>) -> Option<bool> {
        // The switch flips a copy: the reported state is the caller's to change, once the device answered.
        let mut asked = on;
        let switch = Switch::new(&mut asked, self.name)
            .tooltip(self.about)
            .disabled_because(off);
        ui.add(switch).changed().then_some(asked)
    }

    /// The name, "unknown" and a button per position; what a click asks for.
    fn both(&self, ui: &mut Ui, off: Option<&str>) -> Option<bool> {
        ui.label(self.name).on_hover_text(self.about);
        if let HardwareState::Unknown { why } = self.state {
            ui.muted_label(t!("switch-unknown")).on_hover_text(why);
        }
        let on = ActionButton::new(t!("switch-on"), t!("switch-on.tooltip", name = self.name));
        let on = ui.add(on.disabled_because(off)).clicked();
        let out = ActionButton::new(t!("switch-off"), t!("switch-off.tooltip", name = self.name));
        let out = ui.add(out.disabled_because(off)).clicked();
        if on { Some(true) } else { out.then_some(false) }
    }
}
