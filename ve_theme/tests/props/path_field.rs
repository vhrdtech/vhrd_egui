//! The path field (THM-32) driven as a person would: a step picks its path, the `…` menu lists the folded
//! steps, a click past the steps or F2 types the path, `validate` refuses with the reason under the field, Esc
//! keeps the old path, browse reports its click, a disabled field says why; and snapshots in dark and light at
//! 1x and 2x (`tests/snapshots/path_field_*.png`).

use egui::accesskit::Role;
use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::props::PathField;

/// What the field reported, kept across frames.
#[derive(Default)]
struct Seen {
    path: String,
    picked: Option<String>,
    browsed: usize,
    changed: usize,
}

fn seen(path: &str) -> Seen {
    Seen {
        path: path.to_owned(),
        ..Seen::default()
    }
}

fn field_harness(
    state: Seen,
    width: f32,
    build: impl Fn(PathField<'_>) -> PathField<'_> + 'static,
) -> Harness<'static, Seen> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(width, 200.0))
        .build_ui_state(
            move |ui, s: &mut Seen| {
                let r = build(PathField::new(&mut s.path)).show(ui);
                if let Some(p) = r.picked {
                    s.picked = Some(p);
                }
                s.browsed += usize::from(r.browse);
                s.changed += usize::from(r.response.changed());
            },
            state,
        );
    h.run();
    h
}

/// A press and release at `pos`.
fn click_at(h: &mut Harness<'_, Seen>, pos: egui::Pos2) {
    h.hover_at(pos);
    h.run();
    h.drag_at(pos);
    h.run();
    h.drop_at(pos);
    h.run();
}

fn settle(h: &mut Harness<'_, Seen>) {
    for _ in 0..3 {
        h.run();
    }
}

/// A step returns the path through it; the last step is plain text and not a link
#[test]
fn a_step_picks_its_path() {
    let mut h = field_harness(seen("/home/ana/data"), 400.0, |f| f);
    h.get_by_label("ana").click();
    settle(&mut h);
    assert_eq!(h.state().picked.as_deref(), Some("/home/ana"));
    assert_eq!(
        h.state().path,
        "/home/ana/data",
        "a pick leaves the path to the caller"
    );
    assert_eq!(h.get_by_label("/").accesskit_node().role(), Role::Link);
    assert_eq!(h.get_by_label("data").accesskit_node().role(), Role::Label);
}

/// Steps that do not fit fold into `…`; its menu lists every folded step, and one picks its path
#[test]
fn the_fold_lists_the_middle_steps() {
    let mut h = field_harness(seen("/srv/lab/data/2026/12/rig-a/run-14/raw"), 220.0, |f| f);
    h.get_by_label("/");
    h.get_by_label("raw");
    assert!(h.query_by_label("data").is_none(), "folded, not drawn");
    h.get_by_label("…").click();
    settle(&mut h);
    h.get_by_label("lab");
    h.get_by_label("data").click();
    settle(&mut h);
    assert_eq!(h.state().picked.as_deref(), Some("/srv/lab/data"));
}

/// A click past the steps opens the text box; Enter applies a valid path
#[test]
fn a_click_past_the_steps_types_the_path() {
    let mut h = field_harness(seen("/a/b"), 400.0, |f| f.label("Folder"));
    let field = h.get_by_label("Folder").rect();
    click_at(&mut h, field.right_center() - vec2(20.0, 0.0));
    settle(&mut h);
    let edit = h.get_by_role(Role::TextInput);
    edit.type_text("/c");
    h.run();
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(h.state().path, "/a/b/c");
    assert_eq!(h.state().changed, 1);
    assert!(h.query_by_role(Role::TextInput).is_none(), "back to steps");
    h.get_by_label("c");
}

