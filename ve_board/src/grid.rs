//! The rules of a grid: how blocks make room, trade places, stretch and close gaps. Every function takes a [`Layout`]
//! without overlaps and leaves one.

use crate::room::Room;
use crate::{Area, Cell, End, Grid, Kinds, ROWS_MAX, SPAN_ROWS_MAX, Sides, Span};

/// A block as the rules see it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Item {
    pub(crate) area: Area,
    /// As small as a neighbour may make it.
    pub(crate) least: Span,
    /// Its kind is known, so its size may change.
    pub(crate) known: bool,
    pub(crate) locked: bool,
}

/// What a rule did beside the plain thing, by the index of the other block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    Traded(usize),
    Shrunk(usize),
    GaveWay(usize),
    HeldBy(usize),
    Elsewhere,
    Least(Span),
    AtEdge,
}

/// The blocks of a grid while a rule is worked out.
#[derive(Clone, Debug)]
pub(crate) struct Layout {
    pub(crate) columns: u32,
    pub(crate) items: Vec<Item>,
}

impl Layout {
    pub(crate) fn of<D>(grid: &Grid<D>, kinds: &Kinds<D>) -> Self {
        let items = grid
            .blocks
            .iter()
            .map(|b| {
                let kind = kinds.get(&b.kind);
                // How small a block of an unknown kind may be is not known, so it keeps its size.
                let least = kind.map_or(b.at.span(), |k| k.least_in(grid.columns));
                Item {
                    area: b.at,
                    least,
                    known: kind.is_some(),
                    locked: b.locked,
                }
            })
            .collect();
        Self {
            columns: grid.columns,
            items,
        }
    }

    /// Gives the blocks of `grid`, the one it was made of, their areas.
    pub(crate) fn give_to<D>(&self, grid: &mut Grid<D>) {
        for (block, item) in grid.blocks.iter_mut().zip(&self.items) {
            block.at = item.area;
        }
    }

