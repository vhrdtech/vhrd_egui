//! What a mark says: its name, its value and what else is there.

use egui::{RichText, Stroke, Ui};
use ve_chart::{
    AxisSide, Chart, GapWhy, Hit, Layer, Mark, Plane, Reading, Side, Smith, Unit, Words, read,
};
use ve_i18n::t;
use ve_theme::{Tokens, number_font};

/// How many rows a card has that is not pinned.
pub(crate) const ROWS_MAX: usize = 3;
/// How wide a card gets, in points.
const WIDTH: f32 = 302.0;

/// What the card at a mark says. An app changes it or adds to it before it shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    /// What the mark is: the name of its layer.
    pub title: String,
    /// Its value.
    pub value: String,
    /// What else there is, a name and a value each. The first three show, all of them once the card is pinned.
    pub rows: Vec<(String, String)>,
    /// What a click does now, if the app does something.
    pub click: Option<String>,
}

impl Card {
    /// What `chart` itself knows of the mark at `hit`.
    pub fn of(chart: &Chart, hit: &Hit, words: &Words) -> Self {
        let mut card = Self::default();
        let Some(pane) = chart.panes.get(hit.pane) else {
            return card;
        };
        let Some(layer) = pane.layers.get(hit.layer) else {
            return card;
        };
        card.title.clone_from(&layer.name);
        let [x, y] = hit.values;
        match &pane.plane {
            Plane::Xy(_) => card.fill_xy(chart, hit, layer, words),
            Plane::Smith(smith) => {
                let (unit, by) = match smith.reference {
                    Some(ohms) => (Unit::new("Ω"), ohms),
                    None => (Unit::none(), 1.0),
                };
                let [r, i] = Smith::impedance([x, y]).map(|v| unit.text(v * by));
                card.value.clone_from(&r);
                card.row(t!("card-reactance"), i);
                card.row(t!("card-reflection"), Unit::none().text(x.hypot(y)));
            }
            Plane::Polar(polar) => {
                card.value = polar.radius.text(y, words);
                let angle = Unit::none().text(x * polar.angle.degrees());
                card.row(t!("card-angle"), format!("{angle}°"));
            }
            Plane::Triangle(triangle) => {
                let parts = [x, y, triangle.whole - x - y];
                for (name, part) in triangle.corners.iter().zip(parts) {
                    card.row(name.clone(), Unit::none().text(part));
                }
            }
            _ => {}
        }
        card.fill_mark(layer, hit, words);
        card
    }

    fn row(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.rows.push((name.into(), value.into()));
    }

    fn fill_xy(&mut self, chart: &Chart, hit: &Hit, layer: &Layer, words: &Words) {
        let Some(across) = chart.axis(hit.pane, AxisSide::Across) else {
            return;
        };
        let up = |layer: &Layer| {
            chart.axis(
                hit.pane,
                match layer.side {
                    Side::Left => AxisSide::Up,
                    Side::Right => AxisSide::Right,
                },
            )
        };
        let Some(axis) = up(layer) else { return };
        let [x, y] = hit.values;
        let (own, along) = if let Mark::Bars {
            grow: ve_chart::Grow::Right,
            ..
        } = &layer.mark
        {
            ((across, x), (axis, y))
        } else {
            ((axis, y), (across, x))
        };
        if let (Mark::Cells { cells, .. }, Some(row)) = (&layer.mark, hit.row) {
            let columns = cells.size()[0].max(1);
            let value = cells.value(row % columns, row / columns);
            if value.is_finite() {
                self.value = cells.heat().0.text(value, words);
            }
            self.row(across.title.clone(), across.text(x, words));
            self.row(axis.title.clone(), axis.text(y, words));
            return;
        }
        self.value = own.0.text(own.1, words);
        self.row(along.0.title.clone(), along.0.text(along.1, words));
        if let (Mark::Points(s) | Mark::Line(s), Some(row)) = (&layer.mark, hit.row)
            && let Some(error) = &s.errors()[1]
        {
            let [under, over] = error.at(row, y);
            if under.is_finite() && over.is_finite() {
                let ends = [y - under, y + over].map(|v| axis.text(v, words));
                self.row(
                    t!("card-error"),
                    t!(
                        "card-from-to",
                        from = ends[0].as_str(),
                        to = ends[1].as_str()
                    ),
                );
            }
        }
        // the points on a line go by its name, and say the same
        let layers = &chart.panes[hit.pane].layers;
        let is_said = |i: usize, other: &Layer| {
            let mut before = layers[..i].iter().map(|l| &l.name);
            other.name == layer.name || before.any(|name| *name == other.name)
        };
        for (_, other) in layers
            .iter()
            .enumerate()
            .filter(|(i, other)| !is_said(*i, other))
        {
            let Some(axis) = up(other) else { continue };
            match read(other, x) {
                Some(Reading::Point { values, .. }) if is_near(chart, hit, values[0], other) => {
                    self.row(other.name.clone(), axis.text(values[1], words));
                }
                Some(Reading::Gap(why)) => self.row(other.name.clone(), gap(why)),
                _ => {}
            }
        }
    }

