//! What a chart is: panes with a plane each, and layers of marks on them. Plain data.
//!
//! These types are stable: what is here keeps its name and its meaning. New fields, marks and scales come at the end, so
//! the types that can grow are `non_exhaustive` and are built with their constructors. [`Role`], [`Dash`] and [`Symbol`]
//! are closed on purpose: a painter that misses a new one must not compile.

use std::fmt;

use crate::data::{Band, Bins, Boxes, Cells, Contours, Series, Shades};
use crate::fold::Folds;
use crate::layout::axis_of;
use crate::scale::{AngleUnit, Scale, Span};
use crate::ticks::Relation;
use crate::unit::Unit;
use crate::view::AxisSide;

/// A chart.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Chart {
    /// Its panes, from the top down or from the left.
    pub panes: Vec<Pane>,
    /// Which way they follow each other.
    pub flow: Flow,
    /// Whether the fine lines of the grid are drawn. On by default: on a log axis they are the only way to see where
    /// 3 kHz is.
    pub fine_lines: bool,
    /// Lines of plain text under the panes, wrapped to the width: values of a fit, what was assumed.
    pub notes: Vec<String>,
}

impl Default for Chart {
    fn default() -> Self {
        Self {
            panes: Vec::new(),
            flow: Flow::Down,
            fine_lines: true,
            notes: Vec::new(),
        }
    }
}

impl Chart {
    /// A chart of `panes` over each other.
    pub fn new(panes: impl IntoIterator<Item = Pane>) -> Self {
        Self {
            panes: panes.into_iter().collect(),
            ..Self::default()
        }
    }

    /// With its panes beside each other or over each other.
    #[must_use]
    pub fn flow(mut self, flow: Flow) -> Self {
        self.flow = flow;
        self
    }

    /// The axis of `pane` at `side`, its own or the one it shares; `None` where it has none.
    pub fn axis(&self, pane: usize, side: AxisSide) -> Option<&Axis> {
        axis_of(self, pane, side.index())
    }

    /// With `notes` under its panes.
    #[must_use]
    pub fn notes(mut self, notes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.notes = notes.into_iter().map(Into::into).collect();
        self
    }

    /// With or without the fine lines of the grid.
    #[must_use]
    pub fn fine_lines(mut self, fine_lines: bool) -> Self {
        self.fine_lines = fine_lines;
        self
    }
}

/// Which way the panes of a chart follow each other, and so which axis they can share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Over each other, sharing the axis across: a curve and its residuals.
    Down,
    /// Beside each other, sharing the axis up: a trace and its histogram.
    Across,
}

/// A part of a chart with a plane of its own.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Pane {
    /// Its axes.
    pub plane: Plane,
    /// What is drawn, the first at the bottom.
    pub layers: Vec<Layer>,
    /// How much room it takes beside the other panes.
    pub share: f32,
}

impl Pane {
    /// A pane of `plane` with `layers`.
    pub fn new(plane: impl Into<Plane>, layers: impl IntoIterator<Item = Layer>) -> Self {
        Self {
            plane: plane.into(),
            layers: layers.into_iter().collect(),
            share: 1.0,
        }
    }

    /// With `share` of the room; the usual one is 1.
    #[must_use]
    pub fn share(mut self, share: f32) -> Self {
        self.share = share;
        self
    }
}

/// Where the points of a pane lie.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Plane {
    /// Two axes at a right angle.
    Xy(Box<Xy>),
    /// Reflection coefficients in the unit circle, over a grid of impedances. A point is the real and the imaginary
    /// part of the coefficient; [`Smith::reflection`] gives it for an impedance.
    Smith(Smith),
    /// An angle and a radius.
    Polar(Box<Polar>),
    /// Three parts of a whole. A point is the parts of the right and the top corner; the left one has the rest.
    Triangle(Triangle),
}

