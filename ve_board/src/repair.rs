//! A board from outside put right: nothing is refused and nothing is lost.

use std::collections::BTreeSet;

use crate::grid::{at_least, inside};
use crate::room::Room;
use crate::{
    Area, BLOCK_MIN, Block, BlockId, Board, COLUMNS_MAX, Free, Grid, Kinds, Place, Pt, ROW_MAX,
    ROW_MIN, Size, Span,
};

/// What was put right in a board from a file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Repair {
    /// A block without an id, or with the id of an earlier one, got a new id.
    Renamed {
        /// The id in the file.
        was: BlockId,
        /// Its id now.
        id: BlockId,
    },
    /// A block that was too small, outside or over another got a place of its own.
    Placed {
        /// The block.
        id: BlockId,
        /// Its place in the file.
        from: Place,
        /// Its place now.
        to: Place,
    },
    /// The count of columns was out of range.
    Columns {
        /// The count in the file.
        from: u32,
        /// The count now.
        to: u32,
    },
    /// The height of a row was out of range.
    Row {
        /// The height in the file.
        from: Pt,
        /// The height now.
        to: Pt,
    },
    /// The page was too small for a block on it, or out of range.
    Page {
        /// The size in the file.
        from: Size,
        /// The size now.
        to: Size,
    },
}

impl<D> Board<D> {
    /// Makes the board keep the rules, whatever it held, and says what it changed. Blocks that break no rule stay where
    /// they are, locked ones before all others; the rest takes the nearest free places. A board that keeps the rules is
    /// left as it is.
    pub fn put_right(&mut self, kinds: &Kinds<D>) -> Vec<Repair> {
        let mut repairs = match self {
            Self::Grid(g) => rename(&mut g.blocks),
            Self::Free(f) => rename(&mut f.blocks),
        };
        match self {
            Self::Grid(g) => grid(g, kinds, &mut repairs),
            Self::Free(f) => free(f, kinds, &mut repairs),
        }
        repairs
    }
}

fn rename<P, D>(blocks: &mut [Block<P, D>]) -> Vec<Repair> {
    let mut used: BTreeSet<BlockId> = blocks.iter().map(|b| b.id.clone()).collect();
    let mut seen = BTreeSet::new();
    let mut repairs = Vec::new();
    for b in blocks {
        if b.id.as_str().is_empty() || !seen.insert(b.id.clone()) {
            let id = free_id(b.kind.as_str(), |id| used.contains(id));
            used.insert(id.clone());
            seen.insert(id.clone());
            let was = std::mem::replace(&mut b.id, id.clone());
            repairs.push(Repair::Renamed { was, id });
        }
    }
    repairs
}

/// `stem-1`, or the first number after it that is not taken.
pub(crate) fn free_id(stem: &str, is_taken: impl Fn(&BlockId) -> bool) -> BlockId {
    let stem = if stem.is_empty() { "block" } else { stem };
    (1_u64..)
        .map(|n| BlockId::from(format!("{stem}-{n}")))
        .find(|id| !is_taken(id))
        .expect("there are more numbers than blocks")
}

fn grid<D>(grid: &mut Grid<D>, kinds: &Kinds<D>, repairs: &mut Vec<Repair>) {
    let columns = grid.columns.clamp(1, COLUMNS_MAX);
    if columns != grid.columns {
        repairs.push(Repair::Columns {
            from: grid.columns,
            to: columns,
        });
        grid.columns = columns;
    }
    let row = grid.row.clamp(ROW_MIN, ROW_MAX);
    if row != grid.row {
        repairs.push(Repair::Row {
            from: grid.row,
            to: row,
        });
        grid.row = row;
    }
    let sized: Vec<Area> = grid
        .blocks
        .iter()
        .map(|b| {
            let least = kinds
                .get(&b.kind)
                .map_or(Span::new(1, 1), |k| k.least_in(columns));
            // One that stands out at the right moves in and keeps its size.
            let x = b.at.x.min(columns.saturating_sub(b.at.w));
            let at = Area { x, ..b.at };
            inside(at_least(at, at, least), columns, least)
        })
        .collect();
    let mut order: Vec<usize> = (0..grid.blocks.len()).collect();
    order.sort_by_key(|&i| {
        let b = &grid.blocks[i];
        (!b.locked, sized[i] != b.at)
    });
    let mut room = Room::new(columns, []);
    let mut homeless = Vec::new();
    for i in order {
        if room.is_free(sized[i]) {
            room.take(sized[i]);
            put(&mut grid.blocks[i], sized[i], repairs);
        } else {
            homeless.push(i);
        }
    }
    for i in homeless {
        let place = room.nearest(sized[i].span(), sized[i].cell());
        room.take(place);
        put(&mut grid.blocks[i], place, repairs);
    }
}

fn free<D>(free: &mut Free<D>, kinds: &Kinds<D>, repairs: &mut Vec<Repair>) {
    let least: Vec<Size> = free
        .blocks
        .iter()
        .map(|b| {
            kinds.get(&b.kind).map_or(
                Size {
                    w: BLOCK_MIN,
                    h: BLOCK_MIN,
                },
                |k| k.least_points(),
            )
        })
        .collect();
    let named = crate::Frame::at(crate::Point::default(), free.size)
        .in_range()
        .size();
    let size = least
        .iter()
        .fold(named, |size, &l| size.union(l))
        .union(Size {
            w: BLOCK_MIN,
            h: BLOCK_MIN,
        });
    if size != free.size {
        repairs.push(Repair::Page {
            from: free.size,
            to: size,
        });
        free.size = size;
    }
    free.step = free.step.max(Pt(0));
    for (b, &least) in free.blocks.iter_mut().zip(&least) {
        let to = crate::free::on_page(b.at, size, least);
        put(b, to, repairs);
    }
}

fn put<P: Copy + PartialEq + Into<Place>, D>(
    block: &mut Block<P, D>,
    to: P,
    repairs: &mut Vec<Repair>,
) {
    if block.at != to {
        repairs.push(Repair::Placed {
            id: block.id.clone(),
            from: block.at.into(),
            to: to.into(),
        });
        block.at = to;
    }
}
