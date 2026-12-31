//! Which cells of a grid are taken, a bit a cell.

use crate::{Area, COLUMNS_MAX, Cell, Span};

const _: () = assert!(COLUMNS_MAX <= u64::BITS, "a row is one word");

/// The taken cells.
pub(crate) struct Room {
    columns: u32,
    rows: Vec<u64>,
}

impl Room {
    /// A grid of `columns` where `taken` stand.
    pub(crate) fn new(columns: u32, taken: impl IntoIterator<Item = Area>) -> Self {
        let mut room = Self {
            columns,
            rows: Vec::new(),
        };
        for area in taken {
            room.take(area);
        }
        room
    }

    fn mask(area: Area) -> u64 {
        let bits = if area.w >= u64::BITS {
            u64::MAX
        } else {
            (1 << area.w) - 1
        };
        bits.checked_shl(area.x).unwrap_or(0)
    }

    /// Takes the cells of `area`.
    pub(crate) fn take(&mut self, area: Area) {
        let bottom = area.bottom() as usize;
        if self.rows.len() < bottom {
            self.rows.resize(bottom, 0);
        }
        for row in &mut self.rows[area.y as usize..bottom] {
            *row |= Self::mask(area);
        }
    }

    /// Whether `area` is inside the columns and none of its cells is taken.
    pub(crate) fn is_free(&self, area: Area) -> bool {
        let from = (area.y as usize).min(self.rows.len());
        let to = (area.bottom() as usize).min(self.rows.len());
        area.right() <= self.columns
            && self.rows[from..to]
                .iter()
                .all(|row| row & Self::mask(area) == 0)
    }

    /// The first free place for `span`, by row and then by column.
    pub(crate) fn first(&self, span: Span) -> Area {
        (0..=self.end())
            .flat_map(|y| {
                self.columns_for(span)
                    .map(move |x| Area::at(Cell::new(x, y), span))
            })
            .find(|&a| self.is_free(a))
            .expect("the rows under every block are free, and no span is wider than the grid")
    }

    /// The free place for `span` whose first cell is nearest to `want`; the upper and then the left one of two as near.
    pub(crate) fn nearest(&self, span: Span, want: Cell) -> Area {
        let mut best: Option<(u64, Area)> = None;
        for away in 0..=self.end().max(want.y) {
            let across = u64::from(away) * u64::from(away);
            if best.is_some_and(|(d, _)| d < across) {
                break;
            }
            let above = want.y.checked_sub(away);
            let below = (away > 0).then(|| want.y.saturating_add(away));
            for y in above.into_iter().chain(below) {
                for x in self.columns_for(span) {
                    let along = u64::from(x.abs_diff(want.x));
                    let d = along * along + across;
                    let area = Area::at(Cell::new(x, y), span);
                    if best.is_none_or(|(b, _)| d < b) && self.is_free(area) {
                        best = Some((d, area));
                    }
                }
            }
        }
        best.map_or_else(|| self.first(span), |(_, area)| area)
    }

    fn columns_for(&self, span: Span) -> impl Iterator<Item = u32> + use<> {
        0..=self.columns.saturating_sub(span.w)
    }

    fn end(&self) -> u32 {
        u32::try_from(self.rows.len()).unwrap_or(u32::MAX)
    }
}
