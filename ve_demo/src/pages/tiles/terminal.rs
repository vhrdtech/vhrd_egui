//! The tiles page's terminal: the Terminal page as a widget, which can have an OS window of its own (TERM-6, WID-24).

use std::sync::atomic::{AtomicU64, Ordering};

use ve_app::prelude::*;

use super::{Project, Rate};
use crate::pages::terminal::{Page, Shown};

const INFO: WidgetInfo = WidgetInfo {
    base_title: "Terminal",
    group_path: "demo",
    tags: &["shell"],
    spawn_fn: || Box::new(Terminal::default()),
};
inventory::submit!(INFO);

/// The least height of the screen with its row of buttons, points.
const SCREEN_HEIGHT_LEAST: f32 = 80.0;

/// The width of min is fixed, so nom starts low: the terminal fills every tile that is wider.
fn sizes() -> SizeHints {
    SizeHints::new([240.0, 160.0], [280.0, 260.0], [720.0, 320.0]).tall(480.0)
}

/// A page whose terminal has an id that no other has.
fn new_page() -> Page {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    Page::new(("tile", NEXT.fetch_add(1, Ordering::Relaxed)))
}

/// A recorded screen, or a shell of this PC, which goes on in another window. Neither is saved: a start never runs a
/// shell that nobody asked for.
#[derive(Serialize, Deserialize)]
pub struct Terminal {
    #[serde(default)]
    project: Project,
    /// The screen and what runs behind it.
    #[serde(skip, default = "new_page")]
    pub page: Page,
    #[serde(skip)]
    rate: Rate,
}

impl Default for Terminal {
    fn default() -> Self {
        Self {
            project: Project::default(),
            page: new_page(),
            rate: Rate::default(),
        }
    }
}

/// A shell's prompt as an icon: an arrow head and a line under what is typed.
fn prompt_sign(ui: &Ui, rect: egui::Rect, ink: egui::Color32) {
    let at = |x: f32, y: f32| rect.lerp_inside(egui::vec2(x, y));
    let stroke = egui::Stroke::new(1.5, ink);
    let head = vec![at(0.1, 0.15), at(0.5, 0.5), at(0.1, 0.85)];
    ui.painter().line(head, stroke);
    ui.painter()
        .line_segment([at(0.55, 0.85), at(0.95, 0.85)], stroke);
}

#[typetag::serde]
impl Widget for Terminal {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        INFO.base_title
    }

    fn moved(&mut self, ctx: &egui::Context) {
        self.rate.clear();
        self.page.moved(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        self.ui_sized(ui, cx, id, Size::Nom, Height::Nom);
    }

    fn ui_sized(&mut self, ui: &mut Ui, _cx: &Context, _id: Id, size: Size, _height: Height) {
        self.rate.ui(ui);
        if size != Size::Min {
            self.project.ui(ui);
        }
        // A body that scrolls has no end: then as high as what is seen of it, so that it fits again.
        let seen = ui.clip_rect().bottom() - ui.cursor().top();
        let high = ui.available_height().min(seen).max(SCREEN_HEIGHT_LEAST);
        let space = egui::vec2(ui.available_width(), high);
        ui.allocate_ui(space, |ui| self.page.ui(ui));
    }

    fn owner(&self) -> Option<Owner> {
        Some(self.project.owner())
    }

    fn frame_spec(&self) -> FrameSpec {
        let (led, shows) = match (self.page.shown, self.page.shell_error()) {
            (Shown::Shell, Some(why)) => ((Status::Warn, format!("no shell: {why}")), "shell"),
            (Shown::Shell, None) => ((Status::Good, "your shell".to_owned()), "shell"),
            (Shown::Recorded, _) => (
                (Status::Good, "a recorded screen".to_owned()),
                "recorded screen",
            ),
        };
        FrameSpec {
            led: Some(led),
            icon: Some(TitleIcon::new(12.0, prompt_sign)),
            about: "A terminal with a recorded screen or your shell.\nPop it out with Own OS window in its menu: the \
                    shell goes on there, with what it printed."
                .to_owned(),
            stats: vec![("shows".to_owned(), shows.to_owned())],
            sizes: Some(sizes()),
            ..FrameSpec::default()
        }
    }
}