/// Two axes at a right angle.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Xy {
    /// The axis across.
    pub x: AxisOf,
    /// The axis up, at the left.
    pub y: AxisOf,
    /// A second axis up, at the right, for layers of [`Side::Right`].
    pub right: Option<Axis>,
    /// Whether one unit is as long up as across, so that a circle stays round.
    pub square: bool,
}

impl Xy {
    /// `x` across and `y` up.
    pub fn new(x: impl Into<AxisOf>, y: impl Into<AxisOf>) -> Self {
        Self {
            x: x.into(),
            y: y.into(),
            right: None,
            square: false,
        }
    }

    /// With `axis` at the right.
    #[must_use]
    pub fn right(mut self, axis: Axis) -> Self {
        self.right = Some(axis);
        self
    }

    /// With one scale for both axes.
    #[must_use]
    pub fn square(mut self) -> Self {
        self.square = true;
        self
    }
}

impl From<Xy> for Plane {
    fn from(xy: Xy) -> Self {
        Self::Xy(Box::new(xy))
    }
}

/// Whose axis a pane has.
#[derive(Clone, Debug, PartialEq)]
pub enum AxisOf {
    /// Its own.
    Own(Box<Axis>),
    /// That of the pane before: one range for both, and the numbers stand once.
    Before,
}

impl From<Axis> for AxisOf {
    fn from(axis: Axis) -> Self {
        Self::Own(Box::new(axis))
    }
}

/// One axis: what it counts, on which scale, over which values.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Axis {
    /// What it counts, without the unit.
    pub title: String,
    /// The unit of its values.
    pub unit: Unit,
    /// How values are placed.
    pub scale: Scale,
    /// The values it shows.
    pub range: Range,
    /// Whether it runs the other way: right to left, or down.
    pub reversed: bool,
    /// Other numbers for the same places, at the far side.
    pub second: Option<Second>,
    /// The names of an axis on [`Scale::Names`], the first at 0.
    pub names: Vec<String>,
    /// Where the names stand, rising, one for each; empty where they stand at 0, 1, 2 and on.
    pub names_at: Vec<f64>,
    /// Stretches drawn short, each marked with its length: pauses of a time axis.
    pub folds: Option<Folds>,
    /// Whether it counts, so that a number or a line between two whole values says nothing.
    pub is_whole: bool,
    /// Whether the line of the other axis stands at its 0.
    pub line_at_zero: LineAtZero,
}

/// Whether the line of the other axis stands at the 0 of an axis, inside of the pane; its numbers stay at the edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum LineAtZero {
    /// Where the values of an axis up go both ways by a similar amount. An axis across leaves the line up at the edge.
    #[default]
    Auto,
    /// Whenever 0 is in the part that is shown.
    On,
    /// Never.
    Off,
}

impl Axis {
    /// The axis of `title` in `unit`, linear over all its data.
    pub fn new(title: impl Into<String>, unit: impl Into<Unit>) -> Self {
        Self {
            title: title.into(),
            unit: unit.into(),
            ..Self::default()
        }
    }

