//! [`Segmented`]: one choice out of a few as joined segments, on a rounded track or, in a menu, on a bar along its
//! bottom edge ([`Segmented::edge`]).

use egui::{
    Color32, CornerRadius, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    Vec2, WidgetInfo, WidgetType, pos2, vec2,
};

use super::{field_height, input_fill, theme_of};
use crate::Tokens;
use crate::menu::{Look, OFF_OPACITY, Picture};

/// Height of the [`Segmented::edge`] look, points: a menu row's control.
const EDGE_HEIGHT: f32 = 23.0;
/// Between a segment's picture and its label, points.
const PICTURE_GAP: f32 = 5.0;

struct Segment<T> {
    value: T,
    picture: Option<Picture>,
    label: String,
    tooltip: String,
    disabled_because: Option<String>,
}

/// One choice out of a few as joined buttons on a dark track; the chosen one filled. Each segment has its
/// tooltip, and one that can't be chosen now stays, greyed, with the reason on hover.
///
/// ```ignore
/// Segmented::new(&mut mode)
///     .item(Blend::Normal, "Normal", "The footprint over the page")
///     .item_if(Blend::Multiply, "Multiply", "Dark where both are", gpu.then_some(()).map_or(Some("needs wgpu"), |_| None))
///     .show(ui);
/// ```
///
/// In a menu ([`crate::menu`]) the segments carry pictures and the track gives way to [`edge`](Self::edge):
///
/// ```ignore
/// Segmented::new(&mut form)
///     .edge()
///     .picture_item(Form::Line, line, "Line", "The value over time")
///     .picture_item(Form::Icons, icons, "Icons", "Small icons at regular times")
///     .show(ui);
/// ```
pub struct Segmented<'a, T> {
    value: &'a mut T,
    items: Vec<Segment<T>>,
    fill_width: bool,
    edge: Option<EdgeText>,
    id_salt: Option<Id>,
}

/// The text of the [`Segmented::edge`] look.
#[derive(Clone, Copy, PartialEq)]
enum EdgeText {
    Sans,
    Mono,
}

/// A segment as it is drawn and picked.
struct Cell<'s, T> {
    segment: &'s Segment<T>,
    text: std::sync::Arc<egui::Galley>,
    rect: Rect,
    id: Id,
}

impl<'a, T: PartialEq + Clone> Segmented<'a, T> {
    /// A choice on `value`.
    pub fn new(value: &'a mut T) -> Self {
        Self {
            value,
            items: Vec::new(),
            fill_width: false,
            edge: None,
            id_salt: None,
        }
    }

    /// A segment choosing `value`.
    pub fn item(self, value: T, label: impl Into<String>, tooltip: impl Into<String>) -> Self {
        self.item_if(value, label, tooltip, None::<String>)
    }

    /// A segment that is off when `disabled_because` is `Some`, saying why on hover.
    pub fn item_if(
        mut self,
        value: T,
        label: impl Into<String>,
        tooltip: impl Into<String>,
        disabled_because: Option<impl Into<String>>,
    ) -> Self {
        self.items.push(Segment {
            value,
            picture: None,
            label: label.into(),
            tooltip: tooltip.into(),
            disabled_because: disabled_because.map(Into::into),
        });
        self
    }

    /// A segment choosing `value` with a picture before its label; with an empty label the picture stands alone, and
    /// assistive tools read the tooltip.
    pub fn picture_item(
        mut self,
        value: T,
        picture: Picture,
        label: impl Into<String>,
        tooltip: impl Into<String>,
    ) -> Self {
        self = self.item(value, label, tooltip);
        if let Some(segment) = self.items.last_mut() {
            segment.picture = Some(picture);
        }
        self
    }

    /// The menu look: the segments share the width on offer and stand on a bar that is the control's bottom edge,
    /// square at its corners and in the primary colour under the chosen one.
    pub fn edge(mut self) -> Self {
        self.edge = Some(EdgeText::Sans);
        self.fill_width()
    }

    /// The [`edge`](Self::edge) look with labels in the number font, for choices that show a number's form.
    pub fn edge_mono(mut self) -> Self {
        self.edge = Some(EdgeText::Mono);
        self.fill_width()
    }

