//! A laid out chart: shapes in points, y down, that say what they are and what they mean. A painter gives them
//! colours; the checker reads them.

use crate::chart::{Dash, Role, Symbol};
use crate::data::GapWhy;
use crate::layout::AxisPlace;
use crate::place::{Place, Rect};
use crate::ticks::Weight;

/// A stretch of a scene's points, bytes or text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Run {
    pub(crate) from: u32,
    pub(crate) to: u32,
}

impl Run {
    fn range(self) -> std::ops::Range<usize> {
        self.from as usize..self.to as usize
    }

    /// How long it is.
    pub fn len(self) -> usize {
        self.range().len()
    }

    /// Whether nothing is in it.
    pub fn is_empty(self) -> bool {
        self.from >= self.to
    }
}

/// Which axis of a pane a number belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// The axis across, below.
    Below,
    /// The axis up, at the left.
    Left,
    /// The axis at the right, or that of the colours.
    Right,
    /// The second axis across, above.
    Above,
    /// The rim of a circle or a triangle.
    Rim,
    /// Inside a circle: a radius, a resistance.
    Inside,
}

/// What a shape is a part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// A line of the grid.
    Grid(Weight),
    /// The frame of the pane.
    Frame,
    /// A number at a tick.
    Number(Edge),
    /// What several numbers of an axis have in common, in a row of its own: the day of times of day.
    Group(Edge),
    /// The line of an axis with its arrowhead and its ticks.
    Axis(Edge),
    /// The title of an axis.
    Title(Edge),
    /// A mark of a layer.
    Layer(usize),
    /// A name in the pane that belongs to a layer.
    Name(usize),
    /// The place of a gap of a layer.
    Gap(usize),
    /// Where values of a layer lie outside of the pane.
    Outside(usize),
    /// A folded stretch of an axis, with how long it is.
    Fold,
    /// A line of [`Chart::notes`](crate::Chart::notes), at the foot.
    Note,
}

/// What a shape is drawn with: its meaning, never a colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// What a layer's marks mean.
    Role(Role),
    /// A line of the grid.
    Grid(Weight),
    /// The frame of a pane.
    Frame,
    /// The line, the arrowhead and the ticks of an axis.
    Axis,
    /// A number or a title.
    Text,
    /// The strength of a colour for a value, from 1 to 255.
    Heat(u8),
}

/// A line's look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// What it is drawn with.
    pub ink: Ink,
    /// Its width in points.
    pub width: f32,
    /// Its dashes.
    pub dash: Dash,
}

impl Stroke {
    pub(crate) fn thin(ink: Ink) -> Self {
        Self {
            ink,
            width: 1.0,
            dash: Dash::Solid,
        }
    }
}

/// A text laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Text {
    /// The middle of the text.
    pub at: [f32; 2],
    /// The text, [`Scene::text`].
    pub run: Run,
    /// The size of the font.
    pub size: f32,
    /// The width it was measured with.
    pub width: f32,
    /// What it is drawn with.
    pub ink: Ink,
    /// Whether marks may lie under it, so that it needs a halo of the ground.
    pub halo: bool,
}

impl Text {
    /// The place it takes.
    pub fn rect(&self) -> Rect {
        Rect::about(self.at, [self.width, self.size])
    }
}

/// The form of a shape. Fills are drawn at `strength` of their colour, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// A line through points.
    Line {
        /// Its points.
        points: Run,
        /// Its look.
        stroke: Stroke,
    },
    /// Separate lines, two points each.
    Segments {
        /// Their points.
        points: Run,
        /// Their look.
        stroke: Stroke,
    },
    /// The area between two lines, whose points follow in pairs.
    Strip {
        /// The pairs.
        points: Run,
        /// What it is drawn with.
        ink: Ink,
        /// How strong.
        strength: f32,
    },
    /// The area in a closed line, which may be hollow.
    Fill {
        /// Its corners.
        points: Run,
        /// What it is drawn with.
        ink: Ink,
        /// How strong.
        strength: f32,
    },
    /// Rectangles, two corners each.
    Rects {
        /// Their corners.
        points: Run,
        /// What they are drawn with.
        ink: Ink,
        /// How strong.
        strength: f32,
    },
    /// One symbol at each point.
    Symbols {
        /// Their middles.
        points: Run,
        /// The shape.
        symbol: Symbol,
        /// The size.
        size: f32,
        /// What they are drawn with.
        ink: Ink,
    },
    /// A hatched stretch, by the reason of the gap.
    Hatch {
        /// Where.
        rect: Rect,
        /// Why, which a painter gives a pattern each.
        why: GapWhy,
    },
    /// Colours in even columns and rows from the upper left, a byte each, 0 for none.
    Raster {
        /// Where.
        rect: Rect,
        /// How many columns and rows.
        size: [u32; 2],
        /// The strengths, [`Scene::bytes`].
        bytes: Run,
    },
    /// A text.
    Text(Text),
}

