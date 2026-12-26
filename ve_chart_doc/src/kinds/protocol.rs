//! Messages, answers and the load of a bus.

use ve_chart_kinds::Value;
use ve_chart_kinds::protocol::{
    self, AnswerTime, Frame, Ladder, Message, OWNERS_MAX, Pauses, ProtocolError, To,
};

use super::{Input, Made, same_length, wrong, wrong_entry};
use crate::error::{DocError, Why, shown};
use crate::read::Read;
use crate::take::{At, Numbers, Text, inputs};

inputs! {
    /// Messages between partners.
    struct MessageLadder {
        /// The names of the partners, from the left.
        partners: Vec<Text>;
        /// The messages in the order of their start.
        messages: Vec<Sent>;
        /// An answer that takes longer is marked.
        limit: Option<f64> ["s"];
        /// Silences longer than this are folded.
        pause: Option<f64> ["s"], else "silences much longer than usual are folded";
        /// Whether every silence is drawn at its length.
        keep_pauses: bool = false;
    }

    /// A message.
    struct Sent {
        /// The partner that sends it.
        from: Text;
        /// The partner that gets it; all others if left out.
        to: Option<Text>;
        /// When it starts.
        start: f64 ["s"];
        /// When it ends.
        end: f64 ["s"];
        /// What it is called.
        name: Text;
        /// Whether it wants an answer, so that a missing one is told.
        asks: bool = false;
        /// Which earlier message it answers, counted from 0.
        answers: Option<u32>;
        /// Which earlier message it is another try of, counted from 0.
        repeats: Option<u32>;
        /// What went wrong with it.
        fault: Option<Text>;
    }

    /// The times that answers took.
    struct AnswerTimes {
        /// When each question ended.
        at: Numbers ["s"];
        /// How long its answer took.
        wait: Numbers ["s"];
        /// What was asked, for the slowest ones; their numbers from 1 if left out.
        names: Option<Vec<Text>>;
        /// How many questions had no answer.
        unanswered: u32 = 0;
        /// The longest wait allowed.
        limit: Option<f64> ["s"];
        /// Which percentiles are read, above 0 and under 100.
        percentiles: Numbers ["%"] = Numbers(vec![50.0, 90.0, 99.0]);
        /// How many of the slowest are named.
        named: u32 = 5;
    }

    /// The frames on a bus.
    struct BusLoad {
        /// When each frame starts, in order.
        start: Numbers ["s"];
        /// When each ends.
        end: Numbers ["s"];
        /// Whose each is: an address or the number of a message.
        owner: Numbers;
        /// Names for the numbers in `owner`, the first for 0; without them the numbers are the names.
        names: Option<Vec<Text>>;
        /// From when to when the bus was watched.
        span: Option<[f64; 2]> ["s"], else "from the first frame to the end of the last";
        /// Over how long each load is taken.
        window: Option<f64> ["s"], else "about a hundredth of the time";
        /// Stretches that were not recorded, `[from, to]`.
        missing: Option<Vec<[f64; 2]>> ["s"];
    }
}

/// The field that an error belongs to, whose words for its lists are `places`.
fn place(at: &At<'_>, places: &[(&str, &str)], error: ProtocolError) -> DocError {
    let field = |what: &str| {
        let place = places.iter().find(|(w, _)| *w == what);
        place.map_or("", |(_, field)| *field)
    };
    match &error {
        ProtocolError::NotFinite { what, at: row }
        | ProtocolError::Order { what, at: row }
        | ProtocolError::Unknown { what, at: row } => match field(what) {
            "" => wrong(at, "", error),
            name => wrong_entry(at, name, *row, error),
        },
        ProtocolError::TooFew { what, .. } | ProtocolError::TooMany { what, .. } => {
            wrong(at, field(what), error)
        }
        _ => wrong(at, "", error),
    }
}

