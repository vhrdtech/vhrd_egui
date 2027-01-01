//! The signs of a device panel: one per kind of value and per thing a section is about. A sign is drawn with the
//! painter, so it needs no icon font.

use ve_theme::segments::Picture;
use ve_theme::segments::picture::Piece::{Arc, Fill, Line, Ring};

/// Power, a voltage that feeds something.
pub const POWER: Picture = Picture(&[
    Line(&[(8.0, 2.8), (8.0, 7.8)]),
    Arc((8.0, 8.4), 4.6, (0.11, 0.89)),
]);
/// A measured value.
pub const METER: Picture = Picture(&[
    Arc((8.0, 9.4), 5.5, (-0.31, 0.31)),
    Line(&[(8.0, 10.0), (10.5, 6.5)]),
]);
/// Power Delivery, a contract.
pub const CONTRACT: Picture = Picture(&[Line(&[
    (8.8, 2.5),
    (4.5, 8.8),
    (7.5, 8.8),
    (6.8, 13.5),
    (11.5, 7.0),
    (8.5, 7.0),
    (8.8, 2.5),
])]);
/// A header, pins.
pub const PINS: Picture = Picture(&[
    Line(&[
        (3.0, 5.5),
        (13.0, 5.5),
        (13.0, 10.5),
        (3.0, 10.5),
        (3.0, 5.5),
    ]),
    Line(&[(5.5, 10.5), (5.5, 13.5)]),
    Line(&[(8.0, 10.5), (8.0, 13.5)]),
    Line(&[(10.5, 10.5), (10.5, 13.5)]),
]);
/// USB data.
pub const DATA: Picture = Picture(&[
    Line(&[(8.0, 13.0), (8.0, 3.0)]),
    Line(&[(6.2, 4.8), (8.0, 3.0), (9.8, 4.8)]),
    Line(&[(8.0, 10.5), (4.5, 8.5), (4.5, 7.0)]),
    Line(&[(8.0, 9.0), (11.5, 7.0), (11.5, 5.5)]),
]);
/// A hub, one line shared by several.
pub const HUB: Picture = Picture(&[
    Line(&[(5.5, 2.8), (10.5, 2.8), (10.5, 6.8), (5.5, 6.8), (5.5, 2.8)]),
    Line(&[(8.0, 6.8), (8.0, 13.0)]),
    Line(&[(3.5, 13.0), (3.5, 9.5), (12.5, 9.5), (12.5, 13.0)]),
]);
/// A plug.
pub const PLUG: Picture = Picture(&[
    Line(&[(5.0, 5.5), (11.0, 5.5)]),
    Line(&[(5.0, 10.5), (11.0, 10.5)]),
    Arc((5.0, 8.0), 2.5, (0.5, 1.0)),
    Arc((11.0, 8.0), 2.5, (0.0, 0.5)),
    Line(&[(5.5, 8.0), (10.5, 8.0)]),
]);
/// A chip, its firmware.
pub const CHIP: Picture = Picture(&[
    Line(&[
        (4.5, 4.5),
        (11.5, 4.5),
        (11.5, 11.5),
        (4.5, 11.5),
        (4.5, 4.5),
    ]),
    Line(&[(6.5, 4.5), (6.5, 2.5)]),
    Line(&[(9.5, 4.5), (9.5, 2.5)]),
    Line(&[(6.5, 13.5), (6.5, 11.5)]),
    Line(&[(9.5, 13.5), (9.5, 11.5)]),
    Line(&[(4.5, 6.5), (2.5, 6.5)]),
    Line(&[(4.5, 9.5), (2.5, 9.5)]),
    Line(&[(13.5, 6.5), (11.5, 6.5)]),
    Line(&[(13.5, 9.5), (11.5, 9.5)]),
]);
/// Settings.
pub const GEAR: Picture = Picture(&[
    Ring((8.0, 8.0), 2.0),
    Ring((8.0, 8.0), 3.9),
    Line(&[(8.0, 4.1), (8.0, 2.4)]),
    Line(&[(8.0, 11.9), (8.0, 13.6)]),
    Line(&[(4.1, 8.0), (2.4, 8.0)]),
    Line(&[(11.9, 8.0), (13.6, 8.0)]),
    Line(&[(5.24, 5.24), (4.04, 4.04)]),
    Line(&[(10.76, 10.76), (11.96, 11.96)]),
    Line(&[(10.76, 5.24), (11.96, 4.04)]),
    Line(&[(5.24, 10.76), (4.04, 11.96)]),
]);
/// Locked: what it stands for stays where it is.
pub const LOCKED: Picture = Picture(&[
    Line(&[
        (4.0, 7.5),
        (12.0, 7.5),
        (12.0, 13.5),
        (4.0, 13.5),
        (4.0, 7.5),
    ]),
    Line(&[(5.5, 7.5), (5.5, 5.0)]),
    Line(&[(10.5, 7.5), (10.5, 5.0)]),
    Arc((8.0, 5.0), 2.5, (0.75, 1.25)),
]);
/// Unlocked: it can be moved.
pub const UNLOCKED: Picture = Picture(&[
    Line(&[
        (4.0, 7.5),
        (12.0, 7.5),
        (12.0, 13.5),
        (4.0, 13.5),
        (4.0, 7.5),
    ]),
    Line(&[(5.5, 7.5), (5.5, 4.5)]),
    Arc((8.0, 4.5), 2.5, (0.75, 1.25)),
]);
/// Find the device: it blinks.
pub const FIND: Picture = Picture(&[
    Fill(&[(8.0, 6.5), (9.5, 8.0), (8.0, 9.5), (6.5, 8.0)]),
    Arc((8.0, 8.0), 4.2, (0.13, 0.37)),
    Arc((8.0, 8.0), 4.2, (0.63, 0.87)),
    Arc((8.0, 8.0), 6.6, (0.13, 0.37)),
    Arc((8.0, 8.0), 6.6, (0.63, 0.87)),
]);
/// Off for a time and on again.
pub const CYCLE: Picture = Picture(&[Line(&[
    (2.5, 5.0),
    (5.5, 5.0),
    (5.5, 11.0),
    (10.5, 11.0),
    (10.5, 5.0),
    (13.5, 5.0),
])]);
/// A relay, a contact.
pub const RELAY: Picture = Picture(&[
    Line(&[(2.5, 10.5), (5.5, 10.5), (10.5, 5.5)]),
    Line(&[(10.5, 10.5), (13.5, 10.5)]),
]);
/// A log.
pub const LOG: Picture = Picture(&[
    Line(&[(3.0, 4.5), (13.0, 4.5)]),
    Line(&[(3.0, 8.0), (10.0, 8.0)]),
    Line(&[(3.0, 11.5), (12.0, 11.5)]),
]);
/// Voltage times current.
pub const WATT: Picture = Picture(&[Line(&[
    (2.8, 13.0),
    (2.8, 10.0),
    (6.0, 6.0),
    (9.0, 9.0),
    (13.2, 3.5),
    (13.2, 13.0),
    (2.8, 13.0),
])]);
/// Back to the start.
pub const RESET: Picture = Picture(&[
    Arc((8.0, 8.0), 4.7, (-0.15, 0.73)),
    Line(&[(3.5, 3.0), (3.5, 6.3), (6.8, 6.3)]),
]);
/// A newer version, written to the device.
pub const UPDATE: Picture = Picture(&[
    Line(&[(8.0, 3.0), (8.0, 10.0)]),
    Line(&[(5.0, 7.0), (8.0, 10.0), (11.0, 7.0)]),
    Line(&[(3.5, 13.0), (12.5, 13.0)]),
]);
/// Something needs a look: in amber a warning, in the red of trouble a fault.
pub const WARN: Picture = Picture(&[
    Line(&[(8.0, 3.0), (13.5, 12.5), (2.5, 12.5), (8.0, 3.0)]),
    Line(&[(8.0, 6.5), (8.0, 9.5)]),
    Line(&[(8.0, 10.6), (8.0, 11.4)]),
]);
