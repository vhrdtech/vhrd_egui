//! The ladder: messages between partners as arrows, time running down.

use std::fmt;

use ve_chart::{
    Axis, Chart, Column, Dash, DataError, Folds, Layer, Look, Mark, Name, Pane, Role, Series,
    Symbol, Unit, Xy,
};

use super::ProtocolError;
use super::error::{count, stretches};
use crate::value::short;

/// The most messages of a ladder. Of more the caller gives a stretch.
pub const MESSAGES_MAX: usize = 10_000;
/// The most partners of a ladder.
pub const PARTNERS_MAX: usize = 64;
/// The most bytes of a name or a fault.
pub const TEXT_MAX: usize = 200;

/// A silence is a pause when it is this many times longer than a usual one.
const PAUSE_OVER: f64 = 8.0;
/// Half the width of the bar of a wait, in parts of the way between two partners.
const WAIT_HALF: f64 = 0.02;
/// Where the bracket of tries stands beside its sender.
const TRIES_AT: [f64; 2] = [0.05, 0.07];

/// To whom a message goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum To {
    /// To this partner.
    One(usize),
    /// To every other partner, as on a bus without addresses.
    All,
}

/// A message.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Message {
    /// Which partner sends it.
    pub from: usize,
    /// Who gets it.
    pub to: To,
    /// When its first and its last bit are sent, in seconds.
    pub span: [f64; 2],
    /// What it is called.
    pub name: String,
    /// Whether an answer belongs to it, so that a missing one is told.
    pub asks: bool,
    /// Which earlier message it answers.
    pub answers: Option<usize>,
    /// Which earlier message it is another try of: the first try or a later one.
    pub repeats: Option<usize>,
    /// What went wrong with it.
    pub fault: Option<String>,
}

impl Message {
    /// The message `name` from one partner to another over `span` in seconds.
    pub fn new(from: usize, to: To, span: [f64; 2], name: impl Into<String>) -> Self {
        Self {
            from,
            to,
            span,
            name: name.into(),
            asks: false,
            answers: None,
            repeats: None,
            fault: None,
        }
    }

    /// It wants an answer.
    #[must_use]
    pub fn asks(mut self) -> Self {
        self.asks = true;
        self
    }

    /// It answers message `row`.
    #[must_use]
    pub fn answers(mut self, row: usize) -> Self {
        self.answers = Some(row);
        self
    }

    /// It is another try of message `row`.
    #[must_use]
    pub fn repeats(mut self, row: usize) -> Self {
        self.repeats = Some(row);
        self
    }

    /// It went wrong.
    #[must_use]
    pub fn fault(mut self, why: impl Into<String>) -> Self {
        self.fault = Some(why.into());
        self
    }
}

/// Which silences are folded.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum Pauses {
    /// Those much longer than a usual message and a usual answer time, or a usual silence where nothing is answered.
    #[default]
    Usual,
    /// Those longer than this, in seconds.
    Longer(f64),
    /// None.
    Kept,
}

/// Messages between partners.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Ladder {
    /// Their names, from the left.
    pub partners: Vec<String>,
    /// The messages in the order of their start.
    pub messages: Vec<Message>,
    /// An answer that takes longer than this many seconds is marked.
    pub limit: Option<f64>,
    /// Which silences are folded.
    pub pauses: Pauses,
}

/// Why a wait has no length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoWait {
    /// The answer starts before the question ends.
    Early,
}

impl fmt::Display for NoWait {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Early => write!(f, "the answer starts before the question ends"),
        }
    }
}

impl std::error::Error for NoWait {}

/// A question and its answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Answer {
    /// The message that asks.
    pub asked: usize,
    /// The message that answers.
    pub answered: usize,
    /// From the end of the question to the start of the answer, in seconds.
    // spirit-level: allow(exact-units-quantity) a kind reads plain numbers, as the f64 columns of a chart hold them
    pub wait: Result<f64, NoWait>,
}

