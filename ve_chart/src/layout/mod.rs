//! From a chart to a scene: ranges, room for the numbers, panes, grids, marks, and names that make room.

mod notes;
pub(crate) mod range;
mod round;

pub(crate) use range::{ACROSS, RIGHT, UP, axis_of};

use crate::chart::{
    Axis, AxisOf, Chart, ChartError, Dash, Flow, Layer, Mark, Pane, Plane, Role, Xy,
};
use crate::draw::{Anchors, Ground, Pen};
use crate::labels::{Taken, Wanted, place};
use crate::place::{Place, Rect};
use crate::scale::{Placed, Scale, Span};
use crate::scene::{Edge, Form, Ink, LeftOut, PaneArea, Part, Scene, Stroke, Text};
use crate::text::{Measure, PlainFont, Words};
use crate::ticks::time::write_duration;
use crate::ticks::{Along, Line, Room, Ticks, Weight};
use crate::unit::write_alone;
use crate::view::View;
use range::{Need, owner, xy_of};

/// The least height and width of a pane, in points.
const PANE_MIN: f32 = 24.0;
/// The room between two panes, in points.
const PANE_GAP: f32 = 12.0;
/// The room between an axis and its numbers, in points.
const NUMBER_GAP: f32 = 6.0;
/// The same up and down, where the last number of the axis up reaches under its end.
const NUMBER_DROP: f32 = 5.0;
/// A number as long as most: every axis up has room for it, so that few values ever widen a gutter.
const LONG_NUMBER: &str = "\u{2212}0.000";
/// The width of the bar of colours, in points.
const BAR: f32 = 10.0;

/// What a chart is laid out for.
#[derive(Clone, Copy)]
pub struct Canvas<'a> {
    /// Its size in points.
    pub size: [f32; 2],
    /// The size of the font in points.
    pub font: f32,
    /// Device pixels in a point, which marks are reduced to.
    pub pixels: f32,
    /// The font.
    pub measure: &'a dyn Measure,
    /// The words the chart itself writes.
    pub words: &'a Words,
    /// Which part of the chart is shown.
    pub view: &'a View,
}

impl<'a> Canvas<'a> {
    /// A picture of `size` points in a common sans-serif font of 12 points.
    pub fn new(size: [f32; 2], words: &'a Words) -> Self {
        Self {
            size,
            font: 12.0,
            pixels: 1.0,
            measure: &PlainFont,
            words,
            view: View::WHOLE,
        }
    }
}

/// Which ticks of a pane.
const X: usize = 0;
const Y: usize = 1;
const FAR_SIDE: usize = 2;
const ABOVE: usize = 3;
const COLOURS: usize = 4;

/// What a pane keeps from frame to frame.
#[derive(Clone, Debug, Default)]
struct State {
    ticks: [Ticks; 5],
    /// The room for numbers at the left and the right. It only grows, so that a pane never moves with its values.
    gutters: [f32; 2],
    /// What it has at its sides; another set starts the gutters anew.
    kind: [bool; 3],
    /// The rows above and below: titles and numbers.
    bands: [f32; 2],
    /// The pane without its gutters and bands.
    area: Rect,
    /// What its axes show, and what they have in all.
    spans: [Option<Span>; 3],
    whole: [Option<Span>; 3],
    has_heat: bool,
}

/// Lays charts out. Kept from frame to frame, it allocates nothing once warm, and the panes keep their places while the
/// values change.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    scene: Scene,
    taken: Taken,
    states: Vec<State>,
    needs: Vec<[Need; 3]>,
    anchors: Vec<Anchors>,
    scratch: Vec<u32>,
    beyond: Vec<(usize, [f32; 2])>,
    text: String,
    font: f32,
    /// The height of the notes at the foot.
    foot: f32,
    has_fine: bool,
}

/// A pane being drawn, without its marks.
struct Sheet<'a> {
    scene: &'a mut Scene,
    taken: &'a mut Taken,
    text: &'a mut String,
    canvas: &'a Canvas<'a>,
    pane: usize,
    has_fine: bool,
}

impl Layout {
    /// A layout that knows nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The scene of the last [`Self::update`].
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// The plane of `pane` with all that its axes have, where the pane is now; `None` for one that is always whole.
    pub(crate) fn whole(&self, chart: &Chart, pane: usize) -> Option<Place> {
        let xy = xy_of(chart, pane)?;
        let state = self.states.get(pane)?;
        xy_place(chart, pane, xy, &state.whole, &state.area)
    }

    /// Whether a step is as long on both axes of `pane`.
    pub(crate) fn is_square(&self, chart: &Chart, pane: usize) -> bool {
        let axes = [ACROSS, UP].map(|i| axis_of(chart, pane, i));
        xy_of(chart, pane).is_some_and(|xy| is_square(xy, &axes))
    }

