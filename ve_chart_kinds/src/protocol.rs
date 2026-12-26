//! Charts of protocols: who sends what to whom, how long an answer takes, how full a bus is (CHART-9).
//!
//! Each kind is a plain struct of its inputs, whose `draw` gives the chart and what was read. Times are seconds from a
//! moment near the data: seconds since 1970 have no digits left for microseconds.
//!
//! - [`Ladder`]: messages between partners as arrows, time running down, pauses folded, tries and errors marked.
//! - [`AnswerTimes`]: how long answers take, with percentiles and the slowest ones named.
//! - [`BusLoad`]: how full a bus is over time, by sender or message, and what is left free.

mod answers;
mod error;
mod ladder;
mod load;

pub use answers::{
    ANSWERS_MAX, AnswerReading, AnswerTime, AnswerTimes, PERCENTILES_MAX, Percentile,
};
pub use error::ProtocolError;
pub use ladder::{
    Answer, Ladder, LadderReading, MESSAGES_MAX, Message, NoWait, PARTNERS_MAX, Pauses, TEXT_MAX,
    To, Tries,
};
pub use load::{BusLoad, FRAMES_MAX, Frame, LoadReading, OWNERS_MAX, OwnerLoad, Peak, WINDOWS_MAX};
