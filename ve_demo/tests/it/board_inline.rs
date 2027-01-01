//! A board inside a page that scrolls, whose blocks come from elsewhere (BOARD-7).

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, ScrollArea, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable as _, by};
use ve_board_ui::ve_board::{Area, Board, Event as Changed, Place};
use ve_board_ui::{BoardView, Editor};
use ve_demo::pages::board::{Data, free, grid, kinds};

/// Longer than any glide.
const REST: usize = 40;

struct Host {
    view: BoardView,
    board: Editor<Data>,
    /// What each frame that changed something gave back.
    steps: Vec<Vec<Changed>>,
}

fn host(board: Board<Data>, size: Vec2) -> Harness<'static, Host> {
    let (board, _) = Editor::open(kinds(), board);
    let mut host = Host {
        view: BoardView::new("inline")
            .title("Panel")
            .places_only()
            .undo_of_app()
            .inline(),
        board: board.rising(),
        steps: Vec::new(),
    };
    host.view.set_editing(&mut host.board, true);
    let mut h = Harness::builder()
        .with_size(size)
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, host: &mut Host| {
                ve_theme::setup(ui.ctx());
                ScrollArea::vertical().show(ui, |ui| {
                    ui.label("Above");
                    let r = host.view.show(ui, &mut host.board, |ui, block| {
                        ui.label(&block.data.name);
                    });
                    if !r.events.is_empty() {
                        host.steps.push(r.events);
                    }
                    ui.label("Under the board");
                });
            },
            host,
        );
    h.run_steps(REST);
    h
}

fn block(h: &Harness<'_, Host>, id: &str) -> Rect {
    let id = h.state().view.block_id(&id.into());
    h.ctx
        .read_response(id)
        .expect("the block is on the board")
        .rect
}

fn area(h: &Harness<'_, Host>, id: &str) -> Area {
    match h
        .state()
        .board
        .board()
        .block(&id.into())
        .expect("it is there")
        .at
    {
        Place::Cells(area) => area,
        Place::Points(at) => panic!("{id} is at {at:?} on a free page"),
    }
}

fn button(h: &mut Harness<'_, Host>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

fn drag(h: &mut Harness<'_, Host>, from: Pos2, to: Pos2) {
    h.event(Event::PointerMoved(from));
    h.run_steps(2);
    button(h, from, true);
    for i in 1..=6_u8 {
        h.event(Event::PointerMoved(from.lerp(to, f32::from(i) / 6.0)));
        h.run_steps(1);
    }
    button(h, to, false);
    h.run_steps(REST);
}

#[test]
fn it_is_as_tall_as_its_blocks_and_the_page_goes_on_under_it() {
    let h = host(grid(), vec2(1000.0, 900.0));
    let under = h.get_by_label("Under the board").rect();
    let last = block(&h, "trace");
    assert!(under.top() >= last.bottom(), "{under:?} under {last:?}");
    assert!(
        under.top() < last.bottom() + 260.0,
        "only the free rows are between: {under:?} under {last:?}"
    );
}

#[test]
fn a_drag_is_one_step_for_the_app_and_closes_the_gaps() {
    let mut h = host(grid(), vec2(1000.0, 900.0));
    let from = block(&h, "temp").center();
    drag(&mut h, from, from + vec2(0.0, 160.0));
    assert_eq!(h.state().steps.len(), 0, "it rose to where it was");
    drag(&mut h, from, from + vec2(125.0, 0.0));
    assert_eq!(h.state().steps.len(), 1);
    assert!(area(&h, "temp").x > 15);
    assert_eq!(area(&h, "temp").y, 2, "the locked note is over it");
}

#[test]
fn nothing_but_places_changes_and_undo_stays_with_the_app() {
    let mut h = host(grid(), vec2(1000.0, 900.0));
    for name in [
        "Remove Chart",
        "Settings of Chart",
        "More for Chart",
        "Add a block here",
    ] {
        let found = h.query_all(by().role(Role::Button).label(name)).count();
        assert_eq!(found, 0, "{name}");
    }
    let at = block(&h, "temp").center();
    h.event(Event::PointerMoved(at));
    button(&mut h, at, true);
    button(&mut h, at, false);
    for key in [Key::Delete, Key::Backspace, Key::Enter] {
        h.key_press(key);
        h.run_steps(4);
    }
    assert!(h.state().steps.is_empty());
    h.key_press(Key::ArrowRight);
    h.run_steps(REST);
    let moved = area(&h, "temp");
    assert_eq!(moved.x, 16);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(REST);
    assert_eq!(area(&h, "temp"), moved, "the app has the history");
}

#[test]
fn a_free_page_wider_than_the_space_stands_whole_in_the_page() {
    let h = host(free(), vec2(600.0, 900.0));
    let under = h.get_by_label("Under the board").rect();
    assert!(
        under.top() >= 520.0,
        "the page is 520 points tall: {under:?}"
    );
}

/// The ids of the blocks in the order they are drawn, which is that of Tab.
fn drawn(board: Board<Data>, is_listed: bool) -> Vec<String> {
    let (board, _) = Editor::open(kinds(), board);
    let mut view = BoardView::new("order").inline();
    if is_listed {
        view = view.listed_order();
    }
    let mut h = Harness::builder()
        .with_size(vec2(1000.0, 900.0))
        .build_ui_state(
            |ui, (view, board, order): &mut (BoardView, Editor<Data>, Vec<String>)| {
                ve_theme::setup(ui.ctx());
                order.clear();
                view.show(ui, board, |_, block| order.push(block.id.to_string()));
            },
            (view, board, Vec::new()),
        );
    h.run_steps(3);
    h.state().2.clone()
}

#[test]
fn tab_follows_the_file_where_the_app_asks_for_it() {
    let Board::Grid(mut board) = grid() else {
        panic!("the page has a grid");
    };
    board.blocks.reverse();
    let listed: Vec<String> = board.blocks.iter().map(|b| b.id.to_string()).collect();
    assert_eq!(drawn(Board::Grid(board.clone()), true), listed);
    assert_ne!(
        drawn(Board::Grid(board), false),
        listed,
        "in that of reading"
    );
}
