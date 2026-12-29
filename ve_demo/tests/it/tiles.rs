//! The tiles page's widgets (WID-24): the frame rate each shows, the load whose ui sleeps, and the 3D board that moves
//! to another OS window (embedded here) with its picture, camera and selection.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui::{Id, Key, Modifiers, ViewportId, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use egui_kittest::wgpu::{create_render_state, default_wgpu_setup};
use ve_app::prelude::{Context, Height, Size, Status, Widget};
use ve_app::{Layout, Shell};
use ve_basics::actions::{Action, Fired};
use ve_demo::pages::tiles::{Board, Load, SLEEP_MAX_MS, Terminal, Wave};
use ve_view3d::{Item, ViewPreset};

use crate::host::Host;
use crate::shell::fixed;

/// `widget` alone, its frames `dt_s` apart.
fn alone<W: Widget + 'static>(mut widget: W, dt_s: f32) -> Harness<'static, W> {
    let cx = Context::new(Box::new(()));
    widget.init(&cx);
    Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(400.0, 400.0))
        .with_step_dt(dt_s)
        .build_ui_state(
            move |ui, w: &mut W| {
                w.ui_sized(ui, &cx, Id::unique("widget"), Size::Nom, Height::Nom);
            },
            widget,
        )
}

fn rate<W>(h: &Harness<'_, W>) -> String {
    h.get_by_label("frame rate").value().unwrap_or_default()
}

fn json(widget: &dyn Widget) -> serde_json::Value {
    serde_json::to_value(widget).expect("a widget is saved as JSON")
}

#[test]
fn each_widget_shows_the_rate_of_its_window() {
    fn check<W: Widget + 'static>(widget: W) {
        let name = widget.base_title();
        let mut h = alone(widget, 0.1);
        h.run_steps(5);
        assert!(rate(&h).contains("10"), "{name}: {}", rate(&h));
    }
    check(Load::default());
    check(Wave::default());
    check(Board::default());
    check(Terminal::default());
}

#[test]
fn a_window_that_only_reacts_shows_no_rate() {
    let mut h = alone(Load::default(), 3.0);
    h.run_steps(3);
    let rate = rate(&h);
    assert!(!rate.contains(|c: char| c.is_ascii_digit()), "{rate}");
}

#[test]
fn a_window_at_rest_stops_drawing_and_shows_no_rate() {
    const FRAME_S: f32 = 1.0 / 60.0;
    let mut h = alone(Load::default(), FRAME_S);
    h.run_steps(5);
    let delay = |h: &Harness<'_, Load>| h.output().viewport_output[&ViewportId::ROOT].repaint_delay;
    // each frame comes when the last one asked for it, as in a real window
    let mut now_s = h.ctx.input(|i| i.time);
    for _ in 0..60 {
        if delay(&h) == Duration::MAX {
            break;
        }
        now_s += delay(&h).as_secs_f64().max(f64::from(FRAME_S));
        h.input_mut().time = Some(now_s);
        h.step();
    }
    assert_eq!(delay(&h), Duration::MAX, "it rests");
    let rate = rate(&h);
    assert!(!rate.contains(|c: char| c.is_ascii_digit()), "{rate}");
}

#[test]
fn a_moved_widget_counts_its_new_window_from_the_start() {
    fn check<W: Widget + 'static>(widget: W) {
        let name = widget.base_title();
        let mut h = alone(widget, 0.1);
        h.run_steps(5);
        assert!(rate(&h).contains("10"), "{name}: {}", rate(&h));
        h.state_mut().moved(&egui::Context::default());
        h.step();
        let rate = rate(&h);
        assert!(
            !rate.contains(|c: char| c.is_ascii_digit()),
            "{name}: {rate}"
        );
    }
    check(Load::default());
    check(Wave::default());
    check(Board::default());
    check(Terminal::default());
}

