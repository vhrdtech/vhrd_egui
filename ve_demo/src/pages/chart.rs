//! ve_chart_ui's demo: the charts of one bench, with a list that lights a layer or marks a moment (CHART-3).

use egui::Ui;
use ve_chart::{
    Axis, AxisOf, Band, Bins, Cells, Chart, Column, Dash, Error, Flow, Gap, GapWhy, Grow, Layer,
    Look, Mark, Name, Pane, Role, Rule, Scale, Series, Smith, TimeOrigin, Xy,
};
use ve_chart_ui::{ChartView, palette};
use ve_theme::props::Segmented;
use ve_theme::{Tokens, UiExt as _};

/// The width of the list beside the chart.
const LIST_WIDTH: f32 = 170.0;
/// The samples of the supply's trace.
const SAMPLES: usize = 1_000_000;
/// The seconds between two of them.
const STEP_SECS: f64 = 0.01;

/// Which chart the page shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    /// Two gains over frequency, one with a gap.
    #[default]
    Gain,
    /// Counts over jitter with percentiles.
    Jitter,
    /// An antenna on a Smith chart.
    Antenna,
    /// A decay with its fit and the pulls below.
    Fit,
    /// A million samples of a supply beside the histogram of their values.
    Supply,
    /// Errors over supply and temperature.
    Errors,
}

/// Noise that is the same on every run, from -1 to 1.
fn noise(i: usize) -> f64 {
    let mut x = (i as u64).wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (x ^ (x >> 31)) as f64 / u64::MAX as f64 * 2.0 - 1.0
}

fn even(start: f64, step: f64, len: usize) -> Column {
    Column::Even { start, step, len }
}

fn gain() -> Chart {
    let hertz = |i: usize| 10f64.powf(2.0 + 0.05 * i as f64);
    let x: Column = (0..61).map(hertz).collect();
    let of = |corner: f64, gaps: Vec<Gap>| {
        let y = (0..61).map(|i| {
            let f = hertz(i) / corner;
            -10.0 * (1.0 + f * f).log10() + 0.15 * noise(i)
        });
        Series::with_gaps(x.clone(), y.collect::<Column>(), gaps).expect("as many of each")
    };
    let gap = Gap {
        rows: 24..29,
        why: GapWhy::NotRecorded,
    };
    let (before, after) = (of(20e3, vec![gap]), of(3e3, vec![]));
    let dashed = Look::series(1).dash(Dash::Dashed);
    let layers = [
        Layer::new("before", Mark::Line(before.clone()), Look::series(0)),
        Layer::new("before", Mark::Points(before), Look::series(0).unnamed()),
        Layer::new("after", Mark::Line(after.clone()), dashed),
        Layer::new("after", Mark::Points(after), Look::series(1).unnamed()),
        limit("limit", Rule::Y(-3.0), Dash::Dotted).over().movable(),
    ];
    let across = Axis::new("Frequency", "Hz").scale(Scale::Log);
    Chart::new([Pane::new(Xy::new(across, Axis::new("Gain", "dB")), layers)])
}

fn limit(name: &str, rule: Rule, dash: Dash) -> Layer {
    Layer::new(name, Mark::Rule(rule), Look::role(Role::Outline).dash(dash))
}

fn jitter() -> Chart {
    let height = |i: usize| {
        let z = (i as f64 - 36.0) / 9.0;
        (900.0 * (-z * z / 2.0).exp() * (1.0 + 0.1 * noise(i))).floor()
    };
    let bins = Bins::new(
        even(-40e-9, 1e-9, 81),
        (0..80).map(height).collect::<Column>(),
    );
    let allowed = Mark::Region {
        x: Some([-20e-9, 20e-9]),
        y: None,
    };
    let edges = Mark::Bars {
        bins: bins.expect("one more edge than bins"),
        grow: Grow::Up,
    };
    let layers = [
        Layer::new("allowed", allowed, Look::role(Role::Quiet)),
        Layer::new("edges", edges, Look::series(0).unnamed()),
        limit("p50", Rule::X(-4e-9), Dash::Dashed),
        limit("p95", Rule::X(11e-9), Dash::Dashed),
        limit("p99", Rule::X(17e-9), Dash::Dashed),
    ];
    let up = Axis::new("Edges", "counts")
        .whole()
        .scale(Scale::SquareRoot);
    Chart::new([Pane::new(Xy::new(Axis::new("Jitter", "s"), up), layers)])
}