/// A message that was sent more than once.
#[derive(Clone, Debug, PartialEq)]
pub struct Tries {
    /// The tries in order.
    pub messages: Vec<usize>,
    /// The first answer to any of them.
    pub answered: Option<usize>,
}

/// What a ladder tells. Messages are named by their row in [`Ladder::messages`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LadderReading {
    /// The answers in order.
    pub answers: Vec<Answer>,
    /// The answers over the limit, by their row in [`Self::answers`].
    pub late: Vec<usize>,
    /// The messages that ask and have no answer here.
    pub unanswered: Vec<usize>,
    /// The messages sent more than once.
    pub tries: Vec<Tries>,
    /// The messages that went wrong.
    pub faults: Vec<usize>,
    /// The silences that are folded, from and to in seconds.
    pub pauses: Vec<[f64; 2]>,
    /// By layer of the chart, which message each of its rows belongs to.
    pub rows: Vec<Vec<usize>>,
}

/// How a message is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    Answer,
    Noted,
    Fault,
}

/// Layers with the message of each of their rows.
#[derive(Default)]
struct Drawn {
    layers: Vec<Layer>,
    rows: Vec<Vec<usize>>,
}

impl Drawn {
    /// Adds a layer unless it is empty.
    fn add(&mut self, name: &str, mark: Mark, look: Look, rows: Vec<usize>) {
        if !rows.is_empty() {
            self.layers.push(Layer::new(name, mark, look.unnamed()));
            self.rows.push(rows);
        }
    }
}

impl Ladder {
    /// `messages` between `partners`.
    pub fn new(
        partners: impl IntoIterator<Item = impl Into<String>>,
        messages: Vec<Message>,
    ) -> Self {
        Self {
            partners: partners.into_iter().map(Into::into).collect(),
            messages,
            limit: None,
            pauses: Pauses::Usual,
        }
    }

    /// With answers that take longer than `wait` seconds marked.
    #[must_use]
    pub fn limit(mut self, wait: f64) -> Self {
        self.limit = Some(wait);
        self
    }

    /// With these silences folded.
    #[must_use]
    pub fn pauses(mut self, pauses: Pauses) -> Self {
        self.pauses = pauses;
        self
    }

    /// The chart and what was read.
    pub fn draw(&self) -> Result<(Chart, LadderReading), ProtocolError> {
        let mut reading = self.read()?;
        let drawn = self.layers(&reading)?;
        reading.rows = drawn.rows;
        let mut time = Axis::new("Time", "s").reversed();
        if !reading.pauses.is_empty() {
            time = time.folded(Folds::new(reading.pauses.iter().copied())?);
        }
        let plane = Xy::new(
            Axis::of_names("", self.partners.iter().map(String::as_str)),
            time,
        );
        Ok((Chart::new([Pane::new(plane, drawn.layers)]), reading))
    }

    /// What the messages tell, without a chart: [`LadderReading::rows`] stays empty.
    pub fn read(&self) -> Result<LadderReading, ProtocolError> {
        self.check()?;
        let wait = |asked: usize, answered: usize| {
            let wait = self.messages[answered].span[0] - self.messages[asked].span[1];
            if wait >= 0.0 {
                Ok(wait)
            } else {
                Err(NoWait::Early)
            }
        };
        let mut first_answer: Vec<Option<usize>> = vec![None; self.messages.len()];
        let mut answers = Vec::new();
        for (answered, message) in self.messages.iter().enumerate() {
            let Some(asked) = message.answers else {
                continue;
            };
            first_answer[asked].get_or_insert(answered);
            answers.push(Answer {
                asked,
                answered,
                wait: wait(asked, answered),
            });
        }
        let is_late = |a: &Answer| matches!((a.wait, self.limit), (Ok(w), Some(l)) if w > l);
        let rows = |is: &dyn Fn(usize, &Message) -> bool| {
            let all = self.messages.iter().enumerate();
            all.filter(|(i, m)| is(*i, m)).map(|(i, _)| i).collect()
        };
        Ok(LadderReading {
            late: (0..answers.len())
                .filter(|i| is_late(&answers[*i]))
                .collect(),
            unanswered: rows(&|i, m| m.asks && first_answer[i].is_none()),
            faults: rows(&|_, m| m.fault.is_some()),
            tries: self.tries(&first_answer),
            pauses: self.silences(&answers),
            rows: Vec::new(),
            answers,
        })
    }

