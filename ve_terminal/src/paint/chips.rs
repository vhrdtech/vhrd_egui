//! The chips of the app's own links: filled in the accent, over the link's cells and a little taller (TERM-4).
//!
//! A chip glows softly, also at rest, so that it stands out from the text. The glow is stronger while the chip is new
//! and under the pointer. Frames are asked for only while it changes.

use std::collections::HashMap;
use std::ops::Range;

use egui::epaint::Shadow;
use egui::text::LayoutJob;
use egui::text::TextWrapping;
use egui::{Color32, CornerRadius, Galley, Painter, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use std::sync::Arc;
use ve_theme::icons::IconImage;
use ve_theme::{Tokens, motion};

use super::Frame;
use crate::fonts::Font;
use crate::links::{Chip, Target};
use crate::snapshot::{At, Snapshot};

/// How far a chip reaches above and below its row, in points.
const TALLER: f32 = 2.0;
/// The gap that a chip leaves to its row's edge where another chip lies right above or below, in points.
const GAP: f32 = 1.0;
/// The part of the glow that a chip has at rest.
const REST: f32 = 0.45;
/// How long a new chip glows more, in seconds.
const NEW_SECS: f32 = 1.6;
/// The width of the glow at rest and at its strongest, in points.
const GLOW_WIDTH: [f32; 2] = [8.0, 18.0];
/// The opacity of the whole glow.
const GLOW_OPACITY: f32 = 0.8;
/// The least cells for the start of a name; in fewer the chip shows the link's number.
const CUT_CELLS_MIN: f32 = 8.0;
/// Most links whose first showing is kept.
const SEEN_MAX: usize = 4096;

/// When each link was first seen, in egui's time.
#[derive(Debug, Default)]
pub(super) struct Seen {
    first: HashMap<String, f64>,
    /// Whether a frame was drawn: what the first one shows was there before.
    has_shown: bool,
}

impl Seen {
    /// When `target` was first seen; long ago when it `was_there` before.
    fn since(&mut self, target: &str, now: f64, was_there: bool) -> f64 {
        if let Some(since) = self.first.get(target) {
            return *since;
        }
        let since = if was_there { f64::NEG_INFINITY } else { now };
        self.first.insert(target.to_owned(), since);
        since
    }
}

/// A chip and its place on the screen.
pub(super) struct Placed {
    chip: Chip,
    /// The link's number, for a chip without room for its name.
    number: String,
    /// The link's cells.
    cells: Rect,
    rect: Rect,
    is_selected: bool,
    /// The part of the whole glow, 0 to 1.
    glow: f32,
}

/// The chips on the screen of `shot`, from the top, with how much each glows now.
pub(super) fn place(ui: &Ui, seen: &mut Seen, shot: &Snapshot, frame: &Frame<'_>) -> Vec<Placed> {
    let found = find(shot, frame);
    if seen.first.len() + found.len() > SEEN_MAX {
        *seen = Seen::default();
    }
    let now = ui.input(|input| input.time);
    // A link further up in the scrollback was printed before.
    let was_there = !seen.has_shown || shot.scrolled.back > 0;
    seen.has_shown = true;
    let screen = ui.clip_rect();
    let places: Vec<_> = found
        .iter()
        .map(|one| (one.row, one.columns.clone()))
        .collect();
    let mut placed = Vec::with_capacity(found.len());
    for one in found {
        let since = seen.since(&one.number, now, was_there);
        let is_beside = |row: Option<u16>| {
            places.iter().any(|(other, columns)| {
                Some(*other) == row
                    && columns.start < one.columns.end
                    && one.columns.start < columns.end
            })
        };
        let last = one.columns.end - 1;
        let [first, last] = [one.columns.start, last].map(|column| {
            frame.cell(
                At {
                    row: one.row,
                    column,
                },
                1,
            )
        });
        let cells = first.union(last);
        let mut rect = cells;
        let reach = |is_beside: bool| if is_beside { -GAP } else { TALLER };
        rect.min.y -= reach(is_beside(one.row.checked_sub(1)));
        rect.max.y += reach(is_beside(one.row.checked_add(1)));
        let glow = if one.chip.is_gone {
            0.0
        } else {
            let new = new_part(ui, now - since);
            let is_pointed = frame.pointed == Some(one.number.as_str());
            let id = ui.scope_id().with(("ve_terminal.chip", &one.number));
            let pointed = motion::fade(ui, id, is_pointed);
            glow(new, pointed)
        };
        placed.push(Placed {
            chip: one.chip,
            number: one.number,
            cells,
            rect: rect.intersect(screen),
            is_selected: one.is_selected,
            glow,
        });
    }
    placed
}

/// A link that the app has a chip for.
struct Found {
    row: u16,
    columns: Range<u16>,
    number: String,
    chip: Chip,
    is_selected: bool,
}

/// The links on the screen that the app gave out.
fn find(shot: &Snapshot, frame: &Frame<'_>) -> Vec<Found> {
    let mut found = Vec::new();
    for (row, cells) in (0u16..).zip(&shot.rows) {
        for link in &cells.links {
            let Target::App(number) = &link.target else {
                continue;
            };
            let columns = usize::from(link.columns.start)..usize::from(link.columns.end);
            let covered = cells.cells.get(columns).unwrap_or_default();
            if covered.is_empty() {
                continue;
            }
            if let Some(chip) = frame.links.chip(number) {
                found.push(Found {
                    row,
                    columns: link.columns.clone(),
                    number: number.clone(),
                    chip,
                    is_selected: covered.iter().any(|cell| cell.is_selected),
                });
            }
        }
    }
    found
}

/// How new a chip of `age` seconds is, 1 to 0; asks for the next frame until it is 0.
fn new_part(ui: &Ui, age: f64) -> f32 {
    let secs = motion::duration(ui, NEW_SECS);
    if age >= f64::from(secs) {
        return 0.0;
    }
    ui.request_repaint();
    #[expect(clippy::cast_possible_truncation, reason = "less than NEW_SECS")]
    let age = age as f32;
    1.0 - motion::Motion::of_ui(ui).progress(age, secs)
}

/// The part of the whole glow for how `new` and how `pointed` a chip is, each 0 to 1.
fn glow(new: f32, pointed: f32) -> f32 {
    REST + (1.0 - REST) * new.max(pointed)
}

/// Draws the glows of `placed`, before the text, so that no letter beside a chip is under one.
pub(super) fn glows(painter: &Painter, placed: &[Placed], tokens: &Tokens) {
    for one in placed.iter().filter(|one| one.glow > 0.0) {
        let color = tokens.colors.accent;
        let [rest, most] = GLOW_WIDTH;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a float cast saturates, and no width is negative"
        )]
        let blur = egui::remap_clamp(one.glow, REST..=1.0, rest..=most).round() as u8;
        let shadow = Shadow {
            offset: [0, 0],
            blur,
            spread: 1,
            color: color.gamma_multiply(one.glow * GLOW_OPACITY),
        };
        painter.add(shadow.as_shape(one.rect, corner(tokens)));
    }
}