#[test]
fn the_loads_ui_sleeps_and_its_window_draws_on() {
    let mut slow = Load::default();
    slow.sleep_ms = SLEEP_MAX_MS;
    let mut h = alone(slow, 3.0);
    let began = Instant::now();
    h.step();
    assert!(began.elapsed() >= Duration::from_millis(SLEEP_MAX_MS));
    let delay = |h: &Harness<'_, Load>| h.output().viewport_output[&ViewportId::ROOT].repaint_delay;
    assert_eq!(delay(&h), Duration::ZERO);

    h.state_mut().sleep_ms = 0;
    h.run_steps(3);
    assert!(delay(&h) > Duration::ZERO, "an idle load rests");
}

#[test]
fn a_saved_sleep_over_the_limit_is_cut() {
    let mut slow = Load::default();
    slow.sleep_ms = u64::MAX;
    let h = alone(slow, 0.1);
    assert_eq!(h.state().sleep_ms, SLEEP_MAX_MS);
}

#[test]
fn the_slider_sets_the_sleep_and_it_is_saved() {
    let mut h = alone(Load::default(), 0.1);
    h.get_by_role_and_label(Role::Slider, "Sleep").focus();
    h.step();
    h.key_press(egui::Key::ArrowRight);
    h.run_steps(2);
    assert_eq!(h.state().sleep_ms, 10);
    let (status, why) = h.state().frame_spec().led.expect("an LED");
    assert_eq!(status, Status::Warn);
    assert!(why.contains("sleeps 10 ms"), "{why}");
    assert_eq!(json(h.state())["sleep_ms"], 10);
}

#[test]
fn a_load_saved_before_it_could_sleep_opens() {
    let saved = r#"{"type":"Load","load":0.25}"#;
    let load: Box<dyn Widget> = serde_json::from_str(saved).expect("opens");
    assert_eq!(json(&*load)["load"], 0.25);
    assert_eq!(json(&*load)["sleep_ms"], 0);
}

#[test]
fn the_board_keeps_its_view_over_a_move_and_a_restart() {
    let mut h = alone(Board::default(), 0.1);
    h.state_mut().view.view(ViewPreset::Top);
    h.run_steps(2);
    let picked = Item::Face { mesh: 0, face: 0 };
    h.state_mut().view.selection.push(picked);
    let camera = h.state().view.camera;
    let triangles = h.state().view.scene().triangle_count();
    assert!(triangles > 0);

    let other = egui::Context::default();
    h.state_mut().moved(&other);
    h.run_steps(2);
    let view = &h.state().view;
    assert_eq!(view.camera, camera);
    assert_eq!(view.selection, [picked]);
    assert_eq!(view.scene().triangle_count(), triangles);

    let saved = json(h.state());
    let mut again: Box<dyn Widget> = serde_json::from_value(saved.clone()).expect("opens");
    again.init(&Context::new(Box::new(())));
    assert_eq!(json(&*again)["camera"], saved["camera"]);
    let again: Board = serde_json::from_value(saved).expect("opens");
    let h = alone(again, 0.1);
    assert_eq!(h.state().view.camera, camera, "the view starts with it");
}

#[test]
fn a_moved_board_leaves_the_gpu_of_its_last_window() {
    let gpu = create_render_state(
        default_wgpu_setup(),
        eframe::egui_wgpu::RendererOptions::PREDICTABLE,
    );
    let led = |board: &Board| board.frame_spec().led.map(|(status, _)| status);
    let mut board = Board::default();
    board.view.moved(Some(&gpu));
    assert_eq!(led(&board), Some(Status::Good));
    // a window without a GPU
    board.moved(&egui::Context::default());
    assert_eq!(led(&board), Some(Status::Warn));
}

