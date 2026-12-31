//! The tiles page (WID-14): the `ve_app` shell's own tiles of widgets in the centre, each tile with the frame
//! header as its tab bar. Three small widgets fill them: a load meter (`ve_dash::Meter`), a wave
//! (`ve_dash::Sparkline`) and a circuit board in 3D ([`Board`]), each with an LED, an ⓘ and three sizes. Each
//! belongs to a project, picked in its body: while widgets of both projects are open, each tab carries a band in
//! its project's colour (CHR-64).
//!
//! The page to try windows apart on (WID-24): each widget shows the frame rate of the window it is in, and the
//! load's ui sleeps as long as its slider says. Pop the load out (*Own OS window* in its menu) and make it slow:
//! on Wayland the other windows keep their rate.
//!
//! *Open widget* also has a terminal ([`Terminal`]), whose shell goes on in another window.
//!
//! Run: `cargo run -p ve_demo -- --page tiles`

use std::time::Duration;

use ve_app::prelude::*;
use ve_dash::{Meter, Sparkline};
use ve_theme::props::Segmented;

mod board;
mod rate;
mod terminal;

pub use board::Board;
pub use rate::Rate;
pub use terminal::Terminal;

/// The page itself draws nothing: picked, the shell shows its tiles in the centre.
pub struct Page;

impl super::Page for Page {
    fn ui(&mut self, _ui: &mut egui::Ui) {}
}

/// The tiles a fresh start shows: two widgets of project Alpha as tabs of one tile, the board of Alpha and a wave of
/// project Beta alone beside them, so both forms of the tab bar and both owner bands show.
pub fn default_layout() -> ve_app::Layout {
    use ve_app::Layout;
    let beta = Wave {
        project: Project::Beta,
        ..Wave::default()
    };
    Layout::Horizontal(vec![
        (
            1.0,
            Layout::tabs_of(vec![Box::new(Load::default()), Box::new(Wave::default())]),
        ),
        (1.0, Layout::Widget(Box::new(Board::default()))),
        (1.0, Layout::Widget(Box::new(beta))),
    ])
}

/// The project a demo widget belongs to: its owner band (CHR-64).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Project {
    #[default]
    Alpha,
    Beta,
}

impl Project {
    const ALL: [Self; 2] = [Self::Alpha, Self::Beta];

    fn name(self) -> &'static str {
        match self {
            Self::Alpha => "Alpha",
            Self::Beta => "Beta",
        }
    }

    fn owner(self) -> Owner {
        Owner::new(self.name(), format!("project {}", self.name()))
    }

    /// The picker in the widget's body.
    fn ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.weak("Project");
            let mut control = Segmented::new(self).id_salt("project");
            for p in Self::ALL {
                control = control.item(
                    p,
                    p.name(),
                    format!(
                        "Move this widget to project {}: its tab takes that project's band",
                        p.name()
                    ),
                );
            }
            control.show(ui);
        });
    }
}

const LOAD_INFO: WidgetInfo = WidgetInfo {
    base_title: "Load",
    group_path: "demo",
    tags: &["meter"],
    spawn_fn: || Box::new(Load::default()),
};
inventory::submit!(LOAD_INFO);

/// How full a load is above which the LED warns.
const LOAD_WARN: f32 = 0.8;

/// The longest its ui sleeps in a frame, ms: slow enough to see, and the window still answers.
pub const SLEEP_MAX_MS: u64 = 500;

/// A load meter with its slider: its LED warns above 80 %. Its ui can sleep in each frame, to be a slow widget.
#[derive(Serialize, Deserialize)]
pub struct Load {
    load: f32,
    #[serde(default)]
    project: Project,
    /// How long its ui sleeps in each frame, ms, at most [`SLEEP_MAX_MS`].
    #[serde(default)]
    pub sleep_ms: u64,
    #[serde(skip)]
    rate: Rate,
}

impl Default for Load {
    fn default() -> Self {
        Self {
            load: 0.42,
            project: Project::default(),
            sleep_ms: 0,
            rate: Rate::default(),
        }
    }
}

impl Load {
    /// Blocks the window's thread, which no widget should do: the page shows whom it holds up. The window draws on
    /// without a pause meanwhile, so its rate shows.
    fn sleep(&self, ctx: &egui::Context) {
        let sleep_ms = self.sleep_ms.min(SLEEP_MAX_MS);
        if sleep_ms > 0 {
            std::thread::sleep(Duration::from_millis(sleep_ms));
            ctx.request_repaint();
        }
    }

    fn sleep_slider(&mut self, ui: &mut Ui) {
        ui.add(
            egui::Slider::new(&mut self.sleep_ms, 0..=SLEEP_MAX_MS)
                .step_by(10.0)
                .suffix(" ms")
                .text("Sleep"),
        )
        .on_hover_text(
            "How long this widget's ui sleeps in each frame, 0 to 500 ms.\nIn an OS window of its own it slows only \
             that window; on X11, Windows and macOS the windows still wait for each other.",
        );
    }
}

