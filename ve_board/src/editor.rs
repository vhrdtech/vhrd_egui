//! A board being changed: undo, redo and the way back.

use std::collections::{BTreeSet, VecDeque};

use crate::repair::free_id;
use crate::{
    Area, Block, BlockId, Board, Change, Direction, Event, KindId, Kinds, Note, Outcome, Pt,
    Refusal, Repair, UNDO_MAX, grid::Layout,
};

/// A sort of deed, for the name of an undo step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Did {
    /// A new block.
    Add,
    /// A block taken off.
    Remove,
    /// A block moved.
    Move,
    /// A block stretched.
    Stretch,
    /// What a block holds.
    SetData,
    /// A block locked.
    Lock,
    /// A block unlocked.
    Unlock,
    /// The order of drawing.
    SetLayer,
    /// The gaps filled.
    FillGaps,
    /// The size of the page.
    SetPage,
    /// Everything back to where editing began.
    Revert,
}

/// What an undo step takes back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deed {
    /// What was done.
    pub did: Did,
    /// The block it was done to, if it was one.
    pub block: Option<BlockId>,
    /// The kind of that block.
    pub kind: Option<KindId>,
}

/// A change that was done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    /// What is different now; empty when nothing is.
    pub events: Vec<Event>,
    /// What the change did beside the plain thing.
    pub notes: Vec<Note>,
}

impl Done {
    /// The block that is new.
    pub fn added(&self) -> Option<&BlockId> {
        self.events.iter().find_map(|e| match e {
            Event::Added { id, .. } => Some(id),
            _ => None,
        })
    }
}

#[derive(Clone, Debug)]
struct Step<D> {
    deed: Deed,
    /// The board on the other side of the step.
    board: Board<D>,
}

/// A board that always keeps the rules, with its undo steps.
#[derive(Clone, Debug)]
pub struct Editor<D> {
    kinds: Kinds<D>,
    board: Board<D>,
    undo: VecDeque<Step<D>>,
    redo: Vec<Step<D>>,
    began: Option<Board<D>>,
    /// Every id there was: a new block never gets the id of one that is gone.
    used: BTreeSet<BlockId>,
    revision: u64,
    /// Blocks rise into the gaps over them after each change of places.
    is_rising: bool,
}

impl<D: Clone + PartialEq> Editor<D> {
    /// Takes a board from a file or a new one, puts it right and says what it had to change.
    pub fn open(kinds: Kinds<D>, mut board: Board<D>) -> (Self, Vec<Repair>) {
        let repairs = board.put_right(&kinds);
        let used = board.blocks().map(|b| b.id.clone()).collect();
        let editor = Self {
            kinds,
            board,
            undo: VecDeque::new(),
            redo: Vec::new(),
            began: None,
            used,
            revision: 0,
            is_rising: false,
        };
        (editor, repairs)
    }

    /// Gaps of a grid close upward: after a block is added, removed, moved or stretched, every block that is not locked
    /// rises as far as it goes. The board as it was opened stays until then. Off by default.
    #[must_use]
    pub fn rising(mut self) -> Self {
        self.is_rising = true;
        self
    }

    /// Takes the board from its file again, where somebody else changed it, and says what it had to put right. The steps of
    /// undo belong to the board before and go; the blocks go on rising where they did.
    pub fn reopen(&mut self, kinds: Kinds<D>, board: Board<D>) -> Vec<Repair> {
        let (fresh, repairs) = Self::open(kinds, board);
        let began = self.began.is_some().then(|| fresh.board.clone());
        *self = Self {
            began,
            revision: self.revision + 1,
            is_rising: self.is_rising,
            ..fresh
        };
        repairs
    }

    /// The board as it is.
    pub fn board(&self) -> &Board<D> {
        &self.board
    }

    /// The kinds the app knows.
    pub fn kinds(&self) -> &Kinds<D> {
        &self.kinds
    }

    /// A number that is another one after every change of the board.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The board as `change` would leave it: exactly what [`change`](Self::change) then does.
    ///
    /// # Errors
    ///
    /// When the change cannot be done.
    pub fn preview(&self, change: &Change<D>) -> Result<Outcome<D>, Refusal> {
        self.outcome(&self.named(change))
    }

    /// Does `change` as one step of undo. A change that changes nothing is no step.
    ///
    /// # Errors
    ///
    /// When the change cannot be done; the board stays as it is.
    pub fn change(&mut self, change: &Change<D>) -> Result<Done, Refusal> {
        let change = self.named(change);
        let Outcome { board, notes } = self.outcome(&change)?;
        let deed = self.deed(&change);
        Ok(Done {
            events: self.put(board, deed),
            notes,
        })
    }

    /// The board after `change`, with its gaps closed where they close.
    fn outcome(&self, change: &Change<D>) -> Result<Outcome<D>, Refusal> {
        let mut outcome = self.board.changed(&self.kinds, change)?;
        let is_about_places = matches!(
            change,
            Change::Add { .. }
                | Change::Remove { .. }
                | Change::Move { .. }
                | Change::Stretch { .. }
        );
        // A block put back where it was leaves the others alone too.
        if self.is_rising
            && is_about_places
            && outcome.board != self.board
            && let Board::Grid(grid) = &mut outcome.board
        {
            let mut layout = Layout::of(grid, &self.kinds);
            layout.rise();
            layout.give_to(grid);
        }
        Ok(outcome)
    }