impl Input for MessageLadder {
    fn make(self, at: &At<'_>) -> Made {
        let names: Vec<String> = self.partners.into_iter().map(|p| p.0).collect();
        let list = at.field("messages", "");
        let mut messages = Vec::with_capacity(self.messages.len());
        for (i, sent) in self.messages.into_iter().enumerate() {
            let at = list.entry(i);
            let partner = |field: &str, name: &Text| {
                names.iter().position(|n| *n == name.0).ok_or_else(|| {
                    at.field(field, "").fail(Why::Unknown {
                        got: shown(&name.0),
                        known: names.clone(),
                    })
                })
            };
            let to = match &sent.to {
                Some(name) => To::One(partner("to", name)?),
                None => To::All,
            };
            let span = [sent.start, sent.end];
            let mut message = Message::new(partner("from", &sent.from)?, to, span, sent.name.0);
            message.asks = sent.asks;
            message.answers = sent.answers.map(|row| row as usize);
            message.repeats = sent.repeats.map(|row| row as usize);
            message.fault = sent.fault.map(|t| t.0);
            messages.push(message);
        }
        let mut ladder = Ladder::new(names, messages);
        ladder.limit = self.limit;
        ladder.pauses = match (self.pause, self.keep_pauses) {
            (Some(length), false) => Pauses::Longer(length),
            (None, true) => Pauses::Kept,
            (None, false) => Pauses::Usual,
            (Some(_), true) => {
                let why = Why::Value("no pause is folded with `keep_pauses`");
                return Err(at.field("pause", "").fail(why));
            }
        };
        let places = [
            ("message", "messages"),
            ("messages", "messages"),
            ("partners", "partners"),
        ];
        let (chart, got) = ladder.draw().map_err(|e| place(at, &places, e))?;
        let name = |row: usize| ladder.messages.get(row).map(|m| m.name.as_str());
        let mut read = Read::default();
        read.count("answers", got.answers.len());
        read.count("answers over the limit", got.late.len());
        read.count("questions without an answer", got.unanswered.len());
        read.count("messages that went wrong", got.faults.len());
        read.count("silences folded", got.pauses.len());
        read.table(
            "answers",
            [("to", ""), ("answer", ""), ("wait", "s"), ("late", "")],
            got.answers.iter().enumerate().map(|(row, a)| {
                [
                    name(a.asked).into(),
                    name(a.answered).into(),
                    a.wait.ok().into(),
                    got.late.contains(&row).then_some("yes").into(),
                ]
            }),
        );
        let rows = got.unanswered.iter();
        read.table(
            "without an answer",
            [("message, from 0", ""), ("name", "")],
            rows.map(|row| [(*row).into(), name(*row).into()]),
        );
        let faults = got.faults.iter();
        read.table(
            "went wrong",
            [("message, from 0", ""), ("name", ""), ("why", "")],
            faults.map(|row| {
                let fault = ladder.messages.get(*row).and_then(|m| m.fault.as_deref());
                [(*row).into(), name(*row).into(), fault.into()]
            }),
        );
        Ok((chart, read))
    }
}

impl Input for AnswerTimes {
    fn make(self, at: &At<'_>) -> Made {
        let rows = self.at.0.len();
        let names = self.names.as_ref().map_or(rows, Vec::len);
        same_length(at, rows, &[("wait", self.wait.0.len()), ("names", names)])?;
        let name = |i: usize| match &self.names {
            Some(names) => names[i].0.clone(),
            None => (i + 1).to_string(),
        };
        let times = self.at.0.iter().zip(&self.wait.0).enumerate();
        let answers = times.map(|(i, (at, wait))| AnswerTime::new(*at, *wait, name(i)));
        let mut answers = protocol::AnswerTimes::new(answers.collect())
            .unanswered(self.unanswered as usize)
            .percentiles(self.percentiles.0)
            .named(self.named as usize);
        answers.limit = self.limit;
        let places = [
            ("answer", "wait"),
            ("answers", "at"),
            ("percentiles", "percentiles"),
            ("named answers", "named"),
        ];
        let (chart, got) = answers.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        for p in &got.percentiles {
            let wait = p.wait.as_ref().map(|w| Value::exact(*w));
            let name = format!("{} % of answers took at most", p.percent);
            read.result(&name, wait.map_err(ToString::to_string), "s");
        }
        read.number("shortest wait", got.range[0], "s");
        read.number("longest wait", got.range[1], "s");
        read.count("answers", got.count);
        if let Some(late) = got.late {
            read.count("answers over the limit", late);
        }
        read.count("questions without an answer", answers.unanswered);
        let slowest = got
            .slowest
            .iter()
            .filter_map(|row| answers.answers.get(*row));
        read.table(
            "slowest answers",
            [("name", ""), ("at", "s"), ("wait", "s")],
            slowest.map(|a| [a.name.as_str().into(), a.at.into(), a.wait.into()]),
        );
        Ok((chart, read))
    }
}

