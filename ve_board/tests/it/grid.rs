//! Blocks on a grid make room.

use ve_board::{
    Area, Board, Cell, Change, Direction, Editor, End, Event, Extent, Grid, Note, Place, Pt,
    Refusal, Repair, Sides, Span, Spot, Where, shown_columns,
};

use crate::{area, grid, kinds, on_grid};

fn put(e: &mut Editor<u32>, id: &str, x: u32, y: u32) -> Vec<Note> {
    let to = Spot::Cell(Cell::new(x, y));
    e.change(&Change::Move { id: id.into(), to })
        .expect("it moves")
        .notes
}

fn stretch(e: &mut Editor<u32>, id: &str, to: [u32; 4]) -> Vec<Note> {
    let [x, y, w, h] = to;
    let to = Place::Cells(Area::new(x, y, w, h));
    e.change(&Change::Stretch { id: id.into(), to })
        .expect("it stretches")
        .notes
}

#[test]
fn a_new_block_takes_the_first_free_place_or_the_cell_that_was_picked() {
    let mut e = on_grid(&[("a", "chart", [0, 0, 8, 6]), ("b", "chart", [12, 0, 12, 6])]);
    let first = e.change(&Change::add("value", Where::FirstFree)).unwrap();
    assert_eq!(
        area(e.board(), first.added().unwrap().as_str()),
        Area::new(8, 0, 4, 2)
    );
    // Two rows are free between the two under the new one: the usual size does not fit beside row 6.
    let picked = e
        .change(&Change::add(
            "value",
            Where::Spot(Spot::Cell(Cell::new(10, 4))),
        ))
        .unwrap();
    let got = area(e.board(), picked.added().unwrap().as_str());
    assert!(got.contains(Cell::new(10, 4)), "{got:?}");
    assert_eq!(got.span(), Span::new(4, 2));
    // The chart's usual size does not fit in the last hole, 4 by 2: it goes elsewhere and says so.
    let far = e
        .change(&Change::add(
            "chart",
            Where::Spot(Spot::Cell(Cell::new(9, 3))),
        ))
        .unwrap();
    assert_eq!(far.notes, [Note::Elsewhere]);
}

#[test]
fn a_picked_cell_gets_a_smaller_offered_size_before_another_place() {
    let mut e = on_grid(&[("a", "chart", [4, 0, 20, 6]), ("b", "chart", [0, 3, 4, 3])]);
    let done = e
        .change(&Change::add(
            "chart",
            Where::Spot(Spot::Cell(Cell::new(1, 1))),
        ))
        .unwrap();
    assert_eq!(
        area(e.board(), done.added().unwrap().as_str()),
        Area::new(0, 0, 4, 3)
    );
    assert_eq!(done.notes, []);
}

#[test]
fn blocks_of_the_same_size_trade_places() {
    let mut e = on_grid(&[("a", "chart", [0, 0, 8, 6]), ("b", "chart", [8, 0, 8, 6])]);
    assert_eq!(
        put(&mut e, "a", 3, 0),
        [Note::Elsewhere],
        "less than half over it"
    );
    assert_eq!(area(e.board(), "a"), Area::new(0, 0, 8, 6));
    assert_eq!(put(&mut e, "a", 5, 1), [Note::Traded("b".into())]);
    assert_eq!(area(e.board(), "a"), Area::new(8, 0, 8, 6));
    assert_eq!(area(e.board(), "b"), Area::new(0, 0, 8, 6));
}

#[test]
fn a_moved_block_takes_a_near_free_place_then_shrinks_the_neighbour_then_moves_it() {
    let mut near = on_grid(&[("a", "value", [0, 0, 4, 2]), ("b", "chart", [10, 0, 14, 6])]);
    assert_eq!(put(&mut near, "a", 8, 0), [Note::Elsewhere]);
    assert_eq!(area(near.board(), "a"), Area::new(6, 0, 4, 2));

    let mut shrinks = on_grid(&[("a", "chart", [0, 10, 4, 3]), ("b", "chart", [0, 0, 24, 9])]);
    assert_eq!(put(&mut shrinks, "a", 0, 3), [Note::Shrunk("b".into())]);
    assert_eq!(area(shrinks.board(), "a"), Area::new(0, 3, 4, 3));
    assert_eq!(area(shrinks.board(), "b"), Area::new(4, 0, 20, 9));

    let mut gives = on_grid(&[
        ("a", "chart", [0, 10, 4, 3]),
        ("b", "chart", [0, 0, 5, 3]),
        ("c", "chart", [5, 0, 19, 6]),
        ("d", "chart", [0, 3, 5, 3]),
    ]);
    assert_eq!(put(&mut gives, "a", 0, 0), [Note::GaveWay("b".into())]);
    assert_eq!(area(gives.board(), "a"), Area::new(0, 0, 4, 3));
    assert_eq!(area(gives.board(), "b"), Area::new(0, 6, 5, 3));
}

