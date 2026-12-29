//! CHR-29: the shell while the app is surely hidden (chrome only, a Hidden trim after `trim_after`) and on a
//! memory pressure edge (a Pressure trim), with a sure Hidden from the window system and a fake PSI source.
//! CHR-32: the return's stages (Warming, Full) from each cause, on a hand-moved clock with fake faults, swap and
//! prefetch; the parts held back under the frame budget; the Settings and Debug windows.

use std::time::{Duration, Instant};

use egui::{Theme, ViewportId, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_basics::perf::ManualClock;
use ve_basics::trim::TrimLevel;
use ve_os::psi::Watcher;
use ve_os::resume::{Cause, End, FakePrefetch, FakeProbe, Prefetcher, Rules, Stage};
use ve_shell::resume::{COMING_BACK, part};
use ve_shell::{ResumeGuard, ResumeSettings};

use crate::{App, click, harness_with};

fn minimize(h: &mut Harness<'_, App>, minimized: bool) {
    h.input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .minimized = Some(minimized);
}

fn last_trim(h: &Harness<'_, App>) -> Option<TrimLevel> {
    h.state().review().shell.last_trim().map(|r| r.level)
}

#[test]
fn surely_hidden_draws_the_chrome_alone_and_trims_once() {
    let resume = ResumeSettings {
        trim_after: Some(Duration::ZERO),
        ..crate::review::options().resume
    };
    let options = crate::review::options().resume(resume);
    let mut h = harness_with(options, None, vec2(1600.0, 900.0), Theme::Dark);
    h.get_by_label("Import…");
    h.get_by_label("Frames");
    assert_eq!(last_trim(&h), None, "shown: no trim");

    minimize(&mut h, true);
    h.run();
    assert!(
        h.state()
            .review()
            .shell
            .presence()
            .is_some_and(|p| p.surely_hidden()),
        "minimized is a sure Hidden"
    );
    assert!(h.query_by_label("Import…").is_none(), "no app slots");
    assert!(h.query_by_label("Frames").is_none(), "no centre");
    h.get_by_label("Windows");
    assert_eq!(last_trim(&h), Some(TrimLevel::Hidden));
    let trimmed = h.state().review().shell.last_trim().map(|r| r.rss_before);
    h.run();
    assert_eq!(
        h.state().review().shell.last_trim().map(|r| r.rss_before),
        trimmed,
        "one trim per stretch of Hidden"
    );

    minimize(&mut h, false);
    h.run();
    h.get_by_label("Import…");
    h.get_by_label("Frames");
}

#[test]
fn the_debug_window_shows_presence_and_pressure() {
    let mut h = harness_with(
        crate::review::options(),
        None,
        vec2(1600.0, 900.0),
        Theme::Dark,
    );
    click(&mut h, "Windows");
    click(&mut h, "Debug");
    h.get_by_label("Presence and pressure").click();
    h.run();
    h.get_by_label_contains("Presence: shown");
    h.get_by_label("window system");
    h.get_by_label("Hyprland");
    h.get_by_label("off in the settings");
    h.get_by_label("Memory pressure: off in the settings");

    minimize(&mut h, true);
    h.run();
    h.get_by_label_contains("Presence: hidden (sure, by the window system)");
    h.get_by_label("minimized");
}

#[test]
fn a_pressure_edge_trims_once_within_the_gap() {
    let (pressure, mut psi) = Watcher::fake(Duration::from_secs(3600));
    let resume = ResumeSettings {
        pressure_trim_gap: Duration::from_secs(3600),
        ..crate::review::options().resume
    };
    let options = crate::review::options()
        .resume(resume)
        .pressure_watcher(pressure);
    let mut h = harness_with(options, None, vec2(1600.0, 900.0), Theme::Dark);
    assert_eq!(last_trim(&h), None);

    psi.fire();
    let deadline = Instant::now() + Duration::from_secs(10);
    while last_trim(&h).is_none() {
        assert!(
            Instant::now() < deadline,
            "the edge never reached the shell"
        );
        std::thread::yield_now();
        h.step();
    }
    assert_eq!(last_trim(&h), Some(TrimLevel::Pressure));
    let first = h.state().review().shell.last_trim().map(|r| r.rss_before);

    click(&mut h, "Windows");
    click(&mut h, "Debug");
    h.get_by_label("Presence and pressure").click();
    h.run();
    h.get_by_label_contains("Memory pressure: 1 edges");
    h.get_by_label("watched, 1 edges");

    psi.fire();
    // The label reads the watcher's edges as it is drawn, the shell acts on them in the frame's logic before:
    // wait until the shell has acted on the second.
    let deadline = Instant::now() + Duration::from_secs(10);
    while h.query_by_label_contains("1 within the trim gap").is_none() {
        assert!(
            Instant::now() < deadline,
            "the second edge never reached the shell"
        );
        std::thread::yield_now();
        h.step();
    }
    h.get_by_label_contains("Memory pressure: 2 edges");
    assert_eq!(
        h.state().review().shell.last_trim().map(|r| r.rss_before),
        first,
        "no second trim within the gap"
    );
}

/// The review app with its return's facts in the test's hands.
struct Returning {
    h: Harness<'static, App>,
    clock: ManualClock,
    probe: FakeProbe,
    prefetch: FakePrefetch,
}

fn returning() -> Returning {
    let (clock, probe) = (ManualClock::new(), FakeProbe::new());
    let (prefetcher, prefetch) = Prefetcher::fake();
    let options = crate::review::options_with(&clock, &probe, prefetcher);
    let h = harness_with(options, None, vec2(1600.0, 900.0), Theme::Dark);
    Returning {
        h,
        clock,
        probe,
        prefetch,
    }
}

fn stage(h: &Harness<'_, App>) -> Stage {
    h.state().review().shell.resume_guard().stage()
}

fn cause(h: &Harness<'_, App>) -> Option<Cause> {
    match stage(h) {
        Stage::Warming { cause, .. } => Some(cause),
        Stage::Full => None,
    }
}

fn last_end(h: &Harness<'_, App>) -> Option<End> {
    h.state().review().shell.resume_guard().last_end()
}

/// Minimized, then shown again: the frame that shows it again is the return's first.
fn hide_and_show(h: &mut Harness<'_, App>) {
    minimize(h, true);
    h.run();
    assert_eq!(stage(h), Stage::Full, "hidden frames start nothing");
    minimize(h, false);
    h.step();
}

#[test]
fn a_return_from_minimized_warms_until_its_prefetch_is_done() {
    let Returning {
        mut h, prefetch, ..
    } = returning();
    assert_eq!(stage(&h), Stage::Full);
    assert_eq!(prefetch.started(), 0, "no prefetch before a return");

    hide_and_show(&mut h);
    assert_eq!(cause(&h), Some(Cause::Shown));
    assert_eq!(prefetch.started(), 1, "the return starts the prefetch");
    h.run();
    h.get_by_label("Frames");
    h.get_by_label("Timeline");
    assert_eq!(
        cause(&h),
        Some(Cause::Shown),
        "every part drawn, the prefetch still reading: warming"
    );

    prefetch.finish();
    h.run();
    assert_eq!(stage(&h), Stage::Full);
    assert_eq!(last_end(&h), Some(End::Prefetched));
    assert_eq!(h.state().review().shell.resume_guard().returns(), 1);
}

#[test]
fn a_warming_ends_after_the_longest_time() {
    let Returning { mut h, clock, .. } = returning();
    hide_and_show(&mut h);
    assert_eq!(cause(&h), Some(Cause::Shown));
    clock.advance(Rules::default().warm_max);
    h.run();
    assert_eq!(stage(&h), Stage::Full);
    assert_eq!(last_end(&h), Some(End::TimedOut));
}

#[test]
fn a_long_gap_with_swap_starts_a_warming() {
    let Returning {
        mut h,
        clock,
        probe,
        prefetch,
    } = returning();
    probe.set_swap(64 << 20);
    clock.advance(Rules::default().gap * 2);
    h.step();
    assert!(
        matches!(cause(&h), Some(Cause::Gap { swap_bytes, .. }) if swap_bytes == 64 << 20),
        "{:?}",
        stage(&h)
    );
    assert_eq!(prefetch.started(), 1);
}

#[test]
fn a_swap_drop_and_a_fault_spike_each_start_a_warming() {
    let Returning {
        mut h,
        clock,
        probe,
        prefetch,
    } = returning();
    let read_every = Rules::default().swap_read_every;
    probe.set_swap(64 << 20);
    clock.advance(read_every);
    h.step();
    assert_eq!(stage(&h), Stage::Full, "swap alone is no return");
    probe.set_swap(2 << 20);
    clock.advance(read_every);
    h.step();
    assert!(
        matches!(cause(&h), Some(Cause::SwapDrop { .. })),
        "{:?}",
        stage(&h)
    );
    prefetch.finish();
    h.run();
    assert_eq!(last_end(&h), Some(End::Prefetched));

    // Another return only once a gap has passed since the last ended.
    clock.advance(Rules::default().gap);
    h.step();
    probe.fault(Rules::default().majflt_spike);
    h.step();
    assert!(
        matches!(cause(&h), Some(Cause::Faults { .. })),
        "{:?}",
        stage(&h)
    );
    assert_eq!(h.state().review().shell.resume_guard().returns(), 2);
}

/// A part that takes the whole budget: the next part not drawn since the return waits a frame and says so,
/// the frame chrome stays; every frame over the budget is counted, and the Debug window shows it.
#[test]
fn a_costly_part_holds_the_next_back_for_a_frame() {
    let Returning { mut h, clock, .. } = returning();
    let budget = ResumeSettings::default()
        .frame_budget
        .expect("on by default");
    h.state_mut().review_mut().frames_cost = Some((clock.clone(), budget + budget / 5));
    h.run();
    assert!(
        h.query_by_label(COMING_BACK).is_none(),
        "full: every part drawn"
    );
    hide_and_show(&mut h);
    h.get_by_label("Frames");
    h.get_by_label(COMING_BACK);
    assert!(h.query_by_label("Timeline").is_none(), "Timeline waits");
    h.get_by_label("Windows");
    let guard = h.state().review().shell.resume_guard();
    assert_eq!(guard.held_back(), 0, "counted at the next frame's start");

    h.step();
    h.get_by_label("Timeline");
    assert!(
        h.query_by_label(COMING_BACK).is_none(),
        "one new part a frame"
    );
    let guard = h.state().review().shell.resume_guard();
    assert_eq!(guard.held_back(), 1, "the first frame held one back");
    let over = guard.over_budget();
    assert!(over.warming >= 1, "{over:?}");
    assert_eq!(over.worst, budget + budget / 5);

    // Cheap again, so the clock stands and the warming goes on while the Debug window opens.
    h.state_mut().review_mut().frames_cost = None;
    click(&mut h, "Windows");
    click(&mut h, "Debug");
    h.get_by_label("Coming back").click();
    h.run();
    h.get_by_label_contains("Coming back: warming for");
    h.get_by_label_contains("since shown again");
    h.get_by_label_contains("Frames over the budget of 250 ms:");
    h.get_by_label_contains("the longest 300 ms");
}

#[test]
fn the_settings_window_shows_how_the_app_comes_back() {
    let Returning { mut h, .. } = returning();
    click(&mut h, "Settings…");
    h.get_by_label("Coming back").click();
    h.run();
    for row in [
        "Part by part",
        "Frame budget",
        "Longest warming",
        "Prefetch",
    ] {
        // the row's label and its Reset, named for it
        assert!(
            h.query_all_by_label_contains(row).next().is_some(),
            "settings: {row}"
        );
    }
}

/// An app without the shell, four parts that each take 100 ms.
struct Plain {
    guard: ResumeGuard,
    clock: ManualClock,
}

const PLAIN_PARTS: usize = 4;

impl Plain {
    fn frame(&mut self, ui: &mut egui::Ui) {
        self.guard.frame(ui.ctx());
        for i in 0..PLAIN_PARTS {
            part(ui, egui::Id::unique(("plain", i)), |ui| {
                self.clock.advance(Duration::from_millis(100));
                ui.label(format!("Part {i}"));
            });
        }
    }
}

fn drawn_parts(h: &Harness<'_, Plain>) -> Vec<usize> {
    (0..PLAIN_PARTS)
        .filter(|i| h.query_by_label(&format!("Part {i}")).is_some())
        .collect()
}

/// [`ResumeGuard`] in an app without the shell: under a 150 ms budget two new parts fit the first frame of a
/// return, one new part the next (the warm ones take the budget), the rest the one after.
#[test]
fn an_app_without_the_shell_warms_part_by_part() {
    let (clock, probe) = (ManualClock::new(), FakeProbe::new());
    let (prefetcher, prefetch) = Prefetcher::fake();
    let settings = ResumeSettings {
        hyprland: false,
        pressure: None,
        frame_budget: Some(Duration::from_millis(150)),
        ..ResumeSettings::default()
    };
    let guard = ResumeGuard::new(settings)
        .with_clock(std::sync::Arc::new(clock.clone()))
        .with_probe(Box::new(probe.clone()))
        .with_prefetcher(prefetcher);
    let plain = Plain {
        guard,
        clock: clock.clone(),
    };
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 300.0))
        .build_ui_state(|ui, p: &mut Plain| p.frame(ui), plain);
    h.run();
    assert_eq!(drawn_parts(&h), [0, 1, 2, 3], "full: every part");

    probe.set_swap(64 << 20);
    clock.advance(Rules::default().gap * 2);
    h.step();
    assert!(
        matches!(h.state().guard.stage(), Stage::Warming { .. }),
        "a gap with swap is a return"
    );
    assert_eq!(drawn_parts(&h), [0, 1]);
    assert_eq!(h.query_all_by_label(COMING_BACK).count(), 2);
    h.step();
    assert_eq!(drawn_parts(&h), [0, 1, 2]);
    h.step();
    assert_eq!(drawn_parts(&h), [0, 1, 2, 3]);
    assert_eq!(
        h.state().guard.held_back(),
        1,
        "the last frame held one back"
    );

    prefetch.finish();
    h.step();
    assert_eq!(h.state().guard.stage(), Stage::Full);
    assert_eq!(h.state().guard.last_end(), Some(End::Prefetched));
}

