//! Ladders.

use ve_chart_kinds::protocol::{
    AnswerTimes, Ladder, MESSAGES_MAX, Message, NoWait, Pauses, ProtocolError, TEXT_MAX, To,
};
use ve_chart_kinds::ve_chart::Mark;

use super::{MS, US, near};
use crate::picture::picture;

/// How long after a message its receipt starts.
const RECEIPT: f64 = 60.0 * US;

/// A source and a sink agree on 9 V: each message has its receipt after 60 µs, and the first request gets none.
fn power_delivery() -> Ladder {
    let mut all: Vec<Message> = Vec::new();
    let mut now = 1.0 * MS;
    let mut say = |from: usize, name: &str, after: f64, is_lost: bool, repeats: Option<usize>| {
        now += after;
        let mut message =
            Message::new(from, To::One(1 - from), [now, now + 600.0 * US], name).asks();
        if let Some(row) = repeats {
            message = message.repeats(row);
        }
        now += 600.0 * US;
        let row = all.len();
        all.push(message);
        if !is_lost {
            now += RECEIPT;
            let span = [now, now + 250.0 * US];
            all.push(Message::new(1 - from, To::One(from), span, "GoodCRC").answers(row));
            now += 250.0 * US;
        }
        row
    };
    say(0, "Source_Capabilities", 0.0, false, None);
    let first = say(1, "Request 9 V 2 A", 0.8 * MS, true, None);
    say(1, "Request 9 V 2 A", 0.9 * MS, false, Some(first));
    say(0, "Accept", 0.5 * MS, false, None);
    say(0, "PS_RDY", 180.0 * MS, false, None);
    Ladder::new(["Source", "Sink"], all)
}

/// A controller reads a sensor that answers after `slow` once, and asks an address where nobody is.
fn two_wire(slow: f64) -> Ladder {
    let mut all = Vec::new();
    for round in 0..4 {
        let start = f64::from(round) * 50.0 * MS;
        let row = all.len();
        let ask = [start, start + 0.2 * MS];
        all.push(Message::new(0, To::One(1), ask, "read 0x48").asks());
        let wait = if round == 2 { slow } else { 0.15 * MS };
        let from = ask[1] + wait;
        let answer = Message::new(1, To::One(0), [from, from + 0.3 * MS], "21.5 °C");
        all.push(answer.answers(row));
    }
    let lost = Message::new(0, To::One(2), [200.0 * MS, 200.1 * MS], "write 0x76");
    all.push(lost.fault("no acknowledge"));
    Ladder::new(["Controller", "0x48", "0x76"], all).limit(1.0 * MS)
}

#[test]
fn known_receipts_come_out() {
    let ladder = power_delivery();
    let (chart, reading) = ladder.draw().unwrap();
    assert_eq!(reading.answers.len(), 4);
    for answer in &reading.answers {
        near(answer.wait.unwrap(), RECEIPT, 1e-9);
        assert_eq!(answer.answered, answer.asked + 1);
    }
    assert_eq!(reading.unanswered, [2], "the first request");
    assert_eq!(reading.tries.len(), 1);
    assert_eq!(reading.tries[0].messages, [2, 3]);
    assert_eq!(reading.tries[0].answered, Some(4));
    // only the wait for the supply is a pause: from the last receipt to PS_RDY
    let [[from, to]] = reading.pauses[..] else {
        panic!("{:?}", reading.pauses)
    };
    let (before, after) = (ladder.messages[6].span[1], ladder.messages[7].span[0]);
    assert_eq!([from, to], [before, after]);
    picture("protocol_ladder_pd", &chart, [560.0, 640.0]);
}

#[test]
fn a_late_answer_and_an_error_are_marked() {
    let (chart, reading) = two_wire(4.0 * MS).draw().unwrap();
    assert_eq!(reading.late, [2]);
    near(reading.answers[2].wait.unwrap(), 4.0 * MS, 1e-9);
    assert_eq!(reading.faults, [8]);
    assert_eq!(reading.unanswered, [0usize; 0]);
    assert_eq!(
        reading.pauses.len(),
        5,
        "four between rounds, and the late answer"
    );
    picture("protocol_ladder_i2c", &chart, [620.0, 640.0]);
}