    /// Stretch the segments evenly over the width on offer.
    pub fn fill_width(mut self) -> Self {
        self.fill_width = true;
        self
    }

    /// Key the segments' ids by this.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id_salt = Some(Id::new(salt));
        self
    }

    /// Draw it; the response is the track's, `changed()` when a segment was picked.
    pub fn show(self, ui: &mut Ui) -> Response {
        let t = Tokens::of_ui(ui);
        let (h, pad, inset, font) = match self.edge {
            None => (
                field_height(ui, &t),
                t.space.m,
                t.space.xs,
                t.type_scale.body.font_id(),
            ),
            Some(text) => (EDGE_HEIGHT, t.space.s, 0.0, edge_font(&t, text)),
        };
        // The placeholder colour lets the paint below choose the ink: muted when off.
        let texts: Vec<_> = self
            .items
            .iter()
            .map(|s| {
                ui.painter()
                    .layout_no_wrap(s.label.clone(), font.clone(), Color32::PLACEHOLDER)
            })
            .collect();
        let widths: Vec<f32> = self
            .items
            .iter()
            .zip(&texts)
            .map(|(s, g)| content_size(s, g).x + 2.0 * pad)
            .collect();
        let natural = widths.iter().sum::<f32>() + 2.0 * inset;
        let w = if self.fill_width {
            ui.available_width().max(natural)
        } else {
            natural
        };
        let (auto_id, rect) = ui.allocate_space(vec2(w, h));
        let id = self.id_salt.map_or(auto_id, |s| ui.id().with(s));
        let mut response = ui.interact(rect, id, Sense::hover());
        let extra = (w - natural) / self.items.len().max(1) as f32;
        let mut x = rect.left() + inset;
        let cells: Vec<_> = self
            .items
            .iter()
            .zip(texts)
            .zip(widths)
            .enumerate()
            .map(|(i, ((segment, text), width))| {
                let left = x;
                x += width + extra;
                Cell {
                    segment,
                    text,
                    rect: Rect::from_min_max(
                        pos2(left, rect.top() + inset),
                        pos2(x, rect.bottom() - inset),
                    ),
                    id: id.with(i),
                }
            })
            .collect();
        paint_track(ui, &t, rect, self.edge.is_some());
        let mut picked = None;
        for (i, cell) in cells.iter().enumerate() {
            let selected = *self.value == cell.segment.value;
            let enabled = ui.is_enabled() && cell.segment.disabled_because.is_none();
            let mut child = ui.new_child(UiBuilder::new().max_rect(cell.rect));
            if !enabled {
                // spirit-level: allow(ui-disabled-without-reason) `explain` shows the segment's reason on hover
                child.disable();
            }
            let r = child.interact(cell.rect, cell.id, Sense::click());
            if self.edge.is_some() {
                paint_edge_cell(ui, cell, &r, selected, i + 1 == cells.len());
            } else {
                paint_cell(ui, &t, cell, &r, selected);
            }
            if explain(cell.segment, r, selected).clicked() && enabled && !selected {
                picked = Some(i);
            }
        }
        if let Some(i) = picked {
            *self.value = self.items[i].value.clone();
            response.mark_changed();
        }
        response
    }
}

fn edge_font(t: &Tokens, text: EdgeText) -> FontId {
    match text {
        EdgeText::Sans => t.type_scale.caption.font_id(),
        EdgeText::Mono => FontId::new(
            t.type_scale.caption.size,
            crate::typography::Face::Mono.family(),
        ),
    }
}

/// The size of a segment's picture and label together.
fn content_size<T>(segment: &Segment<T>, text: &egui::Galley) -> Vec2 {
    let Some(picture) = &segment.picture else {
        return text.size();
    };
    let gap = if segment.label.is_empty() {
        0.0
    } else {
        PICTURE_GAP
    };
    vec2(
        picture.size().x + gap + text.size().x,
        picture.size().y.max(text.size().y),
    )
}

