//! Draws a [`Board`] and lights up what its contacts and copper carry.

use egui::accesskit::Role;
use egui::{
    Align2, Color32, Id, Mesh, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};

use super::{Board, BoardPart, Body, ContactShape};
use crate::base::{Base, Said, shared_builders};
use crate::look::{Font, Look};
use crate::{BandTone, State};

/// Points a millimetre where the caller sets none.
const SCALE: f32 = 6.0;
/// The room of the names over a header, points.
const NAMES: f32 = 16.0;
/// The corners of a part's body, points.
const CORNER: f32 = 1.0;
/// How strong the line work of a part is: it must not outshine what is live.
const LINE_WORK: f32 = 0.6;
/// How dark the rims of a metal shell are, and how much of its height each takes.
const RIM: (f32, f32) = (0.2, 0.22);

/// What a contact carries, from the names of its part and its own.
type Carries<'a> = dyn Fn(&str, &str) -> BandTone + 'a;

/// Copper from one part to another.
#[derive(Clone, Copy, Debug)]
pub struct Copper<'a> {
    /// Its corners in millimetres on the board, each `[x, y]`.
    pub path: &'a [[f32; 2]],
    /// What it carries.
    pub tone: BandTone,
    /// Its width on the screen, points: 1.4 for a signal, 4 for power.
    pub width: f32,
}

/// The words on a chip and the tone of its outline.
#[derive(Clone, Copy, Debug)]
struct Note<'a> {
    part: &'a str,
    tone: BandTone,
    word: &'a str,
    note: &'a str,
}

/// A board as it lies on the bench, with its contacts in the colour of what they carry.
///
/// It draws and does not take a click; the panel puts names and tooltips on it with [`BoardShown::part`] and
/// [`BoardShown::contact`], and a control over it at [`BoardShown::at`].
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, board: &ve_device::Board, vbus_on: bool) {
/// use ve_device::{BandTone, BoardPicture, Kind};
///
/// let shown = BoardPicture::new("Board", "The dongle from above.", board)
///     .contacts(|part, contact| match (part, contact) {
///         ("J1", "A4" | "A9") if vbus_on => BandTone::On,
///         ("J1", "A8") => BandTone::Kind(Kind::Sideband),
///         _ => BandTone::Off,
///     })
///     .chip("U1", BandTone::Kind(Kind::Sideband), "SWD", "holds")
///     .show(ui);
/// shown.part(ui, "U1", "Microcontroller", "Holds SBU1 and SBU2 for the SWD session.");
/// # }
/// ```
#[must_use = "draw it with `show`"]
pub struct BoardPicture<'a> {
    base: Base<'a>,
    board: &'a Board,
    scale: f32,
    contacts: Option<Box<Carries<'a>>>,
    copper: &'a [Copper<'a>],
    chips: Vec<Note<'a>>,
    pin_names: Option<(&'a str, &'a [&'a str])>,
}

impl<'a> BoardPicture<'a> {
    /// The picture `name` of `board`; `about` says what it is.
    pub fn new(name: &'a str, about: &'a str, board: &'a Board) -> Self {
        Self {
            base: Base::new(name, about),
            board,
            scale: SCALE,
            contacts: None,
            copper: &[],
            chips: Vec::new(),
            pin_names: None,
        }
    }

    shared_builders!();

    /// Points a millimetre; 6 by default.
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// What a contact carries now, from the names of its part and its own.
    pub fn contacts(mut self, carries: impl Fn(&str, &str) -> BandTone + 'a) -> Self {
        self.contacts = Some(Box::new(carries));
        self
    }

    /// The copper worth showing. It runs under the parts.
    pub fn copper(mut self, copper: &'a [Copper<'a>]) -> Self {
        self.copper = copper;
        self
    }

    /// Writes `word`, and under it the quiet `note`, on `part` and outlines it in the colour of `tone`.
    pub fn chip(mut self, part: &'a str, tone: BandTone, word: &'a str, note: &'a str) -> Self {
        self.chips.push(Note {
            part,
            tone,
            word,
            note,
        });
        self
    }

    /// Writes the names of the pins of the header `part` over the board.
    pub fn pin_names(mut self, part: &'a str, names: &'a [&'a str]) -> Self {
        self.pin_names = Some((part, names));
        self
    }

    /// Draws it.
    pub fn show(self, ui: &mut Ui) -> BoardShown<'a> {
        let bounds = self.board.bounds();
        let head = if self.pin_names.is_some() { NAMES } else { 0.0 };
        let size = bounds.size() * self.scale + vec2(2.0, 2.0 + head);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let origin = rect.min + vec2(1.0, 1.0 + head) - bounds.min.to_vec2() * self.scale;
        let pen = Pen {
            ui,
            look: Look::of(ui),
            origin,
            scale: self.scale,
            is_dim: self.base.state.is_dim(),
        };
        if ui.is_rect_visible(rect) {
            self.paint(&pen);
        }
        let word = self.base.state.word().unwrap_or_default().to_owned();
        self.base
            .name_only(ui, &response, &Said::new(Role::Image, word));
        BoardShown {
            response,
            board: self.board,
            origin,
            scale: self.scale,
            state: self.base.state,
        }
    }

    fn paint(&self, pen: &Pen) {
        pen.ground(self.board);
        for copper in self.copper {
            let points = copper.path.iter().map(|[x, y]| pen.at(pos2(*x, *y)));
            let stroke = Stroke::new(
                copper.width,
                pen.tone(copper.tone).unwrap_or(pen.look.dim()),
            );
            pen.ui.painter().add(Shape::line(points.collect(), stroke));
        }
        for part in &self.board.parts {
            let note = self.chips.iter().find(|n| n.part == part.name);
            pen.body(part, note.and_then(|n| pen.tone(n.tone)), note.is_some());
            for contact in &part.contacts {
                let carries = self
                    .contacts
                    .as_ref()
                    .and_then(|of| pen.tone(of(&part.name, &contact.name)));
                match contact.shape {
                    ContactShape::Pad => pen.pad(contact.place, carries),
                    ContactShape::Pin { first } => pen.pin(contact.place, first, carries),
                }
            }
            if let Some(note) = note {
                pen.words(part.body, note);
            }
        }
        let Some((part, names)) = self.pin_names else {
            return;
        };
        let part = self.board.parts.iter().find(|p| p.name == part);
        let contacts = part.map_or(&[][..], |p| &p.contacts);
        let top = pen.at(self.board.bounds().min).y - 3.0;
        for (contact, name) in contacts.iter().zip(names) {
            let at = pos2(pen.at(contact.place.center()).x, top);
            let ink = (Font::Tick, pen.look.quiet());
            pen.look.text(pen.ui, at, Align2::CENTER_BOTTOM, name, ink);
        }
    }
}

