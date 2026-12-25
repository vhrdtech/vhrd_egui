//! The crash notice: the last run of the app closed unexpectedly, shown once at the next start (CHR-55).

use std::path::{Path, PathBuf};

use egui::{Button, Id, RichText, ScrollArea, Ui};
use ve_launch::crash::{self, CrashNote};
use ve_launch::{Install, StateError};
use ve_theme::Tokens;

/// The button that brings back what was open when the app closed.
pub const REOPEN: &str = "Reopen what was open";
/// The button that starts a bug report with the crash note in it.
pub const REPORT: &str = "Report it";
/// The menu button with the crash note.
pub const CRASH_NOTE: &str = "Crash note";
/// The button that hides the notice for this run.
pub const DISMISS: &str = "Dismiss";
/// The height of the stderr tail in the note's menu, in points.
const TAIL_HEIGHT: f32 = 240.0;

/// The last run's crash, as the launcher noted it, for [`UpdateBar::crash`](crate::UpdateBar::crash).
///
/// "APP closed unexpectedly 5 min ago: signal 6 (SIGABRT)", the crash note in a menu, and [`REOPEN`], which calls the
/// hook the app fills with [`CrashNotice::reopen`]. Taking the notice marks the note seen, so it shows at one start
/// only; [`DISMISS`] hides it for the rest of that run.
pub struct CrashNotice {
    app: String,
    path: PathBuf,
    note: CrashNote,
    reopen: Option<Box<dyn Fn()>>,
    report: Option<Box<dyn Fn()>>,
}

impl CrashNotice {
    /// The crash the launcher noted since the app last looked, for `app` (its name as people see it), and marks it
    /// seen. Reads files: call it once at the start, before the first frame.
    ///
    /// # Errors
    ///
    /// The install's state or the note could not be read or changed.
    pub fn take(install: &Install, app: impl Into<String>) -> Result<Option<Self>, StateError> {
        Ok(crash::take_unseen(install)?.map(|(path, note)| Self::new(app, path, note)))
    }

    /// The notice of `note`, read from `path`.
    pub fn new(app: impl Into<String>, path: PathBuf, note: CrashNote) -> Self {
        Self {
            app: app.into(),
            path,
            note,
            reopen: None,
            report: None,
        }
    }

    /// What [`REOPEN`] does: open the workspace the app saved. Without it the button is off and says why.
    #[must_use]
    pub fn reopen(mut self, hook: impl Fn() + 'static) -> Self {
        self.reopen = Some(Box::new(hook));
        self
    }

    /// What [`REPORT`] does: open the app's bug report with the note in it. It must send nothing by itself. Without it
    /// there is no such button. The notice stays, for [`REOPEN`].
    #[must_use]
    pub fn report(mut self, hook: impl Fn() + 'static) -> Self {
        self.report = Some(Box::new(hook));
        self
    }

    /// The note.
    pub fn note(&self) -> &CrashNote {
        &self.note
    }

    /// Where the note lies.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The note as text, for the clipboard or a report.
    pub fn text(&self) -> String {
        format!(
            "{} {} closed unexpectedly: {}\n{}\n\n{}",
            self.app,
            self.note.release,
            self.note.ended,
            self.path.display(),
            self.note.stderr_tail
        )
    }

