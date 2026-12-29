//! The window in a harness, and what is in a packed report.

use std::io::{Cursor, Read as _};

use egui::accesskit::Role;
use egui::{Theme, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use ve_report_ui::{Draft, PictureSwitch, Request, Ways};
use vhrd_report::{App, Body, Field, Kind, Packed, Part, UtcSeconds};

/// Room for every part of [`draft`] at once.
pub const TALL: Vec2 = vec2(900.0, 1600.0);

/// The app around the window: it keeps what was asked for.
pub struct Host {
    pub draft: Draft,
    pub ways: Ways,
    pub requests: Vec<Request>,
}

pub type Window = Harness<'static, Host>;

pub fn all_ways() -> Ways {
    Ways {
        issue: Ok("example/app".to_owned()),
        private: Ok(()),
        file: Ok(()),
    }
}

pub fn app() -> App {
    App {
        id: "demo".to_owned(),
        version: "1.2.0".to_owned(),
        commit: "a1b2c3d".to_owned(),
    }
}

pub fn field(name: &str, value: &str) -> Field {
    Field {
        name: name.to_owned(),
        value: value.to_owned(),
    }
}

/// A report with context, versions and a log.
pub fn draft() -> Draft {
    let log = ["log one", "log secret two", "log three"];
    Draft::new(app(), UtcSeconds(1_798_136_405))
        .with_part(Part::new(
            "context",
            "Context",
            Kind::Plain,
            Body::Text("a capture was running".to_owned()),
        ))
        .with_versions(vec![field("demo", "1.2.0"), field("system", "Linux")])
        .with_part(Part::new(
            "log",
            "Last log lines",
            Kind::Plain,
            Body::Lines(log.map(str::to_owned).to_vec()),
        ))
}

/// The switches of a picture: recorded data, on, and terminal text, off.
pub fn switches() -> Vec<PictureSwitch> {
    vec![
        PictureSwitch::new(
            "recorded",
            "Recorded data in the picture",
            "Off: lanes are blank",
            Kind::Recorded,
        ),
        PictureSwitch::new(
            "terminal",
            "Terminal text in the picture",
            "On: terminals as you saw them",
            Kind::Terminal,
        ),
    ]
}

pub fn window(draft: Draft, ways: Ways, size: Vec2, theme: Theme) -> Window {
    let mut h = Harness::builder()
        // No font has the pictures of control characters (U+241B); a box stands for them.
        .allow_missing_glyphs()
        .with_context_setup(ve_theme::setup)
        .with_size(size)
        .with_theme(theme)
        .build_ui_state(
            |ui, app: &mut Host| {
                let request = app.draft.show(ui, &app.ways);
                app.requests.extend(request);
            },
            Host {
                draft,
                ways,
                requests: Vec::new(),
            },
        );
    h.run_steps(4);
    h
}

pub fn tall(draft: Draft) -> Window {
    window(draft, all_ways(), TALL, Theme::Dark)
}

pub fn click(h: &mut Window, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).click();
    h.run_steps(4);
}

/// Types `text` into the box called `label`.
pub fn type_into(h: &mut Window, role: Role, label: &str, text: &str) {
    h.get_by_role_and_label(role, label).focus();
    h.run_steps(2);
    h.get_by_role_and_label(role, label).type_text(text);
    h.run_steps(2);
}

/// Presses "Save as a file…" and gives the report the window asks to save.
pub fn save(h: &mut Window) -> Packed {
    click(h, Role::Button, "Save as a file…");
    match h.state_mut().requests.pop() {
        Some(Request::Save(report)) => report,
        other => panic!("a file to save, not {other:?}"),
    }
}

/// Every byte of every entry of `report`, unpacked, after their names.
pub fn unpacked(report: &Packed) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(report.bytes())).expect("a zip");
    let mut all = Vec::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).expect("an entry");
        all.extend_from_slice(entry.name().expect("its name").as_bytes());
        entry.read_to_end(&mut all).expect("its bytes");
    }
    all
}

pub fn holds(report: &Packed, what: &[u8]) -> bool {
    unpacked(report).windows(what.len()).any(|at| at == what)
}

/// A PNG of `width` × `height` pixels of one colour.
pub fn png(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().expect("a header");
    let pixels = rgb.repeat((width * height) as usize);
    writer.write_image_data(&pixels).expect("the pixels");
    writer.finish().expect("the end");
    bytes
}
