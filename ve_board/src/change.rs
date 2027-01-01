//! One deed on a board, by hand or by a command, and what came of it.

use std::collections::BTreeMap;
use std::fmt;

use crate::grid::{Effect, Layout, NewAt};
use crate::repair::free_id;
use crate::{
    Area, BLOCK_MIN, BLOCKS_MAX, Block, BlockId, Board, Cell, End, Extent, Frame, Free, Grid, Kind,
    KindId, Kinds, Place, Point, Pt, Sides, Size, Spot, free,
};

/// Where a new block goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Where {
    /// To the first free place, in its usual size.
    FirstFree,
    /// Over this cell, in the first offered size that fits there; or with its corner at this point.
    Spot(Spot),
    /// Here and this large, or as near as there is room.
    Place(Place),
}

/// Where a block goes in the order of drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Layer {
    /// On top of all.
    Front,
    /// One up.
    Up,
    /// One down.
    Down,
    /// Under all.
    Back,
}

/// A way to step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Direction {
    /// To the left.
    Left,
    /// To the right.
    Right,
    /// Up.
    Up,
    /// Down.
    Down,
}

/// One deed on a board. The hand of `ve_board_ui` does nothing that is not one of these.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Change<D> {
    /// Puts a new block on the board.
    Add {
        /// Its id; without one it gets a free one made of its kind.
        id: Option<BlockId>,
        /// Its kind, one the app knows.
        kind: KindId,
        /// Where it goes.
        at: Where,
        /// What it holds; without it what its kind gives a new block.
        data: Option<D>,
    },
    /// Takes a block off the board.
    Remove {
        /// The block.
        id: BlockId,
    },
    /// Moves a block, or trades its place with one of the same size.
    Move {
        /// The block.
        id: BlockId,
        /// Where its top left goes.
        to: Spot,
    },
    /// Gives a block another size. On a grid its neighbours make room.
    Stretch {
        /// The block.
        id: BlockId,
        /// Its new place and size.
        to: Place,
    },
    /// Changes what a block holds.
    SetData {
        /// The block.
        id: BlockId,
        /// What it holds from now on.
        data: D,
    },
    /// Locks a block where it is, or unlocks it.
    SetLocked {
        /// The block.
        id: BlockId,
        /// Locked from now on.
        locked: bool,
    },
    /// Changes the order of drawing on a free page.
    SetLayer {
        /// The block.
        id: BlockId,
        /// Where it goes.
        to: Layer,
    },
    /// Moves the blocks of a grid together and stretches them over what is left free.
    FillGaps,
    /// Gives a free page another size; blocks move in from its edges.
    SetPage {
        /// The new size.
        size: Size,
    },
}

impl<D> Change<D> {
    /// A new block of `kind`, with a free id and what its kind holds.
    pub fn add(kind: impl Into<KindId>, at: Where) -> Self {
        Self::Add {
            id: None,
            kind: kind.into(),
            at,
            data: None,
        }
    }
}

/// What is different on a board after a change, an undo or a revert.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Event {
    /// A block is new.
    Added {
        /// The block.
        id: BlockId,
        /// Its kind.
        kind: KindId,
        /// Its place and size.
        at: Place,
    },
    /// A block is gone.
    Removed {
        /// The block.
        id: BlockId,
    },
    /// A block has another place or size.
    Placed {
        /// The block.
        id: BlockId,
        /// Before.
        from: Place,
        /// Now.
        to: Place,
    },
    /// A block holds something else.
    DataSet {
        /// The block.
        id: BlockId,
    },
    /// A block is locked now, or no longer.
    Locked {
        /// The block.
        id: BlockId,
        /// Locked now.
        locked: bool,
    },
    /// The blocks are drawn in another order.
    Reordered {
        /// All of them, the lowest first.
        order: Vec<BlockId>,
    },
    /// The free page has another size.
    PageSet {
        /// Before.
        from: Size,
        /// Now.
        to: Size,
    },
}

