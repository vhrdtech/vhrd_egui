//! What windows with threads of their own do and no other loop does, and what they cost (PLT-25).

use std::collections::BTreeMap;
use std::io::Write as _;
use std::time::Duration;

use super::{App, Bed, LIVELY, PACED, Running, Sway, apart, has, missing, wait_for};

/// Says what is missing and returns from the test.
macro_rules! need {
    ($($tool:literal),*) => {
        let tools: &[&'static str] = &[$($tool),*];
        let tools = tools.iter().copied().find(|t| !has(t));
        if let Some(what) = missing().or(tools) {
            println!("skipped: {what} missing");
            return;
        }
    };
}

fn slow_neighbour(backend: &str) {
    need!();
    let app = App::start_with(&["--threads", "--slow", "50"], backend);
    app.until("a slow neighbour", |r| {
        (LIVELY..PACED).contains(&r.main) && (10.0..21.0).contains(&r.other)
    });
}

#[test]
fn a_slow_window_does_not_slow_another_on_opengl() {
    slow_neighbour("gl");
}

#[test]
fn a_slow_window_does_not_slow_another_on_vulkan() {
    slow_neighbour("vulkan");
}

#[test]
fn a_closed_window_opens_again_with_every_window_hidden() {
    need!();
    let mut app = App::start_with(&["--threads"], "gl");
    app.bed.send("main", 2);
    app.bed.send("other 1", 2);
    app.until("all hidden", |r| r.main == 0.0 && r.other == 0.0);
    let (ok, text) = app.bed.msg(&["[title=\"^other 1$\"] kill"]);
    assert!(ok, "{text}");
    wait_for("the window's end", || {
        (!app.bed.windows().contains("\"other 1\"")).then_some(())
    });
    app.pops.write_all(b"1\n").expect("the app reads its input");
    app.wait_window("other 1");
    app.until("opened again", |r| {
        r.main == 0.0 && (LIVELY..PACED).contains(&r.other)
    });
}

#[test]
fn typing_and_pasting_reach_a_second_window() {
    need!("wtype", "wl-copy");
    let app = App::start(&["--threads"]);
    let client = |program: &str| {
        let mut command = apart(program, app.bed.runtime());
        command.env("WAYLAND_DISPLAY", app.bed.display());
        command
    };
    let copier = client("wl-copy")
        .args(["--foreground", "from the clipboard"])
        .spawn()
        .expect("start wl-copy");
    let _copier = Running(copier);
    let (ok, text) = app.bed.msg(&["[title=\"^other 1$\"] focus"]);
    assert!(ok, "{text}");
    let type_in = |keys: &[&str]| {
        let status = client("wtype")
            .args(["-s", "300"])
            .args(keys)
            .args(["-s", "100"])
            .status();
        assert!(status.expect("run wtype").success());
    };
    wait_for("the typed text", || {
        type_in(&["ab"]);
        (app.total("typed") >= 2.0).then_some(())
    });
    let typed = app.total("typed");
    wait_for("the pasted text", || {
        type_in(&["-M", "ctrl", "v", "-m", "ctrl"]);
        (app.total("typed") >= typed + 18.0).then_some(())
    });
}

/// What the process holds, in MiB: its own memory, and the GPU's as the driver counts it.
fn memory(pid: u32) -> (f64, f64) {
    let kib = |line: &str| -> Option<f64> { line.split_whitespace().nth(1)?.parse().ok() };
    let rollup = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).unwrap_or_default();
    let own = rollup.lines().filter(|l| l.starts_with("Private_"));
    let own: f64 = own.filter_map(kib).sum();
    // a client of the driver shows up once per file descriptor
    let mut clients = BTreeMap::new();
    let infos = std::fs::read_dir(format!("/proc/{pid}/fdinfo"));
    for info in infos.into_iter().flatten().flatten() {
        let text = std::fs::read_to_string(info.path()).unwrap_or_default();
        let id = text.lines().find(|l| l.starts_with("drm-client-id:"));
        let Some(id) = id else { continue };
        let total = text.lines().filter(|l| l.starts_with("drm-total-"));
        clients.insert(id.to_owned(), total.filter_map(kib).sum::<f64>());
    }
    // an empty sum is -0.0
    (own / 1024.0, clients.values().sum::<f64>() / 1024.0 + 0.0)
}

/// CPU time of all the process's threads, in clock ticks of 10 ms.
fn cpu(pid: u32) -> f64 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    // the name in parentheses may hold spaces
    let fields = stat.rsplit(')').next().unwrap_or_default();
    let times = fields.split_whitespace().skip(11).take(2);
    times.filter_map(|t| t.parse::<f64>().ok()).sum()
}

/// Not a check: what windows with threads cost next to windows drawn in one frame.
#[test]
#[ignore = "a measurement, run by `just hidden-windows`"]
fn measure_threads() {
    for backend in ["gl", "vulkan"] {
        for on in ["--threads", "--hosted"] {
            for others in [0, 4] {
                let count = others.to_string();
                let app = App::on(Sway::start(), &[on, "--windows", &count], backend);
                for n in 1..=others {
                    app.wait_window(&format!("other {n}"));
                }
                let pid = app.process.0.id();
                let before = cpu(pid);
                std::thread::sleep(Duration::from_secs(4));
                let busy = (cpu(pid) - before) * 10.0 / 4.0;
                let (own, gpu) = memory(pid);
                let rates = app.rates(0).expect("four seconds of lines");
                println!(
                    "{backend:<6} {on:<9} {} windows: {own:4.0} MiB, GPU {gpu:4.0} MiB, all threads {busy:4.0} ms/s, \
                     {rates}",
                    others + 1
                );
            }
            let app = App::start_with(&[on, "--slow", "50"], backend);
            std::thread::sleep(Duration::from_secs(4));
            let rates = app.rates(0).expect("four seconds of lines");
            println!("{backend:<6} {on:<9} other takes 50 ms: {rates}");
        }
    }
}
