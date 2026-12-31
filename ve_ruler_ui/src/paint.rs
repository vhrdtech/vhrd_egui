//! The parts of a ruler as shapes.

use egui::{Color32, FontId, Painter, Rect, Stroke, pos2};
use ve_ruler::comb::Tick;
use ve_ruler::labels::Label;
use ve_ruler::tag::BESIDE_GAP;

use crate::Frame;

/// Where the ticks of a comb start across a ruler and which way they grow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CombAt {
    /// Points across the ruler where they start.
    pub base: f32,
    /// -1: towards the start across (up, or left); 1: away from it.
    pub dir: f32,
}

/// The colours and the width of the ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TickLook {
    /// The colour of the main ticks.
    pub major: Color32,
    /// The colour of the others.
    pub minor: Color32,
    /// The width of a tick, in points before the pixel grid.
    pub width: f32,
}

/// Paints the ticks of a comb, each on whole pixels and as opaque as its run.
pub fn ticks(
    painter: &Painter,
    f: &Frame,
    at: CombAt,
    look: &TickLook,
    ticks: impl IntoIterator<Item = Tick>,
) {
    for t in ticks {
        let colour = if t.major { look.major } else { look.minor }.gamma_multiply(t.alpha as f32);
        let end = at.base + at.dir * (t.len as f32 * f.k);
        painter.line_segment(
            [f.sharp(t.along, at.base), f.sharp(t.along, end)],
            Stroke::new(f.pixels.width(look.width), colour),
        );
    }
}

/// Paints a row of labels `across` the ruler, `right_of_comb` on a ruler that runs down; `look` gives the font and colour
/// of a label. Gives each label with where it stands, for a mark beside it.
pub fn labels<'l>(
    painter: &Painter,
    f: &Frame,
    (across, right_of_comb): (f32, bool),
    look: impl Fn(&Label) -> (FontId, Color32),
    labels: impl IntoIterator<Item = &'l Label>,
) -> Vec<(&'l Label, Rect)> {
    let align = f.text_align(right_of_comb);
    let seen = labels.into_iter().filter(|l| l.alpha > 0.0);
    seen.map(|l| {
        let (font, colour) = look(l);
        let colour = colour.gamma_multiply(l.alpha as f32);
        (
            l,
            painter.text(f.pt(l.along, across), align, &l.text, font, colour),
        )
    })
    .collect()
}

/// The colours and fonts of the pointer's tag.
#[derive(Clone, Debug, PartialEq)]
pub struct TagLook {
    /// The ground.
    pub ground: Color32,
    /// The text.
    pub ink: Color32,
    /// The text beside or under the first, dimmer.
    pub dim: Color32,
    /// The font of the first text.
    pub font: FontId,
    /// The font of the text beside it.
    pub beside_font: FontId,
    /// The room between the ground's ends and the text, in points.
    pub pad: f32,
}

/// Paints the pointer's tag into `rect`: its value, and `beside` it a second text, or under it with `is_stacked`.
pub fn tag(
    painter: &Painter,
    rect: Rect,
    look: &TagLook,
    (text, beside): (&str, Option<&str>),
    is_stacked: bool,
) {
    let lay =
        |text: &str, font: &FontId, ink| painter.layout_no_wrap(text.to_owned(), font.clone(), ink);
    let first = lay(text, &look.font, look.ink);
    let beside = beside.map(|b| lay(b, &look.beside_font, look.dim));
    painter.rect_filled(rect, 2.0, look.ground);
    let left = rect.left() + look.pad;
    let (size, middle) = (first.size(), rect.center().y);
    let stacked = beside
        .as_ref()
        .filter(|_| is_stacked)
        .map_or(0.0, |b| b.size().y);
    let top = middle - (size.y + stacked) / 2.0;
    painter.galley(pos2(left, top), first, look.ink);
    if let Some(second) = beside {
        let at = if is_stacked {
            pos2(left, top + size.y)
        } else {
            pos2(
                left + size.x + BESIDE_GAP as f32,
                middle - second.size().y / 2.0,
            )
        };
        painter.galley(at, second, look.dim);
    }
}
