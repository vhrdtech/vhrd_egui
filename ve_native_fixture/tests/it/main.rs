//! Windows on hidden workspaces, in a headless sway of the test's own (PLT-24).
//!
//! The compositor gets a runtime folder of its own and no input or output devices: nothing of the desktop the test
//! runs on is touched. Without sway or a GPU to render on the tests say so and pass. `just hidden-windows` prints
//! the measured rates, those of plain eframe first.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a state may take to be reached; a fast PC needs a second.
const PATIENCE: Duration = Duration::from_secs(20);
/// The least rate of a window that is seen: the headless output runs at 60 Hz.
const LIVELY: f64 = 40.0;
/// Its highest: at the display's rate, not as fast as the CPU can.
const PACED: f64 = 75.0;

/// Why the test can't run here.
fn missing() -> Option<&'static str> {
    let has = |tool: &str| {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path).any(|dir| dir.join(tool).is_file())
    };
    if !has("sway") || !has("swaymsg") {
        return Some("sway");
    }
    let nodes = std::fs::read_dir("/dev/dri")
        .into_iter()
        .flatten()
        .flatten();
    let mut names = nodes.map(|n| n.file_name());
    if !names.any(|n| n.to_string_lossy().starts_with("renderD")) {
        return Some("a GPU render node");
    }
    None
}

/// A process that ends with the test.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        // it may have ended by itself: nothing to do then
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for<T>(what: &str, mut get: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(got) = get() {
            return got;
        }
        assert!(start.elapsed() < PATIENCE, "waited in vain for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A command that knows nothing of the desktop the test runs on, only of the folder `runtime`.
fn apart(program: impl AsRef<std::ffi::OsStr>, runtime: &Path) -> Command {
    let mut command = Command::new(program);
    for var in [
        "WAYLAND_DISPLAY",
        "WAYLAND_SOCKET",
        "DISPLAY",
        "SWAYSOCK",
        "I3SOCK",
        "HYPRLAND_INSTANCE_SIGNATURE",
        "DBUS_SESSION_BUS_ADDRESS",
    ] {
        command.env_remove(var);
    }
    command.env("XDG_RUNTIME_DIR", runtime);
    command
}

struct Sway {
    // before the folder, so that sway ends first
    _process: Running,
    runtime: tempfile::TempDir,
    socket: PathBuf,
    display: String,
}

impl Sway {
    fn start() -> Self {
        let runtime = tempfile::Builder::new()
            .prefix("ve-sway-")
            .tempdir()
            .expect("a runtime folder");
        let config = runtime.path().join("config");
        std::fs::write(&config, "xwayland disable\nworkspace 1\n").expect("write sway's config");
        let process = apart("sway", runtime.path())
            .arg("--config")
            .arg(&config)
            .env("WLR_BACKENDS", "headless")
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start sway");
        let process = Running(process);
        let find = |fits: fn(&str) -> bool| {
            let dir = std::fs::read_dir(runtime.path()).expect("list the runtime folder");
            dir.flatten()
                .find(|f| fits(&f.file_name().to_string_lossy()))
                .map(|f| f.path())
        };
        let socket = wait_for("sway's control socket", || {
            find(|n| n.starts_with("sway-ipc."))
        });
        let display = wait_for("sway's display", || {
            find(|n| n.starts_with("wayland-") && !n.ends_with(".lock"))
        });
        let display = display.file_name().expect("a socket's name");
        Self {
            _process: process,
            display: display.to_string_lossy().into_owned(),
            socket,
            runtime,
        }
    }

    fn msg(&self, args: &[&str]) -> (bool, String) {
        let out = apart("swaymsg", self.runtime.path())
            .env("SWAYSOCK", &self.socket)
            .args(args)
            .output()
            .expect("run swaymsg");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        (out.status.success(), text)
    }

    /// Moves the window titled `title`; workspace 1 is the one shown.
    fn send(&self, title: &str, workspace: u8) {
        let command = format!("[title=\"^{title}$\"] move container to workspace {workspace}");
        let (ok, text) = self.msg(&[&command]);
        assert!(ok, "{command}: {text}");
    }
}

/// The counts of `src/main.rs` as they come in.
type Lines = Arc<Mutex<Vec<BTreeMap<String, f64>>>>;

struct App {
    _process: Running,
    lines: Lines,
    sway: Sway,
}

impl App {
    fn start(args: &[&str]) -> Self {
        let sway = Sway::start();
        let mut process = apart(env!("CARGO_BIN_EXE_two_windows"), sway.runtime.path())
            .args(args)
            .env("WAYLAND_DISPLAY", &sway.display)
            .stdout(Stdio::piped())
            .spawn()
            .expect("start two_windows");
        let out = process.stdout.take().expect("its output is piped");
        let lines = Lines::default();
        let keep = Arc::clone(&lines);
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let pairs = line.split(' ').filter_map(|p| p.split_once('='));
                let counts = pairs.filter_map(|(k, v)| Some((k.to_owned(), v.parse().ok()?)));
                keep.lock().expect("the lines").push(counts.collect());
            }
        });
        let app = Self {
            _process: Running(process),
            lines,
            sway,
        };
        wait_for("both windows", || {
            let (_, tree) = app.sway.msg(&["-t", "get_tree"]);
            (tree.contains("\"main\"") && tree.contains("\"other 1\"")).then_some(())
        });
        app
    }

    fn total(&self, name: &str) -> f64 {
        let lines = self.lines.lock().expect("the lines");
        lines.last().map_or(0.0, |l| l[name])
    }

    /// Per second, over the last second; `None` until a second has passed since the line `from`.
    fn rates(&self, from: usize) -> Option<Rates> {
        let lines = self.lines.lock().expect("the lines");
        let [.., first, _, _, _, _, _, _, _, _, _, last] = lines.get(from..)? else {
            return None;
        };
        let seconds = (last["ms"] - first["ms"]) / 1000.0;
        let rate = |name: &str| (last[name] - first[name]) / seconds;
        Some(Rates {
            main: rate("main"),
            logic: rate("logic"),
            other: rate("other"),
            took: rate("took"),
            cpu_ms: rate("cpu_ms"),
        })
    }

    /// Waits until the rates, measured from now on, are as they should be and prints them.
    fn until(&self, state: &str, good: impl Fn(&Rates) -> bool) {
        let start = Instant::now();
        let from = self.lines.lock().expect("the lines").len();
        loop {
            let rates = self.rates(from);
            if let Some(r) = rates.filter(&good) {
                println!("{state:<16} {r}");
                return;
            }
            assert!(start.elapsed() < PATIENCE, "{state}: still {rates:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Rates {
    main: f64,
    logic: f64,
    other: f64,
    took: f64,
    cpu_ms: f64,
}

impl std::fmt::Display for Rates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "main ui {:5.1}/s  logic {:5.1}/s  other ui {:5.1}/s  items {:5.1}/s  cpu {:5.1} ms/s",
            self.main, self.logic, self.other, self.took, self.cpu_ms
        )
    }
}

