//! The live look: the tokens from a [`ColorSource`], following the desktop theme as it changes (THM-18).
//!
//! [`Look::setup`] replaces [`crate::setup`] in an app that follows the desktop: it installs the fonts and the
//! styles, and while the source is [`ColorSource::Desktop`] a thread reads omarchy's `colors.toml` once a
//! second and re-applies the styles when it changed, so a theme switch shows at once. The last clone of the `Look`
//! ends the thread as it goes; the thread never keeps the egui context alive. The web has no desktop theme: there the file is never read and no thread starts,
//! so [`ColorSource::Desktop`] gives the brand colours.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use egui::{Color32, Theme};
use ve_basics::{RepaintOwner, Repainter};

use crate::{ColorSource, DesktopColors, Tokens};

/// How often the desktop theme's file is read.
#[cfg(not(target_arch = "wasm32"))]
const POLL: std::time::Duration = std::time::Duration::from_secs(1);

/// Why there is no desktop theme when no file is named.
const NO_FILE: &str = if cfg!(target_arch = "wasm32") {
    "the web has no desktop theme"
} else {
    "no home folder to look in"
};

/// The omarchy theme's colours: `~/.local/state/omarchy/current/theme/colors.toml` (`$XDG_STATE_HOME` when
/// set). `None` without a home folder, and always on the web.
pub fn omarchy_colors_path() -> Option<PathBuf> {
    if cfg!(target_arch = "wasm32") {
        return None;
    }
    let state = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(state.join("omarchy/current/theme/colors.toml"))
}

#[derive(Debug)]
struct Inner {
    source: ColorSource,
    path: Option<PathBuf>,
    /// The desktop theme as last read; `None` when the file is missing or gives nothing.
    desktop: Option<DesktopColors>,
    /// Why there is no desktop theme, when there is none.
    missing: Option<String>,
    /// The file's text as last read, to tell a change.
    last: Option<String>,
}

/// The desktop theme's state, which the thread shares with the [`Look`].
#[derive(Debug)]
struct State(Mutex<Inner>);

/// The thread that follows the file; dropped, it is stopped and joined.
#[derive(Debug)]
struct Follower {
    /// Its drop ends the thread's wait.
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Follower {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::warn!("ve_theme: the desktop theme's thread panicked");
        }
    }
}

/// What the clones of a [`Look`] share; the thread has only the state and a [`Repainter`].
#[derive(Debug)]
struct Shared {
    state: Arc<State>,
    /// The thread, while the source is the desktop's. Before the owner, so it ends first.
    follower: Mutex<Option<Follower>>,
    owner: RepaintOwner,
}

/// The app's look: fonts, the dark and light styles from a [`ColorSource`], and the desktop theme followed
/// live. Transient: keep it beside the app (cloning shares it) and drop it on the UI thread; save only the
/// [`ColorSource`].
#[derive(Clone, Debug)]
pub struct Look {
    shared: Arc<Shared>,
}

impl Look {
    /// Install the fonts and the styles from `source`, following omarchy's theme file
    /// ([`omarchy_colors_path`]). Call once at startup instead of [`crate::setup`].
    pub fn setup(ctx: &egui::Context, source: ColorSource) -> Self {
        Self::setup_with_path(ctx, source, omarchy_colors_path())
    }

    /// [`Look::setup`] with the desktop theme's file named (tests, other desktops); `None`: no desktop theme.
    pub fn setup_with_path(
        ctx: &egui::Context,
        source: ColorSource,
        path: Option<PathBuf>,
    ) -> Self {
        #[cfg(feature = "fonts")]
        crate::install_fonts(ctx);
        ctx.options_mut(|o| o.fallback_theme = Theme::Dark);
        let look = Self {
            shared: Arc::new(Shared {
                state: Arc::new(State(Mutex::new(Inner {
                    source,
                    path,
                    desktop: None,
                    missing: None,
                    last: None,
                }))),
                follower: Mutex::new(None),
                owner: RepaintOwner::new(ctx),
            }),
        };
        look.reload(ctx);
        look.watch();
        look
    }