fn antenna() -> Chart {
    let at = |i: usize| {
        let f = 0.8 + 0.4 * i as f64 / 200.0;
        Smith::reflection([0.6 + 0.2 * f, 9.0 * (f - 1.0 / f)])
    };
    let column = |k: usize| (0..201).map(|i| at(i)[k]).collect::<Column>();
    let trace = Series::new(column(0), column(1)).expect("as many of each");
    let names = [(0, "800 MHz"), (100, "1 GHz"), (200, "1.2 GHz")];
    let names = names.map(|(i, text)| Name::new(at(i), text));
    let layers = [
        Layer::new("S11", Mark::Line(trace), Look::series(0)),
        Layer::new("", Mark::Names(names.into()), Look::role(Role::Outline)),
    ];
    Chart::new([Pane::new(Smith::in_ohms(50.0), layers)])
}

fn fit() -> Chart {
    let x = even(0.0, 0.5, 41);
    let model = |i: usize| 40.0 + 960.0 * (-0.5 * i as f64 / 4.2).exp();
    let counts = (0..41).map(|i| {
        let y = model(i);
        (y + noise(i) * y.sqrt() * 1.4).round()
    });
    let measured = Series::new(x.clone(), counts.collect::<Column>()).expect("as many of each");
    let measured = measured.measured(Error::Count).expect("counts are above 0");
    let curve = (0..41).map(model).collect::<Column>();
    let fitted = Series::new(x.clone(), curve).expect("as many of each");
    let pulls = measured.pulls(&fitted).expect("the same x");
    let off = |by: f64| (0..41).map(|i| model(i) * by).collect::<Column>();
    let band = Band::new(x.clone(), off(0.94), off(1.06)).expect("as many of each");
    let up = Axis::new("Rate", "counts").scale(Scale::Log);
    let above = [
        Layer::new("", Mark::Band(band), Look::series(1).unnamed()),
        Layer::new("fit", Mark::Line(fitted), Look::series(1)),
        Layer::new("measured", Mark::Points(measured), Look::series(0)),
    ];
    let below = Layer::new("pull", Mark::Points(pulls), Look::series(0).unnamed());
    Chart::new([
        Pane::new(Xy::new(Axis::new("Time", "s"), up), above).share(3.0),
        Pane::new(Xy::new(AxisOf::Before, Axis::new("Pull", "σ")), [below]),
    ])
}

/// When something happened to the supply, in seconds from its first sample.
const MOMENTS: [(&str, f64); 3] = [
    ("Motor starts", 2_400.0),
    ("Load dropped", 5_100.0),
    ("Fan off", 8_300.0),
];

fn supply() -> Chart {
    // 26 Dec 2026, 10:00 UTC
    let day = Scale::Time(TimeOrigin::Calendar {
        epoch: 1_798_279_200,
    });
    let volts = |i: usize| {
        let t = i as f64 * STEP_SECS;
        let dip = |at: f64, by: f64| {
            if t < at {
                0.0
            } else {
                by * ((at - t) / 180.0).exp()
            }
        };
        3.3 + 0.012 * noise(i) - dip(MOMENTS[0].1, 0.11) + dip(MOMENTS[1].1, 0.07)
    };
    let (low, wide) = (3.15, 0.005);
    let mut counts = vec![0.0; 50];
    let values = (0..SAMPLES).map(|i| {
        let v = volts(i);
        counts[(((v - low) / wide).max(0.0) as usize).min(49)] += 1.0;
        v
    });
    let trace = Series::new(even(0.0, STEP_SECS, SAMPLES), values.collect::<Column>());
    let trace = Mark::Line(trace.expect("as many of each"));
    let bars = Mark::Bars {
        bins: Bins::new(even(low, wide, 51), counts).expect("one more edge than bins"),
        grow: Grow::Right,
    };
    let left = Xy::new(Axis::new("", "").scale(day), Axis::new("Supply", "V"));
    let right = Xy::new(Axis::new("Samples", "counts").whole(), AxisOf::Before);
    Chart::new([
        Pane::new(left, [Layer::new("3V3", trace, Look::series(0))]).share(3.0),
        Pane::new(
            right,
            [Layer::new("samples", bars, Look::series(0).unnamed())],
        ),
    ])
    .flow(Flow::Across)
}

fn errors() -> Chart {
    let (columns, rows) = (12, 8);
    let hill = |i: usize| {
        let (x, y) = ((i % columns) as f64 - 6.5, (i / columns) as f64 - 3.0);
        (200.0 * (-(x * x / 12.0 + y * y / 5.0)).exp()).floor()
    };
    let cells = Cells::new(
        even(1.0, 0.2, columns + 1),
        even(-40.0, 15.0, rows + 1),
        (0..columns * rows).map(hill).collect::<Vec<_>>(),
        Axis::new("Errors", "counts").whole(),
    );
    let mark = Mark::Cells {
        cells: cells.expect("a value a cell"),
        written: true,
    };
    let plane = Xy::new(Axis::new("Supply", "V"), Axis::new("Temperature", "°C"));
    Chart::new([Pane::new(
        plane,
        [Layer::new("errors", mark, Look::series(0))],
    )])
}

