//! Where the segments of a control sit, and what they give up when the room is short.

use std::sync::Arc;

use egui::{Color32, Galley, Painter, Rect, Vec2, pos2, vec2};

use super::{Item, Kind, Place, SegmentLook, SegmentSize, Segments};

/// A line's width.
pub(super) const LINE: f32 = 1.0;
/// Room between a picture, a text and a caret.
pub(super) const GAP: f32 = 5.0;
/// A caret's side.
pub(super) const CARET: f32 = super::picture::CARET_SIDE;

/// The measures of a [`SegmentSize`].
#[derive(Clone, Copy, Debug)]
pub(super) struct Measures {
    pub height: f32,
    pub font: f32,
    pub picture: f32,
    /// Room at both ends of a segment with a text.
    pub pad_text: f32,
    /// Room at both ends of a segment with a picture alone.
    pub pad_picture: f32,
    pub width_min: f32,
    /// How far a short line keeps from the top and bottom.
    pub line_inset: f32,
}

impl SegmentSize {
    pub(super) fn measures(self) -> Measures {
        match self {
            Self::Small => Measures {
                height: 16.0,
                font: 10.0,
                picture: 14.0,
                pad_text: 2.0,
                pad_picture: 1.0,
                width_min: 16.0,
                line_inset: 3.0,
            },
            Self::Medium => Measures {
                height: 20.0,
                font: 11.5,
                picture: 14.0,
                pad_text: 8.0,
                pad_picture: 3.0,
                width_min: 24.0,
                line_inset: 4.0,
            },
            Self::Large => Measures {
                height: 24.0,
                font: 12.5,
                picture: 16.0,
                pad_text: 8.0,
                pad_picture: 3.0,
                width_min: 28.0,
                line_inset: 4.0,
            },
        }
    }
}

/// What the control gives up to fit, one step after the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    /// Everything shows.
    Whole,
    /// Texts stand closer to the lines.
    Close,
    /// Segments with a picture show no text.
    Pictures,
    /// And each choice is one menu naming its pick.
    Lists,
}

/// One segment laid out, relative to the control's top left corner.
pub(super) struct Cell {
    pub section: usize,
    /// The item it shows: the pick for a choice that became a menu (`list`).
    pub item: usize,
    /// It stands for its whole section.
    pub list: bool,
    pub rect: Rect,
    pub text: Option<Arc<Galley>>,
    /// Its own text is dropped for room.
    pub text_dropped: bool,
    pub caret: bool,
}

/// A control laid out.
pub(super) struct Layout {
    pub size: Vec2,
    pub cells: Vec<Cell>,
    pub measures: Measures,
}

impl Layout {
    /// Widen the cells until the control is `width` wide, all to one width. A cell whose content needs more keeps its
    /// own width, and the others share the rest.
    pub fn stretch(&mut self, width: f32) {
        let extra = width.floor() - self.size.x;
        if extra <= 0.0 || self.cells.is_empty() {
            return;
        }
        let mut widths: Vec<f32> = self.cells.iter().map(|c| c.rect.width()).collect();
        widths.sort_by(|a, b| b.total_cmp(a));
        let mut room = widths.iter().sum::<f32>() + extra;
        let mut sharing = widths.len();
        for wide in widths {
            if sharing == 1 || wide * sharing as f32 <= room {
                break;
            }
            room -= wide;
            sharing -= 1;
        }
        let share = room / sharing as f32;
        // Where the cells end before and after: a cell keeps its distance to the one before it.
        let (mut before, mut after) = (0.0, 0.0);
        for cell in &mut self.cells {
            let own = cell.rect.width();
            cell.rect.min.x += f32::round(after - before);
            before += own;
            after += own.max(share);
            cell.rect.max.x += f32::round(after - before);
        }
        self.size.x += extra;
    }
}

impl<K> Segments<K> {
    /// The control within `room`, giving up only what it must.
    pub(super) fn lay_out(&self, painter: &Painter, look: &SegmentLook, room: f32) -> Layout {
        let mut out = self.lay_out_at(painter, look, Fit::Whole);
        for fit in [Fit::Close, Fit::Pictures, Fit::Lists] {
            if out.size.x <= room {
                break;
            }
            out = self.lay_out_at(painter, look, fit);
        }
        out
    }