/// Paints in millimetres of the board.
struct Pen<'a> {
    ui: &'a Ui,
    look: Look,
    origin: Pos2,
    scale: f32,
    is_dim: bool,
}

impl Pen<'_> {
    fn at(&self, on_board: Pos2) -> Pos2 {
        self.origin + on_board.to_vec2() * self.scale
    }

    fn rect(&self, on_board: Rect) -> Rect {
        Rect::from_min_max(self.at(on_board.min), self.at(on_board.max))
    }

    /// The colour of `tone`, unless nothing is known to be live.
    fn tone(&self, tone: BandTone) -> Option<Color32> {
        tone.color(&self.look).filter(|_| !self.is_dim)
    }

    /// The board itself, its small parts and its holes.
    fn ground(&self, board: &Board) {
        let c = &self.look.t.colors;
        let painter = self.ui.painter();
        let outline: Vec<Pos2> = board.outline.iter().map(|p| self.at(*p)).collect();
        let mut inside = Mesh::default();
        for corner in &outline {
            inside.colored_vertex(*corner, self.look.well());
        }
        inside.indices.clone_from(&board.inside);
        painter.add(Shape::mesh(inside));
        painter.add(Shape::closed_line(outline, Stroke::new(1.4, c.line_strong)));
        for small in &board.small {
            painter.rect_filled(self.rect(*small), CORNER, c.line.gamma_multiply(0.6));
        }
        for (at, diameter) in &board.holes {
            let radius = diameter * self.scale / 2.0;
            let edge = Stroke::new(1.0, c.line_strong);
            painter.circle(self.at(*at), radius, c.surface, edge);
        }
    }

    fn body(&self, part: &BoardPart, tone: Option<Color32>, is_named: bool) {
        let c = &self.look.t.colors;
        let painter = self.ui.painter();
        let rect = self.rect(part.body);
        painter.rect_filled(rect, CORNER, c.surface_raised);
        if part.kind == Body::Shell {
            painter.add(rims(rect, self.look.ink()));
        }
        let line = Stroke::new(0.75, self.look.quiet().gamma_multiply(LINE_WORK));
        for points in &part.lines {
            let points = points.iter().map(|p| self.at(*p)).collect();
            painter.add(Shape::line(points, line));
        }
        let edge = match (tone, part.kind) {
            (Some(tone), _) => Stroke::new(1.5, tone),
            (None, Body::Shell) => Stroke::new(1.2, self.look.quiet()),
            (None, _) if is_named => Stroke::new(1.2, self.look.quiet()),
            (None, _) => Stroke::new(1.0, self.look.dim()),
        };
        painter.rect_stroke(rect, CORNER, edge, StrokeKind::Middle);
    }

    fn pad(&self, place: Rect, carries: Option<Color32>) {
        let fill = carries.unwrap_or(self.look.dim());
        self.ui.painter().rect_filled(self.rect(place), 0.0, fill);
    }

    /// A header pin: its ring in the colour of what it carries, and the pin in the middle.
    fn pin(&self, place: Rect, is_first: bool, carries: Option<Color32>) {
        let painter = self.ui.painter();
        let rect = self.rect(place);
        let fill = carries.unwrap_or(self.look.well());
        let edge = Stroke::new(1.2, carries.unwrap_or(self.look.quiet()));
        if is_first {
            painter.rect(rect, CORNER, fill, edge, StrokeKind::Middle);
        } else {
            painter.circle(rect.center(), rect.width() / 2.0, fill, edge);
        }
        let core = Rect::from_center_size(rect.center(), rect.size() * 0.42);
        let ink = if carries.is_some() {
            self.look.t.colors.surface
        } else {
            self.look.quiet()
        };
        painter.rect_filled(core, 0.0, ink);
    }

    /// The words on a chip, on a ground that hides its line work.
    fn words(&self, body: Rect, note: &Note) {
        let rect = self.rect(body).shrink(2.0);
        let raised = self.look.t.colors.surface_raised;
        self.ui.painter().rect_filled(rect, CORNER, raised);
        let ink = if self.tone(note.tone).is_some() {
            self.look.ink()
        } else {
            self.look.quiet()
        };
        let quiet = self.look.quiet();
        let half = if note.note.is_empty() { 0.0 } else { 6.0 };
        let lines = [(note.word, -half, ink), (note.note, half, quiet)];
        for (text, down, ink) in lines {
            let at = rect.center() + vec2(0.0, down);
            self.look
                .text(self.ui, at, Align2::CENTER_CENTER, text, (Font::Tick, ink));
        }
    }
}

