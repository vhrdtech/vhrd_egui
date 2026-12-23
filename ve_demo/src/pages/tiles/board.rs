//! The tiles page's 3D widget: a view that draws on the GPU and moves between windows (V3D, WID-24).

use ve_app::prelude::*;
use ve_view3d::{Camera, View3d, ViewPreset};

use super::{Project, Rate};

const INFO: WidgetInfo = WidgetInfo {
    base_title: "Board",
    group_path: "demo",
    tags: &["3d"],
    spawn_fn: || Box::new(Board::default()),
};
inventory::submit!(INFO);

/// The picture is at most this high, points: it fills a tile, and a floating window does not grow with it.
const PICTURE_HEIGHT_MAX: f32 = 640.0;

fn sizes() -> SizeHints {
    SizeHints::new([160.0, 120.0], [280.0, 200.0], [420.0, 240.0]).tall(360.0)
}

/// A small circuit board in 3D. Its picture is a texture of the window it is in: in another window it registers
/// anew, the camera and what is selected stay.
#[derive(Serialize, Deserialize)]
pub struct Board {
    /// As the view was left; `None` before the first frame.
    #[serde(default)]
    camera: Option<Camera>,
    #[serde(default)]
    project: Project,
    /// The view, without a GPU until the widget is in a window.
    #[serde(skip, default = "View3d::without_gpu")]
    pub view: View3d,
    #[serde(skip)]
    rate: Rate,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            camera: None,
            project: Project::default(),
            view: View3d::without_gpu(),
            rate: Rate::default(),
        }
    }
}

impl Board {
    fn find_gpu(&mut self, ctx: &egui::Context) {
        self.view.moved(ve_native::render_state(ctx).as_ref());
    }
}

#[typetag::serde]
impl Widget for Board {
    fn init(&mut self, _cx: &Context) {
        self.view.set_scene(crate::pages::view3d::demo_scene(false));
        match self.camera {
            Some(camera) => self.view.camera = camera,
            None => self.view.view(ViewPreset::Iso),
        }
    }

    fn base_title(&self) -> &'static str {
        INFO.base_title
    }

    fn moved(&mut self, ctx: &egui::Context) {
        self.rate.clear();
        self.find_gpu(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        self.ui_sized(ui, cx, id, Size::Nom, Height::Nom);
    }

    fn ui_sized(&mut self, ui: &mut Ui, _cx: &Context, _id: Id, size: Size, height: Height) {
        // a new widget did not move
        if !self.view.has_gpu() {
            self.find_gpu(ui.ctx());
        }
        let top = ui.cursor().top();
        self.rate.ui(ui);
        if size != Size::Min {
            self.project.ui(ui);
        }
        let above = ui.cursor().top() - top;
        let least = (sizes().height(size, height) - above).max(40.0);
        let high = ui.available_height().clamp(least, PICTURE_HEIGHT_MAX);
        self.view
            .show_sized(ui, egui::vec2(ui.available_width(), high));
        self.camera = Some(self.view.camera);
    }

    fn owner(&self) -> Option<Owner> {
        Some(self.project.owner())
    }

    fn frame_spec(&self) -> FrameSpec {
        let led = if self.view.has_gpu() {
            (Status::Good, "drawn by the GPU".to_owned())
        } else {
            (Status::Warn, "no GPU: there is no picture".to_owned())
        };
        FrameSpec {
            led: Some(led),
            about: "A circuit board in 3D: drag turns it, scroll zooms, a click selects.\nPop it out with Own OS \
                    window in its menu: the camera and what is selected go with it."
                .to_owned(),
            stats: vec![(
                "selected".to_owned(),
                self.view.selection.len().to_string(),
            )],
            sizes: Some(sizes()),
            ..FrameSpec::default()
        }
    }
}