    /// The source in use.
    pub fn source(&self) -> ColorSource {
        self.lock().source
    }

    /// Switch the source and re-apply the styles.
    pub fn set_source(&self, ctx: &egui::Context, source: ColorSource) {
        self.lock().source = source;
        self.shared.state.apply(ctx);
        self.watch();
    }

    /// The desktop theme as last read, if there is one.
    pub fn desktop(&self) -> Option<DesktopColors> {
        self.lock().desktop.clone()
    }

    /// Read the desktop theme's file again now and re-apply the styles if it changed.
    pub fn reload(&self, ctx: &egui::Context) {
        if self.shared.state.read_again() {
            self.shared.state.apply(ctx);
        }
    }

    /// One line on where the colours come from now, for the settings: the theme followed and its file, or why
    /// the brand colours are in use.
    pub fn status(&self) -> String {
        let inner = self.lock();
        let file = inner
            .path
            .as_deref()
            .map_or("no file".into(), |p| p.display().to_string());
        match (inner.source, &inner.desktop) {
            (ColorSource::Brand, _) => "The vhrd brand colours: the red accent.".into(),
            (ColorSource::Fixed(c), _) => {
                format!(
                    "The vhrd brand colours with the accent {}.",
                    crate::to_hex(c)
                )
            }
            (ColorSource::Desktop, Some(d)) => format!(
                "Following the desktop theme{} ({}): accent {}, from {file}; a theme switch shows at once.",
                d.name.as_deref().map_or(String::new(), |n| format!(" {n}")),
                if d.theme() == Theme::Dark {
                    "dark"
                } else {
                    "light"
                },
                d.accent.map_or("unchanged".into(), crate::to_hex),
            ),
            (ColorSource::Desktop, None) => format!(
                "No desktop theme: {}; the vhrd brand colours until it appears.",
                inner.missing.as_deref().unwrap_or("not read yet")
            ),
        }
    }

