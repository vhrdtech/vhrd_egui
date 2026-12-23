//! The lasso: a layer over every window of the app on which the person draws around what they mean.

use std::sync::Arc;

use egui::{
    Align2, Color32, Context, CursorIcon, Event, FontId, Id, Key, LayerId, Order, PointerButton,
    Pos2, RawInput, Rect, Shape, Stroke, Ui, Vec2, ViewportId, pos2,
};

/// The most points an outline keeps; a longer one is thinned out.
pub const POINTS_MAX: usize = 512;

/// How far around the drawn line still counts as inside, in points: a line drawn along a trace picks the trace.
pub const MARGIN: f32 = 8.0;

/// The least distance between two points of an outline, in points.
const STEP: f32 = 3.0;

/// A line shorter than this, in points, is a click: it gives the lasso up.
const LENGTH_MIN: f32 = 12.0;

/// The closed line a lasso drew, in points of its window.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// The window it was drawn in.
    pub window: ViewportId,
    points: Arc<[Pos2]>,
}

/// The plugin: draws the layer in every window while armed.
#[derive(Default)]
struct Lasso {
    /// What the layer says while armed; `None`: not armed.
    hint: Option<String>,
    /// The window the line is being drawn in, while the button is down.
    window: Option<ViewportId>,
    line: Vec<Pos2>,
    drawn: Option<Outline>,
}

/// Lets the person draw one lasso, in any window of the app. `hint` stands at the top of each window meanwhile.
/// Esc or a click without a drag gives it up. The keyboard focus stays where it is.
pub fn arm_lasso(ctx: &Context, hint: impl Into<String>) {
    if ctx.with_plugin(|_: &mut Lasso| ()).is_none() {
        ctx.add_plugin(Lasso::default());
    }
    let hint = hint.into();
    ctx.with_plugin(|lasso: &mut Lasso| {
        *lasso = Lasso {
            hint: Some(hint),
            ..Lasso::default()
        };
    });
    repaint_all(ctx);
}

/// Gives the lasso up.
pub fn cancel_lasso(ctx: &Context) {
    ctx.with_plugin(|lasso: &mut Lasso| *lasso = Lasso::default());
    repaint_all(ctx);
}

/// Whether the person can draw a lasso now.
pub fn lasso_armed(ctx: &Context) -> bool {
    ctx.with_plugin(|lasso: &mut Lasso| lasso.hint.is_some())
        .unwrap_or(false)
}

/// The lasso the person just finished, once. Its line is off the screen already, so [`crate::take`] right after
/// it gives the window without it.
pub fn lasso_drawn(ctx: &Context) -> Option<Outline> {
    ctx.with_plugin(|lasso: &mut Lasso| lasso.drawn.take())
        .flatten()
}

fn repaint_all(ctx: &Context) {
    let windows = ctx.input(|i| i.raw.viewports.clone());
    repaint(ctx, windows.keys());
}

fn repaint<'a>(ctx: &Context, windows: impl Iterator<Item = &'a ViewportId>) {
    for window in windows {
        ctx.request_repaint_of(*window);
    }
    ctx.request_repaint();
}

impl egui::Plugin for Lasso {
    fn debug_name(&self) -> &'static str {
        "ve_picture::Lasso"
    }

    /// Before any widget sees it: nothing under the lasso is hovered, clicked, scrolled or closed by drawing it, so
    /// an open menu stays open, and a terminal in focus does not get the Esc.
    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        if self.hint.is_none() {
            return;
        }
        let window = input.viewport_id;
        input.events.retain(|event| self.is_for_app(window, event));
        if self.hint.is_none() {
            // the frame without the line, for the picture
            repaint(ctx, input.viewports.keys());
        }
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let Some(hint) = &self.hint else {
            return;
        };
        let ctx = ui.ctx();
        ctx.set_cursor_icon(CursorIcon::Crosshair);
        // Painted without a widget: egui calls every plugin when a widget is under the pointer, this one too, and
        // it is locked here.
        let layer = LayerId::new(Order::Tooltip, Id::new("ve_picture::lasso"));
        let painter = ctx.layer_painter(layer);
        if self.line.is_empty() {
            paint_hint(ui, &painter, hint);
        } else if self.window == Some(ctx.viewport_id()) {
            let accent = ui.visuals().selection.stroke.color;
            painter.add(dashes(&self.line, Stroke::new(2.0, accent), false));
        }
    }
}

