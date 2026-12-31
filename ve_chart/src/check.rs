//! The checker: what a good chart keeps, asked of a scene.
//!
//! It covers the points of the list that a scene shows: ticks (1), units (2), steady places (3), what the cost of a
//! frame follows (8), gaps (9), colours and looks (10), names (12) and what the pointer reads (4). The card, the links, the gestures
//! and the keys (4 to 7, 11) belong to a painter, whose tests ask for them.

use std::fmt;

use crate::chart::{Chart, Dash, Layer, Look, Mark, Role};
use crate::data::{GapWhy, Order};
use crate::palette::{Palette, contrast, is_alarming};
use crate::place::{Place, Rect};
use crate::scale::Scale;
use crate::scene::{Edge, Form, Ink, Part, Scene, Text};

/// The least contrast of a text with its ground, and of a line.
const TEXT_CONTRAST: f64 = 4.5;
const LINE_CONTRAST: f64 = 3.0;
/// The most points a layer has for a point of the pane's width: a few for each device pixel.
const POINTS_A_POINT: f32 = 24.0;
/// The most points of a layer that is no line over x.
const POINTS_MAX: usize = 200_000;
/// How far a place may move between two frames, in points.
const STILL: f32 = 0.01;

/// What is wrong with a scene.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// An axis with fewer than two numbers, which says no scale. An axis of names needs one.
    FewNumbers {
        /// Its pane.
        pane: usize,
        /// Which axis.
        edge: Edge,
        /// How many it has.
        count: usize,
    },
    /// The same number twice on an axis.
    SameNumber {
        /// Its pane.
        pane: usize,
        /// Which axis.
        edge: Edge,
        /// The number.
        text: String,
    },
    /// A number as a program writes it: `0.2e6`, `NaN`, `1000000`.
    RawNumber {
        /// Its pane.
        pane: usize,
        /// The number.
        text: String,
    },
    /// More than one unit on an axis whose title has none: `900 mV` beside `1.1 V`.
    MixedUnits {
        /// Its pane.
        pane: usize,
        /// Which axis.
        edge: Edge,
    },
    /// An axis in no unit where the chart gives one.
    NoUnit {
        /// Its pane.
        pane: usize,
        /// Which axis.
        edge: Edge,
        /// The unit.
        unit: String,
    },
    /// Two texts over each other.
    Overlap {
        /// One.
        a: String,
        /// The other.
        b: String,
    },
    /// A text that leaves the picture.
    Outside {
        /// The text.
        text: String,
    },
    /// A line over a gap.
    CrossesGap {
        /// Its pane.
        pane: usize,
        /// Its layer.
        layer: usize,
    },
    /// A gap that nothing in the picture tells of.
    UntoldGap {
        /// Its pane.
        pane: usize,
        /// Its layer.
        layer: usize,
        /// Which gap.
        gap: usize,
    },
    /// Two series that only their colour tells apart.
    SameLook {
        /// Their pane.
        pane: usize,
        /// The two layers.
        layers: [usize; 2],
    },
    /// A colour too close to the ground.
    Faint {
        /// What is drawn with it.
        ink: Ink,
        /// Its contrast.
        contrast: f64,
    },
    /// A series in red or orange, which only trouble has.
    Alarming {
        /// The series.
        series: u8,
    },
    /// More points than the pixels can show.
    TooManyPoints {
        /// Their pane.
        pane: usize,
        /// Their layer.
        layer: usize,
        /// How many.
        count: usize,
    },
    /// A place that is no number.
    NotFinite {
        /// What it is a part of.
        part: Part,
    },
    /// A name that is neither drawn nor listed as left out.
    LostName {
        /// Its pane.
        pane: usize,
        /// Its layer.
        layer: usize,
    },
    /// A pane that moved although only values changed.
    Moved {
        /// Which pane.
        pane: usize,
    },
    /// Layers whose colours mean different values beside the one bar of their pane.
    TwoHeats {
        /// Their pane.
        pane: usize,
    },
}

