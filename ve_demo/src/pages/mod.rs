//! The pages: each crate's demos, places of the shell's navigation list grouped by crate (CHR-18), the shell's
//! chrome first.

pub mod backdrop;
pub mod bits;
pub mod board;
pub mod bottom_bar;
pub mod calls;
pub mod chart;
pub mod dash;
pub mod device;
pub mod diagram;
pub mod frame;
pub mod gallery;
pub mod graph;
pub mod i18n;
pub mod menus;
pub mod parts;
pub mod puck;
pub mod report;
pub mod settle;
pub mod spacemouse;
pub mod terminal;
pub mod tiles;
pub mod view3d;

use std::cell::OnceCell;
use std::path::PathBuf;
use std::time::Duration;

use eframe::egui_wgpu::RenderState;
use egui::Ui;
use ve_native::WindowCx;
use ve_spacemouse::{CalibrateSteps, SettingsPanel};
use ve_theme::icons::ph;

/// What a page is made from when it first shows.
pub struct Start {
    /// The main window's egui context, for pages that repaint from a thread.
    pub ctx: egui::Context,
    /// The main window's wgpu state: the backdrop's shader, the 3D view. `None` makes them fall back to the CPU painter or
    /// say they cannot draw.
    pub gpu: Option<RenderState>,
    /// spacenavd's socket, for the SpaceMouse and 3D view pages.
    pub socket: PathBuf,
    /// The 3D view's camera as the last run left it.
    pub camera: Option<ve_view3d::Camera>,
    /// The shell's jobs, shown on its bottom bar.
    pub jobs: ve_dash::Jobs,
    /// The shell's messages, shown on its bottom bar.
    pub messages: ve_dash::Messages,
    /// The runtime the calls page's calls run on, or why there is none.
    pub calls: Result<ve_basics::calls::im_promise::Runtime, String>,
    /// The one SpaceMouse, made when the first page that uses it is ([`Start::puck`]).
    pub(crate) puck: OnceCell<puck::Shared>,
}

impl Start {
    /// From what the main window is made of (its egui context, wgpu state and saved camera), the shell's `chrome`
    /// (its jobs and messages) and the runtime for `calls`.
    pub fn new(
        window: &WindowCx<'_>,
        socket: PathBuf,
        chrome: &ve_app::ve_shell::Shell,
        calls: Result<ve_basics::calls::im_promise::Runtime, String>,
    ) -> Self {
        Self {
            ctx: window.egui_ctx.clone(),
            gpu: window.render_state.clone(),
            socket,
            camera: window
                .storage
                .and_then(|s| eframe::get_value(s, view3d::CAMERA_KEY)),
            jobs: chrome.jobs().clone(),
            messages: chrome.messages().clone(),
            calls,
            puck: OnceCell::new(),
        }
    }

    /// The SpaceMouse every page shares: the client on [`Start::socket`] and the settings panel over the
    /// `spacemouse.toml` files, started at the first call.
    pub fn puck(&self) -> puck::Shared {
        self.puck
            .get_or_init(|| {
                let settings = SettingsPanel::load(CalibrateSteps::Full);
                puck::Puck::start(self.socket.clone(), &self.ctx, settings)
            })
            .clone()
    }
}

/// One page's state, drawn into the centre every frame while it is the picked page.
pub trait Page {
    /// Draw the page into the shell's centre.
    fn ui(&mut self, ui: &mut Ui);

    /// The page to show instead, when this one's last [`Page::ui`] asked for it (a link to another page).
    fn take_link(&mut self) -> Option<Key> {
        None
    }

    /// Keep what the page wants back next run.
    fn save(&self, storage: &mut dyn eframe::Storage) {
        let _ = storage;
    }

    /// Read and change the shell's top bar settings while it is the page shown; called before [`Page::ui`].
    fn top(&mut self, settings: &mut ve_theme::topbar::TopBarSettings) {
        let _ = settings;
    }

    /// Put the page's items on the shell's bottom bar while it is the page shown; called before
    /// [`Page::ui`].
    fn bottom(&mut self, bar: &mut Bottom<'_>) {
        let _ = bar;
    }
}

