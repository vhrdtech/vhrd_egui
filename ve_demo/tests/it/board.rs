//! The board's hand driven as a person would, on its demo page: use, edit, drag, stretch, keyboard, undo, and its look
//! as snapshots in both themes.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Theme, Vec2, pos2, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _, by};
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_board_ui::ve_board::{
    Area, BlockId, Board, Cell, Change, Event as Changed, Frame, Pt, Spot,
};
use ve_demo::pages::board::{Page, Shown};

const STEP_DT: f32 = 1.0 / 60.0;
/// Longer than any glide.
const REST: usize = 40;
const SIZE: Vec2 = vec2(1000.0, 640.0);

fn page_on(theme: Theme, shown: Shown, size: Vec2) -> Harness<'static, Page> {
    let page = Page {
        shown,
        ..Page::default()
    };
    let mut h = Harness::builder()
        .with_size(size)
        .with_step_dt(STEP_DT)
        .with_theme(theme)
        .build_ui_state(
            |ui, page: &mut Page| {
                ve_theme::setup(ui.ctx());
                page.ui(ui);
            },
            page,
        );
    h.run_steps(4);
    h
}

fn editing(shown: Shown) -> Harness<'static, Page> {
    let mut h = page_on(Theme::Dark, shown, SIZE);
    click(&mut h, "Edit");
    h
}

fn click(h: &mut Harness<'_, Page>, label: &str) {
    h.get(by().role(Role::Button).label(label)).click();
    h.run_steps(REST);
}

/// Where block `id` is on the screen while editing.
fn block(h: &Harness<'_, Page>, id: &str) -> Rect {
    let desk = desk(h);
    let id = desk.view.block_id(&id.into());
    h.ctx
        .read_response(id)
        .expect("the block is on the board")
        .rect
}

fn desk<'h>(h: &'h Harness<'_, Page>) -> &'h ve_demo::pages::board::Desk {
    match h.state().shown {
        Shown::Free => &h.state().free,
        Shown::Mended => &h.state().mended,
        Shown::Grid | Shown::Two => &h.state().grid,
    }
}

fn area(h: &Harness<'_, Page>, id: &str) -> Area {
    let Board::Grid(g) = desk(h).board.board() else {
        panic!("a grid")
    };
    g.blocks
        .iter()
        .find(|b| b.id.as_str() == id)
        .expect("the block is on the board")
        .at
}

fn frame(h: &Harness<'_, Page>, id: &str) -> Frame {
    let Board::Free(f) = desk(h).board.board() else {
        panic!("a free page")
    };
    f.blocks
        .iter()
        .find(|b| b.id.as_str() == id)
        .expect("the block is on the board")
        .at
}

fn press(h: &mut Harness<'_, Page>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
    button(h, at, true);
}

