//! What the parts of a window hold, told by the widgets themselves while they draw.
//!
//! A widget calls [`tell`] with its rectangle, what it holds and a closure. The closure runs only in a pass that
//! answers a question of [`ask_about`]; in every other pass a call is one push into a list. The list is also what
//! [`crate::Blank`] goes by.

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

use egui::{Context, Id, LayerId, Pos2, Rect, Ui, UiStack, ViewportId, emath::TSTransform};

use crate::blank;
use crate::shot::clip;
use crate::{ASKED_MAX, PictureError, WAIT_SECS};

/// The most calls of [`tell`] a window keeps per pass. With more of them nothing in it counts as told.
pub const SPOTS_MAX: usize = 1024;

/// The most widgets that answer one question; the rest is counted ([`Answers::left_out`]).
pub const ANSWERS_MAX: usize = 64;

/// The most named fields of a [`Told`]; the rest is counted ([`Told::fields_left_out`]).
pub const FIELDS_MAX: usize = 32;

/// The most columns of [`Cells`]; further ones are cut off and counted ([`Cells::columns_left_out`]).
pub const COLUMNS_MAX: usize = 32;

/// The most rows of [`Cells`]; the rest is counted ([`Cells::rows_left_out`]).
pub const ROWS_MAX: usize = 200;

/// The most points a [`Region`]'s path keeps; a longer one is thinned out.
pub const REGION_POINTS_MAX: usize = 1024;

/// What a widget shows, by how private it is. A widget that told nothing counts as [`Self::Terminal`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Holds {
    /// The app's own words and controls: nothing of the person's.
    Plain,
    /// Data the person recorded or opened.
    Recorded,
    /// A terminal's text, or anything else that may hold what nobody expects.
    Terminal,
}

/// An area of a window: a rectangle or a path, in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Region(Form);

#[derive(Clone, Debug, PartialEq)]
enum Form {
    Rect(Rect),
    Closed(Arc<[Pos2]>),
    Open(Arc<[Pos2]>),
}

/// What a widget tells of an area over it. Its texts are data, whoever wrote them; each is cut at
/// [`crate::TEXT_MAX`] characters.
#[derive(Clone, Debug, Default)]
pub struct Told {
    kind: String,
    title: String,
    line: String,
    fields: Vec<(String, String)>,
    fields_left_out: usize,
    cells: Option<Cells>,
    value: Option<Arc<dyn Any + Send + Sync>>,
}

/// The cells of a table in an area. Every row has as many cells as there are columns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cells {
    columns: Vec<String>,
    columns_left_out: usize,
    rows: Vec<Vec<String>>,
    rows_left_out: usize,
}

/// One widget's answer to a question.
#[derive(Clone, Debug)]
pub struct Answer {
    pub told: Told,
    pub holds: Holds,
    /// Its visible rectangle, in points of the window.
    pub rect: Rect,
}

/// What the widgets in an area told, in the order they were drawn.
#[derive(Clone, Debug, Default)]
pub struct Answers {
    pub list: Vec<Answer>,
    /// How many more widgets the area touches ([`ANSWERS_MAX`]).
    pub left_out: usize,
}

/// A question asked with [`ask_about`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Question(u64);

/// A call of [`tell`], in the coordinates of its layer.
#[derive(Clone)]
pub(crate) struct Spot {
    pub rect: Rect,
    pub layer: LayerId,
    pub holds: Holds,
    ui: Arc<UiStack>,
}

/// The calls of [`tell`] in one pass of a window.
#[derive(Clone, Default)]
pub(crate) struct Spots {
    pass: u64,
    pub list: Vec<Spot>,
    /// There were more than [`SPOTS_MAX`].
    pub is_over: bool,
}

struct Asked {
    question: Question,
    window: ViewportId,
    region: Region,
    since: f64,
    /// The window's pass while it was asked: only a later one answers, since that one was drawn in part already.
    asked_in: u64,
    /// The pass the answers are from.
    pass: u64,
    answers: Vec<(LayerId, Answer)>,
    left_out: usize,
    is_done: bool,
}

/// The plugin: the spots of each window's running pass, and the open questions.
#[derive(Default)]
struct Register {
    spots: HashMap<ViewportId, Spots>,
    next: u64,
    asked: Vec<Asked>,
}

