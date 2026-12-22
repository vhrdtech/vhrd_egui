//! A section of a panel that closes to one line.

use egui::collapsing_header::{CollapsingState, paint_default_icon};
use egui::{Align, Id, Label, Layout, Response, RichText, Sense, Ui, vec2};
use ve_theme::{Tokens, Tone, UiExt as _};

use crate::AddUi;

/// What a [`Fold`] gives back.
pub struct FoldResponse<R> {
    /// The title; a click on it opens and closes the fold.
    pub title: Response,
    /// Whether the body shows after this frame.
    pub open: bool,
    /// What the body returned, while it shows.
    pub body: Option<R>,
}

/// A section of a device panel: a triangle and a title, a state badge, a muted summary, actions at the right, the
/// body below along a thin line. The summary says what the body holds, so a closed fold hides nothing.
///
/// Flat, for sections straight on a panel; [`ve_theme::props::SubPane`] is the boxed one of a property pane.
pub struct Fold<'a> {
    id_salt: Id,
    title: String,
    about: String,
    summary: Option<String>,
    badge: Option<(String, Tone, String)>,
    actions: Option<AddUi<'a>>,
    closed_because: Option<String>,
    default_open: bool,
}

impl<'a> Fold<'a> {
    /// A fold titled `title`, open at first; `about` is the title's tooltip. Its state is kept under `id_salt`.
    pub fn new(
        id_salt: impl egui::AsIdSalt,
        title: impl Into<String>,
        about: impl Into<String>,
    ) -> Self {
        Self {
            id_salt: Id::new("ve_device::Fold").with(id_salt),
            title: title.into(),
            about: about.into(),
            summary: None,
            badge: None,
            actions: None,
            closed_because: None,
            default_open: true,
        }
    }

    /// What the body holds, in a few words; cut at the actions when the panel is narrow.
    pub fn summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// The section's state as a badge after the title, with its `reason` on hover.
    pub fn badge(mut self, text: impl Into<String>, tone: Tone, reason: impl Into<String>) -> Self {
        self.badge = Some((text.into(), tone, reason.into()));
        self
    }

    /// Buttons at the right end of the title line, laid out from the right.
    pub fn actions(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.actions = Some(Box::new(add));
        self
    }

    /// Keeps the fold closed while there is a reason, shown on hover of the triangle. The fold then returns to how
    /// the person left it.
    pub fn closed_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.closed_because = why.map(Into::into);
        self
    }

    /// Whether the fold is open before the person touches it.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Draws the title line and, while open, `body`.
    pub fn show<R>(self, ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> FoldResponse<R> {
        let id = ui.make_persistent_id(self.id_salt);
        if let Some(why) = self.closed_because.clone() {
            let title = ui
                .horizontal(|ui| {
                    let size = vec2(ui.spacing().indent, ui.spacing().icon_width);
                    let gap = std::mem::take(&mut ui.spacing_mut().item_spacing.x);
                    let (rect, triangle) = ui.allocate_exact_size(size, Sense::hover());
                    // The size and place egui gives the triangle of a fold that moves.
                    let (mut icon, _) = ui.spacing().icon_rectangles(rect);
                    icon.set_center(egui::pos2(
                        rect.left() + ui.spacing().indent / 2.0,
                        rect.center().y,
                    ));
                    ui.spacing_mut().item_spacing.x = gap;
                    paint_default_icon(ui, 0.0, &triangle.clone().with_new_rect(icon));
                    triangle.on_hover_text(why);
                    self.title_line(ui)
                })
                .inner;
            return FoldResponse {
                title,
                open: false,
                body: None,
            };
        }
        let state = CollapsingState::load_with_default_open(ui.ctx(), id, self.default_open);
        let mut title = None;
        let mut header = state.show_header(ui, |ui| title = Some(self.title_line(ui)));
        if title.as_ref().is_some_and(Response::clicked) {
            header.toggle();
        }
        let open = header.is_open();
        let (triangle, _, body) = header.body(body);
        FoldResponse {
            title: title.unwrap_or(triangle),
            open,
            body: body.map(|b| b.inner),
        }
    }

    /// The line beside the triangle; the title's response.
    fn title_line(self, ui: &mut Ui) -> Response {
        let muted = Tokens::of_ui(ui).colors.text_muted;
        // CLICK alone: the triangle already takes the keyboard focus.
        let title = Label::new(self.title).selectable(false).sense(Sense::CLICK);
        let title = ui.add(title).on_hover_text(self.about);
        if let Some((text, tone, reason)) = self.badge {
            ui.badge(text, tone, reason);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(actions) = self.actions {
                actions(ui);
            }
            if let Some(summary) = self.summary {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(RichText::new(summary).color(muted)).truncate());
                });
            }
        });
        title
    }
}
