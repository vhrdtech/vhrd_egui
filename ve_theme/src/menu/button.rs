//! [`IconButton`] and [`LinkButton`]: the panel's own small tools.

use egui::{
    CornerRadius, Rect, Response, Sense, Ui, Vec2, Widget, WidgetInfo, WidgetType, pos2, vec2,
};

use super::look::Look;
use super::picture::Picture;
use super::say::{Say, says};

/// Side of an icon button, points.
const ICON_BUTTON: f32 = 26.0;
/// Height of a link button, points.
const LINK_HEIGHT: f32 = 24.0;
/// Between a link's picture and its text, points.
const LINK_GAP: f32 = 5.0;

/// A square button of a picture alone, for a [`Header`](super::Header): pin, hide.
#[must_use = "pass it to ui.add()"]
pub struct IconButton {
    name: String,
    picture: Picture,
    on: Option<bool>,
    say: Say,
}

impl IconButton {
    /// A button showing `picture`, called `name` by assistive tools and in its tooltip until it has one.
    pub fn new(picture: Picture, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            picture,
            on: None,
            say: Say::default(),
        }
    }

    /// A button that holds a state, marked while `on`: pinned.
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    says!();
}

impl Widget for IconButton {
    fn ui(mut self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let (id, rect) = ui.allocate_space(Vec2::splat(ICON_BUTTON));
        let part = self.say.place(ui, rect, id, Sense::click());
        let radius = look.tokens.radius.m;
        let on = self.on == Some(true);
        if on {
            part.painter.rect_filled(rect, radius, look.wash);
        } else if part.hot() {
            part.painter.rect_filled(rect, radius, look.raised);
        }
        let ink = if on {
            look.tokens
                .legible(look.primary, look.tokens.colors.surface)
        } else if part.hot() {
            look.ink
        } else {
            look.label
        };
        self.picture.paint(&part.painter, &look.tokens, rect, ink);
        look.focus_ring(&part.painter, rect, radius, &part.r);
        part.r
            .widget_info(|| toggle_info(self.on, part.on, &self.name));
        // its picture is all it shows, so the name comes also without a tooltip
        self.say.tooltip.get_or_insert_default();
        self.say.on(part.r, &self.name)
    }
}

/// A button for assistive tools: with a state when it holds one.
fn toggle_info(on: Option<bool>, enabled: bool, name: &str) -> WidgetInfo {
    match on {
        Some(on) => WidgetInfo::selected(WidgetType::Button, enabled, on, name),
        None => WidgetInfo::labeled(WidgetType::Button, enabled, name),
    }
}

/// A quiet button of a picture and a text, for a [`footer`](super::footer) or a row: "Reset size".
#[must_use = "pass it to ui.add()"]
pub struct LinkButton {
    text: String,
    picture: Option<Picture>,
    on: Option<bool>,
    say: Say,
}

impl LinkButton {
    /// A button saying `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            picture: None,
            on: None,
            say: Say::default(),
        }
    }

    /// `picture` before the text.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    /// A button that holds a state, its text in the primary colour while `on`.
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    says!();
}

impl Widget for LinkButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let pad = look.tokens.space.s;
        let text = ui.painter().layout_no_wrap(
            self.text.clone(),
            look.caption_font(),
            egui::Color32::PLACEHOLDER,
        );
        let lead = self.picture.as_ref().map_or(0.0, |p| p.size().x + LINK_GAP);
        let size = vec2(2.0 * pad + lead + text.size().x, LINK_HEIGHT);
        let (id, rect) = ui.allocate_space(size);
        let part = self.say.place(ui, rect, id, Sense::click());
        let radius = CornerRadius::same(look.tokens.radius.m);
        if part.hot() {
            part.painter.rect_filled(rect, radius, look.raised);
        }
        let ink = if self.on == Some(true) {
            look.tokens
                .legible(look.primary, look.tokens.colors.surface)
        } else if part.hot() {
            look.ink
        } else {
            look.label
        };
        let left = rect.left() + pad;
        if let Some(picture) = &self.picture {
            let at = Rect::from_min_size(
                pos2(left, rect.center().y - picture.size().y * 0.5),
                picture.size(),
            );
            picture.paint(&part.painter, &look.tokens, at, ink);
        }
        let at = pos2(left + lead, rect.center().y - text.size().y * 0.5);
        part.painter.galley(at, text, ink);
        look.focus_ring(&part.painter, rect, radius.nw, &part.r);
        part.r
            .widget_info(|| toggle_info(self.on, part.on, &self.text));
        self.say.on(part.r, &self.text)
    }
}
