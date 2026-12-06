//! Headless UI tests of the bit views through egui_kittest, on the demo's layouts.
//!
//! After an intended visual change: `UPDATE_SNAPSHOTS=1 cargo test -p ve_demo --test it` and commit the PNGs
//! under `tests/snapshots/`.

use ve_demo::pages::bits as demo;

use std::cell::RefCell;
use std::rc::Rc;

use egui::accesskit::Role;
use egui::{Key, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};
use ve_bits::{
    BitFigure, BitStrip, BitStyle, BitsResponse, Edit, FieldTable, Grouping, View, Word,
};

/// A few anti-aliased pixels differ between the PCs' wgpu renderers; a real change moves far more.
fn tolerant() -> egui_kittest::SnapshotOptions {
    egui_kittest::SnapshotOptions::new().max_failed_pixels(20)
}

/// What a test's view saw last frame.
#[derive(Default)]
struct Seen {
    bytes: Vec<u8>,
    edits: Vec<Edit>,
    hovered: Option<usize>,
}

fn seen(bytes: Vec<u8>) -> Rc<RefCell<Seen>> {
    Rc::new(RefCell::new(Seen {
        bytes,
        ..Seen::default()
    }))
}

fn record(s: &RefCell<Seen>, r: BitsResponse) {
    let mut s = s.borrow_mut();
    s.hovered = r.hovered;
    if let Some(e) = r.edit {
        s.edits.push(e);
    }
}

/// The centre of bit cell `pos` (7 the most significant, on the left) of a byte drawn at `byte`.
fn cell(byte: egui::Rect, pos: u8) -> Pos2 {
    let st = BitStyle::default();
    pos2(
        byte.left() + (f32::from(7 - pos) + 0.5) * st.cell.x,
        byte.top() + st.cell.y * 0.5,
    )
}

fn click_at(h: &mut Harness<'_>, p: Pos2) {
    h.hover_at(p);
    h.run();
    h.event(egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run();
}

/// Replaces the text of the edit box labelled `label` with `text` and presses Enter.
fn type_into(h: &mut Harness<'_>, label: &str, text: &str) {
    h.get(by().role(Role::TextInput).label(label)).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.run();
    h.get(by().role(Role::TextInput).label(label))
        .type_text(text);
    h.run();
    h.key_press(Key::Enter);
    h.run();
}

#[test]
fn every_byte_is_named_with_its_hex() {
    let (layout, bytes) = demo::reading();
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 120.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            BitStrip::new(&layout, &bytes).show(ui);
        });
    h.run();
    for (i, b) in [0x72, 0x6f, 0x6f, 0x66, 0x66, 0x08, 0x80, 0x30, 0x04]
        .iter()
        .enumerate()
    {
        h.get_by_label(&format!("byte {i}: 0x{b:02X}"));
    }
}

#[test]
fn a_short_buffer_shows_its_missing_byte() {
    let (layout, bytes) = demo::reading();
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 120.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            BitStrip::new(&layout, &bytes[..8]).show(ui);
        });
    h.run();
    h.get_by_label("byte 8: missing");
}

#[test]
fn a_click_flips_the_bit_under_it() {
    let (layout, bytes) = demo::reading();
    let s = seen(bytes);
    let view = s.clone();
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 120.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            let mut bytes = view.borrow().bytes.clone();
            let r = BitStrip::editable(&layout, &mut bytes).show(ui);
            view.borrow_mut().bytes = bytes;
            record(&view, r);
        });
    h.run();
    let byte6 = h.get_by_label("byte 6: 0x80").rect();
    click_at(&mut h, cell(byte6, 7));
    let s = s.borrow();
    assert_eq!(
        s.bytes[6], 0x00,
        "bit 48, the Some flag of humidity, is cleared"
    );
    assert_eq!(s.edits.len(), 1);
    assert_eq!(s.edits[0].label, "Flip bit 48 of humidity is Some");
    assert_eq!(
        s.edits[0].before[6], 0x80,
        "the edit keeps the bytes before it"
    );
}