impl fmt::Display for Fault {
    // spirit-level: allow(function-complexity) one flat arm a fault
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FewNumbers { pane, edge, count } => write!(
                f,
                "pane {pane}: {count} numbers on the axis {edge:?}, at least 2"
            ),
            Self::SameNumber { pane, edge, text } => {
                write!(f, "pane {pane}: \"{text}\" twice on the axis {edge:?}")
            }
            Self::RawNumber { pane, text } => {
                write!(f, "pane {pane}: \"{text}\" is no number for a reader")
            }
            Self::MixedUnits { pane, edge } => {
                write!(f, "pane {pane}: more than one unit on the axis {edge:?}")
            }
            Self::NoUnit { pane, edge, unit } => {
                write!(f, "pane {pane}: the axis {edge:?} does not say \"{unit}\"")
            }
            Self::Overlap { a, b } => write!(f, "\"{a}\" and \"{b}\" lie over each other"),
            Self::Outside { text } => write!(f, "\"{text}\" leaves the picture"),
            Self::CrossesGap { pane, layer } => {
                write!(f, "pane {pane}: layer {layer} has a line over a gap")
            }
            Self::UntoldGap { pane, layer, gap } => write!(
                f,
                "pane {pane}: nothing tells of gap {gap} of layer {layer}"
            ),
            Self::SameLook {
                pane,
                layers: [a, b],
            } => write!(f, "pane {pane}: only colour tells layers {a} and {b} apart"),
            Self::Faint { ink, contrast } => {
                write!(f, "{ink:?} has a contrast of {contrast:.1} with the ground")
            }
            Self::Alarming { series } => write!(f, "series {series} looks like trouble"),
            Self::TooManyPoints { pane, layer, count } => {
                write!(f, "pane {pane}: {count} points in layer {layer}")
            }
            Self::NotFinite { part } => write!(f, "{part:?} has a place that is no number"),
            Self::LostName { pane, layer } => write!(
                f,
                "pane {pane}: the name of layer {layer} is neither drawn nor listed"
            ),
            Self::Moved { pane } => write!(f, "pane {pane} moved although only values changed"),
            Self::TwoHeats { pane } => {
                write!(f, "pane {pane}: one bar of colours for two scales")
            }
        }
    }
}

/// Everything wrong with `scene`, laid out from `chart`.
pub fn check(chart: &Chart, scene: &Scene) -> Vec<Fault> {
    let mut faults = Vec::new();
    numbers(chart, scene, &mut faults);
    texts(scene, &mut faults);
    places(scene, &mut faults);
    for (pane, area) in scene.panes().iter().enumerate() {
        let Some(p) = chart.panes.get(pane) else {
            continue;
        };
        looks(chart, scene, pane, &mut faults);
        let mut heats = crate::layout::heats(p);
        let first = heats.next();
        if heats.any(|heat| Some(heat) != first) {
            faults.push(Fault::TwoHeats { pane });
        }
        for (layer, l) in p.layers.iter().enumerate() {
            gaps(
                scene,
                (pane, layer),
                &l.mark,
                &area.place,
                &area.rect,
                &mut faults,
            );
            amount(scene, (pane, layer), &area.rect, &mut faults);
        }
    }
    faults
}

/// The faults of a palette: faint text and lines, and series that look like trouble.
pub fn check_palette(palette: &Palette) -> Vec<Fault> {
    let mut faults = Vec::new();
    let roles = [
        Role::Outline,
        Role::Quiet,
        Role::Busy,
        Role::Warning,
        Role::Fault,
    ];
    let series = (0..palette.series.len() as u8).map(Role::Series);
    let lines = series
        .clone()
        .chain(roles)
        .map(|r| (Ink::Role(r), LINE_CONTRAST));
    for (ink, least) in lines.chain([(Ink::Axis, LINE_CONTRAST), (Ink::Text, TEXT_CONTRAST)]) {
        let contrast = contrast(palette.of(ink), palette.ground);
        if contrast < least {
            faults.push(Fault::Faint { ink, contrast });
        }
    }
    for (series, colour) in (0..).zip(palette.series) {
        if is_alarming(colour) {
            faults.push(Fault::Alarming { series });
        }
    }
    faults
}

/// The panes that moved from one scene to the next, where only values changed.
pub fn check_still(before: &Scene, after: &Scene) -> Vec<Fault> {
    let moved = |a: &Rect, b: &Rect| {
        let ends = |r: &Rect| [r.min[0], r.min[1], r.max[0], r.max[1]];
        ends(a)
            .iter()
            .zip(ends(b))
            .any(|(a, b)| (a - b).abs() > STILL)
    };
    let pairs = before.panes().iter().zip(after.panes()).enumerate();
    pairs
        .filter(|(_, (a, b))| moved(&a.rect, &b.rect))
        .map(|(pane, _)| Fault::Moved { pane })
        .collect()
}

