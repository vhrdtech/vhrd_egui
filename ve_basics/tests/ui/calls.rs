//! A panel on `calls::Feed` in real frames: it reads on its timer, a click sends a command, its answer reads again
//! at once, a full queue disables the button with the reason, and a failed read shows Retry (BAS-17).

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::fmt;
use std::future::pending;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use ve_basics::calls::im_promise::{Manual, Promise, Runtime, Settings, Spec, Transient, Wake};
use ve_basics::calls::{Feed, status};

const SEND: &str = "Send";

enum Done {
    Read,
    Sent(&'static str),
}

#[derive(Debug)]
struct Refused;

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the device refused")
    }
}

impl Transient for Refused {
    fn is_transient(&self) -> bool {
        false
    }
}

struct Panel {
    runtime: Runtime,
    feed: Feed<Done, Refused>,
    reads: usize,
    answer: Option<&'static str>,
    /// The next command never finishes.
    hangs: bool,
    /// Reads fail while set.
    refusing: Arc<AtomicBool>,
}

impl Panel {
    fn new(runtime: Runtime, hangs: bool) -> Self {
        Self {
            runtime,
            feed: Feed::new(Duration::from_secs(1)).with_commands_max(1),
            reads: 0,
            answer: None,
            hangs,
            refusing: Arc::new(AtomicBool::new(false)),
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        let runtime = self.runtime.clone();
        let refusing = Arc::clone(&self.refusing);
        let read = move || {
            Promise::call(&runtime, Spec::read("read"), move || {
                let refused = refusing.load(Ordering::Relaxed);
                async move {
                    if refused {
                        Err(Refused)
                    } else {
                        Ok(Done::Read)
                    }
                }
            })
        };
        for done in self.feed.poll(ui.ctx(), read) {
            match done {
                Ok(Done::Read) => self.reads += 1,
                Ok(Done::Sent(answer)) => self.answer = Some(answer),
                Err(failure) => panic!("no command fails here: {failure}"),
            }
        }
        if let Some(reading) = self.feed.reading_mut() {
            status(ui, reading, "Reading");
        }
        ui.label(format!("{} reads", self.reads));
        ui.label(format!("answer: {}", self.answer.unwrap_or("none")));
        let full = self.feed.is_full();
        let send = ui
            .add_enabled(!full, egui::Button::new(SEND))
            .on_hover_text("Send the command")
            .on_disabled_hover_text("not sent: a command waits for its answer already");
        if send.clicked() {
            let runtime = self.runtime.clone();
            let hangs = self.hangs;
            self.feed
                .send(move || {
                    if hangs {
                        Promise::call(&runtime, Spec::command("hangs"), pending)
                    } else {
                        Promise::call(&runtime, Spec::command("send"), || async {
                            Ok(Done::Sent("done"))
                        })
                    }
                })
                .expect("the button is disabled while full");
        }
    }
}

fn harness(hangs: bool) -> (Harness<'static, Panel>, Manual) {
    let (runtime, manual) = Runtime::manual(Wake::None, Settings::default());
    let h = Harness::builder()
        .with_size(egui::vec2(320.0, 140.0))
        .build_ui_state(
            |ui, panel: &mut Panel| panel.ui(ui),
            Panel::new(runtime, hangs),
        );
    (h, manual)
}

/// A frame at `seconds` of egui time.
fn frame_at(h: &mut Harness<'_, Panel>, seconds: f64) {
    h.input_mut().time = Some(seconds);
    h.step();
}

#[test]
fn a_feed_reads_on_its_timer_and_again_after_a_command() {
    let (mut h, manual) = harness(false);
    frame_at(&mut h, 0.0);
    manual.settle();
    frame_at(&mut h, 0.5);
    assert_eq!(
        h.state().reads,
        1,
        "the first frame read, the next one is a second on"
    );
    h.get_by_label(SEND).click();
    h.step();
    manual.settle();
    h.step();
    assert_eq!(h.state().answer, Some("done"));
    h.step();
    manual.settle();
    h.step();
    assert_eq!(h.state().reads, 2, "the answer made a read due at once");
    h.get_by_label("2 reads");
    frame_at(&mut h, 3.0);
    manual.settle();
    frame_at(&mut h, 3.05);
    assert_eq!(h.state().reads, 3, "a second after the last read");
}

#[test]
fn a_full_feed_disables_its_send_button() {
    let (mut h, manual) = harness(true);
    frame_at(&mut h, 0.0);
    assert!(!h.get_by_label(SEND).accesskit_node().is_disabled());
    h.get_by_label(SEND).click();
    h.step();
    manual.settle();
    h.run_steps(2);
    assert!(
        h.get_by_label(SEND).accesskit_node().is_disabled(),
        "one command waits, the most"
    );
    assert_eq!(h.state().answer, None);
}

#[test]
fn a_failed_read_shows_why_and_retry_reads_again() {
    let (mut h, manual) = harness(false);
    h.state().refusing.store(true, Ordering::Relaxed);
    frame_at(&mut h, 0.0);
    manual.settle();
    frame_at(&mut h, 0.1);
    h.get_by_label("Reading failed: the device refused");
    h.state().refusing.store(false, Ordering::Relaxed);
    h.get_by_label("Retry").click();
    h.step();
    manual.settle();
    frame_at(&mut h, 0.2);
    assert_eq!(
        h.state().reads,
        1,
        "Retry read long before the period is over"
    );
    assert!(h.query_by_label("Retry").is_none(), "the read answered");
}

#[test]
fn a_slow_read_shows_a_spinner_only_after_a_while() {
    let (runtime, manual) = Runtime::manual(Wake::None, Settings::default());
    let mut h = Harness::builder()
        .with_size(egui::vec2(320.0, 80.0))
        .build_ui_state(
            |ui, promise: &mut Promise<(), Refused>| {
                status(ui, promise, "Opening the capture");
            },
            Promise::call(&runtime, Spec::read("open"), pending),
        );
    h.step();
    assert!(
        h.query_by_label_contains("Opening the capture").is_none(),
        "a young call shows nothing"
    );
    manual.advance(Duration::from_secs(3));
    h.step();
    h.get_by_label("Opening the capture, 3 s");
}