    /// The axis of `title` with a name at each whole value from 0 up. It shows all of them; [`Self::reversed`] puts the
    /// first at the top.
    pub fn of_names(
        title: impl Into<String>,
        names: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            title: title.into(),
            scale: Scale::Names,
            names: names.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// The axis of `title` with a name here and there: rows of a long table, of which some were read. Its values need a
    /// range of their own, [`Self::over`]. The places rise; one that does not is left out with its name.
    pub fn of_names_at(
        title: impl Into<String>,
        names: impl IntoIterator<Item = (f64, impl Into<String>)>,
    ) -> Self {
        let mut axis = Self::of_names(title, Vec::<String>::new());
        for (at, name) in names {
            if at.is_finite() && axis.names_at.last().is_none_or(|last| *last < at) {
                axis.names_at.push(at);
                axis.names.push(name.into());
            }
        }
        axis
    }

    /// The name at the whole value nearest to `value`.
    pub(crate) fn name_at(&self, value: f64) -> Option<&str> {
        let row = value.round();
        let i = if self.names_at.is_empty() {
            (row >= 0.0 && row < self.names.len() as f64).then_some(row as usize)?
        } else {
            self.names_at
                .binary_search_by(|at| at.total_cmp(&row))
                .ok()?
        };
        self.names.get(i).map(String::as_str)
    }

    /// With `folds` drawn short. Only [`Scale::Linear`] and [`Scale::Time`] can fold.
    #[must_use]
    pub fn folded(mut self, folds: Folds) -> Self {
        self.folds = Some(folds);
        self
    }

    /// Numbered at whole values only: counts, on whatever scale.
    #[must_use]
    pub fn whole(mut self) -> Self {
        self.is_whole = true;
        self
    }

    /// On `scale`.
    #[must_use]
    pub fn scale(mut self, scale: Scale) -> Self {
        self.scale = scale;
        self
    }

    /// With the line of the other axis at its 0, or not.
    #[must_use]
    pub fn line_at_zero(mut self, line_at_zero: LineAtZero) -> Self {
        self.line_at_zero = line_at_zero;
        self
    }

    /// Over `span`, whatever its data reach.
    #[must_use]
    pub fn over(mut self, span: Span) -> Self {
        self.range = Range::Fixed(span);
        self
    }

    /// The other way round.
    #[must_use]
    pub fn reversed(mut self) -> Self {
        self.reversed = true;
        self
    }

    /// With a second axis computed from it.
    #[must_use]
    pub fn second(mut self, second: Second) -> Self {
        self.second = Some(second);
        self
    }
}

/// The values an axis shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum Range {
    /// All of its data, with a little room.
    #[default]
    Fit,
    /// These.
    Fixed(Span),
}

/// A second axis, computed from the first.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Second {
    /// What it counts.
    pub title: String,
    /// The unit of its values.
    pub unit: Unit,
    /// How its values follow from the first axis'.
    pub relation: Relation,
}

impl Second {
    /// `title` in `unit`, which follows from the first axis by `relation`.
    pub fn new(title: impl Into<String>, unit: impl Into<Unit>, relation: Relation) -> Self {
        Self {
            title: title.into(),
            unit: unit.into(),
            relation,
        }
    }
}

/// The grid of a Smith chart.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Smith {
    /// The impedance of the middle in ohms, for numbers in ohms; `None` for parts of it.
    pub reference: Option<f64>,
}

impl Smith {
    /// A grid with numbers in ohms, for an impedance of `reference` ohms in the middle.
    pub fn in_ohms(reference: f64) -> Self {
        Self {
            reference: Some(reference),
        }
    }

    /// The reflection coefficient of an impedance `[r, x]`, in parts of the reference.
    pub fn reflection([r, x]: [f64; 2]) -> [f64; 2] {
        let under = (r + 1.0) * (r + 1.0) + x * x;
        [(r * r - 1.0 + x * x) / under, 2.0 * x / under]
    }

    /// The impedance `[r, x]` of a reflection coefficient, in parts of the reference; infinite for the open end.
    pub fn impedance([a, b]: [f64; 2]) -> [f64; 2] {
        let under = (1.0 - a) * (1.0 - a) + b * b;
        [(1.0 - a * a - b * b) / under, 2.0 * b / under]
    }
}

impl From<Smith> for Plane {
    fn from(smith: Smith) -> Self {
        Self::Smith(smith)
    }
}

/// An angle and a radius: patterns of antennas, of loudspeakers.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Polar {
    /// The unit of the angles.
    pub angle: AngleUnit,
    /// Where the angle 0 is.
    pub zero: Zero,
    /// The axis from the middle outwards. A fixed range cuts what is nearer than its low end to the middle.
    pub radius: Axis,
}