/// What a change did beside the plain thing, for a person to read while the block is still held.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Note {
    /// It took the place of this block, which took its place.
    Traded(BlockId),
    /// This neighbour got smaller.
    Shrunk(BlockId),
    /// This neighbour is as small as it gets and moved away.
    GaveWay(BlockId),
    /// This block is locked and did not make room.
    HeldBy(BlockId),
    /// The place was taken, so it went to the nearest free one.
    Elsewhere,
    /// It gets no smaller than this.
    Least(Extent),
    /// The board ends here.
    AtEdge,
}

/// Why a change was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Refusal {
    /// The board has no such block.
    NoBlock(BlockId),
    /// The app does not know this kind, so it cannot make or stretch a block of it.
    UnknownKind(KindId),
    /// Another block has this id.
    IdTaken(BlockId),
    /// The block is locked.
    Locked(BlockId),
    /// The change is for the other sort of board.
    OtherBoard,
    /// The board has as many blocks as it takes.
    Full {
        /// The most it takes.
        max: usize,
    },
    /// There is nothing further that way.
    NoFurther,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoBlock(id) => write!(f, "there is no block {id}"),
            Self::UnknownKind(kind) => write!(f, "the kind {kind} is not known to this version"),
            Self::IdTaken(id) => write!(f, "there is a block {id} already"),
            Self::Locked(id) => write!(f, "{id} is locked: unlock it first"),
            Self::OtherBoard => f.write_str(
                "this is for the other sort of board: a grid has cells, a free page points",
            ),
            Self::Full { max } => write!(f, "a board takes {max} blocks: remove one first"),
            Self::NoFurther => f.write_str("the board ends here"),
        }
    }
}

impl std::error::Error for Refusal {}

/// A board after a change that is not done yet: a preview.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome<D> {
    /// The board as the change would leave it.
    pub board: Board<D>,
    /// What the change did beside the plain thing.
    pub notes: Vec<Note>,
}

impl<D: Clone + PartialEq> Board<D> {
    /// The board after `change`; this one stays as it is.
    ///
    /// # Errors
    ///
    /// When the change cannot be done at all. One that can be done in part is done as far as it goes and says so in
    /// [`Outcome::notes`].
    pub fn changed(&self, kinds: &Kinds<D>, change: &Change<D>) -> Result<Outcome<D>, Refusal> {
        let mut board = self.clone();
        let notes = match &mut board {
            Self::Grid(g) => change_grid(g, kinds, change)?,
            Self::Free(f) => change_free(f, kinds, change)?,
        };
        Ok(Outcome { board, notes })
    }

    /// The change that moves block `id` one step: to the next cell where it can stand that way, or by `by` points.
    ///
    /// # Errors
    ///
    /// When the block is not there or locked, or nothing is further that way.
    pub fn step(
        &self,
        kinds: &Kinds<D>,
        id: &BlockId,
        way: Direction,
        by: Pt,
    ) -> Result<Change<D>, Refusal> {
        self.step_with(kinds, (id, way, by), false)
    }

    /// As [`step`](Self::step); `is_rising` says that blocks rise into the gaps over them after it.
    pub(crate) fn step_with(
        &self,
        kinds: &Kinds<D>,
        (id, way, by): (&BlockId, Direction, Pt),
        is_rising: bool,
    ) -> Result<Change<D>, Refusal> {
        let index = self.index(id).ok_or_else(|| Refusal::NoBlock(id.clone()))?;
        let to = match self {
            Self::Grid(g) => {
                let layout = Layout::of(g, kinds);
                let to = step_cell(&layout, index, way, is_rising);
                Spot::Cell(to.ok_or(Refusal::NoFurther)?)
            }
            Self::Free(f) => {
                let at = f.blocks[index].at;
                let (dx, dy) = way.of(by.0);
                let to = Frame {
                    x: at.x + Pt(dx),
                    y: at.y + Pt(dy),
                    ..at
                };
                let to = free::on_page(to, f.size, at.size());
                if to == at {
                    return Err(Refusal::NoFurther);
                }
                Spot::Point(to.point())
            }
        };
        if self.get(index).is_some_and(|b| b.locked) {
            return Err(Refusal::Locked(id.clone()));
        }
        Ok(Change::Move { id: id.clone(), to })
    }

