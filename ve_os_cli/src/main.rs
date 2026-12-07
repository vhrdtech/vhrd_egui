//! `ve_os`: facts about a running process from procfs; `ve_os watch` follows a process's main-thread faults,
//! CPU and swap across a switch-back (OS-2); `ve_os prefetch-trial` measures how fast a prefetch brings a
//! buffer back from swap (OS-7).

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anstyle::{AnsiColor, Style};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::engine::{ArgValueCandidates, CompletionCandidate};
use ve_os::prefetch::trial::{self, TrialSettings};
use ve_os::prefetch::{PrefetchSettings, THREADS_MAX};
use ve_os::watch::{COMM_LEN_MAX, find_by_name, processes};
use ve_os::{Sample, Totals, Watched};

/// `--version`: `0.50.0 (a1b2c3d-dirty, commit 6 Dec 2026 18:20 UTC)`, stamped by `build.rs`.
const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("GIT_SHA"),
    ", commit ",
    env!("BUILD_TIME"),
    ")"
);

const HEADER: Style = Style::new().bold();
const FAULT: Style = AnsiColor::Yellow.on_default().bold();
const SWAP: Style = AnsiColor::Cyan.on_default();
const DIM: Style = Style::new().dimmed();
const ERROR: Style = AnsiColor::Red.on_default().bold();

#[derive(Parser)]
#[command(
    name = "ve_os",
    version = VERSION,
    about = "Facts about a running process from procfs: page faults, CPU and swap",
    after_help = "Examples:\n  ve_os watch ve_demo                  by exact command name\n  \
                  ve_os watch 4242 --interval-ms 50    by process id, every 50 ms\n  \
                  ve_os watch ve_demo --for 30 --all   30 s, a row per sample even when idle\n  \
                  systemd-run --user --scope ve_os prefetch-trial   prefetch speed on 0, 1, 2, 4 threads\n\n\
                  Completion: source <(COMPLETE=bash ve_os)"
)]
struct Args {
    /// When to colour the output
    #[arg(long, value_enum, default_value_t = Color::Auto, global = true)]
    color: Color,
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum Color {
    /// When the output is a terminal and NO_COLOR is not set
    Auto,
    Always,
    Never,
}

#[derive(Subcommand)]
enum Command {
    /// Follow a process's main thread (an eframe app's UI thread): faults, CPU, resident and swapped memory
    #[command(
        after_help = "A row is printed for each sample in which the main thread faulted or ran, or the \
                            swap changed; the totals when the process ends or --for runs out.\n\n\
                            Examples:\n  ve_os watch ve_demo\n  ve_os watch 4242 --interval-ms 50 --for 20"
    )]
    Watch(Watch),
    /// Push a buffer of its own to swap and bring it back with 0 (the touch alone), 1, 2, 4... prefetch threads
    #[command(
        after_help = "Needs a cgroup of its own, as the reclaim swaps out every process in it, and free swap \
                      for twice the buffer. Each round reclaims, prefetches with the given threads, then touches \
                      every page and counts the major faults the touch still takes.\n\n\
                      Examples:\n  systemd-run --user --scope ve_os prefetch-trial\n  \
                      systemd-run --user --scope ve_os prefetch-trial --mib 512 --threads 1,4,8 --rounds 5"
    )]
    PrefetchTrial(PrefetchTrial),
}

#[derive(clap::Args)]
struct PrefetchTrial {
    /// The buffer's size in MiB
    #[arg(long, default_value_t = 256, value_parser = clap::value_parser!(u64).range(1..=16_384))]
    mib: u64,
    /// Thread counts to try, comma-separated; 0 is no prefetch: the touch alone faults the buffer in
    #[arg(long, value_delimiter = ',', default_values_t = [0, 1, 2, 4],
          value_parser = clap::value_parser!(u32).range(0..=i64::from(THREADS_MAX)))]
    threads: Vec<u32>,
    /// Rounds of each thread count; the rows show each, the summary the median
    #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u32).range(1..=100))]
    rounds: u32,
}

