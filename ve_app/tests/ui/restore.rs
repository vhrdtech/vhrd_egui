//! A saved layout that does not read whole (WID-28): only the broken part is lost, a widget that does not read keeps
//! its place and its data, and what the last releases saved reads whole.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use ve_app::{Shell, ShellOptions};

use crate::{MemStorage, harness, options, type_note};

/// eframe's key of the shell's desks, and of what did not read.
const DESKS: &str = "ve_app_shell";
const UNREAD: &str = "ve_shell_unread";

fn save(h: &mut Harness<'_, Shell>) -> MemStorage {
    let mut storage = MemStorage::default();
    eframe::App::save(h.state_mut(), &mut storage);
    storage
}

fn start(storage: MemStorage, options: ShellOptions) -> Harness<'static, Shell> {
    let storage: &'static MemStorage = Box::leak(Box::new(storage));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100.0, 500.0))
        .build_eframe(|cc| {
            cc.storage = Some(storage);
            Shell::new(cc, ve_widget::context::Context::new(Box::new(())), options)
        });
    h.run();
    h
}

/// The saved desks of a shell with a note "kept", changed by `change`.
fn saved(change: impl FnOnce(&mut Value)) -> MemStorage {
    let mut h = harness(options());
    type_note(&mut h, "kept");
    let mut storage = save(&mut h);
    edit(&mut storage, change);
    storage
}

fn desks(storage: &MemStorage) -> Value {
    serde_json::from_str(&storage.0[DESKS]).expect("JSON")
}

fn edit(storage: &mut MemStorage, change: impl FnOnce(&mut Value)) {
    let mut desks = desks(storage);
    change(&mut desks);
    storage.0.insert(DESKS.to_owned(), desks.to_string());
}

/// The saved slot `n` of the one desk.
fn slot(desks: &mut Value, n: usize) -> &mut Value {
    &mut desks["desks"][""][""]["widgets"]["slots"][n]
}

fn titles(h: &Harness<'_, Shell>) -> Vec<String> {
    let widgets = h.state().widgets();
    widgets.map(|w| w.widget_text().text().to_owned()).collect()
}

fn note(h: &Harness<'_, Shell>) -> String {
    let field = h.get_by_role(egui::accesskit::Role::TextInput);
    field.accesskit_node().value().unwrap_or_default()
}

/// The texts of the messages on the bottom bar.
fn told(h: &Harness<'_, Shell>) -> usize {
    h.state().messages().len()
}

#[test]
fn a_widget_that_does_not_read_keeps_its_place_and_data_until_started_afresh() {
    let old = json!({ "type": "Note", "seed": 7, "visual": "of another shape" });
    let storage = saved(|desks| slot(desks, 0)["widget"] = old.clone());
    let tree = desks(&storage)["desks"][""][""]["tree"].clone();

    let mut h = start(storage, options());
    assert_eq!(titles(&h), ["Note", "Level 0.0"], "both are there");
    h.get_by_label("Note could not be read");
    assert_eq!(told(&h), 1);
    h.snapshot("unread_widget");

    // it stays through a save and a start, told once
    let again = save(&mut h);
    let mut saved = desks(&again);
    assert_eq!(saved["desks"][""][""]["tree"], tree, "its place");
    assert_eq!(slot(&mut saved, 0)["widget"]["saved"], old, "its data");
    let mut h = start(again, options());
    assert_eq!(told(&h), 0, "known");

    h.get_by_label("Start afresh").click();
    h.run();
    type_note(&mut h, "new");
    assert_eq!(titles(&h), ["Note", "Level 0.0"]);
    let storage = save(&mut h);
    let mut saved = desks(&storage);
    assert_eq!(slot(&mut saved, 0)["widget"]["visual"]["text"], "new");
    assert_eq!(saved["desks"][""][""]["tree"], tree, "the same place");
}

#[test]
fn a_type_this_build_lacks_waits_for_one_that_has_it() {
    let old = json!({ "type": "acme::Meter", "range": 5 });
    let mut h = start(
        saved(|desks| slot(desks, 0)["widget"] = old.clone()),
        options(),
    );
    h.get_by_label("Meter could not be read");
    assert!(
        h.get_by_label("Start afresh")
            .accesskit_node()
            .is_disabled()
    );
    h.get_by_label_contains("This version has no such widget");
    h.snapshot("unread_widget_unknown");

    // a build that reads it gets the widget back
    let mut storage = save(&mut h);
    edit(&mut storage, |desks| {
        let widget = &mut slot(desks, 0)["widget"];
        assert_eq!(widget["saved"], old);
        widget["saved"] = json!({ "type": "Level", "level": 2.5, "busy": false });
    });
    assert_eq!(
        titles(&start(storage, options())),
        ["Level 2.5", "Level 0.0"]
    );
}

