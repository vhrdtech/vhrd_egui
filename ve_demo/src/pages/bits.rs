//! Bit layouts demo: three buffers an analyzer or a controller meets, each in a frame.
//!
//! - A WireWeaver message (the weather station reading of the WireWeaver book): bits packed MSB first, a flag
//!   and padding, the string's length in the last nibble. Bits flip on a click, values are typed in, Undo
//!   takes the last change back.
//! - A 32-bit control register of a made-up UART, numbered as a reference manual does: enums, flags, a divider,
//!   reserved and read-only bits.
//! - A CAN frame with Intel (LSB first) signals; "Cut the last byte" shows a frame that arrived short.
//!
//! On top: light, dark or the system's colours, the Bit size slider, which scales the drawn bits apart from the
//! app's zoom, and whether the strips split each byte into nibbles or octal digits. Each frame has a grip at its bottom right corner: make it narrow or short to see the bytes
//! wrap, a register split into rows and the body scroll.
//!
//! Run: `cargo run -p ve_demo -- --page bits`

use egui::{RichText, Ui};
use ve_bits::{
    BitFigure, BitOrder, BitStyle, Edit, Endian, Field, Grouping, Interp, Kind, Layout, SCALE_MAX,
    SCALE_MIN, Span, View, Word,
};
use ve_frame::{FrameState, WidgetFrame};

/// The weather station reading: `station: "roof"`, `temperature: 21.50 °C`, `humidity: Some(48 %)`,
/// `battery_low: false`.
pub fn reading() -> (Layout, Vec<u8>) {
    let fields = vec![
        Field::new("station", Kind::Value, Span::bytes(0, 4))
            .interp(Interp::Bits)
            .ty("&str")
            .text("\"roof\""),
        Field::new("temperature", Kind::Value, Span::bytes(4, 2))
            .interp(Interp::Signed)
            .ty("i16")
            .note("hundredths of a degree, low byte first"),
        Field::new("humidity is Some", Kind::Flag, Span::new(48, 1))
            .interp(Interp::Bool)
            .ty("Option"),
        Field::new("padding", Kind::Padding, Span::new(49, 7)).note("always zero"),
        Field::new("humidity", Kind::Value, Span::bytes(7, 1))
            .depth(1)
            .ty("u8")
            .note("0 to 100 %"),
        Field::new("battery_low", Kind::Flag, Span::new(64, 1))
            .interp(Interp::Bool)
            .ty("bool"),
        Field::new("padding", Kind::Padding, Span::new(65, 3)).note("always zero"),
        Field::new("length of station", Kind::Header, Span::new(68, 4))
            .ty("nibble")
            .note("read from the back"),
    ];
    let layout =
        Layout::new(BitOrder::MsbFirst, fields).expect("the reading's fields do not overlap");
    (
        layout,
        vec![0x72, 0x6f, 0x6f, 0x66, 0x66, 0x08, 0x80, 0x30, 0x04],
    )
}

/// The control register of a made-up UART, bit 0 the least significant.
pub fn uart_control() -> (Layout, Vec<u8>) {
    let fields = vec![
        Field::new("EN", Kind::Flag, Span::new(0, 1))
            .interp(Interp::Bool)
            .note("enables the UART"),
        Field::new("reserved", Kind::Padding, Span::new(1, 1)).read_only("reserved, keep at 0"),
        Field::new("RXEN", Kind::Flag, Span::new(2, 1)).interp(Interp::Bool),
        Field::new("TXEN", Kind::Flag, Span::new(3, 1)).interp(Interp::Bool),
        Field::new("reserved", Kind::Padding, Span::new(4, 5)).read_only("reserved, keep at 0"),
        Field::new("PARITY", Kind::Tag, Span::new(9, 2)).names([
            (0, "None"),
            (1, "Even"),
            (2, "Odd"),
        ]),
        Field::new("reserved", Kind::Padding, Span::new(11, 1)).read_only("reserved, keep at 0"),
        Field::new("WORD", Kind::Tag, Span::new(12, 2)).names([
            (0, "Bits8"),
            (1, "Bits9"),
            (2, "Bits7"),
        ]),
        Field::new("reserved", Kind::Padding, Span::new(14, 1)).read_only("reserved, keep at 0"),
        Field::new("OVER8", Kind::Flag, Span::new(15, 1))
            .interp(Interp::Bool)
            .note("oversampling by 8, else 16"),
        Field::new("DIV", Kind::Value, Span::new(16, 12))
            .ty("u12")
            .note("baud = clock / DIV"),
        Field::new("reserved", Kind::Padding, Span::new(28, 3)).read_only("reserved, keep at 0"),
        Field::new("BUSY", Kind::Flag, Span::new(31, 1))
            .interp(Interp::Bool)
            .read_only("set by the hardware while a frame is sent"),
    ];
    let layout =
        Layout::new(BitOrder::LsbFirst, fields).expect("the register's fields do not overlap");
    (layout, vec![0x0d, 0x80, 0x45, 0x80])
}

