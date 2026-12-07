use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::*;

const MS: u64 = 1_000_000;
const MIB: u64 = 1 << 20;

/// A host's frames on a hand-moved clock.
struct Frames {
    machine: Machine,
    rules: Rules,
    now_ns: u64,
}

impl Frames {
    fn new() -> Self {
        Self {
            machine: Machine::new(),
            rules: Rules::default(),
            now_ns: 1_000 * MS,
        }
    }

    fn after(&mut self, ms: u64, input: Input) -> Step {
        self.now_ns += ms * MS;
        let input = Input {
            now_ns: self.now_ns,
            ..input
        };
        self.machine.frame(&input, &self.rules)
    }

    fn plain(&mut self, ms: u64) -> Step {
        self.after(ms, Input::default())
    }

    fn warming(&self) -> bool {
        matches!(self.machine.stage(), Stage::Warming { .. })
    }
}

fn running() -> Input {
    Input {
        prefetch: Some(PrefetchState::Running),
        ..Input::default()
    }
}

#[test]
fn a_shown_edge_starts_a_warming_that_the_prefetch_ends() {
    let mut f = Frames::new();
    assert_eq!(f.plain(16), Step::default());
    let hidden = Input {
        surely_hidden: true,
        ..Input::default()
    };
    assert_eq!(f.after(16, hidden), Step::default());
    assert_eq!(f.machine.stage(), Stage::Full, "hidden frames stay full");
    let step = f.plain(60_000);
    assert_eq!(step.started, Some(Cause::Shown));
    assert!(f.warming());
    assert_eq!(f.after(16, running()).ended, None);
    let done = Input {
        prefetch: Some(PrefetchState::Finished),
        ..Input::default()
    };
    assert_eq!(f.after(16, done).ended, Some(End::Prefetched));
    assert_eq!(f.machine.stage(), Stage::Full);
    assert_eq!(f.machine.returns(), 1);
    assert_eq!(f.machine.last_end(), Some(End::Prefetched));
}

#[test]
fn a_warming_ends_after_the_longest_time() {
    let mut f = Frames::new();
    f.after(
        16,
        Input {
            surely_hidden: true,
            ..Input::default()
        },
    );
    f.plain(16);
    assert!(f.warming());
    let warm_ms = u64::try_from(f.rules.warm_max.as_millis()).expect("seconds");
    assert_eq!(f.after(warm_ms - 17, running()).ended, None);
    assert_eq!(f.after(17, running()).ended, Some(End::TimedOut));
}

#[test]
fn without_a_prefetch_a_warming_ends_once_every_part_was_drawn() {
    let mut f = Frames::new();
    f.after(
        16,
        Input {
            surely_hidden: true,
            ..Input::default()
        },
    );
    f.plain(16);
    f.machine.drawn(2);
    assert_eq!(f.plain(16).ended, None, "two parts waited");
    f.machine.drawn(0);
    assert_eq!(
        f.after(16, running()).ended,
        None,
        "the prefetch still reads"
    );
    assert_eq!(f.plain(16).ended, Some(End::AllDrawn));
}

#[test]
fn a_gap_with_swap_starts_a_warming_and_one_without_does_not() {
    let mut f = Frames::new();
    f.plain(16);
    assert!(f.machine.wants_swap(f.now_ns, &f.rules), "the first read");
    let little = Input {
        swap_bytes: Some(MIB),
        ..Input::default()
    };
    assert_eq!(f.after(5_000, little).started, None);
    let later = f.now_ns + 5_000 * MS;
    assert!(f.machine.wants_swap(later, &f.rules), "after a gap");
    let swapped = Input {
        swap_bytes: Some(40 * MIB),
        ..Input::default()
    };
    assert_eq!(
        f.after(5_000, swapped).started,
        Some(Cause::Gap {
            gap: Duration::from_secs(5),
            swap_bytes: 40 * MIB
        })
    );
}

#[test]
fn swap_is_read_once_a_second_while_frames_run() {
    let mut f = Frames::new();
    f.after(
        16,
        Input {
            swap_bytes: Some(0),
            ..Input::default()
        },
    );
    assert!(!f.machine.wants_swap(f.now_ns + 999 * MS, &f.rules));
    assert!(f.machine.wants_swap(f.now_ns + 1_000 * MS, &f.rules));
}