fn corner(tokens: &Tokens) -> CornerRadius {
    CornerRadius::same(tokens.radius.m)
}

/// Draws `one` over its cells: grey when its target is gone, outlined when the app says it is lit.
pub(super) fn draw(painter: &Painter, one: &Placed, (font, tokens): (&Font, &Tokens)) {
    let colors = &tokens.colors;
    let accent = colors.accent;
    let (ground, ink) = match (one.is_selected, one.chip.is_gone) {
        (true, _) => (colors.selection, colors.text),
        (false, true) => (colors.surface_raised, colors.text_muted),
        (false, false) => (accent, tokens.on(accent)),
    };
    let stroke = match (one.chip.is_gone, one.chip.is_lit) {
        (true, _) => Stroke::new(tokens.stroke.thin, colors.line),
        (false, true) => Stroke::new(tokens.stroke.thick, colors.title),
        (false, false) => Stroke::new(tokens.stroke.thin, accent),
    };
    // The link's own text must not show in the gap to a chip above or below.
    for gap in [
        one.cells.with_max_y(one.rect.min.y),
        one.cells.with_min_y(one.rect.max.y),
    ] {
        if gap.is_positive() {
            painter.rect_filled(gap, 0.0, colors.bg);
        }
    }
    painter.rect(one.rect, corner(tokens), ground, stroke, StrokeKind::Inside);
    let painter = &painter.with_clip_rect(painter.clip_rect().intersect(one.rect));
    let side = font.id.size.min(one.rect.height());
    let icon = one.chip.icon.map(|icon| (icon, side + font.cell.x * 0.5));
    let icon_width = icon.map_or(0.0, |(_, width)| width);
    let room = one.rect.width() - font.cell.x * 0.5;
    let whole = lay_out(painter, (&one.chip.name, f32::INFINITY), font, ink);
    let (icon, text) = match fit(room, (icon_width, whole.size().x), font.cell.x) {
        Fit::Whole => (icon, whole),
        Fit::Name => (None, whole),
        Fit::Cut => (
            icon,
            lay_out(painter, (&one.chip.name, room - icon_width), font, ink),
        ),
        Fit::Number => (
            icon,
            lay_out(painter, (&one.number, f32::INFINITY), font, ink),
        ),
    };
    let width = text.size().x + icon.map_or(0.0, |(_, width)| width);
    let mut left = one.rect.center().x - width / 2.0;
    if let Some((icon, width)) = icon {
        let place = Rect::from_center_size(
            pos2(left + side / 2.0, one.rect.center().y),
            vec2(side, side),
        );
        IconImage::new(icon)
            .size(side)
            .ink(ink)
            .paint(painter, tokens, place);
        left += width;
    }
    let top = one.rect.center().y - text.size().y / 2.0;
    painter.galley(pos2(left, top), text, ink);
}

