//! Random series of changes: the same ones on every run.

use std::collections::BTreeSet;

use ve_board::{
    Area, BlockId, Board, Cell, Change, Direction, Editor, Event, Frame, Free, Layer, Place, Point,
    Pt, Size, Spot, Where,
};

use crate::{grid, kinds};

/// Series on each sort of board, and changes in each.
const SERIES: u64 = 60;
const CHANGES: usize = 80;

/// Numbers that look random and are the same for the same seed (xorshift64*).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let high = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32;
        u32::try_from(high % u64::from(n)).unwrap()
    }

    fn signed(&mut self, below: u32) -> i32 {
        i32::try_from(self.below(below)).unwrap() - i32::try_from(below / 4).unwrap()
    }

    fn id(&mut self, board: &Board<u32>) -> BlockId {
        let n = u32::try_from(board.len()).unwrap();
        if n == 0 {
            return "nobody".into();
        }
        board.get(self.below(n) as usize).unwrap().id.clone()
    }

    fn area(&mut self) -> Area {
        Area::new(
            self.below(26),
            self.below(30),
            self.below(26),
            self.below(14),
        )
    }

    fn frame(&mut self) -> Frame {
        Frame::new(
            self.signed(1200),
            self.signed(900),
            self.signed(700),
            self.signed(500),
        )
    }

    fn change(&mut self, e: &Editor<u32>) -> Change<u32> {
        let id = self.id(e.board());
        let is_grid = matches!(e.board(), Board::Grid(_));
        let kind = ["chart", "value", "table", "later"][self.below(4) as usize];
        let spot = if is_grid {
            Spot::Cell(Cell::new(self.below(26), self.below(30)))
        } else {
            Spot::Point(Point::new(self.signed(1200), self.signed(900)))
        };
        let place = if is_grid {
            Place::Cells(self.area())
        } else {
            Place::Points(self.frame())
        };
        let way = [
            Direction::Left,
            Direction::Right,
            Direction::Up,
            Direction::Down,
        ][self.below(4) as usize];
        match self.below(20) {
            0 | 1 => Change::add(kind, Where::FirstFree),
            2 | 3 => Change::add(kind, Where::Spot(spot)),
            4 => Change::add(kind, Where::Place(place)),
            5 => Change::Remove { id },
            6..=9 => Change::Move { id, to: spot },
            10..=13 => Change::Stretch { id, to: place },
            14 => e.step(&id, way, Pt(8)).unwrap_or(Change::FillGaps),
            15 => e
                .board()
                .step_size(&id, way, Pt(8))
                .unwrap_or(Change::FillGaps),
            16 => Change::SetLocked {
                id,
                locked: self.below(3) == 0,
            },
            17 => Change::SetLayer {
                id,
                to: [Layer::Front, Layer::Up, Layer::Down, Layer::Back][self.below(4) as usize],
            },
            18 if is_grid => Change::FillGaps,
            18 => Change::SetPage {
                size: self.frame().size(),
            },
            _ => Change::SetData {
                id,
                data: self.below(9),
            },
        }
    }
}

/// The rules every board keeps after every change.
fn check(board: &Board<u32>, what: &str) {
    match board {
        Board::Grid(g) => {
            for (i, b) in g.blocks.iter().enumerate() {
                assert!(
                    b.at.right() <= g.columns && b.at.span().cells() > 0,
                    "{what}: {} is outside at {:?}",
                    b.id,
                    b.at
                );
                if let Some(kind) = kinds().get(&b.kind) {
                    let least = kind.least_in(g.columns);
                    assert!(
                        b.at.w >= least.w && b.at.h >= least.h,
                        "{what}: {} is too small at {:?}",
                        b.id,
                        b.at
                    );
                }
                for other in &g.blocks[i + 1..] {
                    assert!(
                        !b.at.overlaps(other.at),
                        "{what}: {} is over {}",
                        b.id,
                        other.id
                    );
                }
            }
        }
        Board::Free(f) => {
            for b in &f.blocks {
                let whole = b.at.x >= Pt(0)
                    && b.at.y >= Pt(0)
                    && b.at.right() <= f.size.w
                    && b.at.bottom() <= f.size.h;
                assert!(
                    whole && b.at.w > Pt(0) && b.at.h > Pt(0),
                    "{what}: {} is off the page at {:?}",
                    b.id,
                    b.at
                );
            }
        }
    }
    let (_, repairs) = Editor::open(kinds(), board.clone());
    assert_eq!(repairs, [], "{what}: a file of it reads back as it is");
}

fn ids(board: &Board<u32>) -> BTreeSet<BlockId> {
    board.blocks().map(|b| b.id.clone()).collect()
}

/// That nothing but a lock keeps a block of a grid from standing higher.
fn check_no_gaps(board: &Board<u32>, what: &str) {
    let Board::Grid(g) = board else { return };
    for b in g.blocks.iter().filter(|b| !b.locked && b.at.y > 0) {
        let higher = Area {
            y: b.at.y - 1,
            ..b.at
        };
        let is_held = g
            .blocks
            .iter()
            .any(|o| o.id != b.id && o.at.overlaps(higher));
        assert!(
            is_held,
            "{what}: there is a gap over {} at {:?}",
            b.id, b.at
        );
    }
}

