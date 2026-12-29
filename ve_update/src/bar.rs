//! The bar: the running version and its menu of kept releases, or a newer installed release with Restart.

use egui::{Button, Id, Response, RichText, Ui};
use ve_release::view::{Fate, Release, Releases, Running, Tone, UpdateState, Updates, View};
use ve_theme::Tokens;

use crate::crash::CrashNotice;
use crate::progress;
use crate::relaunch::Relaunch;

/// The Restart button's text.
pub const RESTART: &str = "Restart";
/// A kept release's switch button.
pub const SWITCH: &str = "Switch to this one";
/// The menu's button that checks for a newer release now.
pub const CHECK: &str = "Check for updates";
/// The button that downloads an available release.
pub const DOWNLOAD: &str = "Download";
/// How long "Up to date" stays in the bar after a check a person asked for, in seconds.
pub(crate) const UP_TO_DATE_SHOWN: i64 = 10;
/// The confirm step's buttons: the safe one stands out.
const KEEP_RUNNING: &str = "Keep running";
const RESTART_ANYWAY: &str = "Restart anyway";

/// The update bar of a native app, for its title or status bar (CHR-9).
///
/// The running version, whose menu lists the kept releases with [`SWITCH`]; once the installed release is not the
/// running one, "New version installed: VERSION (commit, age)", or "Switched to VERSION" after a way back, and
/// [`RESTART`]. A download shows its speed and time left, with [`PAUSE`](crate::PAUSE). Restart plans a [`Relaunch`] and
/// closes the window; while [`UpdateBar::busy`] says why, it asks first.
///
/// ```no_run
/// # fn f(ui: &mut egui::Ui, releases: &dyn ve_update::Releases, relaunch: &ve_update::Relaunch) {
/// ve_update::UpdateBar::new(releases, relaunch)
///     .busy(Some("A card waits for your answer: it comes back after the restart."))
///     .show(ui);
/// # }
/// ```
#[derive(Clone, Copy)]
pub struct UpdateBar<'a> {
    pub(crate) releases: &'a dyn Releases,
    pub(crate) relaunch: &'a Relaunch,
    pub(crate) crash: Option<&'a CrashNotice>,
    pub(crate) busy: Option<&'a str>,
    pub(crate) now_unix: Option<i64>,
    pub(crate) id: Id,
    /// Drawn beside the top bar's badge ([`crate::UpdateBadge`]): the badge and its hover carry the version and
    /// what is new, so the parts here are short.
    pub(crate) compact: bool,
}

impl<'a> UpdateBar<'a> {
    /// The bar over `releases`; Restart plans into `relaunch`.
    pub fn new(releases: &'a dyn Releases, relaunch: &'a Relaunch) -> Self {
        Self {
            releases,
            relaunch,
            crash: None,
            busy: None,
            now_unix: None,
            id: Id::unique("ve_update_bar"),
            compact: false,
        }
    }

    /// Why a restart now would interrupt something: Restart then asks first, showing this.
    pub fn busy(mut self, why: Option<&'a str>) -> Self {
        self.busy = why;
        self
    }

    /// The last run's crash: shown first, until dismissed (CHR-55).
    pub fn crash(mut self, notice: Option<&'a CrashNotice>) -> Self {
        self.crash = notice;
        self
    }

    /// The time ages are counted to, in Unix seconds; the system clock by default.
    pub fn now_unix(mut self, now: i64) -> Self {
        self.now_unix = Some(now);
        self
    }

