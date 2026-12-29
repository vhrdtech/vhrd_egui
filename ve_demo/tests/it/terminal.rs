//! The terminal driven as a person would, on its demo page: a click gives it the keyboard, keys come out as bytes;
//! and its look as snapshots in both themes. Selecting, searching, links and the move to another window are on a tile
//! of its own.

use std::time::Duration;

use egui::{
    Event, Key, Modifiers, MouseWheelUnit, OutputCommand, PointerButton, Pos2, TouchPhase,
    ViewportId, vec2,
};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_basics::actions::{Chord, is_grabbed};
use ve_demo::pages::terminal::Page;
use ve_terminal::{
    Access, AppLinks, Chip, LinkUse, Links, Report, SharedTerminal, Size, Target, TerminalView,
};
use ve_theme::icons::ph;

fn page_on(theme: egui::Theme) -> Harness<'static, Page> {
    let mut h = Harness::builder()
        .with_size(vec2(760.0, 260.0))
        .with_theme(theme)
        .build_ui_state(
            |ui, page: &mut Page| {
                ve_theme::setup(ui.ctx());
                page.ui(ui);
            },
            Page::default(),
        );
    h.run_steps(10);
    h
}

#[test]
fn snapshots_in_both_themes() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [(egui::Theme::Dark, "dark"), (egui::Theme::Light, "light")] {
        let mut h = page_on(theme);
        h.snapshot_options(
            format!("terminal_{name}"),
            &SnapshotOptions::new().max_failed_pixels(40),
        );
        results.extend(h.take_snapshot_results());
    }
}

#[test]
fn the_screen_is_readable_and_takes_keys_after_a_click() {
    let mut h = page_on(egui::Theme::Dark);
    let screen = h.get_by_label("Terminal");
    let text = screen.accesskit_node().value().unwrap_or_default();
    assert!(text.contains("The rail falls at"), "{text}");
    screen.click();
    h.run_steps(3);
    h.event(Event::Text("ls".to_owned()));
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().typed, b"ls\r");
    h.key_press_modifiers(Modifiers::CTRL, Key::A);
    h.run_steps(2);
    assert_eq!(h.state().typed, b"ls\r\x01");
}

#[test]
fn a_swallowed_paste_reaches_the_program_as_ctrl_v() {
    let mut h = page_on(egui::Theme::Dark);
    h.get_by_label("Terminal").click();
    h.run_steps(3);
    // What egui-winit leaves of Ctrl+V over a picture.
    h.event_modifiers(
        Event::Key {
            key: Key::V,
            physical_key: Some(Key::V),
            pressed: false,
            repeat: false,
            modifiers: Modifiers::CTRL,
        },
        Modifiers::CTRL,
    );
    h.run_steps(2);
    assert_eq!(h.state().typed, [0x16]);
}

#[test]
fn an_open_menu_has_the_keys_and_the_terminal_none() {
    let mut h = page_on(egui::Theme::Dark);
    h.get_by_label("Terminal").click();
    h.run_steps(3);
    egui::Popup::open_id(&h.ctx, egui::Id::unique("menu"));
    h.key_press(Key::Enter);
    h.step();
    assert!(h.state().typed.is_empty());
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().typed, b"\r", "the menu is gone");
}

#[test]
fn a_read_only_terminal_keeps_no_keys_and_still_copies() {
    let mut h = tile("one two");
    let pos = cell(&h, 1, 0);
    click(&mut h, pos);
    let ctrl_o = Chord::command(Key::O);
    assert!(is_grabbed(&h.ctx, ctrl_o));
    h.state_mut().view.set_read_only(true);
    h.run_steps(2);
    assert!(!is_grabbed(&h.ctx, ctrl_o));
    h.event(Event::Text("ls".to_owned()));
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert!(h.state().bytes.is_empty());
    // The second click on the word.
    click(&mut h, pos);
    h.event_modifiers(Event::Copy, Modifiers::CTRL | Modifiers::SHIFT);
    h.run_steps(2);
    assert_eq!(h.state().copied, ["one"]);
}