    /// The change that moves block `id` one step, as [`Board::step`] has it. Where gaps close, a step down goes past the
    /// block below.
    ///
    /// # Errors
    ///
    /// When the block is not there or locked, or nothing is further that way.
    pub fn step(&self, id: &BlockId, way: Direction, by: Pt) -> Result<Change<D>, Refusal> {
        self.board
            .step_with(&self.kinds, (id, way, by), self.is_rising)
    }

    /// `change`, a new block in it with an id that no block ever had.
    fn named(&self, change: &Change<D>) -> Change<D> {
        let mut change = change.clone();
        if let Change::Add {
            id: id @ None,
            kind,
            ..
        } = &mut change
        {
            *id = Some(free_id(kind.as_str(), |id| self.used.contains(id)));
        }
        change
    }

    fn deed(&self, change: &Change<D>) -> Deed {
        let (did, block) = match change {
            Change::Add { id, .. } => (Did::Add, id.as_ref()),
            Change::Remove { id } => (Did::Remove, Some(id)),
            Change::Move { id, .. } => (Did::Move, Some(id)),
            Change::Stretch { id, .. } => (Did::Stretch, Some(id)),
            Change::SetData { id, .. } => (Did::SetData, Some(id)),
            Change::SetLocked { id, locked: true } => (Did::Lock, Some(id)),
            Change::SetLocked { id, locked: false } => (Did::Unlock, Some(id)),
            Change::SetLayer { id, .. } => (Did::SetLayer, Some(id)),
            Change::FillGaps => (Did::FillGaps, None),
            Change::SetPage { .. } => (Did::SetPage, None),
        };
        let kind = match change {
            Change::Add { kind, .. } => Some(kind.clone()),
            _ => block
                .and_then(|id| self.board.block(id))
                .map(|b| b.kind.clone()),
        };
        Deed {
            did,
            block: block.cloned(),
            kind,
        }
    }

    /// Makes `board` the board, as one step.
    fn put(&mut self, board: Board<D>, deed: Deed) -> Vec<Event> {
        let events = self.board.events_to(&board);
        if events.is_empty() {
            return events;
        }
        let before = self.replace(board);
        self.redo.clear();
        self.undo.push_back(Step {
            deed,
            board: before,
        });
        if self.undo.len() > UNDO_MAX {
            self.undo.pop_front();
        }
        events
    }

    fn replace(&mut self, board: Board<D>) -> Board<D> {
        self.used.extend(board.blocks().map(|b| b.id.clone()));
        self.revision += 1;
        std::mem::replace(&mut self.board, board)
    }

    /// What [`undo`](Self::undo) would take back.
    pub fn undoes(&self) -> Option<&Deed> {
        self.undo.back().map(|s| &s.deed)
    }

    /// What [`redo`](Self::redo) would do again.
    pub fn redoes(&self) -> Option<&Deed> {
        self.redo.last().map(|s| &s.deed)
    }

    /// Takes the last step back. `None` when there is none.
    pub fn undo(&mut self) -> Option<Vec<Event>> {
        let Step { deed, board } = self.undo.pop_back()?;
        let events = self.board.events_to(&board);
        let after = self.replace(board);
        self.redo.push(Step { deed, board: after });
        Some(events)
    }

    /// Does the step again that was taken back last. `None` when there is none.
    pub fn redo(&mut self) -> Option<Vec<Event>> {
        let Step { deed, board } = self.redo.pop()?;
        let events = self.board.events_to(&board);
        let before = self.replace(board);
        self.undo.push_back(Step {
            deed,
            board: before,
        });
        Some(events)
    }

    /// Remembers the board as it is, for [`revert`](Self::revert).
    pub fn begin(&mut self) {
        self.began = Some(self.board.clone());
    }

    /// Whether the board is another one than when editing [began](Self::begin).
    pub fn differs(&self) -> bool {
        self.began.as_ref().is_some_and(|b| *b != self.board)
    }

    /// Puts the board back to how it was when editing [began](Self::begin), as one step that undo takes back. `None` when
    /// nothing is different.
    pub fn revert(&mut self) -> Option<Vec<Event>> {
        if !self.differs() {
            return None;
        }
        let began = self.began.clone()?;
        Some(self.put(
            began,
            Deed {
                did: Did::Revert,
                block: None,
                kind: None,
            },
        ))
    }

    /// The blocks of a grid packed into fewer columns, in the order of [`Board::blocks`]. For showing only: the board
    /// stays as it is. `None` on a free page.
    pub fn packed(&self, columns: u32) -> Option<Vec<Area>> {
        match &self.board {
            Board::Grid(g) if columns >= g.columns => {
                Some(g.blocks.iter().map(|b: &Block<Area, D>| b.at).collect())
            }
            Board::Grid(g) => Some(Layout::of(g, &self.kinds).packed(columns.max(1))),
            Board::Free(_) => None,
        }
    }
}