    /// Another id, for a second bar in one window.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id = Id::unique(("ve_update_bar", salt));
        self
    }

    /// Draws the bar.
    pub fn show(self, ui: &mut Ui) -> Response {
        let view = self.releases.view();
        let now = self.now();
        ui.horizontal_wrapped(|ui| self.parts(ui, &view, now))
            .response
    }

    /// The time ages are counted to, in Unix seconds.
    pub(crate) fn now(&self) -> i64 {
        self.now_unix.unwrap_or_else(now_unix)
    }

    /// Every part of the bar; the compact bar leaves the version to the badge.
    pub(crate) fn parts(&self, ui: &mut Ui, view: &View, now: i64) {
        if ui.data(|d| d.get_temp::<bool>(self.id)).unwrap_or(false) {
            if self.busy.is_some() {
                self.confirm(ui);
                return;
            }
            // what made Restart ask is over: no question left to answer
            ui.data_mut(|d| d.remove::<bool>(self.id));
        }
        if let Some(c) = self.crash {
            c.show(ui, self.id.with("crash"), (now, self.compact));
        }
        if !self.compact {
            self.versions(ui, view, now);
        }
        if let Some(newer) = view.newer() {
            self.newer(ui, view, newer, now);
        }
        if let Some(updates) = &view.updates {
            self.updates(ui, updates, now);
            progress::ready(ui, self.releases, updates);
        }
        if let Some(w) = &view.working {
            ui.spinner();
            ui.label(RichText::new(w).weak());
        }
        if let Some(p) = &view.problem {
            ui.colored_label(Tokens::of_ui(ui).colors.crit, p);
        }
    }

    /// The running version as a menu button; the menu lists every kept release.
    fn versions(&self, ui: &mut Ui, view: &View, now: i64) {
        let running = match &view.running {
            Running::Release(id) => view.release(id).map_or_else(|| id.clone(), Release::label),
            Running::Other(what) => what.clone(),
        };
        let r = ui.menu_button(RichText::new(&running).weak(), |ui| {
            menu(ui, self.releases, view, now);
        });
        r.response.on_hover_text(format!(
            "Runs {running}. Click for the kept releases: switch to one to go back or forward."
        ));
    }

    /// The installed release that does not run yet, and Restart.
    fn newer(&self, ui: &mut Ui, view: &View, newer: &Release, now: i64) {
        if self.compact {
            if view.went_back() {
                ui.label(
                    RichText::new(format!("Switched to {}", newer.version))
                        .color(Tokens::of_ui(ui).colors.status.info.solid),
                )
                .on_hover_text(format!(
                    "{} is installed. {RESTART} runs it.",
                    newer.label()
                ));
            }
            self.restart_button(ui, view, newer);
            return;
        }
        let tokens = Tokens::of_ui(ui);
        let ramp = tokens.colors.status.info;
        let age = newer
            .installed_unix
            .map(|t| format!(", {}", ve_basics::ago(t, now)))
            .unwrap_or_default();
        egui::Frame::new()
            .fill(ramp.soft)
            .stroke(egui::Stroke::new(tokens.stroke.thin, ramp.line))
            .corner_radius(tokens.radius.m)
            .inner_margin(egui::Margin::from(egui::vec2(
                tokens.space.m,
                tokens.space.xs,
            )))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(if view.went_back() {
                            format!("Switched to {}", newer.label())
                        } else {
                            format!("New version installed: {}{age}", newer.label())
                        })
                        .color(ramp.solid),
                    )
                    .on_hover_text(format!(
                        "{RESTART} runs it; until then this window stays as it is."
                    ));
                    self.restart_button(ui, view, newer);
                });
            });
    }

    /// [`RESTART`], off with the reason while a switch runs or no program is known; asks first while busy.
    fn restart_button(&self, ui: &mut Ui, view: &View, newer: &Release) {
        let blocked = match (&view.working, self.releases.program()) {
            (Some(w), _) => Some(format!("Not now: {w}.")),
            (None, Err(why)) => Some(format!("Can't restart: {why}")),
            (None, Ok(_)) => None,
        };
        let b = ui.add_enabled(blocked.is_none(), Button::new(RESTART));
        let b = match &blocked {
            Some(why) => b.on_disabled_hover_text(why),
            None => b.on_hover_text(format!(
                "Closes this window and starts {} with the same arguments.",
                newer.label()
            )),
        };
        if b.clicked() {
            if self.busy.is_some() {
                ui.data_mut(|d| d.insert_temp(self.id, true));
            } else {
                self.restart(ui);
            }
        }
    }

    /// The update check's state: shown while it works, when it failed, when a release waits for its download, and
    /// briefly after a check a person asked for.
    fn updates(&self, ui: &mut Ui, updates: &Updates, now: i64) {
        let tokens = Tokens::of_ui(ui);
        match &updates.state {
            UpdateState::Idle | UpdateState::Checking { manual: false } => {}
            UpdateState::UpToDate { manual } => {
                let recent = updates
                    .last_checked_unix
                    .is_some_and(|t| now - t < UP_TO_DATE_SHOWN);
                if *manual && recent {
                    ui.label(RichText::new("Up to date").weak())
                        .on_hover_text(checked_line(updates, now));
                }
            }
            UpdateState::Checking { manual: true } => {
                ui.spinner();
                ui.label(RichText::new("Checking for updates").weak());
            }
            UpdateState::Available { version, size } => {
                let text = if self.compact {
                    format!("{version} available")
                } else {
                    format!("New version {version} available")
                };
                ui.label(RichText::new(text).color(tokens.colors.status.info.solid));
                let b = ui.button(DOWNLOAD).on_hover_text(format!(
                    "Downloads {}, checks its signature, then offers {}.",
                    ve_basics::trim::bytes_text(*size),
                    if updates.held.is_some() {
                        "the switch to it"
                    } else {
                        RESTART
                    }
                ));
                if b.clicked() {
                    self.releases.download();
                }
            }
            UpdateState::Downloading { .. } | UpdateState::Paused { .. } => {
                progress::download(
                    ui,
                    self.releases,
                    &updates.state,
                    (self.id.with("download"), now),
                );
            }
            UpdateState::Verifying { version } => {
                ui.spinner();
                ui.label(RichText::new(format!("Verifying {version}")).weak());
            }
            UpdateState::Failed { reason } => {
                let text = if self.compact {
                    "Update failed".to_owned()
                } else {
                    format!("Update failed: {reason}")
                };
                ui.colored_label(tokens.colors.crit, text)
                    .on_hover_text(format!(
                        "{}What runs and what is installed stay as they were. {}",
                        if self.compact {
                            format!("Update failed: {reason}. ")
                        } else {
                            String::new()
                        },
                        checked_line(updates, now)
                    ));
            }
        }
    }

    /// Restart while busy: what it interrupts, and the choice; keeping it running is the prominent one.
    fn confirm(&self, ui: &mut Ui) {
        let tokens = Tokens::of_ui(ui);
        let ramp = tokens.colors.status.warning;
        egui::Frame::new()
            .fill(ramp.soft)
            .stroke(egui::Stroke::new(tokens.stroke.thin, ramp.line))
            .corner_radius(tokens.radius.m)
            .inner_margin(egui::Margin::from(egui::vec2(
                tokens.space.m,
                tokens.space.xs,
            )))
            .show(ui, |ui| {
                // one row, as a status bar has: the answers always show, and the question takes the room left,
                // cut short with its whole text on hover
                ui.horizontal(|ui| {
                    let why = self.busy.unwrap_or("The app is busy.");
                    let keep = RichText::new(KEEP_RUNNING).strong();
                    let answers = button_width(ui, keep.clone())
                        + button_width(ui, RichText::new(RESTART_ANYWAY))
                        + 2.0 * ui.spacing().item_spacing.x;
                    let room = (ui.available_width() - answers).max(ui.spacing().interact_size.x);
                    ui.scope(|ui| {
                        ui.set_max_width(room);
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{why} Restart anyway?")).color(ramp.solid),
                            )
                            .truncate(),
                        );
                    });
                    if ui.add(Button::new(keep)).clicked() {
                        ui.data_mut(|d| d.remove::<bool>(self.id));
                    }
                    if ui.button(RESTART_ANYWAY).clicked() {
                        ui.data_mut(|d| d.remove::<bool>(self.id));
                        self.restart(ui);
                    }
                });
            });
    }

    fn restart(&self, ui: &Ui) {
        if let Ok(program) = self.releases.program() {
            self.relaunch.request(ui.ctx(), program);
        }
    }
}

