//! The app's places as the left panel ([`ve_shell::Slots::nav`], CHR-18): a list of icons and names whose pick
//! fills the centre, a rail of the icons collapsed, the top-bar toggle hidden, the pick kept across runs; the
//! top-bar toggle as the panel's only control (CHR-17).

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_shell::{Load, MemoryStorage, Shell, Slots, Tab};
use ve_theme::panel::Shown;

use crate::click;
use crate::review::options;

#[derive(Default)]
struct Nav {
    shell: Option<Shell>,
    storage: Option<MemoryStorage>,
}

impl Nav {
    fn frame(&mut self, ui: &mut egui::Ui) {
        let storage = self.storage.take();
        let shell = self.shell.get_or_insert_with(|| {
            Shell::new(
                ui.ctx(),
                storage.as_ref().map(|s| s as &dyn Load),
                options(),
            )
        });
        let places = vec![
            Tab::new("files", "F", "Files").summary("Two files"),
            Tab::new("jobs", "J", "Jobs").count(3),
        ];
        let slots = Slots::new().nav("Places", places, |ui, id| {
            ui.label(format!("centre shows {id}"));
        });
        let _ = shell.show(ui, slots);
    }
}

fn harness(app: Nav) -> Harness<'static, Nav> {
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 700.0))
        .with_theme(Theme::Dark)
        .build_ui_state(|ui, app: &mut Nav| app.frame(ui), app);
    h.run();
    h
}

fn shows(h: &Harness<'_, Nav>, text: &str) -> bool {
    h.query_by_label(text).is_some()
}

fn shown(h: &Harness<'_, Nav>) -> Shown {
    h.state().shell.as_ref().unwrap().left_panel_state().shown
}

fn pick(h: &mut Harness<'_, Nav>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

#[test]
fn a_place_fills_the_centre_from_the_list_the_rail_and_a_restart() {
    let mut h = harness(Nav::default());
    assert!(
        shows(&h, "centre shows files"),
        "the first place until a pick"
    );
    pick(&mut h, "Jobs");
    assert!(shows(&h, "centre shows jobs") && !shows(&h, "centre shows files"));
    assert!(!shows(&h, "2 rows"), "no footer under a navigation list");

    assert!(
        !shows(&h, "Collapse Places") && !shows(&h, "Places menu"),
        "the panel has no controls of its own"
    );
    click(&mut h, "Left panel");
    assert_eq!(shown(&h), Shown::Rail, "one click: its rail");
    assert!(
        !shows(&h, "Open Places"),
        "no open button at the rail's foot"
    );
    assert!(
        shows(&h, "Files") && shows(&h, "Jobs"),
        "every place's icon"
    );
    pick(&mut h, "Files");
    assert!(
        shows(&h, "centre shows files"),
        "a rail icon picks its place"
    );
    assert_eq!(shown(&h), Shown::Rail, "and the panel stays on its rail");

    click(&mut h, "Left panel");
    assert_eq!(shown(&h), Shown::Hidden, "two clicks: hidden");
    assert!(!shows(&h, "Files"), "hidden");
    assert!(shows(&h, "centre shows files"), "the centre stays");
    click(&mut h, "Left panel");
    assert_eq!(shown(&h), Shown::Open, "three clicks: open again");

    let mut storage = MemoryStorage::new();
    h.state().shell.as_ref().unwrap().save(&mut storage);
    let h = harness(Nav {
        storage: Some(storage),
        ..Default::default()
    });
    assert!(shows(&h, "centre shows files"), "the pick after a restart");
    assert_eq!(h.state().shell.as_ref().unwrap().left_tab(), Some("files"));
}

#[test]
fn the_host_picks_a_place_without_opening_the_panel() {
    let mut h = harness(Nav::default());
    click(&mut h, "Left panel");
    h.state_mut().shell.as_mut().unwrap().pick_left_tab("jobs");
    h.run();
    assert!(shows(&h, "centre shows jobs"));
    assert_eq!(shown(&h), Shown::Rail, "still on its rail");
}

/// Click the menu entry whose label starts with `name` (the label carries its shortcut).
fn item(h: &mut Harness<'_, Nav>, name: &str) {
    h.get_all_by_label_contains(name)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with(name))
        })
        .unwrap_or_else(|| panic!("no menu entry {name}"))
        .click();
    h.run();
}

/// Open the left panel toggle's menu.
fn menu(h: &mut Harness<'_, Nav>) {
    let at = crate::button(h, "Left panel").expect("the left panel toggle");
    crate::right_click(h, at);
}

#[test]
fn the_toggles_menu_sets_the_state_docks_and_floats() {
    let mut h = harness(Nav::default());
    menu(&mut h);
    item(&mut h, "Hidden");
    assert_eq!(shown(&h), Shown::Hidden, "the menu's Hidden");
    menu(&mut h);
    item(&mut h, "Rail");
    assert_eq!(shown(&h), Shown::Rail, "the menu's Rail");
    menu(&mut h);
    item(&mut h, "Open");
    menu(&mut h);
    item(&mut h, "Float");
    let state = h.state().shell.as_ref().unwrap().left_panel_state();
    assert!(
        state.shown == Shown::Open && state.floating,
        "open and floating"
    );
}
