use super::*;
use im_promise::{Failure, Promise, Runtime, Settings, Spec, Transient};
use std::fmt;
use std::future::pending;
use std::sync::Mutex;
use std::task::Poll;
use std::time::Duration;

/// A call that waits until the test opens it, then gives the value it was opened with.
#[derive(Clone, Default)]
struct Gate(Arc<Mutex<(Option<u32>, Option<Waker>)>>);

impl Gate {
    fn wait(&self) -> impl Future<Output = u32> + Send + use<> {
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
fn the_waker_asks_for_a_frame_of_the_viewport_drawn() {
    let ctx = egui::Context::default();
    let _owner = crate::RepaintOwner::new(&ctx);
    let seen = wakes(&ctx);
    let child = egui::ViewportId::from_hash_of("child");
    let mut held = None;
    // Enough frames that egui has no repaint of its own pending.
    for _ in 0..3 {
        let mut input = egui::RawInput {
            viewport_id: child,
            ..Default::default()
        };
        input.viewports.insert(child, Default::default());
        frame(&ctx, input, |ctx| held = Some(waker(ctx)));
    }
    seen.lock().expect("log").clear();
    held.expect("the frame ran").wake();
    assert_eq!(*seen.lock().expect("log"), [child]);
}

#[test]
fn the_waker_never_keeps_the_context() {
    let ctx = egui::Context::default();
    let kept = std::sync::Arc::new(());
    let context = std::sync::Arc::downgrade(&kept);
    ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, kept));
    let owner = crate::RepaintOwner::new(&ctx);
    let held = waker(&ctx);
    drop((ctx, owner));
    assert!(context.upgrade().is_none());
    held.wake();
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

/// An error a test call fails with; `transient` says whether another try may get past it.
#[derive(Debug, Clone, Copy)]
struct Oops {
    transient: bool,
}

impl fmt::Display for Oops {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.transient { "busy" } else { "refused" })
    }
}

impl Transient for Oops {
    fn is_transient(&self) -> bool {
        self.transient
    }
}

/// A runtime the test runs by hand, waking `ctx`.
fn runtime(ctx: &egui::Context) -> (Runtime, im_promise::Manual) {
    Runtime::manual(im_promise::Wake::egui(ctx), Settings::default())
}

