//! The top bar's document tabs (CHR-38) driven through egui_kittest as a person would: pick, close by the
//! close button and by a middle click, add, and the fold of the tabs that do not fit. The bar only reports;
//! the harness plays the app and applies what it reports. The search field stays centred beside the tabs
//! (CHR-42) while it fits whole, then narrows and moves right before a tab folds (CHR-45). Snapshots `doc_tabs_{dark,light}`: bars of 1600 points with no, one and three documents (one unsaved,
//! one tagged and coloured) over a narrow one with the fold's menu open. After an intended visual change:
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test ui doc_tabs`.

use std::cell::RefCell;
use std::rc::Rc;

use egui::accesskit::{Role, Toggled};
use egui::{Color32, Event, Modifiers, PointerButton, Pos2, Theme, UiBuilder, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_basics::BuildInfo;
use ve_basics::actions::{Action, Actions};
use ve_theme::Tokens;
use ve_theme::topbar::{
    Brand, Desktop, DocTab, DocTabs, FIELD_LABEL, Folded, Logo, MENU_LABEL, TopBar, TopBarSettings,
    close_label, palette_action,
};

const INFO: BuildInfo = BuildInfo {
    name: "scopewright",
    version: "0.4.0",
    git_sha: "dfd23ca",
    build_time: "17 Dec 2026 10:00",
    debug: false,
    commit_unix: None,
};
const NEW: &str = "New project";
const STEP_DT: f32 = 0.05;
const TOOLTIP_STEPS: usize = 16;
/// A bar wide enough for the three documents' tabs beside the centred field.
const ROOMY: f32 = 2400.0;
/// A bar where the field stands centred, with the focused tab and the fold beside it.
const WIDE: f32 = 1600.0;

/// One bar of the harness: its width and how many of the app's documents it shows, from the first.
#[derive(Clone, Copy)]
struct Row {
    width: f32,
    docs: usize,
}

/// A bar of `width` with every document.
fn all(width: f32) -> Row {
    Row {
        width,
        docs: usize::MAX,
    }
}

/// An open document as the app keeps it.
#[derive(Clone)]
struct Doc {
    id: String,
    name: String,
    dirty: bool,
    tag: bool,
}

fn doc(id: &str, name: &str) -> Doc {
    Doc {
        id: id.to_owned(),
        name: name.to_owned(),
        dirty: false,
        tag: false,
    }
}

/// The app: its documents, the focused one, the closes it was asked for, and what the bars folded.
struct App {
    docs: Vec<Doc>,
    focused: String,
    closes: Vec<String>,
    news: usize,
    folded: Vec<Folded>,
    renames: Vec<(String, String)>,
}

fn three() -> Vec<Doc> {
    vec![
        Doc {
            dirty: true,
            ..doc("a", "bench-18nov2026.wwt")
        },
        doc("b", "rig.wwt"),
        Doc {
            tag: true,
            ..doc("c", "field-test.wwt")
        },
    ]
}

/// A harness drawing one bar per row of `rows`, stacked, over the app `docs` with `focused`.
fn harness(
    docs: Vec<Doc>,
    focused: &str,
    rows: &[Row],
    theme: Theme,
) -> (Harness<'static>, Rc<RefCell<App>>) {
    let app = Rc::new(RefCell::new(App {
        docs,
        focused: focused.to_owned(),
        closes: Vec::new(),
        news: 0,
        folded: Vec::new(),
        renames: Vec::new(),
    }));
    let state = app.clone();
    let rows = rows.to_vec();
    let window = rows.iter().map(|r| r.width).fold(640.0, f32::max);
    let mut acts: Vec<Actions> = rows
        .iter()
        .map(|_| {
            Actions::from_list([
                Action::new("file.open", "Open").group("File"),
                Action::new("help.about", "About").group("Help"),
                palette_action(),
            ])
        })
        .collect();
    let settings = TopBarSettings::default();
    let mut h = Harness::builder()
        .with_context_setup(|ctx| {
            ve_theme::setup_with(ctx, Tokens::dark(), Tokens::light());
        })
        .with_size(vec2(window, rows.len() as f32 * 52.0 + 8.0).max(vec2(0.0, 320.0)))
        .with_step_dt(STEP_DT)
        .with_theme(theme)
        .build_ui(move |ui| {
            let full = ui.ctx().viewport_rect();
            let t = Tokens::of_ui(ui);
            ui.painter().rect_filled(full, 0.0, t.colors.bg);
            state.borrow_mut().folded.clear();
            ui.scope_builder(UiBuilder::new().max_rect(full), |ui| {
                ui.spacing_mut().item_spacing.y = t.space.l;
                for (i, (row, acts)) in rows.iter().zip(acts.iter_mut()).enumerate() {
                    let w = row.width;
                    ui.push_id(i, |ui| {
                        ui.allocate_ui(vec2(w, t.chrome.top_bar), |ui| {
                            ui.set_max_width(w);
                            let out = {
                                let app = state.borrow();
                                let brand =
                                    Brand::new("Scopewright", &INFO).logo(Logo::Placeholder("sw"));
                                let mut tabs = DocTabs::new()
                                    .kind("projects")
                                    .new_button(NEW)
                                    .focused(&app.focused);
                                for d in app.docs.iter().take(row.docs) {
                                    let mut tab = DocTab::new(&d.id, &d.name)
                                        .path("~/captures")
                                        .dirty(d.dirty);
                                    if d.tag {
                                        tab = tab
                                            .tag("read-only", "Another Scopewright writes it")
                                            .color(Color32::from_rgb(0x3d, 0x9b, 0x6e));
                                    }
                                    tab = if d.tag {
                                        tab.rename_off("Another Scopewright writes it")
                                    } else {
                                        tab.renamable(12)
                                    };
                                    tabs = tabs.tab(tab);
                                }
                                TopBar::new(&brand, &settings)
                                    .desktop(Desktop::Tiling)
                                    .menus(acts)
                                    .documents(tabs)
                                    .show(ui)
                            };
                            let mut app = state.borrow_mut();
                            app.folded.push(out.folded);
                            let d = out.documents;
                            if let Some(id) = d.picked {
                                app.focused = id;
                            }
                            if let Some(id) = d.close {
                                app.closes.push(id.clone());
                                app.docs.retain(|x| x.id != id);
                            }
                            if let Some(r) = d.rename {
                                app.renames.push((r.document.clone(), r.name.clone()));
                                if let Some(x) = app.docs.iter_mut().find(|x| x.id == r.document) {
                                    x.name = r.name;
                                }
                            }
                            if d.new {
                                app.news += 1;
                                let n = app.news;
                                app.docs
                                    .push(doc(&format!("new{n}"), &format!("untitled-{n}")));
                            }
                        });
                    });
                }
            });
        });
    h.run();
    (h, app)
}

/// A double-click with the primary button at `p`.
fn double_click(h: &mut Harness<'_>, p: Pos2) {
    h.hover_at(p);
    h.step();
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos: p,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            h.step();
        }
    }
    h.run();
}

/// A press and release of `key`.
fn key(h: &mut Harness<'_>, key: egui::Key) {
    for pressed in [true, false] {
        h.event(Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run();
}

/// A press and release of `button` at `p`.
fn press(h: &mut Harness<'_>, p: Pos2, button: PointerButton) {
    h.hover_at(p);
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: p,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run();
}

/// The centre of the node labelled `label` with `role`.
fn at(h: &Harness<'_>, label: &str, role: Role) -> Pos2 {
    h.query_all_by_label(label)
        .find(|n| n.accesskit_node().role() == role)
        .unwrap_or_else(|| panic!("no {role:?} {label}"))
        .rect()
        .center()
}

fn click(h: &mut Harness<'_>, label: &str, role: Role) {
    let p = at(h, label, role);
    press(h, p, PointerButton::Primary);
}

#[test]
fn a_click_on_a_tab_picks_it() {
    let (mut h, app) = harness(three(), "a", &[all(ROOMY)], Theme::Dark);
    assert_eq!(
        app.borrow().folded[0].tabs,
        0,
        "three tabs fit beside the field"
    );
    let tab = h.query_by_label("rig.wwt").expect("the tab of rig.wwt");
    assert_eq!(tab.accesskit_node().toggled(), Some(Toggled::False));
    let focused = h
        .query_by_label("bench-18nov2026.wwt")
        .expect("the focused tab");
    assert_eq!(focused.accesskit_node().toggled(), Some(Toggled::True));
    let p = tab.rect().center();
    press(&mut h, p, PointerButton::Primary);
    assert_eq!(app.borrow().focused, "b");
    assert!(app.borrow().closes.is_empty());
}

/// A double-click opens the tab's name for editing with the name selected; typing replaces it and Enter keeps it.
#[test]
fn a_double_click_renames_a_tab_in_place_and_enter_keeps_it() {
    let (mut h, app) = harness(three(), "a", &[all(ROOMY)], Theme::Dark);
    let p = h
        .query_by_label("rig.wwt")
        .expect("the tab")
        .rect()
        .center();
    double_click(&mut h, p);
    h.event(Event::Text("bench".to_owned()));
    h.run();
    h.snapshot_options("doc_tabs_renaming", &exact());
    key(&mut h, egui::Key::Enter);
    assert_eq!(app.borrow().renames, [("b".to_owned(), "bench".to_owned())]);
    assert!(
        h.query_by_label("bench").is_some(),
        "the tab shows the new name"
    );
}

#[test]
fn escape_drops_an_edit_and_an_unchanged_name_is_not_reported() {
    let (mut h, app) = harness(three(), "a", &[all(ROOMY)], Theme::Dark);
    let p = h
        .query_by_label("rig.wwt")
        .expect("the tab")
        .rect()
        .center();
    double_click(&mut h, p);
    h.event(Event::Text("bench".to_owned()));
    h.run();
    key(&mut h, egui::Key::Escape);
    assert!(app.borrow().renames.is_empty(), "Escape drops the text");
    assert!(h.query_by_label("rig.wwt").is_some(), "the old name stays");
    double_click(&mut h, p);
    key(&mut h, egui::Key::Enter);
    assert!(
        app.borrow().renames.is_empty(),
        "the same name reports nothing"
    );
}

#[test]
fn a_tab_with_rename_off_does_not_edit_and_says_why() {
    let (mut h, app) = harness(three(), "a", &[all(ROOMY)], Theme::Dark);
    let p = h
        .query_by_label("field-test.wwt")
        .expect("the tab")
        .rect()
        .center();
    double_click(&mut h, p);
    h.event(Event::Text("x".to_owned()));
    key(&mut h, egui::Key::Enter);
    assert!(app.borrow().renames.is_empty());
    h.hover_at(p);
    for _ in 0..TOOLTIP_STEPS {
        h.step();
    }
    assert!(
        h.query_by_label_contains("Cannot rename: Another Scopewright writes it")
            .is_some()
    );
}

#[test]
fn the_close_button_and_a_middle_click_ask_to_close() {
    let (mut h, app) = harness(three(), "a", &[all(ROOMY)], Theme::Dark);
    click(&mut h, &close_label("rig.wwt"), Role::Button);
    assert_eq!(app.borrow().closes, ["b"]);
    assert_eq!(app.borrow().focused, "a", "closing does not pick");
    let p = h
        .query_by_label("field-test.wwt")
        .expect("the tab of field-test.wwt")
        .rect()
        .center();
    press(&mut h, p, PointerButton::Middle);
    assert_eq!(app.borrow().closes, ["b", "c"]);
    assert!(h.query_by_label("field-test.wwt").is_none());
}

#[test]
fn the_new_button_asks_for_a_document() {
    let (mut h, app) = harness(three(), "a", &[all(ROOMY)], Theme::Dark);
    click(&mut h, NEW, Role::Button);
    assert_eq!(app.borrow().news, 1);
    assert!(h.query_by_label("untitled-1").is_some());
}

#[test]
fn a_tab_shows_its_path_state_and_tag_on_hover() {
    let (mut h, _) = harness(three(), "a", &[all(ROOMY)], Theme::Dark);
    let p = h
        .query_by_label("field-test.wwt")
        .expect("tab")
        .rect()
        .center();
    h.hover_at(p);
    for _ in 0..TOOLTIP_STEPS {
        h.step();
    }
    assert!(h.query_by_label_contains("~/captures").is_some());
    assert!(
        h.query_by_label_contains("Another Scopewright writes it")
            .is_some()
    );
}

/// With no and one document the search field stays a full box centred on the bar, and the tab ends before it.
/// With three, the field narrows to its least and moves right so that every tab stands (CHR-45).
#[test]
fn the_field_stays_centred_beside_the_tabs() {
    let rows: Vec<Row> = [0, 1, 3]
        .into_iter()
        .map(|docs| Row { width: WIDE, docs })
        .collect();
    let (h, app) = harness(three(), "c", &rows, Theme::Dark);
    let fields: Vec<egui::Rect> = h
        .query_all_by_label(FIELD_LABEL)
        .map(|n| n.rect())
        .collect();
    assert_eq!(fields.len(), 3, "a field in every bar");
    let c = Tokens::dark().chrome;
    for f in &fields[..2] {
        assert!(
            (f.center().x - WIDE / 2.0).abs() < 1.0,
            "the field is centred: {f:?}"
        );
        assert!((f.width() - c.field_width).abs() < 1.0, "and whole: {f:?}");
    }
    assert!(
        (fields[2].width() - c.field_width_min).abs() < 1.0,
        "beside three tabs the field narrows to its least: {:?}",
        fields[2]
    );
    let folded: Vec<usize> = app.borrow().folded.iter().map(|f| f.tabs).collect();
    assert_eq!(folded, [0, 0, 0], "every tab stands");
    for name in ["bench-18nov2026.wwt", "rig.wwt", "field-test.wwt"] {
        for tab in h.query_all_by_label(name) {
            let tab = tab.rect();
            let field = fields
                .iter()
                .find(|f| (f.center().y - tab.center().y).abs() < 1.0)
                .expect("the field of the tab's bar");
            assert!(tab.right() < field.left(), "{name} ends before the field");
        }
    }
}

/// Narrow, the focused tab stays and the rest fold under a control that says what it holds; its menu lists
/// every document and a pick there focuses it.
#[test]
fn tabs_that_do_not_fit_fold_into_a_menu_of_every_document() {
    let (mut h, app) = harness(three(), "c", &[all(560.0)], Theme::Dark);
    let folded = app.borrow().folded[0];
    assert_eq!(folded.tabs, 2, "{folded:?}");
    assert!(
        h.query_by_label("field-test.wwt").is_some(),
        "the focused tab stays"
    );
    assert!(h.query_by_label("rig.wwt").is_none());
    click(&mut h, "2 more projects", Role::Button);
    for name in ["bench-18nov2026.wwt", "rig.wwt", "field-test.wwt"] {
        assert!(
            h.query_all_by_label(name).count() >= 1,
            "{name} in the menu"
        );
    }
    let p = h
        .query_by_label("rig.wwt")
        .expect("rig.wwt in the menu")
        .rect()
        .center();
    press(&mut h, p, PointerButton::Primary);
    assert_eq!(app.borrow().focused, "b");
}

/// Narrower still, the tabs leave the bar for a submenu of the menu button's menu, with the new entry.
#[test]
fn at_the_narrowest_the_tabs_are_a_submenu() {
    let (mut h, app) = harness(three(), "a", &[all(130.0)], Theme::Dark);
    let folded = app.borrow().folded[0];
    assert!(folded.tabs_in_menu, "{folded:?}");
    assert!(h.query_by_label(&close_label("rig.wwt")).is_none());
    let menu = ["Scopewright", "Scopewright: Menu", MENU_LABEL]
        .into_iter()
        .find(|l| h.query_all_by_label(l).next().is_some())
        .expect("a menu button");
    click(&mut h, menu, Role::Button);
    let p = at(&h, "Projects", Role::Button);
    h.hover_at(p);
    for _ in 0..TOOLTIP_STEPS {
        h.step();
    }
    click(&mut h, NEW, Role::Button);
    assert_eq!(app.borrow().news, 1);
}

/// No pixel may differ (see the top bar's tests for the rasterisers).
fn exact() -> SnapshotOptions {
    SnapshotOptions::new().threshold(0.0).max_failed_pixels(0)
}

#[test]
fn doc_tabs_snapshots() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let rows = [
            Row {
                width: WIDE,
                docs: 0,
            },
            Row {
                width: WIDE,
                docs: 1,
            },
            all(WIDE),
            all(640.0),
        ];
        let (mut h, _) = harness(three(), "b", &rows, theme);
        click(&mut h, "2 more projects", Role::Button);
        h.event(Event::PointerGone);
        h.run();
        h.snapshot_options(format!("doc_tabs_{name}"), &exact());
        results.extend(h.take_snapshot_results());
    }
}
