//! The pages: one per crate's demo, each a place of the shell's navigation list (CHR-18).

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
use ve_theme::icons::ph;

/// What a page is made from when it first shows.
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

/// One page's state, drawn into the centre every frame while it is the picked page.
pub trait Page {
    /// Draw the page into the shell's centre.
    fn ui(&mut self, ui: &mut Ui);

    /// Keep what the page wants back next run.
    fn save(&self, storage: &mut dyn eframe::Storage) {
        let _ = storage;
    }
}

/// A page by name: its key, its `--page` value.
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

/// A page's place in the navigation list: its `--page` name, title, what it shows and its icon.
#[derive(Clone, Copy, Debug)]
pub struct PageInfo {
    /// The `--page` value and the id the shell keeps the picked page by.
    pub key: &'static str,
    /// The name in the list.
    pub title: &'static str,
    /// What the page shows: the row's tooltip, the rail icon's hover card.
    pub about: &'static str,
    /// A Phosphor glyph.
    pub icon: &'static str,
}

/// Every page, in [`Key`]'s order.
pub const PAGES: &[PageInfo] = &[
    page(
        "gallery",
        "Theme gallery",
        "ve_theme: every egui widget and UiExt helper dark and light, the property panel, icons, side panel, \
         settings and top bar",
        ph::PALETTE,
    ),
    page(
        "dash",
        "Dashboard",
        "ve_dash: stat tiles, status lights, sparklines and meters on a simulated mesh, a burndown and a Gantt chart",
        ph::GAUGE,
    ),
    page(
        "bottom-bar",
        "Bottom bar",
        "ve_dash: the bottom bar with its settings, jobs and messages; narrow the window to see it collapse",
        ph::SQUARE_HALF_BOTTOM,
    ),
    page(
        "frames",
        "Frame playground",
        "ve_frame: every combination of the widget frame's options in three sizes, rectangles and hexagons",
        ph::FRAME_CORNERS,
    ),
    page(
        "settle",
        "Physics layout",
        "ve_settle: real frames settling on a physics layout, every parameter a slider, a debug overlay",
        ph::HEXAGON,
    ),
    page(
        "backdrop",
        "Backdrop",
        "ve_backdrop: the animated dot grid behind frames, every setting a slider",
        ph::DOTS_NINE,
    ),
    page(
        "view3d",
        "3D view",
        "ve_view3d: procedural meshes, preset views, picking, measuring, the SpaceMouse on six axes",
        ph::CUBE,
    ),
    page(
        "spacemouse",
        "SpaceMouse",
        "ve_spacemouse: a canvas the puck pans and turns, pie menus on its buttons, the mapping and calibration",
        ph::JOYSTICK,
    ),
    page(
        "bits",
        "Bit layouts",
        "ve_bits: bytes and registers bit by bit, coloured by field, with a field table and editing",
        ph::BINARY,
    ),
];

const fn page(
    key: &'static str,
    title: &'static str,
    about: &'static str,
    icon: &'static str,
) -> PageInfo {
    PageInfo {
        key,
        title,
        about,
        icon,
    }
}

impl Key {
    /// Every page, in the navigation list's order.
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

    /// The page's key, as [`PAGES`] and `--page` name it.
    pub fn key(self) -> &'static str {
        PAGES[self as usize].key
    }

    /// The page of key `key`.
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
    fn every_page_has_its_place_and_the_same_name_on_the_command_line() {
        assert_eq!(PAGES.len(), Key::ALL.len());
        for k in Key::ALL {
            let name = k.to_possible_value().expect("no page is hidden");
            assert_eq!(name.get_name(), k.key(), "{k:?}");
            assert_eq!(Key::of(k.key()), Some(k));
        }
    }
}