/// The shell's bottom bar as a page sees it: its settings, what it did last frame, the items to add.
pub struct Bottom<'a> {
    /// The bar's settings: the strip, the readouts.
    pub settings: &'a mut ve_dash::BarSettings,
    /// What the bar reported last frame (a message's action, the item clicked); `None` on the first.
    pub last: Option<&'a ve_dash::BarOutput>,
    /// Items for the bar's left, after the shell's own.
    pub left: Vec<ve_dash::Item>,
    /// Items for the bar's right, before the frame readout.
    pub right: Vec<ve_dash::Item>,
}

/// A page by name: its key, its `--page` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, clap::ValueEnum)]
pub enum Key {
    /// ve_theme: the top bar, its settings and collapse ladder.
    TopBar,
    /// ve_dash on the shell: the bottom bar, its jobs and messages.
    BottomBar,
    /// ve_theme: the settings panel.
    Settings,
    /// ve_app: the shell's tiles of widgets with their tab bars.
    Tiles,
    /// ve_theme: every widget and helper, dark and light.
    Widgets,
    /// ve_theme: the property-panel widgets.
    Props,
    /// ve_theme: the segmented control.
    Segments,
    /// ve_theme: the transport.
    Transport,
    /// ve_theme: the menu parts, a sample lane's menu in three arrangements.
    Menus,
    /// ve_theme: the icons.
    Icons,
    /// ve_dash: the btop-style dashboard and day charts.
    Dash,
    /// ve_frame: every option of the widget frame.
    Frames,
    /// ve_settle: frames on the physics layout.
    Settle,
    /// ve_backdrop: the animated background's settings.
    Backdrop,
    /// ve_view3d: meshes, picking, measuring.
    View3d,
    /// ve_view3d: parts that move, one model in many poses.
    Parts,
    /// ve_spacemouse: the puck, the pie menu, calibration.
    Spacemouse,
    /// ve_basics: calls to a simulated device through promises.
    Calls,
    /// ve_bits: bytes and registers bit by bit.
    Bits,
    /// ve_device: every control of a device panel in every state.
    Device,
    /// ve_graph: an agent graph on the force-directed layout.
    Graph,
    /// ve_chart_ui: the charts of a bench.
    Chart,
    /// ve_board_ui: readouts and controls a person arranges.
    Board,
    /// ve_diagram: a bench's supplies, layered from left to right.
    Diagram,
    /// ve_terminal and ve_pty: a recorded screen and a shell.
    Terminal,
    /// ve_report_ui: the window of a bug report, and a report from outside.
    Report,
    /// ve_i18n: the language, the pseudo-language, plural forms and terms.
    I18n,
}

/// A page's place in the navigation list: its `--page` name, group, title, what it shows and its icon.
#[derive(Clone, Copy, Debug)]
pub struct PageInfo {
    /// The `--page` value and the id the shell keeps the picked page by.
    pub key: &'static str,
    /// The caption of its group in the list: the crate, or the shell's chrome.
    pub group: &'static str,
    /// The name in the list.
    pub title: &'static str,
    /// What the page shows: the row's tooltip, the rail icon's hover card.
    pub about: &'static str,
    /// A Phosphor glyph.
    pub icon: &'static str,
}

/// The caption of the shell's own parts.
const CHROME: &str = "Shell";

