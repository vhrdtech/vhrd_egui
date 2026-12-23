//! What a program says it is doing: OSC 7501 and OSC 9, which alacritty's parser drops (TERM-1).

use crate::model::Report;

/// Most bytes of one of these sequences; a longer one is skipped to its end.
pub const SCAN_MAX: usize = 8 * 1024;
/// Most characters kept of each text in them; the rest is cut.
pub const TEXT_MAX: usize = 256;

/// What a program is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// It waits for its next task.
    Idle,
    /// It works.
    Working,
    /// It waits for an answer of the person.
    Blocked,
    /// It has finished its task.
    Done,
    /// It stopped at an error.
    Error,
}

/// A program's status (OSC 7501).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// What it is doing; `None` when it took its status back.
    pub phase: Option<Phase>,
    /// What it works on, in its own words; control characters removed. Empty when it did not say.
    pub text: String,
}

/// Finds the sequences in bytes that arrive cut anywhere. The bytes also go to alacritty's parser.
#[derive(Debug, Default)]
pub(crate) struct Scan {
    /// The bytes of a sequence that has not ended, at most [`SCAN_MAX`].
    open: Vec<u8>,
}

impl Scan {
    /// Takes the next `bytes` and gives each finished sequence to `found`.
    // TODO(TERM-1): find OSC 7501 and OSC 9, ended by BEL or ST, also when cut between two calls.
    pub(crate) fn feed(&mut self, bytes: &[u8], found: &mut dyn FnMut(Report)) {
        let _ = (bytes, found);
        self.open.clear();
    }
}