/// The names of the owners, and which of them each number of `owner` is.
fn owners(
    numbers: &[f64],
    names: Option<Vec<Text>>,
    at: &At<'_>,
) -> Result<(Vec<String>, Vec<usize>), DocError> {
    let list = at.field("owner", "");
    let is_whole = |v: f64| v >= 0.0 && v == v.trunc() && v <= f64::from(u32::MAX);
    if let Some(i) = numbers.iter().position(|v| !is_whole(*v)) {
        let why = Why::Value("a whole number from 0 belongs here");
        return Err(list.entry(i).fail(why));
    }
    if let Some(names) = names {
        let rows: Vec<usize> = numbers.iter().map(|v| *v as usize).collect();
        if let Some(i) = rows.iter().position(|row| *row >= names.len()) {
            let why = Why::Value("there is no name for this number");
            return Err(list.entry(i).fail(why));
        }
        return Ok((names.into_iter().map(|n| n.0).collect(), rows));
    }
    let mut known: Vec<u32> = numbers.iter().map(|v| *v as u32).collect();
    known.sort_unstable();
    known.dedup();
    super::at_most(at, "owner", "owners", known.len(), OWNERS_MAX)?;
    let row = |v: &f64| known.binary_search(&(*v as u32)).unwrap_or_default();
    let rows = numbers.iter().map(row).collect();
    Ok((known.iter().map(u32::to_string).collect(), rows))
}

impl Input for BusLoad {
    fn make(self, at: &At<'_>) -> Made {
        let rows = self.start.0.len();
        let lengths = [("end", self.end.0.len()), ("owner", self.owner.0.len())];
        same_length(at, rows, &lengths)?;
        let (names, owner) = owners(&self.owner.0, self.names, at)?;
        let ends = self.end.0.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let span = match (self.span, self.start.0.first()) {
            (Some(span), _) => span,
            (None, Some(start)) => [*start, ends],
            (None, None) => {
                let why = Why::Value("no frame; then `span` says how long the bus was watched");
                return Err(at.field("start", "").fail(why));
            }
        };
        let spans = self.start.0.iter().zip(&self.end.0);
        let frames = spans.zip(&owner).map(|((start, end), owner)| Frame {
            span: [*start, *end],
            owner: *owner,
        });
        let mut load = protocol::BusLoad::new(names, frames.collect(), span);
        load.window = self.window;
        load.missing = self.missing.unwrap_or_default();
        let places = [
            ("frame", "start"),
            ("frames", "start"),
            ("owners", "owner"),
            ("stretch not recorded", "missing"),
        ];
        let (chart, got) = load.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        read.number("time taken", 100.0 * got.mean, "%");
        read.number("time free", 100.0 * got.free, "%");
        if let Some(peak) = &got.peak {
            read.number("fullest window", 100.0 * peak.share, "%");
            read.number("start of the fullest window", peak.span[0], "s");
        }
        read.number("length of a window", got.window, "s");
        read.number("time that two frames claim", got.overlap, "s");
        read.number("time not recorded", got.missing, "s");
        read.table(
            "owners",
            [("name", ""), ("frames", ""), ("share", "%")],
            got.owners.iter().map(|o| {
                let name = load.owners.get(o.owner).map(String::as_str);
                [name.into(), o.frames.into(), (100.0 * o.share).into()]
            }),
        );
        Ok((chart, read))
    }
}
