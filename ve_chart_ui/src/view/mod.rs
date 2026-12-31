//! [`ChartView`]: the widget.

mod axes;
mod input;
mod overlay;
mod steer;

use std::borrow::Cow;

use egui::{
    Id, Modifiers, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, vec2,
};
use ve_chart::{
    AxisSide, Canvas, Chart, ChartError, Hit, Layout, NameRoom, Palette, Rgb, Scene, StripKeys,
    View, WheelKeys, Words, svg,
};
use ve_i18n::t;
use ve_theme::Tokens;
use ve_theme::icons::ph;
use ve_theme::menu::{IconButton, Picture};

pub use axes::AxisSpot;

use crate::card::Card;
use crate::colours::{paint, palette};
use crate::fonts::add_raised_minus;
use crate::motion::Motion;
use crate::painter::{ChartPainter, Fonts, Paint};

/// The size of the font, in points.
const FONT: f32 = 12.0;
/// The least size of a chart that has more room to ask for.
const SIZE_MIN: Vec2 = vec2(120.0, 80.0);

/// The side of a picture on a button, in points.
const ICON: f32 = 16.0;

/// What a drag over the marks does. The middle and the right button always move the chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drag {
    /// Draws a box, and shows what is in it.
    #[default]
    Zoom,
    /// Draws a box and only tells the app, [`ChartResponse::boxed`], which may choose what is in it.
    Choose,
    /// Moves the chart. With Shift it draws a box as [`Self::Choose`] does.
    Pan,
}

/// A box a person drew.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boxed {
    /// Its pane.
    pub pane: usize,
    /// From where to where across, as the axis counts.
    pub x: [f64; 2],
    /// From where to where up, on the axis at the left.
    pub y: [f64; 2],
    /// Where it is on screen.
    pub rect: Rect,
    /// Whether it adds to what is chosen: Ctrl, or Cmd on a Mac, was held when it was begun.
    pub adds: bool,
}

/// A layer that a person moves, one that is [`movable`](ve_chart::Layer::movable). The app gives the chart its new
/// place; until then it stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    /// Its pane.
    pub pane: usize,
    /// Its layer.
    pub layer: usize,
    /// The value it is moved to, on its axis and without the layer's lift.
    pub value: f64,
    /// Whether it was let go.
    pub is_done: bool,
}

/// What an app adds to a chart while it is drawn.
pub trait Dress {
    /// Changes the card of a mark before it shows, and says what a click on it does.
    fn card(&mut self, hit: &Hit, card: &mut Card) {
        let _ = (hit, card);
    }

    /// Paints on the ground, under the grid and the marks. The corner of `scene` is at `origin`.
    fn under(&mut self, painter: &Painter, scene: &Scene, origin: Pos2) {
        let _ = (painter, scene, origin);
    }
}

/// Cards alone.
struct Cards<F>(F);

impl<F: FnMut(&Hit, &mut Card)> Dress for Cards<F> {
    fn card(&mut self, hit: &Hit, card: &mut Card) {
        (self.0)(hit, card);
    }
}

/// What a person did with a chart in this frame.
#[derive(Debug)]
pub struct ChartResponse {
    /// The response of the marks and axes.
    pub response: Response,
    /// The mark that is read, by the pointer or the keyboard.
    pub reading: Option<Hit>,
    /// The mark that was clicked, or chosen with Enter.
    pub clicked: Option<Hit>,
    /// The box that was drawn.
    pub boxed: Option<Boxed>,
    /// The layer that is moved.
    pub moved: Option<Moved>,
    /// The pane the pointer is in and the values there, on the axis at the left, whether or not a mark is near.
    pub pointer: Option<(usize, [f64; 2])>,
    /// Whether another part of the chart shows than before.
    pub has_moved: bool,
    /// Why the chart could not be drawn.
    pub error: Option<ChartError>,
}

/// A chart on screen: what is zoomed, read and pinned. Keep it from frame to frame, one for each chart.
pub struct ChartView {
    /// What sets it apart from the widgets around it.
    salt: Id,
    /// Its own among all widgets, in the place it was shown in last.
    id: Id,
    title: String,
    name: String,
    keys: (WheelKeys, StripKeys),
    does_wheel_move_up: bool,
    /// The axes that the wheel and the keyboard zoom.
    zooms: &'static [AxisSide],
    drag: Drag,
    /// The one way a box is drawn, whole the other way.
    box_along: Option<AxisSide>,
    heat: Option<Cow<'static, [Rgb]>>,
    has_controls: bool,
    view: View,
    layout: Layout,
    /// Where the chart's corner was on screen.
    origin: Pos2,
    name_room: NameRoom,
    tags: axes::Tags,
    painter: ChartPainter,
    words: (Words, Option<u64>),
    reading: Option<Read>,
    held: Option<Held>,
    /// The keys held when a button was pressed last: a drag shows only once the pointer moved, maybe without them.
    pressed_with: Modifiers,
    pins: Vec<Hit>,
    link_x: Option<f64>,
    lit: Option<[usize; 2]>,
    /// That layer, and those of its pane that go by its name.
    all_lit: Vec<[usize; 2]>,
    has_moved: bool,
    /// What a device asks of the next frame.
    motion: Option<Motion>,
}

