//! The left panel as tabs ([`ve_shell::Slots::left_tabs`]): a rail of icons beside the picked tab, only the rail
//! collapsed, and the picked tab kept by its id.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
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

fn shows<S>(h: &Harness<'_, S>, text: &str) -> bool {
    h.query_by_label(text).is_some()
}

fn pick<S>(h: &mut Harness<'_, S>, label: &str) {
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

/// Places and tabs together (CHR-36): the places stand on the tabs' rail above a divider; a place picks the
/// centre and leaves the panel as it is, and the place picked is kept apart from the tab picked.
#[derive(Default)]
struct Paged {
    shell: Option<Shell>,
    storage: Option<MemoryStorage>,
    /// The picked tab the saved layout names before the first frame.
    saved_tab: Option<&'static str>,
}

impl Paged {
    fn frame(&mut self, ui: &mut egui::Ui) {
        let storage = self.storage.take();
        let saved_tab = self.saved_tab.take();
        let shell = self.shell.get_or_insert_with(|| {
            let mut shell = Shell::new(
                ui.ctx(),
                storage.as_ref().map(|s| s as &dyn Load),
                options(),
            );
            if let Some(id) = saved_tab {
                shell.pick_left_tab(id);
            }
            shell
        });
        let tabs = vec![
            Tab::new("sources", "S", "Sources"),
            Tab::new("agents", "A", "Agents"),
        ];
        let places = vec![
            Tab::new("session", "1", "Session"),
            Tab::new("devices", "2", "Devices").summary("Devices around"),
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

/// The rail item `label`: a button (the panel's header repeats the picked tab's name).
fn rail_item<'h>(h: &'h Harness<'_, Paged>, label: &'h str) -> egui_kittest::Node<'h> {
    h.query_all_by_label(label)
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap_or_else(|| panic!("no rail item {label}"))
}

/// Whether the rail item `label` is drawn lit (picked).
fn lit(h: &Harness<'_, Paged>, label: &str) -> bool {
    rail_item(h, label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// The top of the rail item `label`.
fn top(h: &Harness<'_, Paged>, label: &str) -> f32 {
    rail_item(h, label).rect().top()
}

#[test]
fn places_stand_on_the_rail_above_the_tabs() {
    let mut h = paged(Paged::default());
    assert!(shows(&h, "centre shows session"), "the first place");
    assert!(shows(&h, "content of sources"), "the first tab");
    assert!(
        lit(&h, "Session") && lit(&h, "Sources"),
        "a place and a tab lit, each"
    );
    assert!(!lit(&h, "Devices") && !lit(&h, "Agents"));
    assert!(
        top(&h, "Session") < top(&h, "Devices") && top(&h, "Devices") < top(&h, "Sources"),
        "the places first, then the tabs"
    );
    let gap = top(&h, "Sources") - top(&h, "Devices");
    let step = top(&h, "Agents") - top(&h, "Sources");
    assert!(
        gap > step,
        "a divider between the places and the tabs: {gap} vs {step}"
    );

    crate::click(&mut h, "Agents");
    crate::click(&mut h, "Devices");
    assert!(shows(&h, "centre shows devices"));
    assert!(
        shows(&h, "content of agents"),
        "a place leaves the tab as it is"
    );
    assert!(lit(&h, "Devices") && lit(&h, "Agents"));
    let shell = h.state().shell.as_ref().unwrap();
    assert_eq!(shell.place(), Some("devices"));
    assert_eq!(
        shell.left_tab(),
        Some("agents"),
        "a place pick is not a tab pick"
    );

    let mut storage = MemoryStorage::new();
    h.state().shell.as_ref().unwrap().save(&mut storage);
    let h = paged(Paged {
        storage: Some(storage),
        ..Default::default()
    });
    let shell = h.state().shell.as_ref().unwrap();
    assert_eq!(shell.place(), Some("devices"), "the place after a restart");
    assert_eq!(shell.left_tab(), Some("agents"), "the tab after a restart");
}

#[test]
fn a_place_on_the_collapsed_rail_keeps_the_rail() {
    let mut h = paged(Paged::default());
    crate::click(&mut h, "Left panel");
    assert!(!shows(&h, "content of sources"), "only the rail is left");
    crate::click(&mut h, "Devices");
    assert!(shows(&h, "centre shows devices"));
    assert!(
        !shows(&h, "content of sources"),
        "the panel stays on its rail"
    );
    crate::click(&mut h, "Agents");
    assert!(shows(&h, "content of agents"), "a tab opens the panel");
    assert!(shows(&h, "centre shows devices"));
}

#[test]
fn a_place_shows_its_hover_card() {
    let mut h = paged(Paged::default());
    rail_item(&h, "Devices").hover();
    h.run();
    assert!(
        shows(&h, "Devices around"),
        "the place's summary on its card"
    );
}

#[test]
fn a_saved_tab_that_is_gone_opens_the_first() {
    let h = paged(Paged {
        saved_tab: Some("pages"),
        ..Default::default()
    });
    assert!(shows(&h, "content of sources"));
    assert!(lit(&h, "Sources"));
    assert!(shows(&h, "centre shows session"));
}

/// The places' rail in both themes: the two places, the divider, the two tabs, a place and a tab lit.
#[test]
fn places_rail_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut h = Harness::builder()
            .with_size(vec2(900.0, 500.0))
            .with_theme(theme)
            .build_ui_state(|ui, app: &mut Paged| app.frame(ui), Paged::default());
        h.run();
        crate::click(&mut h, "Agents");
        crate::click(&mut h, "Devices");
        h.snapshot(format!("places_rail_{t}"));
        results.extend(h.take_snapshot_results());
    }
}