    /// Lays `chart` out for `canvas`.
    pub fn update(&mut self, chart: &Chart, canvas: &Canvas<'_>) -> Result<&Scene, ChartError> {
        self.scene.clear(canvas.size);
        self.taken.clear(canvas.size);
        if chart.panes.is_empty() {
            return Err(ChartError::NoPane);
        }
        if self.states.len() != chart.panes.len() || self.font != canvas.font {
            self.states.clear();
            self.states.resize_with(chart.panes.len(), State::default);
            self.font = canvas.font;
        }
        self.has_fine = canvas.view.fine_lines.unwrap_or(chart.fine_lines);
        self.ranges(chart, canvas.view)?;
        self.foot = self.notes(chart, canvas);
        // the numbers decide the gutters, the gutters the panes, and these the numbers: settled after a turn or two
        const TURNS: usize = 4;
        for _ in 0..TURNS {
            self.areas(chart, canvas)?;
            self.places(chart, canvas)?;
            if !self.grow_gutters(chart, canvas) {
                break;
            }
        }
        for pane in 0..chart.panes.len() {
            self.sheet(chart, canvas, pane);
        }
        self.marks(chart, canvas);
        self.names(chart, canvas);
        Ok(&self.scene)
    }

    /// The values that every axis shows.
    fn ranges(&mut self, chart: &Chart, view: &View) -> Result<(), ChartError> {
        range::collect(chart, &mut self.needs)?;
        for (at, pane) in chart.panes.iter().enumerate() {
            let state = &mut self.states[at];
            let no_range = ChartError::NoRange { pane: at };
            state.whole = [None; 3];
            let mut parts = [None; 3];
            match &pane.plane {
                Plane::Xy(xy) => {
                    let axes = [
                        axis_of(chart, at, ACROSS).map(|a| (a, owner(chart, at, ACROSS))),
                        axis_of(chart, at, UP).map(|a| (a, owner(chart, at, UP))),
                        xy.right.as_ref().map(|a| (a, Ok(at))),
                    ];
                    for (i, axis) in axes.into_iter().enumerate() {
                        let Some((axis, owner)) = axis else { continue };
                        let owner = owner?;
                        let span = range::span(axis, &self.needs[owner][i]);
                        state.whole[i] = Some(span.ok_or(no_range)?);
                        parts[i] = view.part_of(owner, i).filter(|s| axis.scale.has(*s));
                    }
                }
                Plane::Polar(polar) => {
                    state.whole[UP] =
                        Some(range::span(&polar.radius, &self.needs[at][UP]).ok_or(no_range)?);
                }
                Plane::Smith(_) => {}
                Plane::Triangle(triangle) => {
                    if !(triangle.whole > 0.0 && triangle.whole.is_finite()) {
                        return Err(no_range);
                    }
                }
            }
            state.spans = [0, 1, 2].map(|i| parts[i].or(state.whole[i]));
            state.has_heat = heat_of(pane).is_some();
            let kind = [
                xy_of(chart, at).is_some(),
                state.spans[RIGHT].is_some(),
                state.has_heat,
            ];
            if kind != state.kind {
                state.kind = kind;
                state.gutters = [0.0; 2];
            }
        }
        Ok(())
    }

    /// Where each pane is, by its share of what the gutters and bands leave.
    fn areas(&mut self, chart: &Chart, canvas: &Canvas<'_>) -> Result<(), ChartError> {
        let row = row(canvas);
        for (at, state) in self.states.iter_mut().enumerate() {
            state.bands = bands(chart, at, row);
        }
        let size = [canvas.size[0], canvas.size[1] - self.foot];
        let states = &mut self.states;
        let most =
            |states: &[State], get: fn(&State) -> f32| states.iter().map(get).fold(0.0, f32::max);
        let is_down = chart.flow == Flow::Down;
        if is_down {
            // panes over each other stand in line
            let gutters = [
                most(states, |s| s.gutters[0]),
                most(states, |s| s.gutters[1]),
            ];
            states.iter_mut().for_each(|s| s.gutters = gutters);
        } else {
            let bands = [most(states, |s| s.bands[0]), most(states, |s| s.bands[1])];
            states.iter_mut().for_each(|s| s.bands = bands);
        }
        let pad = notes::pad(canvas);
        let share = |p: &Pane| {
            if p.share.is_finite() {
                p.share.max(0.01)
            } else {
                1.0
            }
        };
        let shares: f32 = chart.panes.iter().map(share).sum();
        // along the flow, then over it
        let (i, j) = if is_down { (1, 0) } else { (0, 1) };
        let edge = |s: &State, i: usize| if i == 0 { s.gutters } else { s.bands };
        let taken: f32 = states.iter().map(|s| edge(s, i)[0] + edge(s, i)[1]).sum();
        let gaps = PANE_GAP * (chart.panes.len() - 1) as f32;
        let free = size[i] - 2.0 * pad - taken - gaps;
        let mut at = pad;
        for (state, pane) in states.iter_mut().zip(&chart.panes) {
            let (along, over) = (edge(state, i), edge(state, j));
            let long = free * share(pane) / shares;
            let (mut min, mut max) = ([0.0; 2], [0.0; 2]);
            min[i] = at + along[0];
            max[i] = min[i] + long;
            min[j] = pad + over[0];
            max[j] = size[j] - pad - over[1];
            at = max[i] + along[1] + PANE_GAP;
            // on whole points, so that the lines of the frame are sharp
            state.area = Rect {
                min: min.map(f32::round),
                max: max.map(f32::round),
            };
            if state
                .area
                .size()
                .iter()
                .any(|s| *s < PANE_MIN || s.is_nan())
            {
                return Err(ChartError::NoRoom);
            }
        }
        Ok(())
    }