    /// The value behind a colour, and the text of a name.
    fn fill_mark(&mut self, layer: &Layer, hit: &Hit, words: &Words) {
        match (&layer.mark, &layer.shades, hit.row) {
            (_, Some(shades), Some(row)) => {
                let (axis, _) = shades.heat();
                let value = shades.value(row);
                if value.is_finite() {
                    let at = 1.min(self.rows.len());
                    self.rows
                        .insert(at, (axis.title.clone(), axis.text(value, words)));
                }
            }
            (Mark::Names(names), _, Some(row)) => {
                if let Some(name) = names.get(row) {
                    self.title.clone_from(&name.text);
                }
            }
            _ => {}
        }
    }

    /// All of it on one line, for a reader who cannot see it.
    pub fn text(&self) -> String {
        let own = (!self.value.is_empty()).then(|| self.value.clone());
        let rows = self
            .rows
            .iter()
            .map(|(name, value)| format!("{name} {value}"));
        let said: Vec<_> = own.into_iter().chain(rows).collect();
        format!("{}: {}", self.title, said.join(", "))
    }

    /// Draws it, whole or as a card at the pointer.
    pub(crate) fn ui(&self, ui: &mut Ui, is_pinned: bool) {
        let tokens = Tokens::of_ui(ui);
        let (ink, soft) = (tokens.colors.text, tokens.colors.text_muted);
        let font = number_font(ui.ctx(), tokens.type_scale.body.size);
        ui.set_max_width(WIDTH);
        ui.spacing_mut().item_spacing.y = 2.0;
        let shown = if is_pinned {
            self.rows.len()
        } else {
            ROWS_MAX.min(self.rows.len())
        };
        let table = egui::Grid::new("card")
            .num_columns(2)
            .spacing([14.0, 2.0])
            .show(ui, |ui| {
                ui.label(RichText::new(&self.title).color(ink).strong());
                ui.label(RichText::new(&self.value).font(font.clone()).color(ink));
                ui.end_row();
                for (name, value) in &self.rows[..shown] {
                    ui.label(RichText::new(name).color(soft));
                    ui.label(RichText::new(value).font(font.clone()).color(ink));
                    ui.end_row();
                }
            });
        if is_pinned {
            return;
        }
        let rest = self.rows.len() - shown;
        let foot = if rest > 0 {
            t!("card-pin-more", n = rest)
        } else {
            t!("card-pin")
        };
        ui.add_space(4.0);
        let hair = Stroke::new(tokens.stroke.thin, tokens.colors.line);
        let across = table.response.rect.x_range();
        ui.painter().hline(across, ui.cursor().top(), hair);
        ui.add_space(4.0);
        if let Some(click) = &self.click {
            ui.label(RichText::new(click).small().color(soft));
        }
        ui.label(RichText::new(foot).small().color(soft));
    }
}

/// Whether the value of another layer at `x` says something about the mark: a sparse layer's nearest point may be far.
fn is_near(chart: &Chart, hit: &Hit, x: f64, other: &Layer) -> bool {
    /// The most rows of the mark's own layer between them.
    const STEP: f64 = 1.0;
    let from = hit.values[0];
    if x == from {
        return true;
    }
    let step = |layer: &Layer| {
        let (Mark::Line(s) | Mark::Points(s) | Mark::Sticks(s) | Mark::Area(s)) = &layer.mark
        else {
            return f64::INFINITY;
        };
        let [extent, _] = s.extent();
        (extent.hi - extent.lo) / s.len().max(2) as f64
    };
    let own = chart.panes[hit.pane]
        .layers
        .get(hit.layer)
        .map_or(0.0, step);
    (x - from).abs() <= STEP * own.max(step(other)) || matches!(other.mark, Mark::Bars { .. })
}

fn gap(why: GapWhy) -> String {
    match why {
        GapWhy::NotRecorded => t!("gap-not-recorded"),
        GapWhy::NotTrusted => t!("gap-not-trusted"),
        GapWhy::LeftOut => t!("gap-left-out"),
    }
}