    /// The change that stretches block `id` by a step at its right or lower side: a cell, or `by` points. Left and up make
    /// it smaller.
    ///
    /// # Errors
    ///
    /// When the block is not there.
    pub fn step_size(&self, id: &BlockId, way: Direction, by: Pt) -> Result<Change<D>, Refusal> {
        let block = self.block(id).ok_or_else(|| Refusal::NoBlock(id.clone()))?;
        let sides = match way {
            Direction::Left | Direction::Right => Sides {
                x: Some(End::High),
                y: None,
            },
            Direction::Up | Direction::Down => Sides {
                x: None,
                y: Some(End::High),
            },
        };
        let to = match block.at {
            Place::Cells(area) => {
                let (dx, dy) = way.of(1);
                // One cell less than one is asked as none, so the answer names the least size.
                let w = area.w.saturating_add_signed(dx);
                let h = area.h.saturating_add_signed(dy);
                Place::Cells(Area { w, h, ..area })
            }
            Place::Points(frame) => {
                let (dx, dy) = way.of(by.0);
                Place::Points(frame.pulled(sides, Pt(dx), Pt(dy)))
            }
        };
        Ok(Change::Stretch { id: id.clone(), to })
    }

    /// What is different in `after`.
    pub fn events_to(&self, after: &Self) -> Vec<Event> {
        let before: BTreeMap<&BlockId, _> = self.blocks().map(|b| (b.id, b)).collect();
        let now: BTreeMap<&BlockId, _> = after.blocks().map(|b| (b.id, b)).collect();
        let mut events = Vec::new();
        if let (Self::Free(a), Self::Free(b)) = (self, after)
            && a.size != b.size
        {
            events.push(Event::PageSet {
                from: a.size,
                to: b.size,
            });
        }
        let gone = self.blocks().filter(|b| !now.contains_key(b.id));
        events.extend(gone.map(|b| Event::Removed { id: b.id.clone() }));
        for b in after.blocks() {
            let id = b.id.clone();
            let Some(was) = before.get(b.id).filter(|w| w.kind == b.kind) else {
                events.push(Event::Added {
                    id,
                    kind: b.kind.clone(),
                    at: b.at,
                });
                continue;
            };
            if was.at != b.at {
                events.push(Event::Placed {
                    id: id.clone(),
                    from: was.at,
                    to: b.at,
                });
            }
            if was.data != b.data {
                events.push(Event::DataSet { id: id.clone() });
            }
            if was.locked != b.locked {
                events.push(Event::Locked {
                    id,
                    locked: b.locked,
                });
            }
        }
        let stayed = self
            .blocks()
            .map(|b| b.id)
            .filter(|id| now.contains_key(id));
        if !stayed.eq(after
            .blocks()
            .map(|b| b.id)
            .filter(|id| before.contains_key(id)))
        {
            events.push(Event::Reordered {
                order: after.blocks().map(|b| b.id.clone()).collect(),
            });
        }
        events
    }
}

impl Direction {
    /// `by` this way: across and down.
    fn of(self, by: i32) -> (i32, i32) {
        match self {
            Self::Left => (-by, 0),
            Self::Right => (by, 0),
            Self::Up => (0, -by),
            Self::Down => (0, by),
        }
    }
}

