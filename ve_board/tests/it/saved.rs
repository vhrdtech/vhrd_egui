//! A board as serde writes it: the shape a text form maps onto.

use serde_json::json;
use ve_board::{Board, Change, Editor, Free, Size, Where};

use crate::{kinds, on_grid};

#[test]
fn a_board_and_its_changes_read_back_as_written() {
    let mut e = on_grid(&[("a", "chart", [0, 0, 8, 6])]);
    e.change(&Change::SetLocked {
        id: "a".into(),
        locked: true,
    })
    .unwrap();
    let text = serde_json::to_value(e.board()).unwrap();
    let block = json!({"id": "a", "kind": "chart", "at": {"x": 0, "y": 0, "w": 8, "h": 6}, "locked": true, "data": 0});
    assert_eq!(
        text,
        json!({"Grid": {"columns": 24, "row": 40, "blocks": [block]}})
    );
    assert_eq!(
        serde_json::from_value::<Board<u32>>(text).unwrap(),
        *e.board()
    );
    let change: Change<u32> = Change::add("value", Where::FirstFree);
    let text = serde_json::to_string(&change).unwrap();
    assert_eq!(serde_json::from_str::<Change<u32>>(&text).unwrap(), change);
}

#[test]
fn what_a_file_leaves_out_has_its_usual_value() {
    let read: Board<u32> =
        serde_json::from_value(json!({"Free": {"size": {"w": 640, "h": 480}, "blocks": []}}))
            .unwrap();
    assert_eq!(read, Board::Free(Free::new(Size::new(640, 480))));
    let (_, repairs) = Editor::open(kinds(), read);
    assert_eq!(repairs, []);
}