/// Draws the picture and the label centred in the cell, in `ink`.
fn paint_content<T>(painter: &egui::Painter, t: &Tokens, cell: &Cell<'_, T>, ink: Color32) {
    let content =
        Rect::from_center_size(cell.rect.center(), content_size(cell.segment, &cell.text));
    if let Some(picture) = &cell.segment.picture {
        let at = Rect::from_min_size(
            pos2(content.left(), content.center().y - picture.size().y * 0.5),
            picture.size(),
        );
        picture.paint(painter, t, at, ink);
    }
    let text = pos2(
        content.right() - cell.text.size().x,
        content.center().y - cell.text.size().y * 0.5,
    );
    painter.galley(text, cell.text.clone(), ink);
}

/// Names the segment for assistive tools and adds its tooltip, or the reason it is off.
fn explain<T>(segment: &Segment<T>, r: Response, selected: bool) -> Response {
    let name = if segment.label.is_empty() {
        &segment.tooltip
    } else {
        &segment.label
    };
    let enabled = r.enabled();
    r.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, enabled, selected, name));
    match &segment.disabled_because {
        Some(why) => r
            .on_disabled_hover_text(why.clone())
            .on_hover_text(why.clone()),
        None if segment.tooltip.is_empty() => r,
        None => r.on_hover_text(segment.tooltip.clone()),
    }
}

fn paint_track(ui: &Ui, t: &Tokens, rect: Rect, edge: bool) {
    let radius = if edge {
        edge_radius(t)
    } else {
        CornerRadius::same(t.radius.m)
    };
    ui.painter().rect(
        rect,
        radius,
        input_fill(t, theme_of(ui)),
        Stroke::new(t.stroke.thin, t.colors.line),
        StrokeKind::Inside,
    );
    if edge {
        Look::of(ui).paint_edge(ui.painter(), rect, t.colors.line);
    }
}

/// A segment on the rounded track: a box round the chosen one, the hatch over one that is off.
fn paint_cell<T>(ui: &Ui, t: &Tokens, cell: &Cell<'_, T>, r: &Response, selected: bool) {
    let radius = CornerRadius::same(t.radius.s);
    let enabled = r.enabled();
    if selected {
        ui.painter().rect(
            cell.rect,
            radius,
            t.colors.selection,
            Stroke::new(t.stroke.thin, t.colors.focus),
            StrokeKind::Inside,
        );
    } else if r.hovered() && enabled {
        ui.painter().rect_filled(cell.rect, radius, t.colors.hover);
    }
    let ink = if !enabled {
        let content =
            Rect::from_center_size(cell.rect.center(), content_size(cell.segment, &cell.text));
        crate::paint_disabled_hatch(ui.painter(), t, cell.rect, radius, &[content]);
        t.colors.text_muted.gamma_multiply(0.7)
    } else if selected {
        t.legible(t.colors.text, t.colors.selection)
    } else {
        t.colors.text
    };
    paint_content(ui.painter(), t, cell, ink);
}

fn edge_radius(t: &Tokens) -> CornerRadius {
    CornerRadius {
        nw: t.radius.m,
        ne: t.radius.m,
        sw: 0,
        se: 0,
    }
}

fn paint_edge_cell<T>(ui: &Ui, cell: &Cell<'_, T>, r: &Response, selected: bool, last: bool) {
    let look = Look::of(ui);
    let mut painter = ui.painter().clone();
    if ui.is_enabled() && !r.enabled() {
        painter.multiply_opacity(OFF_OPACITY);
    }
    if selected {
        // The whole row off: what is chosen stays marked, without the colour of something to act on.
        let (fill, bar) = if r.enabled() {
            (look.wash, look.primary)
        } else {
            (look.raised, look.line)
        };
        painter.rect_filled(cell.rect.shrink(look.tokens.stroke.thin), 0.0, fill);
        look.paint_edge(&painter, cell.rect, bar);
    }
    if !last {
        painter.vline(
            cell.rect.right(),
            cell.rect.y_range(),
            Stroke::new(look.tokens.stroke.thin, look.line),
        );
    }
    let ink = if selected || (r.hovered() && r.enabled()) {
        look.ink
    } else {
        look.muted
    };
    paint_content(&painter, &look.tokens, cell, ink);
    look.focus_ring(&painter, cell.rect, 0, r);
}
