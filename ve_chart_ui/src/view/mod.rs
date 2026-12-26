//! [`ChartView`]: the widget.

mod input;
mod overlay;

use egui::{Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};
use ve_chart::{Canvas, Chart, ChartError, Hit, Layout, View, Words, svg};
use ve_i18n::t;
use ve_theme::Tokens;
use ve_theme::icons::ph;
use ve_theme::menu::{IconButton, Picture};

use crate::card::Card;
use crate::colours::{paint, palette};
use crate::gestures::{Gestures, Wheel};
use crate::painter::{ChartPainter, Fonts, Paint};

/// The size of the font, in points.
const FONT: f32 = 12.0;
/// The least size of a chart that has more room to ask for.
const SIZE_MIN: Vec2 = vec2(120.0, 80.0);

/// The side of a picture on a button, in points.
const ICON: f32 = 16.0;

/// What a drag over the marks does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxDoes {
    /// Shows what is in the box.
    #[default]
    Zoom,
    /// Only tells the app, [`ChartResponse::boxed`], which may choose what is in it.
    Choose,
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
    /// Whether another part of the chart shows than before.
    pub has_moved: bool,
    /// Why the chart could not be drawn.
    pub error: Option<ChartError>,
}

/// A chart on screen: what is zoomed, read and pinned. Keep it from frame to frame, one for each chart.
pub struct ChartView {
    id: Id,
    title: String,
    gestures: Gestures,
    drag: BoxDoes,
    has_controls: bool,
    view: View,
    layout: Layout,
    painter: ChartPainter,
    words: (Words, Option<u64>),
    wheel: Wheel,
    reading: Option<Read>,
    /// Where a box was begun, on screen, and its pane.
    boxing: Option<(Pos2, usize)>,
    panning: Option<usize>,
    pins: Vec<Hit>,
    link_x: Option<f64>,
    lit: Option<[usize; 2]>,
    /// That layer, and those of its pane that go by its name.
    all_lit: Vec<[usize; 2]>,
    has_moved: bool,
}

#[derive(Clone, Copy)]
struct Read {
    hit: Hit,
    by_keys: bool,
    /// When the pointer came to rest on a mark.
    since: f64,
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
        Self {
            id: Id::new(id),
            title: String::new(),
            gestures: Gestures::default(),
            drag: BoxDoes::default(),
            has_controls: true,
            view: View::default(),
            layout: Layout::new(),
            painter: ChartPainter::default(),
            words: (Words::default(), None),
            wheel: Wheel::default(),
            reading: None,
            boxing: None,
            panning: None,
            pins: Vec::new(),
            link_x: None,
            lit: None,
            all_lit: Vec::new(),
            has_moved: false,
        }
    }

    /// With `title` over it.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Without the row of buttons, for a small chart or one whose app has the buttons elsewhere.
    #[must_use]
    pub fn without_controls(mut self) -> Self {
        self.has_controls = false;
        self
    }

    /// With the wheel keys of the app.
    #[must_use]
    pub fn gestures(mut self, gestures: Gestures) -> Self {
        self.set_gestures(gestures);
        self
    }

    /// Takes other wheel keys, once a person changed them.
    pub fn set_gestures(&mut self, gestures: Gestures) {
        self.gestures = gestures;
    }

    /// With what a drag does.
    #[must_use]
    pub fn on_drag(mut self, drag: BoxDoes) -> Self {
        self.drag = drag;
        self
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
        mut fill: impl FnMut(&Hit, &mut Card),
    ) -> ChartResponse {
        self.has_moved = false;
        self.translate();
        if self.has_controls || !self.title.is_empty() {
            self.header(ui, chart);
        }
        let (_, rect) = ui.allocate_space(ui.available_size().max(SIZE_MIN));
        // whole points keep the lines of the grid on whole pixels
        let rect = Rect::from_min_max(rect.min.ceil(), rect.max.floor());
        let response = ui.interact(rect, self.id, Sense::click_and_drag());
        let frame = Frame { chart, rect };
        let boxed = self.point(ui, &response, frame);
        let is_chosen = self.press(ui, &response, chart);
        let tokens = Tokens::of_ui(ui);
        let colours = palette(&tokens);
        ui.painter()
            .rect_filled(rect, 0.0, paint(colours.ground, 1.0));
        let canvas = Canvas {
            font: FONT,
            pixels: ui.ctx().pixels_per_point(),
            measure: &Fonts(ui.ctx()),
            view: &self.view,
            ..Canvas::new(rect.size().into(), &self.words.0)
        };
        let error = self.layout.update(chart, &canvas).err();
        if let Some(error) = error {
            self.reading = None;
            ui.put(rect.shrink(8.0), egui::Label::new(problem(error)));
        } else {
            self.settle(ui, &response, frame);
            self.light(chart);
            let how = Paint {
                palette: &colours,
                lit: &self.all_lit,
            };
            self.painter
                .build(ui.ctx(), self.layout.scene(), how, rect.min);
            let clipped = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            self.painter.show(&clipped);
            self.overlays(&clipped, &tokens, frame);
            self.cards(ui, frame, &mut fill);
        }
        if ve_theme::shows_focus(&response) {
            let ring = Stroke::new(tokens.stroke.medium, tokens.colors.focus);
            ui.painter()
                .rect_stroke(rect, tokens.radius.s, ring, StrokeKind::Inside);
        }
        let reading = self.reading.map(|r| r.hit);
        self.describe(ui, &response, chart, &mut fill);
        let is_click = response.clicked() && !response.double_clicked();
        let clicked = reading.filter(|_| is_click || is_chosen);
        ChartResponse {
            reading,
            clicked,
            boxed,
            has_moved: self.has_moved,
            error,
            response,
        }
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
                let whole = IconButton::new(picture(ph::CORNERS_OUT), t!("whole"))
                    .tooltip(t!("whole.tooltip"))
                    .disabled_because(self.view.is_whole().then(|| t!("whole.off")));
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