/// A tile with a terminal, and what came out of it.
struct Tile {
    terminal: SharedTerminal,
    view: TerminalView,
    bytes: Vec<u8>,
    reports: Vec<Report>,
    copied: Vec<String>,
    /// The link under the pointer in the last frame.
    link: Option<LinkUse>,
    clicked: Vec<Target>,
    /// In a hidden tab: not drawn.
    is_hidden: bool,
}

/// `sw:12` has a name, `sw:13` is gone, `sw:14` is lit, `sw:15` has a long name; no other number is known.
struct Names;

impl Links for Names {
    fn chip(&self, target: &str) -> Option<Chip> {
        let (name, icon) = match target {
            "12" => ("The dip", ph::CLOCK),
            "13" => ("The rise", ph::CLOCK),
            "14" => ("Brown-out", ph::ARROWS_HORIZONTAL),
            "15" => ("The supply rail of the left board", ph::ROWS),
            _ => return None,
        };
        Some(Chip {
            name: name.to_owned(),
            icon: Some(icon.into()),
            tooltip: "The dip on the rail".to_owned(),
            is_gone: target == "13",
            is_lit: target == "14",
        })
    }
}

/// A tile whose program printed `text`.
fn tile(text: &str) -> Harness<'static, Tile> {
    let app_links = AppLinks {
        short: "sw",
        scheme: "scopewright",
    };
    let access = Access {
        app_links: Some(app_links),
        ..Access::PROGRAM
    };
    let terminal = SharedTerminal::new(Size::CONSOLE, access);
    let mut h = window(Tile::new(terminal), vec2(500.0, 200.0));
    h.run_steps(10);
    // Printed at the tile's own width.
    let _none = h.state().terminal.feed(text.as_bytes());
    h.run_steps(2);
    h
}

impl Tile {
    /// A tile that draws `terminal` for the first time.
    fn new(terminal: SharedTerminal) -> Self {
        Self {
            terminal,
            view: TerminalView::new("tile"),
            bytes: Vec::new(),
            reports: Vec::new(),
            copied: Vec::new(),
            link: None,
            clicked: Vec::new(),
            is_hidden: false,
        }
    }
}

/// A window of `size` with an egui context of its own, and `tile` in it.
fn window(tile: Tile, size: egui::Vec2) -> Harness<'static, Tile> {
    window_at(tile, size, 1.0)
}

/// As [`window`], at `scale` pixels per point.
fn window_at(tile: Tile, size: egui::Vec2, scale: f32) -> Harness<'static, Tile> {
    Harness::builder()
        .with_size(size)
        .with_pixels_per_point(scale)
        // Clicks one after the other count as a double click only within 0.3 s.
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, tile: &mut Tile| {
                ve_theme::setup(ui.ctx());
                if tile.is_hidden {
                    tile.bytes.extend(tile.view.hidden());
                    return;
                }
                let answer = tile.view.show(ui, &tile.terminal, &Names);
                tile.bytes.extend(answer.bytes);
                tile.reports.extend(answer.reports);
                tile.link = answer.link;
                let clicked = tile.link.iter().filter(|link| link.is_clicked);
                tile.clicked.extend(clicked.map(|link| link.target.clone()));
                ui.ctx().output(|output| {
                    for command in &output.commands {
                        if let OutputCommand::CopyText(text) = command {
                            tile.copied.push(text.clone());
                        }
                    }
                });
            },
            tile,
        )
}

/// Takes the tile out of its window, as a shell that gives it to another one.
fn taken(h: Harness<'static, Tile>) -> Tile {
    let mut tile = h.into_state();
    tile.view.moved();
    tile
}

/// The size of the tile's terminal.
fn size(tile: &Tile) -> Size {
    tile.terminal.with(|terminal| terminal.size())
}

