//! What another crate adds to the build badge (CHR-60): a tag after the version, a mark, a part beside the badge
//! and a head for the app menu. `ve_update::UpdateBadge` fills it with the updater's state; the bar knows no
//! updater.

use egui::Ui;

/// A closure drawing into the bar or a menu.
pub(crate) type Draw<'a> = Box<dyn FnMut(&mut Ui) + 'a>;

/// A part drawn beside the badge: its room in points and its closure.
pub(crate) struct Beside<'a> {
    pub width: f32,
    pub add: Draw<'a>,
}

/// What the build badge shows besides the build, given with [`super::TopBar::badge_extra`].
///
/// - The tag follows the version inside the badge ("0.28.1 · beta").
/// - The mark is a dot before the version, in the info colour, with its meaning in the badge's hover.
/// - The part beside the badge takes the room it is given, right of the badge; it folds with the badge into the
///   menu button's menu, under its label.
/// - The menu head comes first in the app menu the badge opens.
///
/// ```ignore
/// let extra = BadgeExtra::new("Updates")
///     .channel("beta")
///     .mark("New version 0.29.0 installed: Restart starts it.")
///     .beside(64.0, |ui| { ui.button("Restart"); })
///     .menu(|ui| { ui.button("Check for updates"); });
/// TopBar::new(&brand, &settings).badge_extra(extra).show(ui);
/// ```
pub struct BadgeExtra<'a> {
    pub(crate) label: &'a str,
    pub(crate) channel: Option<String>,
    pub(crate) mark: Option<String>,
    pub(crate) beside: Option<Beside<'a>>,
    pub(crate) menu: Option<Draw<'a>>,
}

impl<'a> BadgeExtra<'a> {
    /// Nothing added yet; `label` names the part beside the badge in the menu when the badge folds.
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            channel: None,
            mark: None,
            beside: None,
            menu: None,
        }
    }

    /// The update channel, in the badge's hover and on the card it opens.
    #[must_use]
    pub fn channel(mut self, channel: impl Into<String>) -> Self {
        self.channel = Some(channel.into());
        self
    }

    /// A dot before the version; `why` says what it means, first in the badge's hover.
    #[must_use]
    pub fn mark(mut self, why: impl Into<String>) -> Self {
        self.mark = Some(why.into());
        self
    }

    /// A part right of the badge, `width` points wide, drawn by `add` left to right and centred vertically.
    #[must_use]
    pub fn beside(mut self, width: f32, add: impl FnMut(&mut Ui) + 'a) -> Self {
        self.beside = Some(Beside {
            width,
            add: Box::new(add),
        });
        self
    }

    /// Entries drawn first in the app menu, above the app's name and build.
    #[must_use]
    pub fn menu(mut self, add: impl FnMut(&mut Ui) + 'a) -> Self {
        self.menu = Some(Box::new(add));
        self
    }

    /// The room the part beside the badge takes, its gap included; 0 without one.
    pub(crate) fn beside_width(&self, gap: f32) -> f32 {
        self.beside.as_ref().map_or(0.0, |b| b.width + gap)
    }
}