/// A trimmer that counts the Hidden trims it is asked for.
struct Counting(std::sync::atomic::AtomicUsize);

impl ve_basics::trim::Trimmer for Counting {
    fn name(&self) -> &str {
        "counting"
    }
    fn bytes(&self, _ctx: &egui::Context) -> usize {
        0
    }
    fn trim(&self, _ctx: &egui::Context, level: TrimLevel) -> usize {
        assert_eq!(level, TrimLevel::Hidden);
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        0
    }
}

#[test]
fn guard_trims_once_per_hidden_stretch_after_trim_after() {
    let counting = std::sync::Arc::new(Counting(0.into()));
    let trims = || counting.0.load(std::sync::atomic::Ordering::SeqCst);
    let settings = ResumeSettings {
        trim_after: Some(Duration::ZERO),
        hyprland: false,
        pressure: None,
        prefetch: None,
        ..ResumeSettings::default()
    };
    let mut h = Harness::builder()
        .with_size(vec2(200.0, 100.0))
        .build_ui_state(
            |ui, guard: &mut ResumeGuard| {
                guard.frame(ui.ctx());
            },
            ResumeGuard::new(settings),
        );
    ve_basics::trim::register(&h.ctx, &counting);
    h.run();
    assert_eq!(trims(), 0, "shown: no trim");

    let minimized = |h: &mut Harness<'_, ResumeGuard>, on: bool| {
        h.input_mut()
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .minimized = Some(on);
    };
    minimized(&mut h, true);
    h.run();
    assert!(h.state().hidden_trimmed());
    assert_eq!(trims(), 1, "surely hidden for trim_after: one Hidden trim");
    h.run();
    assert_eq!(trims(), 1, "once per stretch");

    minimized(&mut h, false);
    h.run();
    assert!(!h.state().hidden_trimmed());
    minimized(&mut h, true);
    h.run();
    assert_eq!(trims(), 2, "a new stretch trims again");
}

#[test]
fn guard_without_trim_after_never_trims() {
    let counting = std::sync::Arc::new(Counting(0.into()));
    let settings = ResumeSettings {
        trim_after: None,
        hyprland: false,
        pressure: None,
        prefetch: None,
        ..ResumeSettings::default()
    };
    let mut h = Harness::builder()
        .with_size(vec2(200.0, 100.0))
        .build_ui_state(
            |ui, guard: &mut ResumeGuard| {
                guard.frame(ui.ctx());
            },
            ResumeGuard::new(settings),
        );
    ve_basics::trim::register(&h.ctx, &counting);
    h.input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .minimized = Some(true);
    h.run();
    assert_eq!(counting.0.load(std::sync::atomic::Ordering::SeqCst), 0);
}
