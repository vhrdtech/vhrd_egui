use super::*;
use std::future::{pending, ready};
use std::sync::Mutex;
use std::time::Duration;

/// A call that waits until the test opens it, then gives the value it was opened with.
#[derive(Clone, Default)]
struct Gate(Arc<Mutex<(Option<u32>, Option<Waker>)>>);

impl Gate {
    fn wait(&self) -> impl Future<Output = u32> + Send + 'static {
        let gate = self.clone();
        std::future::poll_fn(move |cx| {
            let mut slot = gate.0.lock().expect("no test panicked with it");
            match slot.0.take() {
                Some(value) => Poll::Ready(value),
                None => {
                    slot.1 = Some(cx.waker().clone());
                    Poll::Pending
                }
            }
        })
    }

    /// Gives `value` and wakes whoever polled last, as a reply arriving from elsewhere would.
    fn open(&self, value: u32) {
        let waker = {
            let mut slot = self.0.lock().expect("no test panicked with it");
            slot.0 = Some(value);
            slot.1.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

/// The viewports `ctx` was asked to repaint, in order.
fn wakes(ctx: &egui::Context) -> Arc<Mutex<Vec<egui::ViewportId>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    ctx.set_request_repaint_callback(move |info| {
        log.lock().expect("log").push(info.viewport_id);
    });
    seen
}

/// Runs a frame of `ctx` with `input`, calling `body` inside it; returns when the main window asked for its next frame.
fn frame(ctx: &egui::Context, input: egui::RawInput, body: impl FnMut(&egui::Context)) -> Duration {
    let mut body = body;
    let mut out = ctx.run_ui(input, |ui| body(ui.ctx()));
    out.textures_delta.clear(); // nothing paints them
    out.viewport_output
        .get(&egui::ViewportId::ROOT)
        .map_or(Duration::MAX, |v| v.repaint_delay)
}

/// A frame at `at` seconds.
fn at(at: f64) -> egui::RawInput {
    egui::RawInput {
        time: Some(at),
        ..egui::RawInput::default()
    }
}

#[test]
fn one_call_more_than_the_bound_is_refused() {
    let mut calls = Calls::<u32>::new();
    for _ in 0..CALLS_MAX {
        calls.start(pending()).expect("room for it");
    }
    assert!(calls.is_full());
    assert_eq!(calls.start(ready(1)), Err(Full { max: CALLS_MAX }));
    assert_eq!(calls.len(), CALLS_MAX, "the refused call was not kept");

    let mut two = Calls::<u32>::with_max(2);
    two.start(ready(1)).expect("room for it");
    two.start(ready(2)).expect("room for it");
    assert_eq!(two.start(ready(3)), Err(Full { max: 2 }));
    assert_eq!(two.poll(&egui::Context::default()), [1, 2]);
    assert!(two.start(ready(3)).is_ok(), "finished calls make room");
}

#[test]
fn a_poll_gives_the_finished_calls_in_order_and_keeps_the_rest() {
    let ctx = egui::Context::default();
    let gate = Gate::default();
    let mut calls = Calls::new();
    calls.start(ready(1)).expect("room");
    calls.start(gate.wait()).expect("room");
    calls.start(ready(3)).expect("room");
    assert_eq!(calls.poll(&ctx), [1, 3]);
    assert_eq!(calls.len(), 1, "the gated call waits");
    assert!(calls.poll(&ctx).is_empty(), "still closed");
    gate.open(2);
    assert_eq!(calls.poll(&ctx), [2]);
    assert!(calls.is_empty());
}

#[test]
fn a_waiting_call_that_can_go_on_asks_for_a_frame() {
    let ctx = egui::Context::default();
    let seen = wakes(&ctx);
    let gate = Gate::default();
    let mut calls = Calls::new();
    calls.start(gate.wait()).expect("room");
    // Enough frames that egui has no repaint of its own pending.
    for _ in 0..3 {
        frame(&ctx, egui::RawInput::default(), |ctx| {
            assert!(calls.poll(ctx).is_empty(), "closed");
        });
    }
    seen.lock().expect("log").clear();
    gate.open(7);
    assert_eq!(*seen.lock().expect("log"), [egui::ViewportId::ROOT]);
    let mut done = Vec::new();
    frame(&ctx, egui::RawInput::default(), |ctx| {
        done = calls.poll(ctx);
    });
    assert_eq!(done, [7]);
}

#[test]
fn the_wake_goes_to_the_viewport_that_polled() {
    let ctx = egui::Context::default();
    let seen = wakes(&ctx);
    let gate = Gate::default();
    let mut calls = Calls::new();
    calls.start(gate.wait()).expect("room");
    let child = egui::ViewportId::from_hash_of("child");
    for _ in 0..3 {
        let mut input = egui::RawInput {
            viewport_id: child,
            ..Default::default()
        };
        input.viewports.insert(child, Default::default());
        frame(&ctx, input, |ctx| {
            calls.poll(ctx);
        });
    }
    seen.lock().expect("log").clear();
    gate.open(1);
    assert_eq!(*seen.lock().expect("log"), [child]);
}

#[test]
fn the_window_clock_is_egui_time_and_never_panics() {
    let ctx = egui::Context::default();
    frame(&ctx, at(2.5), |ctx| {
        assert_eq!(window_time(ctx), Duration::from_millis(2_500));
    });
    for (time, expected) in [
        (-1.0, Duration::ZERO),
        (f64::NAN, Duration::ZERO),
        (f64::INFINITY, Duration::MAX),
    ] {
        frame(&ctx, at(time), |ctx| assert_eq!(window_time(ctx), expected));
    }
}

/// Whether a frame at `seconds` starts a read of `refresh`.
fn starts(ctx: &egui::Context, refresh: &mut Refresh, seconds: f64) -> bool {
    let mut start = false;
    frame(ctx, at(seconds), |ctx| start = refresh.start(ctx));
    start
}

#[test]
fn a_refresh_reads_one_at_a_time_on_egui_time() {
    let ctx = egui::Context::default();
    let mut refresh = Refresh::new(Duration::from_secs(1));
    assert!(starts(&ctx, &mut refresh, 0.0), "the first frame reads");
    assert!(refresh.is_reading());
    assert!(
        !starts(&ctx, &mut refresh, 2.0),
        "the first read still runs"
    );
    refresh.done(&ctx);
    assert!(starts(&ctx, &mut refresh, 2.1), "overdue");
    refresh.done(&ctx);
    assert!(!starts(&ctx, &mut refresh, 2.5), "not due yet");
    assert!(!starts(&ctx, &mut refresh, 3.09), "not due yet");
    assert!(
        starts(&ctx, &mut refresh, 3.1),
        "a period after the last start"
    );
    refresh.done(&ctx);
    refresh.answered(&ctx);
    assert!(
        starts(&ctx, &mut refresh, 3.2),
        "a command changed something"
    );
    refresh.done(&ctx);
    frame(&ctx, at(3.3), |ctx| {
        refresh.read_within(ctx, Duration::from_millis(200));
    });
    assert!(!starts(&ctx, &mut refresh, 3.4), "not due yet");
    assert!(starts(&ctx, &mut refresh, 3.5), "sooner than its period");
    refresh.done(&ctx);
    frame(&ctx, at(3.6), |ctx| {
        refresh.read_within(ctx, Duration::from_secs(5));
    });
    assert!(
        starts(&ctx, &mut refresh, 4.5),
        "a later time never puts a read off"
    );
}

#[test]
fn a_refresh_asks_for_the_frame_of_its_next_read() {
    let ctx = egui::Context::default();
    let mut refresh = Refresh::new(Duration::from_secs(1));
    starts(&ctx, &mut refresh, 0.0);
    refresh.done(&ctx);
    // Enough frames that egui has no repaint of its own pending.
    for seconds in [0.2, 0.3, 0.4] {
        starts(&ctx, &mut refresh, seconds);
    }
    let delay = frame(&ctx, at(0.6), |ctx| {
        refresh.start(ctx);
    });
    // egui asks for the frame one predicted frame time early, so it lands on time.
    let early = Duration::from_secs_f32(egui::RawInput::default().predicted_dt);
    let expected = Duration::from_millis(400).saturating_sub(early);
    assert!(
        delay.abs_diff(expected) < Duration::from_millis(1),
        "the next read is due 0.4 s on, asked {delay:?}"
    );
}

/// What a frame of `feed` at `seconds` gives.
fn feed_frame(
    feed: &mut Feed<&'static str>,
    ctx: &egui::Context,
    seconds: f64,
) -> Vec<&'static str> {
    let mut done = Vec::new();
    frame(ctx, at(seconds), |ctx| {
        done.extend(feed.poll(ctx, || ready("read")))
    });
    done
}