    fn others(&self, index: usize) -> impl Iterator<Item = (usize, Item)> + '_ {
        self.items
            .iter()
            .copied()
            .enumerate()
            .filter(move |&(i, _)| i != index)
    }

    fn room_without(&self, index: usize) -> Room {
        Room::new(self.columns, self.others(index).map(|(_, item)| item.area))
    }

    /// Puts block `index` with its first cell at `to`, or as near as the rules allow:
    /// 1. there, when it is free;
    /// 2. in the place of a block of the same size that it covers by half or more, which takes its place;
    /// 3. in the nearest free place that still touches where it was put;
    /// 4. there, when the blocks in the way are not locked: they shrink, and give way where they cannot;
    /// 5. in the nearest free place.
    pub(crate) fn move_to(&mut self, index: usize, to: Cell) -> Vec<Effect> {
        let was = self.items[index].area;
        let span = was.span();
        let inside = Cell::new(to.x.min(self.columns - span.w), to.y.min(ROWS_MAX));
        let mut effects = Vec::new();
        if inside != to {
            effects.push(Effect::AtEdge);
        }
        let wanted = Area::at(inside, span);
        let room = self.room_without(index);
        if room.is_free(wanted) {
            self.items[index].area = wanted;
            return effects;
        }
        let covered = self
            .others(index)
            .filter(|(_, o)| !o.locked && o.area.span() == span)
            .find(|(_, o)| 2 * o.area.shared_cells(wanted) >= span.cells());
        if let Some((other, item)) = covered {
            self.items[index].area = item.area;
            self.items[other].area = was;
            effects.push(Effect::Traded(other));
            return effects;
        }
        let nearest = room.nearest(span, inside);
        let holder = self
            .others(index)
            .find(|(_, o)| o.locked && o.area.overlaps(wanted));
        if let Some((holder, _)) = holder {
            effects.push(Effect::HeldBy(holder));
        }
        if holder.is_some() || nearest.overlaps(wanted) {
            self.items[index].area = nearest;
            effects.push(Effect::Elsewhere);
            return effects;
        }
        self.items[index].area = wanted;
        self.make_room(index, &mut effects);
        effects
    }

    /// Gives block `index` the area `to`, within its least size, the grid and the locked blocks; the others make room.
    pub(crate) fn stretch_to(&mut self, index: usize, to: Area) -> Vec<Effect> {
        let Item {
            area: was, least, ..
        } = self.items[index];
        let mut effects = Vec::new();
        let mut area = at_least(to, was, least);
        if area != to {
            effects.push(Effect::Least(least));
        }
        let inside = inside(area, self.columns, least);
        if inside != area {
            effects.push(Effect::AtEdge);
            area = inside;
        }
        while let Some((holder, held)) = self
            .others(index)
            .find(|(_, o)| o.locked && o.area.overlaps(area))
        {
            effects.push(Effect::HeldBy(holder));
            let cut = cuts(area, held.area)
                .into_iter()
                .filter(|c| c.span().holds(least))
                .max_by_key(|c| (c.shared_cells(was), c.span().cells()));
            // Only an area put far from the block itself has no such part.
            let Some(cut) = cut else {
                area = was;
                break;
            };
            area = cut;
        }
        self.items[index].area = area;
        self.make_room(index, &mut effects);
        effects
    }

    /// The blocks under block `index` shrink out of its way, each down to its least size; those that cannot take the
    /// nearest free place.
    fn make_room(&mut self, index: usize, effects: &mut Vec<Effect>) {
        let area = self.items[index].area;
        let in_way: Vec<usize> = self
            .others(index)
            .filter(|(_, o)| o.area.overlaps(area))
            .map(|(i, _)| i)
            .collect();
        let mut moving = Vec::new();
        for i in in_way {
            let Item {
                area: its, least, ..
            } = self.items[i];
            let part = cuts(its, area)
                .into_iter()
                .filter(|c| c.span().holds(least))
                .max_by_key(|c| c.span().cells());
            match part {
                Some(part) => {
                    self.items[i].area = part;
                    effects.push(Effect::Shrunk(i));
                }
                None => moving.push(i),
            }
        }
        let standing = self
            .items
            .iter()
            .enumerate()
            .filter(|(i, _)| !moving.contains(i));
        let mut room = Room::new(self.columns, standing.map(|(_, o)| o.area));
        moving.sort_by_key(|&i| (self.items[i].area.y, self.items[i].area.x));
        for i in moving {
            let its = self.items[i].area;
            let place = room.nearest(its.span(), its.cell());
            room.take(place);
            self.items[i].area = place;
            effects.push(Effect::GaveWay(i));
        }
    }

    /// Where a new block goes: `sizes` are the offered ones, the first of them the usual one.
    pub(crate) fn place_new(&self, at: NewAt, sizes: &[Span], least: Span) -> (Area, Vec<Effect>) {
        let room = Room::new(self.columns, self.items.iter().map(|i| i.area));
        let usual = sizes.first().copied().unwrap_or(least);
        match at {
            NewAt::FirstFree => (room.first(usual), Vec::new()),
            NewAt::Cell(cell) => {
                let cell = Cell::new(cell.x.min(self.columns - 1), cell.y.min(ROWS_MAX));
                let fits = sizes
                    .iter()
                    .chain([&least])
                    .find_map(|&span| around(&room, span, cell));
                match fits {
                    Some(area) => (area, Vec::new()),
                    None => (room.nearest(usual, cell), vec![Effect::Elsewhere]),
                }
            }
            NewAt::Area(to) => {
                let area = inside(at_least(to, to, least), self.columns, least);
                let place = room.nearest(area.span(), area.cell());
                let effects = if place == to {
                    Vec::new()
                } else {
                    vec![Effect::Elsewhere]
                };
                (place, effects)
            }
        }
    }

    /// Moves every block up and then left as far as it goes, then widens and heightens them a cell at a time into what is
    /// still free above the lowest edge. Locked blocks stand still, blocks of an unknown kind keep their size.
    pub(crate) fn fill_gaps(&mut self) {
        let mut order: Vec<usize> = (0..self.items.len()).collect();
        order.sort_by_key(|&i| (self.items[i].area.y, self.items[i].area.x));
        order.retain(|&i| !self.items[i].locked);
        loop {
            let up = self.shift_all(&order, |a| {
                Some(Area {
                    y: a.y.checked_sub(1)?,
                    ..a
                })
            });
            let left = self.shift_all(&order, |a| {
                Some(Area {
                    x: a.x.checked_sub(1)?,
                    ..a
                })
            });
            if !up && !left {
                break;
            }
        }
        order.retain(|&i| self.items[i].known);
        self.grow(&order);
    }

    /// Moves every block that is not locked up as far as it goes, the upper ones first. Sizes and columns stay.
    pub(crate) fn rise(&mut self) {
        let mut order: Vec<usize> = (0..self.items.len()).collect();
        order.retain(|&i| !self.items[i].locked);
        order.sort_by_key(|&i| (self.items[i].area.y, self.items[i].area.x));
        // One pass does: what rises later comes from under those before it and opens nothing over them.
        self.shift_all(&order, |a| {
            Some(Area {
                y: a.y.checked_sub(1)?,
                ..a
            })
        });
    }

    /// Steps each block of `order` by `step` as often as it goes; whether any moved.
    fn shift_all(&mut self, order: &[usize], step: impl Fn(Area) -> Option<Area>) -> bool {
        let mut any = false;
        for &i in order {
            let room = self.room_without(i);
            while let Some(next) = step(self.items[i].area).filter(|&a| room.is_free(a)) {
                self.items[i].area = next;
                any = true;
            }
        }
        any
    }

    /// Widens, then heightens the blocks of `order` in turns of one cell, so those side by side share what is free.
    fn grow(&mut self, order: &[usize]) {
        let bottom = self
            .items
            .iter()
            .map(|i| i.area.bottom())
            .max()
            .unwrap_or(0);
        let across = [End::High, End::Low].map(|e| Sides {
            x: Some(e),
            y: None,
        });
        let down = [End::High, End::Low].map(|e| Sides {
            x: None,
            y: Some(e),
        });
        for sides in [across, down] {
            loop {
                let mut any = false;
                for &i in order {
                    for side in sides {
                        any |= self.grow_by_one(i, side, bottom) || self.widen_pushing(i, side);
                    }
                }
                if !any {
                    break;
                }
            }
        }
    }

    /// Pulls `side` of block `index` out by one cell if that is free and above `bottom`.
    fn grow_by_one(&mut self, index: usize, side: Sides, bottom: u32) -> bool {
        let out = |end| if end == Some(End::Low) { -1 } else { 1 };
        let area = self.items[index].area;
        let next = area.pulled(side, out(side.x), out(side.y));
        let is_allowed = next != area && next.bottom() <= bottom && next.h <= SPAN_ROWS_MAX;
        let grows = is_allowed && self.room_without(index).is_free(next);
        if grows {
            self.items[index].area = next;
        }
        grows
    }

    /// Widens block `index` to the right by one column, pushing those beside it into what is free behind them.
    fn widen_pushing(&mut self, index: usize, side: Sides) -> bool {
        if side.x != Some(End::High) {
            return false;
        }
        let mut areas: Vec<Area> = self.items.iter().map(|i| i.area).collect();
        areas[index].w += 1;
        let mut pushed = vec![index];
        while let Some(by) = pushed.pop() {
            if areas[by].right() > self.columns {
                return false;
            }
            for i in 0..areas.len() {
                if i != by && areas[i].overlaps(areas[by]) {
                    if i == index || self.items[i].locked {
                        return false;
                    }
                    areas[i].x += 1;
                    pushed.push(i);
                }
            }
        }
        for (item, area) in self.items.iter_mut().zip(areas) {
            item.area = area;
        }
        true
    }

    /// The same blocks in fewer columns, in reading order: each keeps its size where it fits, and those side by side share
    /// what is left of the width.
    pub(crate) fn packed(&self, columns: u32) -> Vec<Area> {
        let mut order: Vec<usize> = (0..self.items.len()).collect();
        order.sort_by_key(|&i| (self.items[i].area.y, self.items[i].area.x));
        let mut packed = Self {
            columns,
            items: self.items.clone(),
        };
        let mut room = Room::new(columns, []);
        let mut above = 0;
        for &i in &order {
            let item = &mut packed.items[i];
            let span = Span::new(item.area.w.min(columns), item.area.h);
            // Never above the block before it: the order of reading stays.
            let place = (above..)
                .flat_map(|y| (0..=columns - span.w).map(move |x| Area::at(Cell::new(x, y), span)))
                .find(|&a| room.is_free(a))
                .expect("the rows under every block are free");
            above = place.y;
            room.take(place);
            item.area = place;
        }
        order.retain(|&i| packed.items[i].known);
        packed.grow(&order);
        packed.items.iter().map(|i| i.area).collect()
    }
}