#[test]
fn every_arrow_leads_to_its_message() {
    let messages = vec![
        Message::new(1, To::All, [0.0, 0.2 * MS], "0x7DF").asks(),
        Message::new(2, To::All, [1.0 * MS, 1.2 * MS], "0x7E8").answers(0),
        Message::new(3, To::All, [1.4 * MS, 1.6 * MS], "0x7E9").answers(0),
        Message::new(0, To::All, [2.0 * MS, 2.2 * MS], "0x100").fault("bit error"),
    ];
    let ladder = Ladder::new(["Dash", "Tester", "Engine", "Brakes"], messages);
    let (chart, reading) = ladder.draw().unwrap();
    let layers = &chart.panes[0].layers;
    assert_eq!(reading.rows.len(), layers.len());
    let mut arrows = 0;
    for (layer, rows) in layers.iter().zip(&reading.rows) {
        assert_eq!(layer.mark.rows(), rows.len(), "{}", layer.name);
        let Mark::Arrows(list) = &layer.mark else {
            continue;
        };
        for ([from, to], row) in list.iter().zip(rows) {
            let message = &ladder.messages[*row];
            assert_eq!(from[0], message.from as f64);
            assert_eq!([from[1], to[1]], message.span);
            arrows += 1;
        }
    }
    // those at an edge have one arrow over all others, those between have two
    assert_eq!(arrows, 2 + 2 + 1 + 1);
    // a dot at each partner that an arrow passes: one of the first and the second message, two of
    // the third, none of the one that went wrong
    let heard = layers.iter().position(|l| l.name == "heard").unwrap();
    assert_eq!(reading.rows[heard], [0, 1, 2, 2]);
    let waits: Vec<_> = reading.answers.iter().map(|a| a.wait.unwrap()).collect();
    near(waits[0], 0.8 * MS, 1e-9);
    near(waits[1], 1.2 * MS, 1e-9);
    picture("protocol_ladder_can", &chart, [560.0, 420.0]);
}

#[test]
fn pauses_are_folded_as_asked() {
    let count = |pauses| {
        two_wire(4.0 * MS)
            .pauses(pauses)
            .read()
            .unwrap()
            .pauses
            .len()
    };
    assert_eq!(count(Pauses::Kept), 0);
    assert_eq!(count(Pauses::Longer(10.0 * MS)), 4);
    // messages a second apart have no usual silence that another could exceed
    let even = (0..10).map(f64::from);
    let even = even.map(|t| Message::new(0, To::One(1), [t, t + 0.001], "beat"));
    let even = Ladder::new(["a", "b"], even.collect());
    assert_eq!(even.read().unwrap().pauses, [[0.0; 2]; 0]);
}

#[test]
fn what_does_not_fit_is_refused() {
    let ladder = |messages| Ladder::new(["a", "b"], messages).draw().map(|(_, r)| r);
    let message = |from, to, span| Message::new(from, To::One(to), span, "x");
    let what = "message";
    assert!(matches!(ladder(vec![]), Err(ProtocolError::TooFew { .. })));
    let unknown = |at| Err(ProtocolError::Unknown { what, at });
    assert_eq!(ladder(vec![message(0, 2, [0.0, 1.0])]), unknown(0));
    assert_eq!(ladder(vec![message(0, 0, [0.0, 1.0])]), unknown(0));
    assert_eq!(
        ladder(vec![message(0, 1, [0.0, 1.0]).answers(0)]),
        unknown(0)
    );
    assert_eq!(
        ladder(vec![message(0, 1, [0.0, 1.0]).repeats(5)]),
        unknown(0)
    );
    let order = |at| Err(ProtocolError::Order { what, at });
    assert_eq!(ladder(vec![message(0, 1, [1.0, 0.0])]), order(0));
    let back = vec![message(0, 1, [1.0, 1.0]), message(0, 1, [0.0, 2.0])];
    assert_eq!(ladder(back), order(1));
    let nan = ladder(vec![message(0, 1, [f64::NAN, 0.0])]);
    assert_eq!(nan, Err(ProtocolError::NotFinite { what, at: 0 }));
    let many = vec![message(0, 1, [0.0, 0.0]); MESSAGES_MAX + 1];
    assert!(matches!(ladder(many), Err(ProtocolError::TooMany { .. })));
    let long = "x".repeat(TEXT_MAX + 1);
    let long = ladder(vec![Message::new(0, To::One(1), [0.0, 1.0], long)]);
    assert!(matches!(long, Err(ProtocolError::TooMany { .. })));
}

#[test]
fn an_answer_before_the_question_ends_has_no_time() {
    let messages = vec![
        Message::new(0, To::One(1), [0.0, 2.0], "ask").asks(),
        Message::new(1, To::One(0), [1.0, 3.0], "answer").answers(0),
    ];
    let ladder = Ladder::new(["a", "b"], messages);
    let (_, reading) = ladder.draw().unwrap();
    assert_eq!(reading.answers[0].wait, Err(NoWait::Early));
    let none = AnswerTimes::of(&ladder).unwrap().draw();
    assert!(matches!(none, Err(ProtocolError::TooFew { .. })));
}