/// The middle of a cell near the top left.
fn cell(h: &Harness<'_, Tile>, column: u16, row: u16) -> Pos2 {
    let screen = h.get_by_label("Terminal").rect();
    let size = h.state().terminal.with(|terminal| terminal.size());
    let cell = screen.size() / vec2(f32::from(size.columns), f32::from(size.rows));
    screen.min + cell * vec2(f32::from(column) + 0.5, f32::from(row) + 0.5)
}

fn click(h: &mut Harness<'_, Tile>, pos: Pos2) {
    h.hover_at(pos);
    h.drag_at(pos);
    h.drop_at(pos);
    h.step();
}

/// Presses at `from`, moves to `to` and lets go, with `modifiers` held.
fn drag(h: &mut Harness<'_, Tile>, (from, to): (Pos2, Pos2), modifiers: Modifiers) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    h.hover_at(from);
    for event in [
        button(from, true),
        Event::PointerMoved(to),
        button(to, false),
    ] {
        h.event_modifiers(event, modifiers);
    }
    h.step();
}

fn selected(h: &Harness<'_, Tile>) -> Option<String> {
    let terminal = &h.state().terminal;
    terminal.with(|terminal| terminal.selected_text())
}

/// How far the view is up in the scrollback.
fn back(h: &Harness<'_, Tile>) -> usize {
    let terminal = &h.state().terminal;
    terminal.with(|terminal| terminal.snapshot().scrolled.back)
}

/// A tile with the keyboard, up in its scrollback, whose program printed `before` first.
fn scrolled_back(before: &str) -> Harness<'static, Tile> {
    let mut h = tile(&format!("{before}{}", "line\r\n".repeat(100)));
    let pos = cell(&h, 2, 2);
    click(&mut h, pos);
    h.state().terminal.with(|terminal| terminal.scroll(5));
    h.run_steps(2);
    assert_eq!(back(&h), 5);
    h
}

#[test]
fn a_drag_selects_and_copy_puts_it_on_the_clipboard() {
    let mut h = tile("the rail dips\r\nat noon");
    let ends = (cell(&h, 4, 0), cell(&h, 12, 0));
    drag(&mut h, ends, Modifiers::NONE);
    // What egui-winit makes of Ctrl+Shift+C.
    h.event_modifiers(Event::Copy, Modifiers::CTRL | Modifiers::SHIFT);
    h.run_steps(2);
    let copied = h.state().copied.concat();
    assert!(copied.contains("ail dip"), "{copied}");
    assert_eq!(h.state().bytes, b"", "the program hears nothing of it");
}

#[test]
fn a_double_click_takes_the_word_and_a_third_the_line() {
    let mut h = tile("the rail dips\r\nat noon");
    let word = cell(&h, 5, 0);
    click(&mut h, word);
    click(&mut h, word);
    assert_eq!(selected(&h).as_deref(), Some("rail"));
    click(&mut h, word);
    assert_eq!(selected(&h).as_deref(), Some("the rail dips"));
}

#[test]
fn a_program_with_the_mouse_gets_it_and_shift_selects_all_the_same() {
    let mut h = tile("\x1b[?1000h\x1b[?1006hthe rail dips");
    let ends = (cell(&h, 4, 0), cell(&h, 12, 0));
    drag(&mut h, ends, Modifiers::NONE);
    assert!(h.state().bytes.starts_with(b"\x1b[<0;5;1M"));
    assert_eq!(selected(&h), None);
    h.state_mut().bytes.clear();
    drag(&mut h, ends, Modifiers::SHIFT);
    assert_eq!(h.state().bytes, b"");
    let text = selected(&h).unwrap_or_default();
    assert!(text.contains("ail dip"), "{text}");
}