    /// Draws the notice unless it was dismissed in this run; `id` keeps that. In one row it is as high as a bar's slot:
    /// the buttons come first, and the sentence, without the app's name beside it, is cut where they leave it no room.
    pub(crate) fn show(&self, ui: &mut Ui, id: Id, (now, is_one_row): (i64, bool)) {
        if ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
            return;
        }
        let tokens = Tokens::of_ui(ui);
        let ramp = tokens.colors.status.error;
        let ended = self.ended(now);
        let said = if is_one_row {
            format!("Closed {ended}")
        } else {
            format!("{} closed {ended}", self.app)
        };
        let text = RichText::new(&said).color(ramp.solid);
        egui::Frame::new()
            .fill(ramp.soft)
            .stroke(egui::Stroke::new(tokens.stroke.thin, ramp.line))
            .corner_radius(tokens.radius.m)
            .inner_margin(egui::Margin::from(egui::vec2(
                tokens.space.m,
                tokens.space.xs,
            )))
            .show(ui, |ui| {
                if is_one_row {
                    let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
                    let from_the_right = egui::Layout::right_to_left(egui::Align::Center);
                    ui.allocate_ui_with_layout(size, from_the_right, |ui| {
                        self.dismiss_button(ui, id);
                        self.note_button(ui);
                        self.report_button(ui);
                        self.reopen_button(ui, id);
                        ui.add(egui::Label::new(text).truncate())
                            .on_hover_text(&said);
                    });
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(text);
                        self.reopen_button(ui, id);
                        self.report_button(ui);
                        self.note_button(ui);
                        self.dismiss_button(ui, id);
                    });
                }
            });
    }

    /// How the last run ended: the end of a sentence.
    fn ended(&self, now: i64) -> String {
        let since = self.note.time.duration_since(std::time::UNIX_EPOCH);
        let when = since
            .map(|d| ve_basics::ago(i64::try_from(d.as_secs()).unwrap_or(i64::MAX), now))
            .map(|when| format!(" {when}"))
            .unwrap_or_default();
        format!("unexpectedly{when}: {}.", self.note.ended)
    }

    fn reopen_button(&self, ui: &mut Ui, id: Id) {
        let b = ui.add_enabled(self.reopen.is_some(), Button::new(REOPEN));
        let b = match &self.reopen {
            Some(_) => b.on_hover_text("Opens what was open when it closed."),
            None => b.on_disabled_hover_text(format!("{} keeps no workspace to reopen.", self.app)),
        };
        if b.clicked()
            && let Some(reopen) = &self.reopen
        {
            reopen();
            ui.data_mut(|d| d.insert_temp(id, true));
        }
    }

    /// Nothing where the app takes no reports.
    fn report_button(&self, ui: &mut Ui) {
        let Some(report) = &self.report else { return };
        let b = ui.button(REPORT).on_hover_text(
            "Opens a bug report with the crash note in it. You see all of it, and nothing leaves until you click a \
             way out there.",
        );
        if b.clicked() {
            report();
        }
    }

    fn note_button(&self, ui: &mut Ui) {
        ui.menu_button(CRASH_NOTE, |ui| self.menu(ui))
            .response
            .on_hover_text("What the launcher noted: the exit and the last lines of stderr.");
    }

    fn dismiss_button(&self, ui: &mut Ui, id: Id) {
        let b = ui
            .button(DISMISS)
            .on_hover_text("Hides this notice; the note stays in the crash folder.");
        if b.clicked() {
            ui.data_mut(|d| d.insert_temp(id, true));
        }
    }

    /// The note's menu: release, exit, file, stderr tail; copy and open.
    fn menu(&self, ui: &mut Ui) {
        ui.set_min_width(420.0);
        ui.label(format!(
            "Release {}: {}",
            self.note.release, self.note.ended
        ));
        ui.label(RichText::new(self.path.display().to_string()).weak());
        ui.separator();
        if self.note.stderr_tail.is_empty() {
            ui.label(RichText::new("Nothing on stderr.").weak());
        } else {
            ScrollArea::vertical()
                .max_height(TAIL_HEIGHT)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.label(RichText::new(&self.note.stderr_tail).monospace());
                });
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button("Copy")
                .on_hover_text("Copies the note, for a bug report.")
                .clicked()
            {
                ui.ctx().copy_text(self.text());
            }
            if ui
                .button("Open file")
                .on_hover_text("Opens the note in the system's viewer.")
                .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                    "file://{}",
                    self.path.display()
                )));
            }
        });
    }
}

impl std::fmt::Debug for CrashNotice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CrashNotice")
            .field("app", &self.app)
            .field("path", &self.path)
            .field("note", &self.note)
            .field("reopen", &self.reopen.is_some())
            .field("report", &self.report.is_some())
            .finish()
    }
}