/// The width of a button showing `text`, in points.
fn button_width(ui: &Ui, text: RichText) -> f32 {
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    galley.size().x + 2.0 * ui.spacing().button_padding.x
}

/// The menu of kept releases, newest first: each with its label, age and note, and [`SWITCH`].
pub(crate) fn menu(ui: &mut Ui, releases: &dyn Releases, view: &View, now: i64) {
    let tokens = Tokens::of_ui(ui);
    ui.set_min_width(320.0);
    if let Some(updates) = &view.updates {
        if progress::counts_seconds(updates, now) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        }
        update_check(ui, releases, updates, now);
        if let Some(id) = &updates.held {
            let chosen = view.release(id).map_or_else(|| id.clone(), Release::label);
            progress::held(ui, releases, updates, &chosen);
        }
        ui.separator();
        progress::newest_row(ui, releases, updates, now);
    }
    if view.releases.is_empty() {
        ui.label(RichText::new("No kept releases: this build was not installed.").weak());
    }
    for r in &view.releases {
        let running = matches!(&view.running, Running::Release(id) if *id == r.id);
        let installed = view.installed.as_deref() == Some(r.id.as_str());
        ui.horizontal(|ui| {
            let mut line = r.label();
            if let Some(t) = r.installed_unix {
                line.push_str(&format!(" · {}", ve_basics::ago(t, now)));
            }
            ui.label(RichText::new(line).strong());
            for (on, word) in [(running, "runs"), (installed, "installed")] {
                if on {
                    ui.label(RichText::new(word).color(tokens.colors.accent));
                }
            }
            let newest = view.updates.as_ref().and_then(|u| u.newest.as_ref());
            if newest.is_some_and(|n| matches!(&n.fate, Fate::Ready(id) if *id == r.id)) {
                ui.label(RichText::new("newest, ready").color(tokens.colors.good))
                    .on_hover_text(progress::ready_hover());
            }
        });
        if let Some(note) = &r.note {
            let color = match r.tone {
                Tone::Good => tokens.colors.good,
                Tone::Bad => tokens.colors.crit,
                Tone::Neutral => tokens.colors.text_muted,
            };
            ui.colored_label(color, note);
        }
        let why_not = if installed {
            Err(if running {
                "Installed and running already.".to_owned()
            } else {
                format!("Installed already: {RESTART} starts it.")
            })
        } else if let Some(w) = &view.working {
            Err(format!("Not now: {w}."))
        } else {
            r.switch.clone()
        };
        let hover = match &why_not {
            Err(why) => why.clone(),
            Ok(()) => format!(
                "Installs {} again in place of the installed release; {RESTART} then runs it.",
                r.label()
            ),
        };
        let clicked = ui
            .push_id(&r.id, |ui| {
                ui.add_enabled(why_not.is_ok(), Button::new(SWITCH))
                    .on_disabled_hover_text(&hover)
                    .on_hover_text(&hover)
                    .clicked()
            })
            .inner;
        if clicked && why_not.is_ok() {
            releases.switch(&r.id);
            ui.close();
        }
        ui.separator();
    }
}