#[test]
fn the_wheel_goes_up_the_scrollback_and_typing_comes_back() {
    let lines: Vec<String> = (0..100).map(|line| format!("line {line}")).collect();
    let mut h = tile(&lines.join("\r\n"));
    let pos = cell(&h, 2, 2);
    click(&mut h, pos);
    h.hover_at(pos);
    h.event(Event::MouseWheel {
        source: egui::MouseWheelSource::Wheel,
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, 3.0),
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(30);
    assert!(back(&h) > 0, "the view is up in the scrollback");
    h.event(Event::Text("x".to_owned()));
    h.run_steps(2);
    assert_eq!(back(&h), 0, "typing shows the newest rows");
    assert_eq!(h.state().bytes, b"x");
}

#[test]
fn the_search_goes_to_older_matches_and_esc_gives_the_keyboard_back() {
    let mut h = tile("dip 1\r\ndip 2\r\nrise\r\n");
    let pos = cell(&h, 20, 3);
    click(&mut h, pos);
    h.key_press_modifiers(Modifiers::CTRL | Modifiers::SHIFT, Key::F);
    h.run_steps(3);
    assert!(h.query_by_label("Search the terminal").is_some());
    h.event(Event::Text("dip .".to_owned()));
    h.run_steps(3);
    assert_eq!(selected(&h).as_deref(), Some("dip 2"));
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(selected(&h).as_deref(), Some("dip 1"));
    h.key_press_modifiers(Modifiers::SHIFT, Key::Enter);
    h.run_steps(3);
    assert_eq!(selected(&h).as_deref(), Some("dip 2"));
    assert_eq!(
        h.state().bytes,
        b"",
        "the program hears nothing of a search"
    );
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_label("Search the terminal").is_none());
    h.event(Event::Text("x".to_owned()));
    h.run_steps(2);
    assert_eq!(h.state().bytes, b"x");
}

#[test]
fn a_click_on_a_link_comes_back_with_its_target() {
    let mut h = tile("https://a.example/b.\r\nsw:12 and\r\nsw:13 and\r\nsw:99 and");
    for row in 0..4 {
        let pos = cell(&h, 2, row);
        click(&mut h, pos);
        // The next click is on its own, no double click.
        h.run_steps(30);
    }
    let expected = [
        Target::Web("https://a.example/b".to_owned()),
        Target::App("12".to_owned()),
    ];
    assert_eq!(h.state().clicked, expected, "not the gone and the unknown");
}

/// What a program prints that takes every click and drag, then `text`.
fn taking_the_mouse(text: &str) -> String {
    format!("\x1b[?1002h\x1b[?1006h{text}")
}

#[test]
fn a_plain_click_on_a_chip_works_while_the_program_takes_the_mouse() {
    let mut h = tile(&taking_the_mouse("sw:12/the-dip and"));
    let pos = cell(&h, 6, 0);
    click(&mut h, pos);
    assert_eq!(h.state().clicked, [Target::App("12".to_owned())]);
    assert_eq!(h.state().bytes, b"", "the program hears nothing of it");
    let pos = cell(&h, 15, 0);
    click(&mut h, pos);
    assert_eq!(h.state().clicked.len(), 1, "beside the chip");
    assert_eq!(h.state().bytes, b"\x1b[<0;16;1M\x1b[<0;16;1m");
}

#[test]
fn only_a_link_the_app_gave_out_takes_a_click_from_the_program() {
    // A number the app does not know, as text and as a hyperlink of the program, and a web address.
    let marked = "\x1b]8;;scopewright:98\x1b\\Allow\x1b]8;;\x1b\\";
    let text = format!("sw:99/a-name\r\n{marked}\r\nhttps://a.example");
    let mut h = tile(&taking_the_mouse(&text));
    for row in 0..3 {
        let pos = cell(&h, 2, row);
        click(&mut h, pos);
        let row = row + 1;
        let expected = format!("\x1b[<0;3;{row}M\x1b[<0;3;{row}m");
        let bytes = std::mem::take(&mut h.state_mut().bytes);
        assert_eq!(String::from_utf8_lossy(&bytes), expected);
    }
    assert_eq!(h.state().clicked, []);
}