fn button(h: &mut Harness<'_, Page>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

/// Goes from `from` to `to` in a few steps, as a hand does.
fn go(h: &mut Harness<'_, Page>, from: Pos2, to: Pos2) {
    for i in 1..=6_u8 {
        h.event(Event::PointerMoved(from.lerp(to, f32::from(i) / 6.0)));
        h.run_steps(1);
    }
    h.run_steps(REST);
}

fn drag(h: &mut Harness<'_, Page>, from: Pos2, to: Pos2) {
    press(h, from);
    go(h, from, to);
    button(h, to, false);
    h.run_steps(REST);
}

/// Gives a block the keyboard, as a click on it does.
fn pick(h: &mut Harness<'_, Page>, id: &str) {
    let at = block(h, id).left_bottom() + vec2(30.0, -20.0);
    press(h, at);
    button(h, at, false);
    h.run_steps(REST);
}

fn key(h: &mut Harness<'_, Page>, modifiers: Modifiers, key: Key) {
    h.key_press_modifiers(modifiers, key);
    h.run_steps(REST);
}

fn focused(h: &Harness<'_, Page>) -> Option<String> {
    let focused = h.ctx.memory(|m| m.focused())?;
    let desk = desk(h);
    desk.board
        .board()
        .blocks()
        .find(|b| desk.view.block_id(b.id) == focused)
        .map(|b| b.id.to_string())
}

/// The width of a column and the height of a row, from the first block of five by two.
fn cell(h: &Harness<'_, Page>) -> Vec2 {
    let (volts, amps) = (block(h, "volts"), block(h, "amps"));
    vec2((amps.left() - volts.left()) / 5.0, 40.0)
}

#[test]
fn in_use_a_widget_takes_the_click_and_nothing_moves() {
    let mut h = page_on(Theme::Dark, Shown::Grid, SIZE);
    let before = h.state().grid.board.board().clone();
    let output = h.get(by().role(Role::CheckBox)).rect().center();
    h.get(by().role(Role::CheckBox)).click();
    h.run_steps(4);
    assert_eq!(h.state().grid.on.get("out"), Some(&true));
    drag(&mut h, output, output + vec2(0.0, 200.0));
    assert_eq!(*h.state().grid.board.board(), before);
}

#[test]
fn while_editing_a_widget_takes_no_click() {
    let mut h = editing(Shown::Grid);
    let at = h.get(by().role(Role::CheckBox)).rect().center();
    press(&mut h, at);
    button(&mut h, at, false);
    assert_ne!(h.state().grid.on.get("out"), Some(&true));
    assert_eq!(focused(&h).as_deref(), Some("out"));
}

#[test]
fn the_preview_of_a_drag_is_what_letting_go_does() {
    let mut h = editing(Shown::Grid);
    let cell = cell(&h);
    let from = block(&h, "volts").center();
    let to = from + vec2(3.0 * cell.x, 2.0 * cell.y);
    press(&mut h, from);
    go(&mut h, from, to);
    assert!(h.state().grid.view.is_dragging());
    assert_eq!(
        area(&h, "volts"),
        Area::new(0, 0, 5, 2),
        "nothing changes before it is let go"
    );
    let others = ["amps", "out", "warning", "trace", "temp"];
    let shown = others.map(|id| block(&h, id));
    button(&mut h, to, false);
    h.run_steps(REST);
    assert_eq!(others.map(|id| block(&h, id)), shown);
    assert_ne!(area(&h, "volts"), Area::new(0, 0, 5, 2));
    assert!(
        h.state()
            .grid
            .events
            .iter()
            .any(|e| matches!(e, Changed::Placed { id, .. } if id.as_str() == "volts"))
    );
}

#[test]
fn a_block_dropped_on_one_of_its_size_trades_places() {
    let mut h = editing(Shown::Grid);
    let (from, to) = (block(&h, "volts").center(), block(&h, "amps").center());
    press(&mut h, from);
    go(&mut h, from, to);
    h.get_by_label_contains("Trades places");
    button(&mut h, to, false);
    h.run_steps(REST);
    assert_eq!(area(&h, "volts"), Area::new(5, 0, 5, 2));
    assert_eq!(area(&h, "amps"), Area::new(0, 0, 5, 2));
}

#[test]
fn esc_gives_up_the_drag_alone() {
    let mut h = editing(Shown::Grid);
    let before = h.state().grid.board.board().clone();
    let from = block(&h, "volts").center();
    let to = from + vec2(0.0, 300.0);
    press(&mut h, from);
    go(&mut h, from, to);
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!h.state().grid.view.is_dragging());
    button(&mut h, to, false);
    assert_eq!(*h.state().grid.board.board(), before);
    assert!(h.state().grid.view.is_editing(), "the mode stays");
    assert_eq!(
        focused(&h).as_deref(),
        Some("volts"),
        "the picked block stays"
    );
}

#[test]
fn a_chart_gets_its_new_size_once_at_the_end_of_a_drag() {
    let mut h = editing(Shown::Grid);
    let id = BlockId::from("trace");
    assert_eq!(h.state().grid.sizes[&id].1, 1);
    let edge = block(&h, "trace").center_bottom() - vec2(0.0, 3.0);
    let to = edge + vec2(0.0, 120.0);
    press(&mut h, edge);
    go(&mut h, edge, to);
    assert_eq!(
        h.state().grid.sizes[&id].1,
        1,
        "not while it is in the hand"
    );
    button(&mut h, to, false);
    h.run_steps(REST);
    assert_eq!(area(&h, "trace"), Area::new(0, 2, 15, 8));
    assert_eq!(h.state().grid.sizes[&id].1, 2);
}

#[test]
fn a_corner_stretches_both_ways_and_stops_at_the_least_size() {
    let mut h = editing(Shown::Grid);
    let corner = block(&h, "temp").right_bottom() - vec2(4.0, 4.0);
    let to = corner - vec2(400.0, 400.0);
    press(&mut h, corner);
    go(&mut h, corner, to);
    h.get_by_label_contains("no smaller than 3 × 2 cells");
    button(&mut h, to, false);
    h.run_steps(REST);
    assert_eq!(area(&h, "temp"), Area::new(15, 2, 3, 2));
}

#[test]
fn a_locked_block_stays_and_says_so() {
    let mut h = editing(Shown::Grid);
    let from = block(&h, "warning").left_bottom() + vec2(40.0, -20.0);
    drag(&mut h, from, from + vec2(-200.0, 300.0));
    assert_eq!(area(&h, "warning"), Area::new(15, 0, 9, 2));
    h.get_by_label_contains("Note is locked");
}