const EDGES: [Edge; 4] = [Edge::Below, Edge::Left, Edge::Right, Edge::Above];

fn numbers(chart: &Chart, scene: &Scene, faults: &mut Vec<Fault>) {
    for pane in 0..scene.panes().len() {
        for edge in EDGES {
            let of = |part: Part| {
                let is_it = move |s: &&(&crate::Shape, &Text)| s.0.pane == pane && s.0.part == part;
                scene
                    .texts()
                    .filter(move |s| is_it(&s))
                    .map(|(_, t)| scene.text(t.run))
            };
            let title = of(Part::Title(edge)).last();
            let all: Vec<&str> = of(Part::Number(edge)).collect();
            if all.is_empty() && title.is_none() {
                continue;
            }
            // the name of one group is no scale, and says all there is
            let is_names = axis_at(chart, pane, edge).is_some_and(|a| a.scale == Scale::Names);
            let least = if is_names { 1 } else { 2 };
            if all.len() < least {
                faults.push(Fault::FewNumbers {
                    pane,
                    edge,
                    count: all.len(),
                });
            }
            // under a row that says the day, a time of day is there every day
            let has_groups = of(Part::Group(edge)).next().is_some();
            for (i, text) in all.iter().enumerate() {
                if !has_groups && all[..i].contains(text) {
                    let text = (*text).to_owned();
                    faults.push(Fault::SameNumber { pane, edge, text });
                }
            }
            units(chart, (pane, edge), &all, title, faults);
        }
    }
    for (shape, text) in scene.texts() {
        let text = scene.text(text.run);
        let is_number = match shape.part {
            Part::Number(edge) => {
                axis_at(chart, shape.pane, edge).is_none_or(|a| a.scale != Scale::Names)
            }
            _ => false,
        };
        if is_number && is_raw(text) {
            faults.push(Fault::RawNumber {
                pane: shape.pane,
                text: text.to_owned(),
            });
        }
    }
}

/// Whether a number reads like a program's: an exponent with an `e`, no number at all, six digits in a row before the
/// point, or a minus of the keyboard.
fn is_raw(text: &str) -> bool {
    let bytes = text.as_bytes();
    let has_e = bytes.windows(3).any(|w| {
        w[0].is_ascii_digit()
            && matches!(w[1], b'e' | b'E')
            && matches!(w[2], b'0'..=b'9' | b'-' | b'+')
    });
    let whole = text.split('.').next().unwrap_or(text);
    let run = whole
        .split(|c: char| !c.is_ascii_digit())
        .map(str::len)
        .max();
    has_e
        || text.is_empty()
        || text.contains("NaN")
        || text.contains("inf")
        || text.starts_with('-')
        || run.unwrap_or(0) > 5
}

/// The letters after a number, its unit.
fn unit_of(text: &str) -> &str {
    let is_number =
        |c: char| c.is_ascii_digit() || "−+.,·⁰¹²³⁴⁵⁶⁷⁸⁹⁻\u{2009}\u{2007}\u{2008}".contains(c);
    text.trim_start_matches(is_number).trim_start()
}

/// The axis whose numbers stand at `edge` of a pane.
fn axis_at(chart: &Chart, pane: usize, edge: Edge) -> Option<&crate::Axis> {
    use crate::layout::{ACROSS, RIGHT, UP, axis_of};
    match edge {
        Edge::Below => axis_of(chart, pane, ACROSS),
        Edge::Left => axis_of(chart, pane, UP),
        Edge::Right => axis_of(chart, pane, RIGHT),
        _ => None,
    }
}

