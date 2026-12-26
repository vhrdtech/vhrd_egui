//! Bus load.

use ve_chart_kinds::protocol::{BusLoad, Frame, ProtocolError};

use super::{MS, near};
use crate::picture::picture;

/// Two seconds of a CAN bus at 500 kbit/s: three ids with frames of 0.25 ms every 1, 2 and 10 ms, five rare ones, and a
/// download that fills what is free from 1.2 s to 1.4 s.
fn can() -> BusLoad {
    let names = [
        "0x0A0", "0x1B0", "0x2C0", "0x700", "0x701", "0x702", "0x703", "0x7E0",
    ];
    let len = 0.25 * MS;
    let mut frames = Vec::new();
    let mut every = |owner: usize, period: f64, offset: f64, [from, to]: [f64; 2]| {
        let count = ((to - from) / period).round() as usize;
        frames.extend((0..count).map(|k| {
            let start = from + offset + k as f64 * period;
            Frame {
                span: [start, start + len],
                owner,
            }
        }));
    };
    let all = [0.0, 2.0];
    every(0, 1.0 * MS, 0.0, all);
    every(1, 2.0 * MS, 0.25 * MS, all);
    every(2, 10.0 * MS, 1.25 * MS, all);
    for owner in 3..7 {
        every(owner, 100.0 * MS, 1.5 * MS + 2.0 * MS * owner as f64, all);
    }
    every(7, 1.0 * MS, 0.75 * MS, [1.2, 1.4]);
    frames.sort_by(|a, b| a.span[0].total_cmp(&b.span[0]));
    BusLoad::new(names, frames, all)
}

#[test]
fn known_shares_come_out() {
    let (chart, reading) = can().window(50.0 * MS).draw().unwrap();
    let share = |owner: usize| {
        let mut found = reading.owners.iter().filter(|o| o.owner == owner);
        found.next().unwrap().share
    };
    near(share(0), 0.25, 1e-9);
    near(share(1), 0.125, 1e-9);
    near(share(2), 0.025, 1e-9);
    near(share(7), 0.025, 1e-9);
    near(reading.mean, 0.425 + 4.0 * 0.0025, 1e-9);
    near(reading.free, 1.0 - reading.mean, 1e-12);
    assert_eq!(reading.owners[0].frames, 2000);
    let peak = reading.peak.unwrap();
    assert!((1.2 - 1e-9..1.4).contains(&peak.span[0]), "{peak:?}");
    // the four rare ids have one frame each in one window of two
    near(peak.share, 0.4 + 0.25 + 4.0 * 0.25 / 50.0, 1e-6);
    assert_eq!([reading.overlap, reading.missing], [0.0; 2]);
    picture("protocol_load", &chart, [680.0, 360.0]);
}

#[test]
fn time_not_recorded_is_neither_taken_nor_free() {
    let mut load = can().missing(vec![[0.4, 0.7]]);
    load.frames.retain(|f| f.span[1] <= 0.4 || f.span[0] >= 0.7);
    let (chart, reading) = load.draw().unwrap();
    near(reading.window, 20.0 * MS, 1e-12);
    near(reading.missing, 0.3, 1e-9);
    let id = reading.owners.iter().find(|o| o.owner == 0).unwrap();
    near(id.share, 0.25, 1e-6);
    picture("protocol_load_missing", &chart, [680.0, 360.0]);
}

#[test]
fn two_frames_at_once_count_once() {
    let frame = |owner, from, to| Frame {
        span: [from, to],
        owner,
    };
    let frames = vec![frame(0, 0.0, 4.0), frame(1, 2.0, 6.0), frame(1, 3.0, 5.0)];
    let load = BusLoad::new(["a", "b"], frames, [0.0, 10.0]).window(5.0);
    let (_, reading) = load.draw().unwrap();
    let shares: Vec<_> = reading.owners.iter().map(|o| (o.owner, o.share)).collect();
    assert_eq!(shares, [(0, 0.4), (1, 0.2)]);
    near(reading.overlap, 4.0, 1e-12);
    near(reading.peak.unwrap().share, 1.0, 1e-12);
}

#[test]
fn an_empty_bus_is_free() {
    let (chart, reading) = BusLoad::new(["a"], vec![], [0.0, 1.0]).draw().unwrap();
    assert_eq!([reading.mean, reading.free], [0.0, 1.0]);
    assert_eq!(reading.peak, None);
    assert!(reading.owners.is_empty());
    assert_eq!(chart.panes.len(), 1);
}

#[test]
fn what_does_not_fit_is_refused() {
    let draw = |load: BusLoad| load.draw().unwrap_err();
    let empty = || BusLoad::new(["a"], vec![], [0.0, 1.0]);
    assert!(matches!(
        draw(empty().window(1e-9)),
        ProtocolError::TooMany { .. }
    ));
    assert!(matches!(
        draw(empty().window(0.0)),
        ProtocolError::Setting(_)
    ));
    let all = draw(empty().missing(vec![[0.0, 1.0]]));
    assert!(matches!(all, ProtocolError::TooFew { .. }));
    let over = draw(empty().missing(vec![[0.0, 0.5], [0.4, 0.6]]));
    assert!(matches!(over, ProtocolError::Order { at: 1, .. }));
    let mut load = empty();
    load.frames = vec![Frame {
        span: [0.0, 0.1],
        owner: 1,
    }];
    assert!(matches!(draw(load), ProtocolError::Unknown { at: 0, .. }));
    let none = BusLoad::new(["a"], vec![], [1.0, 1.0]);
    assert!(matches!(draw(none), ProtocolError::Setting(_)));
}