impl Shown {
    /// Every chart of the page.
    pub const ALL: [Self; 6] = [
        Self::Gain,
        Self::Jitter,
        Self::Antenna,
        Self::Fit,
        Self::Supply,
        Self::Errors,
    ];

    /// Its chart, made anew.
    pub fn chart(self) -> Chart {
        match self {
            Self::Gain => gain(),
            Self::Jitter => jitter(),
            Self::Antenna => antenna(),
            Self::Fit => fit(),
            Self::Supply => supply(),
            Self::Errors => errors(),
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Gain => "Gain of the filter",
            Self::Jitter => "Jitter of the clock",
            Self::Antenna => "Match of the antenna",
            Self::Fit => "Decay with its fit",
            Self::Supply => "Supply over three hours",
            Self::Errors => "Errors by supply and temperature",
        }
    }
}

/// The page's state.
pub struct Page {
    shown: Shown,
    chart: Chart,
    /// The widget.
    pub view: ChartView,
    /// What was clicked last.
    pub clicked: Option<ve_chart::Hit>,
}

impl Default for Page {
    fn default() -> Self {
        Self::on(Shown::default())
    }
}

impl Page {
    /// The page on one of its charts.
    pub fn on(shown: Shown) -> Self {
        Self {
            shown,
            chart: shown.chart(),
            view: ChartView::new(("chart", shown.title())).title(shown.title()),
            clicked: None,
        }
    }

    /// The chart it shows.
    pub fn chart(&self) -> &Chart {
        &self.chart
    }

    /// Draws the page.
    pub fn ui(&mut self, ui: &mut Ui) {
        let mut shown = self.shown;
        ui.horizontal(|ui| {
            Segmented::new(&mut shown)
                .id_salt("chart-shown")
                .item(
                    Shown::Gain,
                    "Lines",
                    "Two gains over frequency, one with a gap",
                )
                .item(
                    Shown::Jitter,
                    "Histogram",
                    "Counts over jitter with percentiles",
                )
                .item(Shown::Antenna, "Smith chart", "The match of an antenna")
                .item(
                    Shown::Fit,
                    "Fit",
                    "A decay with its fit, and the pulls below",
                )
                .item(
                    Shown::Supply,
                    "Million samples",
                    "A trace beside the histogram of its values",
                )
                .item(
                    Shown::Errors,
                    "Heat map",
                    "Errors by supply and temperature",
                )
                .show(ui);
            let copy = ui.button("Copy as SVG").on_hover_text(
                "Puts the chart as it is shown on the clipboard, as an SVG document",
            );
            if copy.clicked() {
                ui.ctx()
                    .copy_text(self.view.to_svg(&palette(&Tokens::of_ui(ui))));
            }
        });
        if shown != self.shown {
            *self = Self::on(shown);
        }
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(LIST_WIDTH);
                self.list(ui);
            });
            ui.vertical(|ui| {
                let r = self.view.show(ui, &self.chart);
                self.clicked = r.clicked.or(self.clicked);
                if let Some(moved) = r.moved {
                    let layer = &mut self.chart.panes[moved.pane].layers[moved.layer];
                    layer.mark = Mark::Rule(Rule::Y(moved.value));
                }
            });
        });
    }

    /// The moments of the supply, or the layers: pointing at one shows it on the chart.
    fn list(&mut self, ui: &mut Ui) {
        ui.muted_label("Point at a name to find it");
        if self.shown == Shown::Supply {
            let mut at = None;
            for (name, secs) in MOMENTS {
                let r = ui
                    .selectable_label(false, name)
                    .on_hover_text("Marks this moment on the chart");
                at = at.or(r.hovered().then_some(secs));
            }
            self.view.link_x(at);
            return;
        }
        let mut lit = None;
        for (p, pane) in self.chart.panes.iter().enumerate() {
            for (l, layer) in pane.layers.iter().enumerate() {
                // points on their line go by the name of the line
                let is_again = pane.layers[..l].iter().any(|b| b.name == layer.name);
                if layer.name.is_empty() || is_again {
                    continue;
                }
                let r = ui
                    .selectable_label(false, &layer.name)
                    .on_hover_text("Lets it stand out on the chart");
                lit = lit.or(r.hovered().then_some([p, l]));
            }
        }
        self.view.highlight(lit);
    }
}

impl crate::pages::Page for Page {
    fn ui(&mut self, ui: &mut Ui) {
        Page::ui(self, ui);
    }
}