/// Where the angle 0 of a polar plane is, and which way angles grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zero {
    /// To the right, growing against the clock, as in mathematics.
    Right,
    /// Up, growing with the clock, as on a compass.
    Up,
}

impl Polar {
    /// Angles in `angle` from `zero`, and `radius` from the middle outwards.
    pub fn new(angle: AngleUnit, zero: Zero, radius: Axis) -> Self {
        Self {
            angle,
            zero,
            radius,
        }
    }
}

impl From<Polar> for Plane {
    fn from(polar: Polar) -> Self {
        Self::Polar(Box::new(polar))
    }
}

/// Three parts of a whole.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Triangle {
    /// The names of the corners: right, top, left.
    pub corners: [String; 3],
    /// What the parts of a point add up to, 1 or 100.
    pub whole: f64,
}

impl Triangle {
    /// The `corners` right, top and left, for points whose parts add up to `whole`.
    pub fn new(corners: [impl Into<String>; 3], whole: f64) -> Self {
        Self {
            corners: corners.map(Into::into),
            whole,
        }
    }
}

impl From<Triangle> for Plane {
    fn from(triangle: Triangle) -> Self {
        Self::Triangle(triangle)
    }
}

/// Which axis up a layer belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// The one at the left.
    #[default]
    Left,
    /// The one at the right.
    Right,
}

/// Marks of one kind with one look.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Layer {
    /// What it is called: at its line, on the card, in a list.
    pub name: String,
    /// The marks.
    pub mark: Mark,
    /// How they look.
    pub look: Look,
    /// Their axis up.
    pub side: Side,
    /// How far its values are moved up, in the unit of the axis: curves over each other.
    pub lift: f64,
    /// A value for each point, circle or box, which gives it its colour. Other marks have none.
    pub shades: Option<Shades>,
    /// Whether it lies over the data without being any: the axes do not make room for it, and the pointer means it
    /// last.
    pub is_over: bool,
    /// Whether a person can move it, where a widget shows it: a cursor or a limit. Only a [`Mark::Rule`] moves.
    pub is_movable: bool,
}

impl Layer {
    /// `mark` called `name`, as `look`.
    pub fn new(name: impl Into<String>, mark: Mark, look: Look) -> Self {
        Self {
            name: name.into(),
            mark,
            look,
            side: Side::Left,
            lift: 0.0,
            shades: None,
            is_over: false,
            is_movable: false,
        }
    }

    /// Over the data without being any: a limit or a mark from elsewhere, for which the axes make no room and which the
    /// pointer means last.
    #[must_use]
    pub fn over(mut self) -> Self {
        self.is_over = true;
        self
    }

    /// For a person to move: a cursor or a limit, a [`Mark::Rule`]. The widget tells where to; the app moves it.
    #[must_use]
    pub fn movable(mut self) -> Self {
        self.is_movable = true;
        self
    }

    /// With a value for each point, circle or box as its colour.
    #[must_use]
    pub fn shaded(mut self, shades: Shades) -> Self {
        self.shades = Some(shades);
        self
    }

    /// On the axis at the right.
    #[must_use]
    pub fn right(mut self) -> Self {
        self.side = Side::Right;
        self
    }

    /// Moved up by `lift`.
    #[must_use]
    pub fn lift(mut self, lift: f64) -> Self {
        self.lift = lift;
        self
    }
}