/// Every page, in [`Key`]'s order.
pub const PAGES: &[PageInfo] = &[
    page(
        "top-bar",
        CHROME,
        "Top bar",
        "ve_theme: the top bar with its settings, and its collapse ladder at several widths",
        ph::BROWSER,
    ),
    page(
        "bottom-bar",
        CHROME,
        "Bottom bar",
        "ve_dash: this window's bottom bar with its strip, jobs and messages; narrow the window to see it collapse",
        ph::SQUARE_HALF_BOTTOM,
    ),
    page(
        "settings",
        CHROME,
        "Settings",
        "ve_theme: the settings panel: categories, search, reset with undo, problems",
        ph::GEAR_SIX,
    ),
    page(
        "tiles",
        CHROME,
        "Tiles",
        "ve_app: the shell's tiles of widgets. Pop one out, make it slow: on Wayland the other windows keep their rate",
        ph::SQUARES_FOUR,
    ),
    page(
        "widgets",
        "ve_theme",
        "Widgets",
        "Every egui widget and UiExt helper, in the window's theme",
        ph::PALETTE,
    ),
    page(
        "props",
        "ve_theme",
        "Property panel",
        "Pane, sub-pane, group, property rows, number and axis fields, list",
        ph::SLIDERS_HORIZONTAL,
    ),
    page(
        "segments",
        "ve_theme",
        "Segmented control",
        "Choices, toggles, actions, menus and values about one subject in one piece, on its own and in a bar",
        ph::COLUMNS,
    ),
    page(
        "transport",
        "ve_theme",
        "Transport",
        "Record, play, stop, rewind, loop and speed on a simulated session, then every state",
        ph::PLAY_PAUSE,
    ),
    page(
        "menus",
        "ve_theme",
        "Menus",
        "A lane's settings menu as one panel, as a short menu with flyouts and as tabs, on the same parts",
        ph::LIST,
    ),
    page(
        "icons",
        "ve_theme",
        "Icons",
        "Phosphor and SVG icons with colour slots",
        ph::SMILEY,
    ),
    page(
        "dash",
        "ve_dash",
        "Dashboard",
        "Stat tiles, status lights, sparklines and meters on a simulated mesh, a burndown and a Gantt chart",
        ph::GAUGE,
    ),
    page(
        "frames",
        "ve_frame",
        "Frame playground",
        "Every combination of the widget frame's options in three sizes, rectangles and hexagons",
        ph::FRAME_CORNERS,
    ),
    page(
        "settle",
        "ve_settle",
        "Physics layout",
        "Real frames settling on a physics layout, every parameter a slider, a debug overlay",
        ph::HEXAGON,
    ),
    page(
        "backdrop",
        "ve_backdrop",
        "Backdrop",
        "The animated dot grid behind frames, every setting a slider",
        ph::DOTS_NINE,
    ),
    page(
        "view3d",
        "ve_view3d",
        "3D view",
        "Procedural meshes, preset views, picking, measuring, the SpaceMouse on six axes",
        ph::CUBE,
    ),
    page(
        "parts",
        "ve_view3d",
        "Moving parts",
        "An arm on a grid that moves without an upload, and one model in 64 poses in one pass",
        ph::ROBOT,
    ),
    page(
        "spacemouse",
        "ve_spacemouse",
        "SpaceMouse",
        "A canvas the puck pans and turns, pie menus on its buttons, the mapping and calibration",
        ph::JOYSTICK,
    ),
    page(
        "calls",
        "ve_basics",
        "Calls",
        "Calls to a simulated device through promises: a reading on a timer, commands, a download with progress, retries and Retry",
        ph::PLUGS_CONNECTED,
    ),
    page(
        "bits",
        "ve_bits",
        "Bit layouts",
        "Bytes and registers bit by bit, coloured by field, with a field table and editing",
        ph::BINARY,
    ),
    page(
        "device",
        "ve_device",
        "Device panel",
        "Every control of a device panel in every state; the first column can be tried",
        ph::MICROPHONE,
    ),
    page(
        "graph",
        "ve_graph",
        "Graph",
        "An agent graph of sessions on PCs: clusters, hyperedges, pan, zoom, hover, selection, every force a slider",
        ph::GRAPH,
    ),
    page(
        "chart",
        "ve_chart_ui",
        "Charts",
        "Lines, a histogram, a Smith chart, a fit, a million samples and a heat map: card, zoom, pins, keyboard, SVG",
        ph::CHART_LINE,
    ),
    page(
        "board",
        "ve_board_ui",
        "Board",
        "Readouts and controls on a grid or freely in points: move, stretch, add, undo, by mouse and keyboard",
        ph::LAYOUT,
    ),
    page(
        "diagram",
        "ve_diagram",
        "Layered diagram",
        "A bench's supplies from plug to loads: frames, ports, switches, folding, SVG export, and 300 nodes",
        ph::TREE_STRUCTURE,
    ),
    page(
        "terminal",
        "ve_terminal",
        "Terminal",
        "A recorded screen with every kind of text, and your shell on this PC through ve_pty",
        ph::TERMINAL_WINDOW,
    ),
    page(
        "report",
        "ve_report_ui",
        "Bug report",
        "Every part of a report whole with its switch, three ways out, and a saved report read as one from outside",
        ph::BUG,
    ),
    page(
        "i18n",
        "ve_i18n",
        "Translations",
        "The language and the pseudo-language, unit symbols, a plural message, the app's name in a shared message",
        ph::TRANSLATE,
    ),
];

