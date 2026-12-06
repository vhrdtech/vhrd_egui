//! The app's places as the left panel ([`ve_shell::Slots::nav`], CHR-18): a list of icons and names whose pick
//! fills the centre, a rail of the icons collapsed, the top-bar toggle hidden, the pick kept across runs.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_shell::{Load, MemoryStorage, Shell, Slots, Tab};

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

    pick(&mut h, "Collapse Places");
    assert!(shows(&h, "Open Places"), "on its rail");
    assert!(
        shows(&h, "Files") && shows(&h, "Jobs"),
        "every place's icon"
    );
    pick(&mut h, "Files");
    assert!(
        shows(&h, "centre shows files"),
        "a rail icon picks its place"
    );
    assert!(shows(&h, "Open Places"), "and the panel stays on its rail");

    click(&mut h, "Left panel");
    assert!(!shows(&h, "Files") && !shows(&h, "Open Places"), "hidden");
    assert!(shows(&h, "centre shows files"), "the centre stays");
    click(&mut h, "Left panel");
    assert!(shows(&h, "Open Places"), "back on its rail");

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
    pick(&mut h, "Collapse Places");
    h.state_mut().shell.as_mut().unwrap().pick_left_tab("jobs");
    h.run();
    assert!(shows(&h, "centre shows jobs"));
    assert!(shows(&h, "Open Places"), "still on its rail");
}
