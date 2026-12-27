//! A circuit board as data, for [`BoardPicture`] to draw: its outline, parts, contacts and holes in millimetres.

use std::fmt;

use egui::{Pos2, Rect, pos2, vec2};
use svgtypes::{SimplePathSegment, SimplifyingPathParser};

mod picture;
mod triangles;

pub use picture::{BoardPicture, BoardShown, Copper};

/// Straight pieces a curve is drawn with.
const CURVE_PIECES: u8 = 8;

/// A board seen from above, in millimetres. The origin is anywhere; y points down, as in KiCad.
///
/// Build it once, not in every frame: reading the paths and filling the outline take time.
///
/// ```
/// use ve_device::{Board, BoardPart};
/// # fn main() -> Result<(), ve_device::PathError> {
/// let board = Board::new("M0 0H40V20H0Z")?
///     .hole([3.0, 3.0], 1.8)
///     .part(BoardPart::chip("U1", [15.0, 7.0, 6.0, 6.0]).contact("1", [14.4, 9.0, 0.6, 0.3]))
///     .part(BoardPart::plug("J1", [-7.0, 6.0, 9.0, 8.0]).lines("M-6 8H0M-6 12H0")?);
/// assert_eq!(board.bounds().width(), 47.0);
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug)]
pub struct Board {
    outline: Filled,
    /// What is cut out of the board, each a closed line.
    cutouts: Vec<Filled>,
    holes: Vec<(Pos2, f32)>,
    small: Vec<Rect>,
    parts: Vec<BoardPart>,
}

impl Board {
    /// A board with the outline of an SVG path.
    ///
    /// # Errors
    /// The path cannot be read, or it encloses nothing.
    pub fn new(outline: &str) -> Result<Self, PathError> {
        Ok(Self {
            outline: Filled::read(outline)?,
            cutouts: Vec::new(),
            holes: Vec::new(),
            small: Vec::new(),
            parts: Vec::new(),
        })
    }

    /// Cuts the inside of an SVG path out of the board.
    ///
    /// # Errors
    /// The path cannot be read, or it encloses nothing.
    pub fn cutout(mut self, path: &str) -> Result<Self, PathError> {
        self.cutouts.push(Filled::read(path)?);
        Ok(self)
    }

    /// Adds a drilled hole at `[x, y]`.
    #[must_use]
    pub fn hole(mut self, [x, y]: [f32; 2], diameter: f32) -> Self {
        self.holes.push((pos2(x, y), diameter));
        self
    }

    /// Adds small parts that nobody points at, each `[x, y, width, height]`: they are pale boxes.
    #[must_use]
    pub fn small_parts(mut self, places: impl IntoIterator<Item = [f32; 4]>) -> Self {
        self.small.extend(places.into_iter().map(rect));
        self
    }

    /// Adds a part.
    #[must_use]
    pub fn part(mut self, part: BoardPart) -> Self {
        self.parts.push(part);
        self
    }

    /// What the board covers with the parts that reach past its edge.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        let outline = self.outline.bounds();
        self.parts
            .iter()
            .fold(outline, |all, part| all.union(part.body))
    }

    /// Where the part `name` is.
    #[must_use]
    pub fn body(&self, name: &str) -> Option<Rect> {
        self.parts.iter().find(|p| p.name == name).map(|p| p.body)
    }
}

/// A closed shape and its inside.
#[derive(Clone, Debug)]
struct Filled {
    corners: Vec<Pos2>,
    /// The inside, as places in `corners`, three a triangle.
    inside: Vec<u32>,
}

impl Filled {
    /// The one closed shape of an SVG path.
    fn read(path: &str) -> Result<Self, PathError> {
        let mut lines = read_path(path)?;
        if lines.len() != 1 {
            return Err(PathError::NotOneShape(lines.len()));
        }
        let mut corners = lines.remove(0);
        if corners.first() == corners.last() {
            corners.pop();
        }
        let inside = triangles::fill(&corners).ok_or(PathError::NoInside)?;
        Ok(Self { corners, inside })
    }

    fn bounds(&self) -> Rect {
        Rect::from_points(&self.corners)
    }
}

/// What a part is made of, which sets how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Body {
    /// A flat body.
    Chip,
    /// A round metal shell.
    Shell,
    /// Only its contacts and a frame around them.
    Header,
}

/// The shape of a contact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ContactShape {
    Pad,
    /// A pin through the board; the first pin is square.
    Pin {
        first: bool,
    },
}

