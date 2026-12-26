//! The ticks of an axis of names: a line at each, and its name as far as there is room.

use std::ops::Range;

use super::{GAP_ACROSS, GAP_UP, Label, Line, Room, TICKS_MAX, Tick, Ticks, Weight};
use crate::text::Measure;

/// The most room of a name beside an axis up, and the least of one shortened under an axis across, in font sizes.
const UP_MAX: f32 = 16.0;
const ACROSS_MIN: f32 = 3.0;

impl Line<'_> {
    /// The value at which name `row` stands.
    fn name_value(&self, row: usize) -> f64 {
        self.names_at.get(row).copied().unwrap_or(row as f64)
    }

    /// The names that the axis shows.
    fn shown(&self) -> Range<usize> {
        let len = self.names.len();
        if self.names_at.is_empty() {
            let first = (self.lo.ceil().max(0.0) as usize).min(len);
            let end = if self.hi < 0.0 {
                0
            } else {
                (self.hi.floor() as usize).saturating_add(1).min(len)
            };
            return first..end.max(first);
        }
        let first = self.names_at.partition_point(|v| *v < self.lo);
        first..self.names_at.partition_point(|v| *v <= self.hi).max(first)
    }
}

impl Ticks {
    /// A line for each name, and as many names as have room, evenly.
    pub(super) fn named(&mut self, line: &Line<'_>, room: &Room<'_>) {
        let shown = line.shown();
        let many = (shown.len() as f64 - 1.0).max(1.0);
        let each = if line.names_at.is_empty() {
            line.placed.len() / (line.hi - line.lo)
        } else {
            line.placed.len() / many
        };
        let steps = (0..6).flat_map(|e| [1usize, 2, 5].map(|m| m * 10usize.pow(e)));
        for every in steps {
            self.clear();
            let have = (each * every as f64) as f32;
            let count = self.each_name(line, room, (0, every), have);
            if count < 2 {
                break;
            }
            // two names that read the same when shortened say nothing
            if self.is_clear(room) && !self.has_twins() {
                return;
            }
        }
        // the first and the last, which have the most room
        let (first, last) = (shown.start, shown.end.saturating_sub(1));
        let every = last.saturating_sub(first).max(1);
        self.clear();
        self.each_name(line, room, (first, every), (line.placed.len() / 2.0) as f32);
    }

    /// Makes the ticks with every `every`th name counted from `first`, `have` points apart. Gives how many names there are.
    fn each_name(
        &mut self,
        line: &Line<'_>,
        room: &Room<'_>,
        (first, every): (usize, usize),
        have: f32,
    ) -> usize {
        use super::Along::{Across, Up};
        let most = match room.along {
            Across => (have - GAP_ACROSS).max(room.size * ACROSS_MIN),
            Up => room.size * UP_MAX,
        };
        let has_room = room.along == Across || have >= room.size + GAP_UP;
        let mut count = 0;
        let shown = line.shown();
        // of more names than lines have room only those with a text have a line
        let has_fine = shown.len() <= TICKS_MAX;
        // names here and there are counted from the first that shows
        let from_row = if line.names_at.is_empty() {
            first
        } else {
            first.max(shown.start)
        };
        for row in shown {
            let (value, name) = (line.name_value(row), &line.names[row]);
            let is_named = row >= from_row && (row - from_row).is_multiple_of(every);
            if self.list.len() >= TICKS_MAX || !(is_named || has_fine) {
                continue;
            }
            let Some(at) = line.placed.px(value) else {
                continue;
            };
            let at = at as f32;
            let is_named = is_named && has_room;
            let label = is_named.then(|| {
                let from = self.texts.len();
                let width = put_short(&mut self.texts, name, most, (room.measure, room.size));
                count += 1;
                Label {
                    from: from as u32,
                    to: self.texts.len() as u32,
                    width,
                    at: room.middle(at, width),
                }
            });
            self.list.push(Tick {
                value,
                at,
                weight: if is_named { Weight::Main } else { Weight::Fine },
                shown: value,
                label,
            });
        }
        if has_room { count } else { usize::MAX }
    }

    fn has_twins(&self) -> bool {
        let is_short = |t: &str| t.ends_with('…');
        self.list.iter().enumerate().any(|(i, tick)| {
            self.number(tick).filter(|t| is_short(t)).is_some_and(|t| {
                // the names near it: those far off are told apart by their place
                let near = self.list[..i].iter().rev().filter_map(|t| self.number(t));
                near.take(16).any(|other| other == t)
            })
        }) || (self.list.iter().all(|t| t.label.is_none()) && !self.list.is_empty())
    }
}

/// Writes `name`, cut to `most` points with an ellipsis. Gives its width.
fn put_short(out: &mut String, name: &str, most: f32, (measure, size): (&dyn Measure, f32)) -> f32 {
    let from = out.len();
    out.push_str(name);
    let mut width = measure.width(name, size);
    let mut keep = name.chars().count();
    while width > most && keep > 1 {
        keep = (keep - 1).min((keep as f32 * most / width) as usize).max(1);
        out.truncate(from);
        out.extend(name.chars().take(keep));
        out.truncate(from + out[from..].trim_end().len());
        out.push('…');
        width = measure.width(&out[from..], size);
    }
    width
}