/// Tells that `rect` of `ui` is drawn in this pass and what it holds.
///
/// It speaks for all of `rect` on its layer. A call for a smaller rectangle inside it, from the same `Ui` or one
/// within, speaks for itself, whichever call comes first. Where two others overlap, both hold.
///
/// `answer` runs only when an area that touches `rect` is asked about. It gets the area in the coordinates of `ui`
/// and gives `None` when the widget has nothing to say of it.
pub fn tell(ui: &Ui, rect: Rect, holds: Holds, answer: impl Fn(&Region) -> Option<Told>) {
    let clip = ui.clip_rect();
    // a rectangle that is no number may be anywhere: on the safe side
    let (rect, holds) = if rect.any_nan() {
        (clip, Holds::Terminal)
    } else {
        (rect.intersect(clip), holds)
    };
    if !rect.is_positive() || !ui.is_visible() {
        return;
    }
    let ctx = ui.ctx();
    let window = ctx.viewport_id();
    let pass = ctx.cumulative_pass_nr();
    let spot = Spot {
        rect,
        layer: ui.layer_id(),
        holds,
        ui: Arc::clone(ui.stack()),
    };
    install(ctx);
    let regions = ctx.with_plugin(|register: &mut Register| {
        register.push(window, pass, spot);
        register.regions(window, pass)
    });
    // the closure is the widget's own code: nothing is locked while it runs
    for (question, region) in regions.unwrap_or_default() {
        let to_global = ctx
            .layer_transform_to_global(ui.layer_id())
            .unwrap_or_default();
        let region = region.moved(to_global.inverse());
        if !region.touches(rect) {
            continue;
        }
        let Some(told) = answer(&region) else {
            continue;
        };
        let answer = Answer {
            told,
            holds,
            rect: to_global * rect,
        };
        ctx.with_plugin(|register: &mut Register| {
            register.answer(question, pass, ui.layer_id(), answer);
        });
    }
}

/// Asks the widgets of `window` what `region`, in points of the window, holds. They answer in its next whole pass:
/// call [`told`] every frame until it gives the answers or a reason.
///
/// A hidden window stays hidden: then the answer is [`PictureError::Late`].
pub fn ask_about(
    ctx: &Context,
    window: ViewportId,
    region: Region,
) -> Result<Question, PictureError> {
    install(ctx);
    let now = ctx.input(|i| i.time);
    let asked_in = ctx.cumulative_pass_nr_for(window);
    let question = ctx
        .with_plugin(|register: &mut Register| {
            // nobody came for these
            register.asked.retain(|a| now - a.since <= WAIT_SECS);
            if register.asked.len() >= ASKED_MAX {
                return None;
            }
            register.next += 1;
            let question = Question(register.next);
            register.asked.push(Asked {
                question,
                window,
                region,
                since: now,
                asked_in,
                pass: asked_in,
                answers: Vec::new(),
                left_out: 0,
                is_done: false,
            });
            Some(question)
        })
        .flatten();
    ctx.request_repaint_of(window);
    question.ok_or(PictureError::Busy)
}

/// What the widgets told of the area of `question`, or why there is nothing; `None` while the window has not drawn
/// yet. An answer is given once.
///
/// A widget that lies wholly under something opaque there is not in it.
pub fn told(ctx: &Context, question: Question) -> Option<Result<Answers, PictureError>> {
    let now = ctx.input(|i| i.time);
    let (window, answers) = ctx
        .with_plugin(|register: &mut Register| {
            let at = register.asked.iter().position(|a| a.question == question)?;
            let asked = &register.asked[at];
            let window = asked.window;
            if asked.is_done {
                let asked = register.asked.remove(at);
                let answers = Answers {
                    list: asked.answers.into_iter().map(|(_, a)| a).collect(),
                    left_out: asked.left_out,
                };
                return Some((window, Some(Ok(answers))));
            }
            let is_late = now - asked.since > WAIT_SECS;
            if is_late {
                register.asked.remove(at);
            }
            Some((window, is_late.then_some(Err(PictureError::Late))))
        })
        .flatten()
        .unwrap_or((ViewportId::ROOT, Some(Err(PictureError::Late))));
    if answers.is_none() {
        ctx.request_repaint_of(window);
        ctx.request_repaint();
    }
    answers
}

/// What was told in the pass of the current window that is running.
pub(crate) fn spots(ctx: &Context) -> Spots {
    let (window, pass) = (ctx.viewport_id(), ctx.cumulative_pass_nr());
    ctx.with_plugin(|register: &mut Register| register.spots.get(&window).cloned())
        .flatten()
        .filter(|spots| spots.pass == pass)
        .unwrap_or_default()
}

fn install(ctx: &Context) {
    if ctx.with_plugin(|_: &mut Register| ()).is_none() {
        ctx.add_plugin(Register::default());
    }
}

