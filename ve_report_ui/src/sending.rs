//! The private send: one thread for one report, asked every frame whether it is done.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Receiver, TryRecvError};
#[cfg(not(target_arch = "wasm32"))]
use std::{error, fmt, io};

use egui::Ui;
#[cfg(not(target_arch = "wasm32"))]
use ve_basics::Repainter;
use ve_basics::copyable;
use ve_i18n::t;
use ve_theme::Tone;
use ve_theme::props::notice;
#[cfg(not(target_arch = "wasm32"))]
use vhrd_report::{Address, Packed, Receipt, SendError, Sender};

/// Why a private send gave no receipt, for the app: the window tells the person by itself.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub enum SendFailure {
    /// The sender's error. Which of them leave it open whether the report arrived is said there.
    Send(SendError),
    /// The system gave no thread for it, so nothing left.
    NoThread(io::Error),
    /// The thread that sent it stopped before it had an answer. The report may have arrived.
    Stopped,
}

/// How a private send ended: with the server's receipt or without one.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type Ended = Result<Receipt, SendFailure>;

/// How far the private send of a report is.
#[cfg_attr(
    target_arch = "wasm32",
    expect(dead_code, reason = "a browser cannot send, so it stays at NotSent")
)]
pub(crate) enum Sending {
    NotSent,
    #[cfg(not(target_arch = "wasm32"))]
    OnItsWay(Receiver<Ended>),
    /// The server took it and gave this receipt.
    Sent(String),
    Failed {
        /// What it means for the person.
        said: String,
        /// The error itself, on hover.
        why: String,
    },
}

impl Sending {
    /// Sends `report` on a thread of its own, which wakes the window through `repainter` when it is done.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn start(report: Packed, address: Address, repainter: Repainter) -> Self {
        let (done, answer) = mpsc::sync_channel(1);
        let (not_started, wake) = (done.clone(), repainter.clone());
        let thread = std::thread::Builder::new()
            .name("bug report".to_owned())
            .spawn(move || {
                // nobody waits for the answer once the window is closed
                let _ = done.send(
                    Sender::default()
                        .send(&report, &address)
                        .map_err(SendFailure::Send),
                );
                repainter.repaint();
            });
        if let Err(e) = thread {
            // it is polled like every other answer, which this function still holds the other end of
            let _ = not_started.send(Err(SendFailure::NoThread(e)));
            wake.repaint();
        }
        Self::OnItsWay(answer)
    }

    pub(crate) fn is_on_its_way(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return matches!(self, Self::OnItsWay(_));
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// Takes the answer when it is there, and gives it once.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn poll(&mut self) -> Option<Ended> {
        let Self::OnItsWay(answer) = self else {
            return None;
        };
        let ended = match answer.try_recv() {
            Ok(ended) => ended,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(SendFailure::Stopped),
        };
        *self = match &ended {
            Ok(receipt) => Self::Sent(receipt.as_str().to_owned()),
            Err(failure) => Self::Failed {
                said: said(failure),
                why: match failure {
                    SendFailure::Send(e) => e.to_string(),
                    SendFailure::NoThread(e) => e.to_string(),
                    SendFailure::Stopped => t!("failed-stopped"),
                },
            },
        };
        Some(ended)
    }

    /// Says how it ended.
    pub(crate) fn show(&self, ui: &mut Ui) {
        match self {
            Self::NotSent => {}
            #[cfg(not(target_arch = "wasm32"))]
            Self::OnItsWay(_) => {}
            Self::Sent(receipt) => {
                copyable(ui, |ui| {
                    notice(ui, Tone::Good, t!("sent", receipt = receipt.as_str()))
                });
            }
            Self::Failed { said, why } => {
                notice(ui, Tone::Crit, said.as_str()).on_hover_text(why.as_str());
            }
        }
    }
}

/// The status of a web server that gives up before the inbox behind it does.
#[cfg(not(target_arch = "wasm32"))]
const UNAVAILABLE: u16 = 503;

/// What a failure means for the person: whether the report may have arrived, and what to do.
#[cfg(not(target_arch = "wasm32"))]
fn said(failure: &SendFailure) -> String {
    let e = match failure {
        SendFailure::Send(e) => e,
        SendFailure::NoThread(_) => return t!("failed-start"),
        SendFailure::Stopped => return t!("failed-broken"),
    };
    match e {
        SendError::Offline(_) => t!("failed-offline"),
        SendError::Silent(_) => t!("failed-silent"),
        SendError::Broken(_) => t!("failed-broken"),
        SendError::NoReceipt => t!("failed-receipt"),
        SendError::Redirected { .. } | SendError::Refused { .. } => t!("failed-refused"),
        SendError::Full {
            status: UNAVAILABLE,
        } => t!("failed-busy"),
        SendError::Full { .. } => t!("failed-full"),
        SendError::TooLarge => t!("failed-large"),
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl fmt::Display for SendFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Send(e) => write!(f, "{e}"),
            Self::NoThread(e) => write!(f, "no thread to send it: {e}"),
            Self::Stopped => f.write_str("the thread that sent it stopped"),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl error::Error for SendFailure {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Send(e) => Some(e),
            Self::NoThread(e) => Some(e),
            Self::Stopped => None,
        }
    }
}
