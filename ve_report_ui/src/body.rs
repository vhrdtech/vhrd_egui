//! The content of a part, shown whole: the same for the own report and for one from outside.

use egui::Ui;
use ve_i18n::t;
use ve_theme::Tone;
use ve_theme::props::{hint, notice};
use vhrd_report::Body;

use crate::picture::Picture;
use crate::rows::{Click, Rows};

enum Shown {
    Rows(Rows),
    Picture(Picture),
    /// A picture that cannot be shown: why.
    Broken(String),
}

/// A part's content and how it is shown.
pub(crate) struct BodyView {
    body: Body,
    shown: Shown,
}

impl BodyView {
    pub(crate) fn new(body: Body) -> Self {
        let shown = match &body {
            Body::Text(text) | Body::Own { text, .. } => Shown::Rows(Rows::of_text(text)),
            Body::Lines(lines) => Shown::Rows(Rows::of_lines(lines)),
            Body::Fields(fields) => Shown::Rows(Rows::of_fields(fields)),
            Body::Png(png) => match Picture::new(png) {
                Ok(picture) => Shown::Picture(picture),
                Err(e) => Shown::Broken(e.to_string()),
            },
        };
        Self { body, shown }
    }

    pub(crate) fn body(&self) -> &Body {
        &self.body
    }

    /// The content without the lines that were taken out.
    pub(crate) fn kept(&self) -> Body {
        match (&self.body, &self.shown) {
            (Body::Lines(lines), Shown::Rows(rows)) => Body::Lines(
                lines
                    .iter()
                    .enumerate()
                    .filter(|&(index, _)| !rows.is_out(index))
                    .map(|(_, line)| line.clone())
                    .collect(),
            ),
            (body, _) => body.clone(),
        }
    }

    /// The text as it is shown; `None` for a picture.
    pub(crate) fn text(&self) -> Option<String> {
        match &self.shown {
            Shown::Rows(rows) => Some(rows.text()),
            Shown::Picture(_) | Shown::Broken(_) => None,
        }
    }

    /// Shows all of it. With [`Click::TakesOut`] the lines of a log can be taken out, other content cannot.
    pub(crate) fn show(&mut self, ui: &mut Ui, click: Click) {
        match (&self.body, &mut self.shown) {
            (Body::Lines(_), Shown::Rows(rows)) if click == Click::TakesOut => {
                hint(ui, t!("lines-note", n = rows.len(), out = rows.out_count()));
                rows.show(ui, click);
            }
            (body, Shown::Rows(rows)) => {
                if let Body::Own { bytes, .. } = body {
                    hint(ui, t!("own-note", n = bytes.len()));
                }
                rows.show(ui, Click::Nothing);
            }
            (Body::Png(png), Shown::Picture(picture)) => picture.show(ui, png),
            (_, Shown::Broken(why)) => {
                notice(ui, Tone::Crit, t!("picture-broken", why = why.as_str()));
            }
            (_, Shown::Picture(_)) => {}
        }
    }
}