const fn page(
    key: &'static str,
    group: &'static str,
    title: &'static str,
    about: &'static str,
    icon: &'static str,
) -> PageInfo {
    PageInfo {
        key,
        group,
        title,
        about,
        icon,
    }
}

impl Key {
    /// Every page, in the navigation list's order.
    pub const ALL: [Self; 26] = [
        Self::TopBar,
        Self::BottomBar,
        Self::Settings,
        Self::Tiles,
        Self::Widgets,
        Self::Props,
        Self::Segments,
        Self::Transport,
        Self::Menus,
        Self::Icons,
        Self::Dash,
        Self::Frames,
        Self::Settle,
        Self::Backdrop,
        Self::View3d,
        Self::Parts,
        Self::Spacemouse,
        Self::Calls,
        Self::Bits,
        Self::Device,
        Self::Graph,
        Self::Chart,
        Self::Board,
        Self::Diagram,
        Self::Terminal,
        Self::Report,
        Self::I18n,
    ];

    /// The page's key, as [`PAGES`] and `--page` name it.
    pub fn key(self) -> &'static str {
        PAGES[self as usize].key
    }

    /// The page of key `key`.
    pub fn of(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// Whether the page is the shell's body (its tiles) rather than a page of its own.
    pub fn is_body(self) -> bool {
        self == Self::Tiles
    }

    /// The page's state, made from `start`.
    pub fn start(self, start: &Start) -> Box<dyn Page> {
        match self {
            Self::TopBar => Box::new(gallery::TopBar::default()),
            Self::BottomBar => Box::new(bottom_bar::Page::new(start)),
            Self::Settings => Box::new(gallery::Settings::default()),
            Self::Tiles => Box::new(tiles::Page),
            Self::Widgets => Box::new(gallery::Widgets::default()),
            Self::Props => Box::new(gallery::Props::default()),
            Self::Segments => Box::new(gallery::Segments::default()),
            Self::Transport => Box::new(gallery::Transport::default()),
            Self::Menus => Box::new(menus::Page::default()),
            Self::Icons => Box::new(gallery::Icons::default()),
            Self::Dash => Box::new(dash::Page::new(start)),
            Self::Frames => Box::new(frame::Page::new(start)),
            Self::Settle => Box::new(settle::Sandbox::on(start, settle::Scene::Rectangles)),
            Self::Backdrop => Box::new(backdrop::Page::new(start)),
            Self::View3d => Box::new(view3d::Page::new(start)),
            Self::Parts => Box::new(parts::Page::new(start)),
            Self::Spacemouse => Box::new(spacemouse::Page::new(start)),
            Self::Calls => match &start.calls {
                Ok(runtime) => Box::new(calls::Page::new(
                    runtime.clone(),
                    Duration::from_millis(800),
                )),
                Err(why) => Box::new(calls::Unavailable(why.clone())),
            },
            Self::Bits => Box::new(bits::Demo::new()),
            Self::Device => Box::new(device::Page),
            Self::Graph => Box::new(graph::Page::new()),
            Self::Chart => Box::new(chart::Page::default()),
            Self::Board => Box::new(board::Page::default()),
            Self::Diagram => Box::new(diagram::Page::default()),
            Self::Terminal => Box::new(terminal::Page::default()),
            Self::Report => Box::new(report::Page::default()),
            Self::I18n => Box::new(i18n::Page::default()),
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