/// The menu's head: [`CHECK`], when the last check ran and what it saw, what a check sends.
fn update_check(ui: &mut Ui, releases: &dyn Releases, updates: &Updates, now: i64) {
    let why_not = match (&updates.check, updates.busy()) {
        (Err(why), _) => Err(why.clone()),
        (Ok(()), true) => Err("A check or download runs already.".to_owned()),
        (Ok(()), false) => Ok(()),
    };
    let hover = match &why_not {
        Err(why) => why.clone(),
        Ok(()) => "Asks for the newest release now.".to_owned(),
    };
    let b = ui
        .add_enabled(why_not.is_ok(), Button::new(CHECK))
        .on_disabled_hover_text(&hover)
        .on_hover_text(&hover);
    if b.clicked() && why_not.is_ok() {
        releases.check();
    }
    ui.label(RichText::new(checked_line(updates, now)).weak());
    if let UpdateState::Failed { reason } = &updates.state {
        ui.colored_label(
            Tokens::of_ui(ui).colors.crit,
            format!("Last check failed: {reason}"),
        );
    }
    ui.add(egui::Label::new(RichText::new(&updates.about).weak()).wrap());
}

/// "Last checked 2 h ago, newest seen 0.28.0", or "Not checked yet".
fn checked_line(updates: &Updates, now: i64) -> String {
    let mut line = match updates.last_checked_unix {
        Some(t) => format!("Last checked {}", ve_basics::ago(t, now)),
        None => "Not checked yet".to_owned(),
    };
    if let Some(v) = &updates.newest_seen {
        line.push_str(&format!(", newest seen {v}"));
    }
    line
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