#[test]
fn one_bad_field_resets_that_field_alone() {
    let storage = saved(|desks| {
        slot(desks, 1)["widget"] = json!({ "type": "Level", "level": 4.5, "busy": "perhaps" });
    });
    let mut h = start(storage, options());
    assert_eq!(titles(&h), ["Note", "Level 4.5"]);
    assert_eq!(note(&h), "kept");
    assert_eq!(told(&h), 1);
    assert!(save(&mut h).0[UNREAD].contains("perhaps"), "kept beside");
}

#[test]
fn what_a_newer_build_wrote_survives_a_save_by_this_one() {
    let storage = saved(|desks| {
        desks["version"] = json!([9, 0]);
        desks["themes"] = json!(["a"]);
        desks["desks"][""][""]["pinned"] = json!(true);
        slot(desks, 1)["widget"] =
            json!({ "type": "Level", "level": 4.5, "busy": false, "unit": "mV" });
    });
    let mut h = start(storage, options());
    assert_eq!(told(&h), 0, "nothing was reset");
    let saved = save(&mut h);
    let desks_text = &saved.0[DESKS];
    for kept in ["themes", "pinned", "unit", "mV"] {
        assert!(desks_text.contains(kept), "{kept} in {desks_text}");
    }
    assert_eq!(desks(&saved)["version"], json!([9, 0]));

    // twice more: nothing piles up and nothing goes
    let mut again = start(saved, options());
    let once = desks(&save(&mut again));
    let mut again = start(save(&mut again), options());
    assert_eq!(desks(&save(&mut again)), once);
}

#[test]
fn a_tree_that_does_not_read_is_made_from_its_widgets() {
    let storage = saved(|desks| desks["desks"][""][""]["tree"] = json!({ "root": "gone" }));
    let mut h = start(storage, options());
    assert_eq!(titles(&h), ["Note", "Level 0.0"]);
    assert_eq!(told(&h), 1);
    h.get_by_label("Level 0.0");
    let saved = save(&mut h);
    assert!(saved.0[UNREAD].contains("gone"));
    assert_eq!(told(&start(saved, options())), 0);
}

#[test]
fn a_save_that_is_no_json_is_kept_beside_the_fresh_tiles() {
    let mut storage = saved(|_| {});
    storage
        .0
        .insert(DESKS.to_owned(), "{\"version\":".to_owned());
    let mut h = start(storage, options());
    assert_eq!(titles(&h), ["Note", "Level 0.0"], "the default tiles");
    assert_eq!(told(&h), 1);
    assert!(save(&mut h).0[UNREAD].contains("version"));
}

/// Raises the level of every Level by one, for each version since `from`.
fn louder(from: u32, desks: &mut Value) {
    let pages = desks.as_object_mut().expect("owners").values_mut();
    for desk in pages.flat_map(|pages| pages.as_object_mut().expect("pages").values_mut()) {
        for slot in desk["widgets"]["slots"].as_array_mut().expect("slots") {
            if slot["widget"]["type"] == "Level" {
                let level = slot["widget"]["level"].as_f64().expect("a level");
                slot["widget"]["level"] = json!(level + f64::from(2 - from));
            }
        }
    }
}

#[test]
fn a_raised_layout_version_takes_the_apps_step() {
    let options = || options().layout_version(2).migrate_layout(louder);
    let mut h = start(saved(|_| {}), options());
    assert_eq!(titles(&h), ["Note", "Level 2.0"]);
    assert_eq!((note(&h).as_str(), told(&h)), ("kept", 0));
    let h = start(save(&mut h), options());
    assert_eq!(titles(&h), ["Note", "Level 2.0"], "once");
}

/// The panes of a tile tree of one tab bar, as egui_tiles saves it.
fn tree(panes: [Value; 2]) -> Value {
    let [one, two] = panes;
    json!({
        "id": 4985599742491293774_u64, "root": 3,
        "tiles": {
            "next_tile_id": 4,
            "tiles": {
                "1": { "Pane": one },
                "2": { "Pane": two },
                "3": { "Container": { "Tabs": { "children": [1, 2], "active": 1 } } },
            },
            "invisible": [],
        },
        "height": null, "width": null,
    })
}