#[test]
fn a_drag_from_a_chip_and_the_wheel_over_it_are_the_programs() {
    let mut h = tile(&taking_the_mouse("sw:12/the-dip and"));
    let ends = (cell(&h, 2, 0), cell(&h, 16, 0));
    drag(&mut h, ends, Modifiers::NONE);
    let bytes = std::mem::take(&mut h.state_mut().bytes);
    let expected = "\x1b[<0;3;1M\x1b[<32;17;1M\x1b[<0;17;1m";
    assert_eq!(String::from_utf8_lossy(&bytes), expected);
    h.hover_at(ends.0);
    h.event(Event::PointerButton {
        pos: ends.0,
        button: PointerButton::Secondary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.step();
    let bytes = std::mem::take(&mut h.state_mut().bytes);
    assert_eq!(String::from_utf8_lossy(&bytes), "\x1b[<2;3;1M");
    h.event(Event::MouseWheel {
        source: egui::MouseWheelSource::Wheel,
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, 3.0),
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(30);
    assert!(h.state().bytes.starts_with(b"\x1b[<64;3;1M"));
    assert_eq!(h.state().clicked, []);
}

/// Text around every kind of chip: a whole name, a gone one, a lit one, one above another, a cut name, a number.
const CHIPS: &str = concat!(
    "The rail falls at sw:12/the-dip and is back.\r\n\r\n",
    "It was sw:13/the-rise before, now sw:14/brown-out\r\n",
    "goes on. Lanes: sw:15/the-supply-ra\r\n",
    "and in short    sw:12 sw:15 sw:14.\r\n",
);

/// A tile in `theme` that moves as an app does, where [`CHIPS`] came just now.
fn new_chips(theme: egui::Theme) -> Harness<'static, Tile> {
    let mut h = tile("");
    h.ctx.set_theme(theme);
    h.ctx
        .all_styles_mut(|style| style.animation_time = 1.0 / 12.0);
    h.run_steps(30);
    let _none = h.state().terminal.feed(CHIPS.as_bytes());
    h.run_steps(2);
    h
}

/// How long the window sleeps after the last frame.
fn sleeps_for(h: &Harness<'_, Tile>) -> Duration {
    h.output().viewport_output[&ViewportId::ROOT].repaint_delay
}

#[test]
fn a_chip_draws_frames_only_while_its_glow_changes() {
    let mut h = new_chips(egui::Theme::Dark);
    assert_eq!(sleeps_for(&h), Duration::ZERO, "a new chip glows");
    h.run_steps(120);
    assert_eq!(sleeps_for(&h), Duration::MAX, "at rest");

    // Without motion a new chip is at rest at once.
    let mut h = new_chips(egui::Theme::Dark);
    h.ctx.all_styles_mut(|style| style.animation_time = 0.0);
    h.run_steps(2);
    let _none = h.state().terminal.feed(b"sw:14");
    h.run_steps(3);
    assert_eq!(sleeps_for(&h), Duration::MAX, "less motion");
}

#[test]
fn chips_new_at_rest_and_under_the_pointer_in_both_themes() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [(egui::Theme::Dark, "dark"), (egui::Theme::Light, "light")] {
        let mut h = new_chips(theme);
        let mut picture = |h: &mut Harness<'_, Tile>, state: &str| {
            h.snapshot_options(
                format!("terminal_chip_{state}_{name}"),
                &SnapshotOptions::new().max_failed_pixels(40),
            );
            results.extend(h.take_snapshot_results());
        };
        picture(&mut h, "new");
        h.run_steps(120);
        picture(&mut h, "rest");
        let pos = cell(&h, 22, 0);
        h.hover_at(pos);
        h.run_steps(60);
        picture(&mut h, "pointed");
    }
}

#[test]
fn a_drag_over_a_link_does_not_open_it() {
    let mut h = tile("https://a.example/b");
    let ends = (cell(&h, 2, 0), cell(&h, 9, 0));
    drag(&mut h, ends, Modifiers::NONE);
    assert_eq!(h.state().clicked, []);
}