/// The nearest cell to ask for that brings block `index` further `way`, straight if there is one. A neighbour in between is
/// stepped over. Where blocks rise after the step, one that leaves every block its size comes first.
fn step_cell(layout: &Layout, index: usize, way: Direction, is_rising: bool) -> Option<Cell> {
    let from = layout.items[index].area;
    let bottom = layout
        .items
        .iter()
        .map(|i| i.area.bottom())
        .max()
        .unwrap_or(0);
    let steps = match way {
        Direction::Left => from.x,
        Direction::Right => layout.columns - from.right(),
        Direction::Up => from.y,
        Direction::Down => bottom.saturating_sub(from.y).max(1),
    };
    // The best so far: how good it is, 0 the best, and where.
    let mut best: Option<(u8, Cell)> = None;
    for n in 1..=steps {
        let n = i32::try_from(n).ok()?;
        let (dx, dy) = way.of(n);
        let to = Cell::new(
            from.x.saturating_add_signed(dx),
            from.y.saturating_add_signed(dy),
        );
        let mut tried = layout.clone();
        tried.move_to(index, to);
        if is_rising {
            tried.rise();
        }
        let now = tried.items[index].area;
        let (is_further, is_straight) = match way {
            Direction::Left => (now.x < from.x, now.y == from.y),
            Direction::Right => (now.x > from.x, now.y == from.y),
            Direction::Up => (now.y < from.y, now.x == from.x),
            Direction::Down => (now.y > from.y, now.x == from.x),
        };
        if !is_further {
            continue;
        }
        let mut pairs = tried.items.iter().zip(&layout.items);
        let is_kept = !is_rising || pairs.all(|(now, was)| now.area.span() == was.area.span());
        let rank = 2 * u8::from(!is_straight) + u8::from(!is_kept);
        if rank == 0 {
            return Some(to);
        }
        if best.is_none_or(|(least, _)| rank < least) {
            best = Some((rank, to));
        }
    }
    best.map(|(_, to)| to)
}

fn find<P, D>(blocks: &[Block<P, D>], id: &BlockId) -> Result<usize, Refusal> {
    blocks
        .iter()
        .position(|b| b.id == *id)
        .ok_or_else(|| Refusal::NoBlock(id.clone()))
}

/// The place in the list of block `id`, which is not locked.
fn find_loose<P, D>(blocks: &[Block<P, D>], id: &BlockId) -> Result<usize, Refusal> {
    let index = find(blocks, id)?;
    if blocks[index].locked {
        Err(Refusal::Locked(id.clone()))
    } else {
        Ok(index)
    }
}

fn known<'a, D>(kinds: &'a Kinds<D>, id: &KindId) -> Result<&'a Kind<D>, Refusal> {
    kinds
        .get(id)
        .ok_or_else(|| Refusal::UnknownKind(id.clone()))
}

/// The parts of a change that are the same on both boards. `None` when it is about places.
fn change_block<P, D: Clone>(
    blocks: &mut Vec<Block<P, D>>,
    change: &Change<D>,
) -> Result<Option<Vec<Note>>, Refusal> {
    match change {
        Change::Remove { id } => {
            let index = find_loose(blocks, id)?;
            blocks.remove(index);
        }
        Change::SetData { id, data } => {
            let index = find(blocks, id)?;
            blocks[index].data = data.clone();
        }
        Change::SetLocked { id, locked } => {
            let index = find(blocks, id)?;
            blocks[index].locked = *locked;
        }
        _ => return Ok(None),
    }
    Ok(Some(Vec::new()))
}

/// The block of a [`Change::Add`], at a place `place` finds.
fn new_block<P, D: Clone>(
    blocks: &[Block<P, D>],
    kind: &Kind<D>,
    id: Option<&BlockId>,
    data: Option<&D>,
    at: P,
) -> Result<Block<P, D>, Refusal> {
    let is_taken = |id: &BlockId| blocks.iter().any(|b| b.id == *id);
    if blocks.len() >= BLOCKS_MAX {
        return Err(Refusal::Full { max: BLOCKS_MAX });
    }
    let id = match id {
        Some(id) if is_taken(id) => return Err(Refusal::IdTaken(id.clone())),
        Some(id) => id.clone(),
        None => free_id(kind.id.as_str(), is_taken),
    };
    let data = data.unwrap_or(&kind.data).clone();
    Ok(Block::new(id, kind.id.clone(), at, data))
}

