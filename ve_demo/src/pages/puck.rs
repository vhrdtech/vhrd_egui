//! The demo's one SpaceMouse: the client and the settings panel the SpaceMouse and 3D view pages share (SPM-12).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use ve_spacemouse::{Event, Mapping, Nav, Options, SettingsPanel, SpaceMouse};

/// The [`Puck`] as the app and its pages hold it, all on the UI thread.
pub type Shared = Rc<RefCell<Puck>>;

/// The SpaceMouse client with its settings panel.
///
/// The app calls [`Puck::begin_frame`] before the pages and [`Puck::end_frame`] after them on every frame,
/// whichever page shows; a page only reads it and draws [`Puck::settings`].
pub struct Puck {
    /// The client: its status, its socket and the puck's deflection.
    pub mouse: SpaceMouse,
    /// The mapping in use, unsaved changes included, and its panel.
    pub settings: SettingsPanel,
    events: Vec<Event>,
    calibrated: Option<Mapping>,
}

impl Puck {
    /// The client on `socket`, repainting `ctx` on every event, under the mapping of `settings`.
    pub fn start(socket: PathBuf, ctx: &egui::Context, settings: SettingsPanel) -> Shared {
        let mouse = SpaceMouse::start(Options {
            socket,
            ..Default::default()
        })
        .with_repaint(ctx);
        Rc::new(RefCell::new(Self {
            mouse,
            settings,
            events: Vec::new(),
            calibrated: None,
        }))
    }

    /// Take the device's events of this frame, for the calibrate step and the page shown.
    pub fn begin_frame(&mut self, ctx: &egui::Context) {
        self.events = self.mouse.poll();
        self.settings.feed(&self.events, ctx.input(|i| i.time));
    }

    /// The calibration window while it is open, and the question on closing with unsaved changes.
    pub fn end_frame(&mut self, ctx: &egui::Context) {
        if self.settings.calibration_window(ctx) {
            self.calibrated = Some(self.settings.mapping().clone());
        }
        self.settings.leave_guard(ctx);
    }

    /// This frame's events.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// What the puck asks of the content now; `None` while calibrating: the motions there are measurements.
    pub fn nav(&self) -> Option<Nav> {
        (!self.settings.calibrating()).then(|| self.settings.mapping().apply(&self.mouse.axes()))
    }

    /// The mapping a calibration gave since the last call.
    pub fn take_calibrated(&mut self) -> Option<Mapping> {
        self.calibrated.take()
    }
}
