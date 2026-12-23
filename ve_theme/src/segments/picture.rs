//! Small line pictures on a 16 by 16 grid, drawn with the painter: no icon font, no SVG raster, so a crate that
//! takes ve_theme without its icons draws them too.

use egui::epaint::CubicBezierShape;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};

/// The grid's side: every coordinate of a [`Picture`] is within `0.0..=GRID`.
const GRID: f32 = 16.0;
/// The stroke's width on the grid.
const STROKE: f32 = 1.3;
/// A dashed line's dash and gap on the grid.
const DASH: (f32, f32) = (2.2, 2.0);

/// A point on a picture's grid, x to the right and y down.
type At = (f32, f32);

/// One piece of a [`Picture`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    /// A line through the points.
    Line(&'static [At]),
    /// A dashed line through the points.
    Dashed(&'static [At]),
    /// A closed convex area in the ink.
    Fill(&'static [At]),
    /// A circle's line: its centre and radius.
    Ring(At, f32),
    /// An arc of a circle's line: its centre, its radius and where it starts and ends in turns, clockwise from the
    /// top.
    Arc(At, f32, (f32, f32)),
    /// A cubic curve: start, two control points, end.
    Curve([At; 4]),
    /// The right half of a disc in the ink: its centre and radius.
    HalfDisc(At, f32),
}

/// A line picture on a 16 by 16 grid, in the ink of the text beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture(pub &'static [Piece]);

impl Picture {
    /// Paint it in the square `rect` in `ink`.
    pub fn paint(&self, painter: &Painter, rect: Rect, ink: Color32) {
        let k = rect.width() / GRID;
        let at = |(x, y): At| rect.min + vec2(x, y) * k;
        let stroke = Stroke::new(STROKE * k.max(0.75), ink);
        let points = |p: &[At]| p.iter().map(|&p| at(p)).collect::<Vec<Pos2>>();
        for piece in self.0 {
            match *piece {
                Piece::Line(p) => {
                    painter.add(Shape::line(points(p), stroke));
                }
                Piece::Dashed(p) => {
                    painter.extend(Shape::dashed_line(
                        &points(p),
                        stroke,
                        DASH.0 * k,
                        DASH.1 * k,
                    ));
                }
                Piece::Fill(p) => {
                    painter.add(Shape::convex_polygon(points(p), ink, Stroke::NONE));
                }
                Piece::Ring(c, r) => {
                    painter.circle_stroke(at(c), r * k, stroke);
                }
                Piece::Arc(c, r, turns) => {
                    painter.add(Shape::line(arc(at(c), r * k, turns), stroke));
                }
                Piece::Curve(p) => {
                    painter.add(CubicBezierShape::from_points_stroke(
                        p.map(at),
                        false,
                        Color32::TRANSPARENT,
                        stroke,
                    ));
                }
                Piece::HalfDisc(c, r) => {
                    painter.add(Shape::convex_polygon(
                        half_disc(at(c), r * k),
                        ink,
                        Stroke::NONE,
                    ));
                }
            }
        }
    }
}

/// What a segment shows before its text.
#[derive(Clone, Debug)]
pub enum SegmentPicture {
    /// A line picture, as large as the control's size sets.
    Lines(Picture),
    /// A menu's picture, an icon or anything painted, in the size of its own.
    Drawn(crate::menu::Picture),
}

impl From<Picture> for SegmentPicture {
    fn from(picture: Picture) -> Self {
        Self::Lines(picture)
    }
}

impl From<crate::menu::Picture> for SegmentPicture {
    fn from(picture: crate::menu::Picture) -> Self {
        Self::Drawn(picture)
    }
}

impl SegmentPicture {
    /// The width it takes where a line picture is `side` large.
    pub(super) fn width(&self, side: f32) -> f32 {
        match self {
            Self::Lines(_) => side,
            Self::Drawn(p) => p.size().x,
        }
    }

    /// Paint it in the middle of `rect` in `ink`; a line picture fills `rect`.
    pub(super) fn paint(
        &self,
        painter: &Painter,
        tokens: &crate::Tokens,
        rect: Rect,
        ink: Color32,
    ) {
        match self {
            Self::Lines(p) => p.paint(painter, rect, ink),
            Self::Drawn(p) => p.paint(painter, tokens, rect, ink),
        }
    }
}

/// The points of an arc around `centre` from one turn to another, clockwise from the top.
fn arc(centre: Pos2, radius: f32, (from, to): (f32, f32)) -> Vec<Pos2> {
    const STEPS: u8 = 24;
    (0..=STEPS)
        .map(|i| {
            let turn = egui::lerp(from..=to, f32::from(i) / f32::from(STEPS)) - 0.25;
            centre + Vec2::angled(turn * std::f32::consts::TAU) * radius
        })
        .collect()
}

/// The outline of the right half of a disc at `centre`.
fn half_disc(centre: Pos2, radius: f32) -> Vec<Pos2> {
    const STEPS: u8 = 16;
    (0..=STEPS)
        .map(|i| {
            let turn = f32::from(i) / f32::from(STEPS) - 0.5;
            centre + Vec2::angled(turn * std::f32::consts::PI) * radius
        })
        .collect()
}

/// A caret's side.
pub(crate) const CARET_SIDE: f32 = 8.0;

/// The caret of a menu segment in an 8 by 8 square centred on `centre`, pointing to where the list opens.
pub(crate) fn caret(painter: &Painter, centre: Pos2, ink: Color32) {
    // Lists open towards the window's far side.
    let below = centre.y < painter.ctx().content_rect().center().y;
    let tip = if below { 1.25 } else { -1.25 };
    painter.add(Shape::line(
        vec![
            centre + vec2(-2.5, -tip),
            centre + vec2(0.0, tip),
            centre + vec2(2.5, -tip),
        ],
        Stroke::new(1.2, ink),
    ));
}

/// Time runs across: an arrow to the right.
pub const ACROSS: Picture = Picture(&[
    Piece::Line(&[(2.5, 8.0), (13.5, 8.0)]),
    Piece::Line(&[(10.0, 4.5), (13.5, 8.0), (10.0, 11.5)]),
]);
/// Time runs down: an arrow down.
pub const DOWN: Picture = Picture(&[
    Piece::Line(&[(8.0, 2.5), (8.0, 13.5)]),
    Piece::Line(&[(4.5, 10.0), (8.0, 13.5), (11.5, 10.0)]),
]);
/// Settings: a gear.
pub const GEAR: Picture = Picture(&[
    Piece::Ring((8.0, 8.0), 2.9),
    Piece::Line(&[(8.0, 1.8), (8.0, 4.6)]),
    Piece::Line(&[(8.0, 11.4), (8.0, 14.2)]),
    Piece::Line(&[(1.8, 8.0), (4.6, 8.0)]),
    Piece::Line(&[(11.4, 8.0), (14.2, 8.0)]),
    Piece::Line(&[(3.6, 3.6), (5.6, 5.6)]),
    Piece::Line(&[(10.4, 10.4), (12.4, 12.4)]),
    Piece::Line(&[(12.4, 3.6), (10.4, 5.6)]),
    Piece::Line(&[(5.6, 10.4), (3.6, 12.4)]),
]);
/// The view follows: the cursor's handle over its line.
pub const FOLLOW: Picture = Picture(&[
    Piece::Fill(&[(3.0, 3.0), (13.0, 3.0), (8.0, 9.5)]),
    Piece::Line(&[(8.0, 9.0), (8.0, 13.5)]),
]);
/// A span between two edges.
pub const RANGE: Picture = Picture(&[
    Piece::Line(&[(3.0, 3.0), (3.0, 13.0)]),
    Piece::Line(&[(13.0, 3.0), (13.0, 13.0)]),
    Piece::Line(&[(3.0, 8.0), (13.0, 8.0)]),
]);
/// A dashed rectangle.
pub const RECT: Picture = Picture(&[Piece::Dashed(&[
    (2.5, 4.0),
    (13.5, 4.0),
    (13.5, 12.0),
    (2.5, 12.0),
    (2.5, 4.0),
])]);
/// A lasso: its loop and the rope's end.
pub const LASSO: Picture = Picture(&[
    Piece::Curve([(8.0, 3.0), (15.0, 3.0), (15.0, 10.2), (8.0, 10.2)]),
    Piece::Curve([(8.0, 10.2), (1.0, 10.2), (1.0, 3.0), (8.0, 3.0)]),
    Piece::Line(&[(6.0, 10.0), (7.5, 13.5)]),
]);
/// A free stroke: a wave.
pub const WAVE: Picture = Picture(&[
    Piece::Curve([(2.0, 10.5), (4.0, 1.5), (6.0, 3.5), (7.5, 8.0)]),
    Piece::Curve([(7.5, 8.0), (9.0, 12.5), (11.5, 13.0), (14.0, 4.5)]),
]);
/// Clear or close: a cross.
pub const CROSS: Picture = Picture(&[
    Piece::Line(&[(4.5, 4.5), (11.5, 11.5)]),
    Piece::Line(&[(11.5, 4.5), (4.5, 11.5)]),
]);
/// Dark or light: a circle half filled.
pub const THEME: Picture = Picture(&[
    Piece::Ring((8.0, 8.0), 5.5),
    Piece::HalfDisc((8.0, 8.0), 5.5),
]);
/// The window's right panel.
pub const PANEL: Picture = Picture(&[FRAME, Piece::Line(&[(10.0, 3.5), (10.0, 12.5)])]);
/// Docked at the left.
pub const DOCK_LEFT: Picture = Picture(&[
    FRAME,
    Piece::Fill(&[(3.0, 4.0), (6.5, 4.0), (6.5, 12.0), (3.0, 12.0)]),
]);
/// Docked at the right.
pub const DOCK_RIGHT: Picture = Picture(&[
    FRAME,
    Piece::Fill(&[(9.5, 4.0), (13.0, 4.0), (13.0, 12.0), (9.5, 12.0)]),
]);
/// Floating over the window.
pub const FLOAT: Picture = Picture(&[
    FRAME,
    Piece::Fill(&[(6.0, 6.0), (11.0, 6.0), (11.0, 10.0), (6.0, 10.0)]),
]);
/// The one before.
pub const PREVIOUS: Picture = Picture(&[Piece::Line(&[(9.5, 4.5), (6.0, 8.0), (9.5, 11.5)])]);
/// The one after.
pub const NEXT: Picture = Picture(&[Piece::Line(&[(6.5, 4.5), (10.0, 8.0), (6.5, 11.5)])]);
/// Unfold all: arrows outward.
pub const UNFOLD: Picture = Picture(&[
    Piece::Line(&[(9.5, 3.0), (13.0, 3.0), (13.0, 6.5)]),
    Piece::Line(&[(13.0, 3.0), (9.5, 6.5)]),
    Piece::Line(&[(6.5, 13.0), (3.0, 13.0), (3.0, 9.5)]),
    Piece::Line(&[(3.0, 13.0), (6.5, 9.5)]),
]);
/// Fold all: arrows inward.
pub const FOLD: Picture = Picture(&[
    Piece::Line(&[(13.0, 6.5), (9.5, 6.5), (9.5, 3.0)]),
    Piece::Line(&[(9.5, 6.5), (13.0, 3.0)]),
    Piece::Line(&[(3.0, 9.5), (6.5, 9.5), (6.5, 13.0)]),
    Piece::Line(&[(6.5, 9.5), (3.0, 13.0)]),
]);
/// Views made for the thing: a wand with sparks.
pub const WAND: Picture = Picture(&[
    Piece::Line(&[(3.0, 13.0), (10.0, 6.0)]),
    Piece::Line(&[(11.5, 2.0), (11.5, 4.5)]),
    Piece::Line(&[(13.5, 6.0), (11.0, 6.0)]),
    Piece::Line(&[(9.0, 3.5), (8.0, 2.5)]),
    Piece::Line(&[(13.0, 9.0), (12.0, 8.0)]),
]);
/// About this: an i in a circle.
pub const INFO: Picture = Picture(&[
    Piece::Ring((8.0, 8.0), 5.5),
    Piece::Line(&[(8.0, 7.4), (8.0, 11.2)]),
    Piece::Line(&[(8.0, 4.7), (8.0, 6.0)]),
]);
/// A menu: three lines.
pub const LIST: Picture = Picture(&[
    Piece::Line(&[(3.0, 4.5), (13.0, 4.5)]),
    Piece::Line(&[(3.0, 8.0), (13.0, 8.0)]),
    Piece::Line(&[(3.0, 11.5), (13.0, 11.5)]),
]);
/// Add one.
pub const PLUS: Picture = Picture(&[
    Piece::Line(&[(8.0, 3.0), (8.0, 13.0)]),
    Piece::Line(&[(3.0, 8.0), (13.0, 8.0)]),
]);
/// Hold it.
pub const PAUSE: Picture = Picture(&[
    Piece::Line(&[(5.5, 4.0), (5.5, 12.0)]),
    Piece::Line(&[(10.5, 4.0), (10.5, 12.0)]),
]);
/// Let it run.
pub const PLAY: Picture = Picture(&[Piece::Line(&[
    (5.0, 3.5),
    (12.0, 8.0),
    (5.0, 12.5),
    (5.0, 3.5),
])]);
/// One step on.
pub const STEP: Picture = Picture(&[
    Piece::Line(&[(4.0, 4.0), (4.0, 12.0), (9.5, 8.0), (4.0, 4.0)]),
    Piece::Line(&[(12.0, 4.0), (12.0, 12.0)]),
]);
/// A ruler as an instrument has it: ticks on both sides of one line.
pub const RULER_INSTRUMENT: Picture = Picture(&[
    Piece::Line(&[(1.5, 8.0), (14.5, 8.0)]),
    Piece::Line(&[(3.0, 7.5), (3.0, 3.0)]),
    Piece::Line(&[(8.0, 7.5), (8.0, 3.0)]),
    Piece::Line(&[(13.0, 7.5), (13.0, 3.0)]),
    Piece::Line(&[(5.5, 8.5), (5.5, 12.0)]),
    Piece::Line(&[(10.5, 8.5), (10.5, 12.0)]),
]);
/// A ruler of two scales facing each other.
pub const RULER_VERNIER: Picture = Picture(&[
    Piece::Line(&[(3.0, 6.0), (3.0, 2.0)]),
    Piece::Line(&[(8.0, 6.0), (8.0, 2.0)]),
    Piece::Line(&[(13.0, 6.0), (13.0, 2.0)]),
    Piece::Line(&[(1.5, 6.0), (14.5, 6.0)]),
    Piece::Line(&[(1.5, 10.0), (14.5, 10.0)]),
    Piece::Line(&[(3.0, 10.0), (3.0, 14.0)]),
    Piece::Line(&[(8.0, 10.0), (8.0, 14.0)]),
    Piece::Line(&[(13.0, 10.0), (13.0, 14.0)]),
]);
/// A ruler of one compact scale.
pub const RULER_COMPACT: Picture = Picture(&[
    Piece::Line(&[(1.5, 12.0), (14.5, 12.0)]),
    Piece::Line(&[(3.0, 12.0), (3.0, 4.0)]),
    Piece::Line(&[(8.0, 12.0), (8.0, 4.0)]),
    Piece::Line(&[(13.0, 12.0), (13.0, 4.0)]),
    Piece::Line(&[(5.5, 12.0), (5.5, 8.0)]),
    Piece::Line(&[(10.5, 12.0), (10.5, 8.0)]),
]);

/// A window's outline.
const FRAME: Piece = Piece::Line(&[
    (2.5, 3.5),
    (13.5, 3.5),
    (13.5, 12.5),
    (2.5, 12.5),
    (2.5, 3.5),
]);