#[test]
fn a_stretched_block_shrinks_its_neighbour_to_its_least_size_and_then_moves_it() {
    let mut e = on_grid(&[("a", "chart", [0, 0, 8, 6]), ("b", "chart", [8, 0, 8, 6])]);
    assert_eq!(
        stretch(&mut e, "a", [0, 0, 12, 6]),
        [Note::Shrunk("b".into())]
    );
    assert_eq!(area(e.board(), "b"), Area::new(12, 0, 4, 6));
    assert_eq!(
        stretch(&mut e, "a", [0, 0, 13, 6]),
        [Note::GaveWay("b".into())]
    );
    assert_eq!(area(e.board(), "a"), Area::new(0, 0, 13, 6));
    assert_eq!(
        area(e.board(), "b"),
        Area::new(13, 0, 4, 6),
        "it moves as it is"
    );
}

#[test]
fn a_block_stops_at_its_least_size_and_at_the_edge() {
    let mut e = on_grid(&[("a", "chart", [10, 2, 8, 6])]);
    let least = Note::Least(Extent::Cells(Span::new(4, 3)));
    let from_left = Area::new(10, 2, 8, 6).pulled(
        Sides {
            x: Some(End::Low),
            y: None,
        },
        7,
        0,
    );
    assert_eq!(
        stretch(
            &mut e,
            "a",
            [from_left.x, from_left.y, from_left.w, from_left.h]
        ),
        [least]
    );
    assert_eq!(
        area(e.board(), "a"),
        Area::new(14, 2, 4, 6),
        "the right side stays"
    );
    assert_eq!(stretch(&mut e, "a", [14, 2, 15, 6]), [Note::AtEdge]);
    assert_eq!(area(e.board(), "a").right(), 24);
}

#[test]
fn a_locked_block_holds_its_place() {
    let mut e = on_grid(&[("a", "chart", [0, 0, 8, 6]), ("b", "chart", [10, 0, 8, 6])]);
    e.change(&Change::SetLocked {
        id: "b".into(),
        locked: true,
    })
    .unwrap();
    assert_eq!(
        stretch(&mut e, "a", [0, 0, 14, 6]),
        [Note::HeldBy("b".into())]
    );
    assert_eq!(area(e.board(), "a"), Area::new(0, 0, 10, 6));
    assert!(put(&mut e, "a", 10, 0).contains(&Note::HeldBy("b".into())));
    assert_eq!(area(e.board(), "b"), Area::new(10, 0, 8, 6));
    let locked = Err(Refusal::Locked("b".into()));
    assert_eq!(e.change(&Change::Remove { id: "b".into() }), locked);
    assert_eq!(
        e.change(&Change::Move {
            id: "b".into(),
            to: Spot::Cell(Cell::new(0, 9))
        }),
        locked
    );
}

#[test]
fn filling_the_gaps_leaves_none() {
    let mut e = on_grid(&[
        ("a", "chart", [2, 1, 6, 4]),
        ("b", "chart", [12, 3, 6, 5]),
        ("c", "value", [20, 9, 3, 2]),
        ("d", "table", [1, 12, 10, 5]),
    ]);
    e.change(&Change::FillGaps).unwrap();
    let Board::Grid(g) = e.board() else {
        panic!("a grid stays one")
    };
    let cells: u64 = g.blocks.iter().map(|b| b.at.span().cells()).sum();
    assert_eq!(cells, u64::from(g.columns * g.bottom()), "{:?}", g.blocks);
    assert_eq!(
        e.change(&Change::FillGaps).unwrap().events,
        [],
        "a second time finds nothing to do"
    );
}