/// The shell formats before 4, as the versions that had them saved them.
#[test]
fn every_earlier_shell_format_opens() {
    let note = json!({ "type": "Note", "seed": {}, "visual": { "text": "old" } });
    let level = json!({ "type": "Level", "level": 1.5, "busy": false });
    let widgets = json!({ "next_id": 2, "slots": [
        { "id": 0, "widget": note, "frame": {} },
        { "id": 1, "widget": level, "frame": {} },
    ] });
    let ids = || tree([json!(0), json!(1)]);
    let formats = [
        json!({ "version": [1, 0], "tree": tree([note.clone(), level.clone()]) }),
        json!({ "version": [2, 0], "widgets": widgets, "tree": ids(), "extra": {} }),
        json!({ "version": [3, 0], "desks": { "": { "widgets": widgets, "tree": ids(), "extra": {} } } }),
    ];
    for old in formats {
        let version = old["version"].clone();
        let mut storage = MemStorage::default();
        storage.0.insert(DESKS.to_owned(), old.to_string());
        let mut h = start(storage, options());
        assert_eq!(titles(&h), ["Note", "Level 1.5"], "{version}");
        assert_eq!((crate::restore::note(&h).as_str(), told(&h)), ("old", 0));
        assert_eq!(desks(&save(&mut h))["version"], json!([4, 0]));
    }
}

/// What the last releases of an app on the shell saved, made by their own code: it reads whole, and a save writes all
/// of it again.
#[test]
fn what_the_last_releases_saved_reads_whole() {
    for (release, fixture) in [
        (
            "0.36.1",
            include_str!("../fixtures/saved/scopewright-0.36.1.json"),
        ),
        (
            "0.37.0-beta.2",
            include_str!("../fixtures/saved/scopewright-0.37.0-beta.2.json"),
        ),
    ] {
        let fixture: std::collections::HashMap<String, String> =
            serde_json::from_str(fixture).expect("a map of keys to texts");
        let mut h = start(MemStorage(fixture.clone()), options());
        assert_eq!(told(&h), 0, "{release}: nothing was reset");
        let now = save(&mut h);
        assert!(!now.0.contains_key(UNREAD), "{release}");
        for (key, text) in fixture {
            let old: Value = serde_json::from_str(&text).expect("JSON");
            let new: Value = serde_json::from_str(&now.0[&key]).expect("JSON");
            missing(&old, &new, &mut vec![release.to_owned(), key]);
        }
    }
}

/// Every value of `old` is in `new` at the same place; a field more is fine.
fn missing(old: &Value, new: &Value, at: &mut Vec<String>) {
    let mut each = |key: String, old: &Value, new: Option<&Value>| {
        at.push(key);
        let new = new.unwrap_or_else(|| panic!("{} is gone", at.join("/")));
        missing(old, new, at);
        at.pop();
    };
    match (old, new) {
        (Value::Object(old), Value::Object(new)) => {
            for (key, value) in old {
                each(key.clone(), value, new.get(key));
            }
        }
        (Value::Array(old), Value::Array(new)) => {
            assert_eq!(old.len(), new.len(), "{}", at.join("/"));
            for (n, value) in old.iter().enumerate() {
                each(n.to_string(), value, new.get(n));
            }
        }
        _ => assert_eq!(old, new, "{}", at.join("/")),
    }
}

/// What eframe 0.36.2 saved of egui: the memory opens with the theme, the zoom and the places of windows. Open headers and
/// scroll offsets go under a number of their Rust type that changes with every version of egui, and the window's place
/// has another form in 0.38: both are left out.
#[test]
fn what_egui_0_36_saved_opens() {
    use egui::{CentralPanel, CollapsingHeader, Panel, Pos2, Rect, ScrollArea, Theme, Window};
    let fixture = include_str!("../fixtures/saved/egui-0.36.2.json");
    let store = MemStorage(serde_json::from_str(fixture).expect("a map of keys to texts"));
    let ctx = egui::Context::default();
    let memory: egui::Memory = eframe::get_value(&store, "egui").expect("egui's memory reads");
    ctx.memory_mut(|m| *m = memory);
    assert_eq!(ctx.theme(), Theme::Light);
    assert_eq!(ctx.zoom_factor(), 1.25);
    let mut seen = None;
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 700.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            Panel::left("side").show(ui, |ui| ui.label("side"));
            let (header, list) = CentralPanel::default()
                .show(ui, |ui| {
                    let header = CollapsingHeader::new("More").show(ui, |ui| ui.label("shown"));
                    let list = ScrollArea::vertical()
                        .id_salt("list")
                        .max_height(100.0)
                        .show(ui, |ui| {
                            (0..100).for_each(|i| drop(ui.label(i.to_string())))
                        });
                    (header.openness, list.state.clamped_offset().y)
                })
                .inner;
            let notes = Window::new("Notes").show(ui.ctx(), |ui| ui.label("note"));
            let notes = notes.expect("the window is open").response.rect.min;
            seen.get_or_insert((header, list, notes.round()));
        });
        output.textures_delta.clear();
    }
    assert_eq!(seen, Some((0.0, 0.0, egui::pos2(423.0, 145.0))));
    let place: Option<egui_winit::WindowSettings> = eframe::get_value(&store, "window");
    assert!(place.is_none(), "{place:?}");
}