    fn lay_out_at(&self, painter: &Painter, look: &SegmentLook, fit: Fit) -> Layout {
        let mut measures = self.size.measures();
        let (height, start, end) = match self.place {
            Place::Own => (self.height.unwrap_or(measures.height), LINE, LINE),
            Place::Bar { height, left_line } => {
                measures.line_inset = 8.0_f32.min(height * 0.25);
                (height, if left_line { LINE } else { 0.0 }, LINE)
            }
        };
        measures.height = height;
        if fit >= Fit::Close {
            measures.pad_text *= 0.5;
        }
        let edge = if self.place == Place::Own { LINE } else { 0.0 };
        let mut x = start;
        let mut cells = Vec::new();
        for (section, s) in self.sections.iter().enumerate() {
            if section > 0 {
                x += LINE;
            }
            let list = s.kind == Kind::Choice && fit == Fit::Lists && s.items.len() > 1;
            let widths = s
                .items
                .iter()
                .map(|i| content(painter, look, &measures, (s.kind, fit, self.digits), i));
            if list {
                let item = s.items.iter().position(|i| i.on).unwrap_or(0);
                let widest = widths.map(|c| c.width).fold(0.0, f32::max);
                let shown = content(
                    painter,
                    look,
                    &measures,
                    (s.kind, fit, self.digits),
                    &s.items[item],
                );
                let width = widest + GAP + CARET;
                cells.push(Cell {
                    section,
                    item,
                    list,
                    rect: cell_rect(x, width, height, edge),
                    text: shown.text,
                    text_dropped: shown.dropped,
                    caret: true,
                });
                x += width;
                continue;
            }
            for (item, c) in widths.enumerate() {
                cells.push(Cell {
                    section,
                    item,
                    list,
                    rect: cell_rect(x, c.width, height, edge),
                    text: c.text,
                    text_dropped: c.dropped,
                    caret: s.kind == Kind::Menu,
                });
                x += c.width;
            }
        }
        Layout {
            size: vec2(x + end, height),
            cells,
            measures,
        }
    }
}

fn cell_rect(x: f32, width: f32, height: f32, edge: f32) -> Rect {
    Rect::from_min_max(pos2(x, edge), pos2(x + width, height - edge))
}

/// What a segment shows and how wide that makes it.
struct Content {
    text: Option<Arc<Galley>>,
    dropped: bool,
    width: f32,
}

fn content<K>(
    painter: &Painter,
    look: &SegmentLook,
    m: &Measures,
    (kind, fit, digits): (Kind, Fit, bool),
    item: &Item<K>,
) -> Content {
    let seg = &item.segment;
    let font = if digits || kind == Kind::Value {
        look.digit_font(m.font)
    } else {
        look.text_font(m.font)
    };
    let set =
        |text: &str| painter.layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER);
    let (text, holds) = match &item.value {
        // Room for both ends of the range, so a drag moves nothing beside it.
        Some(v) => (
            v.write(v.value),
            vec![v.write(*v.range.start()), v.write(*v.range.end())],
        ),
        None => (seg.text.clone(), seg.holds.clone()),
    };
    let dropped = fit >= Fit::Pictures && seg.picture.is_some() && !text.is_empty();
    let shown = (!text.is_empty() && !dropped).then(|| set(&text));
    let text_width = shown.as_ref().map(|g| {
        let held = holds.iter().map(|h| set(h).size().x);
        held.fold(g.size().x, f32::max)
    });
    let parts = [
        seg.picture.as_ref().map(|p| p.width(m.picture)),
        text_width,
        (kind == Kind::Menu).then_some(CARET),
    ];
    let pad = if shown.is_some() {
        m.pad_text
    } else {
        m.pad_picture
    };
    let (n, sum) = parts
        .iter()
        .flatten()
        .fold((0.0_f32, 0.0), |(n, sum), w| (n + 1.0, sum + w));
    let width = sum + GAP * (n - 1.0).max(0.0) + 2.0 * pad;
    Content {
        text: shown,
        dropped,
        width: width.max(m.width_min).ceil(),
    }
}
