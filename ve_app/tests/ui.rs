//! Headless UI tests of the shell through egui_kittest, on the demo's widgets and options.
//!
//! The pointer and AccessKit queries check the top bar's menus, the app menu (About and the build badge, BAS-4),
//! the open-widget menu, the quit dialog and the widgets' frames (pop out and back, another OS window, another
//! machine); the demo shell is rendered through wgpu and pixel-compared against `tests/snapshots/shell.png`.
//! The chrome on a single-view app is in `ui/chrome.rs`. After an intended visual change:
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_app --test ui` and commit the PNGs.
//! The frame recording (WID-11) runs on a hand-moved clock, so every time it reports is exact.

#[path = "../examples/shell_demo/main.rs"]
mod demo;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_app::{Shell, ShellOptions};
use ve_basics::BuildInfo;
use ve_basics::perf::{
    Breakdown, BudgetSource, ManualClock, Recorder, RingRecorder, ScopeKind, Settings,
};
use ve_widget::context::Context;

/// The shell's chrome on the slots demo, a single-view app (CHR-11).
#[path = "ui/chrome.rs"]
mod chrome;

/// The app's views and the default layout (WID-12, WID-13).
#[path = "ui/views.rs"]
mod views;

/// The owner bands on the views' tabs (CHR-64).
#[path = "ui/owners.rs"]
mod owners;

/// The LED on a tile's tab (WID-14).
#[path = "ui/led.rs"]
mod led;

/// An arrangement taken from one shell and applied to another.
#[path = "ui/arrange.rs"]
mod arrange;

/// A widget opened beside the open tiles (WID-22).
#[path = "ui/beside.rs"]
mod beside;

/// A layout per owner, such as a project (WID-20).
#[path = "ui/desks.rs"]
mod desks;

/// The tiles read and set whole (WID-27).
#[path = "ui/grid.rs"]
mod grid;

/// Tab bars that hold widgets only (WID-18).
#[path = "ui/nest.rs"]
mod nest;

/// Pages with tiles of their own (WID-15).
#[path = "ui/pages.rs"]
mod pages;

#[path = "ui/pictures.rs"]
mod pictures;

/// A saved layout that does not read whole (WID-28).
#[path = "ui/restore.rs"]
mod restore;

/// Two scoped shells, one in a viewport of its own (CHR-39).
#[path = "ui/scope.rs"]
mod scope;

/// The tab shown before, when the open one leaves (WID-29).
#[path = "ui/shown.rs"]
mod shown;

/// The other OS windows as apps of their own (WID-24).
#[path = "ui/windows.rs"]
mod windows;

/// Demo options with a fixed build info, so the snapshot doesn't change with every commit.
fn options() -> ShellOptions {
    fixed(demo::options())
}

/// `options` made the same on every machine and run: a fixed build, the brand colours whatever the desktop
/// theme, no window controls whatever the desktop, and the frame readout on a clock that does not move.
fn fixed(mut options: ShellOptions) -> ShellOptions {
    options.shell.build_info = BuildInfo {
        name: "shell_demo",
        version: "1.2.3",
        git_sha: "abc1234",
        build_time: "8 Oct 2026 12:00",
        debug: false,
        commit_unix: None,
    };
    options.shell.desktop_theme = None;
    // Neither the desktop's Hyprland nor the machine's memory pressure decides a test.
    options.shell.resume.hyprland = false;
    options.shell.resume.pressure = None;
    // Nor the process's faults and swap, nor a prefetch of its memory (CHR-32).
    options.shell.resume_guard = Some(
        ve_app::ve_shell::ResumeGuard::new(options.shell.resume)
            .with_probe(Box::new(ve_os::resume::FakeProbe::new()))
            .with_prefetcher(ve_os::resume::Prefetcher::fake().0),
    );
    let rec =
        RingRecorder::with_clock(Settings::default(), ManualClock::new()).expect("valid settings");
    options
        .desktop(ve_theme::topbar::Desktop::Tiling)
        .recorder(Recorder::new(rec))
}

/// A synthetic omarchy theme (Tokyo Night's colours) in a temp folder; the folder's path for cleanup.
#[allow(clippy::disallowed_methods, reason = "a native test on a temp folder")]
fn tokyo_night(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ve_app_theme_{name}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("colors.toml");
    std::fs::write(
        &file,
        "mode = \"dark\"\naccent = \"#7aa2f7\"\nselection = \"#292e42\"\nbackground = \"#1a1b26\"\n\
         lighter_background = \"#24283b\"\nforeground = \"#a9b1d6\"\ndark_foreground = \"#565f89\"\n",
    )
    .unwrap();
    file
}

fn harness(options: ShellOptions) -> Harness<'static, Shell> {
    let mut h = Harness::builder()
        .with_size(vec2(1100.0, 500.0))
        .build_eframe(|cc| Shell::new(cc, Context::new(Box::new(())), options));
    h.run();
    h
}

/// A press and a release a frame apart at `p`: the top bar's menus act on the pointer, as a person clicks.
fn pclick<S>(h: &mut Harness<'_, S>, p: Pos2) {
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.event(Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.step();
    h.run();
}

/// The centre of the first button labelled `label`.
fn button<S>(h: &Harness<'_, S>, label: &str) -> Option<Pos2> {
    h.query_all_by_label(label)
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .map(|n| n.rect().center())
}

/// Click the button labelled `label` with the pointer.
fn click<S>(h: &mut Harness<'_, S>, label: &str) {
    let p = button(h, label).unwrap_or_else(|| panic!("no button {label}"));
    pclick(h, p);
}

/// Hover the menu entry `label`, opening its submenu.
fn hover<S>(h: &mut Harness<'_, S>, label: &str) {
    let p = button(h, label).unwrap_or_else(|| panic!("no entry {label}"));
    h.hover_at(p);
    h.run();
}

/// The top bar's menus: the shell's own actions (CHR-11).
#[test]
fn menus_have_their_entries() {
    let mut h = harness(options());
    for (menu, entries) in [
        ("File", &["Settings…", "Quit"][..]),
        (
            "View",
            &["Open widget", "Left panel", "Dark theme", "Reset layout"],
        ),
        ("Windows", &["Debug", "Center on screen"]),
        ("Help", &["About", "Reset UI memory"]),
    ] {
        click(&mut h, menu);
        for entry in entries {
            assert!(button(&h, entry).is_some(), "menu {menu} must have {entry}");
        }
        h.key_press(egui::Key::Escape);
        h.run();
    }
    assert!(
        button(&h, "Right panel").is_none(),
        "no right panel, no entry"
    );
}

/// BAS-4: *Help → About* shows the app menu: name, description, build.
#[test]
fn help_shows_name_description_and_build() {
    let mut h = harness(options());
    click(&mut h, "Help");
    click(&mut h, "About");
    h.get_by_label("The vhrd_egui application shell with two demo widgets.");
    h.get_by_label("abc1234");
    h.get_by_label("8 Oct 2026 12:00");
}

/// *View → Open widget* by the widgets' group paths.
fn open_level(h: &mut Harness<'_, Shell>) {
    click(h, "View");
    hover(h, "Open widget");
    hover(h, "inputs");
    hover(h, "analog");
    click(h, "Level");
}

/// BAS-4: the top bar's build badge opens the app menu; a confirmed reset brings back the default layout, also
/// from *Help → About*.
#[test]
fn reset_storage_from_the_badge_brings_back_the_defaults() {
    let mut h = harness(options());
    open_level(&mut h);
    assert_eq!(h.state().widgets().count(), 3);

    click(&mut h, ve_basics::BADGE_HOVER);
    h.get_by_label("Reset storage to defaults…").click();
    h.run();
    h.get_by_label("Cancel").click();
    h.run();
    assert_eq!(h.state().widgets().count(), 3, "Cancel keeps the layout");

    click(&mut h, "Help");
    click(&mut h, "About");
    h.get_by_label("Reset storage to defaults…").click();
    h.run();
    h.get_by_label("Reset").click();
    h.run();
    assert_eq!(h.state().widgets().count(), 2, "the default widgets again");
}

#[test]
fn open_widget_menu_follows_group_paths() {
    let mut h = harness(options());
    assert_eq!(h.state().widgets().count(), 2);
    open_level(&mut h);
    assert_eq!(h.state().widgets().count(), 3);
    assert_eq!(
        h.query_all_by_label("Level 0.0").count(),
        2,
        "two Level tabs"
    );
}

#[test]
fn quit_asks_only_when_a_widget_is_busy() {
    let mut h = harness(options());
    click(&mut h, "File");
    click(&mut h, "Quit");
    assert!(h.query_by_label("Quit Shell demo?").is_none());

    h.get_by_label("Level 0.0").click(); // the Level tab
    h.run();
    h.get_by_label("Busy").click();
    h.run();
    click(&mut h, "File");
    click(&mut h, "Quit");
    h.get_by_label("Quit Shell demo?");
    h.get_by_label("• Level 0.0");
    h.get_by_label("Cancel").click();
    h.run();
    assert!(h.query_by_label("Quit Shell demo?").is_none());
}

/// eframe storage in memory.
#[derive(Default)]
pub(crate) struct MemStorage(HashMap<String, String>);

impl eframe::Storage for MemStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

fn restored(storage: &'static MemStorage, options: ShellOptions) -> Harness<'static, Shell> {
    Harness::builder().build_eframe(|cc| {
        cc.storage = Some(storage);
        Shell::new(cc, Context::new(Box::new(())), options)
    })
}

#[test]
fn layout_is_saved_and_restored_with_version_guard() {
    let mut h = harness(options());
    h.state_mut()
        .open_widget(Box::new(demo::widgets::Note::default()));
    let mut storage = MemStorage::default();
    eframe::App::save(h.state_mut(), &mut storage);
    let storage: &'static MemStorage = Box::leak(Box::new(storage));

    let h = restored(storage, options());
    assert_eq!(h.state().widgets().count(), 3, "same layout after restart");

    let h = restored(storage, options().layout_version(1));
    assert_eq!(
        h.state().widgets().count(),
        2,
        "without a step of the app a raised version starts with fresh tiles"
    );

    let h = restored(storage, options().persist(false));
    assert_eq!(h.state().widgets().count(), 2, "persist off ignores saves");
}

/// Open the ☰ menu of the widget in view (the lowest ☰) and pick `path`.
fn pick(h: &mut Harness<'_, Shell>, path: &[&str]) {
    let menu = h
        .query_all_by_label("☰")
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("a widget menu");
    menu.click();
    h.run();
    for entry in path {
        h.get_by_label(entry).click();
        h.run();
    }
}

/// Type into the Note widget's text field.
fn type_note(h: &mut Harness<'_, Shell>, text: &str) {
    let field = h.get_by_role(egui::accesskit::Role::TextInput);
    field.focus();
    field.type_text(text);
    h.run();
}

fn placements(h: &Harness<'_, Shell>) -> Vec<(u32, bool)> {
    let frames = h.state().frames();
    frames
        .map(|f| (f.placement.viewport.0, f.placement.floating))
        .collect()
}

/// A widget's menu pops it out of the tiles as a floating window and puts it back; it stays the same widget.
#[test]
fn widget_pops_out_of_the_tiles_and_back() {
    let mut h = harness(options());
    type_note(&mut h, "hi");
    pick(&mut h, &["Pop out as a window"]);
    assert_eq!(placements(&h), [(0, true), (0, false)]);
    h.run();
    // floating, it shows its own title; the tab is gone and the other widget took the tiles
    assert_eq!(h.query_all_by_label("Note").count(), 1);
    assert!(
        h.query_by_label("0 edits since start").is_none(),
        "transient state (the edit count) survives the move"
    );
    h.get_by_label("Busy");
    // the ☰ in the floating widget's own header row
    let row = h.get_by_label("Note").rect().center().y;
    let menu = h
        .query_all_by_label("☰")
        .min_by(|a, b| {
            let d = |n: &egui_kittest::Node<'_>| (n.rect().center().y - row).abs();
            d(a).total_cmp(&d(b))
        })
        .expect("the floating widget's menu");
    menu.click();
    h.run();
    h.get_by_label("Back into the grid").click();
    h.run();
    assert_eq!(placements(&h), [(0, false), (0, false)]);
    h.run();
    assert_eq!(h.state().widgets().count(), 2);
}

/// WID-14: a widget in a tile takes one row of chrome. Its tab holds the LED and the title, the same row its
/// ⓘ, size switches and ☰; the body starts under that row, and the switches there act on the widget's frame.
#[test]
fn a_tiled_widget_has_one_row_of_chrome() {
    let mut h = harness(options());
    h.get_by_label("Level 0.0").click();
    h.run();
    let bar = h.get_by_label("Level 0.0").rect();
    let in_bar = |label: &str| {
        let r = h.get_by_label(label).rect();
        assert!(
            bar.y_range().contains(r.center().y),
            "{label} at {r:?} is not in the tab bar {bar:?}"
        );
    };
    for label in ["status: idle", "info", "width: auto", "height: auto", "☰"] {
        in_bar(label);
    }
    assert_eq!(
        h.query_all_by_label("☰").count(),
        1,
        "one ☰: the active widget's"
    );
    let body = h.get_by_label("Busy").rect();
    assert!(
        body.top() >= bar.bottom(),
        "the body {body:?} starts under the bar {bar:?}"
    );
    h.get_by_label("width: auto").click();
    h.run();
    let sizes: Vec<_> = h.state().frames().map(|f| f.size).collect();
    assert!(
        sizes.contains(&ve_frame::SizeMode::Min),
        "the switch in the bar set the frame's width: {sizes:?}"
    );
}

/// Another OS window has tiles of its own; the layout with it survives a restart.
#[test]
fn widget_goes_to_another_os_window_and_is_restored_there() {
    let mut h = harness(options());
    pick(&mut h, &["Send to OS window ⏵", "New window"]);
    assert_eq!(placements(&h), [(1, false), (0, false)]);
    h.run();
    // both are drawn: the note in the second window (embedded here), the level in the main one
    h.get_by_label("0 edits since start");
    h.get_by_label("Busy");

    let mut storage = MemStorage::default();
    eframe::App::save(h.state_mut(), &mut storage);
    let storage: &'static MemStorage = Box::leak(Box::new(storage));
    let mut h = restored(storage, options());
    h.run();
    assert_eq!(placements(&h), [(1, false), (0, false)]);
    h.get_by_label("0 edits since start");
}

/// Where each widget sits: its OS window and whether it has that window to itself (FRM-21).
fn alone(h: &Harness<'_, Shell>) -> Vec<(u32, bool)> {
    let frames = h.state().frames();
    frames
        .map(|f| (f.placement.viewport.0, f.placement.alone))
        .collect()
}

/// A widget alone in an OS window of its own (FRM-21): drawn there with its header, kept with the layout,
/// and back into the main grid from its menu, where popping out is disabled with the reason.
#[test]
fn widget_takes_an_os_window_of_its_own_and_comes_back() {
    let mut h = harness(options());
    pick(&mut h, &["Own OS window"]);
    assert_eq!(alone(&h), [(1, true), (0, false)]);
    h.run();
    h.get_by_label("0 edits since start");
    h.get_by_label("Busy");

    let mut storage = MemStorage::default();
    eframe::App::save(h.state_mut(), &mut storage);
    let storage: &'static MemStorage = Box::leak(Box::new(storage));
    let mut h = restored(storage, options());
    h.run();
    assert_eq!(alone(&h), [(1, true), (0, false)], "restored alone");
    h.get_by_label("0 edits since start");

    // the lone widget's ☰ is in its own header, off the main window's tab bar
    let bar = h.get_by_label("Level 0.0").rect();
    let menu = h
        .query_all_by_label("☰")
        .find(|m| !bar.y_range().contains(m.rect().center().y))
        .expect("the lone widget's menu");
    menu.click();
    h.run();
    assert!(
        h.get_by_label("Pop out as a window")
            .accesskit_node()
            .is_disabled(),
        "no grid to float over"
    );
    h.get_by_label("Back into the main grid").click();
    h.run();
    assert_eq!(alone(&h), [(0, false), (0, false)]);
}

/// The app draws over the widgets of an extra OS window, one with a widget alone in it too (FRM-28).
#[test]
fn the_app_draws_over_the_widgets_of_an_extra_os_window() {
    fn over(ctx: &egui::Context) {
        let at = egui::Area::new(egui::Id::new("over")).order(egui::Order::Foreground);
        at.show(ctx, |ui| ui.label("over the window"));
    }
    for way in [
        &["Own OS window"][..],
        &["Send to OS window ⏵", "New window"],
    ] {
        let mut h = harness(options().over_windows(over));
        assert!(
            h.query_by_label("over the window").is_none(),
            "no extra window"
        );
        pick(&mut h, way);
        h.run();
        h.get_by_label("over the window");
    }
}

/// Closing a widget's OS window closes the widget as its menu does: a busy one stays, with the reason (FRM-25).
#[test]
fn closing_an_os_window_closes_its_widget_unless_busy() {
    let mut h = harness(options());
    // the OS windows are real ones, as eframe draws them, and asked to close in every pass
    h.ctx.set_embed_viewports(false);
    egui::Context::set_immediate_viewport_renderer(|ctx, mut window| {
        let mut input = egui::RawInput {
            viewport_id: window.ids.this,
            ..Default::default()
        };
        let mut info = egui::ViewportInfo::default();
        info.events.push(egui::ViewportEvent::Close);
        input.viewports.insert(window.ids.this, info);
        ctx.run_ui(input, |ui| (window.viewport_ui_cb)(ui))
            .drop_without_applying_deltas();
    });
    // steps, not a run to rest: a window asked to close in every pass never rests
    let open = |h: &mut Harness<'_, Shell>| {
        pick(h, &[]);
        h.get_by_label("Own OS window").click();
        h.run_steps(4);
    };
    open(&mut h);
    assert_eq!(alone(&h), [(0, false)], "the note went with its window");

    h.get_by_label("Busy").click();
    h.run();
    open(&mut h);
    assert_eq!(alone(&h), [(1, true)], "the busy level keeps its window");
    h.get_by_label_contains("stays open: the widget is busy");
}

/// A transport that keeps what it was given.
struct Wire(std::rc::Rc<std::cell::RefCell<Vec<ve_frame::Parcel>>>);

impl ve_frame::Remote for Wire {
    fn machines(&self) -> Vec<ve_frame::Machine> {
        vec![ve_frame::Machine::new("bench", "bench PC")]
    }

    fn send(&mut self, _machine: &str, parcel: ve_frame::Parcel) -> Result<(), String> {
        self.0.borrow_mut().push(parcel);
        Ok(())
    }
}

/// With a transport a widget leaves for the other machine and `Shell::receive` opens it with what was saved.
#[test]
fn widget_goes_to_another_machine_and_is_received() {
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = harness(options().remote(Wire(sent.clone())));
    type_note(&mut h, "hi");
    pick(&mut h, &["Send to another machine ⏵", "bench PC"]);
    assert_eq!(h.state().widgets().count(), 1);
    h.run();
    h.get_by_label_contains("Widget sent to bench");
    let parcel = sent.borrow_mut().pop().expect("one parcel");
    assert_eq!(parcel.title, "Note");
    assert!(
        parcel.widget.contains("\"text\":\"hi\""),
        "{}",
        parcel.widget
    );

    h.state_mut().receive(parcel).expect("a known widget");
    h.run();
    assert_eq!(h.state().widgets().count(), 2);
    assert!(
        h.state_mut()
            .receive(ve_frame::Parcel {
                title: "Gauge".into(),
                widget: "{\"type\":\"Gauge\"}".into(),
                size: Default::default(),
                height: Default::default(),
            })
            .is_err(),
        "a widget type this build doesn't have is refused, not a panic"
    );
}

/// Without a transport the entry is there, disabled; a busy widget can't be closed from its menu either.
#[test]
fn unavailable_menu_entries_stay_visible_and_disabled() {
    let mut h = harness(options());
    h.get_by_label("Level 0.0").click(); // the Level tab
    h.run();
    h.get_by_label("Busy").click();
    h.run();
    pick(&mut h, &[]);
    for entry in ["Send to another machine", "Close"] {
        let mut found = h.query_all_by_label(entry);
        assert!(found.any(|n| n.accesskit_node().is_disabled()), "{entry}");
    }
    h.get_by_label("status: busy: a transfer is running");
}

#[test]
fn shell_snapshot() {
    let mut h = harness(options());
    h.run();
    h.snapshot("shell");
}

/// THM-18: with the colour setting on *Desktop theme* (the default) the shell takes the desktop theme's colours;
/// the Settings window says so and switches to the brand colours.
#[test]
fn colours_follow_the_desktop_theme_and_the_setting() {
    let file = tokyo_night("follow");
    let mut opts = options();
    opts.shell.desktop_theme = Some(file.clone());
    let mut h = harness(opts);
    let accent = |h: &Harness<'_, Shell>| {
        ve_theme::Tokens::of(&h.ctx, egui::Theme::Dark)
            .colors
            .accent
    };
    // the brand colours until the desktop theme is picked
    assert_eq!(accent(&h), ve_theme::Tokens::dark().colors.accent);
    click(&mut h, "File");
    click(&mut h, "Settings…");
    h.get_by_label("Desktop theme").click();
    h.run();
    assert_eq!(accent(&h), ve_theme::parse_hex("#7aa2f7").unwrap());
    assert_eq!(
        h.ctx.style_of(egui::Theme::Dark).visuals.panel_fill,
        ve_theme::parse_hex("#1a1b26").unwrap()
    );
    h.get_by_label_contains("Following the desktop theme");
    h.get_by_label("Brand").click();
    h.run();
    assert_eq!(accent(&h), ve_theme::Tokens::dark().colors.accent);
    h.get_by_label_contains("The vhrd brand colours: the red accent.");
    #[allow(
        clippy::disallowed_methods,
        reason = "a native test removes its temp folder"
    )]
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

#[test]
fn snapshot_with_a_desktop_theme() {
    let file = tokyo_night("snapshot");
    let mut opts = options();
    opts.shell.desktop_theme = Some(file.clone());
    opts.shell.fixed_colors = Some(ve_theme::ColorSource::Desktop);
    let mut h = harness(opts);
    h.run();
    h.snapshot("shell_tokyo_night");
    #[allow(
        clippy::disallowed_methods,
        reason = "a native test removes its temp folder"
    )]
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// A widget that spends time on the test's clock: `work_ms` in its ui and `panel_ms` in a scope that does not
/// count, the way a performance panel inside it would. `discard` asks egui for a second pass once.
#[derive(serde::Serialize, serde::Deserialize)]
struct Spender {
    work_ms: f64,
    panel_ms: f64,
    #[serde(skip)]
    clock: Option<ManualClock>,
    #[serde(skip)]
    discard: Arc<AtomicBool>,
}

impl Spender {
    fn new(clock: &ManualClock, work_ms: f64, panel_ms: f64) -> Box<Self> {
        Box::new(Self {
            work_ms,
            panel_ms,
            clock: Some(clock.clone()),
            discard: Arc::default(),
        })
    }
}

#[typetag::serde]
impl ve_widget::Widget for Spender {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Spender"
    }

    fn ui(&mut self, ui: &mut egui::Ui, _cx: &Context, _id: egui::Id) {
        let Some(clock) = &self.clock else {
            return;
        };
        clock.advance_ms(self.work_ms);
        let rec = ve_basics::perf::recorder(ui.ctx())
            .expect("the shell puts its recorder into the context");
        {
            let _panel = rec.scope_not_counted("perf panel");
            clock.advance_ms(self.panel_ms);
        }
        if self.discard.swap(false, Ordering::Relaxed) {
            ui.ctx().request_discard("a test asks for a second pass");
        }
        ui.label("spending");
    }
}

/// Medians come from a log histogram: within 1.6 % of `ms`.
fn near(d: Duration, ms: f64) -> bool {
    (d.as_secs_f64() * 1000.0 - ms).abs() <= ms * 0.016
}

/// The shell with a recorder on `clock`, judging frames at 60 Hz.
fn recorded(clock: &ManualClock) -> (Harness<'static, Shell>, Recorder) {
    let settings = Settings {
        budget: BudgetSource::Hz(60.0),
        ..Settings::default()
    };
    let rec =
        Recorder::new(RingRecorder::with_clock(settings, clock.clone()).expect("valid settings"));
    (harness(options().recorder(rec.clone())), rec)
}

fn breakdown(rec: &Recorder) -> Breakdown {
    let mut b = Breakdown::default();
    rec.breakdown(rec.last(Duration::from_secs(60)), &mut b);
    b
}

/// WID-11: every frame is recorded, each widget's ui in a row of its own, the logic of all widgets in one; a scope that does not count
/// (the performance panel) is left out of the frame's CPU time, the widget's row and every statistic.
#[test]
fn frames_are_recorded_with_rows_per_widget_and_the_panel_left_out() {
    let clock = ManualClock::new();
    let (mut h, rec) = recorded(&clock);
    h.state_mut().open_widget(Spender::new(&clock, 3.0, 5.0));
    for _ in 0..20 {
        clock.advance_ms(10.0);
        h.step();
    }
    let s = rec.stats(rec.last(Duration::from_secs(60)));
    assert!(s.frames >= 20, "{}", s.frames);
    assert_eq!(
        s.cpu.worst,
        Duration::from_millis(3),
        "the panel's 5 ms are not the app's"
    );
    assert!(near(s.cpu.median, 3.0), "{:?}", s.cpu);

    let b = breakdown(&rec);
    let rows = |name: &str| b.scopes.iter().filter(|s| &*s.name == name).count();
    assert_eq!(
        rows(ve_app::LOGIC_SCOPE),
        1,
        "the logic of Note, Level and Spender, in one row (review round 2, N3)"
    );
    let logic = b
        .scopes
        .iter()
        .find(|s| &*s.name == ve_app::LOGIC_SCOPE)
        .unwrap();
    assert_eq!(logic.instance, None);
    assert_eq!(rows("Spender"), 1);
    let spender = b.scopes.iter().find(|s| &*s.name == "Spender").unwrap();
    assert!(spender.instance.is_some());
    assert_eq!(spender.time.worst, Duration::from_millis(3));
    let panel = b.scopes.iter().find(|s| &*s.name == "perf panel").unwrap();
    assert_eq!(panel.kind, ScopeKind::NotCounted);
    assert!(near(panel.time.median, 5.0), "{:?}", panel.time);
    assert!(panel.share.abs() < f32::EPSILON);
    assert_eq!(
        b.rest_total,
        Duration::ZERO,
        "nothing else moved the test's clock"
    );
}

/// Counts its logic and its ui.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Counter {
    #[serde(skip)]
    logic: Arc<AtomicU32>,
    #[serde(skip)]
    ui: Arc<AtomicU32>,
}

#[typetag::serde]
impl ve_widget::Widget for Counter {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Counter"
    }

    fn logic(&mut self, _cx: &Context) {
        self.logic.fetch_add(1, Ordering::Relaxed);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _cx: &Context, _id: egui::Id) {
        self.ui.fetch_add(1, Ordering::Relaxed);
        ui.label("counting");
    }
}

/// CHR-29: while the window is surely hidden the widgets' logic runs and their ui does not; once a frame each.
#[test]
fn surely_hidden_runs_widget_logic_without_ui() {
    let mut h = harness(options());
    let counter = Counter::default();
    let (logic, ui) = (Arc::clone(&counter.logic), Arc::clone(&counter.ui));
    h.state_mut().open_widget(Box::new(counter));
    h.step();
    let count = |c: &AtomicU32| c.load(Ordering::Relaxed);
    let (l0, u0) = (count(&logic), count(&ui));
    h.step();
    assert_eq!(count(&logic), l0 + 1, "logic once a frame");
    assert_eq!(count(&ui), u0 + 1);

    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .minimized = Some(true);
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(count(&logic), l0 + 4, "logic once a frame while hidden too");
    assert_eq!(count(&ui), u0 + 1, "no ui while surely hidden");
    assert!(h.query_by_label("counting").is_none());
}

/// WID-11, review finding 17: two widgets of one type have a row each.
#[test]
fn two_widgets_of_one_type_have_a_row_each() {
    let clock = ManualClock::new();
    let (mut h, rec) = recorded(&clock);
    h.state_mut().open_widget(Spender::new(&clock, 1.0, 0.0));
    h.state_mut().open_widget(Spender::new(&clock, 2.0, 0.0));
    // Each tab draws while active: one frame for the second, then the first.
    clock.advance_ms(10.0);
    h.step();
    h.get_all_by_label("Spender").next().unwrap().click();
    for _ in 0..3 {
        clock.advance_ms(10.0);
        h.step();
    }
    let b = breakdown(&rec);
    let mut spenders: Vec<_> = b
        .scopes
        .iter()
        .filter(|s| &*s.name == "Spender")
        .map(|s| (s.instance, s.time.worst))
        .collect();
    spenders.sort();
    assert_eq!(spenders.len(), 2, "{spenders:?}");
    assert_ne!(spenders[0].0, spenders[1].0);
}

/// WID-11, review finding 10: egui's extra pass belongs to the same frame: one record, its scopes in it.
#[test]
fn a_discarded_pass_is_part_of_its_frame() {
    let clock = ManualClock::new();
    let (mut h, rec) = recorded(&clock);
    let spender = Spender::new(&clock, 2.0, 0.0);
    let discard = Arc::clone(&spender.discard);
    h.state_mut().open_widget(spender);
    clock.advance_ms(10.0);
    h.step();
    let before = rec.stats(rec.last(Duration::from_secs(60))).frames;
    discard.store(true, Ordering::Relaxed);
    clock.advance_ms(10.0);
    h.step();
    let s = rec.stats(rec.last(Duration::from_secs(60)));
    assert_eq!(s.frames, before + 1, "two passes, one frame");
    assert_eq!(s.cpu.last, Duration::from_millis(4), "both passes' work");
    assert_eq!(rec.health().abandoned_frames, 0);
}

/// WID-11: the shown numbers change at the readout's rate (5 Hz) while frames keep coming every 10 ms.
#[test]
fn the_readout_holds_its_numbers_between_ticks() {
    let clock = ManualClock::new();
    let (mut h, _rec) = recorded(&clock);
    h.state_mut().open_widget(Spender::new(&clock, 2.0, 0.0));
    let mut changes = 0;
    let mut shown = *h.state().readout();
    for _ in 0..100 {
        clock.advance_ms(10.0);
        h.step();
        let now = *h.state().readout();
        if now != shown {
            changes += 1;
            shown = now;
        }
    }
    // 1 s of frames: five ticks, give or take the first.
    assert!((5..=6).contains(&changes), "{changes}");
    assert!(near(shown.cpu, 2.0), "{shown:?}");
    assert_eq!(shown.budget, Duration::from_secs_f64(1.0 / 60.0));
}

/// WID-11, review finding 5: after a second without frames the shell's next frame shows the readout as idle, and
/// its own wake-up is not recorded as a frame; review round 2, N5: nor do its widgets' scopes count as outside a
/// frame.
#[test]
fn the_readout_says_idle_after_a_pause() {
    let clock = ManualClock::new();
    let (mut h, rec) = recorded(&clock);
    for _ in 0..10 {
        clock.advance_ms(10.0);
        h.step();
    }
    assert!(h.state().readout().idle.is_none());
    let frames = rec.stats(rec.last(Duration::from_secs(60))).frames;
    clock.advance(Duration::from_secs(2));
    h.step();
    assert_eq!(rec.health().outside_frame, 0, "{:?}", rec.health());
    assert!(
        h.state()
            .readout()
            .idle
            .is_some_and(|i| i >= Duration::from_secs(2)),
        "{:?}",
        h.state().readout()
    );
    let after = rec.stats(rec.last(Duration::from_secs(60))).frames;
    assert_eq!(
        after, frames,
        "the wake-up frame is the shell's, not the app's"
    );
}

/// WID-11: recording off costs the shell nothing and records nothing.
#[test]
fn recording_off_records_nothing() {
    let clock = ManualClock::new();
    let (mut h, rec) = recorded(&clock);
    rec.set_enabled(false);
    for _ in 0..5 {
        clock.advance_ms(10.0);
        h.step();
    }
    assert_eq!(rec.stats(rec.last(Duration::from_secs(60))).frames, 0);
    rec.set_enabled(true);
    clock.advance_ms(10.0);
    h.step();
    clock.advance_ms(10.0);
    h.step();
    assert_eq!(rec.stats(rec.last(Duration::from_secs(60))).frames, 2);
}

/// WID-11: a frame no repaint request asked for is counted as input when there was input in it.
#[test]
fn repaint_causes_are_recorded() {
    let clock = ManualClock::new();
    let (mut h, rec) = recorded(&clock);
    clock.advance_ms(10.0);
    h.get_by_label("View").click();
    h.step();
    clock.advance_ms(10.0);
    h.step();
    let mut causes = Vec::new();
    rec.causes(rec.last(Duration::from_secs(60)), &mut causes);
    assert!(causes.iter().any(|c| &*c.label == "input"), "{causes:?}");
    assert!(causes.iter().all(|c| c.frames > 0));
}

/// The shell's side panel (CHR-6) and its toggle at the top bar's left end, its only control (CHR-17): a click
/// steps it open, rail, hidden, open; the panel has no buttons of its own and leaves no tab on the window's
/// edge; the rail survives a restart, and a save from before the panel (`side_panel_open`) still loads.
#[test]
fn side_panel_collapses_hides_and_is_restored() {
    use ve_theme::panel::Shown;
    let shown = |h: &Harness<'_, Shell>| h.state().chrome().left_panel_state().shown;
    let mut h = harness(options());
    h.state_mut()
        .open_widget(Box::new(demo::widgets::Note::default()));
    assert_eq!(shown(&h), Shown::Open, "open at start");
    assert!(
        h.query_by_label("Navigation menu").is_none()
            && h.query_by_label("Collapse Navigation").is_none(),
        "no buttons of its own"
    );
    let toggle = button(&h, "Left panel").expect("the toggle in the top bar");
    assert!(
        toggle.x < 40.0 && toggle.y < 40.0,
        "at the bar's left end: {toggle:?}"
    );
    pclick(&mut h, toggle);
    assert_eq!(shown(&h), Shown::Rail);
    assert!(
        h.query_by_label("Open Navigation").is_none(),
        "no open button on the rail"
    );
    pclick(&mut h, toggle);
    assert_eq!(shown(&h), Shown::Hidden);
    assert!(h.query_by_label("Show Navigation").is_none(), "no edge tab");
    click(&mut h, "View");
    click(&mut h, "Left panel");
    assert_eq!(shown(&h), Shown::Open, "View → Left panel steps it too");

    pclick(&mut h, toggle);
    let mut storage = MemStorage::default();
    eframe::App::save(h.state_mut(), &mut storage);
    let saved = storage.0.get(CHROME_KEY).expect("saved").clone();
    let widgets = storage.0.get(WIDGETS_KEY).expect("saved").clone();
    let storage: &'static MemStorage = Box::leak(Box::new(storage));
    let mut h = restored(storage, options());
    h.run();
    assert_eq!(shown(&h), Shown::Rail, "still the rail after a restart");

    let old = saved.replace(
        "\"side_panel\":",
        "\"side_panel_open\":true,\"side_panel_was\":",
    );
    let mut storage = MemStorage::default();
    storage.0.insert(CHROME_KEY.to_owned(), old);
    storage.0.insert(WIDGETS_KEY.to_owned(), widgets);
    let storage: &'static MemStorage = Box::leak(Box::new(storage));
    let mut h = restored(storage, options());
    h.run();
    assert_eq!(
        h.state().widgets().count(),
        3,
        "an old save loads, its widgets kept"
    );
    assert_eq!(shown(&h), Shown::Open, "the panel open");
}

/// The keys the shell saves under: the chrome's state (`ve_shell`) and the widgets with their tiles.
const CHROME_KEY: &str = "ve_shell";
const WIDGETS_KEY: &str = "ve_app_shell";

/// A save from before the chrome moved to `ve_shell` (CHR-14), the chrome's fields beside the widgets, still
/// loads its widgets.
#[test]
fn a_save_from_before_the_split_keeps_its_widgets() {
    let mut h = harness(options());
    h.state_mut()
        .open_widget(Box::new(demo::widgets::Note::default()));
    let mut storage = MemStorage::default();
    eframe::App::save(h.state_mut(), &mut storage);
    let chrome = storage.0.remove(CHROME_KEY).expect("the chrome's state");
    let widgets = storage.0.remove(WIDGETS_KEY).expect("the widgets");
    let chrome_fields = chrome
        .strip_prefix('{')
        .and_then(|c| c.split_once("],"))
        .map(|(_version, rest)| rest)
        .expect("the chrome's fields after its version");
    let widget_fields = widgets.strip_suffix('}').expect("a JSON object");
    let old = format!("{widget_fields},{chrome_fields}");
    storage.0.insert(WIDGETS_KEY.to_owned(), old);
    let storage: &'static MemStorage = Box::leak(Box::new(storage));
    let h = restored(storage, options());
    assert_eq!(
        h.state().widgets().count(),
        3,
        "the widgets of the old save"
    );
}

/// A widget with a cache of `bytes` that a trim drops.
#[derive(serde::Serialize, serde::Deserialize)]
struct Cached {
    #[serde(skip)]
    cache: Vec<u8>,
}

#[typetag::serde]
impl ve_widget::Widget for Cached {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Cached"
    }

    fn ui(&mut self, ui: &mut egui::Ui, _cx: &Context, _id: egui::Id) {
        ui.label("cached");
    }

    fn trim_bytes(&self) -> usize {
        self.cache.capacity()
    }

    fn trim(&mut self, level: ve_widget::TrimLevel) -> usize {
        if level == ve_widget::TrimLevel::Hidden {
            return 0;
        }
        std::mem::take(&mut self.cache).capacity()
    }
}

/// The app's own model, trimmed through `ShellOptions::trim`.
struct Model(Arc<std::sync::Mutex<Vec<u8>>>);

impl ve_basics::trim::Owned for Model {
    fn bytes(&self) -> usize {
        self.0.lock().map_or(0, |v| v.capacity())
    }

    fn trim(&mut self, _level: ve_basics::trim::TrimLevel) -> usize {
        self.0
            .lock()
            .map_or(0, |mut v| std::mem::take(&mut *v).capacity())
    }
}

/// BAS-13: a trim reaches every widget (`Widget::trim`) and the app's own part, each in the report.
#[test]
fn a_trim_reaches_the_widgets_and_the_app() {
    use ve_basics::trim::TrimLevel;
    let model = Arc::new(std::sync::Mutex::new(Vec::with_capacity(1 << 20)));
    let mut h = harness(options().trim(Model(Arc::clone(&model))));
    h.state_mut().open_widget(Box::new(Cached {
        cache: Vec::with_capacity(1 << 16),
    }));
    h.run();
    let ctx = h.ctx.clone();

    let hidden = h.state_mut().trim(&ctx, TrimLevel::Hidden).clone();
    let cached = hidden.part("Cached").expect("the widget is in the report");
    assert_eq!(
        (cached.before, cached.after),
        (1 << 16, 1 << 16),
        "kept when hidden"
    );
    let app = hidden
        .part("Shell demo")
        .expect("the app's part, under its name");
    assert_eq!((app.before, app.after), (1 << 20, 0));

    let pressure = h.state_mut().trim(&ctx, TrimLevel::Pressure).clone();
    let cached = pressure.part("Cached").expect("still listed");
    assert_eq!((cached.freed, cached.after), (1 << 16, 0));
    assert!(pressure.heap.is_some());
    assert_eq!(model.lock().map(|v| v.capacity()).ok(), Some(0));
    assert!(
        h.state()
            .chrome()
            .last_trim()
            .is_some_and(|r| r.level == TrimLevel::Pressure)
    );
}

/// A docked panel meets the chrome (CHR-43): its tab row starts under the top bar and at the side panel's edge,
/// and its controls reach the window's right edge, with no margin of the centre between.
#[test]
fn a_docked_panel_meets_the_side_panel_and_the_window_edges() {
    let mut h = harness(options());
    h.run();
    let rect = |label: &str| {
        h.query_all_by_label(label)
            .next()
            .unwrap_or_else(|| panic!("no {label}"))
            .rect()
    };
    let edge = rect("Resize Navigation");
    let tab = rect("Note");
    assert_eq!(
        tab.top(),
        edge.top(),
        "the tab row starts under the top bar"
    );
    assert_eq!(
        tab.left(),
        edge.center().x,
        "the tab row starts at the panel's edge"
    );
    let add = rect("Open a widget here");
    let gap = h.ctx.content_rect().right() - add.right();
    let s = ve_theme::Tokens::dark().space.s;
    assert!(
        gap <= s,
        "the tab row reaches the window's edge: {gap} points left"
    );
}