impl Lasso {
    /// Takes `event` for the lasso; whether the app gets it instead.
    fn is_for_app(&mut self, window: ViewportId, event: &Event) -> bool {
        if self.hint.is_none() {
            return true;
        }
        match event {
            Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            } => *self = Self::default(),
            Event::PointerMoved(at) if self.window == Some(window) => push(&mut self.line, *at),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } => {
                self.window = Some(window);
                self.line = vec![*pos];
            }
            // a button that was down before the lasso came is let go in the app
            Event::PointerButton { pressed: false, .. } if self.window.is_none() => return true,
            Event::PointerButton {
                button: PointerButton::Primary,
                pressed: false,
                ..
            } => {
                let line = std::mem::take(&mut self.line);
                *self = Self {
                    drawn: Outline::new(window, &line),
                    ..Self::default()
                };
            }
            Event::PointerMoved(_)
            | Event::PointerButton { .. }
            | Event::MouseMoved(_)
            | Event::MouseWheel { .. }
            | Event::Touch { .. }
            | Event::Zoom(_) => {}
            _ => return true,
        }
        false
    }
}

fn paint_hint(ui: &Ui, painter: &egui::Painter, hint: &str) {
    let screen = ui.ctx().content_rect();
    let visuals = ui.visuals();
    let galley = painter.layout_no_wrap(
        hint.to_owned(),
        FontId::proportional(14.0),
        visuals.strong_text_color(),
    );
    let at = pos2(screen.center().x, screen.min.y + 48.0);
    let rect = Align2::CENTER_CENTER.anchor_size(at, galley.size());
    painter.rect(
        rect.expand2(Vec2::new(12.0, 8.0)),
        6.0,
        visuals.window_fill,
        visuals.window_stroke,
        egui::StrokeKind::Outside,
    );
    painter.galley(rect.min, galley, visuals.strong_text_color());
}

/// Adds `at`, and thins the line out when it is full.
fn push(line: &mut Vec<Pos2>, at: Pos2) {
    if line.last().is_some_and(|last| last.distance(at) < STEP) {
        return;
    }
    if line.len() >= POINTS_MAX {
        let mut keep = false;
        line.retain(|_| {
            keep = !keep;
            keep
        });
    }
    line.push(at);
}

/// The line in dashes, on a dark one so it shows on any ground; `closed` joins its ends.
pub(crate) fn dashes(line: &[Pos2], stroke: Stroke, closed: bool) -> Shape {
    if line.len() < 2 {
        return Shape::Noop;
    }
    let mut line = line.to_vec();
    if closed {
        line.extend(line.first().copied());
    }
    let shade = Color32::from_black_alpha(stroke.color.a() / 2);
    let mut shapes = Shape::dashed_line(&line, stroke, 6.0, 4.0);
    shapes.insert(0, Shape::line(line, Stroke::new(stroke.width + 2.0, shade)));
    Shape::Vec(shapes)
}

impl Outline {
    /// The outline of `line` in `window`; `None` for one too short to mean anything.
    pub fn new(window: ViewportId, line: &[Pos2]) -> Option<Self> {
        let length: f32 = line.windows(2).map(|p| p[0].distance(p[1])).sum();
        if length < LENGTH_MIN || !length.is_finite() {
            return None;
        }
        let mut points = Vec::new();
        for at in line {
            push(&mut points, *at);
        }
        Some(Self {
            window,
            points: points.into(),
        })
    }

    /// The points of the line; it closes from the last to the first.
    pub fn points(&self) -> &[Pos2] {
        &self.points
    }

    /// The rectangle around it, with [`MARGIN`].
    pub fn bounds(&self) -> Rect {
        Rect::from_points(&self.points).expand(MARGIN)
    }

    /// Whether `at` is inside it or within [`MARGIN`] of its line.
    pub fn contains(&self, at: Pos2) -> bool {
        self.winds(at)
            || self
                .drawn_lines()
                .any(|[a, b]| distance(at, a, b) <= MARGIN)
    }

