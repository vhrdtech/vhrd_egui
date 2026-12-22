//! A board and its plug from the front: live, plugged in the other way round, before the first answer and gone.

use std::sync::{Arc, LazyLock};

use egui::{Rect, Ui, UiBuilder, Vec2, vec2};

use crate::{
    BandTone, Board, BoardPart, BoardPicture, Copper, Kind, PathError, PlugContact, PlugFront,
    State,
};

/// The size of [`board`], points.
pub const BOARD_SIZE: Vec2 = vec2(2.0 * CELL.x + 3.0 * GAP, 2.0 * CELL.y + 3.0 * GAP);
/// The room of one board with its plug.
const CELL: Vec2 = vec2(348.0, 330.0);
/// Between them.
const GAP: f32 = 20.0;

/// The parts of the example, in millimetres: a dongle with a plug, a receptacle, a controller and a header.
fn dongle() -> Result<Board, PathError> {
    let mut plug = BoardPart::plug("J1", [-6.0, 12.0, 10.0, 8.3]).lines(
        "M-5.2 13H-2M-5.2 19.3H-2M-5.2 14H-1V18.3H-5.2M1 12V20.3M2.2 13.4H3.4M2.2 18.9H3.4",
    )?;
    let mut socket = BoardPart::plug("J2", [44.0, 11.7, 7.3, 8.9])
        .lines("M45.2 12.6V19.7M49.8 13.4H47.5V18.9H49.8M44 14H45.2M44 18.3H45.2")?;
    for pin in 1_u8..=12 {
        let y = 19.0 - 0.5 * f32::from(pin);
        let (name, other) = (format!("A{pin}"), format!("B{}", 13 - pin));
        plug = plug
            .contact(&name, [-4.4, y, 3.0, 0.3])
            .contact(&name, [5.0, y, 1.1, 0.3])
            .contact(&other, [3.2, y, 1.0, 0.3]);
        socket = socket
            .contact(&name, [47.7, y, 1.9, 0.3])
            .contact(&name, [43.4, y, 0.9, 0.3]);
    }
    let mut controller = BoardPart::chip("U1", [21.0, 13.0, 7.0, 7.0]);
    for pin in 0_u8..12 {
        let along = 0.5 * f32::from(pin);
        controller = controller
            .contact("side", [21.6 + along, 12.4, 0.25, 0.6])
            .contact("side", [21.6 + along, 20.0, 0.25, 0.6])
            .contact("side", [20.4, 13.6 + along, 0.6, 0.25])
            .contact("side", [28.0, 13.6 + along, 0.6, 0.25]);
    }
    let small = (0_u8..40).map(|k| {
        let (column, row) = (f32::from(k % 10), f32::from(k / 10));
        let wide = if k % 3 == 0 { 2.0 } else { 1.0 };
        [
            10.0 + 3.3 * column,
            6.0 + 7.0 * row - 0.4 * (column % 3.0),
            wide,
            1.0,
        ]
    });
    let outline = "M3 0H50A1 1 0 0 1 51 1V30A1 1 0 0 1 50 31H30A13 13 0 0 0 16 31H4A1 1 0 0 1 3 30H1A1 1 0 0 1 0 29V24A1 1 0 0 1 1 23H2A1 1 0 0 0 3 22V9A1 1 0 0 0 2 8H1A1 1 0 0 1 0 7V3A1 1 0 0 1 1 2H2A1 1 0 0 0 3 1Z";
    Ok(Board::new(outline)?
        .hole([1.9, 5.0], 1.8)
        .hole([1.9, 26.4], 1.8)
        .small_parts(small)
        .part(
            BoardPart::chip("SW1", [9.0, 3.0, 3.4, 7.0])
                .lines("M9.8 4H11.6V9H9.8ZM9.8 6.4H11.6")?,
        )
        .part(plug)
        .part(socket)
        .part(controller)
        .part(BoardPart::chip("U2", [33.0, 13.4, 6.0, 6.0]))
        .part(BoardPart::header("J3", [23.4, 1.9], 2.54, 10)))
}

/// Built once: it reads its paths.
static DONGLE: LazyLock<Option<Arc<Board>>> = LazyLock::new(|| dongle().ok().map(Arc::new));

const HEADER: [&str; 10] = ["H0", "H1", "H2", "H3", "3V", "G", "D+", "D−", "G", "VB"];

