//! A shell script in a PTY, its output and its end collected for the test.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use ve_pty::{End, Pty, PtySize, Sink, Start};

/// Longer than any script here takes, also on a loaded PC.
const PATIENCE: Duration = Duration::from_secs(20);

enum Said {
    Bytes(Vec<u8>),
    Ended(End),
}

struct Collect(Sender<Said>);

impl Sink for Collect {
    fn output(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.0.send(Said::Bytes(bytes.to_vec())).ok();
        Vec::new()
    }

    fn ended(&mut self, end: End) {
        self.0.send(Said::Ended(end)).ok();
    }
}

/// A script that runs.
pub struct Script {
    pub pty: Pty,
    said: Receiver<Said>,
    /// All output so far.
    pub output: String,
    end: Option<End>,
}

/// `start` as a script of `sh`.
pub fn sh(script: &str) -> Start {
    let size = PtySize {
        columns: 80,
        rows: 24,
    };
    Start {
        args: vec!["-c".to_owned(), script.to_owned()],
        ..Start::new("/bin/sh", size)
    }
}

impl Script {
    pub fn run(start: Start) -> Self {
        let (sender, said) = channel();
        Self {
            pty: ve_pty::start(start, Collect(sender)).expect("sh starts"),
            said,
            output: String::new(),
            end: None,
        }
    }

    /// Takes what comes next; `false` once the program has ended.
    fn step(&mut self, until: Instant) -> bool {
        let left = until.saturating_duration_since(Instant::now());
        match self.said.recv_timeout(left) {
            Ok(Said::Bytes(bytes)) => self.output += &String::from_utf8_lossy(&bytes),
            Ok(Said::Ended(end)) => self.end = Some(end),
            Err(RecvTimeoutError::Disconnected) => return false,
            Err(RecvTimeoutError::Timeout) => panic!("waited too long after {:?}", self.output),
        }
        true
    }

    /// Waits until the output holds `text`.
    pub fn wait_for(&mut self, text: &str) {
        let until = Instant::now() + PATIENCE;
        while !self.output.contains(text) {
            assert!(self.step(until), "ended with {:?}", self.output);
        }
    }

    /// Waits for the end, with all output before it.
    pub fn end(&mut self) -> End {
        let until = Instant::now() + PATIENCE;
        while self.end.is_none() {
            assert!(self.step(until), "no end was given");
        }
        self.end.clone().expect("just checked")
    }
}
