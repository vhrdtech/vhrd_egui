//! A read again every so often, one at a time, on egui's clock.

use super::{Trigger, window_time};
use std::time::Duration;

/// A timer for a panel's reads: the first frame reads, then one read is due each `every`, and only one runs at a
/// time. Time is egui's input time, so it runs the same on the web and in a test that sets it.
///
/// Each frame it asks for the frame of the next read, so a panel that shows nothing moving still reads on time.
#[derive(Debug, Clone)]
pub struct Refresh {
    every: Duration,
    /// The next read is due then, on the window's clock; `None` is at once.
    due: Option<Duration>,
    reading: bool,
}

impl Refresh {
    /// Reads in the first frame, then `every` so long.
    pub fn new(every: Duration) -> Self {
        Self {
            every,
            due: None,
            reading: false,
        }
    }

    /// How long from one read's start to the next.
    pub fn every(&self) -> Duration {
        self.every
    }

    /// Whether a read is on its way: started and not [`done`](Trigger::done) yet.
    pub fn is_reading(&self) -> bool {
        self.reading
    }
}

impl Trigger for Refresh {
    fn start(&mut self, ctx: &egui::Context) -> bool {
        let now = window_time(ctx);
        let start = !self.reading && self.due.is_none_or(|due| now >= due);
        if start {
            self.reading = true;
            self.due = Some(now.saturating_add(self.every));
        }
        if let Some(due) = self.due {
            ctx.request_repaint_after(due.saturating_sub(now));
        }
        start
    }

    fn done(&mut self, _ctx: &egui::Context) {
        self.reading = false;
    }

    /// A command finished: what it changed is read at once.
    fn answered(&mut self, ctx: &egui::Context) {
        self.due = None;
        ctx.request_repaint();
    }

    fn read_within(&mut self, ctx: &egui::Context, after: Duration) {
        let due = window_time(ctx).saturating_add(after);
        self.due = self.due.map(|sooner| sooner.min(due));
        ctx.request_repaint_after(after);
    }
}