#[test]
fn a_swap_drop_starts_a_warming() {
    let mut f = Frames::new();
    let read = |bytes| Input {
        swap_bytes: Some(bytes),
        ..Input::default()
    };
    f.after(16, read(100 * MIB));
    assert_eq!(f.after(1_000, read(90 * MIB)).started, None, "10 MiB");
    assert_eq!(
        f.after(1_000, read(70 * MIB)).started,
        Some(Cause::SwapDrop {
            from_bytes: 90 * MIB,
            to_bytes: 70 * MIB
        })
    );
}

#[test]
fn a_fault_spike_starts_a_warming_but_not_right_after_one() {
    let mut f = Frames::new();
    let faults = |majflt| Input {
        majflt: Some(majflt),
        ..Input::default()
    };
    assert_eq!(f.after(16, faults(63)).started, None);
    assert_eq!(
        f.after(16, faults(400)).started,
        Some(Cause::Faults { majflt: 400 })
    );
    f.machine.drawn(0);
    assert_eq!(f.plain(16).ended, Some(End::AllDrawn));
    assert_eq!(
        f.after(16, faults(400)).started,
        None,
        "the warming's own last frames fault"
    );
    assert_eq!(
        f.after(2_000, faults(400)).started,
        Some(Cause::Faults { majflt: 400 })
    );
}

#[test]
fn a_shown_edge_starts_a_warming_right_after_one() {
    let mut f = Frames::new();
    f.after(
        16,
        Input {
            majflt: Some(400),
            ..Input::default()
        },
    );
    f.machine.drawn(0);
    assert!(f.plain(16).ended.is_some());
    f.after(
        16,
        Input {
            surely_hidden: true,
            ..Input::default()
        },
    );
    assert_eq!(f.plain(16).started, Some(Cause::Shown));
}

#[test]
fn an_early_run_is_claimed_by_the_return() {
    let (p, fake) = Prefetcher::fake();
    let woken = Arc::new(AtomicU32::new(0));
    let w = Arc::clone(&woken);
    p.set_wake(move || {
        w.fetch_add(1, Ordering::Relaxed);
    });
    assert!(p.start_early());
    assert!(!p.start_early(), "one at a time");
    assert_eq!(p.state(), None, "no return claimed it yet");
    assert!(!p.begin_return(), "the return claims the early run");
    assert_eq!(p.state(), Some(PrefetchState::Running));
    fake.finish();
    assert_eq!(woken.load(Ordering::Relaxed), 1);
    assert_eq!(p.state(), Some(PrefetchState::Finished));
    p.end_return();
    assert_eq!(p.state(), None);
    assert!(p.begin_return(), "the next return starts its own");
    assert_eq!(fake.started(), 2);
    assert!(fake.running());
}

#[test]
fn an_early_run_that_finished_unclaimed_comes_to_nothing() {
    let (p, fake) = Prefetcher::fake();
    assert!(p.start_early());
    fake.finish();
    p.settle();
    assert!(p.begin_return());
    assert_eq!(fake.started(), 2);
    assert_eq!(
        p.describe().as_deref(),
        Some("fake run 2, running (this return)")
    );
}

#[test]
fn a_past_run_still_reading_serves_the_next_return() {
    let (p, fake) = Prefetcher::fake();
    assert!(p.begin_return());
    p.end_return();
    assert!(!p.start_early(), "the past run still reads");
    assert!(!p.begin_return());
    assert_eq!(fake.started(), 1);
    assert_eq!(p.state(), Some(PrefetchState::Running));
}

#[test]
fn the_self_probe_reads_this_thread_and_process() {
    let mut probe = SelfProbe::new();
    assert!(probe.majflt().is_some(), "procfs has the thread's stat");
    assert!(
        probe.swap_bytes().is_some(),
        "procfs has the process's status"
    );
}

#[test]
fn a_fake_fault_counts_once() {
    let mut probe = FakeProbe::new();
    probe.fault(300);
    probe.set_swap(40 * MIB);
    assert_eq!(probe.majflt(), Some(300));
    assert_eq!(probe.majflt(), Some(0));
    assert_eq!(probe.swap_bytes(), Some(40 * MIB));
    assert_eq!(probe.swap_reads(), 1);
}