    /// The plane of each pane on screen, into the scene.
    fn places(&mut self, chart: &Chart, canvas: &Canvas<'_>) -> Result<(), ChartError> {
        self.scene.panes.clear();
        for (at, pane) in chart.panes.iter().enumerate() {
            let state = &self.states[at];
            let mut rect = state.area;
            let mut sheet = Sheet {
                scene: &mut self.scene,
                taken: &mut self.taken,
                text: &mut self.text,
                canvas,
                pane: at,
                has_fine: self.has_fine,
            };
            let place = match &pane.plane {
                Plane::Xy(xy) => {
                    let no_range = ChartError::NoRange { pane: at };
                    xy_place(chart, at, xy, &state.spans, &rect).ok_or(no_range)?
                }
                Plane::Smith(smith) => sheet.smith_place(smith, &rect).ok_or(ChartError::NoRoom)?,
                Plane::Polar(polar) => {
                    let span = state.spans[UP].ok_or(ChartError::NoRange { pane: at })?;
                    sheet
                        .polar_place(polar, span, &rect)
                        .ok_or(ChartError::NoRoom)?
                }
                Plane::Triangle(triangle) => sheet
                    .triangle_place(triangle, &rect)
                    .ok_or(ChartError::NoRoom)?,
            };
            match &place {
                Place::Smith { center, radius } => {
                    rect = Rect::about(center.map(|v| v as f32), [*radius as f32 * 2.0; 2])
                }
                Place::Polar { center, out, .. } => {
                    rect = Rect::about(center.map(|v| v as f32), [out.len() as f32 * 2.0; 2]);
                }
                Place::Triangle {
                    corners: [a, b, c], ..
                } => {
                    rect = Rect {
                        min: [c[0] as f32, b[1] as f32],
                        max: [a[0] as f32, a[1] as f32],
                    };
                }
                Place::Xy { .. } => {}
            }
            self.scene.panes.push(PaneArea { rect, place });
        }
        Ok(())
    }

    /// The ticks of the axes, and whether their numbers need wider gutters than there are.
    fn grow_gutters(&mut self, chart: &Chart, canvas: &Canvas<'_>) -> bool {
        let mut has_grown = false;
        let half = canvas.font / 2.0;
        let long = canvas.measure.width(LONG_NUMBER, canvas.font);
        for (at, state) in self.states.iter_mut().enumerate() {
            let PaneArea { rect, place } = self.scene.panes[at].clone();
            let up = Room {
                along: Along::Up,
                size: canvas.font,
                within: [rect.min[1] - half, rect.max[1] + half],
                fine: self.has_fine,
                measure: canvas.measure,
                words: canvas.words,
            };
            // a number may reach over the ends of its axis, but not into the next pane's
            let over = state
                .gutters
                .map(|g| (g + PANE_GAP / 2.0).min(canvas.font * 3.0));
            let across = Room {
                along: Along::Across,
                within: [rect.min[0] - over[0], rect.max[0] + over[1]],
                ..up
            };
            let mut need = [0.0f32; 2];
            if let Place::Xy { x, y, right } = &place {
                let axes = [
                    axis_of(chart, at, ACROSS),
                    axis_of(chart, at, UP),
                    axis_of(chart, at, RIGHT),
                ];
                let [Some(ax), Some(ay), ar] = axes else {
                    continue;
                };
                state.ticks[X].update(&Line::named(x, ax), &ax.unit, &across);
                state.ticks[Y].update(&Line::named(y, ay), &ay.unit, &up);
                if let Some((second, line)) = ax
                    .second
                    .as_ref()
                    .and_then(|s| Some((s, Line::second(x, s.relation)?)))
                {
                    state.ticks[ABOVE].update(&line, &second.unit, &across);
                } else {
                    state.ticks[ABOVE].clear();
                }
                if has_numbers(chart, at, UP) {
                    need[0] = widest(&state.ticks[Y]).max(long) + NUMBER_GAP;
                }
                match (right, ar, second_up(chart, at, y)) {
                    (Some(right), Some(axis), _) => {
                        state.ticks[FAR_SIDE].update(&Line::named(right, axis), &axis.unit, &up);
                        need[1] = widest(&state.ticks[FAR_SIDE]).max(long) + NUMBER_GAP;
                    }
                    (_, _, Some((second, line))) => {
                        state.ticks[FAR_SIDE].update(&line, &second.unit, &up);
                        need[1] = widest(&state.ticks[FAR_SIDE]).max(long) + NUMBER_GAP;
                    }
                    _ => state.ticks[FAR_SIDE].clear(),
                }
            }
            let ends = [f64::from(rect.max[1]), f64::from(rect.min[1])];
            if let Some((heat, span)) = heat_of(&chart.panes[at])
                && let Some(colours) = Placed::new(heat.scale, span, ends)
            {
                state.ticks[COLOURS].update(&Line::named(&colours, heat), &heat.unit, &up);
                need[1] +=
                    NUMBER_GAP * 2.0 + BAR + widest(&state.ticks[COLOURS]).max(long) + NUMBER_GAP;
            }
            for (gutter, need) in state.gutters.iter_mut().zip(need) {
                if need > *gutter {
                    // in steps, so that a digit more does not move the pane at once again
                    *gutter = (need / 4.0).ceil() * 4.0;
                    has_grown = true;
                }
            }
        }
        has_grown
    }