#[derive(clap::Args)]
struct Watch {
    /// Process id, or the exact command name (as in /proc/PID/comm, at most 15 bytes)
    #[arg(add = ArgValueCandidates::new(process_candidates))]
    target: String,
    /// Time between samples
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u64).range(1..=60_000))]
    interval_ms: u64,
    /// Stop after this many seconds (default: when the process ends)
    #[arg(long = "for", value_name = "SECS", value_parser = parse_secs)]
    for_s: Option<Duration>,
    /// A row for every sample, idle ones too
    #[arg(long)]
    all: bool,
}

fn parse_secs(s: &str) -> Result<Duration, String> {
    let secs: f64 = s
        .parse()
        .map_err(|e| format!("{s:?} is not a number of seconds: {e}"))?;
    Duration::try_from_secs_f64(secs).map_err(|e| format!("{s:?} is not a duration: {e}"))
}

/// Running processes by command name, each with its ids as help.
fn process_candidates() -> Vec<CompletionCandidate> {
    let mut by_name: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for p in processes().unwrap_or_default() {
        by_name.entry(p.comm).or_default().push(p.pid);
    }
    by_name
        .into_iter()
        .map(|(name, pids)| {
            let ids: Vec<String> = pids.iter().map(u32::to_string).collect();
            CompletionCandidate::new(name).help(Some(format!("pid {}", ids.join(", ")).into()))
        })
        .collect()
}

type Error = Box<dyn std::error::Error>;

/// The process `target` names: an id, or the one process with that exact command name.
fn resolve(target: &str) -> Result<u32, Error> {
    if let Ok(pid) = target.parse::<u32>() {
        if !Path::new(&format!("/proc/{pid}")).exists() {
            return Err(format!("no process {pid}").into());
        }
        return Ok(pid);
    }
    if target.len() > COMM_LEN_MAX {
        let cut: String = target
            .chars()
            .scan(0, |n, c| {
                *n += c.len_utf8();
                (*n <= COMM_LEN_MAX).then_some(c)
            })
            .collect();
        return Err(format!(
            "the kernel cuts command names to {COMM_LEN_MAX} bytes: try {cut:?}, or give the process id"
        )
        .into());
    }
    match find_by_name(target)?.as_slice() {
        [] => Err(format!("no process named {target:?}").into()),
        [pid] => Ok(*pid),
        pids => {
            let ids: Vec<String> = pids.iter().map(u32::to_string).collect();
            Err(format!(
                "{} processes are named {target:?} (pid {}): give one id",
                pids.len(),
                ids.join(", ")
            )
            .into())
        }
    }
}

fn mib(bytes: u64) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "a size shown in MiB")]
    let b = bytes as f64;
    b / f64::from(1 << 20)
}

fn row(s: &Sample, swap_changed: bool) {
    let fault = if s.faults.majflt > 0 {
        FAULT
    } else {
        Style::new()
    };
    let swap = if swap_changed { SWAP } else { Style::new() };
    anstream::println!(
        "{:>9.3} {fault}{:>8}{fault:#} {:>8} {:>7.0} {:>9.1} {swap}{:>9.1}{swap:#}",
        s.elapsed.as_secs_f64(),
        s.faults.majflt,
        s.faults.minflt,
        s.cpu_share() * 100.0,
        mib(s.rss_bytes),
        mib(s.swap_bytes),
    );
}