#[derive(Clone, Copy)]
struct Read {
    hit: Hit,
    by_keys: bool,
    /// When the pointer came to rest on a mark.
    since: f64,
}

/// What the pointer holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    /// The chart in a pane.
    Pane(usize),
    /// A box, begun at a place on screen.
    Box { from: Pos2, pane: usize, adds: bool },
    /// The numbers of an axis.
    Axis(usize, AxisSide),
    /// A rule, by its pane and layer, as far from the pointer as it was taken.
    Rule { at: [usize; 2], off: f32 },
}

/// What a frame knows of its chart: the chart, and where its corner is.
#[derive(Clone, Copy)]
struct Frame<'a> {
    chart: &'a Chart,
    rect: Rect,
}

impl Frame<'_> {
    fn to_chart(self, p: Pos2) -> [f32; 2] {
        (p - self.rect.min).into()
    }

    fn to_screen(self, p: [f32; 2]) -> Pos2 {
        self.rect.min + Vec2::from(p)
    }

    fn rect_of(self, r: &ve_chart::Rect) -> Rect {
        Rect::from_min_max(self.to_screen(r.min), self.to_screen(r.max))
    }
}

impl ChartView {
    /// A view called `id`, which is its own among the widgets around it.
    pub fn new(id: impl std::hash::Hash + std::fmt::Debug) -> Self {
        let id = Id::unique(id);
        Self {
            salt: id,
            id,
            title: String::new(),
            name: String::new(),
            keys: Default::default(),
            does_wheel_move_up: false,
            zooms: &AxisSide::ALL,
            drag: Drag::default(),
            box_along: None,
            heat: None,
            has_controls: true,
            view: View::default(),
            layout: Layout::new(),
            origin: Pos2::ZERO,
            name_room: NameRoom::default(),
            tags: axes::Tags::default(),
            painter: ChartPainter::default(),
            words: (Words::default(), None),
            reading: None,
            held: None,
            pressed_with: Modifiers::NONE,
            pins: Vec::new(),
            link_x: None,
            lit: None,
            all_lit: Vec::new(),
            has_moved: false,
            motion: None,
        }
    }

    /// With `title` over it.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Says what it is to a reader who cannot see it, where no title stands over it.
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    /// Without the row of buttons, for a small chart or one whose app has the buttons elsewhere.
    #[must_use]
    pub fn without_controls(mut self) -> Self {
        self.has_controls = false;
        self
    }

    /// With the wheel keys of the app: over the marks, and over the numbers of an axis.
    #[must_use]
    pub fn wheel_keys(mut self, keys: WheelKeys, strips: StripKeys) -> Self {
        self.set_wheel_keys(keys, strips);
        self
    }

    /// Takes other wheel keys, once a person changed them.
    pub fn set_wheel_keys(&mut self, keys: WheelKeys, strips: StripKeys) {
        self.keys = (keys, strips);
    }

    /// Whether the wheel alone moves the chart up and down. Without it that turn belongs to the page around the chart.
    /// An app sets it while a part of the height is shown.
    pub fn set_wheel_moves_up(&mut self, moves: bool) {
        self.does_wheel_move_up = moves;
    }

    /// With the axes that a zoom over the marks changes, by the wheel or a key: a curve over a long time is zoomed across
    /// alone. Every axis is still zoomed over its own numbers. Without it, all of them.
    #[must_use]
    pub fn zooms(mut self, sides: &'static [AxisSide]) -> Self {
        self.zooms = sides;
        self
    }

    /// With what a drag does.
    #[must_use]
    pub fn on_drag(mut self, drag: Drag) -> Self {
        self.drag = drag;
        self
    }

    /// With a box that has ends on the axis `side` alone and is whole the other way: a choice of bins, a stretch of time.
    #[must_use]
    pub fn box_along(mut self, side: AxisSide) -> Self {
        self.box_along = Some(side);
        self
    }

    /// Draws cells and shades in `heat`, from the faintest value to the strongest, evenly; `None` for the theme's.
    pub fn set_heat(&mut self, heat: Option<impl Into<Cow<'static, [Rgb]>>>) {
        self.heat = heat.map(Into::into);
    }

