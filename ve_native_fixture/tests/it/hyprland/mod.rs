//! A Hyprland of the test's own, whose windows are tabs of one group (PLT-24).
//!
//! It runs nested in the headless [`Sway`]: without a screen of its own Hyprland has nothing to draw with. It gets a
//! runtime folder of its own, and `bwrap` hides the PC's screens and input devices from it.

use std::path::Path;
use std::process::{Command, Stdio};

use super::{App, Bed, LIVELY, PACED, Rates, Running, Sway, apart, find, has, missing, wait_for};

const CONFIG: &str = include_str!("hyprland.lua");
const CAP: &str = include_str!("xdg_cap.c");

struct Hyprland {
    // before the folder and the sway around it, so that it ends first
    _process: Running,
    runtime: tempfile::TempDir,
    display: String,
    signature: String,
    _outer: Sway,
}

/// Compiles the library that `xdg_cap.c` describes; `None` without a C compiler or Wayland's headers.
fn build_cap(dir: &Path) -> Option<std::path::PathBuf> {
    let (source, library) = (dir.join("xdg_cap.c"), dir.join("xdg_cap.so"));
    std::fs::write(&source, CAP).expect("write the C source");
    let built = Command::new("cc")
        .args(["-shared", "-fPIC", "-O1", "-o"])
        .args([&library, &source])
        .stderr(Stdio::null())
        .status();
    built.is_ok_and(|s| s.success()).then_some(library)
}

impl Hyprland {
    /// `Err`: what is missing.
    fn start() -> Result<Self, &'static str> {
        if let Some(what) = missing() {
            return Err(what);
        }
        for tool in ["Hyprland", "hyprctl", "bwrap"] {
            if !has(tool) {
                return Err(tool);
            }
        }
        let runtime = tempfile::Builder::new()
            .prefix("ve-hypr-")
            .tempdir()
            .expect("a runtime folder");
        let dir = runtime.path();
        let cap = build_cap(dir).ok_or("a C compiler with Wayland's headers")?;
        let config = dir.join("hyprland.lua");
        std::fs::write(&config, CONFIG).expect("write Hyprland's config");
        let node = find(Path::new("/dev/dri"), |n| n.starts_with("renderD"));
        let node = node.ok_or("a GPU render node")?;
        let outer = Sway::start();
        let process = apart("bwrap", dir)
            .args(["--die-with-parent", "--dev-bind", "/", "/"])
            .args(["--tmpfs", "/dev/input", "--tmpfs", "/dev/dri", "--dev-bind"])
            .args([&node, &node])
            .arg("--setenv")
            .arg("LD_PRELOAD")
            .arg(&cap)
            .args(["Hyprland", "--config"])
            .arg(&config)
            .env("WAYLAND_DISPLAY", outer.runtime.path().join(&outer.display))
            .env("AQ_DRM_DEVICES", "/nonexistent")
            .env("LIBSEAT_BACKEND", "noop")
            .env("HYPRLAND_NO_SD_NOTIFY", "1")
            .env("HYPRLAND_NO_SD_VARS", "1")
            .env("HYPRLAND_NO_CRASHREPORTER", "1")
            .envs(["CACHE", "CONFIG", "DATA", "STATE"].map(|k| (format!("XDG_{k}_HOME"), dir)))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start Hyprland");
        let process = Running(process);
        let signature = wait_for("Hyprland's control socket", || {
            find(&dir.join("hypr"), |_| true).filter(|d| d.join(".socket.sock").exists())
        });
        let display = wait_for("Hyprland's display", || find(dir, super::is_display));
        let name = |p: &Path| {
            let name = p.file_name().expect("it has a name");
            name.to_string_lossy().into_owned()
        };
        Ok(Self {
            _process: process,
            display: name(&display),
            signature: name(&signature),
            runtime,
            _outer: outer,
        })
    }

    fn ctl(&self, args: &[&str]) -> String {
        let out = apart("hyprctl", self.runtime.path())
            .env("HYPRLAND_INSTANCE_SIGNATURE", &self.signature)
            .args(args)
            .output()
            .expect("run hyprctl");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn dispatch(&self, what: &str) {
        let answer = self.ctl(&["dispatch", what]);
        assert_eq!(answer.trim(), "ok", "{what}");
    }
}

impl Bed for Hyprland {
    fn runtime(&self) -> &Path {
        self.runtime.path()
    }

    fn display(&self) -> &str {
        &self.display
    }

    fn windows(&self) -> String {
        self.ctl(&["clients", "-j"])
    }
}

/// Pops a window out of an app whose window is a tab, and switches the tabs back and forth.
fn switch_tabs(backend: &str) {
    let bed = match Hyprland::start() {
        Ok(bed) => bed,
        Err(what) => {
            println!("skipped: {what} missing");
            return;
        }
    };
    let mut app = App::on(bed, &["--windows", "0"], backend);
    let paced = |rate: f64| (LIVELY..PACED).contains(&rate);
    let main_seen = |r: &Rates| paced(r.main) && r.other == 0.0 && r.took > LIVELY;
    let other_seen = |r: &Rates| paced(r.other) && r.took > LIVELY;
    app.until("alone", main_seen);
    app.bed.dispatch("hl.dsp.group.toggle()");
    app.pop();
    app.wait_window("other 1");
    app.until("popped as a tab", other_seen);
    for _ in 0..2 {
        app.bed.dispatch("hl.dsp.group.next()");
        app.until("tab of main", main_seen);
        app.bed.dispatch("hl.dsp.group.next()");
        app.until("tab of other", other_seen);
    }
}

#[test]
fn tabs_of_one_group_go_on_when_switched_on_opengl() {
    switch_tabs("gl");
}

#[test]
fn tabs_of_one_group_go_on_when_switched_on_vulkan() {
    switch_tabs("vulkan");
}
