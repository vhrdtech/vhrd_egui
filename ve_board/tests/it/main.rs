//! The rules of a board, by example and under random series of changes.

mod editing;
mod free;
mod grid;
mod random;
mod saved;

use ve_board::{Area, Block, Board, Editor, Grid, Kind, Kinds, Place, Size};

/// What the tests put on a board.
pub fn kinds() -> Kinds<u32> {
    Kinds::new([
        Kind::new("chart", "Chart", 1)
            .least(4, 3)
            .size(8, 6)
            .size(12, 8)
            .size(4, 3),
        Kind::new("value", "Value", 2)
            .least(2, 2)
            .size(4, 2)
            .size(2, 2),
        Kind::new("table", "Table", 3)
            .least(6, 4)
            .size(12, 6)
            .points(Size::new(200, 120), Size::new(400, 240)),
    ])
}

/// A grid with these blocks: id, kind and area.
pub fn grid(blocks: &[(&str, &str, [u32; 4])]) -> Grid<u32> {
    let blocks = blocks
        .iter()
        .map(|&(id, kind, [x, y, w, h])| Block::new(id, kind, Area::new(x, y, w, h), 0))
        .collect();
    Grid {
        blocks,
        ..Grid::default()
    }
}

/// An editor on a grid that keeps the rules already.
pub fn on_grid(blocks: &[(&str, &str, [u32; 4])]) -> Editor<u32> {
    let (editor, repairs) = Editor::open(kinds(), Board::Grid(grid(blocks)));
    assert_eq!(repairs, [], "the test's own board keeps the rules");
    editor
}

/// Where block `id` is.
pub fn area<D>(board: &Board<D>, id: &str) -> Area {
    match board
        .block(&id.into())
        .unwrap_or_else(|| panic!("{id} is on the board"))
        .at
    {
        Place::Cells(area) => area,
        Place::Points(at) => panic!("{id} is at {at:?} on a free page"),
    }
}
