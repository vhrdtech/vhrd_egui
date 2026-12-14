//! A panel on `calls::Feed` in real frames: it reads on its timer, a click sends a command, its answer reads again
//! at once, and a full queue disables the button with the reason (BAS-17).

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::future::{pending, ready};
use std::time::Duration;
use ve_basics::calls::Feed;

const SEND: &str = "Send";

enum Done {
    Read,
    Sent(&'static str),
}

struct Panel {
    feed: Feed<Done>,
    reads: usize,
    answer: Option<&'static str>,
    /// The next command never finishes.
    hangs: bool,
}

impl Panel {
    fn new(hangs: bool) -> Self {
        Self {
            feed: Feed::new(Duration::from_secs(1)).with_commands_max(1),
            reads: 0,
            answer: None,
            hangs,
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        for done in self.feed.poll(ui.ctx(), || ready(Done::Read)) {
            match done {
                Done::Read => self.reads += 1,
                Done::Sent(answer) => self.answer = Some(answer),
            }
        }
        ui.label(format!("{} reads", self.reads));
        ui.label(format!("answer: {}", self.answer.unwrap_or("none")));
        let full = self.feed.commands().is_full();
        let send = ui
            .add_enabled(!full, egui::Button::new(SEND))
            .on_hover_text("Send the command")
            .on_disabled_hover_text("not sent: a command waits for its answer already");
        if send.clicked() {
            let sent = if self.hangs {
                self.feed.send(pending())
            } else {
                self.feed.send(ready(Done::Sent("done")))
            };
            sent.expect("the button is disabled while full");
        }
    }
}

fn harness(hangs: bool) -> Harness<'static, Panel> {
    Harness::builder()
        .with_size(egui::vec2(240.0, 120.0))
        .build_ui_state(|ui, panel: &mut Panel| panel.ui(ui), Panel::new(hangs))
}

/// A frame at `seconds` of egui time.
fn frame_at(h: &mut Harness<'_, Panel>, seconds: f64) {
    h.input_mut().time = Some(seconds);
    h.step();
}

#[test]
fn a_feed_reads_on_its_timer_and_again_after_a_command() {
    let mut h = harness(false);
    frame_at(&mut h, 0.0);
    frame_at(&mut h, 0.5);
    assert_eq!(
        h.state().reads,
        1,
        "the first frame read, the next one is a second on"
    );
    h.get_by_label(SEND).click();
    h.run_steps(4);
    assert_eq!(h.state().answer, Some("done"));
    assert_eq!(h.state().reads, 2, "the answer made a read due at once");
    h.get_by_label("2 reads");
    frame_at(&mut h, 3.0);
    assert_eq!(h.state().reads, 3, "a second after the last read");
}

#[test]
fn a_full_feed_disables_its_send_button() {
    let mut h = harness(true);
    frame_at(&mut h, 0.0);
    assert!(!h.get_by_label(SEND).accesskit_node().is_disabled());
    h.get_by_label(SEND).click();
    h.run_steps(4);
    assert!(
        h.get_by_label(SEND).accesskit_node().is_disabled(),
        "one command waits, the most"
    );
    assert_eq!(h.state().answer, None);
}