#[test]
fn a_finished_command_reads_again_before_the_period_is_over() {
    let ctx = egui::Context::default();
    let mut feed = Feed::new(Duration::from_secs(1));
    assert_eq!(feed_frame(&mut feed, &ctx, 0.0), ["read"]);
    assert!(feed_frame(&mut feed, &ctx, 0.1).is_empty(), "not due yet");
    feed.send(ready("answer")).expect("nothing waits");
    assert_eq!(feed_frame(&mut feed, &ctx, 0.2), ["answer"]);
    assert_eq!(feed_frame(&mut feed, &ctx, 0.3), ["read"]);
    assert!(
        feed_frame(&mut feed, &ctx, 0.4).is_empty(),
        "a period from that read"
    );
    assert_eq!(feed_frame(&mut feed, &ctx, 1.3), ["read"]);
}

#[test]
fn commands_that_wait_never_keep_a_read_from_starting() {
    let ctx = egui::Context::default();
    let mut feed = Feed::new(Duration::from_secs(1)).with_commands_max(3);
    for _ in 0..3 {
        feed.send(pending()).expect("room for it");
    }
    assert!(feed.commands().is_full());
    assert_eq!(feed.send(ready("answer")), Err(Full { max: 3 }));
    assert_eq!(feed_frame(&mut feed, &ctx, 0.0), ["read"]);
}

#[test]
fn a_read_that_waits_holds_the_next_one_back() {
    let ctx = egui::Context::default();
    let gate = Gate::default();
    let mut feed: Feed<u32> = Feed::new(Duration::from_secs(1));
    let mut reads = 0;
    let mut poll = |feed: &mut Feed<u32>, seconds: f64| {
        let mut done = Vec::new();
        frame(&ctx, at(seconds), |ctx| {
            done = feed.poll(ctx, || {
                reads += 1;
                gate.wait()
            });
        });
        done
    };
    assert!(poll(&mut feed, 0.0).is_empty(), "the read waits");
    assert!(poll(&mut feed, 5.0).is_empty(), "overdue, but one runs");
    gate.open(9);
    assert_eq!(poll(&mut feed, 5.1), [9]);
    drop(poll);
    assert_eq!(reads, 1, "one read started");
}