fn units(
    chart: &Chart,
    (pane, edge): (usize, Edge),
    all: &[&str],
    title: Option<&str>,
    faults: &mut Vec<Fault>,
) {
    let Some(axis) = axis_at(chart, pane, edge) else {
        return;
    };
    if axis.scale == crate::Scale::Names {
        return;
    }
    // over decades each number has its own prefix, and dates and times are no units
    let is_alone = matches!(axis.scale, crate::Scale::Log | crate::Scale::Time(_));
    let mut units = all.iter().map(|t| unit_of(t));
    let first = units.next().unwrap_or_default();
    if !is_alone && units.any(|u| u != first) {
        faults.push(Fault::MixedUnits { pane, edge });
    }
    let own = [
        crate::Scale::Linear,
        crate::Scale::Log,
        crate::Scale::SquareRoot,
        crate::Scale::Reciprocal,
    ];
    let symbol = axis.unit.symbol();
    let says = |t: &str| t.ends_with(symbol);
    let is_told = title.is_some_and(|t| says(t) || t.ends_with('…'))
        || (!all.is_empty() && all.iter().all(|t| *t == "0" || says(t)));
    // a prefix may change the symbol of a unit with factors: kg becomes g
    let is_plain = !symbol.is_empty() && symbol.chars().all(char::is_alphabetic) && symbol != "kg";
    if own.contains(&axis.scale) && is_plain && !is_told {
        faults.push(Fault::NoUnit {
            pane,
            edge,
            unit: symbol.to_owned(),
        });
    }
}

fn texts(scene: &Scene, faults: &mut Vec<Fault>) {
    let all: Vec<(&str, Rect)> = scene
        .texts()
        .map(|(_, t)| (scene.text(t.run), t.rect()))
        .collect();
    let [w, h] = scene.size();
    let picture = Rect {
        min: [0.0; 2],
        max: [w, h],
    };
    for (i, (text, rect)) in all.iter().enumerate() {
        if !picture.holds_all(rect) {
            faults.push(Fault::Outside {
                text: (*text).to_owned(),
            });
        }
        for (other, there) in &all[..i] {
            if rect.overlaps(there) {
                faults.push(Fault::Overlap {
                    a: (*other).to_owned(),
                    b: (*text).to_owned(),
                });
            }
        }
    }
}

fn places(scene: &Scene, faults: &mut Vec<Fault>) {
    for shape in scene.shapes() {
        let is_finite = match &shape.form {
            Form::Text(text) => text.at.iter().all(|v| v.is_finite()) && text.width.is_finite(),
            Form::Hatch { rect, .. } | Form::Raster { rect, .. } => {
                rect.min.iter().chain(&rect.max).all(|v| v.is_finite())
            }
            form => points_of(scene, form)
                .iter()
                .flatten()
                .all(|v| v.is_finite()),
        };
        if !is_finite {
            faults.push(Fault::NotFinite { part: shape.part });
        }
    }
}

fn points_of<'a>(scene: &'a Scene, form: &Form) -> &'a [[f32; 2]] {
    match form {
        Form::Line { points, .. }
        | Form::Segments { points, .. }
        | Form::Strip { points, .. }
        | Form::Fill { points, .. }
        | Form::Rects { points, .. }
        | Form::Symbols { points, .. } => scene.points(*points),
        Form::Hatch { .. } | Form::Raster { .. } | Form::Text(_) => &[],
    }
}

/// The shapes of a layer's marks.
fn forms(scene: &Scene, (pane, layer): (usize, usize)) -> impl Iterator<Item = &Form> {
    let part = Part::Layer(layer);
    scene
        .shapes()
        .iter()
        .filter(move |s| s.pane == pane && s.part == part)
        .map(|s| &s.form)
}

/// Whether a line or an area goes over `x`.
fn passes(scene: &Scene, form: &Form, x: f32) -> bool {
    let over = |points: &[[f32; 2]], step: usize| {
        let mut ends = points.iter().step_by(step).map(|p| p[0]);
        let Some(mut last) = ends.next() else {
            return false;
        };
        ends.any(|to| {
            let from = std::mem::replace(&mut last, to);
            from.min(to) < x && x < from.max(to)
        })
    };
    match form {
        Form::Line { points, .. } => over(scene.points(*points), 1),
        // its points are pairs of one x
        Form::Strip { points, .. } => over(scene.points(*points), 2),
        _ => false,
    }
}