    /// The grid, the frame, the numbers and the titles of a pane.
    fn sheet(&mut self, chart: &Chart, canvas: &Canvas<'_>, at: usize) {
        let PaneArea { rect, place } = self.scene.panes[at].clone();
        let state = &mut self.states[at];
        let mut sheet = Sheet {
            scene: &mut self.scene,
            taken: &mut self.taken,
            text: &mut self.text,
            canvas,
            pane: at,
            has_fine: self.has_fine,
        };
        match (&chart.panes[at].plane, &place) {
            (Plane::Xy(_), Place::Xy { y, .. }) => {
                sheet.folds(chart, &place, &rect);
                sheet.xy(chart, state, &rect, second_up(chart, at, y).is_some());
            }
            (Plane::Smith(smith), Place::Smith { center, radius }) => {
                sheet.smith_grid(smith, *center, *radius);
                if smith.reference.is_some() {
                    sheet.text.clear();
                    sheet.text.push('Ω');
                    sheet.title(
                        Edge::Rim,
                        [state.area.min[0], state.area.min[1] + canvas.font / 2.0],
                        0.0,
                    );
                }
            }
            (Plane::Polar(polar), Place::Polar { center, out, .. }) => {
                sheet.polar_grid(polar, *center, out, &mut state.ticks[Y]);
                sheet.titled(&polar.radius.title, state.ticks[Y].unit());
                sheet.title(
                    Edge::Inside,
                    [state.area.min[0], state.area.min[1] + canvas.font / 2.0],
                    0.0,
                );
            }
            (Plane::Triangle(triangle), Place::Triangle { corners, .. }) => {
                sheet.triangle_grid(triangle, *corners, state.area.max[1]);
            }
            _ => {}
        }
        if let Some((heat, _)) = heat_of(&chart.panes[at]) {
            sheet.colours(state, &rect, &heat.title);
        }
    }

    fn marks(&mut self, chart: &Chart, canvas: &Canvas<'_>) {
        let count = chart.panes.iter().map(|p| p.layers.len()).sum();
        self.anchors.clear();
        self.anchors.resize(count, Anchors::default());
        let mut all = self.anchors.iter_mut();
        for (at, pane) in chart.panes.iter().enumerate() {
            for (layer, anchors) in pane.layers.iter().enumerate().zip(all.by_ref()) {
                let ground = Ground {
                    scene: &mut self.scene,
                    taken: &mut self.taken,
                    anchors,
                    scratch: &mut self.scratch,
                    beyond: &mut self.beyond,
                    text: &mut self.text,
                    measure: canvas.measure,
                    pixels: f64::from(canvas.pixels.max(0.1)),
                    font: canvas.font,
                };
                Pen::new(ground, at, layer).draw(layer.1);
            }
        }
    }

    /// The names of points, then those of the layers, where the marks leave room. Where a pane has no room for all,
    /// its upper layers come first.
    fn names(&mut self, chart: &Chart, canvas: &Canvas<'_>) {
        for (at, pane) in chart.panes.iter().enumerate() {
            for (layer, l) in pane.layers.iter().enumerate() {
                if let Mark::Names(names) = &l.mark {
                    for (row, name) in names.iter().enumerate() {
                        self.point_name(canvas, (at, layer, row), l, name);
                    }
                }
            }
        }
        let mut first = 0;
        for (at, pane) in chart.panes.iter().enumerate() {
            let before = (
                self.scene.shapes.len(),
                self.scene.texts.len(),
                self.scene.left_out.len(),
                self.taken.count(),
            );
            if self.layer_names(canvas, (at, pane), first, Order::Upward) {
                first += pane.layers.len();
                continue;
            }
            self.scene.shapes.truncate(before.0);
            self.scene.texts.truncate(before.1);
            self.scene.left_out.truncate(before.2);
            self.taken.back_to(before.3);
            self.layer_names(canvas, (at, pane), first, Order::Downward);
            first += pane.layers.len();
            // in the scene they stand as the layers do
            self.scene.shapes[before.0..].reverse();
            self.scene.left_out[before.2..].reverse();
        }
    }

