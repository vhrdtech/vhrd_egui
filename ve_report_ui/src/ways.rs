//! The three ways out, side by side: an issue on GitHub, the private send, a file.

use egui::Ui;
use ve_i18n::t;
use ve_report::Packed;
use ve_theme::ActionButton;
use ve_theme::props::hint;

use crate::draft::PictureWanted;

/// Narrower than this the three ways stand below each other, points.
pub(crate) const SIDE_BY_SIDE_WIDTH_MIN: f32 = 560.0;

/// Why a way out is off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Off {
    /// No server takes private reports of this app yet.
    NoInbox,
    /// The app runs in a browser, which cannot send there. The private way is always off with this one on the web.
    Browser,
    /// The app's own reason: what stops it and what would turn it on, starting in lower case.
    Because(String),
}

/// The ways out that the app offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ways {
    /// The public repository for issues, `OWNER/NAME` on GitHub.
    pub issue: Result<String, Off>,
    /// The private send. The app keeps the address and hands it to [`Draft::send`](crate::Draft::send).
    pub private: Result<(), Off>,
    /// The file.
    pub file: Result<(), Off>,
}

/// What the window asks its app to do. It does none of it by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Draw the picture anew and give it to [`Draft::picture_drawn`](crate::Draft::picture_drawn).
    Picture(PictureWanted),
    /// Save `report`, show it in its folder for the person to drop into the issue, then open `address` in the browser.
    Issue {
        /// The parts that are on.
        report: Packed,
        /// GitHub's page for a new issue, with the title, the words and the versions in it and nothing else.
        address: String,
    },
    /// Send it privately: [`Draft::send`](crate::Draft::send).
    Send(Packed),
    /// Ask where to and save it: [`Packed::save`](ve_report::Packed#method.save).
    Save(Packed),
}

/// The button that was pressed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pressed {
    Issue,
    Send,
    Save,
}

/// What stands in the way of the buttons besides their own [`Off`].
pub(crate) struct Stops {
    /// Of all three.
    pub(crate) all: Option<String>,
    /// Of the private send.
    pub(crate) private: Option<String>,
    pub(crate) is_sending: bool,
}

impl Off {
    fn why(&self) -> String {
        match self {
            Self::NoInbox => t!("off-no-inbox"),
            Self::Browser => t!("off-browser"),
            Self::Because(why) => why.clone(),
        }
    }
}

/// Draws the three buttons and gives the one that was pressed.
pub(crate) fn show(ui: &mut Ui, ways: &Ways, stops: &Stops) -> Option<Pressed> {
    let private = if cfg!(target_arch = "wasm32") {
        Some(Off::Browser)
    } else {
        ways.private.as_ref().err().cloned()
    };
    let send = if stops.is_sending {
        t!("send.running")
    } else {
        t!("send")
    };
    let all = || stops.all.clone();
    let ways = [
        Way {
            pressed: Pressed::Issue,
            label: t!("issue"),
            tooltip: t!("issue.tooltip"),
            note: t!("issue.note"),
            why: ways.issue.as_ref().err().map(Off::why).or_else(all),
        },
        Way {
            pressed: Pressed::Send,
            label: send,
            tooltip: t!("send.tooltip"),
            note: t!("send.note"),
            why: private
                .map(|off| off.why())
                .or_else(|| stops.private.clone())
                .or_else(all),
        },
        Way {
            pressed: Pressed::Save,
            label: t!("save"),
            tooltip: t!("save.tooltip"),
            note: t!("save.note"),
            why: ways.file.as_ref().err().map(Off::why).or_else(all),
        },
    ];
    let mut pressed = None;
    if ui.available_width() < SIDE_BY_SIDE_WIDTH_MIN {
        for way in ways {
            pressed = way.show(ui).or(pressed);
        }
    } else {
        ui.columns(ways.len(), |columns| {
            for (column, way) in columns.iter_mut().zip(ways) {
                // a column justifies its text, a vertical does not
                pressed = column.vertical(|ui| way.show(ui)).inner.or(pressed);
            }
        });
    }
    pressed
}

struct Way {
    pressed: Pressed,
    label: String,
    tooltip: String,
    /// What it means, under the button while it is on.
    note: String,
    why: Option<String>,
}

impl Way {
    fn show(self, ui: &mut Ui) -> Option<Pressed> {
        let below = match &self.why {
            Some(why) => t!("way-off", why = why.as_str()),
            None => self.note,
        };
        let button = ActionButton::new(self.label, self.tooltip).disabled_because(self.why);
        let is_clicked = ui.add(button).clicked();
        hint(ui, below);
        is_clicked.then_some(self.pressed)
    }
}
