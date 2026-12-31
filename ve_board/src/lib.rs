//! The rules of a board: a page of blocks that a person moves and stretches, on a grid of cells or freely in points.
//!
//! Nothing here knows a painter, a file format or what is in a block. A block has an id, the name of its [`Kind`], a
//! place, a lock and the app's own data `D`. Places are whole numbers: cells on a [`Grid`], points on a [`Free`] page.
//!
//! - [`Board`] is what is kept: a [`Grid`] or a [`Free`] page of [`Block`]s.
//! - [`Kinds`] says how small each kind may get and which sizes it offers.
//! - [`Change`] is one deed, by hand or by a command. [`Board::changed`] answers what the board is after it, so a preview
//!   and the deed itself come from the same call.
//! - [`Editor`] holds a board with undo, redo and the way back to where editing began. It puts a board right when it
//!   takes it, so on a grid no block is ever over another or outside.
//! - [`Event`] says what is different after a deed, an undo or a revert.
//!
//! ```
//! use ve_board::{Board, Cell, Change, Editor, Grid, Kind, Kinds, Spot, Where};
//!
//! let kinds = Kinds::new([Kind::new("chart", "Chart", ()).least(4, 3).size(8, 6)]);
//! let (mut board, repairs) = Editor::open(kinds, Board::Grid(Grid::default()));
//! assert!(repairs.is_empty());
//! let done = board.change(&Change::add("chart", Where::FirstFree))?;
//! let id = done.added().expect("a block is new").clone();
//! board.change(&Change::Move { id, to: Spot::Cell(Cell::new(12, 0)) })?;
//! assert!(board.undo().is_some());
//! # Ok::<(), ve_board::Refusal>(())
//! ```

mod board;
mod change;
mod editor;
mod free;
mod geometry;
mod grid;
mod ids;
mod kind;
mod place;
mod repair;
mod room;

pub use board::{Block, BlockRef, Board, Free, Grid};
pub use change::{Change, Direction, Event, Layer, Note, Outcome, Refusal, Where};
pub use editor::{Deed, Did, Done, Editor};
pub use free::{Axis, Guide, Snapped};
pub use geometry::{Geometry, Rect, shown_columns};
pub use ids::{BlockId, KindId};
pub use kind::{Kind, Kinds};
pub use place::{Area, Cell, End, Extent, Frame, Place, Point, Pt, Sides, Size, Span, Spot};
pub use repair::Repair;

/// The columns of a grid that names no other count.
pub const COLUMNS: u32 = 24;
/// The most columns a grid has.
pub const COLUMNS_MAX: u32 = 64;
/// The height of a row that names no other, with the gap under it.
pub const ROW: Pt = Pt(40);
/// The least height of a row.
pub const ROW_MIN: Pt = Pt(8);
/// The greatest height of a row.
pub const ROW_MAX: Pt = Pt(1_000);
/// The last row a block is put into by a change or a file. A block that gives way may stand lower.
pub const ROWS_MAX: u32 = 1_000;
/// The most rows one block takes.
pub const SPAN_ROWS_MAX: u32 = 200;
/// The most blocks a person or a command puts on a board. A file with more keeps them all.
pub const BLOCKS_MAX: usize = 500;
/// The steps of undo that are kept.
pub const UNDO_MAX: usize = 100;
/// The greatest place or size in points.
pub const POINTS_MAX: Pt = Pt(100_000);
/// The least size in points of a block whose kind names none.
pub const BLOCK_MIN: Pt = Pt(16);
/// The distance of the points a free page snaps to, when it names no other.
pub const STEP: Pt = Pt(8);