#[typetag::serde]
impl Widget for Load {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        LOAD_INFO.base_title
    }

    fn moved(&mut self, _ctx: &egui::Context) {
        self.rate.clear();
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        self.ui_sized(ui, cx, id, Size::Nom, Height::Nom);
    }

    fn ui_sized(&mut self, ui: &mut Ui, _cx: &Context, _id: Id, size: Size, _height: Height) {
        let meter = |ui: &mut Ui, load: f32| {
            ui.add(Meter::new(load).width(ui.available_width().min(220.0)))
                .on_hover_text(format!("Load {:.0} %", load * 100.0));
        };
        let slider = |ui: &mut Ui, load: &mut f32| {
            ui.add(egui::Slider::new(load, 0.0..=1.0).show_value(false))
                .accessible_name("Load")
                .on_hover_text("Set the load");
        };
        match size {
            Size::Min => meter(ui, self.load),
            Size::Nom => {
                meter(ui, self.load);
                slider(ui, &mut self.load);
            }
            Size::Wide => {
                ui.horizontal(|ui| {
                    slider(ui, &mut self.load);
                    meter(ui, self.load);
                });
            }
        }
        if size != Size::Min {
            self.sleep_slider(ui);
        }
        self.rate.ui(ui);
        if size != Size::Min {
            self.project.ui(ui);
        }
        self.sleep(ui.ctx());
    }

    fn owner(&self) -> Option<Owner> {
        Some(self.project.owner())
    }

    fn frame_spec(&self) -> FrameSpec {
        let led = if self.load > LOAD_WARN {
            (Status::Warn, "over 80 % load".to_owned())
        } else if self.sleep_ms > 0 {
            let why = format!("its ui sleeps {} ms in each frame", self.sleep_ms);
            (Status::Warn, why)
        } else {
            (Status::Good, "load fine".to_owned())
        };
        FrameSpec {
            led: Some(led),
            about: "A load meter with its slider; the LED warns above 80 %.\nTry it: pop it out with Own OS window \
                    in its menu and make it slow with Sleep. On \
                    Wayland the other windows keep their frame rate."
                .to_owned(),
            stats: vec![
                ("load".to_owned(), format!("{:.0} %", self.load * 100.0)),
                ("sleep".to_owned(), format!("{} ms", self.sleep_ms)),
            ],
            sizes: Some(SizeHints::new([160.0, 44.0], [240.0, 110.0], [360.0, 88.0])),
            ..FrameSpec::default()
        }
    }
}

const WAVE_INFO: WidgetInfo = WidgetInfo {
    base_title: "Wave",
    group_path: "demo",
    tags: &["chart"],
    spawn_fn: || Box::new(Wave::default()),
};
inventory::submit!(WAVE_INFO);

/// Samples the wave shows.
const WAVE_SAMPLES: usize = 64;

/// A moving sine as a sparkline, its frequency on a slider.
#[derive(Serialize, Deserialize)]
pub struct Wave {
    hz: f32,
    #[serde(default)]
    project: Project,
    #[serde(skip)]
    rate: Rate,
}

impl Default for Wave {
    fn default() -> Self {
        Self {
            hz: 0.5,
            project: Project::default(),
            rate: Rate::default(),
        }
    }
}

#[typetag::serde]
impl Widget for Wave {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        WAVE_INFO.base_title
    }

    fn moved(&mut self, _ctx: &egui::Context) {
        self.rate.clear();
    }

    fn widget_text(&self) -> WidgetText {
        format!("Wave {:.1} Hz", self.hz).into()
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        self.ui_sized(ui, cx, id, Size::Nom, Height::Nom);
    }

    fn ui_sized(&mut self, ui: &mut Ui, _cx: &Context, _id: Id, size: Size, height: Height) {
        let time = ui.input(|i| i.time) as f32;
        let values: Vec<f32> = (0..WAVE_SAMPLES)
            .map(|i| {
                let t = time - (WAVE_SAMPLES - i) as f32 * 0.05;
                0.5 + 0.5 * (t * self.hz * std::f32::consts::TAU).sin()
            })
            .collect();
        let tall = if height == Height::Tall { 80.0 } else { 32.0 };
        ui.add(Sparkline::new(&values).size(egui::vec2(ui.available_width(), tall)));
        if size != Size::Min {
            ui.add(egui::Slider::new(&mut self.hz, 0.1..=2.0).suffix(" Hz"))
                .accessible_name("Frequency")
                .on_hover_text("The wave's frequency");
        }
        self.rate.ui(ui);
        if size != Size::Min {
            self.project.ui(ui);
        }
        ui.ctx().request_repaint();
    }

    fn owner(&self) -> Option<Owner> {
        Some(self.project.owner())
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            led: Some((Status::Good, "running".to_owned())),
            about: "A moving sine as a sparkline: its window draws all the time.\nTry it: pop out the load and make \
                    it slow. On Wayland this one keeps its frame rate."
                .to_owned(),
            stats: vec![("frequency".to_owned(), format!("{:.1} Hz", self.hz))],
            sizes: Some(SizeHints::new([160.0, 58.0], [240.0, 100.0], [400.0, 100.0]).tall(150.0)),
            ..FrameSpec::default()
        }
    }
}