    /// The colours it is drawn in under a theme.
    pub fn colours(&self, tokens: &Tokens) -> Palette {
        let mut colours = palette(tokens);
        if let Some(heat) = &self.heat {
            colours.heat.clone_from(heat);
        }
        colours
    }

    /// The part that is shown.
    pub fn view(&self) -> &View {
        &self.view
    }

    /// Shows another part, or what an app has saved.
    pub fn set_view(&mut self, view: View) {
        self.view = view;
    }

    /// Marks the value `x` of the first pane's axis across: a moment that is pointed at elsewhere. `None` for none.
    pub fn link_x(&mut self, x: Option<f64>) {
        self.link_x = x;
    }

    /// Lets a layer stand out, by its pane and its number, with those of its name: a line and its points. `None` for all
    /// alike.
    pub fn highlight(&mut self, layer: Option<[usize; 2]>) {
        self.lit = layer;
    }

    /// The marks whose cards are pinned.
    pub fn pins(&self) -> &[Hit] {
        &self.pins
    }

    /// Whether a person draws a box over it now.
    pub fn is_boxing(&self) -> bool {
        matches!(self.held, Some(Held::Box { .. }))
    }

    /// Finds the marks that are read and pinned again in a chart whose rows were made anew: `to` gives each its place
    /// there. One without a row stays at its values, one that `to` has nothing for is dropped.
    pub fn follow(&mut self, to: impl Fn(&Hit) -> Option<Hit>) {
        self.pins = self.pins.iter().filter_map(&to).collect();
        self.reading = self
            .reading
            .and_then(|read| to(&read.hit).map(|hit| Read { hit, ..read }));
    }

    /// The laid out chart of the last frame.
    pub fn scene(&self) -> &ve_chart::Scene {
        self.layout.scene()
    }

    /// The chart as it was shown last, as an SVG document in the colours of `palette`.
    pub fn to_svg(&self, palette: &ve_chart::Palette) -> String {
        svg(self.layout.scene(), palette, &self.title)
    }

    /// Shows `chart` in the room there is.
    pub fn show(&mut self, ui: &mut Ui, chart: &Chart) -> ChartResponse {
        self.show_with(ui, chart, |_, _| {})
    }

    /// As [`Self::show`]. `fill` changes the card of a mark before it shows, and says what a click on it does.
    pub fn show_with(
        &mut self,
        ui: &mut Ui,
        chart: &Chart,
        fill: impl FnMut(&Hit, &mut Card),
    ) -> ChartResponse {
        self.show_dressed(ui, chart, &mut Cards(fill))
    }

    /// As [`Self::show`], with what `dress` adds.
    pub fn show_dressed(
        &mut self,
        ui: &mut Ui,
        chart: &Chart,
        dress: &mut impl Dress,
    ) -> ChartResponse {
        self.has_moved = false;
        add_raised_minus(ui.ctx());
        self.id = self.id_in(ui);
        self.translate();
        if self.has_controls || !self.title.is_empty() {
            self.header(ui, chart);
        }
        let (_, rect) = ui.allocate_space(ui.available_size().max(SIZE_MIN));
        // whole points keep the lines of the grid on whole pixels
        let rect = Rect::from_min_max(rect.min.ceil(), rect.max.floor());
        let response = ui.interact(rect, self.id, Sense::click_and_drag());
        self.origin = rect.min;
        let frame = Frame { chart, rect };
        let (boxed, moved) = self.point(ui, &response, frame);
        let is_chosen = self.press(ui, &response, chart);
        let tokens = Tokens::of_ui(ui);
        let colours = self.colours(&tokens);
        ui.painter()
            .rect_filled(rect, 0.0, paint(colours.ground, 1.0));
        let fonts = Fonts(ui.ctx());
        let canvas = Canvas {
            view: &self.view,
            name_room: self.name_room,
            ..canvas(rect, &fonts, &self.words.0)
        };
        let error = self.layout.update(chart, &canvas).err();
        if let Some(error) = error {
            self.reading = None;
            ui.put(rect.shrink(8.0), egui::Label::new(problem(error)));
        } else {
            self.settle(ui, &response, frame);
            self.point_axes(&response, frame);
            self.light(chart);
            let how = Paint {
                palette: &colours,
                lit: &self.all_lit,
            };
            self.painter
                .build(ui.ctx(), self.layout.scene(), how, rect.min);
            let clipped = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            dress.under(&clipped, self.layout.scene(), rect.min);
            let is_covered = |r: Rect| self.tagged().iter().any(|(t, _)| t.intersects(r));
            self.painter.show_but(&clipped, is_covered);
            self.overlays(&clipped, &tokens, frame);
            self.paint_tags(&clipped, &tokens);
            self.whole_name(&response, frame);
            self.cards(ui, frame, &mut |hit, card| dress.card(hit, card));
        }
        if ve_theme::shows_focus(&response) {
            let ring = Stroke::new(tokens.stroke.medium, tokens.colors.focus);
            ui.painter()
                .rect_stroke(rect, tokens.radius.s, ring, StrokeKind::Inside);
        }
        let reading = self.reading.map(|r| r.hit);
        self.describe(ui, &response, chart, &mut |hit, card| dress.card(hit, card));
        let pointer = response
            .hover_pos()
            .and_then(|p| self.values_at(frame.to_chart(p)));
        let is_click = response.clicked() && !response.double_clicked();
        let clicked = reading.filter(|_| is_click || is_chosen);
        ChartResponse {
            reading,
            clicked,
            boxed,
            moved,
            pointer,
            has_moved: self.has_moved,
            error,
            response,
        }
    }