/// A CAN frame of a made-up motor controller, Intel signals.
pub fn can_frame() -> (Layout, Vec<u8>) {
    let fields = vec![
        Field::new("speed", Kind::Value, Span::new(0, 16))
            .ty("u16")
            .note("0.01 km/h"),
        Field::new("rpm", Kind::Value, Span::new(16, 13)).ty("u13"),
        Field::new("gear", Kind::Tag, Span::new(29, 3)).names([
            (0, "Park"),
            (1, "Reverse"),
            (2, "Neutral"),
            (3, "Drive"),
        ]),
        Field::new("temperature", Kind::Value, Span::new(32, 8))
            .interp(Interp::Signed)
            .ty("i8")
            .note("°C"),
        Field::new("fault", Kind::Flag, Span::new(40, 1)).interp(Interp::Bool),
        Field::new("unused", Kind::Skipped, Span::new(41, 7))
            .read_only("not sent by this controller"),
        Field::new("counter", Kind::Header, Span::new(48, 4)).note("rolls over at 15"),
        Field::new("counter, big endian copy", Kind::Header, Span::new(52, 4))
            .endian(Endian::Big)
            .read_only("mirrors counter"),
        Field::new("checksum", Kind::Coded, Span::new(56, 8))
            .ty("u8")
            .read_only("computed by the sender"),
    ];
    let layout =
        Layout::new(BitOrder::LsbFirst, fields).expect("the frame's fields do not overlap");
    (layout, vec![0x10, 0x27, 0xb8, 0x6b, 0x2a, 0x00, 0x77, 0x5c])
}

/// One buffer with its layout, its undo steps and its frame.
pub struct Panel {
    pub title: &'static str,
    pub about: &'static str,
    pub layout: Layout,
    pub bytes: Vec<u8>,
    pub view: View,
    pub undo: Vec<Edit>,
    pub frame: FrameState,
    /// The frame's height at first, points at 100 %; the grip changes it.
    pub height: f32,
}

impl Panel {
    fn new(
        title: &'static str,
        about: &'static str,
        (layout, bytes): (Layout, Vec<u8>),
        view: View,
        height: f32,
    ) -> Self {
        Self {
            title,
            about,
            layout,
            bytes,
            view,
            undo: Vec::new(),
            frame: FrameState::default(),
            height,
        }
    }

    /// The frame with the figure, Undo in its footer, a grip at its corner.
    pub fn ui(&mut self, ui: &mut Ui, style: BitStyle, grouping: Grouping, cut: bool) {
        let Self {
            title,
            about,
            layout,
            bytes,
            view,
            undo,
            frame,
            height,
        } = self;
        let shown = if cut { bytes.len() - 1 } else { bytes.len() };
        let last = undo.last().map(|e| e.label.clone());
        let undo_clicked = std::cell::Cell::new(false);
        let size = egui::vec2(
            ui.available_width(),
            *height * style.clamped_scale().max(1.0),
        );
        let r = egui::Resize::default()
            .id_salt(*title)
            .default_size(size)
            .min_size([160.0, 120.0])
            .show(ui, |ui| {
                WidgetFrame::new(*title)
                    .about(*about)
                    .fill(true)
                    .scroll(true)
                    .footer(|ui| undo_clicked.set(undo_button(ui, last.as_deref())))
                    .show(ui, frame, |ui, _| {
                        BitFigure::editable(layout, &mut bytes[..shown])
                            .id_salt(*title)
                            .view(*view)
                            .style(style)
                            .grouping(grouping)
                            .show(ui)
                    })
            });
        if let Some(edit) = r.inner.edit {
            undo.push(edit);
        }
        if undo_clicked.get()
            && let Some(e) = undo.pop()
        {
            let n = e.before.len().min(bytes.len());
            bytes[..n].copy_from_slice(&e.before[..n]);
        }
    }
}