/// One shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Its pane.
    pub pane: usize,
    /// What it is a part of.
    pub part: Part,
    /// Its form.
    pub form: Form,
}

/// A pane laid out.
#[derive(Clone, Debug, PartialEq)]
pub struct PaneArea {
    /// Where its marks are.
    pub rect: Rect,
    /// Its plane.
    pub place: Place,
}

/// A name that had no room in the picture: a card or a list shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeftOut {
    /// Its pane.
    pub pane: usize,
    /// What it is a part of.
    pub part: Part,
    /// Which name of [`Mark::Names`](crate::Mark::Names), which contour,
    /// which fold of
    /// [`Part::Fold`], or which note; `None` for the layer's own.
    pub row: Option<usize>,
}

/// A chart laid out for one size.
///
/// The shapes come from the back to the front. Those of a layer, [`Part::Layer`], are cut at the rectangle of their
/// pane by whoever draws them. Points, texts and bytes lie in one list each, so a scene that is made
/// again takes no new memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub(crate) size: [f32; 2],
    pub(crate) panes: Vec<PaneArea>,
    pub(crate) shapes: Vec<Shape>,
    pub(crate) points: Vec<[f32; 2]>,
    pub(crate) texts: String,
    pub(crate) bytes: Vec<u8>,
    pub(crate) left_out: Vec<LeftOut>,
    pub(crate) axes: Vec<AxisPlace>,
}

impl Scene {
    /// Its size in points.
    pub fn size(&self) -> [f32; 2] {
        self.size
    }

    /// Its panes, in the order of the chart's.
    pub fn panes(&self) -> &[PaneArea] {
        &self.panes
    }

    /// Its shapes, the back first.
    pub fn shapes(&self) -> &[Shape] {
        &self.shapes
    }

    /// The names that had no room.
    pub fn left_out(&self) -> &[LeftOut] {
        &self.left_out
    }

    /// Where the name and the numbers of each axis are, pane by pane, and an axis at the right that a caller offers.
    pub fn axes(&self) -> &[AxisPlace] {
        &self.axes
    }

    /// The points of `run`.
    pub fn points(&self, run: Run) -> &[[f32; 2]] {
        self.points.get(run.range()).unwrap_or_default()
    }

    /// The text of `run`.
    pub fn text(&self, run: Run) -> &str {
        self.texts.get(run.range()).unwrap_or_default()
    }

    /// The bytes of `run`.
    pub fn bytes(&self, run: Run) -> &[u8] {
        self.bytes.get(run.range()).unwrap_or_default()
    }

    /// Its texts with what each is a part of.
    pub fn texts(&self) -> impl Iterator<Item = (&Shape, &Text)> {
        self.shapes.iter().filter_map(|s| match &s.form {
            Form::Text(text) => Some((s, text)),
            _ => None,
        })
    }

    /// Adds points, for a shape of a painter's or a caller's own.
    pub fn add_points(&mut self, points: impl IntoIterator<Item = [f32; 2]>) -> Run {
        let from = self.points.len();
        self.points.extend(points);
        self.points_since(from)
    }

    /// Adds a text.
    pub fn add_text(&mut self, text: &str) -> Run {
        let from = self.texts.len() as u32;
        self.texts.push_str(text);
        Run {
            from,
            to: self.texts.len() as u32,
        }
    }

    /// Adds a shape on top of all.
    pub fn add(&mut self, pane: usize, part: Part, form: Form) {
        self.shapes.push(Shape { pane, part, form });
    }

    pub(crate) fn points_since(&self, from: usize) -> Run {
        Run {
            from: from as u32,
            to: self.points.len() as u32,
        }
    }

    /// Empties it for a picture of `size`, keeping its memory.
    pub(crate) fn clear(&mut self, size: [f32; 2]) {
        self.size = size;
        self.panes.clear();
        self.shapes.clear();
        self.points.clear();
        self.texts.clear();
        self.bytes.clear();
        self.left_out.clear();
        self.axes.clear();
    }
}
