//! A whole panel, and the same device with less room.

use ve_device::{
    BandTone, Board, BoardPart, BoardPicture, Copper, Flow, Kind, Lane, Number, PanelButton,
    PanelCard, PanelLine, PlugEnd, Section, State, Value, Wire, WireSwitch, WordSwitch, block,
    gallery, row, sign, wire_row,
};

use super::picture;

// --8<-- [start:data]
/// What the device last said.
struct Plug {
    is_on: bool,
    volts: Option<f64>,
    amps: Option<f64>,
}

/// What the person asked for.
enum Ask {
    Power(bool),
    Cycle,
}
// --8<-- [end:data]

// --8<-- [start:panel]
/// Draws the panel, and returns what the person asked for.
fn panel(ui: &mut egui::Ui, plug: &Plug, state: &State) -> Vec<Ask> {
    let mut asks = Vec::new();
    PanelCard::new("Bench plug", "USB power").show(ui, |ui| {
        block(ui, |ui| {
            let (volts, amps) = (Number::volts(plug.volts), Number::amps(plug.amps));
            let flow = if plug.is_on { Flow::Live } else { Flow::Idle };
            wire_row(ui, |ui| {
                ui.add(Wire::new(Flow::Live).from(&volts).length(90.0).state(state));
                let power = WireSwitch::new("Power", "Power to the device.", Some(plug.is_on))
                    .state(state.clone())
                    .show(ui);
                asks.extend(power.wanted.map(Ask::Power));
                ui.add(Wire::new(flow).length(120.0).arrow().state(state));
                ui.add(PlugEnd::new(flow).caption("device"));
            });
            row(ui, "current", |ui| {
                let about = "Measured at the plug.";
                ui.add(Value::new("Current", about, amps).state(state.clone()));
            });
        });
        let cycle_state = if plug.is_on {
            state.clone()
        } else {
            State::not_now("The power is off, so there is nothing to cut.")
        };
        Section::new(sign::CYCLE, "Power cycle").show(ui, |ui| {
            let button = PanelButton::new("Cut 500 ms", "Cuts the power for 500 ms.");
            if ui.add(button.state(cycle_state)).clicked() {
                asks.push(Ask::Cycle);
            }
        });
    });
    asks
}
// --8<-- [end:panel]

#[test]
fn a_small_panel() {
    picture("panel", 426.0, |ui| {
        let plug = Plug {
            is_on: true,
            volts: Some(5.02),
            amps: Some(0.069),
        };
        // --8<-- [start:call]
        for ask in panel(ui, &plug, &State::Ready) {
            match ask {
                Ask::Power(true) => println!("send: power on"),
                Ask::Power(false) => println!("send: power off"),
                Ask::Cycle => println!("send: cut the power for 500 ms"),
            }
        }
        // --8<-- [end:call]
    });
}

#[test]
fn a_line() {
    picture("line", 664.0, |ui| {
        let (is_on, state) = (true, State::Ready);
        let trace: Vec<f32> = (0..64_u8)
            .map(|i| 0.06 + f32::from(i % 9) * 0.004)
            .collect();
        // --8<-- [start:line]
        let amps = Number::amps(Some(0.069));
        let line = PanelLine::new(sign::PLUG, "Power", "Current to the device.", amps)
            .lane(Lane::new("", "").trace(Kind::Current, &trace, 0.12))
            .fact("no limit")
            .state(state.clone())
            .show(ui, |ui| {
                WordSwitch::new("Power", "Power to the device.", Some(is_on))
                    .width(ui.available_width())
                    .state(state)
                    .show(ui)
            });
        if let Some(_on) = line.inner.wanted {
            // send the request to the device
        }
        // --8<-- [end:line]
    });
}

#[test]
fn a_whole_panel() {
    picture("power", gallery::POWER_SIZE.x + 24.0, gallery::power);
}

#[test]
fn the_lines() {
    picture("lines", gallery::LINES_SIZE.x + 24.0, gallery::lines);
}

#[test]
fn the_strips() {
    picture("strips", gallery::STRIPS_SIZE.x + 24.0, gallery::strips);
}

#[test]
fn a_board() {
    picture("board", gallery::BOARD_SIZE.x + 24.0, gallery::board);
}

#[test]
fn a_small_board() {
    picture("small_board", 330.0, |ui| {
        // --8<-- [start:board]
        // Build the board once, not in every frame.
        let board = Board::new("M0 0H40V18H0Z").map(|board| {
            board
                .hole([37.0, 15.0], 1.8)
                .part(
                    BoardPart::plug("J1", [-6.0, 5.0, 9.0, 8.0])
                        .contact("SBU", [1.0, 8.8, 1.6, 0.4]),
                )
                .part(BoardPart::chip("U1", [14.0, 6.0, 6.0, 6.0]))
                .part(BoardPart::header("J3", [20.0, 2.0], 2.54, 4))
        });
        // --8<-- [end:board]
        let Ok(board) = board else { return };
        // --8<-- [start:board_picture]
        let side = BandTone::Kind(Kind::Sideband);
        let copper = [Copper {
            path: &[[2.6, 9.0], [14.0, 9.0]],
            tone: side,
            width: 1.4,
        }];
        let shown = BoardPicture::new("Board", "The board from above.", &board)
            .contacts(|part, contact| match (part, contact) {
                ("J1", "SBU") => side,
                ("J3", "2") => BandTone::Kind(Kind::Header),
                _ => BandTone::Off,
            })
            .copper(&copper)
            .chip("U1", side, "SWD", "4 MHz")
            .pin_names("J3", &["H0", "H1", "H2", "G"])
            .show(ui);
        shown.part(ui, "U1", "Microcontroller", "Holds the SBU pins for SWD.");
        // --8<-- [end:board_picture]
    });
}