    fn check(&self) -> Result<(), ProtocolError> {
        count("partners", self.partners.len(), [2, PARTNERS_MAX])?;
        count("messages", self.messages.len(), [1, MESSAGES_MAX])?;
        let is_length = |v: f64| v > 0.0 && v.is_finite();
        if self.limit.is_some_and(|l| !is_length(l)) {
            return Err(ProtocolError::Setting("the limit is not above 0"));
        }
        if matches!(self.pauses, Pauses::Longer(over) if !is_length(over)) {
            return Err(ProtocolError::Setting("the shortest pause is not above 0"));
        }
        stretches("message", self.messages.iter().map(|m| m.span))?;
        let texts = self
            .messages
            .iter()
            .flat_map(|m| [Some(&m.name), m.fault.as_ref()]);
        let texts = texts.flatten().chain(&self.partners);
        let longest = texts.map(String::len).max().unwrap_or(0);
        count("bytes in a name", longest, [0, TEXT_MAX])?;
        for (at, m) in self.messages.iter().enumerate() {
            let is_there = |p: usize| p < self.partners.len();
            let has_partners = is_there(m.from)
                && match m.to {
                    To::One(to) => is_there(to) && to != m.from,
                    To::All => true,
                };
            let is_before = |row: Option<usize>| row.is_none_or(|row| row < at);
            if !has_partners || !is_before(m.answers) || !is_before(m.repeats) {
                return Err(ProtocolError::Unknown {
                    what: "message",
                    at,
                });
            }
        }
        Ok(())
    }

    fn tries(&self, first_answer: &[Option<usize>]) -> Vec<Tries> {
        // the group of each message
        let mut group: Vec<Option<usize>> = vec![None; self.messages.len()];
        let mut all: Vec<Tries> = Vec::new();
        for (row, message) in self.messages.iter().enumerate() {
            let Some(before) = message.repeats else {
                continue;
            };
            let at = *group[before].get_or_insert_with(|| {
                all.push(Tries {
                    messages: vec![before],
                    answered: None,
                });
                all.len() - 1
            });
            group[row] = Some(at);
            all[at].messages.push(row);
        }
        for tries in &mut all {
            let answers = tries.messages.iter().filter_map(|row| first_answer[*row]);
            tries.answered = answers.min();
        }
        all
    }

    /// The silences to fold, whole, so that the length at a fold is that of the silence.
    fn silences(&self, answers: &[Answer]) -> Vec<[f64; 2]> {
        let mut silent = Vec::new();
        let mut end = f64::NEG_INFINITY;
        for message in &self.messages {
            if end.is_finite() && message.span[0] > end {
                silent.push([end, message.span[0]]);
            }
            end = end.max(message.span[1]);
        }
        let over = match self.pauses {
            Pauses::Kept => return Vec::new(),
            Pauses::Longer(over) => over,
            Pauses::Usual => {
                let lengths = self.messages.iter().map(|m| m.span[1] - m.span[0]);
                let waits = middle(answers.iter().filter_map(|a| a.wait.ok()));
                let silence = waits.or_else(|| middle(silent.iter().map(|[a, b]| b - a)));
                let usual = silence.unwrap_or(0.0).max(middle(lengths).unwrap_or(0.0));
                PAUSE_OVER * usual
            }
        };
        silent.retain(|[a, b]| b - a > over);
        silent
    }

    fn kind(&self, row: usize, unanswered: &[usize]) -> Kind {
        let message = &self.messages[row];
        if message.fault.is_some() {
            Kind::Fault
        } else if message.repeats.is_some() || unanswered.binary_search(&row).is_ok() {
            Kind::Noted
        } else if message.answers.is_some() {
            Kind::Answer
        } else {
            Kind::Plain
        }
    }