fn change_grid<D: Clone>(
    grid: &mut Grid<D>,
    kinds: &Kinds<D>,
    change: &Change<D>,
) -> Result<Vec<Note>, Refusal> {
    if let Some(notes) = change_block(&mut grid.blocks, change)? {
        return Ok(notes);
    }
    let mut layout = Layout::of(grid, kinds);
    let effects = match change {
        Change::Add { id, kind, at, data } => {
            let new = (id.as_ref(), known(kinds, kind)?, data.as_ref());
            return add_to_grid(grid, &mut layout, new, at);
        }
        Change::Move {
            id,
            to: Spot::Cell(to),
        } => layout.move_to(find_loose(&grid.blocks, id)?, *to),
        Change::Stretch {
            id,
            to: Place::Cells(to),
        } => {
            let index = find_loose(&grid.blocks, id)?;
            known(kinds, &grid.blocks[index].kind)?;
            layout.stretch_to(index, *to)
        }
        Change::FillGaps => {
            layout.fill_gaps();
            Vec::new()
        }
        _ => return Err(Refusal::OtherBoard),
    };
    layout.give_to(grid);
    Ok(notes(&grid.blocks, effects))
}

/// A block to add: its id if it has one, its kind, and its data if it is not the kind's.
type New<'a, D> = (Option<&'a BlockId>, &'a Kind<D>, Option<&'a D>);

fn add_to_grid<D: Clone>(
    grid: &mut Grid<D>,
    layout: &mut Layout,
    (id, kind, data): New<'_, D>,
    at: &Where,
) -> Result<Vec<Note>, Refusal> {
    let at = match at {
        Where::FirstFree => NewAt::FirstFree,
        Where::Spot(Spot::Cell(cell)) => NewAt::Cell(*cell),
        Where::Place(Place::Cells(area)) => NewAt::Area(*area),
        Where::Spot(Spot::Point(_)) | Where::Place(Place::Points(_)) => {
            return Err(Refusal::OtherBoard);
        }
    };
    let sizes = kind.sizes_in(grid.columns);
    let (area, effects) = layout.place_new(at, &sizes, kind.least_in(grid.columns));
    let block = new_block(&grid.blocks, kind, id, data, area)?;
    grid.blocks.push(block);
    Ok(notes(&grid.blocks, effects))
}

fn notes<P, D>(blocks: &[Block<P, D>], effects: Vec<Effect>) -> Vec<Note> {
    let id = |i: usize| blocks[i].id.clone();
    let note = |e| match e {
        Effect::Traded(i) => Note::Traded(id(i)),
        Effect::Shrunk(i) => Note::Shrunk(id(i)),
        Effect::GaveWay(i) => Note::GaveWay(id(i)),
        Effect::HeldBy(i) => Note::HeldBy(id(i)),
        Effect::Elsewhere => Note::Elsewhere,
        Effect::Least(span) => Note::Least(Extent::Cells(span)),
        Effect::AtEdge => Note::AtEdge,
    };
    effects.into_iter().map(note).collect()
}

