//! The settings panel's gallery page: a remote control's settings in four categories, with every kind of row.

use egui::{Frame, Theme, Ui};

use super::{ListEditor, Setting, SettingsPanel, SettingsResponse, SettingsState};
use crate::Tokens;
use crate::props::{ScalarField, Segmented, ToggleChip, notice};

/// How the demo app picks its device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The only device found on the network.
    Auto,
    /// The saved addresses alone.
    Saved,
}

/// The demo app's values: what the panel edits.
#[derive(Clone, Debug, PartialEq)]
pub struct DemoValues {
    /// How the device is picked.
    pub pick: Pick,
    /// The addresses tried in order.
    pub addresses: Vec<String>,
    /// The demo device instead of a real one.
    pub demo: bool,
    /// Pointer move scale, pixels per point.
    pub scale: f32,
    /// Seconds before the screen dims.
    pub dim_after_s: u32,
    /// Dark theme.
    pub dark: bool,
}

impl Default for DemoValues {
    fn default() -> Self {
        Self {
            pick: Pick::Auto,
            addresses: vec!["100.64.0.7:7590".to_owned()],
            demo: false,
            scale: 2.0,
            dim_after_s: 30,
            dark: true,
        }
    }
}

/// The largest move scale the demo takes.
const SCALE_MAX: f32 = 8.0;

/// `HOST:PORT` with a port number.
fn check_address(s: &str) -> Result<(), String> {
    match s.rsplit_once(':') {
        Some((host, port)) if !host.is_empty() && port.parse::<u16>().is_ok() => Ok(()),
        _ => Err(format!("{s} is not HOST:PORT")),
    }
}

/// The gallery page's state: the panel's state and the values it edits.
#[derive(Clone, Debug)]
pub struct SettingsGallery {
    /// The panel's own state.
    pub state: SettingsState,
    /// The values.
    pub values: DemoValues,
    /// Times Close was clicked.
    pub closed: usize,
    /// The version the About category shows: the crate's; tests fix it so a release leaves their snapshots alone.
    pub version: &'static str,
}

impl Default for SettingsGallery {
    fn default() -> Self {
        Self {
            state: SettingsState::default(),
            values: DemoValues::default(),
            closed: 0,
            version: env!("CARGO_PKG_VERSION"),
        }
    }
}

impl SettingsGallery {
    /// The page in one theme on its background.
    pub fn themed(&mut self, ui: &mut Ui, theme: Theme) {
        ui.set_style(ui.ctx().style_of(theme));
        let t = Tokens::of(ui.ctx(), theme);
        Frame::new().fill(t.colors.bg).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            self.ui(ui);
        });
    }

    /// The panel in the space `ui` has.
    pub fn ui(&mut self, ui: &mut Ui) {
        let defaults = DemoValues::default();
        let v = &mut self.values;
        let version = self.version;
        let r: SettingsResponse = SettingsPanel::new("gallery.settings")
            .close_button(true)
            .show(ui, &mut self.state, |s| {
                s.category("device", "Device", "Which device the remote drives", |s| {
                    s.custom("device.status", &["connected", "status"], |ui| {
                        let text = if v.demo {
                            "Connected to the demo device"
                        } else {
                            "Connected to 100.64.0.7:7590: saved address, nothing found on the network"
                        };
                        notice(ui, crate::Tone::Accent, text);
                    });
                    s.section("Choice", |s| {
                        s.value(
                            Setting::new("device.pick", "Pick")
                                .description("How the remote finds its device")
                                .keywords(&["discovery", "auto", "lan"])
                                .default_text("Automatic"),
                            &mut v.pick,
                            &defaults.pick,
                            |ui, pick| {
                                Segmented::new(pick)
                                    .item(Pick::Auto, "Automatic", "The only device on the network")
                                    .item(Pick::Saved, "Saved only", "The saved addresses alone")
                                    .show(ui)
                            },
                        );
                        s.value(
                            Setting::new("device.demo", "Demo device")
                                .description("A device in the app itself, to try the remote")
                                .keywords(&["fake", "test"])
                                .default_text("off"),
                            &mut v.demo,
                            &defaults.demo,
                            |ui, on| ui.add(ToggleChip::new(on, "Demo")),
                        );
                    });
                    s.section("Addresses", |s| {
                        let problem = v
                            .addresses
                            .is_empty()
                            .then_some("No address: away from home nothing is dialled");
                        s.value(
                            Setting::new("device.addresses", "Saved addresses")
                                .description("Tried in order after a device found on the network")
                                .keywords(&["ip", "host", "port", "fallback"])
                                .default_text(defaults.addresses.join(", "))
                                .problem(problem)
                                .disabled_because(v.demo.then_some("the demo device is on")),
                            &mut v.addresses,
                            &defaults.addresses,
                            |ui, list| {
                                ListEditor::new("device.addresses", list)
                                    .validate(check_address)
                                    .hint("HOST:PORT")
                                    .item_tooltip("An address the remote dials")
                                    .empty_text("No saved address")
                                    .show(ui)
                            },
                        );
                    });
                });
                s.category("pointer", "Touchpad", "How finger moves turn into pointer moves", |s| {
                    let problem = (v.scale > SCALE_MAX / 2.0)
                        .then(|| format!("Above {} the pointer jumps past small targets", SCALE_MAX / 2.0));
                    s.value(
                        Setting::new("pointer.scale", "Move scale")
                            .description("Screen pixels per point of finger move")
                            .keywords(&["speed", "sensitivity", "px"])
                            .default_text("2.0 px/pt")
                            .problem(problem),
                        &mut v.scale,
                        &defaults.scale,
                        |ui, scale| {
                            ui.add(
                                ScalarField::new(scale)
                                    .unit("px/pt")
                                    .range(0.25..=f64::from(SCALE_MAX)),
                            )
                        },
                    );
                });
                s.category("screen", "Screen", "Dimming and theme", |s| {
                    s.value(
                        Setting::new("screen.dim", "Dim after")
                            .description("Seconds without a touch before the screen dims")
                            .keywords(&["sleep", "timeout", "s"])
                            .default_text("30 s"),
                        &mut v.dim_after_s,
                        &defaults.dim_after_s,
                        |ui, s| ui.add(ScalarField::new(s).unit("s").range(5.0..=600.0)),
                    );
                    s.value(
                        Setting::new("screen.dark", "Dark theme")
                            .description("Light text on a dark background")
                            .keywords(&["colour", "color", "light"])
                            .default_text("on"),
                        &mut v.dark,
                        &defaults.dark,
                        |ui, on| ui.add(ToggleChip::new(on, "Dark")),
                    );
                });
                s.category("about", "About", "Version and reset", |s| {
                    s.row(
                        Setting::new("about.version", "Version")
                            .description("The build this gallery runs")
                            .keywords(&["build", "sha"]),
                        |ui| ve_basics::copyable_label(ui, version),
                    );
                });
            });
        self.closed += usize::from(r.close_clicked);
    }
}