    /// The setting as a control: desktop theme, brand, or a fixed colour (with its picker), and the status
    /// line below. Returns the new source when the person changed it, for the app to save.
    pub fn ui(&self, ui: &mut egui::Ui) -> Option<ColorSource> {
        let current = self.source();
        let mut source = current;
        let fixed = match current {
            ColorSource::Fixed(c) => c,
            _ => Tokens::of_ui(ui).colors.accent,
        };
        ui.horizontal(|ui| {
            crate::props::Segmented::new(&mut source)
                .id_salt("color_source")
                .item(
                    ColorSource::Desktop,
                    "Desktop theme",
                    "Take the accent, background and text from the desktop's theme (omarchy) and follow it \
                     when it switches; the vhrd brand colours where there is none",
                )
                .item(
                    ColorSource::Brand,
                    "Brand",
                    "The vhrd brand colours with its red accent, whatever the desktop's theme",
                )
                .item(
                    ColorSource::Fixed(fixed),
                    "Fixed accent",
                    "The vhrd brand colours with an accent of your own",
                )
                .show(ui);
            if let ColorSource::Fixed(mut c) = source
                && ui
                    .color_edit_button_srgba(&mut c)
                    .on_hover_text("The accent; text on it and around it stays legible")
                    .changed()
            {
                source = ColorSource::Fixed(Color32::from_rgb(c.r(), c.g(), c.b()));
            }
        });
        ui.weak(self.status());
        (source != current).then(|| {
            self.set_source(ui.ctx(), source);
            source
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.shared.state.lock()
    }

    /// Have the thread that follows the file while the source is the desktop's, and only then.
    fn watch(&self) {
        let wanted = {
            let inner = self.lock();
            inner.source == ColorSource::Desktop && inner.path.is_some()
        };
        let mut follower = self
            .shared
            .follower
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !wanted {
            *follower = None;
        } else if follower.is_none() {
            match follow(
                Arc::clone(&self.shared.state),
                self.shared.owner.repainter(),
            ) {
                Ok(started) => *follower = Some(started),
                Err(e) => log::warn!("ve_theme: can't follow the desktop theme: {e}"),
            }
        }
    }
}

impl State {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Read the file again; whether anything changed.
    fn read_again(&self) -> bool {
        let path = self.lock().path.clone();
        self.take(path.as_deref().map(read))
    }

    /// Take the file's text (`Err`: why there is none); whether anything changed.
    fn take(&self, text: Option<Result<String, String>>) -> bool {
        let mut inner = self.lock();
        let (desktop, missing, last) = match text {
            None => (None, Some(NO_FILE.into()), None),
            Some(Err(why)) => (None, Some(why), None),
            Some(Ok(text)) => {
                let mut d = DesktopColors::parse(&text);
                if d.is_empty() {
                    let why = "the theme file gives no accent, background or foreground".into();
                    (None, Some(why), Some(text))
                } else {
                    d.name = inner.path.as_deref().and_then(theme_name);
                    (Some(d), None, Some(text))
                }
            }
        };
        let changed = inner.last != last || inner.missing != missing;
        inner.desktop = desktop;
        inner.missing = missing;
        inner.last = last;
        changed
    }

    fn apply(&self, ctx: &egui::Context) {
        let (dark, light) = {
            let inner = self.lock();
            inner.source.tokens(inner.desktop.as_ref())
        };
        dark.apply(ctx, Theme::Dark);
        light.apply(ctx, Theme::Light);
        ctx.request_repaint();
    }
}

/// The thread that reads the file once a [`POLL`] until its [`Follower`] is dropped.
#[cfg(not(target_arch = "wasm32"))]
fn follow(state: Arc<State>, repainter: Repainter) -> std::io::Result<Follower> {
    let (stop, stopped) = channel();
    let thread = std::thread::Builder::new()
        .name("ve_theme desktop".into())
        .spawn(move || poll(&state, &repainter, &stopped))?;
    Ok(Follower {
        stop: Some(stop),
        thread: Some(thread),
    })
}

/// The thread's loop: ends as soon as the other end of `stopped` is dropped.
#[cfg(not(target_arch = "wasm32"))]
fn poll(state: &State, repainter: &Repainter, stopped: &Receiver<()>) {
    while stopped.recv_timeout(POLL) == Err(RecvTimeoutError::Timeout) {
        // The file is read before the context is borrowed, so the UI thread never waits for the disk.
        if state.read_again() {
            repainter.with_context(|ctx| state.apply(ctx));
        }
    }
}

/// The web has no threads to follow a file with.
#[cfg(target_arch = "wasm32")]
fn follow(_state: Arc<State>, _repainter: Repainter) -> std::io::Result<Follower> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        NO_FILE,
    ))
}

/// The web has no files to read.
#[cfg(target_arch = "wasm32")]
fn read(_path: &Path) -> Result<String, String> {
    Err(NO_FILE.to_owned())
}

/// The file's text, or why there is none.
#[cfg(not(target_arch = "wasm32"))]
// Not built for the web.
#[allow(clippy::disallowed_methods)]
fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("{} does not exist", path.display()),
        _ => format!("can't read {}: {e}", path.display()),
    })
}

