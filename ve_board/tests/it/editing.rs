//! Undo, redo and the way back.

use ve_board::{Cell, Change, Did, Event, Spot, UNDO_MAX, Where};

use crate::on_grid;

#[test]
fn undo_and_redo_name_the_step_and_give_back_the_same() {
    let mut e = on_grid(&[("a", "chart", [0, 0, 8, 6])]);
    let first = e.board().clone();
    e.change(&Change::add("value", Where::FirstFree)).unwrap();
    let second = e.board().clone();
    let deed = e.undoes().unwrap();
    assert_eq!(
        (deed.did, deed.kind.as_ref().unwrap().as_str()),
        (Did::Add, "value")
    );
    assert_eq!(
        e.undo().unwrap(),
        [Event::Removed {
            id: "value-1".into()
        }]
    );
    assert_eq!(*e.board(), first);
    assert_eq!(e.redoes().unwrap().did, Did::Add);
    e.redo().unwrap();
    assert_eq!(*e.board(), second);
    assert_eq!(e.redo(), None);
}

#[test]
fn a_change_that_changes_nothing_is_no_step() {
    let mut e = on_grid(&[("a", "chart", [0, 0, 8, 6])]);
    let stay = Change::Move {
        id: "a".into(),
        to: Spot::Cell(Cell::new(0, 0)),
    };
    assert_eq!(e.change(&stay).unwrap().events, []);
    assert_eq!((e.undoes(), e.revision()), (None, 0));
}

#[test]
fn revert_goes_back_to_where_editing_began_and_can_be_undone() {
    let mut e = on_grid(&[("a", "chart", [0, 0, 8, 6])]);
    e.change(&Change::Move {
        id: "a".into(),
        to: Spot::Cell(Cell::new(1, 0)),
    })
    .unwrap();
    e.begin();
    let began = e.board().clone();
    assert_eq!(e.revert(), None, "nothing is different yet");
    e.change(&Change::Remove { id: "a".into() }).unwrap();
    e.change(&Change::add("value", Where::FirstFree)).unwrap();
    let edited = e.board().clone();
    e.revert().unwrap();
    assert_eq!(*e.board(), began);
    e.undo().unwrap();
    assert_eq!(*e.board(), edited);
}

#[test]
fn a_new_block_never_gets_the_id_of_one_that_is_gone() {
    let mut e = on_grid(&[]);
    e.change(&Change::add("value", Where::FirstFree)).unwrap();
    e.change(&Change::Remove {
        id: "value-1".into(),
    })
    .unwrap();
    let done = e.change(&Change::add("value", Where::FirstFree)).unwrap();
    assert_eq!(done.added().unwrap().as_str(), "value-2");
}

#[test]
fn the_oldest_steps_go_first() {
    let mut e = on_grid(&[("a", "chart", [0, 0, 8, 6])]);
    for data in 1..=u32::try_from(UNDO_MAX).unwrap() + 5 {
        e.change(&Change::SetData {
            id: "a".into(),
            data,
        })
        .unwrap();
    }
    let steps = std::iter::from_fn(|| e.undo()).count();
    assert_eq!(steps, UNDO_MAX);
    assert_eq!(*e.board().block(&"a".into()).unwrap().data, 5);
}