/// Draws a board and the front of its plug four times.
pub fn board(ui: &mut Ui) {
    let from = ui.cursor().min + vec2(GAP, GAP);
    let shown = [
        (false, State::Ready),
        (true, State::Ready),
        (false, State::unread("Not read from the dongle yet.")),
        (false, State::gone("The dongle is not on USB.")),
    ];
    if let Some(dongle) = DONGLE.as_deref() {
        for (index, (is_turned, state)) in shown.into_iter().enumerate() {
            let step = vec2((index % 2) as f32, (index / 2) as f32) * (CELL + vec2(GAP, GAP));
            let place = Rect::from_min_size(from + step, CELL);
            let builder = UiBuilder::new().max_rect(place).id_salt(("board", index));
            ui.scope_builder(builder, |ui| {
                top(ui, dongle, &state);
                ui.add_space(12.0);
                front(ui, is_turned, state);
            });
        }
    }
    ui.allocate_space(BOARD_SIZE);
}

/// The board from above.
fn top(ui: &mut Ui, board: &Board, state: &State) {
    let (side, header) = (BandTone::Kind(Kind::Sideband), BandTone::Kind(Kind::Header));
    let data = BandTone::Kind(Kind::Data);
    let wire = |path, tone, width| Copper { path, tone, width };
    let copper = [
        wire(
            &[
                [6.1, 15.1],
                [12.0, 15.1],
                [12.0, 11.5],
                [18.0, 11.5],
                [18.0, 15.8],
                [20.4, 15.8],
            ],
            side,
            1.4,
        ),
        wire(
            &[
                [6.1, 15.6],
                [12.6, 15.6],
                [12.6, 12.1],
                [17.4, 12.1],
                [17.4, 16.3],
                [20.4, 16.3],
            ],
            side,
            1.4,
        ),
        wire(
            &[[25.94, 1.9], [25.94, 8.0], [23.2, 8.0], [23.2, 12.4]],
            header,
            1.4,
        ),
        wire(
            &[[28.48, 1.9], [28.48, 8.6], [23.7, 8.6], [23.7, 12.4]],
            header,
            1.4,
        ),
        wire(&[[39.0, 15.8], [43.6, 15.8]], data, 1.4),
        wire(&[[39.0, 16.4], [43.6, 16.4]], data, 1.4),
        wire(
            &[
                [5.5, 18.0],
                [5.5, 25.0],
                [42.0, 25.0],
                [42.0, 17.2],
                [43.6, 17.2],
            ],
            BandTone::On,
            4.0,
        ),
    ];
    let (holder, speed) = match state {
        State::Unread(_) => ("–", "–"),
        _ => ("SWD", "480 M"),
    };
    let shown = BoardPicture::new("Board", "The dongle from above.", board)
        .contacts(move |part, contact| match (part, contact) {
            ("J3", "2" | "3") => header,
            ("J1" | "J2", "A4" | "A9" | "B4" | "B9") => BandTone::On,
            ("J1" | "J2", "A6" | "A7") => data,
            ("J1", "A8" | "B8") => side,
            _ => BandTone::Off,
        })
        .copper(&copper)
        .chip("U1", side, "SBU", holder)
        .chip("U2", data, "hub", speed)
        .pin_names("J3", &HEADER)
        .state(state.clone())
        .show(ui);
    shown.part(
        ui,
        "U1",
        "Microcontroller",
        "Holds SBU1 and SBU2 for the SWD session.",
    );
    shown.part(ui, "U2", "Hub", "USB data of the plug and of the header.");
    shown.part(ui, "J2", "Receptacle", "To the computer.");
    for (pin, name) in (1_u8..).zip(HEADER) {
        shown.contact(ui, ("J3", &pin.to_string()), name, "A pin of the header.");
    }
}

/// The contacts of its plug.
fn front(ui: &mut Ui, is_turned: bool, state: State) {
    let ground = PlugContact::ground("GND", "Ground.");
    let power =
        PlugContact::new("VB", "Behind the plug's switch and the meter.").carries(BandTone::On);
    let fast = |name| PlugContact::unwired(name, "Not wired in the dongle.");
    let data = |name| {
        PlugContact::new(name, "USB data, from the hub.").carries(BandTone::Kind(Kind::Data))
    };
    let side = |name| {
        PlugContact::new(name, "Held by the SWD session.").carries(BandTone::Kind(Kind::Sideband))
    };
    let cc = PlugContact::new("CC", "Tells the device that a source is here.");
    let cable = PlugContact::new("VC", "Power for the chip in a cable.");
    let a = [
        ground,
        fast("TX1"),
        fast("TX1"),
        power,
        cc,
        data("D+"),
        data("D−"),
        side("SBU1"),
        power,
        fast("RX2"),
        fast("RX2"),
        ground,
    ];
    let b = [
        ground,
        fast("TX2"),
        fast("TX2"),
        power,
        cable,
        fast("pad"),
        fast("pad"),
        side("SBU2"),
        power,
        fast("RX1"),
        fast("RX1"),
        ground,
    ];
    PlugFront::new("Plug", "Its contacts, seen from the front.", a, b)
        .turned(is_turned)
        .state(state)
        .show(ui);
}