    /// The names of a pane's layers. Returns whether each found room.
    fn layer_names(
        &mut self,
        canvas: &Canvas<'_>,
        (at, pane): (usize, &Pane),
        first: usize,
        order: Order,
    ) -> bool {
        let within = self.scene.panes[at].rect;
        let count = pane.layers.len();
        let mut is_all = true;
        for i in 0..count {
            let layer = match order {
                Order::Upward => i,
                Order::Downward => count - 1 - i,
            };
            let l = &pane.layers[layer];
            let anchors = &self.anchors[first + layer];
            if !l.look.named || matches!(l.mark, Mark::Names(_) | Mark::Cells { .. }) {
                continue;
            }
            let wanted = Wanted {
                text: &l.name,
                size: canvas.font,
                ink: Ink::Role(l.look.role),
                or: LeftOut {
                    pane: at,
                    part: Part::Name(layer),
                    row: None,
                },
                within,
                about: None,
            };
            if anchors.places().next().is_none() {
                // no point of it is in the pane, though a part of an area may be
                let part = Part::Layer(layer);
                let mut shapes = self.scene.shapes.iter();
                if shapes.any(|s| s.pane == at && s.part == part) {
                    self.scene.left_out.push(wanted.or);
                }
                continue;
            }
            // points lie about their own: a row further off is still theirs, past a line it is another's
            let (mark, rows): (f32, &[f32]) = match l.mark {
                Mark::Points(_) => (l.look.size / 2.0, &[0.0, 1.0]),
                _ => (l.look.width, &[0.0]),
            };
            let off = canvas.font * 0.5 + 4.0 + mark;
            let places = |width: f32| {
                let half = width / 2.0 + 2.0;
                let (lo, hi) = (within.min[0] + half, within.max[0] - half);
                let x = move |x: f32| x.min(hi).max(lo);
                rows.iter().flat_map(move |k| {
                    let off = off + k * canvas.font * 1.2;
                    let over = anchors.places().map(move |[a, y]| [x(a), y - off]);
                    let under = anchors.places().map(move |[a, y]| [x(a), y + off]);
                    over.chain(under)
                })
            };
            let found = place(
                (&mut self.scene, &mut self.taken, canvas.measure),
                &wanted,
                places,
            );
            is_all &= found.is_some() || l.name.is_empty();
        }
        is_all
    }

    /// A name beside its point, further off with a line to it where others are in the way.
    fn point_name(
        &mut self,
        canvas: &Canvas<'_>,
        (pane, layer, row): (usize, usize, usize),
        l: &Layer,
        name: &crate::Name,
    ) {
        let PaneArea { rect, place: plane } = self.scene.panes[pane].clone();
        let [x, y] = name.at;
        let Some(p) = plane
            .px(l.side, [x, y + l.lift])
            .map(|p| p.map(|v| v as f32))
        else {
            return;
        };
        if !rect.holds(p) {
            return;
        }
        let ink = Ink::Role(l.look.role);
        let part = Part::Name(layer);
        let wanted = Wanted {
            text: &name.text,
            size: canvas.font,
            ink,
            or: LeftOut {
                pane,
                part,
                row: Some(row),
            },
            within: rect,
            about: Some(p),
        };
        let step = canvas.font * 1.2;
        let places = |width: f32| {
            let side = width / 2.0 + 5.0;
            (0..6).flat_map(move |k| {
                let up = p[1] - step * (0.8 + k as f32);
                [
                    [p[0], up],
                    [p[0] + side, up],
                    [p[0] - side, up],
                    [p[0] + side + 2.0, p[1] + step * k as f32],
                ]
            })
        };
        let Some(found) = place(
            (&mut self.scene, &mut self.taken, canvas.measure),
            &wanted,
            places,
        ) else {
            return;
        };
        let near = found.near(p);
        let off = (near[0] - p[0]).abs().max((near[1] - p[1]).abs());
        // along a mark it would look like one
        let [passed, steps] = self.taken.passed(p, near);
        if off > canvas.font && passed * 4 <= steps && self.taken.is_open(p, near) {
            let points = self.scene.add_points([p, near]);
            let stroke = Stroke::thin(ink);
            self.scene
                .add(pane, part, Form::Segments { points, stroke });
            self.taken.line(p, near);
        }
    }
}

/// Which layers get their names first.
#[derive(Clone, Copy)]
enum Order {
    /// The lowest.
    Upward,
    /// The uppermost.
    Downward,
}

/// The axes of pane `at` over `rect`.
fn xy_place(
    chart: &Chart,
    at: usize,
    xy: &Xy,
    all: &[Option<Span>; 3],
    rect: &Rect,
) -> Option<Place> {
    let mut spans = [all[ACROSS]?, all[UP]?];
    let axes = [ACROSS, UP].map(|i| axis_of(chart, at, i));
    if is_square(xy, &axes) {
        spans = range::square(spans, rect.size().map(f64::from))?;
    }
    let placed = |axis: Option<&crate::Axis>, span: Span, i: usize| {
        let axis = axis?;
        let (lo, hi) = (f64::from(rect.min[i]), f64::from(rect.max[i]));
        // values grow to the right and up
        let ends = if (i == 0) == axis.reversed {
            [hi, lo]
        } else {
            [lo, hi]
        };
        Placed::folded(axis.scale, span, ends, axis.folds.as_ref())
    };
    Some(Place::Xy {
        x: placed(axes[0], spans[0], 0)?,
        y: placed(axes[1], spans[1], 1)?,
        right: all[RIGHT].and_then(|span| placed(xy.right.as_ref(), span, 1)),
    })
}

