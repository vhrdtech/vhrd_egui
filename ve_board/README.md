# ve_board

The rules of a board, without egui: a page of blocks that a person moves and stretches. `ve_board_ui` is the hand and
the picture on it.

- `Board` is what is kept: a `Grid` or a `Free` page. A grid has 24 columns, rows of a fixed height and places in cells.
  A free page has places in whole points and an order of drawing. A block has an id, the name of its kind, a place, a lock and the app's own data.
- `Kinds`: each kind names its least size, a few offered sizes and what a new block holds.
- `Change` is one deed. `Editor::preview` shows what it would do and `Editor::change` does exactly that.
- `Event` says what is different, after a deed, an undo or a revert.

## On a grid

- No block is ever over another, outside the grid or lost.
- A new block goes to the first free place, or over the cell that was picked, in the first offered size that fits there.
- A moved block goes where it is put if that is free. Over half or more of a block of the same size it trades places.
  Otherwise it takes a free place that still touches where it was put. Without one, the blocks in the way shrink down to
  their least size, and those that cannot shrink give way to the nearest free place.
- A stretched block makes its neighbours shrink and then give way. A locked block does neither, so it stops the stretch.
- `Change::FillGaps` moves the blocks together and stretches them over what is left.
- `Editor::rising` closes gaps upward: after each change of places every block that is not locked rises as far as it goes.
- `Editor::packed` lays the blocks out in 12 or 6 columns for a narrow tile. The kept layout does not change.

## On a free page

- Blocks may lie over one another, whole on the page. `Change::SetLayer` changes the order of drawing.
- `Free::snap_move` and `Free::snap_stretch` line a block up with edges and centres of others and of the page. Where none
  is near, a grid of points pulls. They give the guide lines to draw.

## A board from a file

`Editor::open` puts a board right and never refuses it: `Repair` says what it changed. A block of a kind the app does not
know keeps its place, its size and its data. A person can move and remove it, not stretch it.

With the feature `serde` a board, its changes and its events are serde types. The crate knows no file format. A text form
of a grid has a cell and a span per child: the fields of `Area`. One of a free page has a place and a size in points: the
fields of `Frame`.

```rust
use ve_board::{Board, Cell, Change, Editor, Grid, Kind, Kinds, Spot, Where};

let kinds = Kinds::new([Kind::new("chart", "Chart", ()).least(4, 3).size(8, 6)]);
let (mut board, repairs) = Editor::open(kinds, Board::Grid(Grid::default()));
let done = board.change(&Change::add("chart", Where::FirstFree))?;
let id = done.added().expect("a block is new").clone();
board.change(&Change::Move { id, to: Spot::Cell(Cell::new(12, 0)) })?;
board.undo();
```