    /// Whether any of `rect` is inside it.
    pub fn touches(&self, rect: Rect) -> bool {
        let near = rect.expand(MARGIN);
        let crosses = self
            .closed_lines()
            .any(|[a, b]| near.intersects_segment(a, b));
        crosses || self.winds(rect.center())
    }

    /// The lines the person drew, without the one that closes it.
    fn drawn_lines(&self) -> impl Iterator<Item = [Pos2; 2]> + '_ {
        self.points.windows(2).map(|p| [p[0], p[1]])
    }

    fn closed_lines(&self) -> impl Iterator<Item = [Pos2; 2]> + '_ {
        let ends = self
            .points
            .last()
            .copied()
            .zip(self.points.first().copied());
        self.drawn_lines().chain(ends.map(|(a, b)| [a, b]))
    }

    /// Whether the closed line goes around `at`; a line that crosses itself keeps what is inside both loops.
    fn winds(&self, at: Pos2) -> bool {
        self.crossings(at.y)
            .into_iter()
            .filter(|(x, _)| *x > at.x)
            .map(|(_, turn)| turn)
            .sum::<i32>()
            != 0
    }

    /// Where the closed line crosses the height `y`, and whether going down (1) or up (-1).
    fn crossings(&self, y: f32) -> Vec<(f32, i32)> {
        self.closed_lines()
            .filter(|[a, b]| (a.y <= y) != (b.y <= y))
            .map(|[a, b]| {
                let x = a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x);
                (x, if a.y < b.y { 1 } else { -1 })
            })
            .collect()
    }

    /// For each pixel of a picture, row by row, whether its centre is inside. `origin` is its first corner and
    /// `step` a pixel's size, in points.
    pub(crate) fn raster(&self, [w, h]: [usize; 2], origin: Pos2, step: Vec2) -> Vec<bool> {
        let mut inside = Vec::with_capacity(w * h);
        #[expect(clippy::cast_precision_loss, reason = "pixels of a picture")]
        let centre = |i: usize, from: f32, step: f32| from + (i as f32 + 0.5) * step;
        for row in 0..h {
            let y = centre(row, origin.y, step.y);
            let crossings = self.crossings(y);
            // only the lines near this row, so a pixel looks at a few
            let near: Vec<[Pos2; 2]> = self
                .drawn_lines()
                .filter(|[a, b]| a.y.min(b.y) - MARGIN <= y && y <= a.y.max(b.y) + MARGIN)
                .collect();
            inside.extend((0..w).map(|column| {
                let at = pos2(centre(column, origin.x, step.x), y);
                let turns: i32 = crossings
                    .iter()
                    .filter(|(x, _)| *x > at.x)
                    .map(|(_, turn)| turn)
                    .sum();
                turns != 0 || near.iter().any(|[a, b]| distance(at, *a, *b) <= MARGIN)
            }));
        }
        inside
    }
}

/// How far `at` is from the line between `a` and `b`.
fn distance(at: Pos2, a: Pos2, b: Pos2) -> f32 {
    let along = b - a;
    let share = (at - a).dot(along) / along.length_sq().max(f32::EPSILON);
    at.distance(a + share.clamp(0.0, 1.0) * along)
}
trait Crosses {
    fn intersects_segment(&self, a: Pos2, b: Pos2) -> bool;
}

impl Crosses for Rect {
    /// Whether any of the line between `a` and `b` is in the rectangle: what is left of it after cutting it at
    /// each side.
    fn intersects_segment(&self, a: Pos2, b: Pos2) -> bool {
        let along = b - a;
        let (mut from, mut to) = (0.0_f32, 1.0_f32);
        for axis in 0..2 {
            let (low, high) = (self.min[axis] - a[axis], self.max[axis] - a[axis]);
            if along[axis].abs() < f32::EPSILON {
                if low > 0.0 || high < 0.0 {
                    return false;
                }
                continue;
            }
            let (one, other) = (low / along[axis], high / along[axis]);
            from = from.max(one.min(other));
            to = to.min(one.max(other));
        }
        from <= to
    }
}