/// What a chip has room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fit {
    /// The icon and the whole name.
    Whole,
    /// The whole name alone.
    Name,
    /// The icon and the start of the name.
    Cut,
    /// The icon and the link's number: a stump of a name says nothing.
    Number,
}

/// What fits into `room` points of an `icon` with its gap and a `name`, by their widths, with cells of `cell`.
fn fit(room: f32, (icon, name): (f32, f32), cell: f32) -> Fit {
    if icon + name <= room {
        Fit::Whole
    } else if name <= room {
        Fit::Name
    } else if icon + cell * CUT_CELLS_MIN <= room {
        Fit::Cut
    } else {
        Fit::Number
    }
}

/// `text` in one line, cut to `width`.
fn lay_out(
    painter: &Painter,
    (text, width): (&str, f32),
    font: &Font,
    ink: Color32,
) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font.id.clone(), ink);
    job.wrap = TextWrapping::truncate_at_width(width);
    painter.layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_whole_or_readably_cut_or_the_number() {
        let of = |room| fit(room, (20.0, 100.0), 10.0);
        assert_eq!(of(120.0), Fit::Whole);
        assert_eq!(of(119.0), Fit::Name, "the icon goes before a letter does");
        assert_eq!(of(100.0), Fit::Name);
        assert_eq!(fit(100.0, (20.0, 300.0), 10.0), Fit::Cut);
        assert_eq!(fit(99.0, (20.0, 300.0), 10.0), Fit::Number);
        assert_eq!(of(50.0), Fit::Number);
    }

    #[test]
    fn a_chip_glows_at_rest_and_most_when_new_or_pointed_at() {
        assert!(glow(0.0, 0.0) > 0.0);
        assert!(glow(0.5, 0.0) > glow(0.0, 0.0));
        assert!((glow(1.0, 0.0) - 1.0).abs() < f32::EPSILON);
        assert!((glow(0.0, 1.0) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_link_is_new_only_when_it_came_while_the_screen_was_shown() {
        let mut seen = Seen::default();
        assert!(seen.since("1", 5.0, true).is_infinite());
        assert!((seen.since("2", 6.0, false) - 6.0).abs() < f64::EPSILON);
        assert!((seen.since("2", 9.0, false) - 6.0).abs() < f64::EPSILON);
    }
}