    /// The arrows of a message.
    fn arrows(&self, message: &Message) -> impl Iterator<Item = [[f64; 2]; 2]> + use<> {
        let last = self.partners.len() - 1;
        let ends = match message.to {
            To::One(to) => [Some(to), None],
            To::All => [Some(0), Some(last)],
        };
        let (from, [start, end]) = (message.from, message.span);
        let ends = ends.into_iter().flatten().filter(move |to| *to != from);
        ends.map(move |to| [[from as f64, start], [to as f64, end]])
    }

    /// Where an arrow of a message to all passes a partner between its ends, who gets it
    /// too; nowhere for one that went wrong.
    fn passed(&self, message: &Message, [from, to]: [[f64; 2]; 2]) -> Vec<[f64; 2]> {
        if message.to != To::All || message.fault.is_some() {
            return Vec::new();
        }
        let between = (0..self.partners.len()).map(|p| p as f64);
        let between = between.filter(|p| from[0].min(to[0]) < *p && *p < from[0].max(to[0]));
        let on_arrow = |p: f64| {
            let part = (p - from[0]) / (to[0] - from[0]);
            [p, from[1] + part * (to[1] - from[1])]
        };
        between.map(on_arrow).collect()
    }

    fn layers(&self, reading: &LadderReading) -> Result<Drawn, ProtocolError> {
        let mut drawn = Drawn::default();
        self.waits(reading, &mut drawn);
        self.brackets(reading, &mut drawn);
        let all: Vec<Kind> = (0..self.messages.len())
            .map(|row| self.kind(row, &reading.unanswered))
            .collect();
        let kinds = &all;
        let looks = [
            (Kind::Plain, Look::series(0)),
            (Kind::Answer, Look::series(0).dash(Dash::Dashed)),
            (Kind::Noted, Look::role(Role::Warning).dash(Dash::Dotted)),
            (Kind::Fault, Look::role(Role::Fault)),
        ];
        let of = |kind: Kind| {
            let all = self.messages.iter().enumerate();
            all.filter(move |(row, _)| kinds[*row] == kind)
        };
        for (kind, look) in looks {
            let all = of(kind).flat_map(|(row, m)| self.arrows(m).map(move |a| (row, a)));
            let (rows, arrows) = all.unzip();
            drawn.add("messages", Mark::Arrows(arrows), look, rows);
        }
        let heard = self.messages.iter().enumerate().flat_map(|(row, m)| {
            let points = self.arrows(m).flat_map(|arrow| self.passed(m, arrow));
            points.map(move |at| (row, at))
        });
        let (rows, heard): (Vec<_>, Vec<_>) = heard.unzip();
        let look = Look::series(0).symbol(Symbol::Dot).size(5.0);
        drawn.add("heard", Mark::Points(points(&heard)?), look, rows);
        let crosses = of(Kind::Fault).flat_map(|(row, m)| self.arrows(m).map(move |a| (row, a[1])));
        let (rows, ends): (Vec<_>, Vec<_>) = crosses.unzip();
        let look = Look::role(Role::Fault).symbol(Symbol::Cross).size(9.0);
        drawn.add("faults", Mark::Points(points(&ends)?), look, rows);
        // trouble gets its name first
        let try_of = self.try_numbers(reading);
        for (kind, role) in [
            (Kind::Fault, Role::Fault),
            (Kind::Noted, Role::Warning),
            (Kind::Plain, Role::Outline),
            (Kind::Answer, Role::Outline),
        ] {
            let name = |(row, m): (usize, &Message)| {
                let [a, b] = self.arrows(m).last()?;
                let middle = [a[0].midpoint(b[0]), a[1].midpoint(b[1])];
                let is_silent = reading.unanswered.binary_search(&row).is_ok();
                Some((row, Name::new(middle, told(m, try_of[row], is_silent))))
            };
            let (rows, names) = of(kind).filter_map(name).unzip();
            drawn.add("names", Mark::Names(names), Look::role(role), rows);
        }
        self.lengths(reading, &mut drawn);
        Ok(drawn)
    }

