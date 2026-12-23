//! Queues that a flood of one kind of message does not close to the others.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::term::ClipboardType;

use super::{ANSWERS_MAX, CLIPBOARD_MAX, Report};

/// What a waiting message is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Answer,
    Title,
    Bell,
    Clipboard,
    Status,
    Notice,
    /// Nothing that anybody is told.
    Untold,
}

impl Kind {
    /// Most messages of this kind that wait. Of a title, a bell and a clipboard text only the last one matters.
    fn most(self) -> usize {
        match self {
            Self::Answer | Self::Status | Self::Notice => ANSWERS_MAX,
            Self::Title | Self::Bell | Self::Clipboard => 1,
            Self::Untold => 0,
        }
    }

    pub(super) fn of_report(report: &Report) -> Self {
        match report {
            Report::Answer(_) => Self::Answer,
            Report::Title(_) => Self::Title,
            Report::Bell => Self::Bell,
            Report::Clipboard(_) => Self::Clipboard,
            Report::Status(_) => Self::Status,
            Report::Notice(_) => Self::Notice,
        }
    }

    fn of_event(event: &Event) -> Self {
        match event {
            Event::PtyWrite(_) | Event::ColorRequest(..) | Event::TextAreaSizeRequest(_) => {
                Self::Answer
            }
            Event::Title(_) | Event::ResetTitle => Self::Title,
            Event::Bell => Self::Bell,
            // The primary selection is not the clipboard, and an empty text would only take away what the person has
            // there.
            Event::ClipboardStore(ClipboardType::Clipboard, text)
                if !text.is_empty() && text.len() <= CLIPBOARD_MAX =>
            {
                Self::Clipboard
            }
            _ => Self::Untold,
        }
    }
}

/// Adds `new` to `kept`. Where its kind has no room the oldest one goes, but an answer is dropped itself: the program
/// reads its answers in their order.
pub(super) fn push<T>(kept: &mut Vec<T>, new: T, kind_of: fn(&T) -> Kind) {
    let kind = kind_of(&new);
    let same = kept.iter().filter(|other| kind_of(other) == kind).count();
    if same >= kind.most() {
        if matches!(kind, Kind::Answer | Kind::Untold) {
            return;
        }
        if let Some(oldest) = kept.iter().position(|other| kind_of(other) == kind) {
            kept.remove(oldest);
        }
    }
    kept.push(new);
}

/// Takes alacritty's events; the terminal turns them into reports. Clones share the queue.
#[derive(Clone, Default)]
pub(crate) struct Events {
    waiting: Arc<Mutex<Vec<Event>>>,
}

impl Events {
    fn waiting(&self) -> MutexGuard<'_, Vec<Event>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The events since the last call, oldest first.
    pub(super) fn take(&self) -> Vec<Event> {
        std::mem::take(&mut *self.waiting())
    }
}

impl EventListener for Events {
    fn send_event(&self, event: Event) {
        push(&mut self.waiting(), event, Kind::of_event);
    }
}
