//! What is kept of a board.

use std::fmt;

use crate::{Area, BlockId, COLUMNS, Extent, Frame, KindId, Place, Pt, ROW, STEP, Size};

/// A block at `P`, holding the app's data `D`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Block<P, D> {
    /// Its id, unique on the board.
    pub id: BlockId,
    /// The name of its kind; the app may not know it.
    pub kind: KindId,
    /// Its place and size.
    pub at: P,
    /// It stays where it is until it is unlocked.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "std::ops::Not::not")
    )]
    pub locked: bool,
    /// What the app keeps in it.
    pub data: D,
}

impl<P, D> Block<P, D> {
    /// A block that is not locked.
    pub fn new(id: impl Into<BlockId>, kind: impl Into<KindId>, at: P, data: D) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            at,
            locked: false,
            data,
        }
    }
}

/// Blocks on a grid of cells: no two share a cell.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Grid<D> {
    /// The columns, [`COLUMNS`] unless named.
    #[cfg_attr(feature = "serde", serde(default = "columns"))]
    pub columns: u32,
    /// The height of a row with the gap under it, [`ROW`] unless named.
    #[cfg_attr(feature = "serde", serde(default = "row"))]
    pub row: Pt,
    /// The blocks, in the order of the file.
    pub blocks: Vec<Block<Area, D>>,
}

#[cfg(feature = "serde")]
fn columns() -> u32 {
    COLUMNS
}

#[cfg(feature = "serde")]
fn row() -> Pt {
    ROW
}

#[cfg(feature = "serde")]
fn step() -> Pt {
    STEP
}

impl<D> Default for Grid<D> {
    fn default() -> Self {
        Self {
            columns: COLUMNS,
            row: ROW,
            blocks: Vec::new(),
        }
    }
}

impl<D> Grid<D> {
    /// The first row under every block.
    pub fn bottom(&self) -> u32 {
        self.blocks.iter().map(|b| b.at.bottom()).max().unwrap_or(0)
    }
}

/// Blocks freely on a page, in points. They may lie over one another: the last one is on top.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Free<D> {
    /// The size of the page. Every block lies on it whole.
    pub size: Size,
    /// The distance of the points a moved block snaps to, [`STEP`] unless named; 0 for none.
    #[cfg_attr(feature = "serde", serde(default = "step"))]
    pub step: Pt,
    /// The blocks in the order they are drawn.
    pub blocks: Vec<Block<Frame, D>>,
}

impl<D> Free<D> {
    /// An empty page of `size`.
    pub fn new(size: Size) -> Self {
        Self {
            size,
            step: STEP,
            blocks: Vec::new(),
        }
    }
}

/// A board: what a file keeps of it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Board<D> {
    /// Blocks on a grid.
    Grid(Grid<D>),
    /// Blocks freely in points.
    Free(Free<D>),
}

/// A block of either sort of board.
#[derive(Debug)]
pub struct BlockRef<'a, D> {
    /// Its id.
    pub id: &'a BlockId,
    /// The name of its kind.
    pub kind: &'a KindId,
    /// Its place and size.
    pub at: Place,
    /// It stays where it is.
    pub locked: bool,
    /// What the app keeps in it.
    pub data: &'a D,
}

impl<'a, P: Copy + Into<Place>, D> From<&'a Block<P, D>> for BlockRef<'a, D> {
    fn from(b: &'a Block<P, D>) -> Self {
        Self {
            id: &b.id,
            kind: &b.kind,
            at: b.at.into(),
            locked: b.locked,
            data: &b.data,
        }
    }
}

impl<D> Board<D> {
    /// How many blocks it has.
    pub fn len(&self) -> usize {
        match self {
            Self::Grid(g) => g.blocks.len(),
            Self::Free(f) => f.blocks.len(),
        }
    }

    /// Whether it has no block.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The block at `index`, in the order of the file.
    pub fn get(&self, index: usize) -> Option<BlockRef<'_, D>> {
        match self {
            Self::Grid(g) => g.blocks.get(index).map(BlockRef::from),
            Self::Free(f) => f.blocks.get(index).map(BlockRef::from),
        }
    }

    /// Every block, in the order of the file.
    pub fn blocks(&self) -> impl Iterator<Item = BlockRef<'_, D>> {
        (0..self.len()).filter_map(|i| self.get(i))
    }

    /// The block called `id`.
    pub fn block(&self, id: &BlockId) -> Option<BlockRef<'_, D>> {
        self.get(self.index(id)?)
    }

    pub(crate) fn index(&self, id: &BlockId) -> Option<usize> {
        self.blocks().position(|b| b.id == id)
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cells(a) => write!(
                f,
                "{} at column {}, row {}",
                Extent::Cells(a.span()),
                a.x + 1,
                a.y + 1
            ),
            Self::Points(p) => write!(f, "{} at {}, {}", Extent::Points(p.size()), p.x.0, p.y.0),
        }
    }
}