/// Whether a step is as long on both axes.
fn is_square(xy: &Xy, axes: &[Option<&Axis>; 2]) -> bool {
    xy.square && axes.iter().flatten().all(|a| range::is_even(a))
}

/// The axis of the colours of a pane's first layer that has them, and the values it shows.
fn heat_of(pane: &Pane) -> Option<(&crate::Axis, Span)> {
    heats(pane).next()
}

/// The axes of the colours of a pane's layers, and the values they show.
pub(crate) fn heats(pane: &Pane) -> impl Iterator<Item = (&crate::Axis, Span)> {
    pane.layers
        .iter()
        .filter_map(|l| match (&l.mark, &l.shades) {
            (Mark::Cells { cells, .. }, _) => Some(cells.heat()),
            (_, Some(shades)) => Some(shades.heat()),
            _ => None,
        })
}

/// The second axis of the axis up, which stands at the right unless another one does.
fn second_up<'a>(
    chart: &'a Chart,
    at: usize,
    y: &'a Placed,
) -> Option<(&'a crate::Second, Line<'a>)> {
    if xy_of(chart, at)?.right.is_some() {
        return None;
    }
    let second = axis_of(chart, at, UP)?.second.as_ref()?;
    Some((second, Line::second(y, second.relation)?))
}

/// Whether the numbers of an axis stand at this pane: once for panes in line that share it.
fn has_numbers(chart: &Chart, at: usize, i: usize) -> bool {
    let shares = |pane: usize| {
        xy_of(chart, pane).is_some_and(|xy| {
            let axis = if i == ACROSS { &xy.x } else { &xy.y };
            *axis == AxisOf::Before
        })
    };
    match (chart.flow, i) {
        // below the last one, and left of the first
        (Flow::Down, ACROSS) => !shares(at + 1),
        (Flow::Across, UP) => !shares(at),
        _ => true,
    }
}

/// The room over and under a pane for its titles and numbers.
fn bands(chart: &Chart, at: usize, row: f32) -> [f32; 2] {
    let Some(xy) = xy_of(chart, at) else {
        let has_title = heat_of(&chart.panes[at]).is_some();
        return [if has_title { row } else { 0.0 }, 0.0];
    };
    let titled = |axis: Option<&crate::Axis>| {
        axis.is_some_and(|a| {
            !a.title.is_empty()
                || !a.unit.symbol().is_empty()
                || !matches!(a.scale, Scale::Linear | Scale::Log | Scale::Names)
        })
    };
    let (x, y) = (axis_of(chart, at, ACROSS), axis_of(chart, at, UP));
    let has_second = x.is_some_and(|x| x.second.is_some()) && has_first(chart, at);
    let is_titled =
        titled(y) || titled(xy.right.as_ref()) || has_second || heat_of(&chart.panes[at]).is_some();
    let rows = f32::from(u8::from(is_titled)) + f32::from(u8::from(has_second));
    let below = if has_numbers(chart, at, ACROSS) {
        // a unit without prefixes may give a power of ten to the title, so its row is always kept
        2.0 * row + NUMBER_DROP
    } else {
        0.0
    };
    let drop = if has_second { NUMBER_DROP } else { 0.0 };
    [rows * row + drop, below]
}

/// Whether the second axis across stands at this pane: over the first of those that share it.
fn has_first(chart: &Chart, at: usize) -> bool {
    chart.flow == Flow::Across || xy_of(chart, at).is_some_and(|xy| xy.x != AxisOf::Before)
}

fn row(canvas: &Canvas<'_>) -> f32 {
    canvas.font * 1.35
}

fn widest(ticks: &Ticks) -> f32 {
    ticks
        .list()
        .iter()
        .map(|t| ticks.width(t))
        .fold(0.0, f32::max)
}

