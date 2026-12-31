//! The colours and edges the menu parts share, from the tokens.

use std::sync::Arc;

use egui::{Color32, FontId, Painter, Rect, Response, Stroke, StrokeKind, Ui, pos2};

use crate::Tokens;
use crate::props::input_fill;

/// How much of an off part still shows: it keeps its place and stays readable, apart from what can be used.
pub(crate) const OFF_OPACITY: f32 = 0.36;
/// Size of a row's label and a flyout row's name, points: between the scale's body and caption, so that a label of
/// two words fits its column.
const LABEL_SIZE: f32 = 12.0;

/// How far the outline of a swatch reaches past it, points; half the gap to the next one where that is less.
const SWATCH_RISE: f32 = 1.0;
/// Between the outline of the chosen swatch and its colour, points.
const SWATCH_ROOM: f32 = 1.0;

/// What the parts paint with.
pub(crate) struct Look {
    pub(crate) tokens: Arc<Tokens>,
    /// The fill of a control.
    pub(crate) well: Color32,
    /// The fill under the pointer.
    pub(crate) raised: Color32,
    pub(crate) line: Color32,
    /// A stop's tick, a digit past the shown ones.
    pub(crate) faint: Color32,
    pub(crate) muted: Color32,
    /// Labels: a step quieter than `ink`.
    pub(crate) label: Color32,
    pub(crate) ink: Color32,
    /// The mark of what is chosen.
    pub(crate) primary: Color32,
    /// The neutral fill of what is chosen.
    pub(crate) wash: Color32,
    /// The second mark, apart from `primary`: a tile's picture, the digit the cursor adds.
    pub(crate) second: Color32,
}

impl Look {
    pub(crate) fn of(ui: &Ui) -> Self {
        let tokens = Tokens::of_ui(ui);
        let c = &tokens.colors;
        let theme = if ui.visuals().dark_mode {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        Self {
            well: input_fill(&tokens, theme),
            raised: c.hover,
            line: c.line,
            faint: c.line_strong,
            muted: c.text_muted,
            label: c.title,
            ink: c.text,
            primary: c.primary,
            wash: c.wash,
            second: c.figure.blue.ink,
            tokens,
        }
    }

    pub(crate) fn label_font(&self) -> FontId {
        FontId::new(LABEL_SIZE, self.tokens.type_scale.body.font_id().family)
    }

    pub(crate) fn caption_font(&self) -> FontId {
        self.tokens.type_scale.caption.font_id()
    }

    /// Numbers and what must line up.
    pub(crate) fn mono_font(&self, size: f32) -> FontId {
        FontId::new(size, crate::typography::Face::Mono.family())
    }

    /// The ink of a tool: full while it is on or under the pointer.
    pub(crate) fn tool_ink(&self, lit: bool) -> Color32 {
        if lit { self.ink } else { self.label }
    }

    /// Paints the ground of a button at `rect` that may hold a state: turned round while it is `on` and can be used. The
    /// ink for what it shows.
    pub(crate) fn held(
        &self,
        painter: &Painter,
        rect: Rect,
        (on, enabled): (bool, bool),
        hot: bool,
    ) -> Color32 {
        let c = &self.tokens.colors;
        let (fill, ink) = if on && enabled {
            (c.text, c.surface)
        } else if on {
            (self.wash, self.ink)
        } else if hot {
            (self.raised, self.tool_ink(true))
        } else {
            return self.tool_ink(false);
        };
        painter.rect_filled(rect, self.tokens.radius.m, fill);
        ink
    }

    /// Width of the bar along a control's bottom edge.
    pub(crate) fn edge_width(&self) -> f32 {
        self.tokens.stroke.thick
    }

    /// The bar along the bottom of `rect`, square at its corners.
    pub(crate) fn paint_edge(&self, painter: &Painter, rect: Rect, color: Color32) {
        let bar = Rect::from_min_max(
            pos2(rect.left(), rect.bottom() - self.edge_width()),
            rect.max,
        );
        painter.rect_filled(bar, 0.0, color);
    }

    pub(crate) fn thin(&self, color: Color32) -> Stroke {
        Stroke::new(self.tokens.stroke.thin, color)
    }

    /// How the swatch at `at` stands in its row, `gap` from its neighbours: where its colour goes, and the outline to
    /// draw around it. The chosen one has a neutral outline with room to its colour, so the mark reads on any colour
    /// and never touches a neighbour.
    pub(crate) fn swatch(
        &self,
        at: Rect,
        gap: f32,
        chosen: bool,
        r: Option<&Response>,
    ) -> (Rect, Option<(Rect, Stroke)>) {
        let around = at.expand((gap * 0.5).clamp(0.0, SWATCH_RISE));
        let stroke = if r.is_some_and(crate::shows_focus) {
            Stroke::new(self.edge_width(), self.tokens.colors.focus)
        } else if chosen {
            Stroke::new(self.tokens.stroke.medium, self.ink)
        } else if r.is_some_and(Response::hovered) {
            self.thin(self.muted)
        } else {
            return (at, None);
        };
        let inside = if chosen {
            around.shrink(stroke.width + SWATCH_ROOM)
        } else {
            at
        };
        (inside, Some((around, stroke)))
    }

    /// The ring of the part the keyboard is on.
    pub(crate) fn focus_ring(&self, painter: &Painter, rect: Rect, radius: u8, r: &Response) {
        if crate::shows_focus(r) {
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(self.tokens.stroke.medium, self.tokens.colors.focus),
                StrokeKind::Inside,
            );
        }
    }
}