/// F2 on the focused field edits; a refused path keeps the box open with the reason; Esc keeps the old path
#[test]
fn f2_edits_validate_refuses_and_esc_cancels() {
    let mut h = field_harness(seen("/a"), 400.0, |f| {
        f.label("Folder").validate(|p| {
            if p.starts_with('/') {
                Ok(())
            } else {
                Err("not an absolute path".to_owned())
            }
        })
    });
    h.get_by_label("Folder").focus();
    h.run();
    h.key_press(egui::Key::F2);
    settle(&mut h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_by_role(Role::TextInput).type_text("relative");
    h.run();
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(h.state().path, "/a");
    h.get_by_label("not an absolute path");
    assert!(h.query_by_role(Role::TextInput).is_some(), "still editing");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(h.state().path, "/a");
    assert_eq!(h.state().changed, 0);
    assert!(h.query_by_role(Role::TextInput).is_none());
    assert!(h.query_by_label("not an absolute path").is_none());
}

/// The browse button only reports its click
#[test]
fn browse_reports_its_click() {
    let mut h = field_harness(seen("/a/b"), 400.0, |f| f.browse("Choose a folder…"));
    h.get_by_label("Browse…").click();
    settle(&mut h);
    assert_eq!(h.state().browsed, 1);
    assert!(
        h.query_by_role(Role::TextInput).is_none(),
        "browse does not edit"
    );
}

/// A disabled field neither picks nor edits nor browses, and says why on its steps and its button
#[test]
fn disabled_says_why() {
    let why = "the settings tree is still loading";
    let mut h = field_harness(seen("Settings › Display › Colours"), 400.0, move |f| {
        f.separator('›')
            .browse("Choose a page…")
            .disabled_because(Some(why))
    });
    assert!(h.get_by_label("Path").accesskit_node().is_disabled());
    h.get_by_label("Settings").click();
    settle(&mut h);
    h.get_by_label("Browse…").click();
    settle(&mut h);
    let field = h.get_by_label("Path").rect();
    click_at(&mut h, field.center());
    settle(&mut h);
    let s = h.state();
    assert_eq!((s.picked.as_deref(), s.browsed), (None, 0));
    assert!(h.query_by_role(Role::TextInput).is_none());
    h.get_by_label("Settings").hover();
    for _ in 0..8 {
        h.step();
    }
    h.get_by_label(why);
}

fn snapshot(theme: Theme, ppp: f32, name: &str) {
    let mut paths = [
        "/home/ana/captures/bench-2/can0".to_owned(),
        "/srv/lab/data/2026/12/rig-a/run-14/raw".to_owned(),
        "can0.motor.config.current_limit".to_owned(),
        String::new(),
        "Settings › Display › Colours".to_owned(),
    ];
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(300.0, 400.0))
        .with_theme(theme)
        .with_pixels_per_point(ppp)
        .build_ui(move |ui| {
            let t = ve_theme::Tokens::of(ui.ctx(), theme);
            ui.painter()
                .rect_filled(ui.ctx().viewport_rect(), 0.0, t.colors.bg);
            ui.set_style(ui.ctx().style_of(theme));
            let [folder, deep, node, empty, page] = &mut paths;
            let r = PathField::new(folder)
                .label("Folder")
                .browse("Choose the capture folder…")
                .validate(|_| Ok(()))
                .show(ui);
            assert!(r.picked.is_none(), "nothing is clicked in a snapshot");
            let r = PathField::new(deep).show(ui);
            assert!(r.picked.is_none(), "nothing is clicked in a snapshot");
            let r = PathField::new(node).separator('.').label("Node").show(ui);
            assert!(r.picked.is_none(), "nothing is clicked in a snapshot");
            let r = PathField::new(empty).browse("Choose a file…").show(ui);
            assert!(r.picked.is_none(), "nothing is clicked in a snapshot");
            let r = PathField::new(page)
                .separator('›')
                .disabled_because(Some("loading"))
                .show(ui);
            assert!(r.picked.is_none(), "nothing is clicked in a snapshot");
        });
    h.fit_contents();
    h.run();
    h.snapshot(name);
}

#[test]
fn snapshot_dark_1x() {
    snapshot(Theme::Dark, 1.0, "path_field_dark_1x");
}

#[test]
fn snapshot_dark_2x() {
    snapshot(Theme::Dark, 2.0, "path_field_dark_2x");
}

#[test]
fn snapshot_light_1x() {
    snapshot(Theme::Light, 1.0, "path_field_light_1x");
}

#[test]
fn snapshot_light_2x() {
    snapshot(Theme::Light, 2.0, "path_field_light_2x");
}