#[test]
fn an_empty_cell_takes_a_new_block_from_a_click() {
    let mut h = editing(Shown::Grid);
    let cell = cell(&h);
    // Column 22, row 3: right of the temperature.
    let at = block(&h, "volts").min + vec2(21.5 * cell.x, 2.5 * cell.y);
    press(&mut h, at);
    button(&mut h, at, false);
    h.run_steps(REST);
    click(&mut h, "Readout");
    let new = area(&h, "readout-1");
    assert_eq!((new.x, new.y), (21, 2));
    assert_eq!(focused(&h).as_deref(), Some("readout-1"));
}

#[test]
fn the_cross_removes_and_the_gear_asks() {
    let mut h = editing(Shown::Grid);
    // A narrow block has both in its menu; the chart is wide.
    click(&mut h, "Remove Chart");
    assert!(
        h.state()
            .grid
            .board
            .board()
            .block(&"trace".into())
            .is_none()
    );
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(area(&h, "trace"), Area::new(0, 2, 15, 5));
    click(&mut h, "Settings of Chart");
    h.get_by_label("Settings of the block");
}

#[test]
fn tab_picks_arrows_move_shift_stretches() {
    let mut h = editing(Shown::Grid);
    pick(&mut h, "volts");
    let mut order = vec![focused(&h).expect("a block has the keyboard")];
    for _ in 0..5 {
        key(&mut h, Modifiers::NONE, Key::Tab);
        order.push(focused(&h).expect("a block has the keyboard"));
    }
    assert_eq!(order, ["volts", "amps", "out", "warning", "trace", "temp"]);
    key(&mut h, Modifiers::NONE, Key::ArrowDown);
    assert_eq!(area(&h, "temp"), Area::new(15, 3, 6, 3));
    key(&mut h, Modifiers::SHIFT, Key::ArrowRight);
    assert_eq!(area(&h, "temp"), Area::new(15, 3, 7, 3));
    key(&mut h, Modifiers::COMMAND, Key::Z);
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(area(&h, "temp"), Area::new(15, 2, 6, 3));
    key(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert_eq!(area(&h, "temp"), Area::new(15, 3, 6, 3));
    key(&mut h, Modifiers::SHIFT, Key::Tab);
    assert_eq!(focused(&h).as_deref(), Some("trace"));
}

#[test]
fn enter_asks_for_settings_and_delete_removes() {
    let mut h = editing(Shown::Grid);
    pick(&mut h, "amps");
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert!(h.state().grid.board.board().block(&"amps".into()).is_none());
    assert_eq!(
        focused(&h).as_deref(),
        Some("out"),
        "the keyboard goes to the next block"
    );
    key(&mut h, Modifiers::NONE, Key::Enter);
    h.get_by_label("Settings of the block");
}

#[test]
fn the_menu_opens_by_key_and_offers_sizes() {
    let mut h = editing(Shown::Grid);
    pick(&mut h, "temp");
    key(&mut h, Modifiers::SHIFT, Key::F10);
    click(&mut h, "5 × 2 cells");
    assert_eq!(area(&h, "temp"), Area::new(15, 2, 5, 2));
    assert_eq!(focused(&h).as_deref(), Some("temp"));
}

#[test]
fn the_bar_says_why_a_button_is_off() {
    let mut h = page_on(Theme::Dark, Shown::Grid, SIZE);
    let undo = h.get(by().role(Role::Button).label("Undo"));
    assert!(undo.accesskit_node().is_disabled());
    undo.hover();
    h.run_steps(60);
    h.get_by_label_contains("Press Edit first");
    click(&mut h, "Edit");
    click(&mut h, "Fill the gaps");
    assert!(h.state().grid.board.differs());
    click(&mut h, "Back to the start");
    assert!(!h.state().grid.board.differs());
}

#[test]
fn a_free_block_snaps_to_another_and_shows_a_guide() {
    let mut h = editing(Shown::Free);
    let from = block(&h, "volts").left_bottom() + vec2(60.0, -20.0);
    // The chart's left edge is at 40, this one's at 64: 27 to the left is 3 short of it.
    let to = from + vec2(-21.0, 13.0);
    drag(&mut h, from, to);
    assert_eq!(frame(&h, "volts").x, Pt(40));
    pick(&mut h, "volts");
    let before = frame(&h, "volts");
    key(&mut h, Modifiers::COMMAND, Key::ArrowRight);
    assert_eq!(frame(&h, "volts").x, before.x + Pt(1));
}

#[test]
fn a_narrow_tile_packs_for_showing_only() {
    let mut h = page_on(Theme::Dark, Shown::Grid, vec2(420.0, 640.0));
    let before = h.state().grid.board.board().clone();
    click(&mut h, "Edit");
    let trace = block(&h, "trace");
    assert!(trace.width() > 300.0, "{trace:?}");
    drag(&mut h, trace.center(), trace.center() + vec2(0.0, 150.0));
    h.get_by_label_contains("too narrow");
    assert_eq!(*h.state().grid.board.board(), before);
}

#[test]
fn an_unknown_kind_keeps_its_place_and_says_so() {
    let h = page_on(Theme::Dark, Shown::Mended, SIZE);
    h.get_by_label_contains("does not know this kind");
    assert_eq!(area(&h, "field"), Area::new(5, 0, 8, 3));
}

#[test]
fn two_boards_have_each_their_own_mode_and_undo() {
    let mut h = page_on(Theme::Dark, Shown::Two, vec2(1700.0, 640.0));
    let edit = h
        .get_all(by().role(Role::Button).label("Edit"))
        .next()
        .expect("a board")
        .rect()
        .center();
    press(&mut h, edit);
    button(&mut h, edit, false);
    h.run_steps(REST);
    assert!(h.state().grid.view.is_editing());
    assert!(!h.state().second.view.is_editing());
    pick(&mut h, "temp");
    key(&mut h, Modifiers::NONE, Key::ArrowDown);
    assert!(h.state().grid.board.undoes().is_some());
    assert!(h.state().second.board.undoes().is_none());
}

#[test]
fn a_board_at_rest_or_out_of_sight_asks_for_no_frame() {
    let mut h = page_on(Theme::Dark, Shown::Grid, SIZE);
    click(&mut h, "Edit");
    h.event(Event::PointerGone);
    h.run_steps(REST);
    assert!(!h.ctx.has_requested_repaint());
}

#[test]
fn a_block_out_of_sight_is_not_drawn_until_it_is_scrolled_to() {
    let mut h = page_on(Theme::Dark, Shown::Grid, SIZE);
    let far = Change::add(
        "chart",
        ve_board_ui::ve_board::Where::Spot(Spot::Cell(Cell::new(0, 60))),
    );
    h.state_mut()
        .grid
        .board
        .change(&far)
        .expect("there is room");
    h.run_steps(REST);
    assert!(!h.state().grid.sizes.contains_key("chart-1"));
    click(&mut h, "Edit");
    pick(&mut h, "temp");
    key(&mut h, Modifiers::NONE, Key::Tab);
    assert_eq!(focused(&h).as_deref(), Some("chart-1"));
    assert!(h.state().grid.sizes.contains_key("chart-1"));
}

#[test]
fn with_reduced_motion_the_neighbours_are_there_at_once() {
    let mut h = editing(Shown::Grid);
    h.ctx.all_styles_mut(|s| s.animation_time = 0.0);
    pick(&mut h, "temp");
    let before = block(&h, "temp");
    h.key_press(Key::ArrowDown);
    h.run_steps(2);
    assert!((block(&h, "temp").top() - before.top() - 40.0).abs() < 0.5);
}

#[test]
fn a_thousand_changes_leave_the_view_whole() {
    let mut h = editing(Shown::Grid);
    for i in 0..30_u32 {
        let desk = &mut h.state_mut().grid;
        let change = Change::add("note", ve_board_ui::ve_board::Where::FirstFree);
        desk.board.change(&change).expect("there is room");
        if i % 3 == 0 {
            desk.board.undo();
        }
        h.run_steps(1);
    }
    h.run_steps(REST);
    assert_eq!(h.state().grid.board.board().len(), 26);
}

#[test]
fn snapshots_in_both_themes() {
    let mut results = SnapshotResults::new();
    let mut take = |h: &mut Harness<'static, Page>, name: String| {
        h.snapshot_options(name, &SnapshotOptions::new().max_failed_pixels(40));
        results.extend(h.take_snapshot_results());
    };
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        for (shown, what) in [(Shown::Grid, "use"), (Shown::Mended, "mended")] {
            let mut h = page_on(theme, shown, SIZE);
            take(&mut h, format!("widget_board_{what}_{name}"));
        }
        let mut h = page_on(theme, Shown::Grid, SIZE);
        click(&mut h, "Edit");
        take(&mut h, format!("widget_board_edit_{name}"));
        let from = block(&h, "volts").center();
        press(&mut h, from);
        go(&mut h, from, from + vec2(150.0, 110.0));
        take(&mut h, format!("widget_board_drag_{name}"));

        let mut h = page_on(theme, Shown::Free, SIZE);
        click(&mut h, "Edit");
        let from = block(&h, "volts").left_bottom() + vec2(60.0, -20.0);
        press(&mut h, from);
        go(&mut h, from, from + vec2(-21.0, 13.0));
        take(&mut h, format!("widget_board_free_{name}"));

        let mut h = page_on(theme, Shown::Grid, pos2(420.0, 640.0).to_vec2());
        take(&mut h, format!("widget_board_narrow_{name}"));
    }
}
