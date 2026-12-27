//! What windows with threads of their own do and no other loop does, and what they cost (PLT-25).

use std::collections::BTreeMap;
use std::io::Write as _;
use std::time::Duration;

use super::{App, Bed, LIVELY, PACED, Rates, Running, Sway, apart, has, missing, wait_for};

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

/// A resize makes winit let a redraw go while the window's ui still runs, before it knows of the frame that ui will
/// present. Hidden by then, a window that paints on that redraw waits for the compositor for good, holding wgpu's OpenGL
/// lock, and the next frame of the main window panics.
#[test]
fn a_window_resized_as_it_hides_does_not_block_opengl() {
    need!();
    let app = App::start_with(&["--threads", "--slow", "300"], "gl");
    let sway = |command: &str| {
        let (ok, text) = app.bed.msg(&[&format!("[title=\"^other 1$\"] {command}")]);
        assert!(ok, "{command}: {text}");
    };
    sway("floating enable");
    app.until("slow", |r| {
        (LIVELY..PACED).contains(&r.main) && (1.0..4.0).contains(&r.other)
    });
    for round in 0..3 {
        let drawn = app.total("other");
        // just after a pass began, so both land inside its 300 ms
        wait_for("a pass", || (app.total("other") > drawn).then_some(()));
        sway(&format!("resize set {} 300", 400 + 20 * round));
        sway("move container to workspace 2");
        app.until("hidden", |r| {
            (LIVELY..PACED).contains(&r.main) && r.other == 0.0
        });
        sway("move container to workspace 1");
        app.until("back", |r| {
            (LIVELY..PACED).contains(&r.main) && r.other > 1.0
        });
    }
}

/// Films a window at the display's rate through its painter, also while it changes its size and after it was hidden; how
/// many frames were not whole.
fn film(backend: &str) -> Option<f64> {
    if let Some(what) = missing() {
        println!("skipped: {what} missing");
        return None;
    }
    let app = App::start_with(&["--threads", "--film"], backend);
    let at_rate = |r: &Rates| {
        (LIVELY..PACED).contains(&r.main)
            && (LIVELY..PACED).contains(&r.other)
            && r.filmed >= LIVELY
    };
    app.until("filmed", at_rate);
    let sway = |command: &str| {
        let (ok, text) = app.bed.msg(&[&format!("[title=\"^other 1$\"] {command}")]);
        assert!(ok, "{command}: {text}");
    };
    sway("floating enable");
    for round in 0..20 {
        let filmed = app.total("filmed");
        sway(&format!(
            "resize set {} {}",
            301 + 37 * round,
            700 - 23 * round
        ));
        wait_for("a frame", || (app.total("filmed") > filmed).then_some(()));
    }
    app.until("filmed again", at_rate);
    app.bed.send("other 1", 2);
    app.until("hidden", |r| r.other == 0.0 && r.filmed == 0.0);
    app.bed.send("other 1", 1);
    app.until("filmed when back", at_rate);
    Some(app.total("wrong"))
}

#[test]
fn a_film_keeps_the_rate_on_opengl() {
    // not whole ones: Mesa's software renderer can leave out tiles (PIC-6)
    film("gl");
}

#[test]
fn a_film_keeps_the_rate_and_whole_frames_on_vulkan() {
    let wrong = film("vulkan");
    assert!(wrong.is_none_or(|n| n == 0.0), "{wrong:?} are not whole");
}

/// A shell whose second OS window is slow: the main one keeps its rate, a widget opens beside the slow one there, and
/// closing the window closes both.
fn shell_apart(backend: &str) {
    need!();
    let args = ["--threads", "--shell", "--slow", "50"];
    let mut app = App::on(Sway::start(), &args, backend);
    app.wait_window(SHELL_WINDOW);
    app.until("a slow widget", |r| {
        (LIVELY..PACED).contains(&r.main) && (10.0..21.0).contains(&r.other)
    });
    app.pops.write_all(b"\n").expect("the app reads its input");
    wait_for("the widget beside it", || {
        (app.total("typed") > 0.0 && app.total("keys") == 3.0).then_some(())
    });
    app.bed.send("main", 2);
    app.until("main hidden", |r| {
        r.main == 0.0 && (10.0..21.0).contains(&r.other)
    });
    let (ok, text) = app
        .bed
        .msg(&[&format!("[title=\"^{SHELL_WINDOW}$\"] kill")]);
    assert!(ok, "{text}");
    wait_for("the window's end", || {
        (!app.bed.windows().contains(SHELL_WINDOW)).then_some(())
    });
    app.bed.send("main", 1);
    wait_for("its widgets' end", || {
        (app.total("keys") == 1.0).then_some(())
    });
    app.until("alone", |r| {
        (LIVELY..PACED).contains(&r.main) && r.other == 0.0
    });
}

/// The title of the shell's second window.
const SHELL_WINDOW: &str = "main · Window 2";

#[test]
fn a_slow_widget_in_a_shells_window_does_not_slow_the_main_one_on_opengl() {
    shell_apart("gl");
}

#[test]
fn a_slow_widget_in_a_shells_window_does_not_slow_the_main_one_on_vulkan() {
    shell_apart("vulkan");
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