impl Sheet<'_> {
    fn row(&self) -> f32 {
        row(self.canvas)
    }

    /// The size of the numbers of a round grid.
    fn small(&self) -> f32 {
        self.canvas.font * 0.9
    }

    /// Writes the text of the sheet as a number, unless another one is there.
    fn number(&mut self, edge: Edge, at: impl FnOnce(f32, f32) -> [f32; 2]) {
        let size = self.small();
        let width = self.canvas.measure.width(self.text, size);
        let rect = Rect::about(at(width, size), [width, size]);
        if self.taken.is_free(&rect) {
            self.put(Part::Number(edge), rect.middle(), size, width);
        }
    }

    fn put(&mut self, part: Part, at: [f32; 2], size: f32, width: f32) {
        let run = self.scene.add_text(self.text);
        let text = Text {
            at,
            run,
            size,
            width,
            ink: Ink::Text,
            halo: part == Part::Number(Edge::Inside),
        };
        self.taken.text(text.rect());
        self.scene.add(self.pane, part, Form::Text(text));
    }

    /// Makes the text `title, unit`.
    fn titled(&mut self, title: &str, unit: &str) {
        self.text.clear();
        self.text.push_str(title);
        if !title.is_empty() && !unit.is_empty() {
            self.text.push_str(", ");
        }
        self.text.push_str(unit);
    }

    /// Writes the text of the sheet as a title at `at`, which is its left end for a `share` of 0, its right one for 1.
    fn title(&mut self, edge: Edge, at: [f32; 2], share: f32) {
        self.title_in(edge, [at], share);
    }

    /// As [`Self::title`], at the first of `all` that has room.
    fn title_in<const N: usize>(&mut self, edge: Edge, all: [[f32; 2]; N], share: f32) {
        let wanted = Wanted {
            text: self.text,
            size: self.canvas.font,
            ink: Ink::Text,
            or: LeftOut {
                pane: self.pane,
                part: Part::Title(edge),
                row: None,
            },
            within: Rect {
                min: [0.0; 2],
                max: self.canvas.size,
            },
            about: None,
        };
        let places = |width: f32| {
            all.into_iter()
                .map(move |at| [at[0] + width * (0.5 - share), at[1]])
        };
        place(
            (self.scene, self.taken, self.canvas.measure),
            &wanted,
            places,
        );
    }

    /// The lines of the ticks of one weight, across or up through `rect`.
    fn lines(&mut self, ticks: [Option<&Ticks>; 2], weight: Weight, rect: &Rect) {
        let from = self.scene.points.len();
        for (i, ticks) in ticks.into_iter().enumerate() {
            for tick in ticks
                .iter()
                .flat_map(|t| t.list())
                .filter(|t| t.weight == weight)
            {
                let (mut a, mut b) = (rect.min, rect.max);
                (a[i], b[i]) = (tick.at, tick.at);
                self.scene.points.extend([a, b]);
            }
        }
        let points = self.scene.points_since(from);
        if !points.is_empty() {
            let stroke = Stroke::thin(Ink::Grid(weight));
            self.scene.add(
                self.pane,
                Part::Grid(weight),
                Form::Segments { points, stroke },
            );
        }
    }

    /// A band over each folded stretch, with how long it is where its axis has its numbers.
    fn folds(&mut self, chart: &Chart, place: &Place, rect: &Rect) {
        let Place::Xy { x, y, .. } = place else {
            return;
        };
        for (i, placed) in [(ACROSS, x), (UP, y)] {
            let Some(axis) = axis_of(chart, self.pane, i) else {
                continue;
            };
            let is_told = i == UP || has_first(chart, self.pane);
            for (row, [from, to]) in placed.folds().enumerate() {
                let Some((a, b)) = placed.px(from).zip(placed.px(to)) else {
                    continue;
                };
                let mut band = *rect;
                band.min[i] = band.min[i].max(a.min(b) as f32);
                band.max[i] = band.max[i].min(a.max(b) as f32);
                let points = self.scene.add_points([band.min, band.max]);
                let form = Form::Rects {
                    points,
                    ink: Ink::Role(Role::Quiet),
                    strength: 0.25,
                };
                self.scene.add(self.pane, Part::Fold, form);
                if is_told {
                    self.fold_length(axis, (i, row, to - from), &band, rect);
                }
            }
        }
    }

    /// Writes how long a fold is over its band, in the first row that has room.
    fn fold_length(
        &mut self,
        axis: &Axis,
        (i, row, len): (usize, usize, f64),
        band: &Rect,
        rect: &Rect,
    ) {
        self.text.clear();
        match axis.scale {
            Scale::Time(_) => write_duration(self.text, len, self.canvas.words),
            _ => write_alone(self.text, len, &axis.unit, true),
        }
        let size = self.canvas.font * 0.85;
        let wanted = Wanted {
            text: self.text,
            size,
            ink: Ink::Text,
            or: LeftOut {
                pane: self.pane,
                part: Part::Fold,
                row: Some(row),
            },
            within: *rect,
            about: None,
        };
        let step = size * 1.4;
        let places = |width: f32| {
            let half = [width / 2.0 + 2.0, size / 2.0 + 2.0];
            let (lo, hi) = (rect.min[0] + half[0], rect.max[0] - half[0]);
            (0..4).map(move |k| {
                let k = k as f32;
                if i == ACROSS {
                    [
                        band.middle()[0].min(hi).max(lo),
                        rect.min[1] + half[1] + step * k,
                    ]
                } else {
                    [lo + (width + 6.0) * k, band.middle()[1]]
                }
            })
        };
        place(
            (self.scene, self.taken, self.canvas.measure),
            &wanted,
            places,
        );
    }

    fn xy(&mut self, chart: &Chart, state: &State, rect: &Rect, is_second_up: bool) {
        let at = self.pane;
        let ticks = &state.ticks;
        // an axis without a number leaves the lines to the one at the right
        let is_bare = ticks[Y].list().is_empty() && state.spans[RIGHT].is_some();
        let up = if is_bare { FAR_SIDE } else { Y };
        for weight in [Weight::Fine, Weight::Main, Weight::Zero] {
            self.lines([Some(&ticks[X]), Some(&ticks[up])], weight, rect);
        }
        let ([x0, y0], [x1, y1]) = (rect.min, rect.max);
        let points = self
            .scene
            .add_points([[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]]);
        let stroke = Stroke {
            ink: Ink::Frame,
            width: 1.0,
            dash: Dash::Solid,
        };
        self.scene
            .add(at, Part::Frame, Form::Line { points, stroke });
        let row = self.row();
        let title_y = state.area.min[1] - state.bands[0] + row / 2.0;
        if let Some(axis) = axis_of(chart, at, UP) {
            if has_numbers(chart, at, UP) {
                self.numbers(&ticks[Y], Edge::Left, rect.min[0] - NUMBER_GAP);
                self.titled(&axis.title, ticks[Y].unit());
                self.title(Edge::Left, [rect.min[0], title_y], 0.0);
            }
            let right = match &axis.second {
                Some(second) if is_second_up => Some(second.title.as_str()),
                _ => axis_of(chart, at, RIGHT).map(|a| a.title.as_str()),
            };
            if let Some(title) = right {
                self.numbers(&ticks[FAR_SIDE], Edge::Right, rect.max[0] + NUMBER_GAP);
                self.titled(title, ticks[FAR_SIDE].unit());
                self.title(Edge::Right, [rect.max[0], title_y], 1.0);
            }
        }
        let Some(axis) = axis_of(chart, at, ACROSS) else {
            return;
        };
        if has_numbers(chart, at, ACROSS) {
            self.numbers(
                &ticks[X],
                Edge::Below,
                rect.max[1] + row * 0.5 + NUMBER_DROP,
            );
            self.titled(&axis.title, ticks[X].unit());
            self.title(
                Edge::Below,
                [rect.max[0], rect.max[1] + row * 1.5 + NUMBER_DROP],
                1.0,
            );
        }
        if let Some(second) = &axis.second
            && has_first(chart, at)
        {
            self.numbers(
                &ticks[ABOVE],
                Edge::Above,
                rect.min[1] - row * 0.5 - NUMBER_DROP,
            );
            self.titled(&second.title, ticks[ABOVE].unit());
            // beside the title of an axis at the right there is only the middle
            let is_right_free = state.spans[RIGHT].is_none() && !is_second_up && !state.has_heat;
            let (x, share) = if is_right_free {
                (rect.max[0], 1.0)
            } else {
                (rect.middle()[0], 0.5)
            };
            self.title(Edge::Above, [x, title_y], share);
        }
    }

    /// The numbers of an axis on a line at `level`: right of it, left of it, or centred on it.
    fn numbers(&mut self, ticks: &Ticks, edge: Edge, level: f32) {
        let size = self.canvas.font;
        for tick in ticks.list() {
            let Some(text) = ticks.number(tick) else {
                continue;
            };
            let (width, along) = (ticks.width(tick), ticks.middle(tick));
            let at = match edge {
                Edge::Left => [level - width / 2.0, along],
                Edge::Right => [level + width / 2.0, along],
                _ => [along, level],
            };
            self.text.clear();
            self.text.push_str(text);
            self.put(Part::Number(edge), at, size, width);
        }
    }

    /// The bar of the colours at the right, with its numbers.
    fn colours(&mut self, state: &State, rect: &Rect, title: &str) {
        let ticks = &state.ticks[COLOURS];
        let numbers = widest(ticks).max(self.canvas.measure.width(LONG_NUMBER, self.canvas.font))
            + NUMBER_GAP;
        let left = if state.kind[0] {
            state.area.max[0] + state.gutters[1] - numbers - BAR
        } else {
            state.area.max[0] + NUMBER_GAP * 2.0
        };
        let from = self.scene.bytes.len() as u32;
        self.scene.bytes.extend((1..=255u8).rev());
        let bytes = crate::scene::Run {
            from,
            to: from + 255,
        };
        let bar = Rect {
            min: [left, rect.min[1]],
            max: [left + BAR, rect.max[1]],
        };
        let size = [1, 255];
        self.scene.add(
            self.pane,
            Part::Frame,
            Form::Raster {
                rect: bar,
                size,
                bytes,
            },
        );
        self.numbers(ticks, Edge::Right, left + BAR + NUMBER_GAP);
        self.titled(title, ticks.unit());
        let y = state.area.min[1] - state.bands[0] + self.row() / 2.0;
        // a number at the very top is in the way, but not over the bar
        let ends = [state.area.max[0] + state.gutters[1], left + BAR];
        self.title_in(Edge::Right, ends.map(|x| [x, y]), 1.0);
    }
}