/// A line over the inside of a gap, and a gap without a sign.
fn gaps(
    scene: &Scene,
    at: (usize, usize),
    mark: &Mark,
    place: &Place,
    rect: &Rect,
    faults: &mut Vec<Fault>,
) {
    let (s, is_line) = match mark {
        Mark::Line(s) | Mark::Area(s) => (s, true),
        Mark::Sticks(s) => (s, true),
        Mark::Points(s) => (s, false),
        _ => return,
    };
    let Place::Xy { x, .. } = place else { return };
    if s.levels().order() == Order::Free || s.is_empty() {
        return;
    }
    let (pane, layer) = at;
    let mut is_crossed = false;
    for (gap, g) in s.gaps().iter().enumerate() {
        // from the last point before it to the first one after it
        let (Some(before), true) = (g.rows.start.checked_sub(1), g.rows.end < s.len()) else {
            continue;
        };
        let ends = [before, g.rows.end].map(|row| x.px(s.point(row)[0]));
        let [Some(a), Some(b)] = ends else { continue };
        let (a, b) = (
            (a.min(b) as f32).max(rect.min[0]),
            (a.max(b) as f32).min(rect.max[0]),
        );
        // a gap within a pixel or two has no inside
        if b - a < 3.0 {
            continue;
        }
        let middle = f32::midpoint(a, b);
        is_crossed |= is_line && forms(scene, at).any(|form| passes(scene, form, middle));
        let is_told = scene.shapes().iter().any(|s| {
            let is_its = s.pane == pane && s.part == Part::Gap(layer);
            is_its && matches!(&s.form, Form::Hatch { rect, why } if *why == g.why && rect.min[0] <= middle && middle <= rect.max[0])
        });
        // points left out are drawn, quietly
        if !is_told && (is_line || g.why == GapWhy::NotRecorded) {
            faults.push(Fault::UntoldGap { pane, layer, gap });
        }
    }
    if is_crossed {
        faults.push(Fault::CrossesGap { pane, layer });
    }
}

fn amount(scene: &Scene, at: (usize, usize), rect: &Rect, faults: &mut Vec<Fault>) {
    let is_over_x = |form: &&Form| matches!(form, Form::Line { .. } | Form::Strip { .. });
    let count: usize = forms(scene, at).map(|f| points_of(scene, f).len()).sum();
    let lines: usize = forms(scene, at)
        .filter(is_over_x)
        .map(|f| points_of(scene, f).len())
        .sum();
    let is_wide = matches!(scene.panes()[at.0].place, Place::Xy { .. });
    if count > POINTS_MAX
        || (is_wide && lines as f32 > (rect.size()[0] * POINTS_A_POINT).max(20_000.0))
    {
        faults.push(Fault::TooManyPoints {
            pane: at.0,
            layer: at.1,
            count,
        });
    }
}

/// What tells a layer from others besides its colour.
#[derive(PartialEq)]
enum Shape {
    Line(Dash, Option<crate::Symbol>),
    Points(crate::Symbol),
    Kind(std::mem::Discriminant<Mark>),
}

fn shape_of(mark: &Mark, look: &Look) -> Shape {
    match mark {
        Mark::Line(_) => Shape::Line(look.dash, look.marked.then_some(look.symbol)),
        Mark::Rule(_) => Shape::Line(look.dash, None),
        Mark::Points(_) => Shape::Points(look.symbol),
        other => Shape::Kind(std::mem::discriminant(other)),
    }
}

fn looks(chart: &Chart, scene: &Scene, pane: usize, faults: &mut Vec<Fault>) {
    let layers = &chart.panes[pane].layers;
    let has_name = |layer: usize| {
        let part = Part::Name(layer);
        let is_drawn = scene.texts().any(|(s, _)| s.pane == pane && s.part == part);
        is_drawn
            || scene
                .left_out()
                .iter()
                .any(|l| l.pane == pane && l.part == part)
    };
    for (b, lb) in layers.iter().enumerate() {
        let is_seen = forms(scene, (pane, b)).next().is_some();
        let is_named = lb.look.named && !lb.name.is_empty();
        if is_named && is_seen && !matches!(lb.mark, Mark::Cells { .. }) && !has_name(b) {
            faults.push(Fault::LostName { pane, layer: b });
        }
        let same = layers[..b]
            .iter()
            .enumerate()
            .filter(|(_, la)| is_same_look(la, lb));
        faults.extend(same.map(|(a, _)| Fault::SameLook {
            pane,
            layers: [a, b],
        }));
    }
}

/// Whether two series differ by their colour alone.
fn is_same_look(a: &Layer, b: &Layer) -> bool {
    let is_named = |l: &Layer| l.look.named && !l.name.is_empty();
    let are_series =
        matches!((a.look.role, b.look.role), (Role::Series(a), Role::Series(b)) if a != b);
    let are_named = is_named(a) && is_named(b) && a.name != b.name;
    are_series && !are_named && shape_of(&a.mark, &a.look) == shape_of(&b.mark, &b.look)
}
