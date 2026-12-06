//! The pages: one per crate's demo, each an app view of the shell (WID-12).

pub mod backdrop;
pub mod bits;
pub mod bottom_bar;
pub mod dash;
pub mod frame;
pub mod gallery;
pub mod settle;
pub mod spacemouse;
pub mod view3d;

use std::path::PathBuf;

use eframe::egui_wgpu::RenderState;
use egui::Ui;
use ve_app::ViewInfo;

/// What a page is made from when its tab first shows.
pub struct Start {
    /// The app's egui context, for pages that repaint from a thread.
    pub ctx: egui::Context,
    /// eframe's wgpu state: the backdrop's shader, the 3D view. `None` makes them fall back to the CPU painter or
    /// say they cannot draw.
    pub gpu: Option<RenderState>,
    /// spacenavd's socket, for the SpaceMouse and 3D view pages.
    pub socket: PathBuf,
    /// The 3D view's camera as the last run left it.
    pub camera: Option<ve_view3d::Camera>,
}

impl Start {
    /// From eframe's creation context: its egui context, wgpu state and saved camera.
    pub fn new(cc: &eframe::CreationContext<'_>, socket: PathBuf) -> Self {
        Self {
            ctx: cc.egui_ctx.clone(),
            gpu: cc.wgpu_render_state.clone(),
            socket,
            camera: cc
                .storage
                .and_then(|s| eframe::get_value(s, view3d::CAMERA_KEY)),
        }
    }
}

/// One page's state, drawn into its tab every frame.
pub trait Page {
    /// Draw the page into its tab.
    fn ui(&mut self, ui: &mut Ui);

    /// Keep what the page wants back next run.
    fn save(&self, storage: &mut dyn eframe::Storage) {
        let _ = storage;
    }
}

/// A page by name: its view key, its `--page` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, clap::ValueEnum)]
pub enum Key {
    /// ve_theme: every widget and helper, dark and light.
    Gallery,
    /// ve_dash: the btop-style dashboard and day charts.
    Dash,
    /// ve_dash: the bottom bar and its collapse ladder.
    BottomBar,
    /// ve_frame: every option of the widget frame.
    Frames,
    /// ve_settle: frames on the physics layout.
    Settle,
    /// ve_backdrop: the animated background's settings.
    Backdrop,
    /// ve_view3d: meshes, picking, measuring.
    View3d,
    /// ve_spacemouse: the puck, the pie menu, calibration.
    Spacemouse,
    /// ve_bits: bytes and registers bit by bit.
    Bits,
}

/// Every page as a view, in [`Key`]'s order.
pub const VIEWS: &[ViewInfo] = &[
    view(
        "gallery",
        "Theme gallery",
        "ve_theme: every egui widget and UiExt helper dark and light, the property panel, icons, side panel, \
         settings and top bar",
    ),
    view(
        "dash",
        "Dashboard",
        "ve_dash: stat tiles, status lights, sparklines and meters on a simulated mesh, a burndown and a Gantt chart",
    ),
    view(
        "bottom-bar",
        "Bottom bar",
        "ve_dash: the bottom bar with its settings, jobs and messages; narrow the tab to see it collapse",
    ),
    view(
        "frames",
        "Frame playground",
        "ve_frame: every combination of the widget frame's options in three sizes, rectangles and hexagons",
    ),
    view(
        "settle",
        "Physics layout",
        "ve_settle: real frames settling on a physics layout, every parameter a slider, a debug overlay",
    ),
    view(
        "backdrop",
        "Backdrop",
        "ve_backdrop: the animated dot grid behind frames, every setting a slider",
    ),
    view(
        "view3d",
        "3D view",
        "ve_view3d: procedural meshes, preset views, picking, measuring, the SpaceMouse on six axes",
    ),
    view(
        "spacemouse",
        "SpaceMouse",
        "ve_spacemouse: a canvas the puck pans and turns, pie menus on its buttons, the mapping and calibration",
    ),
    view(
        "bits",
        "Bit layouts",
        "ve_bits: bytes and registers bit by bit, coloured by field, with a field table and editing",
    ),
];

const fn view(key: &'static str, title: &'static str, about: &'static str) -> ViewInfo {
    ViewInfo {
        key,
        title,
        about,
        group_path: "",
    }
}

impl Key {
    /// Every page, in tab order.
    pub const ALL: [Self; 9] = [
        Self::Gallery,
        Self::Dash,
        Self::BottomBar,
        Self::Frames,
        Self::Settle,
        Self::Backdrop,
        Self::View3d,
        Self::Spacemouse,
        Self::Bits,
    ];

    /// The view key, as [`VIEWS`] and `--page` name it.
    pub fn key(self) -> &'static str {
        VIEWS[self as usize].key
    }

    /// The page of view key `key`.
    pub fn of(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// The page's state, made from `start`.
    pub fn start(self, start: &Start) -> Box<dyn Page> {
        match self {
            Self::Gallery => Box::new(gallery::Page::default()),
            Self::Dash => Box::new(dash::Page::new(start)),
            Self::BottomBar => Box::new(bottom_bar::Page::default()),
            Self::Frames => Box::new(frame::Page::new(start)),
            Self::Settle => Box::new(settle::Sandbox::on(start, settle::Scene::Rectangles)),
            Self::Backdrop => Box::new(backdrop::Page::new(start)),
            Self::View3d => Box::new(view3d::Page::new(start)),
            Self::Spacemouse => Box::new(spacemouse::Page::new(start)),
            Self::Bits => Box::new(bits::Demo::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::ValueEnum as _;

    use super::*;

    #[test]
    fn every_page_has_its_view_and_the_same_name_on_the_command_line() {
        assert_eq!(VIEWS.len(), Key::ALL.len());
        for k in Key::ALL {
            let name = k.to_possible_value().expect("no page is hidden");
            assert_eq!(name.get_name(), k.key(), "{k:?}");
            assert_eq!(Key::of(k.key()), Some(k));
        }
    }
}