impl Register {
    fn push(&mut self, window: ViewportId, pass: u64, spot: Spot) {
        let spots = self.spots.entry(window).or_default();
        if spots.pass != pass {
            spots.pass = pass;
            spots.list.clear();
            spots.is_over = false;
        }
        if spots.list.len() < SPOTS_MAX {
            spots.list.push(spot);
        } else {
            spots.is_over = true;
        }
    }

    /// The areas `window` is asked about in `pass`.
    fn regions(&self, window: ViewportId, pass: u64) -> Vec<(Question, Region)> {
        self.asked
            .iter()
            .filter(|a| a.is_open(window, pass))
            .map(|a| (a.question, a.region.clone()))
            .collect()
    }

    fn answer(&mut self, question: Question, pass: u64, layer: LayerId, answer: Answer) {
        let Some(asked) = self.asked.iter_mut().find(|a| a.question == question) else {
            return;
        };
        asked.start(pass);
        if asked.answers.len() < ANSWERS_MAX {
            asked.answers.push((layer, answer));
        } else {
            asked.left_out += 1;
        }
    }
}

impl Asked {
    fn is_open(&self, window: ViewportId, pass: u64) -> bool {
        self.window == window && !self.is_done && pass > self.asked_in
    }

    /// Forgets the answers of a pass that egui threw away.
    fn start(&mut self, pass: u64) {
        if self.pass != pass {
            self.pass = pass;
            self.answers.clear();
            self.left_out = 0;
        }
    }
}

impl egui::Plugin for Register {
    fn debug_name(&self) -> &'static str {
        "ve_picture::Register"
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        let (window, pass) = (ctx.viewport_id(), ctx.cumulative_pass_nr());
        if self.spots.len() > 1 {
            let windows = ctx.input(|i| i.raw.viewports.clone());
            self.spots
                .retain(|id, _| *id == window || windows.contains_key(id));
        }
        if !self.asked.iter().any(|a| a.is_open(window, pass)) || ctx.will_discard() {
            return;
        }
        let covers = blank::covers(ctx);
        for asked in &mut self.asked {
            if !asked.is_open(window, pass) {
                continue;
            }
            asked.start(pass);
            let bounds = asked.region.bounds();
            asked.answers.retain(|(layer, answer)| {
                let seen = answer.rect.intersect(bounds);
                !blank::is_under(&covers, *layer, seen)
            });
            asked.is_done = true;
        }
    }
}

impl Spot {
    /// Whether it speaks for itself inside `outer`.
    pub(crate) fn is_in(&self, outer: &Self) -> bool {
        self.layer == outer.layer
            && outer.rect.contains_rect(self.rect)
            && outer.rect != self.rect
            && self.has_parent(outer.ui.id)
    }

    fn has_parent(&self, ui: Id) -> bool {
        self.ui.iter().any(|parent| parent.id == ui)
    }
}

impl Region {
    /// A rectangle, whichever corner comes first.
    pub fn rect(rect: Rect) -> Self {
        Self(Form::Rect(Rect::from_two_pos(rect.min, rect.max)))
    }

    /// What a line goes around; it closes from the last point to the first.
    pub fn closed(points: &[Pos2]) -> Self {
        Self(Form::Closed(thinned(points)))
    }

    /// What a line touches.
    pub fn open(points: &[Pos2]) -> Self {
        Self(Form::Open(thinned(points)))
    }

    /// The rectangle around it.
    pub fn bounds(&self) -> Rect {
        match &self.0 {
            Form::Rect(rect) => *rect,
            Form::Closed(points) | Form::Open(points) => Rect::from_points(points),
        }
    }

    /// Whether any of `rect` is in it, or on its line.
    pub fn touches(&self, rect: Rect) -> bool {
        match &self.0 {
            Form::Rect(own) => own.intersects(rect),
            Form::Open(points) => crosses(points, rect),
            Form::Closed(points) => {
                let ends = points.last().copied().zip(points.first().copied());
                crosses(points, rect)
                    || ends.is_some_and(|(a, b)| is_cut(rect, a, b))
                    || goes_around(points, rect.center())
            }
        }
    }

    fn moved(&self, by: TSTransform) -> Self {
        let path = |points: &[Pos2]| points.iter().map(|at| by * *at).collect();
        Self(match &self.0 {
            Form::Rect(rect) => Form::Rect(by * *rect),
            Form::Closed(points) => Form::Closed(path(points)),
            Form::Open(points) => Form::Open(path(points)),
        })
    }
}

fn thinned(points: &[Pos2]) -> Arc<[Pos2]> {
    let step = points.len().div_ceil(REGION_POINTS_MAX).max(1);
    points
        .iter()
        .step_by(step)
        .filter(|at| at.is_finite())
        .copied()
        .collect()
}