/// One contact of a part.
#[derive(Clone, Debug)]
struct Contact {
    name: String,
    place: Rect,
    shape: ContactShape,
}

/// A part of a [`Board`] with a name: a chip, a plug or a header.
#[derive(Clone, Debug)]
pub struct BoardPart {
    name: String,
    body: Rect,
    /// Its real outline; without one it is the box `body`.
    shape: Option<Filled>,
    kind: Body,
    lines: Vec<Vec<Pos2>>,
    contacts: Vec<Contact>,
}

impl BoardPart {
    fn new(name: &str, body: Rect, kind: Body) -> Self {
        Self {
            name: name.to_owned(),
            body,
            shape: None,
            kind,
            lines: Vec::new(),
            contacts: Vec::new(),
        }
    }

    /// A chip, a switch or another flat part whose body is `[x, y, width, height]`.
    #[must_use]
    pub fn chip(name: &str, body: [f32; 4]) -> Self {
        Self::new(name, rect(body), Body::Chip)
    }

    /// A plug or a receptacle with a metal shell.
    #[must_use]
    pub fn plug(name: &str, body: [f32; 4]) -> Self {
        Self::new(name, rect(body), Body::Shell)
    }

    /// A row of `count` header pins, the first at `[x, y]`, the others `pitch` apart to the right. Their contacts are
    /// named `1`, `2` and so on.
    #[must_use]
    pub fn header(name: &str, [x, y]: [f32; 2], pitch: f32, count: u8) -> Self {
        let first = Rect::from_center_size(pos2(x, y), vec2(pitch, pitch));
        let last = first.translate(vec2(f32::from(count.saturating_sub(1)) * pitch, 0.0));
        let mut part = Self::new(name, first.union(last), Body::Header);
        part.contacts = (0..count)
            .map(|k| Contact {
                name: (u16::from(k) + 1).to_string(),
                place: Rect::from_center_size(
                    pos2(x + f32::from(k) * pitch, y),
                    vec2(0.6 * pitch, 0.6 * pitch),
                ),
                shape: ContactShape::Pin { first: k == 0 },
            })
            .collect();
        part
    }

    /// Gives the part the outline of an SVG path in place of its box. The part then covers what the outline covers.
    ///
    /// # Errors
    /// The path cannot be read, or it encloses nothing.
    pub fn shape(mut self, outline: &str) -> Result<Self, PathError> {
        let shape = Filled::read(outline)?;
        self.body = shape.bounds();
        self.shape = Some(shape);
        Ok(self)
    }

    /// Adds the line work of the part, an SVG path: what one sees of it from above.
    ///
    /// # Errors
    /// The path cannot be read.
    pub fn lines(mut self, path: &str) -> Result<Self, PathError> {
        self.lines.extend(read_path(path)?);
        Ok(self)
    }

    /// Adds a flat contact at `[x, y, width, height]`. Several may have one name: they light up together.
    #[must_use]
    pub fn contact(mut self, name: &str, place: [f32; 4]) -> Self {
        self.contacts.push(Contact {
            name: name.to_owned(),
            place: rect(place),
            shape: ContactShape::Pad,
        });
        self
    }

    /// Adds a round pin through the board with its middle at `[x, y]`, for a header of any arrangement.
    #[must_use]
    pub fn pin(self, name: &str, middle: [f32; 2], diameter: f32) -> Self {
        self.through(name, middle, diameter, false)
    }

    /// As [`Self::pin`], but square: how a board marks the first pin.
    #[must_use]
    pub fn first_pin(self, name: &str, middle: [f32; 2], width: f32) -> Self {
        self.through(name, middle, width, true)
    }

    fn through(mut self, name: &str, [x, y]: [f32; 2], width: f32, first: bool) -> Self {
        self.contacts.push(Contact {
            name: name.to_owned(),
            place: Rect::from_center_size(pos2(x, y), vec2(width, width)),
            shape: ContactShape::Pin { first },
        });
        self
    }
}

/// Why a path of a [`Board`] was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PathError {
    /// It is not an SVG path, with the reason.
    Unreadable(String),
    /// An outline is one closed shape; this path has another number of them.
    NotOneShape(usize),
    /// The outline crosses itself or encloses nothing.
    NoInside,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(why) => write!(f, "the path cannot be read: {why}"),
            Self::NotOneShape(count) => write!(f, "an outline is one shape, the path has {count}"),
            Self::NoInside => f.write_str("the outline crosses itself or encloses nothing"),
        }
    }
}