#[test]
fn a_narrow_tile_gets_a_packed_layout_and_the_kept_one_stays() {
    let e = on_grid(&[
        ("a", "chart", [0, 0, 8, 6]),
        ("b", "chart", [8, 0, 16, 6]),
        ("c", "value", [0, 6, 4, 2]),
        ("d", "value", [4, 6, 4, 2]),
    ]);
    let before = e.board().clone();
    let packed = e.packed(12).unwrap();
    assert_eq!(
        packed,
        [
            Area::new(0, 0, 12, 6),
            Area::new(0, 6, 12, 6),
            Area::new(0, 12, 6, 2),
            Area::new(6, 12, 6, 2)
        ]
    );
    assert!(e.packed(6).unwrap().iter().all(|a| a.right() <= 6));
    assert_eq!(*e.board(), before);
    assert_eq!(
        [800.0, 500.0, 200.0, 1.0].map(|w| shown_columns(24, w, 30.0)),
        [24, 12, 6, 6]
    );
}

#[test]
fn arrows_step_over_a_neighbour_and_say_when_there_is_nothing_further() {
    let mut e = on_grid(&[("a", "value", [0, 0, 4, 2]), ("b", "chart", [4, 0, 20, 6])]);
    let step = |e: &Editor<u32>, way| e.board().step(e.kinds(), &"a".into(), way, Pt(8));
    assert_eq!(step(&e, Direction::Left), Err(Refusal::NoFurther));
    assert_eq!(step(&e, Direction::Up), Err(Refusal::NoFurther));
    e.change(&step(&e, Direction::Right).unwrap()).unwrap();
    assert!(area(e.board(), "a").x > 0, "{:?}", e.board());
    e.undo();
    e.change(&step(&e, Direction::Down).unwrap()).unwrap();
    assert_eq!(area(e.board(), "a"), Area::new(0, 1, 4, 2));
    let smaller = e
        .board()
        .step_size(&"a".into(), Direction::Left, Pt(8))
        .unwrap();
    e.change(&smaller).unwrap();
    assert_eq!(area(e.board(), "a"), Area::new(0, 1, 3, 2));
}

#[test]
fn a_board_from_a_file_is_put_right_and_never_refused() {
    let mut broken = grid(&[
        ("a", "chart", [0, 0, 8, 6]),
        ("a", "chart", [8, 0, 8, 6]),
        ("over", "chart", [4, 2, 8, 6]),
        ("small", "table", [20, 20, 1, 0]),
        ("far", "value", [u32::MAX, u32::MAX, u32::MAX, u32::MAX]),
        ("later", "gauge from tomorrow", [0, 8, 3, 1]),
    ]);
    broken.columns = 24;
    let (e, repairs) = Editor::open(kinds(), Board::Grid(broken));
    assert_eq!(e.board().len(), 6);
    assert_eq!(
        area(e.board(), "a"),
        Area::new(0, 0, 8, 6),
        "a block that breaks no rule stays"
    );
    assert_eq!(
        area(e.board(), "later"),
        Area::new(0, 8, 3, 1),
        "so does one of an unknown kind"
    );
    assert_eq!(area(e.board(), "small").span(), Span::new(6, 4));
    assert!(
        repairs.contains(&Repair::Renamed {
            was: "a".into(),
            id: "chart-1".into()
        }),
        "{repairs:?}"
    );
    let placed = |id: &str| {
        repairs
            .iter()
            .any(|r| matches!(r, Repair::Placed { id: i, .. } if i.as_str() == id))
    };
    assert_eq!(
        ["over", "small", "far", "a", "later"].map(placed),
        [true, true, true, false, false]
    );
    let (_, again) = Editor::open(kinds(), e.board().clone());
    assert_eq!(again, [], "a board that was put right stays as it is");
}

#[test]
fn a_block_of_an_unknown_kind_moves_and_goes_but_keeps_its_size() {
    let mut e = on_grid(&[("x", "gauge", [0, 0, 5, 5]), ("a", "chart", [5, 0, 8, 6])]);
    let to = Place::Cells(Area::new(0, 0, 6, 5));
    let refused = e.change(&Change::Stretch { id: "x".into(), to });
    assert_eq!(refused, Err(Refusal::UnknownKind("gauge".into())));
    stretch(&mut e, "a", [4, 0, 9, 6]);
    assert_eq!(
        area(e.board(), "x").span(),
        Span::new(5, 5),
        "a neighbour does not shrink it"
    );
    e.change(&Change::FillGaps).unwrap();
    assert_eq!(area(e.board(), "x").span(), Span::new(5, 5));
    let gone = e.change(&Change::Remove { id: "x".into() }).unwrap();
    assert_eq!(gone.events, [Event::Removed { id: "x".into() }]);
}