/// Where a new block is wanted.
#[derive(Clone, Copy, Debug)]
pub(crate) enum NewAt {
    FirstFree,
    Cell(Cell),
    Area(Area),
}

/// A free place for `span` that has `cell` in it, the one that begins nearest to it.
fn around(room: &Room, span: Span, cell: Cell) -> Option<Area> {
    let up = 0..span.h.min(cell.y + 1);
    up.flat_map(|dy| (0..span.w.min(cell.x + 1)).map(move |dx| (dx, dy)))
        .map(|(dx, dy)| (dx + dy, Area::at(Cell::new(cell.x - dx, cell.y - dy), span)))
        .filter(|&(_, area)| room.is_free(area))
        .min_by_key(|&(away, _)| away)
        .map(|(_, area)| area)
}

/// `area` at its least size or more. Where a low side was pulled in too far, the high side stays where it `was`.
pub(crate) fn at_least(area: Area, was: Area, least: Span) -> Area {
    let side = |at: u32, len: u32, was_at: u32, was_len: u32, least: u32| {
        if len >= least {
            (at, len)
        } else if at != was_at && at + len == was_at + was_len {
            ((at + len).saturating_sub(least), least)
        } else {
            (at, least)
        }
    };
    // Bounded first, so that no sum below overflows.
    let bounded = |a: Area| Area::new(a.x.min(FAR), a.y.min(FAR), a.w.min(FAR), a.h.min(FAR));
    let (area, was) = (bounded(area), bounded(was));
    let (x, w) = side(area.x, area.w, was.x, was.w, least.w);
    let (y, h) = side(area.y, area.h, was.y, was.h, least.h);
    Area::new(x, y, w, h)
}

