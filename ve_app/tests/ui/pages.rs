//! Pages with tiles of their own (WID-15): each place of the navigation list keeps its widgets, tiles and
//! floating windows, saved and restored with the layout; a page without widgets shows the app's empty state.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::ve_shell::{Load, MemoryStorage, Tab};
use ve_app::{Layout, Revealed, Shell, ShellOptions, Slots, ViewInfo, Views};
use ve_theme::icons;
use ve_widget::context::Context;

use crate::fixed;

const VIEWS: &[ViewInfo] = &[
    ViewInfo {
        key: "alpha",
        title: "Alpha",
        about: "The scope page's view",
        group_path: "",
    },
    ViewInfo {
        key: "beta",
        title: "Beta",
        about: "The log page's view",
        group_path: "",
    },
    ViewInfo {
        key: "gamma",
        title: "Gamma",
        about: "Behind the log page's view",
        group_path: "",
    },
];

/// Three pages: Scope and Log with a view each, Empty with none.
fn options() -> ShellOptions {
    fixed(
        ShellOptions::new("Pages", ve_basics::build_info!())
            .views(VIEWS)
            .page_layout("scope", || Layout::View("alpha"))
            .page_layout("log", || Layout::View("beta")),
    )
}

struct Board;

impl Views for Board {
    fn ui(&mut self, key: &str, ui: &mut egui::Ui) {
        ui.label(format!("{key} body"));
    }
}

struct Host {
    shell: Option<Shell>,
    load: Option<MemoryStorage>,
}

impl Host {
    fn shell(&self) -> &Shell {
        self.shell.as_ref().expect("built in the first frame")
    }
}

/// The app's part: a page with widgets is a body place, its tiles fill the centre; an empty one shows the app's
/// own empty state.
fn places(shell: &Shell) -> Vec<Tab> {
    [("scope", "Scope"), ("log", "Log"), ("empty", "Empty")]
        .into_iter()
        .map(|(id, title)| {
            let tab = Tab::new(id, icons::ph::SQUARE, title);
            if shell.is_page_empty(id) {
                tab
            } else {
                tab.body()
            }
        })
        .collect()
}

fn harness(load: Option<MemoryStorage>) -> Harness<'static, Host> {
    harness_with(options(), load)
}

fn harness_with(options: ShellOptions, load: Option<MemoryStorage>) -> Harness<'static, Host> {
    let mut options = Some(options);
    let mut h = Harness::builder()
        .with_size(vec2(1100.0, 600.0))
        .build_ui_state(
            move |ui, host: &mut Host| {
                let shell = host.shell.get_or_insert_with(|| {
                    let load = host.load.as_ref().map(|l| l as &dyn Load);
                    let options = options.take().expect("the shell is made once");
                    Shell::with_load(ui.ctx(), load, Context::new(Box::new(())), options)
                });
                let places = places(shell);
                let slots = Slots::new().nav("Pages", places, |ui, id| {
                    ui.label(format!("Nothing on {id} yet"));
                });
                shell.show_views(ui, slots, &mut Board);
            },
            Host { shell: None, load },
        );
    h.run();
    h
}

fn go(h: &mut Harness<'_, Host>, page: &str) {
    h.get_by_label(page).click();
    h.run();
}

fn shown(h: &Harness<'_, Host>, label: &str) -> bool {
    h.query_by_label(label).is_some()
}

#[test]
fn each_page_shows_its_own_tiles() {
    let mut h = harness(None);
    assert_eq!(h.state().shell().page(), "scope", "the first page");
    assert!(shown(&h, "alpha body") && !shown(&h, "beta body"));

    go(&mut h, "Log");
    assert_eq!(h.state().shell().page(), "log");
    assert!(shown(&h, "beta body") && !shown(&h, "alpha body"));

    go(&mut h, "Empty");
    assert!(shown(&h, "Nothing on empty yet"), "the app's empty state");
    assert!(h.state().shell().is_page_empty("empty"));
    assert!(!shown(&h, "alpha body") && !shown(&h, "beta body"));
}

#[test]
fn a_floating_widget_shows_only_on_its_page() {
    let mut h = harness(None);
    go(&mut h, "Log");
    h.get_by_label("☰").click();
    h.run();
    h.get_by_label("Pop out as a window").click();
    h.run();
    assert!(shown(&h, "beta body"), "floating over the log page");

    go(&mut h, "Scope");
    assert!(!shown(&h, "beta body"), "not over another page");
    assert!(shown(&h, "alpha body"));
}

#[test]
fn pages_are_saved_and_restored_with_their_tiles() {
    let mut h = harness(None);
    go(&mut h, "Log");
    h.get_by_label("☰").click();
    h.run();
    // the frame menu is the newest layer: its entry is the last of that name
    h.query_all_by_label("Close")
        .last()
        .expect("the menu's Close")
        .click();
    h.run();
    assert!(h.state().shell().is_page_empty("log"), "its view closed");
    assert!(
        shown(&h, "Nothing on log yet"),
        "the empty state takes over"
    );

    let mut store = MemoryStorage::new();
    h.state_mut()
        .shell
        .as_mut()
        .expect("built")
        .save(&mut store);
    let mut h = harness(Some(store));
    assert_eq!(h.state().shell().page(), "log", "the page shown");
    assert!(shown(&h, "Nothing on log yet"), "still empty");
    go(&mut h, "Scope");
    assert!(shown(&h, "alpha body"), "the other page kept its view");
}

/// The scope page in front; the log page seen, its Gamma behind Beta.
fn gamma_behind() -> Harness<'static, Host> {
    let options = options().page_layout("log", || {
        Layout::Tabs(vec![Layout::View("beta"), Layout::View("gamma")])
    });
    let mut h = harness_with(options, None);
    go(&mut h, "Log");
    assert!(shown(&h, "beta body") && !shown(&h, "gamma body"), "behind");
    go(&mut h, "Scope");
    h
}

fn reveal(h: &mut Harness<'_, Host>, view: &str) -> Option<Revealed> {
    let shell = h.state_mut().shell.as_mut().expect("built");
    shell.reveal_widget(|w| w.app_view() == Some(view))
}

/// A message's link leads to a widget behind another tab, on another page (WID-21).
#[test]
fn a_widget_behind_a_tab_of_another_page_is_revealed() {
    let mut h = gamma_behind();
    let found = reveal(&mut h, "gamma").expect("open");
    assert_eq!((found.owner.as_str(), found.page.as_str()), ("", "log"));
    h.run();
    assert!(shown(&h, "alpha body"), "the page is the app's to change");

    let shell = h.state_mut().shell.as_mut().expect("built");
    shell.chrome_mut().pick_place(found.page);
    h.run();
    assert!(
        shown(&h, "gamma body") && !shown(&h, "beta body"),
        "in front"
    );
    assert_eq!(reveal(&mut h, "delta"), None, "not open anywhere");
}

/// The owner in front comes first; a widget only another owner has open names that owner (WID-21).
#[test]
fn a_widget_of_another_owner_is_revealed_with_its_owner() {
    let mut h = gamma_behind();
    let shell = h.state_mut().shell.as_mut().expect("built");
    shell.show_owner("q");
    h.run();
    let owner = |found: Option<Revealed>| found.map(|r| r.owner);
    assert_eq!(owner(reveal(&mut h, "alpha")).as_deref(), Some("q"));
    assert_eq!(owner(reveal(&mut h, "gamma")).as_deref(), Some(""));
}