#[test]
fn every_window_goes_on_while_another_is_hidden() {
    if let Some(what) = missing() {
        println!("skipped: {what} missing");
        return;
    }
    let app = App::start(&[]);
    let paced = |rate: f64| (LIVELY..PACED).contains(&rate);
    let seen = |r: &Rates| paced(r.main) && paced(r.other) && r.took > LIVELY;
    app.until("both seen", seen);

    app.sway.send("main", 2);
    app.until("main hidden", |r| paced(r.other) && r.took > LIVELY);

    app.sway.send("other 1", 2);
    app.until("all hidden", |r| {
        r.main == 0.0 && r.other == 0.0 && (2.0..15.0).contains(&r.logic) && r.took > LIVELY
    });

    app.sway.send("main", 1);
    app.until("other hidden", |r| {
        paced(r.main) && r.other == 0.0 && r.took > LIVELY
    });

    app.sway.send("other 1", 1);
    app.until("both seen again", seen);
}

#[test]
fn a_window_goes_on_while_the_main_one_was_hidden_at_rest() {
    if let Some(what) = missing() {
        println!("skipped: {what} missing");
        return;
    }
    let app = App::start(&["--main-rests"]);
    let paced = |r: &Rates| (LIVELY..PACED).contains(&r.other);
    app.until("both seen", paced);
    app.sway.send("main", 2);
    app.until("main hidden", paced);
    app.sway.send("main", 1);
    app.until("both seen again", paced);
}

#[test]
fn a_key_reaches_a_window_while_the_main_one_is_hidden() {
    if let Some(what) = missing() {
        println!("skipped: {what} missing");
        return;
    }
    let app = App::start(&[]);
    let typist = |sway: &Sway| {
        apart("wtype", sway.runtime.path())
            .env("WAYLAND_DISPLAY", &sway.display)
            // the window has to take the new keyboard first
            .args(["-s", "300", "a", "-s", "100"])
            .status()
    };
    app.sway.send("main", 2);
    app.until("main hidden", |r| r.other > LIVELY);
    let (ok, text) = app.sway.msg(&["[title=\"^other 1$\"] focus"]);
    assert!(ok, "{text}");
    if typist(&app.sway).is_err() {
        println!("skipped: wtype missing");
        return;
    }
    wait_for("the key", || {
        typist(&app.sway).expect("wtype ran before");
        (app.total("keys") > 0.0).then_some(())
    });
}

#[test]
fn a_hidden_window_closes_when_told() {
    if let Some(what) = missing() {
        println!("skipped: {what} missing");
        return;
    }
    let mut app = App::start(&[]);
    app.sway.send("main", 2);
    app.sway.send("other 1", 2);
    app.until("all hidden", |r| r.main == 0.0 && r.other == 0.0);
    let (ok, text) = app.sway.msg(&["[title=\"^main$\"] kill"]);
    assert!(ok, "{text}");
    let status = wait_for("the app's end", || {
        app._process.0.try_wait().expect("ask for its state")
    });
    assert!(status.success(), "{status}");
}

#[test]
fn a_hidden_window_closes_while_the_main_one_is_hidden_too() {
    if let Some(what) = missing() {
        println!("skipped: {what} missing");
        return;
    }
    let app = App::start(&[]);
    app.sway.send("main", 2);
    app.sway.send("other 1", 2);
    app.until("all hidden", |r| r.main == 0.0 && r.other == 0.0);
    let (ok, text) = app.sway.msg(&["[title=\"^other 1$\"] kill"]);
    assert!(ok, "{text}");
    wait_for("the window's end", || {
        let (_, tree) = app.sway.msg(&["-t", "get_tree"]);
        (tree.contains("\"main\"") && !tree.contains("\"other 1\"")).then_some(())
    });
    app.until("logic goes on", |r| r.main == 0.0 && r.took > LIVELY);
}

/// Not a check of our code: what plain eframe does, to compare with.
#[test]
#[ignore = "a measurement of eframe alone, run by `just hidden-windows`"]
fn measure_plain_eframe() {
    let app = App::start(&["--eframe"]);
    let settle = Duration::from_secs(3);
    let show = |state: &str| {
        std::thread::sleep(settle);
        if let Some(rates) = app.rates(0) {
            println!("eframe {state:<16} {rates}");
        }
    };
    show("both seen");
    app.sway.send("main", 2);
    show("main hidden");
    app.sway.send("other 1", 2);
    show("all hidden");
    app.sway.send("main", 1);
    show("other hidden");
}