fn crosses(points: &[Pos2], rect: Rect) -> bool {
    points.iter().any(|at| rect.contains(*at))
        || points.windows(2).any(|p| is_cut(rect, p[0], p[1]))
}

/// Whether any of the line from `a` to `b` is in `rect`: what is left of it after cutting it at each side.
fn is_cut(rect: Rect, a: Pos2, b: Pos2) -> bool {
    let along = b - a;
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    for axis in 0..2 {
        let (low, high) = (rect.min[axis] - a[axis], rect.max[axis] - a[axis]);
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

/// Whether the closed line goes around `at`; a line that crosses itself keeps what is inside both loops.
fn goes_around(points: &[Pos2], at: Pos2) -> bool {
    let next = points.iter().cycle().skip(1);
    let turns: i32 = points
        .iter()
        .zip(next)
        .filter(|(a, b)| (a.y <= at.y) != (b.y <= at.y))
        .filter(|(a, b)| a.x + (at.y - a.y) / (b.y - a.y) * (b.x - a.x) > at.x)
        .map(|(a, b)| if a.y < b.y { 1 } else { -1 })
        .sum();
    turns != 0
}

impl Told {
    /// `kind` is what the widget is, as `event table`; `title` is its name on the screen.
    pub fn new(kind: impl AsRef<str>, title: impl AsRef<str>) -> Self {
        Self {
            kind: clip(kind.as_ref()),
            title: clip(title.as_ref()),
            ..Self::default()
        }
    }

    /// What the area holds in one line, as `3 rows, 2 columns`.
    #[must_use]
    pub fn with_line(mut self, line: impl AsRef<str>) -> Self {
        self.line = clip(line.as_ref());
        self
    }

    /// Adds a named field; over [`FIELDS_MAX`] it is only counted.
    #[must_use]
    pub fn with_field(mut self, name: impl AsRef<str>, value: impl AsRef<str>) -> Self {
        if self.fields.len() < FIELDS_MAX {
            let field = (clip(name.as_ref()), clip(value.as_ref()));
            self.fields.push(field);
        } else {
            self.fields_left_out += 1;
        }
        self
    }

    /// The cells of a table in the area.
    #[must_use]
    pub fn with_cells(mut self, cells: Cells) -> Self {
        self.cells = Some(cells);
        self
    }

    /// A value of the app's own type, for the app to take out with [`Self::value`].
    #[must_use]
    pub fn with_value(mut self, value: impl Any + Send + Sync) -> Self {
        self.value = Some(Arc::new(value));
        self
    }

    pub fn kind(&self) -> &str {
        &self.kind
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn line(&self) -> &str {
        &self.line
    }

    /// Names and values, in the order they were added.
    pub fn fields(&self) -> &[(String, String)] {
        &self.fields
    }

    pub fn fields_left_out(&self) -> usize {
        self.fields_left_out
    }

    pub fn cells(&self) -> Option<&Cells> {
        self.cells.as_ref()
    }

    /// The app's own value; `None` when there is none or it is of another type.
    pub fn value<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.value.as_ref()?.downcast_ref()
    }
}

impl Cells {
    /// No rows yet, under these column names.
    pub fn new<T: AsRef<str>>(columns: impl IntoIterator<Item = T>) -> Self {
        let mut columns = columns.into_iter();
        let kept = columns.by_ref().take(COLUMNS_MAX);
        Self {
            columns: kept.map(|name| clip(name.as_ref())).collect(),
            columns_left_out: columns.count(),
            ..Self::default()
        }
    }

    /// Adds a row; over [`ROWS_MAX`] it is only counted. A cell without a column is dropped, a missing one is empty.
    pub fn push<T: AsRef<str>>(&mut self, row: impl IntoIterator<Item = T>) {
        if self.is_full() {
            self.rows_left_out += 1;
            return;
        }
        let cells = row.into_iter().map(|cell| clip(cell.as_ref()));
        let padded = cells.chain(std::iter::repeat_with(String::new));
        self.rows.push(padded.take(self.columns.len()).collect());
    }

    /// Whether a further row is only counted: a widget can stop there and tell the rest with [`Self::leave_out`].
    pub fn is_full(&self) -> bool {
        self.rows.len() >= ROWS_MAX
    }

    /// Counts `rows` that are in the area and not in here.
    pub fn leave_out(&mut self, rows: usize) {
        self.rows_left_out = self.rows_left_out.saturating_add(rows);
    }

    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    pub fn columns_left_out(&self) -> usize {
        self.columns_left_out
    }

    pub fn rows(&self) -> &[Vec<String>] {
        &self.rows
    }

    pub fn rows_left_out(&self) -> usize {
        self.rows_left_out
    }
}