#[test]
fn the_card_shows_the_whole_address_before_a_click() {
    let address = format!("https://a.example/{}", "b".repeat(100));
    let mut h = tile(&address);
    let pos = cell(&h, 2, 0);
    h.hover_at(pos);
    h.run_steps(60);
    let under = LinkUse {
        target: Target::Web(address.clone()),
        is_clicked: false,
    };
    assert_eq!(h.state().link, Some(under));
    assert!(h.query_by_label(&address).is_some(), "the card has it all");
}

#[test]
fn a_click_opens_the_link_it_was_aimed_at_while_output_scrolls() {
    let mut h = tile("one\r\ntwo\r\nhttps://a.example\r\nhttps://b.example");
    let pos = cell(&h, 2, 2);
    h.hover_at(pos);
    h.drag_at(pos);
    h.step();
    // A line end in the last row moves the other address under the pointer.
    let _none = h.state().terminal.feed(b"\x1b[999;1H\n");
    h.run_steps(2);
    h.drop_at(pos);
    h.step();
    let aimed = Target::Web("https://a.example".to_owned());
    assert_eq!(h.state().clicked, [aimed]);
}

#[test]
fn a_tile_squeezed_flat_keeps_the_size_of_its_screen() {
    let mut h = tile("the rail dips at noon");
    let size = |h: &Harness<'_, Tile>| h.state().terminal.with(|terminal| terminal.size());
    let before = size(&h);
    h.set_size(vec2(24.0, 200.0));
    h.run_steps(10);
    assert_eq!(size(&h), before);
    h.set_size(vec2(300.0, 200.0));
    h.run_steps(10);
    assert!(
        size(&h).columns < before.columns,
        "it follows a usable size"
    );
}

#[test]
fn another_terminal_in_the_same_view_learns_its_colours() {
    let mut h = tile("one");
    let terminal = &h.state().terminal;
    let (size, access) = terminal.with(|terminal| (terminal.size(), terminal.access()));
    h.state_mut().terminal = SharedTerminal::new(size, access);
    h.run_steps(10);
    let said = h.state().terminal.feed(b"\x1b]11;?\x07");
    assert!(matches!(said.as_slice(), [Report::Answer(_)]), "{said:?}");
}

#[test]
fn a_program_stuck_in_an_update_gets_its_answer() {
    let mut h = tile("");
    let early = h.state().terminal.feed(b"\x1b[?2026h\x07\x1b[6n");
    assert_eq!(early, [], "the update is still open");
    h.run_steps(20);
    assert_eq!(h.state().bytes, b"\x1b[1;1R");
    assert_eq!(h.state().reports, [Report::Bell]);
}

#[test]
fn ctrl_c_for_the_program_shows_the_newest_rows() {
    let mut h = scrolled_back("");
    // What egui-winit makes of Ctrl+C.
    h.event_modifiers(Event::Copy, Modifiers::CTRL);
    h.run_steps(2);
    assert_eq!(h.state().bytes, b"\x03");
    assert_eq!(back(&h), 0);
}

#[test]
fn a_modifier_alone_leaves_the_view_in_the_scrollback() {
    let mut h = scrolled_back("\x1b[>8u");
    h.event_modifiers(
        Event::Key {
            key: Key::ShiftLeft,
            physical_key: Some(Key::ShiftLeft),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::SHIFT,
        },
        Modifiers::SHIFT,
    );
    h.run_steps(2);
    assert_ne!(h.state().bytes, b"", "the program hears the key");
    assert_eq!(back(&h), 5);
}

#[test]
fn a_program_in_a_hidden_tab_hears_once_that_the_keyboard_went() {
    let mut h = tile("\x1b[?1004h");
    let pos = cell(&h, 2, 2);
    click(&mut h, pos);
    h.run_steps(2);
    h.state_mut().bytes.clear();
    h.state_mut().is_hidden = true;
    h.run_steps(3);
    assert_eq!(h.state().bytes, b"\x1b[O");
}