/// The dark rims of a round metal shell, above and below.
fn rims(rect: Rect, ink: Color32) -> Shape {
    let (dark, share) = RIM;
    let mut mesh = Mesh::default();
    let mut rim = |edge: f32, inner: f32| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the mesh has at most eight corners"
        )]
        let first = mesh.vertices.len() as u32;
        for (y, share) in [(edge, dark), (inner, 0.0)] {
            for x in [rect.left(), rect.right()] {
                mesh.colored_vertex(pos2(x, y), ink.gamma_multiply(share));
            }
        }
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first + 1, first + 2, first + 3);
    };
    let reach = rect.height() * share;
    rim(rect.top(), rect.top() + reach);
    rim(rect.bottom(), rect.bottom() - reach);
    Shape::mesh(mesh)
}

/// A drawn [`BoardPicture`]: where things are, and names and tooltips for them.
#[must_use = "put names on its parts with `part` and `contact`"]
pub struct BoardShown<'a> {
    /// The whole picture.
    pub response: Response,
    board: &'a Board,
    origin: Pos2,
    scale: f32,
    state: State,
}

impl BoardShown<'_> {
    /// Where the millimetres `[x, y]` of the board are on the screen.
    #[must_use]
    pub fn at(&self, [x, y]: [f32; 2]) -> Pos2 {
        self.origin + Vec2::new(x, y) * self.scale
    }

    /// The part `part` on the screen, named `name` for the tooltip and a screen reader; `about` says what it does now.
    /// `None` if the board has no such part.
    pub fn part(&self, ui: &Ui, part: &str, name: &str, about: &str) -> Option<Response> {
        let body = self.board.body(part)?;
        Some(self.area(ui, body, (part, ""), (name, about)))
    }

    /// As [`Self::part`] for one contact.
    pub fn contact(
        &self,
        ui: &Ui,
        (part, contact): (&str, &str),
        name: &str,
        about: &str,
    ) -> Option<Response> {
        let found = self.board.parts.iter().find(|p| p.name == part)?;
        let place = found.contacts.iter().find(|c| c.name == contact)?.place;
        // up to the middle between two pins
        let place = place.expand2(vec2(0.3 * place.width(), 0.3 * place.height()));
        Some(self.area(ui, place, (part, contact), (name, about)))
    }

    fn area(
        &self,
        ui: &Ui,
        place: Rect,
        key: (&str, &str),
        (name, about): (&str, &str),
    ) -> Response {
        let rect = Rect::from_min_max(
            self.at([place.min.x, place.min.y]),
            self.at([place.max.x, place.max.y]),
        );
        let id: Id = self.response.id.with(key);
        let response = ui.interact(rect, id, Sense::hover());
        let mut base = Base::new(name, about);
        base.state = self.state.clone();
        base.finish_in(ui, response, Said::new(Role::Image, ""))
    }
}
