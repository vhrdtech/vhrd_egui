//! The left panel as tabs ([`ve_shell::Slots::left_tabs`]): a rail of icons beside the picked tab, only the rail
//! collapsed, and the picked tab kept by its id.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_shell::{Load, MemoryStorage, Shell, Slots, Tab};

use crate::review::options;

#[derive(Default)]
struct Tabbed {
    shell: Option<Shell>,
    storage: Option<MemoryStorage>,
    /// The tabs' order: reversed once `true`.
    reversed: bool,
}

impl Tabbed {
    fn frame(&mut self, ui: &mut egui::Ui) {
        let storage = self.storage.take();
        let shell = self.shell.get_or_insert_with(|| {
            Shell::new(
                ui.ctx(),
                storage.as_ref().map(|s| s as &dyn Load),
                options(),
            )
        });
        let mut tabs = vec![
            Tab::new("files", "F", "Files").summary("Two files"),
            Tab::new("jobs", "J", "Jobs").count(3),
        ];
        if self.reversed {
            tabs.reverse();
        }
        let slots = Slots::new().left_tabs("Side", tabs, |ui, id| {
            ui.label(format!("content of {id}"));
        });
        let _ = shell.show(ui, slots);
    }
}

fn harness(app: Tabbed) -> Harness<'static, Tabbed> {
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 700.0))
        .with_theme(Theme::Dark)
        .build_ui_state(|ui, app: &mut Tabbed| app.frame(ui), app);
    h.run();
    h
}

fn shows(h: &Harness<'_, Tabbed>, text: &str) -> bool {
    h.query_by_label(text).is_some()
}

fn pick(h: &mut Harness<'_, Tabbed>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

#[test]
fn a_tab_opens_collapses_to_icons_and_stays_picked_across_runs() {
    let mut h = harness(Tabbed::default());
    assert!(shows(&h, "content of files"));
    pick(&mut h, "Jobs");
    assert!(shows(&h, "content of jobs") && !shows(&h, "content of files"));

    crate::click(&mut h, "Left panel");
    assert!(!shows(&h, "content of jobs"), "only the rail is left");
    assert!(shows(&h, "Files") && shows(&h, "Jobs"), "both icons stay");

    let mut storage = MemoryStorage::new();
    h.state().shell.as_ref().unwrap().save(&mut storage);
    let mut h = harness(Tabbed {
        storage: Some(storage),
        reversed: true,
        ..Default::default()
    });
    assert!(!shows(&h, "content of jobs"), "collapsed after a restart");
    pick(&mut h, "Files");
    assert!(shows(&h, "content of files"), "an icon opens its tab");
}

#[test]
fn the_host_opens_a_tab() {
    let mut h = harness(Tabbed::default());
    crate::click(&mut h, "Left panel");
    h.state_mut().shell.as_mut().unwrap().open_left_tab("jobs");
    h.run();
    assert!(shows(&h, "content of jobs"));
    assert_eq!(h.state().shell.as_ref().unwrap().left_tab(), Some("jobs"));
}

#[test]
fn a_floating_panel_keeps_its_rail() {
    let mut h = harness(Tabbed::default());
    let at = crate::button(&h, "Left panel").expect("the left panel toggle");
    crate::right_click(&mut h, at);
    h.get_all_by_label_contains("Float")
        .next()
        .expect("Float in the toggle's menu")
        .click();
    h.run();
    pick(&mut h, "Jobs");
    assert!(shows(&h, "content of jobs"));
}

/// Places and tabs together (CHR-33): the navigation list is one tab of the panel, the others keep their own
/// content, and the place picked is kept apart from the tab picked.
#[derive(Default)]
struct Paged {
    shell: Option<Shell>,
    storage: Option<MemoryStorage>,
    /// No tab marked for the places: the shell adds one.
    unmarked: bool,
}

impl Paged {
    fn frame(&mut self, ui: &mut egui::Ui) {
        let storage = self.storage.take();
        let shell = self.shell.get_or_insert_with(|| {
            Shell::new(
                ui.ctx(),
                storage.as_ref().map(|s| s as &dyn Load),
                options(),
            )
        });
        let mut tabs = vec![
            Tab::new("pages", "P", "Pages").places(),
            Tab::new("sources", "S", "Sources"),
        ];
        if self.unmarked {
            tabs.remove(0);
        }
        let places = vec![
            Tab::new("session", "1", "Session"),
            Tab::new("devices", "2", "Devices"),
        ];
        let slots = Slots::new()
            .left_tabs("Side", tabs, |ui, id| {
                ui.label(format!("content of {id}"));
            })
            .nav("Pages", places, |ui, id| {
                ui.label(format!("centre shows {id}"));
            });
        let _ = shell.show(ui, slots);
    }
}

fn paged(app: Paged) -> Harness<'static, Paged> {
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 700.0))
        .with_theme(Theme::Dark)
        .build_ui_state(|ui, app: &mut Paged| app.frame(ui), app);
    h.run();
    h
}

#[test]
fn places_are_one_tab_beside_the_others() {
    let mut h = paged(Paged::default());
    assert!(
        h.query_by_label("centre shows session").is_some(),
        "the first place"
    );
    h.get_by_label("Devices").click();
    h.run();
    assert!(h.query_by_label("centre shows devices").is_some());
    let shell = h.state().shell.as_ref().unwrap();
    assert_eq!(shell.place(), Some("devices"));
    assert_eq!(shell.left_tab(), None, "a place pick is not a tab pick");

    h.get_by_label("Sources").click();
    h.run();
    assert!(h.query_by_label("content of sources").is_some());
    assert!(
        h.query_by_label("Session").is_none(),
        "the list went with its tab"
    );
    assert!(
        h.query_by_label("centre shows devices").is_some(),
        "another tab leaves the place shown"
    );

    let mut storage = MemoryStorage::new();
    h.state().shell.as_ref().unwrap().save(&mut storage);
    let h = paged(Paged {
        storage: Some(storage),
        ..Default::default()
    });
    let shell = h.state().shell.as_ref().unwrap();
    assert_eq!(shell.place(), Some("devices"), "the place after a restart");
    assert_eq!(shell.left_tab(), Some("sources"), "the tab after a restart");
}

#[test]
fn places_get_a_tab_of_their_own_when_none_is_marked() {
    let mut h = paged(Paged {
        unmarked: true,
        ..Default::default()
    });
    assert!(
        h.query_by_label("Session").is_some(),
        "the list's tab shows first"
    );
    h.get_by_label("Sources").click();
    h.run();
    assert!(h.query_by_label("content of sources").is_some());
    h.get_by_label("Pages").click();
    h.run();
    assert!(h.query_by_label("Devices").is_some(), "back on the list");
}