fn change_free<D: Clone>(
    page: &mut Free<D>,
    kinds: &Kinds<D>,
    change: &Change<D>,
) -> Result<Vec<Note>, Refusal> {
    if let Some(notes) = change_block(&mut page.blocks, change)? {
        return Ok(notes);
    }
    match change {
        Change::Add { id, kind, at, data } => {
            let new = (id.as_ref(), known(kinds, kind)?, data.as_ref());
            add_to_page(page, new, at)
        }
        Change::Move {
            id,
            to: Spot::Point(to),
        } => {
            let index = find_loose(&page.blocks, id)?;
            let size = page.blocks[index].at.size();
            let wanted = Frame::at(*to, size);
            let at = free::on_page(wanted, page.size, size);
            page.blocks[index].at = at;
            Ok(note_if(at != wanted, Note::AtEdge))
        }
        Change::Stretch {
            id,
            to: Place::Points(to),
        } => {
            let index = find_loose(&page.blocks, id)?;
            let least = known(kinds, &page.blocks[index].kind)?.least_points();
            let at = free::stretched(*to, page.blocks[index].at, page.size, least);
            page.blocks[index].at = at;
            let mut notes = note_if(
                at.w > to.w || at.h > to.h,
                Note::Least(Extent::Points(least)),
            );
            notes.extend(note_if(at.w < to.w || at.h < to.h, Note::AtEdge));
            Ok(notes)
        }
        Change::SetLayer { id, to } => {
            let from = find_loose(&page.blocks, id)?;
            set_layer(&mut page.blocks, from, *to);
            Ok(Vec::new())
        }
        Change::SetPage { size } => {
            set_page(page, kinds, *size);
            Ok(Vec::new())
        }
        _ => Err(Refusal::OtherBoard),
    }
}

fn note_if(is_so: bool, note: Note) -> Vec<Note> {
    is_so.then_some(note).into_iter().collect()
}

fn add_to_page<D: Clone>(
    page: &mut Free<D>,
    (id, kind, data): New<'_, D>,
    at: &Where,
) -> Result<Vec<Note>, Refusal> {
    let (least, new) = (kind.least_points(), kind.new_points());
    let new = Size {
        w: new.w.min(page.size.w),
        h: new.h.min(page.size.h),
    };
    let wanted = match at {
        Where::FirstFree => {
            let taken: Vec<Frame> = page.blocks.iter().map(|b| b.at).collect();
            Frame::at(free::first_free(page.size, page.step, new, &taken), new)
        }
        Where::Spot(Spot::Point(point)) => Frame::at(*point, new),
        Where::Place(Place::Points(frame)) => *frame,
        Where::Spot(Spot::Cell(_)) | Where::Place(Place::Cells(_)) => {
            return Err(Refusal::OtherBoard);
        }
    };
    // A kind larger than the page makes the page larger.
    page.size = page.size.union(least);
    let at = free::on_page(wanted, page.size, least);
    let block = new_block(&page.blocks, kind, id, data, at)?;
    page.blocks.push(block);
    Ok(note_if(at != wanted, Note::Elsewhere))
}

/// Puts the block at `from` elsewhere in the order of drawing.
fn set_layer<T>(blocks: &mut Vec<T>, from: usize, to: Layer) {
    let top = blocks.len() - 1;
    let to = match to {
        Layer::Front => top,
        Layer::Up => (from + 1).min(top),
        Layer::Down => from.saturating_sub(1),
        Layer::Back => 0,
    };
    let block = blocks.remove(from);
    blocks.insert(to, block);
}

/// Makes the page `size`, or as small as its blocks and the locked ones on it allow.
fn set_page<D>(page: &mut Free<D>, kinds: &Kinds<D>, size: Size) {
    let least = Size {
        w: BLOCK_MIN,
        h: BLOCK_MIN,
    };
    let mut to = Frame::at(Point::default(), size)
        .in_range()
        .size()
        .union(least);
    for b in &page.blocks {
        let needs = if b.locked {
            Size {
                w: b.at.right(),
                h: b.at.bottom(),
            }
        } else {
            kinds.get(&b.kind).map_or(b.at.size(), Kind::least_points)
        };
        to = to.union(needs);
    }
    page.size = to;
    for b in &mut page.blocks {
        let least = kinds.get(&b.kind).map_or(b.at.size(), Kind::least_points);
        b.at = free::on_page(b.at, to, least);
    }
}
