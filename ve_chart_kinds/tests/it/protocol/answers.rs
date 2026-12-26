//! Answer times.

use ve_chart_kinds::protocol::{AnswerTime, AnswerTimes, ProtocolError};

use super::{MS, near};
use crate::picture::picture;

/// Times whose percentiles are known: the wait of the `n`th slowest of a thousand is that of an exponential
/// distribution over 0.4 ms, asked in a mixed order; two are late.
fn requests() -> AnswerTimes {
    let count = 1000;
    let answers = (0..count).map(|i| {
        let rank = (i * 387) % count;
        let share = (f64::from(rank) + 0.5) / f64::from(count);
        let wait = match rank {
            998 => 21.0 * MS,
            999 => 48.0 * MS,
            _ => 0.4 * MS - 0.6 * MS * libm::log(1.0 - share),
        };
        let name = ["RPM", "Speed", "Coolant", "Fuel"][i as usize % 4];
        AnswerTime::new(f64::from(i) * 0.05, wait, name)
    });
    AnswerTimes::new(answers.collect())
}

#[test]
fn percentiles_are_waits_that_were_measured() {
    let times = requests().limit(10.0 * MS).unanswered(3);
    let (chart, reading) = times.draw().unwrap();
    let want = [499.5, 899.5, 989.5].map(|n| 0.4 * MS - 0.6 * MS * libm::log(1.0 - n / 1000.0));
    for (got, want) in reading.percentiles.iter().zip(want) {
        near(*got.wait.as_ref().unwrap(), want, 1e-9);
    }
    assert_eq!(reading.late, Some(2));
    assert_eq!(reading.count, 1000);
    let slowest: Vec<f64> = reading
        .slowest
        .iter()
        .map(|r| times.answers[*r].wait)
        .collect();
    assert_eq!(slowest[..2], [48.0 * MS, 21.0 * MS]);
    assert!(slowest.is_sorted_by(|a, b| a >= b));
    assert_eq!(slowest.len(), 5);
    picture("protocol_answers", &chart, [640.0, 460.0]);
}

#[test]
fn a_percentile_beyond_the_data_says_so() {
    let few =
        (0..30).map(|i| AnswerTime::new(f64::from(i), (2.0 + 0.01 * f64::from(i)) * MS, "status"));
    let (chart, reading) = AnswerTimes::new(few.collect()).draw().unwrap();
    near(
        *reading.percentiles[0].wait.as_ref().unwrap(),
        2.14 * MS,
        1e-12,
    );
    near(
        *reading.percentiles[1].wait.as_ref().unwrap(),
        2.26 * MS,
        1e-12,
    );
    let what = "answers for the percentile";
    let why = ProtocolError::TooFew {
        what,
        got: 30,
        want: 100,
    };
    assert_eq!(reading.percentiles[2].wait, Err(why));
    picture("protocol_answers_few", &chart, [640.0, 460.0]);
}

#[test]
fn equal_and_zero_waits_have_a_chart() {
    for waits in [[0.0, 0.0], [0.0, 5.0], [3.0, 3.0], [1e-9, 7.0]] {
        let answers = waits.map(|w| AnswerTime::new(0.0, w, "x")).to_vec();
        let (chart, reading) = AnswerTimes::new(answers).draw().unwrap();
        assert_eq!(reading.range, waits);
        // every answer is in a bar
        let ve_chart_kinds::ve_chart::Mark::Bars { bins, .. } = &chart.panes[0].layers[0].mark
        else {
            panic!("bars come first");
        };
        let all: f64 = (0..bins.len()).filter_map(|r| Some(bins.bin(r)?.1)).sum();
        assert_eq!(all, 2.0);
    }
}

#[test]
fn what_does_not_fit_is_refused() {
    let one = |wait| AnswerTimes::new(vec![AnswerTime::new(0.0, wait, "x")]);
    let what = "answer";
    assert_eq!(one(-1.0).read(), Err(ProtocolError::Order { what, at: 0 }));
    let nan = one(f64::NAN).read();
    assert_eq!(nan, Err(ProtocolError::NotFinite { what, at: 0 }));
    for percent in [0.0, 100.0, f64::NAN] {
        let refused = one(1.0).percentiles([percent]).read();
        assert!(
            matches!(refused, Err(ProtocolError::Setting(_))),
            "{percent}"
        );
    }
    assert!(one(1.0).limit(0.0).read().is_err());
}
