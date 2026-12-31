//! A browser with a fresh profile that nobody sees, ended when dropped.

use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The browsers the page is checked in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browser {
    Chromium,
    Firefox,
}

/// Firefox without its first-run pages, and with WebGL on a software renderer.
const FIREFOX_PREFS: &str = r#"user_pref("webgl.force-enabled", true);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("app.update.enabled", false);
"#;

/// The longest sway may take to open its display.
const DISPLAY_MAX: Duration = Duration::from_secs(10);

impl Browser {
    /// Both.
    pub const ALL: [Self; 2] = [Self::Chromium, Self::Firefox];

    /// Its command.
    pub fn name(self) -> &'static str {
        match self {
            Self::Chromium => "chromium",
            Self::Firefox => "firefox",
        }
    }

    /// Open `address`. `folder` is an empty one of its own.
    pub fn open(self, address: &str, folder: &Path) -> Result<Running, OpenError> {
        match self {
            Self::Chromium => Self::chromium(address, folder),
            Self::Firefox => Self::firefox(address, folder),
        }
    }

    fn chromium(address: &str, folder: &Path) -> Result<Running, OpenError> {
        let mut command = Command::new("chromium");
        command
            .arg("--headless=new")
            .arg("--no-first-run")
            .arg("--window-size=1280,720")
            // WebGL2 by software: the same on a PC without a GPU
            .arg("--use-angle=swiftshader")
            .arg("--enable-unsafe-swiftshader")
            .arg(format!("--user-data-dir={}", folder.display()))
            .arg(address);
        let browser = Ended::start(&mut command, "chromium")?;
        Ok(Running {
            _browser: browser,
            _display: None,
        })
    }

    /// Firefox has no WebGL without a display, headless or not: it gets one of its own that shows nowhere.
    fn firefox(address: &str, folder: &Path) -> Result<Running, OpenError> {
        let run = folder.join("run");
        std::fs::create_dir(&run)?;
        std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o700))?;
        let config = folder.join("sway");
        std::fs::write(&config, "xwayland disable\n")?;
        let mut sway = Command::new("sway");
        sway.arg("-c").arg(&config);
        alone(&mut sway, &run)
            .env("WLR_BACKENDS", "headless")
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .env("WLR_RENDERER", "pixman");
        let display = Ended::start(&mut sway, "sway")?;
        let name = display_name(&run)?;

        let profile = folder.join("profile");
        std::fs::create_dir(&profile)?;
        std::fs::write(profile.join("user.js"), FIREFOX_PREFS)?;
        let mut command = Command::new("firefox");
        command
            .args(["--no-remote", "--profile"])
            .arg(&profile)
            .arg(address);
        alone(&mut command, &run)
            .env("WAYLAND_DISPLAY", name)
            .env("MOZ_ENABLE_WAYLAND", "1");
        let browser = Ended::start(&mut command, "firefox")?;
        Ok(Running {
            _browser: browser,
            _display: Some(display),
        })
    }
}

/// Keep `command` off the person's desktop: its sockets in `run`, OpenGL by software.
fn alone<'a>(command: &'a mut Command, run: &Path) -> &'a mut Command {
    for name in ["DISPLAY", "WAYLAND_DISPLAY", "SWAYSOCK"] {
        command.env_remove(name);
    }
    command
        .env("XDG_RUNTIME_DIR", run)
        .env("LIBGL_ALWAYS_SOFTWARE", "1")
}

/// The display's socket in `run`, once it is there.
fn display_name(run: &Path) -> Result<String, OpenError> {
    let end = Instant::now() + DISPLAY_MAX;
    while Instant::now() < end {
        for entry in std::fs::read_dir(run)? {
            let name = entry?.file_name().to_string_lossy().into_owned();
            if name.starts_with("wayland-") && !name.ends_with(".lock") {
                return Ok(name);
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(OpenError::NoDisplay)
}

/// Why a browser did not open.
#[derive(Debug)]
pub enum OpenError {
    /// This command is not installed.
    Missing(&'static str),
    /// Sway opened no display.
    NoDisplay,
    /// A file or a process.
    Io(io::Error),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "{name} is not installed"),
            Self::NoDisplay => write!(f, "sway opened no display within {DISPLAY_MAX:?}"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for OpenError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Missing(_) | Self::NoDisplay => None,
        }
    }
}

impl From<io::Error> for OpenError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// A browser that runs until this is dropped, and then its display.
pub struct Running {
    _browser: Ended,
    _display: Option<Ended>,
}

/// A process that ends with this.
struct Ended(Child);

impl Ended {
    fn start(command: &mut Command, name: &'static str) -> Result<Self, OpenError> {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(Self)
            .map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => OpenError::Missing(name),
                _ => OpenError::Io(e),
            })
    }
}

impl Drop for Ended {
    fn drop(&mut self) {
        // one that ended by itself is as good
        drop(self.0.kill());
        drop(self.0.wait());
    }
}
