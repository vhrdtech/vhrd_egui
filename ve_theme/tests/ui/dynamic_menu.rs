//! Runtime menu entries (CHR-54): File > Recent with entries the app changes each frame, in the menu row and in the
//! folded menu button's menu. Snapshots `dynamic_menu_*`; redraw with
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test ui dynamic_menu`.

use std::cell::RefCell;
use std::rc::Rc;

use egui::{Key, Theme, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_basics::BuildInfo;
use ve_basics::actions::{Action, Actions, DynamicEntry, DynamicMenu, Fired, Source};
use ve_theme::Tokens;
use ve_theme::topbar::{Brand, Desktop, Logo, TopBar, TopBarSettings};

const INFO: BuildInfo = BuildInfo {
    name: "scopewright",
    version: "0.1.0",
    git_sha: "dfd23ca",
    build_time: "19 Dec 2026 10:00",
    debug: false,
    commit_unix: None,
};

const RECENT: &str = "file.recent";

fn actions() -> Actions {
    let mut a = Actions::from_list([
        Action::new("file.open", "Open").group("File").order(10),
        Action::new("file.quit", "Quit").group("File").order(90),
        Action::new("edit.undo", "Undo").group("Edit"),
    ]);
    assert_eq!(a.problems().count(), 0);
    a.set_dynamic(menu(Vec::new()));
    a
}

fn menu(entries: Vec<DynamicEntry>) -> DynamicMenu {
    DynamicMenu::new(RECENT, "File/Recent")
        .order(20)
        .when_empty(
            "No recent projects",
            "Open or save a project and it is listed here",
        )
        .entries(entries)
}

fn projects() -> Vec<DynamicEntry> {
    vec![
        DynamicEntry::new("p3", "Bench run 3")
            .mark("autosave")
            .tooltip("~/projects/bench3"),
        DynamicEntry::new("p2", "Filter sweep").mark("saved"),
        DynamicEntry::new("p1", "Old capture")
            .disabled_because("The file moved: open it with Open to find it again"),
    ]
}

/// The bar over a shared `Actions`; what fired lands in `fired`.
struct Fixture {
    h: Harness<'static>,
    actions: Rc<RefCell<Actions>>,
    fired: Rc<RefCell<Vec<Fired>>>,
}

fn fixture(theme: Theme, width: f32) -> Fixture {
    let actions = Rc::new(RefCell::new(actions()));
    let fired = Rc::new(RefCell::new(Vec::new()));
    let (a, f) = (actions.clone(), fired.clone());
    let h = Harness::builder()
        .with_context_setup(|ctx| {
            ve_theme::setup_with(ctx, Tokens::dark(), Tokens::light());
        })
        .with_size(vec2(width, 420.0))
        .with_step_dt(0.05)
        .with_theme(theme)
        .build_ui(move |ui| {
            let t = Tokens::of_ui(ui);
            ui.painter()
                .rect_filled(ui.ctx().viewport_rect(), 0.0, t.colors.bg);
            let mut acts = a.borrow_mut();
            let brand = Brand::new("scopewright", &INFO).logo(Logo::None);
            let settings = TopBarSettings::default();
            TopBar::new(&brand, &settings)
                .desktop(Desktop::Stacking)
                .menus(&mut acts)
                .show(ui);
            f.borrow_mut().extend(acts.take_fired());
        });
    let mut fx = Fixture { h, actions, fired };
    fx.h.run();
    fx
}

fn exact() -> SnapshotOptions {
    SnapshotOptions::new().threshold(0.0).max_failed_pixels(0)
}

fn centre(h: &Harness<'_>, label: &str) -> egui::Pos2 {
    h.query_all_by_label(label)
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap_or_else(|| panic!("no button {label}"))
        .rect()
        .center()
}

fn click(h: &mut Harness<'_>, label: &str) {
    let p = centre(h, label);
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.event(egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    h.run();
}

fn open_recent(h: &mut Harness<'_>) {
    click(h, "File");
    let r = centre(h, "Recent");
    h.hover_at(r);
    h.run();
}

/// An open File menu with its Recent submenu: marks, a disabled entry with its reason.
#[test]
fn dynamic_menu_snapshots() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut fx = fixture(theme, 900.0);
        fx.actions.borrow_mut().set_dynamic(menu(projects()));
        fx.h.run();
        open_recent(&mut fx.h);
        fx.h.snapshot_options(format!("dynamic_menu_{name}"), &exact());
        results.extend_harness(&mut fx.h);
    }
}

/// An empty list shows one disabled entry with its reason, and picking it fires nothing.
#[test]
fn an_empty_list_shows_one_disabled_entry_with_a_reason() {
    let mut fx = fixture(Theme::Dark, 900.0);
    open_recent(&mut fx.h);
    assert!(fx.h.query_by_label("No recent projects").is_some());
    assert!(
        fx.h.query_by_label("Open or save a project and it is listed here")
            .is_some()
    );
    let p = fx.h.get_by_label("No recent projects").rect().center();
    fx.h.hover_at(p);
    fx.h.run();
    assert!(fx.fired.borrow().is_empty());
}

/// A click gives the app the entry's key, in the order given; a disabled entry gives nothing.
#[test]
fn a_click_fires_the_entry_s_key() {
    let mut fx = fixture(Theme::Dark, 900.0);
    fx.actions.borrow_mut().set_dynamic(menu(projects()));
    fx.h.run();
    open_recent(&mut fx.h);
    let ys: Vec<f32> = ["Bench run 3", "Filter sweep", "Old capture"]
        .iter()
        .map(|l| centre(&fx.h, l).y)
        .collect();
    assert!(ys[0] < ys[1] && ys[1] < ys[2], "shown as given: {ys:?}");
    click(&mut fx.h, "Filter sweep");
    let mut want = Fired::new(RECENT, Source::Menu);
    want.key = Some("p2".to_owned());
    assert_eq!(*fx.fired.borrow(), vec![want]);
    assert!(
        fx.h.query_by_label("Filter sweep").is_none(),
        "the menu closed"
    );
}

/// Entries change between frames: a new list replaces the old one.
#[test]
fn the_list_follows_the_app_each_frame() {
    let mut fx = fixture(Theme::Dark, 900.0);
    fx.actions.borrow_mut().set_dynamic(menu(projects()));
    fx.h.run();
    open_recent(&mut fx.h);
    assert!(fx.h.query_by_label("Bench run 3").is_some());
    fx.actions
        .borrow_mut()
        .set_dynamic(menu(vec![DynamicEntry::new("n", "Brand new")]));
    fx.h.run();
    assert!(fx.h.query_by_label("Bench run 3").is_none());
    assert!(fx.h.query_by_label("Brand new").is_some());
}

/// The keyboard walks the entries like any others and Enter picks.
#[test]
fn the_keyboard_picks_an_entry() {
    let mut fx = fixture(Theme::Dark, 900.0);
    fx.actions.borrow_mut().set_dynamic(menu(projects()));
    fx.h.run();
    // F10 focuses File, Down opens it at Open, Down to Recent, Enter opens it at its first entry.
    for k in [
        Key::F10,
        Key::ArrowDown,
        Key::ArrowDown,
        Key::Enter,
        Key::ArrowDown,
        Key::Enter,
    ] {
        fx.h.key_press(k);
        fx.h.run();
    }
    let keys: Vec<_> = fx.fired.borrow().iter().map(|f| f.key.clone()).collect();
    assert_eq!(keys, vec![Some("p2".to_owned())]);
}

/// Folded into the menu button, the same submenu is there.
#[test]
fn the_folded_menu_has_the_entries_too() {
    let mut fx = fixture(Theme::Dark, 320.0);
    fx.actions.borrow_mut().set_dynamic(menu(projects()));
    fx.h.run();
    let button = [
        "scopewright",
        ve_theme::topbar::MENU_LABEL,
        "scopewright: Menu",
    ]
    .into_iter()
    .find(|l| {
        fx.h.query_all_by_label(l)
            .any(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
    })
    .expect("a menu button");
    click(&mut fx.h, button);
    let file = centre(&fx.h, "File");
    fx.h.hover_at(file);
    fx.h.run();
    let recent = centre(&fx.h, "Recent");
    fx.h.hover_at(recent);
    fx.h.run();
    click(&mut fx.h, "Bench run 3");
    assert_eq!(
        fx.fired
            .borrow()
            .iter()
            .map(|f| f.key.clone())
            .collect::<Vec<_>>(),
        vec![Some("p3".to_owned())]
    );
}