#[test]
fn a_read_only_bit_does_not_flip() {
    let (layout, bytes) = demo::uart_control();
    let s = seen(bytes.clone());
    let view = s.clone();
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 160.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            let mut bytes = view.borrow().bytes.clone();
            let r = ve_bits::BitRegister::editable(&layout, &mut bytes)
                .word(Word::W32)
                .show(ui);
            view.borrow_mut().bytes = bytes;
            record(&view, r);
        });
    h.run();
    let row = h.get_by_label("word 0 bits 31-0: 0x8045_800D").rect();
    let st = BitStyle::default();
    // BUSY is bit 31, the leftmost cell; EN is bit 0, the rightmost of the fourth byte.
    let y = row.top() + st.cell.y * 0.5;
    click_at(&mut h, pos2(row.left() + st.cell.x * 0.5, y));
    assert_eq!(s.borrow().bytes, bytes, "BUSY is read-only");
    let en_x = row.left() + 31.0 * st.cell.x + 3.0 * st.byte_gap + st.cell.x * 0.5;
    click_at(&mut h, pos2(en_x, y));
    assert_eq!(s.borrow().bytes[0], 0x0c, "EN is cleared");
    assert_eq!(s.borrow().edits[0].field, Some(0));
}

#[test]
fn a_typed_value_sets_the_field() {
    let (layout, bytes) = demo::reading();
    let s = seen(bytes);
    let view = s.clone();
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 320.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            let mut bytes = view.borrow().bytes.clone();
            let r = FieldTable::editable(&layout, &mut bytes).show(ui);
            view.borrow_mut().bytes = bytes;
            record(&view, r);
        });
    h.run();
    type_into(&mut h, "humidity", "50");
    let s = s.borrow();
    assert_eq!(s.bytes[7], 50);
    assert_eq!(
        s.edits.last().map(|e| e.label.as_str()),
        Some("Set humidity to 50")
    );
}

#[test]
fn a_value_out_of_range_says_so_beside_the_field() {
    let (layout, bytes) = demo::reading();
    let s = seen(bytes.clone());
    let view = s.clone();
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 320.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            let mut bytes = view.borrow().bytes.clone();
            let r = FieldTable::editable(&layout, &mut bytes).show(ui);
            view.borrow_mut().bytes = bytes;
            record(&view, r);
        });
    h.run();
    type_into(&mut h, "humidity", "300");
    h.get_by_label("300 is outside 0 to 255");
    assert_eq!(s.borrow().bytes, bytes, "nothing is written");
}

#[test]
fn hovering_a_row_names_its_field() {
    let (layout, bytes) = demo::reading();
    let s = seen(bytes);
    let view = s.clone();
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 420.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            let bytes = view.borrow().bytes.clone();
            let r = BitFigure::new(&layout, &bytes).show(ui);
            record(&view, r);
        });
    h.run();
    h.get_by_label("temperature").hover();
    h.run();
    assert_eq!(s.borrow().hovered, Some(1));
}

fn demo_harness(dark: bool, scale: f32) -> Harness<'static> {
    let mut d = demo::Demo::new();
    d.scale = scale;
    let mut h = Harness::builder()
        .with_size(vec2(1100.0, 1850.0 * scale.max(1.0)))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            ui.ctx().set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            d.cut = true;
            d.ui(ui);
        });
    h.run();
    h
}

#[test]
fn snapshot_demo_dark() {
    let mut h = demo_harness(true, 1.5);
    // A bit of temperature under the pointer: its colours swap, the field lights up in the table too.
    let byte = h.get_by_label("byte 4: 0x66").rect();
    h.hover_at(pos2(byte.left() + byte.width() * 0.3, byte.top() + 8.0));
    h.run();
    h.snapshot_options("demo_dark", &tolerant());
}

#[test]
fn snapshot_demo_light() {
    let mut h = demo_harness(false, 1.0);
    h.snapshot_options("demo_light", &tolerant());
}