#[test]
fn a_terminal_takes_no_more_than_its_space() {
    let space = vec2(400.0, 200.0);
    let terminal = SharedTerminal::new(Size::CONSOLE, Access::PROGRAM);
    let view = TerminalView::new("tile");
    let mut h = Harness::builder().with_size(space).build_ui_state(
        |ui, (terminal, view, taken): &mut (SharedTerminal, TerminalView, egui::Vec2)| {
            ui.allocate_ui(vec2(300.0, 100.0), |ui| {
                view.show(ui, terminal, &Names);
                *taken = ui.min_size();
            });
        },
        (terminal, view, egui::Vec2::ZERO),
    );
    h.run_steps(3);
    let taken = h.state().2;
    assert!(taken.x <= 300.0 && taken.y <= 100.0, "it took {taken}");
}

#[test]
fn a_moved_terminal_is_drawn_with_the_letters_of_its_new_window() {
    const TEXT: &str =
        "\x1b[1mbold\x1b[0m \x1b[3mitalic\x1b[0m \x1b[32mgreen\x1b[0m\r\nThe quick brown fox";
    let space = vec2(500.0, 200.0);
    // Its atlas has these letters at other places than the next window's.
    let mut first = tile("zyxwvutsrqponmlkjihgfedcba\r\n");
    let _none = first.state().terminal.feed(b"\x1b[2J\x1b[H");
    let _none = first.state().terminal.feed(TEXT.as_bytes());
    first.run_steps(2);
    first.render().expect("the first window is drawn");
    let moved = taken(first);
    let fresh = Tile::new(moved.terminal.clone());

    // A window with a thread of its own, as on Wayland.
    let picture = |tile: Tile| {
        let draw = std::thread::spawn(move || {
            let mut h = window(tile, space);
            h.run_steps(3);
            h.render().expect("the window is drawn")
        });
        draw.join().expect("the window's thread ends")
    };
    let (moved, fresh) = (picture(moved), picture(fresh));
    // A letter at another place of the atlas may round to the next level.
    let is_same = |(a, b): (&u8, &u8)| a.abs_diff(*b) <= 1;
    assert!(
        moved.len() == fresh.len() && moved.iter().zip(fresh.iter()).all(is_same),
        "the moved view draws the same picture as one that was never elsewhere"
    );
}

#[test]
fn a_moved_terminal_takes_the_size_of_its_new_window_at_once() {
    let mut first = tile("the rail dips");
    // The first window has been open for a while, the next one's clock starts at 0.
    first.run_steps(300);
    first.set_size(vec2(400.0, 200.0));
    first.run_steps(2);
    let before = size(first.state());
    let mut second = window(taken(first), vec2(700.0, 300.0));
    second.run_steps(2);
    let after = size(second.state());
    assert!(
        after.columns > before.columns && after.rows > before.rows,
        "{before:?} became {after:?}"
    );
}

#[test]
fn a_moved_terminal_keeps_its_place_and_selection() {
    let mut first = scrolled_back("");
    let ends = (cell(&first, 0, 1), cell(&first, 3, 1));
    drag(&mut first, ends, Modifiers::NONE);
    let text = selected(&first);
    assert!(text.is_some(), "something is selected");
    let mut second = window(taken(first), vec2(500.0, 200.0));
    second.run_steps(3);
    assert_eq!(back(&second), 5, "its place in the scrollback");
    assert_eq!(selected(&second), text, "its selection");
}

#[test]
fn the_program_hears_what_a_move_lets_go_of() {
    // The program asks for the mouse and for the keyboard's focus.
    let mut first = tile("\x1b[?1000h\x1b[?1006h\x1b[?1004h");
    let pos = cell(&first, 4, 0);
    click(&mut first, pos);
    first.run_steps(2);
    // The button is down while the tile goes.
    first.hover_at(pos);
    first.drag_at(pos);
    first.step();
    first.state_mut().bytes.clear();
    let mut second = window(taken(first), vec2(500.0, 200.0));
    second.run_steps(2);
    let bytes = String::from_utf8_lossy(&second.state().bytes).into_owned();
    assert!(
        bytes.contains("\x1b[<0;5;1m"),
        "the button is up: {bytes:?}"
    );
    assert!(bytes.contains("\x1b[O"), "the keyboard is gone: {bytes:?}");

    second.state_mut().bytes.clear();
    let pos = cell(&second, 4, 0);
    click(&mut second, pos);
    second.event(Event::Text("x".to_owned()));
    second.run_steps(2);
    let bytes = String::from_utf8_lossy(&second.state().bytes).into_owned();
    assert!(bytes.contains("\x1b[I"), "a click gives it back: {bytes:?}");
    assert!(bytes.ends_with('x'), "and keys arrive: {bytes:?}");
}