/// What is drawn. Places are values of the axes; sizes are points where they say so.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Mark {
    /// A line through the points of a series, broken at its gaps.
    Line(Series),
    /// A symbol at each point, with its errors.
    Points(Series),
    /// Bars between the edges of bins.
    Bars {
        /// The bins and their heights.
        bins: Bins,
        /// Which way the bars grow.
        grow: Grow,
    },
    /// Thin sticks from the base line to each point: lines of a spectrum.
    Sticks(Series),
    /// The area between a series and the base line.
    Area(Series),
    /// The area between two values at each x: a confidence band.
    Band(Band),
    /// All of the plane between two values, across, up or both.
    Region {
        /// Between which x; `None` for all.
        x: Option<[f64; 2]>,
        /// Between which y; `None` for all.
        y: Option<[f64; 2]>,
    },
    /// A line through the whole pane at one value.
    Rule(Rule),
    /// Values as colours.
    Cells {
        /// The grid.
        cells: Cells,
        /// Whether the value is written where it has room.
        written: bool,
    },
    /// Lines of equal value, each with its number where it has room.
    Contours(Contours),
    /// Circles of a radius in the unit of the axes.
    Circles(Vec<Circle>),
    /// A closed outline, filled: a mask, a cut.
    Outline(Series),
    /// Arrows from one point to another.
    Arrows(Vec<[[f64; 2]; 2]>),
    /// Texts at points, which make room for each other.
    Names(Vec<Name>),
    /// Filled boxes, two corners each: the frames of a bus, the tasks of a plan.
    Boxes(Boxes),
}

/// Which way bars grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grow {
    /// Up, the bins across.
    Up,
    /// To the right, the bins up: a histogram beside its trace.
    Right,
}

/// A line through the whole pane.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Rule {
    /// Upright at this x.
    X(f64),
    /// Across at this y.
    Y(f64),
}

/// A circle.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Circle {
    /// Its middle.
    pub center: [f64; 2],
    /// Its radius.
    pub radius: f64,
}

impl Circle {
    /// A circle of `radius` about `center`.
    pub fn new(center: [f64; 2], radius: f64) -> Self {
        Self { center, radius }
    }

    /// Points along it, the first again at the end.
    pub(crate) fn corners(&self) -> impl Iterator<Item = [f64; 2]> + use<> {
        const PARTS: u32 = 96;
        let ([x, y], radius) = (self.center, self.radius);
        (0..=PARTS).map(move |k| {
            let a = f64::from(k % PARTS) / f64::from(PARTS) * 2.0 * std::f64::consts::PI;
            [
                x + radius * crate::math::cos(a),
                y + radius * crate::math::sin(a),
            ]
        })
    }
}

/// A text at a point.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Name {
    /// The point.
    pub at: [f64; 2],
    /// The text.
    pub text: String,
}

impl Name {
    /// `text` at the point `at`.
    pub fn new(at: [f64; 2], text: impl Into<String>) -> Self {
        Self {
            at,
            text: text.into(),
        }
    }
}

/// How marks look: what they mean, never a colour.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Look {
    /// What they mean.
    pub role: Role,
    /// The dashes of a line.
    pub dash: Dash,
    /// The shape of a point.
    pub symbol: Symbol,
    /// The width of a line, in points.
    pub width: f32,
    /// The size of a point, in points.
    pub size: f32,
    /// Whether the layer's name stands at it.
    pub named: bool,
    /// Whether a line has its symbol here and there, so that lines are told apart without their colour or a name.
    pub marked: bool,
}

impl Look {
    /// The look of series `n`, counted from 0. Its symbol differs from its neighbours', and its name stands at it: a
    /// colour never tells two series apart alone.
    pub fn series(n: u8) -> Self {
        Self {
            role: Role::Series(n),
            dash: Dash::Solid,
            symbol: Symbol::ALL[usize::from(n) % Symbol::ALL.len()],
            width: 1.5,
            size: 5.0,
            named: true,
            marked: false,
        }
    }

    /// The look of `role`.
    pub fn role(role: Role) -> Self {
        Self {
            role,
            ..Self::series(0)
        }
    }

    /// With `dash`.
    #[must_use]
    pub fn dash(mut self, dash: Dash) -> Self {
        self.dash = dash;
        self
    }

    /// With `symbol` at each point.
    #[must_use]
    pub fn symbol(mut self, symbol: Symbol) -> Self {
        self.symbol = symbol;
        self
    }

