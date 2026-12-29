//! The drop zone (THM-35) driven as a person would: files dropped on the box come back, files dropped beside it
//! do not, a click reports browse, `accept` and `max_files` refuse with the reason under the box, a disabled
//! zone says why, hovering files light the box; and snapshots (`tests/snapshots/drop_zone_*.png`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{DroppedFileHandle, HoveredFile, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_theme::props::{DROP_ZONE_COMPACT_HEIGHT, DROP_ZONE_HEIGHT, DropZone};

/// A dropped file that is only a path.
#[derive(Debug)]
struct Fake(PathBuf);

impl egui::DroppedFile for Fake {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}

fn file(name: &str) -> DroppedFileHandle {
    Arc::new(Fake(PathBuf::from(format!("/data/{name}"))))
}

#[derive(Default)]
struct Seen {
    names: Vec<String>,
    browsed: usize,
    height: f32,
}

type Build = Box<dyn Fn(DropZone<'static>) -> DropZone<'static>>;

fn harness(
    build: impl Fn(DropZone<'static>) -> DropZone<'static> + 'static,
) -> Harness<'static, Seen> {
    let build: Build = Box::new(build);
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(320.0, 160.0))
        .build_ui_state(
            move |ui, s: &mut Seen| {
                let r = build(DropZone::new()).show(ui);
                s.height = r.response.rect.height();
                s.browsed += usize::from(r.browse);
                for f in r.files {
                    s.names
                        .push(f.path().file_name().unwrap().to_string_lossy().into_owned());
                }
            },
            Seen::default(),
        );
    h.run();
    h
}

/// Drop `names` with the pointer at `pos`.
fn drop_on(h: &mut Harness<'_, Seen>, pos: egui::Pos2, names: &[&str]) {
    h.hover_at(pos);
    h.run();
    h.input_mut()
        .dropped_files
        .extend(names.iter().map(|n| file(n)));
    h.run();
    h.run();
}

fn inside() -> egui::Pos2 {
    egui::pos2(60.0, 40.0)
}

/// 72 pt tall, 32 pt in the compact form
#[test]
fn the_box_has_the_two_heights() {
    assert_eq!(harness(|z| z).state().height, DROP_ZONE_HEIGHT);
    assert_eq!(
        harness(|z| z.compact(true)).state().height,
        DROP_ZONE_COMPACT_HEIGHT
    );
}

/// A drop on the box returns the files; a drop elsewhere in the window does not
#[test]
fn files_dropped_on_the_box_come_back() {
    let mut h = harness(|z| z);
    drop_on(&mut h, egui::pos2(60.0, 140.0), &["beside.csv"]);
    assert!(h.state().names.is_empty(), "outside the box");
    drop_on(&mut h, inside(), &["a.csv", "b.bin"]);
    assert_eq!(h.state().names, ["a.csv", "b.bin"]);
}

/// A click reports browse; the zone opens nothing itself
#[test]
fn a_click_asks_for_the_picker() {
    let mut h = harness(|z| z);
    h.get_by_label("Drop files here or click to browse").click();
    h.run();
    h.run();
    assert_eq!(h.state().browsed, 1);
}

/// `accept` refuses a file with its reason under the box; the others still come back
#[test]
fn a_refused_file_says_why() {
    let mut h = harness(|z| {
        z.accept(|f| {
            if f.path().extension().is_some_and(|e| e == "csv") {
                Ok(())
            } else {
                Err("only .csv files".to_owned())
            }
        })
    });
    drop_on(&mut h, inside(), &["a.csv", "notes.txt"]);
    assert_eq!(h.state().names, ["a.csv"]);
    h.get_by_label("\"notes.txt\" not added: only .csv files");
}

/// `max_files` takes the first files of a drop and refuses the rest
#[test]
fn a_drop_over_the_cap_is_cut() {
    let mut h = harness(|z| z.max_files(2));
    drop_on(&mut h, inside(), &["1", "2", "3"]);
    assert_eq!(h.state().names, ["1", "2"]);
    h.get_by_label("\"3\" not added: only 2 per drop");
}

/// A disabled zone takes nothing and says why on hover
#[test]
fn a_disabled_zone_takes_nothing() {
    let mut h = harness(|z| z.disabled_because(Some("import is off while capturing")));
    drop_on(&mut h, inside(), &["a.csv"]);
    h.get_by_label("Drop files here or click to browse").click();
    h.run();
    assert!(h.state().names.is_empty());
    assert_eq!(h.state().browsed, 0);
    h.hover_at(inside());
    h.run();
    h.run();
    h.get_by_label_contains("import is off while capturing");
}

/// Files hovering the window change the text, wherever the pointer is
#[test]
fn hovering_files_light_the_box() {
    let mut h = harness(|z| z);
    h.hover_at(egui::pos2(60.0, 140.0));
    for _ in 0..12 {
        h.input_mut().hovered_files.push(HoveredFile::default());
        h.step();
    }
    h.get_by_label("Release to drop");
}

fn snapshot(theme: Theme, lit: bool, name: &str) {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(300.0, 300.0))
        .with_theme(theme)
        .build_ui(move |ui| {
            let t = ve_theme::Tokens::of(ui.ctx(), theme);
            ui.painter()
                .rect_filled(ui.ctx().viewport_rect(), 0.0, t.colors.bg);
            ui.set_style(ui.ctx().style_of(theme));
            let _ = DropZone::new()
                .id_salt("a")
                .detail("any file, up to 3 at once")
                .max_files(3)
                .show(ui);
            let _ = DropZone::new()
                .id_salt("b")
                .compact(true)
                .hint("Drop .csv here or click to browse")
                .show(ui);
            let _ = DropZone::new()
                .id_salt("c")
                .compact(true)
                .disabled_because(Some("importing is off"))
                .show(ui);
        });
    h.fit_contents();
    h.run();
    if lit {
        for _ in 0..30 {
            h.input_mut().hovered_files.push(HoveredFile::default());
            h.step();
        }
    }
    h.snapshot(name);
}

#[test]
fn snapshot_dark() {
    snapshot(Theme::Dark, false, "drop_zone_dark");
}

#[test]
fn snapshot_dark_lit() {
    snapshot(Theme::Dark, true, "drop_zone_dark_lit");
}

#[test]
fn snapshot_light() {
    snapshot(Theme::Light, false, "drop_zone_light");
}