/// The LED of the board that is drawn, `None` without one. For a board in another window the main one is asked first about
/// its copy, which has no GPU; the board itself comes last.
fn board_led(h: &mut Harness<'_, Host<Shell>>) -> Option<Status> {
    let seen: Arc<Mutex<Vec<Status>>> = Arc::default();
    let sink = Arc::clone(&seen);
    h.state().app_mut().retain(move |w, _| {
        if w.base_title() == "Board" {
            let led = w.frame_spec().led.map(|(status, _)| status);
            sink.lock().expect("not poisoned").extend(led);
        }
        true
    });
    h.run_steps(2);
    let seen = seen.lock().expect("not poisoned");
    seen.last().copied()
}

/// A shell with only the widget of `make` open.
fn shell_of<W: Widget + 'static>(make: fn() -> W) -> Harness<'static, Host<Shell>> {
    shell_in(vec2(1100.0, 700.0), [], make)
}

/// The same in a window of `size`, with the app's `actions`.
fn shell_in<W: Widget + 'static, const N: usize>(
    size: egui::Vec2,
    actions: [Action; N],
    make: fn() -> W,
) -> Harness<'static, Host<Shell>> {
    let mut h = Harness::builder()
        .with_size(size)
        // the default renderer gives eframe no GPU
        .wgpu()
        .build_eframe(move |cc| {
            Host::new(cc, move |window| {
                let options = fixed()
                    .actions(actions)
                    .default_layout(move || Layout::Widget(Box::new(make())));
                Shell::in_window(window, Context::new(Box::new(())), options)
            })
        });
    h.run_steps(4);
    h
}

/// The screen of the only terminal; its tab has the same label, but no value.
fn screen<'h>(h: &'h Harness<'_, Host<Shell>>) -> egui_kittest::Node<'h> {
    let found = h.query_all_by_label("Terminal");
    let mut screens = found.filter(|node| node.value().is_some());
    screens.next().expect("the terminal's screen")
}

/// Gives the only widget an OS window of its own, with its menu.
fn pop_out(h: &mut Harness<'_, Host<Shell>>) {
    let menu = h.query_all_by_label("☰").last().expect("the widget's menu");
    menu.click();
    h.run_steps(4);
    h.get_by_label("Own OS window").click();
    h.run_steps(4);
}

#[test]
fn the_terminal_fills_its_tile_at_every_size() {
    let _english = crate::LANGUAGE.lock();
    let mut h = shell_in(vec2(1100.0, 700.0), [], Terminal::default);
    // Down to a tile that is lower than its least height, and back.
    for size in [vec2(460.0, 700.0), vec2(460.0, 220.0), vec2(460.0, 700.0)] {
        h.set_size(size);
        h.run_steps(8);
        let rect = screen(&h).rect();
        assert!(rect.width() > 380.0, "as wide as {size}: {rect}");
        if size.y > 300.0 {
            let is_whole = rect.height() > 400.0 && rect.bottom() <= size.y;
            assert!(is_whole, "as high as {size}: {rect}");
            let warning = h.query_by_label("overflow warning");
            assert!(warning.is_none(), "it fits into {size}: {rect}");
        }
    }
}

#[test]
fn the_terminal_goes_on_in_a_window_of_its_own() {
    let _english = crate::LANGUAGE.lock();
    let mut h = shell_of(Terminal::default);
    let typed = |h: &mut Harness<'_, Host<Shell>>, text: &str| {
        screen(h).click();
        h.run_steps(3);
        h.event(egui::Event::Text(text.to_owned()));
        h.run_steps(3);
    };
    typed(&mut h, "one");
    h.get_by_label("typed: one");
    pop_out(&mut h);
    let text = screen(&h).value().unwrap_or_default();
    assert!(text.contains("The rail falls at"), "{text}");
    typed(&mut h, "two");
    h.get_by_label("typed: onetwo");
}

/// The colours of the picture just inside each corner of the terminal's screen: no cell of the recorded text has a
/// ground of its own there, and the lower right one is past the last whole cell.
fn ground(h: &mut Harness<'_, Host<Shell>>) -> [egui::Color32; 2] {
    let screen = screen(h).rect().shrink(1.5);
    let picture = h.render().expect("the window is drawn");
    [screen.right_top(), screen.right_bottom()].map(|at| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a place in the picture"
        )]
        let pixel = picture.get_pixel(at.x as u32, at.y as u32);
        egui::Color32::from_rgb(pixel[0], pixel[1], pixel[2])
    })
}

