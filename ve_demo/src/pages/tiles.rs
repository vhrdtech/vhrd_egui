//! The tiles page (WID-14): the `ve_app` shell's own tiles of widgets in the centre, each tile with the frame
//! header as its tab bar. Two small widgets fill them: a load meter (`ve_dash::Meter`) and a wave
//! (`ve_dash::Sparkline`), each with an LED, an ⓘ and three sizes. Each belongs to a project, picked in its
//! body: while widgets of both projects are open, each tab carries a band in its project's colour (CHR-64).
//!
//! Run: `cargo run -p ve_demo -- --page tiles`

use ve_app::prelude::*;
use ve_dash::{Meter, Sparkline};

/// The page itself draws nothing: picked, the shell shows its tiles in the centre.
pub struct Page;

impl super::Page for Page {
    fn ui(&mut self, _ui: &mut egui::Ui) {}
}

/// The tiles a fresh start shows: two widgets of project Alpha as tabs of one tile, a third of project Beta alone
/// beside them, so both forms of the tab bar and both owner bands show.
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
            for p in Self::ALL {
                ui.selectable_value(self, p, p.name())
                    .on_hover_text(format!(
                        "Move this widget to project {}: its tab takes that project's band",
                        p.name()
                    ));
            }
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

/// A load meter with its slider: its LED warns above 80 %.
#[derive(Serialize, Deserialize)]
pub struct Load {
    load: f32,
    #[serde(default)]
    project: Project,
}

impl Default for Load {
    fn default() -> Self {
        Self {
            load: 0.42,
            project: Project::default(),
        }
    }
}

#[typetag::serde]
impl Widget for Load {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        LOAD_INFO.base_title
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
            self.project.ui(ui);
        }
    }

    fn owner(&self) -> Option<Owner> {
        Some(self.project.owner())
    }

    fn frame_spec(&self) -> FrameSpec {
        let led = if self.load > LOAD_WARN {
            (Status::Warn, "over 80 % load".to_owned())
        } else {
            (Status::Good, "load fine".to_owned())
        };
        FrameSpec {
            led: Some(led),
            about: "A load meter with its slider; the LED warns above 80 %.".to_owned(),
            stats: vec![("load".to_owned(), format!("{:.0} %", self.load * 100.0))],
            sizes: Some(SizeHints::new([160.0, 22.0], [220.0, 48.0], [360.0, 22.0])),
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
}

impl Default for Wave {
    fn default() -> Self {
        Self {
            hz: 0.5,
            project: Project::default(),
        }
    }
}

#[typetag::serde]
impl Widget for Wave {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        WAVE_INFO.base_title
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
                .on_hover_text("The wave's frequency");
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
            about: "A moving sine as a sparkline.".to_owned(),
            stats: vec![("frequency".to_owned(), format!("{:.1} Hz", self.hz))],
            sizes: Some(SizeHints::new([160.0, 40.0], [240.0, 64.0], [400.0, 40.0]).tall(110.0)),
            ..FrameSpec::default()
        }
    }
}