/// A line of a starship prompt, then `eza --icons -l`, then a powerline prompt: what a shell with a Nerd Font prints.
const SYMBOLS: &str = concat!(
    "\x1b[1;36mterm-fonts\x1b[0m on \x1b[1;35m\u{e0a0} main\x1b[0m is \x1b[1;33m\u{f03d7} v0.82\x1b[0m via \x1b[1;31m\u{e7a8} v1.92\x1b[0m\r\n",
    "\x1b[1;32m❯\x1b[0m eza --icons\r\n",
    "\x1b[34m\u{f115} src\x1b[0m  \x1b[33m\u{e7a8} lib.rs\x1b[0m  \u{f48a} README.md  \u{e615} Cargo.toml  \u{f023} Cargo.lock\r\n",
    "\u{f024b}x\u{f115}x\u{e7a8}x\u{f0f6}\u{f0f6}x \x1b[7m\u{f115} inverse\x1b[0m \x1b[3m\u{f115} italic\x1b[0m\r\n",
    "\x1b[44;30m \u{f31b} \x1b[0;34;42m\u{e0b0}\x1b[30m ~/git \x1b[0;32;43m\u{e0b0}\x1b[30m \u{e0a0} main \x1b[0;33m\u{e0b0}\x1b[0m ",
    "\x1b[35m\u{e0b6}\x1b[45;30mround\x1b[0;35m\u{e0b4}\x1b[0m a\u{e0b1}b\u{e0b3}c\u{e0b5}d\u{e0b7}e\r\n",
    "\x1b[31m\u{e0b8}\u{e0b9}\u{e0ba}\u{e0bb}\u{e0bc}\u{e0bd}\u{e0be}\u{e0bf}\x1b[0m \x1b[33m█\u{e0c0} \u{e0c2}█\u{e0c8}█\u{e0cc}█\u{e0d2}\u{e0d4}\x1b[0m ",
    "\u{23fb} \u{23fe} \u{2b58} \u{276c}\u{276d} ⣀⣤⣶⣿ ├─┤ ╭╮ \u{1fb00}\u{1fb0f}\u{1fb1c}\u{1fb3b}\r\n",
    "🦀 🐍 🚀 ✨ 📦 🔥 ✅ ❌ ⚡ ☕ 🐳 💎 🎉 🌐 🔒 ⚠️ ❄️ ✔ ✖ ➜ λ ★\r\n",
    "⎿ ✘ ✗ ✻ ✽ ✶ ✢ ⬢ ⏺ 🦕 🩹 🤖 🛠️ 🥳\r\n",
);

/// A window with `text` in a terminal, at `scale` pixels per point.
fn printed(text: &str, scale: f32) -> Harness<'static, Tile> {
    let terminal = SharedTerminal::new(Size::CONSOLE, Access::PROGRAM);
    let space = vec2(560.0, 180.0);
    let mut h = window_at(Tile::new(terminal), space, scale);
    h.run_steps(10);
    let _none = h.state().terminal.feed(text.as_bytes());
    h.run_steps(5);
    h
}

#[test]
fn nerd_font_symbols_look_right_at_both_scales() {
    let mut results = SnapshotResults::new();
    for (scale, name) in [(1.0, "1x"), (2.0, "2x")] {
        let mut h = printed(SYMBOLS, scale);
        h.snapshot_options(
            format!("terminal_symbols_{name}"),
            &SnapshotOptions::new().max_failed_pixels(40),
        );
        results.extend(h.take_snapshot_results());
    }
}
