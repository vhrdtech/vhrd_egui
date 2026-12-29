//! A report that somebody else made: read only, plain text, nothing in it to click but copy.

use egui::{Label, RichText, ScrollArea, Ui};
use ve_i18n::t;
use ve_theme::props::{Group, notice};
use ve_theme::{ActionButton, Tone, UiExt as _};
use vhrd_report::{Report, visible_line};

use crate::body::BodyView;
use crate::rows::Click;

struct OutsidePart {
    title: String,
    view: BodyView,
}

/// The view of a report from outside, as [`vhrd_report::read`] gives it.
///
/// Its head says that the sender wrote everything here, version and time too. An address in it is text, never a link;
/// its hidden characters are visible; its pictures are decoded within [`vhrd_report::limits`].
pub struct Outside {
    app: String,
    version: String,
    commit: String,
    time: String,
    parts: Vec<OutsidePart>,
}

impl Outside {
    /// The view of `report`.
    pub fn new(report: Report) -> Self {
        Self {
            app: visible_line(&report.app.id).into_owned(),
            version: visible_line(&report.app.version).into_owned(),
            commit: visible_line(&report.app.commit).into_owned(),
            time: report.time.to_string(),
            parts: report
                .parts
                .into_iter()
                .map(|part| OutsidePart {
                    title: visible_line(&part.title).into_owned(),
                    view: BodyView::new(part.body),
                })
                .collect(),
        }
    }

    /// Draws it into the room there is; it scrolls.
    pub fn show(&mut self, ui: &mut Ui) {
        notice(ui, Tone::Warn, t!("outside-head"));
        ui.add(
            Label::new(t!(
                "outside-claims",
                app = self.app.as_str(),
                version = self.version.as_str(),
                commit = self.commit.as_str(),
                time = self.time.as_str()
            ))
            .wrap(),
        );
        ScrollArea::vertical()
            .id_salt("outside")
            .auto_shrink(false)
            .show(ui, |ui| {
                for (index, part) in self.parts.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        Group::untitled().show(ui, |ui| part.show(ui));
                    });
                }
                if self.parts.is_empty() {
                    ui.muted_label(t!("outside-empty"));
                }
            });
    }
}

impl OutsidePart {
    fn show(&mut self, ui: &mut Ui) {
        ui.add(Label::new(RichText::new(&self.title).strong()).wrap());
        if let Some(text) = self.view.text() {
            let copy = ActionButton::new(t!("copy"), t!("copy.tooltip"));
            if ui.add(copy).clicked() {
                ui.ctx().copy_text(text);
            }
        }
        self.view.show(ui, Click::Nothing);
    }
}
