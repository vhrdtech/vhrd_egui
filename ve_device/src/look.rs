//! The colours, sizes and small marks every part is drawn with.

use std::sync::Arc;

use egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, pos2,
};
use ve_dash::Theme;
use ve_dash::{Status, StatusLight};
use ve_theme::number_font;
use ve_theme::segments::Picture;
use ve_theme::{Tokens, paint_disabled_hatch};

use crate::State;

/// A control's height, and the smallest target of a pointer.
pub(crate) const CONTROL_HEIGHT: f32 = 24.0;
/// A control's width where the caller sets none.
pub(crate) const CONTROL_WIDTH: f32 = 96.0;
/// A sign's side: its grid is as many points, so its lines are 1.3 points wide.
pub(crate) const SIGN: f32 = 16.0;
/// The thin mark under what is picked and the bar of work under way.
pub(crate) const EDGE: f32 = 2.0;
/// The status light's diameter.
pub(crate) const LIGHT: f32 = 8.0;

/// What a text is, which sets its font.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Font {
    /// The word beside a light, a value in words.
    Word,
    /// A mark on a scale.
    Tick,
    /// A control's label, a part's name.
    Label,
    /// The name of a device.
    Title,
    /// A quiet note.
    Note,
    /// A live number.
    Number,
    /// The one number a panel is about.
    Big,
}

/// The tokens of the ui's theme with the names the parts use.
pub(crate) struct Look {
    pub t: Arc<Tokens>,
    is_dark: bool,
    lights: Theme,
}

impl Look {
    pub fn of(ui: &Ui) -> Self {
        let t = Tokens::of_ui(ui);
        let lights = Theme::from_tokens(&t);
        Self {
            t,
            is_dark: ui.visuals().dark_mode,
            lights,
        }
    }

    /// Text that matters, the end mark of a limit.
    pub fn ink(&self) -> Color32 {
        self.t.colors.text
    }

    /// Text at rest.
    pub fn soft(&self) -> Color32 {
        self.t.colors.title
    }

    /// Units, notes and what is off.
    pub fn quiet(&self) -> Color32 {
        self.t.colors.text_muted
    }

    /// What cannot be used or is no longer live.
    pub fn dim(&self) -> Color32 {
        self.t.colors.line_strong
    }

    /// The ground of a control that holds a value.
    pub fn well(&self) -> Color32 {
        if self.is_dark {
            self.t.colors.bg
        } else {
            self.t.colors.surface_raised
        }
    }

    /// The tokens for a mark on the ground of [`Self::turned`]: the other theme's, whose colours are made for such a
    /// ground.
    pub fn turned_tokens(&self, ui: &Ui) -> Arc<Tokens> {
        let other = if self.is_dark {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        };
        Tokens::of(ui.ctx(), other)
    }

    /// Paints the ground of what is picked and in use at `rect`, turned round as every button that is on.
    pub fn turned(&self, painter: &Painter, rect: Rect) {
        painter.rect_filled(rect, self.t.radius.m, self.t.turned().0);
    }

    /// The outline of a control in `state`.
    pub fn edge(&self, state: &State) -> Color32 {
        if state.is_dim() {
            self.t.colors.line
        } else {
            self.t.colors.line_strong
        }
    }

    /// The colour of a state that has one.
    pub fn tone(&self, state: &State) -> Option<Color32> {
        Self::tone_of(&self.t, state)
    }

    /// [`Self::tone`] in the colours of `tokens`.
    pub fn tone_of(tokens: &Tokens, state: &State) -> Option<Color32> {
        let c = &tokens.colors;
        match state {
            State::Busy { .. } => Some(c.status.info.solid),
            State::Warning { .. } => Some(c.warn),
            State::Trouble { .. } => Some(c.crit),
            _ => None,
        }
    }

    pub fn font(&self, ui: &Ui, font: Font) -> FontId {
        match font {
            Font::Word => FontId::monospace(11.0),
            Font::Tick => FontId::monospace(10.0),
            Font::Title => FontId::monospace(12.0),
            Font::Label => FontId::proportional(12.0),
            Font::Note => FontId::proportional(11.0),
            Font::Number => number_font(ui.ctx(), 13.0),
            Font::Big => number_font(ui.ctx(), 22.0),
        }
    }

