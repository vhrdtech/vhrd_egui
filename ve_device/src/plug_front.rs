//! A USB-C plug looked at from its front.

use egui::accesskit::Role;
use egui::{Align2, Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::BandTone;
use crate::base::{Base, Said, shared_builders};
use crate::look::{Font, Look};

/// Contacts in a row.
const COLUMNS: usize = 12;
/// The picture's size, points.
const SIZE: egui::Vec2 = vec2(348.0, 90.0);
/// The shell without the names over and under it.
const SHELL: (f32, f32) = (14.0, 76.0);
/// From one contact to the next.
const PITCH: f32 = 26.6;
/// One contact.
const CONTACT: egui::Vec2 = vec2(17.0, 14.0);

/// How the board connects a contact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wiring {
    Wired,
    /// Pale: the board does not connect it.
    Unwired,
    /// Grey: it carries no signal.
    Ground,
}

/// One contact of a [`PlugFront`].
#[derive(Clone, Copy, Debug)]
pub struct PlugContact<'a> {
    /// Its short name: `CC`, `D+`, `SBU1`.
    pub name: &'a str,
    /// What it does here, for the tooltip.
    pub about: &'a str,
    /// What it carries now.
    pub tone: BandTone,
    wiring: Wiring,
}

impl<'a> PlugContact<'a> {
    /// A connected contact that carries nothing.
    #[must_use]
    pub fn new(name: &'a str, about: &'a str) -> Self {
        Self {
            name,
            about,
            tone: BandTone::Off,
            wiring: Wiring::Wired,
        }
    }

    /// A contact that this board does not connect.
    #[must_use]
    pub fn unwired(name: &'a str, about: &'a str) -> Self {
        Self {
            wiring: Wiring::Unwired,
            ..Self::new(name, about)
        }
    }

    /// A ground contact: grey, whatever happens.
    #[must_use]
    pub fn ground(name: &'a str, about: &'a str) -> Self {
        Self {
            wiring: Wiring::Ground,
            ..Self::new(name, about)
        }
    }

    /// What it carries now.
    #[must_use]
    pub fn carries(mut self, tone: BandTone) -> Self {
        self.tone = tone;
        self
    }
}

/// The contacts of a USB-C plug where they sit, seen from its front, each in the colour of what it carries.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, a: [ve_device::PlugContact; 12], b: [ve_device::PlugContact; 12], turned: bool) {
/// use ve_device::PlugFront;
/// PlugFront::new("Plug", "Its contacts from the front.", a, b).turned(turned).show(ui);
/// # }
/// ```
#[must_use = "draw it with `show`"]
pub struct PlugFront<'a> {
    base: Base<'a>,
    a: [PlugContact<'a>; COLUMNS],
    b: [PlugContact<'a>; COLUMNS],
    is_turned: bool,
}

impl<'a> PlugFront<'a> {
    /// The plug `name` with its contacts A1 to A12 and B1 to B12; `about` says what it is.
    pub fn new(
        name: &'a str,
        about: &'a str,
        a: [PlugContact<'a>; COLUMNS],
        b: [PlugContact<'a>; COLUMNS],
    ) -> Self {
        Self {
            base: Base::new(name, about),
            a,
            b,
            is_turned: false,
        }
    }

    shared_builders!();

    /// Whether it is plugged in the other way round: row B is on top then.
    pub fn turned(mut self, turned: bool) -> Self {
        self.is_turned = turned;
        self
    }

    /// Draws it, 348 by 90 points. Every contact has a tooltip.
    pub fn show(self, ui: &mut Ui) -> Response {
        let (rect, response) = ui.allocate_exact_size(SIZE, Sense::hover());
        let word = self.base.state.word().unwrap_or_default().to_owned();
        self.base
            .name_only(ui, &response, &Said::new(Role::Image, word));
        let look = Look::of(ui);
        let is_dim = self.base.state.is_dim();
        if ui.is_rect_visible(rect) {
            shell(ui, &look, rect);
        }
        // The top row runs from 1 to 12, the one under it from 12 to 1: a plug is the same after half a turn.
        let (top, bottom) = if self.is_turned {
            (("B", self.b), ("A", self.a))
        } else {
            (("A", self.a), ("B", self.b))
        };
        for (is_top, (letter, contacts)) in [(true, top), (false, bottom)] {
            let y = rect.top() + if is_top { 28.0 } else { 62.0 };
            let ink = if is_dim { look.quiet() } else { look.ink() };
            let at = pos2(rect.left() + 11.0, y);
            look.text(ui, at, Align2::CENTER_CENTER, letter, (Font::Tick, ink));
            for (index, contact) in contacts.iter().enumerate() {
                let column = if is_top { index } else { COLUMNS - 1 - index };
                let x = rect.left() + 30.5 + column as f32 * PITCH;
                let place = Rect::from_center_size(pos2(x, y), CONTACT);
                self.contact(ui, &look, (place, is_top), contact);
                let row = Rect::from_x_y_ranges(
                    x - PITCH / 2.0..=x + PITCH / 2.0,
                    if is_top {
                        rect.top()..=rect.center().y
                    } else {
                        rect.center().y..=rect.bottom()
                    },
                );
                let number = format!("{letter}{}", index + 1);
                let area = ui.interact(row, response.id.with(&number), Sense::hover());
                let name = format!("{number}, {}", contact.name);
                let mut base = Base::new(&name, contact.about);
                base.state = self.base.state.clone();
                base.finish_in(ui, area, Said::new(Role::Image, ""));
            }
        }
        response
    }

    fn contact(&self, ui: &Ui, look: &Look, (place, is_top): (Rect, bool), of: &PlugContact) {
        if !ui.is_rect_visible(place) {
            return;
        }
        let c = &look.t.colors;
        let tone = of.tone.color(look).filter(|_| !self.base.state.is_dim());
        let (fill, edge, ink) = match (tone, of.wiring) {
            (Some(tone), _) => (tone, tone, look.t.legible(tone, c.surface)),
            (None, Wiring::Wired) => (look.well(), look.quiet(), look.quiet()),
            (None, Wiring::Ground) => (c.line_strong, look.quiet(), look.quiet()),
            (None, Wiring::Unwired) => (Color32::TRANSPARENT, c.line, look.dim()),
        };
        let edge = Stroke::new(1.0, edge);
        ui.painter()
            .rect(place, look.t.radius.s, fill, edge, StrokeKind::Inside);
        let down = if is_top { -21.0 } else { 21.0 };
        let at = place.center() + vec2(0.0, down);
        look.text(ui, at, Align2::CENTER_CENTER, of.name, (Font::Tick, ink));
    }
}

/// The metal around the contacts and the tongue between the two rows.
fn shell(ui: &Ui, look: &Look, rect: Rect) {
    let painter = ui.painter();
    let (top, bottom) = SHELL;
    let shell = Rect::from_x_y_ranges(rect.x_range(), rect.top() + top..=rect.top() + bottom);
    let c = &look.t.colors;
    let edge = Stroke::new(1.5, look.quiet());
    painter.rect(shell, 22.0, c.surface, edge, StrokeKind::Inside);
    let tongue = Rect::from_center_size(shell.center(), vec2(shell.width() - 28.0, 14.0));
    let edge = Stroke::new(1.0, c.line_strong);
    painter.rect(tongue, 5.0, c.bg, edge, StrokeKind::Inside);
}
