//! What a value is: one colour, one sign and one name for it, wherever it shows.

use egui::Color32;
use ve_i18n::t;
use ve_theme::Tokens;
use ve_theme::contrast::ensure_contrast;
use ve_theme::segments::Picture;

use crate::sign;

/// The least contrast of a mark (a lane, a pin, a wire) on a panel: WCAG 2's for graphics.
pub(crate) const MARK_CONTRAST: f32 = 3.0;

/// The kind of a value. Its number, lane, pin and wire share one colour and one sign, so it is known at a glance on
/// every panel and on a timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Voltage,
    Current,
    /// Voltage times current.
    Power,
    /// USB data.
    Data,
    /// The side channel of a plug (SBU).
    Sideband,
    /// USB Power Delivery: CC and the contract.
    Contract,
    /// The pins of a header.
    Header,
    /// The level of the signals (VIO).
    Level,
}

impl Kind {
    /// Every kind, in the order a legend lists them.
    pub const ALL: [Self; 8] = [
        Self::Voltage,
        Self::Current,
        Self::Power,
        Self::Data,
        Self::Sideband,
        Self::Contract,
        Self::Header,
        Self::Level,
    ];

    /// Its colour in the theme of `tokens`, for a mark: the token, moved toward the text only where it would not stand
    /// off a panel.
    pub fn color(self, tokens: &Tokens) -> Color32 {
        let c = &tokens.colors;
        ensure_contrast(self.token(tokens), c.surface, c.text, MARK_CONTRAST)
    }

    /// Its colour for a word on a panel, as legible as other text.
    pub fn ink(self, tokens: &Tokens) -> Color32 {
        tokens.legible(self.token(tokens), tokens.colors.surface)
    }

    fn token(self, tokens: &Tokens) -> Color32 {
        let k = &tokens.colors.kinds;
        match self {
            Self::Voltage => k.voltage,
            Self::Current => k.current,
            Self::Power => k.power,
            Self::Data => k.data,
            Self::Sideband => k.sideband,
            Self::Contract => k.contract,
            Self::Header => k.header,
            Self::Level => k.level,
        }
    }

    /// Its sign.
    pub fn sign(self) -> Picture {
        match self {
            Self::Voltage | Self::Level => sign::POWER,
            Self::Current => sign::METER,
            Self::Power => sign::WATT,
            Self::Data => sign::DATA,
            Self::Sideband => sign::CHIP,
            Self::Contract => sign::CONTRACT,
            Self::Header => sign::PINS,
        }
    }

    /// Its name in the language in use.
    pub fn name(self) -> String {
        match self {
            Self::Voltage => t!("kind-voltage"),
            Self::Current => t!("kind-current"),
            Self::Power => t!("kind-power"),
            Self::Data => t!("kind-data"),
            Self::Sideband => t!("kind-sideband"),
            Self::Contract => t!("kind-contract"),
            Self::Header => t!("kind-header"),
            Self::Level => t!("kind-level"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ve_theme::contrast::{AA_TEXT, contrast};

    /// Every kind stands off every ground a panel gives it, in both themes; its word reads as text.
    #[test]
    fn every_kind_stands_off_the_panel() {
        for (theme, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            let c = &t.colors;
            for kind in Kind::ALL {
                for ground in [c.bg, c.surface, c.surface_raised] {
                    let r = contrast(kind.color(&t), ground);
                    assert!(r >= MARK_CONTRAST, "{theme}: {kind:?} is {r:.2}");
                }
                let r = contrast(kind.ink(&t), c.surface);
                assert!(r >= AA_TEXT, "{theme}: the word of {kind:?} is {r:.2}");
            }
        }
    }
}