    /// Paints `text` and gives its rectangle.
    pub fn text(
        &self,
        ui: &Ui,
        at: Pos2,
        align: Align2,
        text: &str,
        (font, ink): (Font, Color32),
    ) -> Rect {
        ui.painter().text(at, align, text, self.font(ui, font), ink)
    }

    /// How wide `text` is.
    pub fn width(&self, ui: &Ui, text: &str, font: Font) -> f32 {
        let font = self.font(ui, font);
        ui.painter()
            .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
            .size()
            .x
    }

    /// `text` cut with an ellipsis to `width`; the tooltip and AccessKit keep the whole.
    pub fn text_within(
        &self,
        ui: &Ui,
        rect: Rect,
        align: Align2,
        text: &str,
        (font, ink): (Font, Color32),
    ) -> Rect {
        let mut job =
            egui::text::LayoutJob::simple_singleline(text.to_owned(), self.font(ui, font), ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width().max(0.0));
        let galley = ui.painter().layout_job(job);
        let at = align.align_size_within_rect(galley.size(), rect);
        ui.painter().galley(at.min, galley, ink);
        at
    }

    /// The box of a control: its ground and outline.
    pub fn plate(&self, painter: &Painter, rect: Rect, fill: Color32, edge: Color32) {
        let stroke = Stroke::new(self.t.stroke.thin, edge);
        painter.rect(rect, self.t.radius.m, fill, stroke, StrokeKind::Inside);
    }

    /// The hatch of what cannot be used, quiet under `labels`.
    pub fn hatch(&self, painter: &Painter, rect: Rect, labels: &[Rect]) {
        paint_disabled_hatch(painter, &self.t, rect, self.t.radius.m, labels);
    }

    /// The bar along a control's lower edge: a pick, or the share of work done.
    pub fn lower_edge(&self, painter: &Painter, rect: Rect, color: Color32) {
        let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - EDGE), rect.max);
        painter.rect_filled(bar, CornerRadius::ZERO, color);
    }

    /// The share of work done along a control's lower edge.
    pub fn progress(&self, painter: &Painter, rect: Rect, state: &State) {
        if let State::Busy {
            share: Some(share), ..
        } = state
        {
            let mut bar = rect.shrink(1.0);
            bar.set_width(bar.width() * share);
            self.lower_edge(painter, bar, self.t.colors.status.info.solid);
        }
    }

    /// The light of a part that is `lit` or not, in `state`.
    pub fn light(&self, painter: &Painter, at: Pos2, lit: bool, state: &State) {
        let status = match state {
            State::Busy { .. } => Status::Info,
            State::Warning { .. } => Status::Warn,
            State::Trouble { .. } => Status::Crit,
            State::Ready if lit => Status::Good,
            _ => Status::Off,
        };
        self.status(painter, at, status, state);
    }

    /// A light of `status`, a pie while `state` is under way.
    pub fn status(&self, painter: &Painter, at: Pos2, status: Status, state: &State) {
        let mut light = StatusLight::dot_only(status)
            .diameter(LIGHT)
            .theme(self.lights.clone());
        if let (Status::Info, State::Busy { share, .. }) = (status, state) {
            light = light.share(*share);
        }
        light.paint_at(painter, at);
    }

    /// The ink of the word beside [`Self::light`].
    pub fn light_ink(&self, lit: bool, state: &State) -> Color32 {
        self.tone(state).unwrap_or(match state {
            State::Ready if lit => self.t.colors.good,
            _ => self.quiet(),
        })
    }

    /// A sign centred on `at`.
    pub fn sign(&self, painter: &Painter, at: Pos2, sign: Picture, ink: Color32) {
        let rect = Rect::from_center_size(at, egui::Vec2::splat(SIGN));
        sign.paint(painter, rect, ink);
    }

    /// The mark of a limit or an end: a triangle pointing down at `tip`; hollow while nothing is set.
    pub fn mark(&self, painter: &Painter, tip: Pos2, ink: Color32, set: bool) {
        let points = vec![
            tip + egui::vec2(-4.5, -5.5),
            tip + egui::vec2(4.5, -5.5),
            tip,
        ];
        let (fill, line) = if set {
            (ink, ink)
        } else {
            (self.t.colors.surface, self.quiet())
        };
        painter.add(Shape::convex_polygon(points, fill, Stroke::new(1.0, line)));
    }
}