#[test]
fn a_grid_with_impossible_numbers_is_put_right() {
    let odd = Grid {
        columns: 0,
        row: Pt(-4),
        ..grid(&[("a", "chart", [3, 3, 8, 6])])
    };
    let (e, repairs) = Editor::open(kinds(), Board::Grid(odd));
    assert_eq!(area(e.board(), "a"), Area::new(0, 3, 1, 6));
    assert_eq!(repairs.len(), 3, "{repairs:?}");
}

/// As [`on_grid`], with gaps that close upward.
fn on_rising(blocks: &[(&str, &str, [u32; 4])]) -> Editor<u32> {
    on_grid(blocks).rising()
}

#[test]
fn gaps_close_upward_after_a_move_and_not_before() {
    let mut e = on_rising(&[
        ("a", "chart", [0, 0, 8, 6]),
        ("b", "value", [0, 8, 4, 2]),
        ("c", "value", [12, 3, 4, 2]),
    ]);
    assert_eq!(area(e.board(), "b").y, 8, "opening changes nothing");
    put(&mut e, "c", 16, 3);
    assert_eq!(area(e.board(), "c"), Area::new(16, 0, 4, 2));
    assert_eq!(area(e.board(), "b"), Area::new(0, 6, 4, 2));
    e.undo().expect("one step");
    assert_eq!(area(e.board(), "b").y, 8, "one undo takes all of it back");
    assert_eq!(area(e.board(), "c"), Area::new(12, 3, 4, 2));
}

#[test]
fn a_board_taken_from_its_file_again_has_no_steps_and_goes_on_rising() {
    let mut e = on_rising(&[("a", "chart", [0, 0, 8, 6])]);
    put(&mut e, "a", 4, 0);
    let before = e.revision();
    let file = grid(&[("a", "chart", [0, 0, 8, 6]), ("b", "value", [12, 3, 4, 2])]);
    assert_eq!(e.reopen(kinds(), Board::Grid(file)), []);
    assert_ne!(
        e.revision(),
        before,
        "what was kept of the board before is stale"
    );
    assert_eq!(area(e.board(), "a"), Area::new(0, 0, 8, 6));
    assert_eq!(e.undo(), None);
    put(&mut e, "b", 16, 3);
    assert_eq!(area(e.board(), "b"), Area::new(16, 0, 4, 2));
}

#[test]
fn a_block_put_back_where_it_was_closes_no_gap() {
    let mut e = on_rising(&[("a", "chart", [0, 2, 8, 6]), ("b", "value", [12, 3, 4, 2])]);
    let before = e.board().clone();
    put(&mut e, "a", 0, 2);
    assert_eq!(*e.board(), before);
    assert_eq!(e.undoes(), None);
}

#[test]
fn a_locked_block_does_not_rise_and_holds_those_under_it() {
    let (e, _) = Editor::open(kinds(), {
        let mut grid = grid(&[
            ("lock", "value", [0, 3, 4, 2]),
            ("under", "value", [0, 9, 4, 2]),
            ("a", "value", [12, 0, 4, 2]),
        ]);
        grid.blocks[0].locked = true;
        Board::Grid(grid)
    });
    let mut e = e.rising();
    put(&mut e, "a", 16, 0);
    assert_eq!(area(e.board(), "lock"), Area::new(0, 3, 4, 2));
    assert_eq!(area(e.board(), "under"), Area::new(0, 5, 4, 2));
}

#[test]
fn a_step_down_goes_past_the_block_below_where_gaps_close() {
    let mut e = on_rising(&[("a", "value", [0, 0, 4, 2]), ("b", "chart", [0, 2, 8, 6])]);
    let step = e
        .step(&"a".into(), Direction::Down, Pt(1))
        .expect("there is a place below");
    e.change(&step).expect("it moves");
    assert_eq!(area(e.board(), "b"), Area::new(0, 0, 8, 6));
    assert_eq!(area(e.board(), "a"), Area::new(0, 6, 4, 2));
    assert_eq!(
        e.step(&"a".into(), Direction::Down, Pt(1)),
        Err(Refusal::NoFurther)
    );
}