/// A read that answers `value` at once.
fn read(runtime: &Runtime, value: &'static str) -> Promise<&'static str, Oops> {
    Promise::call(
        runtime,
        Spec::read("read"),
        move || async move { Ok(value) },
    )
}

/// A command that answers `value` at once.
fn command(runtime: &Runtime, value: &'static str) -> Promise<&'static str, Oops> {
    Promise::call(runtime, Spec::command("command"), move || async move {
        Ok(value)
    })
}

/// What a frame of `feed` at `seconds` gives, a failure as "failed: REASON".
fn feed_frame(
    feed: &mut Feed<&'static str, Oops>,
    ctx: &egui::Context,
    seconds: f64,
    make: impl FnOnce() -> Promise<&'static str, Oops>,
) -> Vec<String> {
    let mut done = Vec::new();
    let mut make = Some(make);
    frame(ctx, at(seconds), |ctx| {
        let make = make.take().expect("one poll per frame");
        done.extend(feed.poll(ctx, make).into_iter().map(|answer| match answer {
            Ok(value) => value.to_owned(),
            Err(failure) => format!("failed: {failure}"),
        }));
    });
    done
}

#[test]
fn a_finished_command_reads_again_before_the_period_is_over() {
    let ctx = egui::Context::default();
    let (rt, manual) = runtime(&ctx);
    let mut feed = Feed::new(Duration::from_secs(1));
    assert!(
        feed_frame(&mut feed, &ctx, 0.0, || read(&rt, "read")).is_empty(),
        "the read runs off the frame"
    );
    manual.settle();
    assert_eq!(
        feed_frame(&mut feed, &ctx, 0.05, || read(&rt, "read")),
        ["read"]
    );
    assert!(
        feed_frame(&mut feed, &ctx, 0.1, || read(&rt, "read")).is_empty(),
        "not due yet"
    );
    feed.send(|| command(&rt, "answer")).expect("nothing waits");
    manual.settle();
    assert_eq!(
        feed_frame(&mut feed, &ctx, 0.2, || read(&rt, "read")),
        ["answer"]
    );
    assert!(
        feed_frame(&mut feed, &ctx, 0.3, || read(&rt, "read")).is_empty(),
        "the read after it started"
    );
    manual.settle();
    assert_eq!(
        feed_frame(&mut feed, &ctx, 0.35, || read(&rt, "read")),
        ["read"]
    );
    assert!(
        feed_frame(&mut feed, &ctx, 0.4, || read(&rt, "read")).is_empty(),
        "a period from that read"
    );
    feed_frame(&mut feed, &ctx, 1.3, || read(&rt, "read"));
    manual.settle();
    assert_eq!(
        feed_frame(&mut feed, &ctx, 1.35, || read(&rt, "read")),
        ["read"]
    );
}

#[test]
fn the_answer_asks_for_a_frame() {
    let ctx = egui::Context::default();
    let seen = wakes(&ctx);
    let (rt, manual) = runtime(&ctx);
    let mut feed = Feed::new(Duration::from_secs(10));
    // Enough frames that egui has no repaint of its own pending.
    for seconds in [0.0, 0.1, 0.2] {
        feed_frame(&mut feed, &ctx, seconds, || read(&rt, "read"));
    }
    seen.lock().expect("log").clear();
    manual.settle();
    assert_eq!(*seen.lock().expect("log"), [egui::ViewportId::ROOT]);
}

#[test]
fn a_full_feed_refuses_a_command_without_making_it() {
    let ctx = egui::Context::default();
    let (rt, manual) = runtime(&ctx);
    let mut feed = Feed::new(Duration::from_secs(1)).with_commands_max(3);
    for _ in 0..3 {
        feed.send(|| Promise::call(&rt, Spec::command("hangs"), pending))
            .expect("room for it");
    }
    assert!(feed.is_full());
    let mut made = false;
    let refused = feed.send(|| {
        made = true;
        command(&rt, "answer")
    });
    assert_eq!(refused, Err(Full { max: 3 }));
    assert!(!made, "nothing was sent");
    assert_eq!(feed.commands_waiting(), 3);
    feed_frame(&mut feed, &ctx, 0.0, || read(&rt, "read"));
    manual.settle();
    assert_eq!(
        feed_frame(&mut feed, &ctx, 0.1, || read(&rt, "read")),
        ["read"],
        "commands that wait never keep a read from starting"
    );
}

#[test]
fn a_read_that_waits_holds_the_next_one_back() {
    let ctx = egui::Context::default();
    let (rt, manual) = runtime(&ctx);
    let gate = Gate::default();
    let mut feed = Feed::new(Duration::from_secs(1));
    let mut reads = 0;
    let mut gated = |seconds: f64, feed: &mut Feed<&'static str, Oops>| {
        feed_frame(feed, &ctx, seconds, || {
            reads += 1;
            let gate = gate.clone();
            Promise::call(&rt, Spec::read("gated"), move || {
                let wait = gate.wait();
                async move { Ok(if wait.await == 9 { "nine" } else { "other" }) }
            })
        })
    };
    assert!(gated(0.0, &mut feed).is_empty(), "the read waits");
    manual.settle();
    assert!(gated(5.0, &mut feed).is_empty(), "overdue, but one runs");
    gate.open(9);
    manual.settle();
    assert_eq!(gated(5.1, &mut feed), ["nine"]);
    drop(gated);
    assert_eq!(reads, 1, "one read started");
}

#[test]
fn a_failed_read_stays_on_the_feed_until_retry_reads_again() {
    let ctx = egui::Context::default();
    let (rt, manual) = runtime(&ctx);
    let mut feed = Feed::new(Duration::from_secs(10));
    let fails = Arc::new(Mutex::new(true));
    let flaky = {
        let fails = Arc::clone(&fails);
        let rt = rt.clone();
        move || {
            let fails = Arc::clone(&fails);
            Promise::call(&rt, Spec::read("flaky"), move || {
                let failing = *fails.lock().expect("no test panicked with it");
                async move {
                    if failing {
                        Err(Oops { transient: false })
                    } else {
                        Ok("read")
                    }
                }
            })
        }
    };
    feed_frame(&mut feed, &ctx, 0.0, flaky.clone());
    manual.settle();
    assert!(
        feed_frame(&mut feed, &ctx, 0.1, flaky.clone()).is_empty(),
        "a failed read is not an answer"
    );
    assert!(matches!(
        feed.read_failure(),
        Some(Failure::Failed { attempts: 1, .. })
    ));
    *fails.lock().expect("no test panicked with it") = false;
    assert!(feed.reading_mut().expect("the failed read").retry());
    assert!(feed.read_failure().is_none(), "Retry runs it again");
    manual.settle();
    assert_eq!(
        feed_frame(&mut feed, &ctx, 0.2, flaky),
        ["read"],
        "long before the period is over"
    );
}

#[test]
fn finished_commands_come_in_the_order_they_were_sent() {
    let ctx = egui::Context::default();
    let (rt, manual) = runtime(&ctx);
    let mut feed = Feed::new(Duration::from_secs(10));
    feed_frame(&mut feed, &ctx, 0.0, || read(&rt, "read"));
    manual.settle();
    feed_frame(&mut feed, &ctx, 0.1, || read(&rt, "read"));
    feed.send(|| command(&rt, "first")).expect("room");
    feed.send(|| {
        Promise::call(&rt, Spec::command("refused"), || async {
            Err(Oops { transient: false })
        })
    })
    .expect("room");
    feed.send(|| command(&rt, "third")).expect("room");
    manual.settle();
    assert_eq!(
        feed_frame(&mut feed, &ctx, 0.2, || read(&rt, "read")),
        ["first", "failed: refused", "third"]
    );
}