/// Farther than any place on a grid, and two of them still fit a `u32`.
const FAR: u32 = 1 << 20;

/// `area`, which is at least `least`, cut to the grid. One that stands outside whole moves in.
pub(crate) fn inside(area: Area, columns: u32, least: Span) -> Area {
    let x = area.x.min(columns - least.w);
    let y = area.y.min(ROWS_MAX);
    let w = area.w.min(columns - x);
    let h = area.h.min(SPAN_ROWS_MAX.max(least.h));
    Area::new(x, y, w, h)
}

/// The four parts of `area` beside, above and under `by`; those that are empty are left out.
fn cuts(area: Area, by: Area) -> Vec<Area> {
    let left = Area {
        w: by.x.saturating_sub(area.x).min(area.w),
        ..area
    };
    let right_from = by.right().max(area.x);
    let right = Area {
        x: right_from,
        w: area.right().saturating_sub(right_from),
        ..area
    };
    let above = Area {
        h: by.y.saturating_sub(area.y).min(area.h),
        ..area
    };
    let under_from = by.bottom().max(area.y);
    let under = Area {
        y: under_from,
        h: area.bottom().saturating_sub(under_from),
        ..area
    };
    [left, right, above, under]
        .into_iter()
        .filter(|a| a.span().cells() > 0)
        .collect()
}
