//! Blocks freely on a page.

use ve_board::{
    Axis, Block, Board, Change, Direction, Editor, End, Event, Extent, Frame, Free, Guide, Layer,
    Note, Place, Point, Pt, Refusal, Sides, Size, Spot, Where,
};

use crate::kinds;

fn page() -> Free<u32> {
    let mut page = Free::new(Size::new(1000, 600));
    page.blocks = vec![
        Block::new("a", "table", Frame::new(96, 96, 200, 120), 0),
        Block::new("b", "table", Frame::new(400, 200, 300, 200), 0),
    ];
    page
}

fn open(page: Free<u32>) -> Editor<u32> {
    let (e, repairs) = Editor::open(kinds(), Board::Free(page));
    assert_eq!(repairs, []);
    e
}

fn at(e: &Editor<u32>, id: &str) -> Frame {
    match e.board().block(&id.into()).unwrap().at {
        Place::Points(frame) => frame,
        Place::Cells(area) => panic!("{area:?} on a free page"),
    }
}

#[test]
fn a_moved_block_stays_on_the_page() {
    let mut e = open(page());
    let done = e
        .change(&Change::Move {
            id: "a".into(),
            to: Spot::Point(Point::new(950, -20)),
        })
        .unwrap();
    assert_eq!(done.notes, [Note::AtEdge]);
    assert_eq!(at(&e, "a"), Frame::new(800, 0, 200, 120));
}

#[test]
fn a_stretched_block_keeps_its_still_side() {
    let mut e = open(page());
    let left = Sides {
        x: Some(End::Low),
        y: None,
    };
    let to = Place::Points(Frame::new(400, 200, 300, 200).pulled(left, Pt(150), Pt(0)));
    let done = e.change(&Change::Stretch { id: "b".into(), to }).unwrap();
    assert_eq!(
        done.notes,
        [Note::Least(Extent::Points(Size::new(200, 120)))]
    );
    assert_eq!(at(&e, "b"), Frame::new(500, 200, 200, 200));
}

#[test]
fn the_order_of_drawing_changes_and_is_said() {
    let mut e = open(page());
    let done = e
        .change(&Change::SetLayer {
            id: "a".into(),
            to: Layer::Front,
        })
        .unwrap();
    assert_eq!(
        done.events,
        [Event::Reordered {
            order: vec!["b".into(), "a".into()]
        }]
    );
    assert_eq!(
        e.change(&Change::SetLayer {
            id: "a".into(),
            to: Layer::Up
        })
        .unwrap()
        .events,
        []
    );
}

#[test]
fn edges_and_centres_snap_and_show_a_guide() {
    let page = page();
    let near_edge = page.snap_move(Some(&"a".into()), Frame::new(403, 451, 200, 120), Pt(6));
    assert_eq!(
        near_edge.frame,
        Frame::new(400, 448, 200, 120),
        "the edge of b, and the step of 8"
    );
    assert!(near_edge.guides.contains(&Guide {
        axis: Axis::Down,
        at: Pt(400),
        from: Pt(200),
        to: Pt(568)
    }));
    let centred = page.snap_move(Some(&"a".into()), Frame::new(98, 236, 200, 120), Pt(6));
    assert_eq!(
        centred.frame.y,
        Pt(240),
        "the centres of a and b, also of the page"
    );
    let far = page.snap_move(None, Frame::new(33, 30, 50, 50), Pt(0));
    assert_eq!(far.frame.point(), Point::new(32, 32));
}

#[test]
fn a_pulled_side_snaps_and_the_other_one_stays() {
    let page = page();
    let right = Sides {
        x: Some(End::High),
        y: None,
    };
    let got = page.snap_stretch(&"a".into(), Frame::new(96, 96, 301, 120), right, Pt(6));
    assert_eq!(got.frame, Frame::new(96, 96, 304, 120));
    assert!(
        got.guides
            .iter()
            .any(|g| g.axis == Axis::Down && g.at == Pt(400))
    );
}

#[test]
fn a_new_block_covers_no_other_while_there_is_room() {
    let mut e = open(page());
    let done = e.change(&Change::add("value", Where::FirstFree)).unwrap();
    let new = at(&e, done.added().unwrap().as_str());
    assert!(
        !new.overlaps(at(&e, "a")) && !new.overlaps(at(&e, "b")),
        "{new:?}"
    );
}

#[test]
fn a_smaller_page_takes_its_blocks_in() {
    let mut e = open(page());
    e.change(&Change::SetPage {
        size: Size::new(500, 10),
    })
    .unwrap();
    let Board::Free(page) = e.board() else {
        panic!("a page stays one")
    };
    assert_eq!(
        page.size,
        Size::new(500, 120),
        "the least height of its blocks"
    );
    assert!(
        page.blocks
            .iter()
            .all(|b| b.at.right() <= Pt(500) && b.at.bottom() <= Pt(120))
    );
}

#[test]
fn a_change_for_the_other_board_is_refused() {
    let mut e = open(page());
    assert_eq!(e.change(&Change::FillGaps), Err(Refusal::OtherBoard));
    let step = e
        .board()
        .step(e.kinds(), &"a".into(), Direction::Left, Pt(8))
        .unwrap();
    assert_eq!(
        step,
        Change::Move {
            id: "a".into(),
            to: Spot::Point(Point::new(88, 96))
        }
    );
}

#[test]
fn a_page_from_a_file_is_put_right() {
    let mut broken = page();
    broken.size = Size::new(-5, 300);
    broken.blocks[1].at = Frame::new(i32::MAX, i32::MIN, 0, i32::MAX);
    let (e, repairs) = Editor::open(kinds(), Board::Free(broken));
    let Board::Free(page) = e.board() else {
        panic!("a page stays one")
    };
    assert_eq!(page.size, Size::new(200, 300));
    assert_eq!(at(&e, "b"), Frame::new(0, 0, 200, 300));
    assert!(!repairs.is_empty());
}
