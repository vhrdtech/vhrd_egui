//! The state a part is in: one set for every part, so a state looks the same on each of them.

use ve_i18n::t;

/// What a part of a panel can do now, and what is wrong with it.
///
/// The value itself (on, 5.077 V, the second choice) is the part's own; the state says how far it can be believed and
/// whether a click would do something. Every part takes one with `.state(..)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    /// It can be used now.
    #[default]
    Ready,
    /// Work is under way: blue, with how far it is. No second request until it ends.
    Busy {
        /// What happens, in a word or two, shown on the part: `off 155 ms`.
        word: String,
        /// The share done, 0 to 1; `None` while that is not known.
        share: Option<f32>,
    },
    /// The device has not said yet: a dash in the value's place, with why in the tooltip.
    Unread(String),
    /// It cannot be used now: hatched, with the reason in the tooltip.
    NotNow(String),
    /// The device is away: grey, with the last value and since when in the tooltip.
    Gone(String),
    /// It works, but needs a look: amber, with a word or a sign.
    Warning {
        /// The word on the part: `near`.
        word: String,
        /// What is the matter, in the tooltip.
        why: String,
    },
    /// It does not work: the red of trouble, with a word or a sign.
    Trouble {
        /// The word on the part: `tripped`.
        word: String,
        /// What went wrong and what helps, in the tooltip.
        why: String,
    },
}

impl State {
    /// Work under way; `word` says what happens. Add how far it is with [`Self::at`].
    pub fn busy(word: impl Into<String>) -> Self {
        Self::Busy {
            word: word.into(),
            share: None,
        }
    }

    /// The share done of a [`Self::Busy`], 0 to 1; any other state stays as it is.
    pub fn at(self, done: f32) -> Self {
        match self {
            Self::Busy { word, .. } => Self::Busy {
                word,
                share: Some(done.clamp(0.0, 1.0)),
            },
            other => other,
        }
    }

    /// A switch was asked to go `on` or off and the device has not answered.
    pub fn switching(on: bool) -> Self {
        Self::busy(if on {
            t!("switching-on")
        } else {
            t!("switching-off")
        })
    }

    /// Not read from the device yet; `why` says what it waits for.
    pub fn unread(why: impl Into<String>) -> Self {
        Self::Unread(why.into())
    }

    /// Not possible now; `why` says the reason and what lifts it.
    pub fn not_now(why: impl Into<String>) -> Self {
        Self::NotNow(why.into())
    }

    /// The device is away; `why` says since when and what brings it back.
    pub fn gone(why: impl Into<String>) -> Self {
        Self::Gone(why.into())
    }

    /// Works, but needs a look: `word` on the part, `why` in the tooltip.
    pub fn warning(word: impl Into<String>, why: impl Into<String>) -> Self {
        Self::Warning {
            word: word.into(),
            why: why.into(),
        }
    }

    /// Does not work: `word` on the part, `why` in the tooltip.
    pub fn trouble(word: impl Into<String>, why: impl Into<String>) -> Self {
        Self::Trouble {
            word: word.into(),
            why: why.into(),
        }
    }

    /// The device refused the last request, for the reason `why`.
    pub fn refused(why: impl Into<String>) -> Self {
        Self::trouble(t!("refused"), why)
    }

    /// Whether the part takes a click, a drag or typing in this state.
    pub fn takes_input(&self) -> bool {
        matches!(
            self,
            Self::Ready | Self::Warning { .. } | Self::Trouble { .. }
        )
    }

    /// Drawn without colour: nothing live stands behind the part.
    pub(crate) fn is_dim(&self) -> bool {
        matches!(self, Self::Unread(_) | Self::NotNow(_) | Self::Gone(_))
    }

    /// The word the state puts on the part, where it has one.
    pub(crate) fn word(&self) -> Option<&str> {
        match self {
            Self::Busy { word, .. } | Self::Warning { word, .. } | Self::Trouble { word, .. } => {
                Some(word)
            }
            _ => None,
        }
    }

    /// Why it is so, for the tooltip.
    pub(crate) fn why(&self) -> Option<&str> {
        match self {
            Self::Unread(why)
            | Self::NotNow(why)
            | Self::Gone(why)
            | Self::Warning { why, .. }
            | Self::Trouble { why, .. } => Some(why),
            Self::Ready | Self::Busy { .. } => None,
        }
    }
}
