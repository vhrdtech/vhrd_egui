# ve_board_ui

The hand and the picture of a [`ve_board`](../ve_board/README.md) board in egui: a page of widgets that a person moves
and stretches. The app draws what is in each block.

```rust,ignore
// Kept with the app's state, one pair for each board on the screen.
let (mut board, repairs) = Editor::open(kinds, saved);
let mut view = BoardView::new("bench");

// Every frame.
let mut events = view.bar(ui, &mut board);
let r = view.show(ui, &mut board, |ui, block| draw(ui, block.id, block.kind, block.data));
events.extend(r.events);
if let Some(id) = r.settings {
    // The gear: ask the person, then `view.change(ui, &mut board, &Change::SetData { id, data })`.
}
if !events.is_empty() {
    save(board.board());
}
```

- **Use and edit** are two modes. In use a widget gets every click and nothing moves. While editing a widget gets none.
- **What is seen in a drag is what letting go does**: `Editor::preview` and `Editor::change` are the same code.
- **An expensive widget** gets its new size once, when the drag has ended and its block has come to rest. Until then the
  block cuts or uncovers it.
- **Only blocks in sight are drawn**, and a board at rest or out of sight asks for no frame.
- **What cannot be done says why**, at the foot of the board and in the tooltips.
- A tile too narrow for the columns shows the blocks packed. They can be used, added and removed there, not moved.

| By mouse | By keyboard | |
|---|---|---|
| click a block | Tab, Shift+Tab | pick it |
| drag it anywhere | arrows | move it |
| pull a side or a corner | Shift+arrows | stretch it |
| the gear | Enter | its settings |
| the cross | Delete, Backspace | remove it |
| the dots, or a right click | Shift+F10 | its sizes, lock and order of drawing |
| click an empty cell | Add in the bar | a new block |
| | Esc | give up the drag, or leave the block |
| | Ctrl+Z, Ctrl+Shift+Z, Ctrl+Y | undo, redo |

For a board whose blocks come from elsewhere, such as a file that a person writes:

- `BoardView::places_only`: blocks are moved and stretched, never added, removed, locked or set.
- `BoardView::listed_order`: in use, Tab follows the order of the blocks in the file, not that of reading.
- `BoardView::undo_of_app`: the undo keys stay with the app; `BoardResponse::events` holds each finished change once.
- `BoardView::inline`: the board is as tall as its blocks and scrolls with the page it stands in.

On a free page an arrow goes one step of the page's grid of points, with Ctrl one point. Holding Alt in a drag switches
snapping off.

Try it: `cargo run -p ve_demo -- --page board`.
