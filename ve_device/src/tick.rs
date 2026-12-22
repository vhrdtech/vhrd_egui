//! One line of several that an action takes with it.

use egui::accesskit::Role;
use egui::{Align2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use ve_i18n::t;

use crate::Kind;
use crate::asked::{Asked, asked_switch};
use crate::base::{Base, Said, shared_builders};
use crate::look::{CONTROL_HEIGHT, Font, Look};

/// The mark's side.
const MARK: f32 = 9.0;

/// A small mark and a name: whether an action takes this one too, such as a line that a power cycle cuts. Beside a
/// [`Dip`](crate::Dip) it stands before its line, one per line.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, cuts_data: &mut bool) {
/// use ve_device::{Kind, Tick};
/// let about = "The device leaves USB and comes back";
/// if let Some(cuts) = Tick::new("D+ D-", about, *cuts_data).kind(Kind::Data).show(ui).wanted {
///     *cuts_data = cuts;
/// }
/// # }
/// ```
pub struct Tick<'a> {
    base: Base<'a>,
    on: bool,
    kind: Option<Kind>,
    width: f32,
}

impl<'a> Tick<'a> {
    /// The mark `name`, set or not; `about` says what it adds.
    pub fn new(name: &'a str, about: &'a str, on: bool) -> Self {
        Self {
            base: Base::new(name, about),
            on,
            kind: None,
            width: 58.0,
        }
    }

    shared_builders!();

    /// In the colour of `kind`, as the line it stands for; green without it.
    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// The width; 58 points by default, the room before a [`Dip`](crate::Dip) of 314 points.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Draws it; the answer's `wanted` is what it should become.
    pub fn show(self, ui: &mut Ui) -> Asked<bool> {
        let look = Look::of(ui);
        let sense = self.base.sense(ui, Sense::click());
        let (rect, response) = ui.allocate_exact_size(vec2(self.width, CONTROL_HEIGHT), sense);
        if ui.is_rect_visible(rect) {
            let is_dim = self.base.state.is_dim();
            let ink = match self.kind {
                _ if is_dim => look.dim(),
                Some(kind) => kind.color(&look.t),
                None => look.t.colors.good,
            };
            let y = rect.center().y;
            let mark = Rect::from_center_size(pos2(rect.left() + MARK / 2.0, y), Vec2::splat(MARK));
            if self.on {
                ui.painter().rect_filled(mark, 2.0, ink);
            } else {
                let line = Stroke::new(look.t.stroke.thin, look.quiet());
                ui.painter()
                    .rect_stroke(mark, 2.0, line, StrokeKind::Inside);
            }
            let ink = if self.on && !is_dim {
                look.ink()
            } else {
                look.quiet()
            };
            let text = Rect::from_min_max(pos2(mark.right() + 6.0, rect.top()), rect.max);
            look.text_within(
                ui,
                text,
                Align2::LEFT_CENTER,
                self.base.name,
                (Font::Word, ink),
            );
        }
        let wanted = asked_switch(ui, &response, Some(self.on));
        let word = if self.on {
            t!("tick-on")
        } else {
            t!("tick-off")
        };
        let said = Said::new(Role::CheckBox, word)
            .does(t!("tick-does"))
            .toggled(Some(self.on));
        let response = self.base.finish(ui, response, said);
        Asked {
            wanted,
            held: None,
            response,
        }
    }
}