#[test]
fn a_terminal_has_the_same_ground_in_a_tile_floating_and_in_a_window() {
    let _english = crate::LANGUAGE.lock();
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        for way in [None, Some("Pop out as a window"), Some("Own OS window")] {
            let mut h = shell_of(Terminal::default);
            h.ctx.set_theme(theme);
            h.run_steps(4);
            if let Some(way) = way {
                let menu = h.query_all_by_label("☰").last().expect("the widget's menu");
                menu.click();
                h.run_steps(4);
                h.get_by_label(way).click();
                h.run_steps(8);
            }
            assert_eq!(h.ctx.theme(), theme);
            let expected = ve_theme::Tokens::of(&h.ctx, theme).colors.bg;
            assert_eq!(ground(&mut h), [expected; 2], "{way:?} in {theme:?}");
        }
    }
}

#[test]
fn a_focused_terminal_gets_its_keys_before_the_apps_actions() {
    /// Ctrl as Linux and Windows send it.
    const CTRL: Modifiers = Modifiers::CTRL.plus(Modifiers::COMMAND);
    let _english = crate::LANGUAGE.lock();
    let actions = [
        Action::new("test.open", "Open").keys(&["Ctrl+O"]),
        Action::new("test.bold", "Bold").keys(&["Ctrl+B"]),
        Action::new("test.first", "First tab").keys(&["Ctrl+1"]),
    ];
    let mut h = shell_in(vec2(1100.0, 700.0), actions, Terminal::default);
    let seen = Arc::new(Mutex::new(Vec::new()));
    for id in ["test.open", "test.bold", "test.first"] {
        let seen = Arc::clone(&seen);
        let note = move |_: &Fired| seen.lock().expect("not poisoned").push(id);
        let mut shell = h.state().app_mut();
        shell.actions_mut().on(id, note);
    }
    let fired = |h: &mut Harness<'_, Host<Shell>>| {
        h.run_steps(3);
        std::mem::take(&mut *seen.lock().expect("not poisoned"))
    };
    let bound = |h: &Harness<'_, Host<Shell>>| {
        for key in [Key::O, Key::B, Key::Num1] {
            h.key_press_modifiers(CTRL, key);
        }
    };
    bound(&h);
    assert_eq!(fired(&mut h), ["test.open", "test.bold", "test.first"]);

    screen(&h).click();
    h.run_steps(3);
    bound(&h);
    // The menu bar's own keys.
    h.key_press(Key::F10);
    h.key_press_modifiers(Modifiers::ALT, Key::F);
    assert!(fired(&mut h).is_empty());
    h.get_by_label(r"typed: \u{f}\u{2}1\u{1b}[21~\u{1b}f");

    // As a US keyboard has it.
    let held = CTRL | Modifiers::SHIFT;
    for pressed in [true, false] {
        let event = egui::Event::Key {
            key: Key::Exclamationmark,
            physical_key: Some(Key::Num1),
            pressed,
            repeat: false,
            modifiers: held,
        };
        h.event_modifiers(event, held);
    }
    assert_eq!(fired(&mut h), ["test.first"]);
    h.get_by_label(r"typed: \u{f}\u{2}1\u{1b}[21~\u{1b}f");
}

#[test]
fn the_board_is_drawn_by_the_gpu_in_every_window() {
    let _english = crate::LANGUAGE.lock();
    let mut h = shell_of(Board::default);
    assert_eq!(board_led(&mut h), Some(Status::Good), "in the main window");
    pop_out(&mut h);
    assert_eq!(board_led(&mut h), Some(Status::Good), "in its own window");
    h.get_by_label("frame rate");
}