#[test]
fn the_scale_grows_the_bits() {
    let (layout, bytes) = demo::reading();
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 300.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            BitStrip::new(&layout, &bytes).id_salt("one").show(ui);
            BitStrip::new(&layout, &bytes)
                .id_salt("two")
                .style(BitStyle::default().with_scale(2.0))
                .show(ui);
        });
    h.run();
    let widths: Vec<f32> = h
        .get_all_by_label("byte 0: 0x72")
        .map(|n| n.rect().width())
        .collect();
    assert_eq!(widths.len(), 2);
    assert!((widths[1] - 2.0 * widths[0]).abs() < 0.5, "{widths:?}");
}

#[test]
fn a_click_in_an_octal_part_flips_its_bit() {
    let (layout, bytes) = demo::reading();
    let s = seen(bytes);
    let view = s.clone();
    let mut h = Harness::builder()
        .with_size(vec2(900.0, 120.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            let mut bytes = view.borrow().bytes.clone();
            let r = BitStrip::editable(&layout, &mut bytes)
                .grouping(Grouping::Octal)
                .show(ui);
            view.borrow_mut().bytes = bytes;
            record(&view, r);
        });
    h.run();
    let byte8 = h.get_by_label("byte 8: 0x04").rect();
    let st = BitStyle::default();
    // Bit 2 is the left cell of the last part: five cells and two gaps in.
    let x = byte8.left() + 5.5 * st.cell.x + 2.0 * st.group_gap;
    click_at(&mut h, pos2(x, byte8.top() + st.cell.y * 0.5));
    let s = s.borrow();
    assert_eq!(
        s.bytes[8], 0x00,
        "bit 2 of byte 8, in the length of station, is cleared"
    );
    assert_eq!(s.edits.len(), 1);
}

#[test]
fn split_bytes_are_wider_by_their_gaps() {
    let (layout, bytes) = demo::reading();
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 300.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            for g in Grouping::ALL {
                BitStrip::new(&layout, &bytes)
                    .id_salt(g)
                    .grouping(g)
                    .show(ui);
            }
        });
    h.run();
    let widths: Vec<f32> = h
        .get_all_by_label("byte 0: 0x72")
        .map(|n| n.rect().width())
        .collect();
    let gap = BitStyle::default().group_gap;
    assert_eq!(widths.len(), 3);
    assert!(
        (widths[1] - widths[0] - gap).abs() < 0.5,
        "nibbles: {widths:?}"
    );
    assert!(
        (widths[2] - widths[0] - 2.0 * gap).abs() < 0.5,
        "octal: {widths:?}"
    );
}

#[test]
fn snapshot_groupings() {
    let (layout, bytes) = demo::reading();
    let mut h = Harness::builder()
        .with_size(vec2(1000.0, 300.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            ui.ctx().set_theme(egui::Theme::Dark);
            for g in Grouping::ALL {
                BitStrip::new(&layout, &bytes[..8])
                    .id_salt(g)
                    .grouping(g)
                    .bytes_per_row(9)
                    .show(ui);
            }
        });
    h.run();
    h.snapshot_options("groupings", &tolerant());
}

#[test]
fn the_register_view_names_its_rows() {
    let (layout, bytes) = demo::uart_control();
    let mut h = Harness::builder()
        .with_size(vec2(300.0, 400.0))
        .build_ui(move |ui| {
            ve_theme::setup(ui.ctx());
            BitFigure::new(&layout, &bytes)
                .view(View::Register(Word::W32))
                .show(ui);
        });
    h.run();
    // Too narrow for 32 cells: the word splits into rows of 16 or 8.
    assert!(
        h.query_by_label("word 0 bits 31-0: 0x8045_800D").is_none(),
        "a narrow view splits the word"
    );
    h.get_by(|n| {
        n.label()
            .is_some_and(|l| l.starts_with("word 0 bits 31-") && l.ends_with("0x8045_800D"))
    });
}
