//! The private send: one thread for one report, asked every frame whether it is done.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Receiver, TryRecvError};

use egui::Ui;
#[cfg(not(target_arch = "wasm32"))]
use ve_basics::Repainter;
use ve_basics::copyable;
use ve_i18n::t;
use ve_theme::Tone;
use ve_theme::props::notice;
#[cfg(not(target_arch = "wasm32"))]
use vhrd_report::{Address, Packed, Receipt, SendError, Sender};

/// How far the private send of a report is.
#[cfg_attr(
    target_arch = "wasm32",
    expect(dead_code, reason = "a browser cannot send, so it stays at NotSent")
)]
pub(crate) enum Sending {
    NotSent,
    #[cfg(not(target_arch = "wasm32"))]
    OnItsWay(Receiver<Result<Receipt, SendError>>),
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
        let thread = std::thread::Builder::new()
            .name("bug report".to_owned())
            .spawn(move || {
                // nobody waits for the answer once the window is closed
                let _ = done.send(Sender::default().send(&report, &address));
                repainter.repaint();
            });
        match thread {
            Ok(_) => Self::OnItsWay(answer),
            Err(e) => Self::Failed {
                said: t!("failed-start"),
                why: e.to_string(),
            },
        }
    }

    pub(crate) fn is_on_its_way(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return matches!(self, Self::OnItsWay(_));
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// Takes the answer when it is there.
    pub(crate) fn poll(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Self::OnItsWay(answer) = self {
            match answer.try_recv() {
                Ok(Ok(receipt)) => *self = Self::Sent(receipt.as_str().to_owned()),
                Ok(Err(e)) => {
                    *self = Self::Failed {
                        said: said(&e),
                        why: e.to_string(),
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    *self = Self::Failed {
                        said: t!("failed-broken"),
                        why: t!("failed-stopped"),
                    }
                }
            }
        }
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

/// What an error means for the person: whether the report may have arrived, and what to do.
#[cfg(not(target_arch = "wasm32"))]
fn said(e: &SendError) -> String {
    match e {
        SendError::Offline(_) => t!("failed-offline"),
        SendError::Silent(_) => t!("failed-silent"),
        SendError::Broken(_) => t!("failed-broken"),
        SendError::NoReceipt => t!("failed-receipt"),
        SendError::Redirected { .. } | SendError::Refused { .. } => t!("failed-refused"),
        SendError::Full { .. } => t!("failed-full"),
        SendError::TooLarge => t!("failed-large"),
    }
}