fn run(seed: u64, start: Board<u32>) {
    let (e, _) = Editor::open(kinds(), start);
    run_on(seed, e, false);
}

fn run_on(seed: u64, mut e: Editor<u32>, is_rising: bool) {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut boards = vec![e.board().clone()];
    e.begin();
    for n in 0..CHANGES {
        let change = dice.change(&e);
        let what = format!("seed {seed}, change {n}, {change:?}");
        let before = e.board().clone();
        let preview = e.preview(&change);
        let done = e.change(&change);
        let (Ok(preview), Ok(done)) = (&preview, &done) else {
            assert_eq!(
                preview.err(),
                done.err(),
                "{what}: the preview refuses the same"
            );
            assert_eq!(*e.board(), before, "{what}: a refusal changes nothing");
            continue;
        };
        assert_eq!(
            preview.board,
            *e.board(),
            "{what}: the preview is what is done"
        );
        assert_eq!(preview.notes, done.notes, "{what}");
        check(e.board(), &what);
        let is_about_places = matches!(
            change,
            Change::Add { .. }
                | Change::Remove { .. }
                | Change::Move { .. }
                | Change::Stretch { .. }
        );
        if is_rising && is_about_places && !done.events.is_empty() {
            check_no_gaps(e.board(), &what);
        }
        let mut expected = ids(&before);
        for event in &done.events {
            match event {
                Event::Added { id, .. } => assert!(expected.insert(id.clone()), "{what}"),
                Event::Removed { id } => assert!(
                    matches!(change, Change::Remove { .. }) && expected.remove(id),
                    "{what}"
                ),
                _ => {}
            }
        }
        assert_eq!(
            ids(e.board()),
            expected,
            "{what}: no block is lost and each new one is said"
        );
        for b in before.blocks().filter(|b| b.locked) {
            assert_eq!(
                e.board().block(b.id).unwrap().at,
                b.at,
                "{what}: a locked block stays"
            );
        }
        if done.events.is_empty() {
            assert_eq!(*e.board(), before, "{what}: what changed is said");
        } else {
            boards.push(e.board().clone());
        }
    }
    let last = boards.len() - 1;
    for at in (0..last).rev() {
        e.undo()
            .unwrap_or_else(|| panic!("seed {seed}: step {at} can be undone"));
        assert_eq!(
            *e.board(),
            boards[at],
            "seed {seed}: undo gives back step {at}"
        );
    }
    assert_eq!(e.undo(), None);
    for board in &boards[1..] {
        e.redo().expect("every step undone can be done again");
        assert_eq!(e.board(), board, "seed {seed}: redo gives back the same");
    }
    e.revert();
    assert_eq!(
        *e.board(),
        boards[0],
        "seed {seed}: revert goes back to the beginning"
    );
}

#[test]
fn a_grid_keeps_its_rules_through_any_series_of_changes() {
    for seed in 1..=SERIES {
        run(
            seed,
            Board::Grid(grid(&[
                ("a", "chart", [0, 0, 8, 6]),
                ("new", "from tomorrow", [9, 0, 3, 3]),
            ])),
        );
    }
}

#[test]
fn a_grid_whose_gaps_close_keeps_its_rules_and_has_no_gap() {
    for seed in 1..=SERIES {
        let start = grid(&[
            ("a", "chart", [0, 0, 8, 6]),
            ("new", "from tomorrow", [9, 0, 3, 3]),
        ]);
        let (e, _) = Editor::open(kinds(), Board::Grid(start));
        run_on(seed, e.rising(), true);
    }
}

#[test]
fn a_free_page_keeps_its_rules_through_any_series_of_changes() {
    for seed in 1..=SERIES {
        run(seed, Board::Free(Free::new(Size::new(1000, 700))));
    }
}

#[test]
fn any_blocks_from_a_file_are_put_right_and_none_is_lost() {
    for seed in 1..=SERIES * 4 {
        let mut dice = Dice(seed);
        let names = ["a", "b", "c", "", "a b"];
        let kinds_there = ["chart", "value", "table", "later"];
        let mut broken = grid(&[]);
        for _ in 0..dice.below(30) {
            let id = names[dice.below(5) as usize];
            let kind = kinds_there[dice.below(4) as usize];
            let mut block = ve_board::Block::new(id, kind, dice.area(), dice.below(99));
            block.locked = dice.below(4) == 0;
            broken.blocks.push(block);
        }
        let held: Vec<u32> = broken.blocks.iter().map(|b| b.data).collect();
        let (e, _) = Editor::open(kinds(), Board::Grid(broken));
        check(e.board(), &format!("seed {seed}"));
        assert_eq!(
            e.board().blocks().map(|b| *b.data).collect::<Vec<_>>(),
            held,
            "seed {seed}"
        );
        assert_eq!(
            ids(e.board()).len(),
            held.len(),
            "seed {seed}: every id is its own"
        );
        for columns in [12, 6] {
            let packed = e.packed(columns).unwrap();
            assert_eq!(packed.len(), held.len());
            for (i, a) in packed.iter().enumerate() {
                assert!(
                    a.right() <= columns,
                    "seed {seed}: {a:?} in {columns} columns"
                );
                assert!(
                    packed[i + 1..].iter().all(|b| !a.overlaps(*b)),
                    "seed {seed}: {a:?} is over another"
                );
            }
        }
    }
}