    /// Which try of its group each message is, from 1; 0 for one sent once.
    fn try_numbers(&self, reading: &LadderReading) -> Vec<usize> {
        let mut numbers = vec![0; self.messages.len()];
        for tries in &reading.tries {
            for (k, row) in tries.messages.iter().enumerate() {
                numbers[*row] = k + 1;
            }
        }
        numbers
    }

    /// The waits of answers in time and of late ones, each with its answer.
    fn by_limit<'a>(
        &'a self,
        reading: &'a LadderReading,
    ) -> [(Role, impl Iterator<Item = (usize, [f64; 3])> + 'a); 2] {
        [(false, Role::Quiet), (true, Role::Warning)].map(|(late, role)| {
            let all = reading.answers.iter().enumerate();
            let of = all.filter(move |(i, _)| reading.late.binary_search(i).is_ok() == late);
            let waits = of.filter_map(|(_, a)| {
                a.wait.ok()?;
                let answer = &self.messages[a.answered];
                let ends = [self.messages[a.asked].span[1], answer.span[0]];
                Some((a.answered, [answer.from as f64, ends[0], ends[1]]))
            });
            (role, waits)
        })
    }

    /// A bar on the line of the one who answers, for as long as the wait.
    fn waits(&self, reading: &LadderReading, drawn: &mut Drawn) {
        for (role, waits) in self.by_limit(reading) {
            let bar = |(row, [x, from, to]): (usize, [f64; 3])| {
                (row, [[x - WAIT_HALF, from], [x + WAIT_HALF, to]])
            };
            let (rows, bars): (Vec<_>, Vec<_>) = waits.map(bar).unzip();
            drawn.add("waits", Mark::Boxes(bars.into()), Look::role(role), rows);
        }
    }

    /// How long each wait is, at its bar.
    fn lengths(&self, reading: &LadderReading, drawn: &mut Drawn) {
        let unit = Unit::new("s");
        for (role, waits) in self.by_limit(reading) {
            let name = |(row, [x, from, to]): (usize, [f64; 3])| {
                (
                    row,
                    Name::new([x, from.midpoint(to)], short(to - from, &unit)),
                )
            };
            let (rows, names) = waits.map(name).unzip();
            drawn.add("answer times", Mark::Names(names), Look::role(role), rows);
        }
    }

    /// A bracket beside the sender from the first try to the last.
    fn brackets(&self, reading: &LadderReading, drawn: &mut Drawn) {
        let bracket = |tries: &Tries| {
            let [first, last] = [*tries.messages.first()?, *tries.messages.last()?];
            let (first, last) = (&self.messages[first], &self.messages[last]);
            let x = first.from as f64;
            // outside at the left edge, else on the side of the others
            let side = if first.from == 0 { -1.0 } else { 1.0 };
            let [near, far] = TRIES_AT.map(|off| x + side * off);
            Some((
                tries.messages[0],
                [[near, first.span[0]], [far, last.span[1]]],
            ))
        };
        let (rows, boxes): (Vec<_>, Vec<_>) = reading.tries.iter().filter_map(bracket).unzip();
        let look = Look::role(Role::Warning);
        drawn.add("tries", Mark::Boxes(boxes.into()), look, rows);
    }
}

/// What stands at a message.
fn told(message: &Message, number: usize, is_silent: bool) -> String {
    let mut text = message.name.clone();
    if number > 0 {
        text.push_str(&format!(" (try {number})"));
    }
    if let Some(why) = &message.fault {
        text.push_str(": ");
        text.push_str(why);
    } else if is_silent {
        text.push_str(": no answer");
    }
    text
}

fn points(points: &[[f64; 2]]) -> Result<Series, DataError> {
    let column = |i: usize| points.iter().map(|p| p[i]).collect::<Column>();
    Series::new(column(0), column(1))
}

/// The middle one, of an even count the lower one; `None` of none.
fn middle(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut all: Vec<f64> = values.collect();
    if all.is_empty() {
        return None;
    }
    let at = (all.len() - 1) / 2;
    Some(*all.select_nth_unstable_by(at, f64::total_cmp).1)
}