/// Undo, named after the change it takes back; disabled, and saying why, with nothing to undo.
fn undo_button(ui: &mut Ui, last: Option<&str>) -> bool {
    let label = match last {
        Some(l) => format!("Undo {l}"),
        None => "Undo".to_owned(),
    };
    ui.add_enabled(last.is_some(), egui::Button::new(label))
        .on_hover_text("Puts the bytes back as they were before the last change")
        .on_disabled_hover_text("Nothing to undo: flip a bit or type a value first")
        .clicked()
}

/// The demo: three panels, and the switch that cuts the CAN frame short.
pub struct Demo {
    pub panels: [Panel; 3],
    pub cut: bool,
    /// The bit views' scale, apart from the app's zoom.
    pub scale: f32,
    /// Whole bytes, nibbles or octal digits in the strips.
    pub grouping: Grouping,
}

impl Default for Demo {
    fn default() -> Self {
        Self::new()
    }
}

impl Demo {
    pub fn new() -> Self {
        Self {
            panels: [
                Panel::new(
                    "WireWeaver reading",
                    "A Reading as ShrinkWrap packs it: bits MSB first, a flag takes one bit, whole bytes \
                     start on a byte, the string's length sits in the last nibble",
                    reading(),
                    View::Strip,
                    400.0,
                ),
                Panel::new(
                    "UART control register",
                    "A 32-bit register of a made-up UART, bit 31 on the left as a reference manual draws it",
                    uart_control(),
                    View::Register(Word::W32),
                    640.0,
                ),
                Panel::new(
                    "CAN frame 0x123",
                    "Eight bytes with Intel (LSB first) signals of a made-up motor controller",
                    can_frame(),
                    View::Strip,
                    470.0,
                ),
            ],
            cut: false,
            scale: 1.5,
            grouping: Grouping::Bytes,
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            egui::widgets::global_theme_preference_buttons(ui);
            ui.separator();
            ui.add(
                egui::Slider::new(&mut self.scale, SCALE_MIN..=SCALE_MAX)
                    .text("Bit size")
                    .custom_formatter(|v, _| format!("{:.0} %", v * 100.0))
                    .custom_parser(|t| t.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|v| v / 100.0)),
            )
            .on_hover_text(
                "Scales the drawn bits (strip and registers) apart from the app's own zoom (Ctrl +/-); the \
                 legend and the tables keep the app's text size; 100 % is the default",
            );
            if ui
                .add_enabled(self.scale != 1.0, egui::Button::new("Reset to 100 %"))
                .on_hover_text("Puts the bit size back to the default")
                .on_disabled_hover_text("The bit size is the default already")
                .clicked()
            {
                self.scale = 1.0;
            }
            ui.separator();
            ve_theme::props::Segmented::new(&mut self.grouping)
                .item(Grouping::Bytes, "Bytes", "In the strips each byte is one box with its two hex digits under it")
                .item(Grouping::Nibbles, "Nibbles", "In the strips each byte splits into two boxes of four bits, a hex digit under each")
                .item(
                    Grouping::Octal,
                    "Octal",
                    "In the strips each byte splits into boxes of two, three and three bits, an octal digit under each",
                )
                .show(ui);
        });
        ui.add_space(8.0);
        let style = BitStyle::default().with_scale(self.scale);
        let [wire, register, can] = &mut self.panels;
        wire.ui(ui, style, self.grouping, false);
        ui.add_space(8.0);
        register.ui(ui, style, self.grouping, false);
        ui.add_space(8.0);
        ui.checkbox(&mut self.cut, "Cut the last byte of the CAN frame")
            .on_hover_text("Shows the frame as an analyzer sees one that arrived short: the missing byte dashed");
        can.ui(ui, style, self.grouping, self.cut);
        ui.label(
            RichText::new(
                "Hover a bit or a row: the field lights up in both. Drag a frame's corner to resize it.",
            )
                .color(ui.visuals().weak_text_color()),
        );
    }
}

impl crate::pages::Page for Demo {
    fn ui(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| Demo::ui(self, ui));
    }
}