    /// With lines `width` points wide.
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// With its symbol here and there along a line.
    #[must_use]
    pub fn marked(mut self) -> Self {
        self.marked = true;
        self
    }

    /// With symbols of `size` points.
    #[must_use]
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Without the layer's name in the pane.
    #[must_use]
    pub fn unnamed(mut self) -> Self {
        self.named = false;
        self
    }
}

/// What marks mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// One of several series, counted from 0.
    Series(u8),
    /// The frame of something else: a limit, a boundary.
    Outline,
    /// There, but not looked at.
    Quiet,
    /// Going on.
    Busy,
    /// To be looked at.
    Warning,
    /// Wrong.
    Fault,
}

/// The dashes of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Dash {
    /// None.
    #[default]
    Solid,
    /// Long ones.
    Dashed,
    /// Dots.
    Dotted,
    /// A dash and a dot.
    DashDot,
}

impl Dash {
    /// The lengths drawn and left out in turn, in widths of the line.
    pub fn pattern(self) -> &'static [f32] {
        match self {
            Self::Solid => &[],
            Self::Dashed => &[5.0, 3.0],
            Self::Dotted => &[1.0, 2.0],
            Self::DashDot => &[5.0, 2.0, 1.0, 2.0],
        }
    }
}

/// The shape of a point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Symbol {
    /// A filled circle.
    #[default]
    Dot,
    /// A square.
    Square,
    /// A triangle.
    Triangle,
    /// A square on its corner.
    Diamond,
    /// A cross, upright.
    Plus,
    /// A cross, slanting.
    Cross,
    /// An empty circle.
    Ring,
}

impl Symbol {
    /// Every shape.
    pub const ALL: [Self; 7] = [
        Self::Dot,
        Self::Square,
        Self::Triangle,
        Self::Diamond,
        Self::Plus,
        Self::Cross,
        Self::Ring,
    ];
}

impl Mark {
    /// The rows of it that a hit test can name: points, bins, cells, names. 0 for marks without rows.
    pub fn rows(&self) -> usize {
        match self {
            Self::Line(s)
            | Self::Points(s)
            | Self::Sticks(s)
            | Self::Area(s)
            | Self::Outline(s) => s.len(),
            Self::Bars { bins, .. } => bins.len(),
            Self::Band(band) => band.low().len(),
            Self::Cells { cells, .. } => cells.size()[0] * cells.size()[1],
            Self::Circles(list) => list.len(),
            Self::Arrows(list) => list.len(),
            Self::Names(list) => list.len(),
            Self::Boxes(boxes) => boxes.list().len(),
            Self::Region { .. } | Self::Rule(_) | Self::Contours(_) => 0,
        }
    }
}

/// Why a chart cannot be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChartError {
    /// It has no pane.
    NoPane,
    /// The first pane, or one after another plane, has the axis of a pane before it.
    NoAxisBefore {
        /// Which pane.
        pane: usize,
    },
    /// An axis' scale has no place for its range: a log axis from 0, or data all below 0.
    NoRange {
        /// Which pane.
        pane: usize,
    },
    /// A layer belongs to an axis at the right that its pane does not have.
    NoRightAxis {
        /// Which pane.
        pane: usize,
        /// Which layer of it.
        layer: usize,
    },
    /// The picture is too small for its axes.
    NoRoom,
}

impl fmt::Display for ChartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPane => write!(f, "the chart has no pane"),
            Self::NoAxisBefore { pane } => write!(
                f,
                "pane {pane} shares the axis of a pane before it, which has none"
            ),
            Self::NoRange { pane } => write!(
                f,
                "an axis of pane {pane} has no place for its values on its scale"
            ),
            Self::NoRightAxis { pane, layer } => write!(
                f,
                "layer {layer} of pane {pane} belongs to an axis at the right that is not there"
            ),
            Self::NoRoom => write!(f, "the picture is too small for its axes"),
        }
    }
}

impl std::error::Error for ChartError {}