fn watch(args: &Watch) -> Result<(), Error> {
    let pid = resolve(&args.target)?;
    let w = Watched::new(pid);
    let start = w.read()?;
    let interval = Duration::from_millis(args.interval_ms);
    anstream::println!(
        "{HEADER}watching {pid}{HEADER:#} every {} ms: resident {:.1} MiB, swapped {:.1} MiB",
        args.interval_ms,
        mib(start.status.rss_bytes),
        mib(start.status.swap_bytes),
    );
    anstream::println!("{DIM}   time s   majflt   minflt   cpu %   rss MiB  swap MiB{DIM:#}");
    let mut prev = start;
    let mut totals = Totals::default();
    let mut next_at = start.at + interval;
    let ended = loop {
        if args
            .for_s
            .is_some_and(|d| prev.at.duration_since(start.at) >= d)
        {
            break false;
        }
        let now = Instant::now();
        std::thread::sleep(next_at.saturating_duration_since(now));
        next_at = (next_at + interval).max(now + interval / 2);
        let next = match w.read() {
            Ok(r) => r,
            Err(_) if !Path::new(&format!("/proc/{pid}")).exists() => break true,
            Err(e) => return Err(e.into()),
        };
        let s = w.sample(&start, &prev, &next);
        totals.add(&s);
        let swap_changed = next.status.swap_bytes != prev.status.swap_bytes;
        if args.all || s.is_busy() || swap_changed {
            row(&s, swap_changed);
        }
        prev = next;
    };
    if ended {
        anstream::println!("{DIM}process {pid} ended{DIM:#}");
    }
    anstream::println!(
        "{HEADER}total{HEADER:#} {:.1} s: {FAULT}{} major{FAULT:#} and {} minor faults, cpu {:.2} s; swapped \
         {:.1} -> {:.1} MiB (most {:.1})",
        totals.elapsed.as_secs_f64(),
        totals.faults.majflt,
        totals.faults.minflt,
        totals.cpu.as_secs_f64(),
        mib(start.status.swap_bytes),
        mib(prev.status.swap_bytes),
        mib(totals.swap_max_bytes),
    );
    if let Some(worst) = totals.worst.filter(|w| w.faults.majflt > 0) {
        anstream::println!(
            "worst sample at {:.3} s: {} major faults, cpu {:.0} %",
            worst.elapsed.as_secs_f64(),
            worst.faults.majflt,
            worst.cpu_share() * 100.0
        );
    }
    Ok(())
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

fn prefetch_trial(args: &PrefetchTrial) -> Result<(), Error> {
    // Refuse before the header: not alone in the cgroup, no reclaim, no swap.
    ve_os::rehearse::Target::check()?;
    anstream::println!(
        "{HEADER}prefetch trial{HEADER:#}: {} MiB buffer, {} rounds per thread count",
        args.mib,
        args.rounds
    );
    anstream::println!(
        "{DIM}threads  swapped MiB  prefetch ms  prefetch MiB/s  touch ms  touch majflt  touch MiB/s{DIM:#}"
    );
    let mut summary = Vec::new();
    for &threads in &args.threads {
        let mut rates = Vec::new();
        let mut waits = Vec::new();
        for _ in 0..args.rounds {
            let settings = TrialSettings {
                buffer_bytes: args.mib << 20,
                prefetch: (threads > 0).then(|| PrefetchSettings {
                    threads,
                    ..PrefetchSettings::default()
                }),
            };
            let row = trial::run(&settings)?;
            let (p_ms, p_rate) = row.prefetch.as_ref().map_or((0.0, 0.0), |r| {
                (ms(r.plan_took + r.read_took), r.mib_per_s())
            });
            let fault = if row.touch_faults.majflt > 0 {
                FAULT
            } else {
                Style::new()
            };
            anstream::println!(
                "{threads:>7} {:>12.1} {p_ms:>12.1} {p_rate:>15.0} {:>9.1} {fault}{:>13}{fault:#} {:>12.0}",
                mib(row.swapped_bytes),
                ms(row.touch_took),
                row.touch_faults.majflt,
                row.touch_mib_per_s(),
            );
            // What the UI thread waits for the buffer: the prefetch, then the touch.
            let wait = p_ms + ms(row.touch_took);
            waits.push(wait);
            rates.push(if wait > 0.0 {
                mib(row.swapped_bytes) / (wait / 1000.0)
            } else {
                0.0
            });
        }
        summary.push((threads, median(waits), median(rates)));
    }
    anstream::println!(
        "{HEADER}median{HEADER:#}: time until the buffer is back (prefetch and touch)"
    );
    for (threads, wait, rate) in summary {
        anstream::println!("{threads:>7} threads {wait:>9.1} ms {rate:>9.0} MiB/s");
    }
    Ok(())
}

fn main() -> ExitCode {
    clap_complete::CompleteEnv::with_factory(Args::command).complete();
    let args = Args::parse();
    match args.color {
        Color::Auto => {}
        Color::Always => anstream::ColorChoice::Always.write_global(),
        Color::Never => anstream::ColorChoice::Never.write_global(),
    }
    let result = match &args.command {
        Command::Watch(w) => watch(w),
        Command::PrefetchTrial(t) => prefetch_trial(t),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            anstream::eprintln!("{ERROR}error:{ERROR:#} {e}");
            ExitCode::FAILURE
        }
    }
}