/// omarchy's `theme.name` beside the theme folder (`.../current/theme.name` for `.../current/theme/colors.toml`).
#[cfg(not(target_arch = "wasm32"))]
// Not built for the web.
#[allow(clippy::disallowed_methods)]
fn theme_name(colors: &Path) -> Option<String> {
    let current = colors.parent()?.parent()?;
    let name = std::fs::read_to_string(current.join("theme.name")).ok()?;
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The web has no theme folder.
#[cfg(target_arch = "wasm32")]
fn theme_name(_colors: &Path) -> Option<String> {
    None
}

#[cfg(test)]
// Native-only tests on a temp folder; never reach a wasm build.
#[allow(clippy::disallowed_methods)]
mod tests {
    use std::time::Duration;

    use super::*;

    const TOKYO: &str = "mode = \"dark\"\naccent = \"#7aa2f7\"\nbackground = \"#1a1b26\"\nforeground = \"#a9b1d6\"\n";
    const OTHER: &str = "mode = \"dark\"\naccent = \"#9ece6a\"\nbackground = \"#101010\"\nforeground = \"#d0d0d0\"\n";

    fn folder() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ve_theme_look_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(dir.join("current/theme")).unwrap();
        dir
    }

    #[test]
    fn follows_the_file_and_falls_back_to_brand() {
        let dir = folder();
        let file = dir.join("current/theme/colors.toml");
        std::fs::write(&file, TOKYO).unwrap();
        std::fs::write(dir.join("current/theme.name"), "tokyo-night\n").unwrap();
        let ctx = egui::Context::default();
        let look = Look::setup_with_path(&ctx, ColorSource::Desktop, Some(file.clone()));
        let accent = |ctx: &egui::Context| Tokens::of(ctx, Theme::Dark).colors.accent;
        assert_eq!(accent(&ctx), crate::parse_hex("#7aa2f7").unwrap());
        assert!(look.status().contains("tokyo-night"), "{}", look.status());

        // A theme switch: the next read applies it.
        std::fs::write(&file, OTHER).unwrap();
        look.reload(&ctx);
        assert_eq!(accent(&ctx), crate::parse_hex("#9ece6a").unwrap());

        look.set_source(&ctx, ColorSource::Brand);
        assert_eq!(accent(&ctx), Tokens::dark().colors.accent);
        look.set_source(&ctx, ColorSource::Desktop);

        // No file: brand, and the status says why.
        std::fs::remove_file(&file).unwrap();
        look.reload(&ctx);
        assert_eq!(accent(&ctx), Tokens::dark().colors.accent);
        assert!(
            look.status().contains("does not exist"),
            "{}",
            look.status()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// BAS-20: a dropped look ends its thread at once, and the thread never keeps the context.
    #[test]
    fn a_dropped_look_ends_its_thread_and_leaves_no_context() {
        let ctx = egui::Context::default();
        let kept = Arc::new(());
        let context = Arc::downgrade(&kept);
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, kept));
        let missing = std::env::temp_dir().join("ve_theme_no_such_colors.toml");
        let look = Look::setup_with_path(&ctx, ColorSource::Desktop, Some(missing));
        let clone = look.clone();
        let state = Arc::downgrade(&look.shared.state);
        assert_eq!(state.strong_count(), 2, "the look and its thread");
        look.set_source(&ctx, ColorSource::Brand);
        assert_eq!(state.strong_count(), 1, "nothing to follow, no thread");
        look.set_source(&ctx, ColorSource::Desktop);
        assert_eq!(state.strong_count(), 2, "followed again");
        drop((ctx, look));
        assert!(context.upgrade().is_some(), "the clone goes on");
        drop(clone);
        assert!(context.upgrade().is_none());
        assert!(state.upgrade().is_none(), "the thread was joined");
    }

    #[test]
    fn the_watcher_applies_a_switch_by_itself() {
        let dir = folder().join("w");
        std::fs::create_dir_all(dir.join("current/theme")).unwrap();
        let file = dir.join("current/theme/colors.toml");
        std::fs::write(&file, TOKYO).unwrap();
        let ctx = egui::Context::default();
        let _look = Look::setup_with_path(&ctx, ColorSource::Desktop, Some(file.clone()));
        std::fs::write(&file, OTHER).unwrap();
        let want = crate::parse_hex("#9ece6a").unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while Tokens::of(&ctx, Theme::Dark).colors.accent != want {
            assert!(std::time::Instant::now() < deadline, "not applied in 5 s");
            std::thread::sleep(Duration::from_millis(50));
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