    /// The id of the marks and axes when it is shown in `ui`, that of [`ChartResponse::response`].
    pub fn id_in(&self, ui: &Ui) -> Id {
        ui.unique_id().with(self.salt)
    }

    /// Which layers stand out.
    fn light(&mut self, chart: &Chart) {
        self.all_lit.clear();
        let Some([pane, layer]) = self.lit else {
            return;
        };
        let layers = chart.panes.get(pane).map_or(&[][..], |p| &p.layers);
        let Some(name) = layers.get(layer).map(|l| &l.name) else {
            return;
        };
        let is_it = |i: usize| i == layer || (!name.is_empty() && layers[i].name == *name);
        let all = (0..layers.len()).filter(|i| is_it(*i));
        self.all_lit.extend(all.map(|i| [pane, i]));
    }

    /// The title and the buttons.
    fn header(&mut self, ui: &mut Ui, chart: &Chart) {
        ui.horizontal(|ui| {
            if !self.title.is_empty() {
                let color = Tokens::of_ui(ui).colors.title;
                ui.label(egui::RichText::new(&self.title).color(color).strong());
            }
            if !self.has_controls {
                return;
            }
            let row = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(row, |ui| {
                let picture = |icon: &'static str| Picture::icon(icon, Vec2::splat(ICON));
                let off = if self.is_always_whole() {
                    Some(t!("whole.fixed"))
                } else {
                    self.view.is_whole().then(|| t!("whole.off"))
                };
                let whole = IconButton::new(picture(ph::CORNERS_OUT), t!("whole"))
                    .tooltip(t!("whole.tooltip"))
                    .disabled_because(off);
                if ui.add(whole).clicked() {
                    self.view.show_whole();
                    self.has_moved = true;
                }
                let is_fine = self.view.fine_lines.unwrap_or(chart.fine_lines);
                let grid = IconButton::new(picture(ph::GRID_NINE), t!("grid"))
                    .on(is_fine)
                    .tooltip(t!("grid.tooltip"));
                if ui.add(grid).clicked() {
                    self.view.fine_lines = Some(!is_fine);
                }
            });
        });
    }

    /// The chart's own words, in the language in use.
    fn translate(&mut self) {
        let generation = Some(ve_i18n::generation());
        if self.words.1 == generation {
            return;
        }
        let mut words = Words {
            days: t!("days"),
            hours_minutes: t!("hours-minutes"),
            hours_minutes_seconds: t!("hours-minutes-seconds"),
            minutes_seconds: t!("minutes-seconds"),
            ..Words::default()
        };
        let months = t!("months");
        for (month, name) in words.months.iter_mut().zip(months.split_whitespace()) {
            name.clone_into(month);
        }
        self.words = (words, generation);
    }
}

/// What a chart in `rect` is laid out on, whole.
fn canvas<'a>(rect: Rect, fonts: &'a Fonts<'a>, words: &'a Words) -> Canvas<'a> {
    Canvas {
        font: FONT,
        pixels: fonts.0.pixels_per_point(),
        measure: fonts,
        ..Canvas::new(rect.size().into(), words)
    }
}

/// Why a chart is not there, and what helps.
fn problem(error: ChartError) -> String {
    match error {
        ChartError::NoPane => t!("error-no-pane"),
        ChartError::NoAxisBefore { pane } => t!("error-no-axis-before", pane = pane + 1),
        ChartError::NoRange { pane } => t!("error-no-range", pane = pane + 1),
        ChartError::NoRightAxis { pane, layer } => {
            t!("error-no-right-axis", pane = pane + 1, layer = layer + 1)
        }
        ChartError::NoRoom => t!("error-no-room"),
        other => t!("error-other", why = other.to_string()),
    }
}