impl std::error::Error for PathError {}

fn rect([x, y, w, h]: [f32; 4]) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// The lines of an SVG path, its curves in short straight pieces.
fn read_path(path: &str) -> Result<Vec<Vec<Pos2>>, PathError> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "millimetres on a board need no more than f32 has"
    )]
    let at = |x: f64, y: f64| pos2(x as f32, y as f32);
    let mut lines: Vec<Vec<Pos2>> = Vec::new();
    for segment in SimplifyingPathParser::from(path) {
        let segment = segment.map_err(|e| PathError::Unreadable(e.to_string()))?;
        if let SimplePathSegment::MoveTo { x, y } = segment {
            lines.push(vec![at(x, y)]);
            continue;
        }
        // the parser refuses a path that does not start with a move
        let Some(line) = lines.last_mut() else {
            continue;
        };
        let from = line.last().copied().unwrap_or_default();
        let mut curve = |point: &dyn Fn(f32) -> Pos2| {
            let step = |k| f32::from(k) / f32::from(CURVE_PIECES);
            line.extend((1..=CURVE_PIECES).map(|k| point(step(k))));
        };
        match segment {
            SimplePathSegment::MoveTo { .. } => {}
            SimplePathSegment::LineTo { x, y } => line.push(at(x, y)),
            SimplePathSegment::Quadratic { x1, y1, x, y } => {
                let (a, to) = (at(x1, y1), at(x, y));
                curve(&|t| from.lerp(a, t).lerp(a.lerp(to, t), t));
            }
            SimplePathSegment::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                let (a, b, to) = (at(x1, y1), at(x2, y2), at(x, y));
                curve(&|t| {
                    let middle = a.lerp(b, t);
                    let first = from.lerp(a, t).lerp(middle, t);
                    first.lerp(middle.lerp(b.lerp(to, t), t), t)
                });
            }
            SimplePathSegment::ClosePath => line.extend(line.first().copied()),
        }
    }
    lines.retain(|line| line.len() > 1);
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_with_arcs_stays_in_its_bounds() {
        let board = Board::new("M2 0H18A2 2 0 0 1 20 2V10H0V2A2 2 0 0 1 2 0Z").expect("a path");
        let bounds = board.bounds();
        assert!((bounds.width() - 20.0).abs() < 0.01, "{bounds:?}");
        assert!((bounds.height() - 10.0).abs() < 0.01, "{bounds:?}");
    }

    #[test]
    fn a_wrong_path_is_refused_with_the_reason() {
        let refused = |path| Board::new(path).map(|_| ()).unwrap_err();
        assert!(matches!(refused("M0 0H4Vx"), PathError::Unreadable(_)));
        assert_eq!(refused(""), PathError::NotOneShape(0));
        assert_eq!(refused("M0 0H4M0 4H4"), PathError::NotOneShape(2));
        assert_eq!(refused("M0 0H4H0Z"), PathError::NoInside);
    }

    #[test]
    fn the_bounds_reach_over_a_plug_past_the_edge() {
        let plug = BoardPart::plug("J1", [-7.0, 2.0, 9.0, 5.0]);
        let board = Board::new("M0 0H20V10H0Z").expect("a path").part(plug);
        assert_eq!(board.bounds().left(), -7.0);
        assert_eq!(board.body("J1").map(|b| b.width()), Some(9.0));
        assert_eq!(board.body("J2"), None);
    }

    #[test]
    fn a_part_covers_its_outline_and_not_its_box() {
        let part = BoardPart::plug("J1", [0.0, 0.0, 9.0, 9.0]).shape("M1 1H4V3H2V5H1Z");
        let part = part.expect("a path");
        assert_eq!(
            part.body,
            Rect::from_min_max(pos2(1.0, 1.0), pos2(4.0, 5.0))
        );
        let refused = BoardPart::chip("U1", [0.0, 0.0, 1.0, 1.0]).shape("M0 0H4H0Z");
        assert_eq!(refused.map(|_| ()), Err(PathError::NoInside));
    }

    #[test]
    fn a_cutout_encloses_something() {
        let board = Board::new("M0 0H20V10H0Z").expect("a path");
        let cut = board.clone().cutout("M5 5H8V8H5Z").expect("a path");
        assert_eq!(cut.cutouts.len(), 1);
        assert_eq!(
            board.cutout("M5 5H8H5Z").map(|_| ()),
            Err(PathError::NoInside)
        );
    }
}
