//! The Linux install into a person's home, and its removal (CHR-48).
//!
//! ```text
//! ~/.local/lib/APP/                              the kept releases and state.toml (see layout)
//! ~/.local/bin/APP                               the launcher, copied from the current release
//! ~/.local/share/applications/ID.desktop         the menu entry, Exec= the launcher by its absolute path
//! ~/.local/share/icons/hicolor/scalable/apps/ICON.svg
//! ```
//!
//! The icon is copied, not linked: a link into a release folder breaks once prune removes that release.
//! [`uninstall`] removes these and nothing else, so the person's settings and data stay.
//! Every path comes from [`Home`]; only [`Home::from_env`] reads the environment.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, error, fmt};

use ve_launch::install::write_atomic;

use crate::layout::{Layout, LayoutError, LocalBuild, ReleaseId, ReleaseInfo, StateError};
use crate::trial;

/// Biggest `.desktop` file read from a release.
const DESKTOP_BYTES_MAX: u64 = 64 * 1024;

/// The places in a home an install writes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    bin: PathBuf,
    lib: PathBuf,
    applications: PathBuf,
    icons: PathBuf,
    path: Option<OsString>,
}

impl Home {
    /// The places under the home folder `home`, with no `PATH` to check the launcher against.
    pub fn at(home: &Path) -> Self {
        let local = home.join(".local");
        Self::with_data(
            local.join("bin"),
            local.join("lib"),
            &local.join("share"),
            None,
        )
    }

    /// The places of the person running this: `$HOME`, `$XDG_DATA_HOME` and `$PATH`; `None` without `$HOME`.
    pub fn from_env() -> Option<Self> {
        let home = PathBuf::from(env::var_os("HOME").filter(|h| !h.is_empty())?);
        let local = home.join(".local");
        let data = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|d| d.is_absolute())
            .unwrap_or_else(|| local.join("share"));
        Some(Self::with_data(
            local.join("bin"),
            local.join("lib"),
            &data,
            env::var_os("PATH"),
        ))
    }

    /// These places, with `path` as the `PATH` the launcher's folder should be on.
    #[must_use]
    pub fn with_path(self, path: &OsStr) -> Self {
        Self {
            path: Some(path.to_owned()),
            ..self
        }
    }

    fn with_data(bin: PathBuf, lib: PathBuf, data: &Path, path: Option<OsString>) -> Self {
        Self {
            bin,
            lib,
            applications: data.join("applications"),
            icons: data.join("icons/hicolor/scalable/apps"),
            path,
        }
    }

    /// The release layout of `app` in this home.
    pub fn layout(&self, app: &App<'_>) -> Layout {
        Layout::new(self.lib.join(app.name), app.program)
    }

    fn launcher(&self, app: &App<'_>) -> PathBuf {
        self.bin.join(app.name)
    }

    fn desktop(&self, app: &App<'_>) -> PathBuf {
        self.applications
            .join(format!("{}.desktop", app.desktop_id))
    }

    fn icon(&self, app: &App<'_>) -> PathBuf {
        self.icons.join(format!("{}.svg", app.desktop_id))
    }
}

/// An app's names and the files of its release folder the install places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct App<'a> {
    /// The launcher's name on `PATH` and the folder under `~/.local/lib`: `scopewright`.
    pub name: &'a str,
    /// The program file in each release.
    pub program: &'a str,
    /// The launcher file in each release.
    pub launcher: &'a str,
    /// The `.desktop` file in each release.
    pub desktop: &'a str,
    /// The SVG icon file in each release, if it ships one.
    pub icon: Option<&'a str>,
    /// The desktop entry's id, also the icon's name: `tech.vhrd.Scopewright`.
    pub desktop_id: &'a str,
}

/// Why an install or uninstall failed.
#[derive(Debug)]
pub enum InstallError {
    /// A step on the release layout failed.
    Layout(LayoutError),
    /// A file could not be read or written.
    Io {
        /// The path.
        path: PathBuf,
        /// The cause.
        source: io::Error,
    },
    /// The release's `.desktop` file cannot be used.
    Desktop {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        problem: &'static str,
    },
    /// The folder to remove holds no install: it has no `state.toml`.
    NotAnInstall(PathBuf),
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Layout(e) => write!(f, "{e}"),
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Desktop { path, problem } => write!(f, "{}: {problem}", path.display()),
            Self::NotAnInstall(path) => write!(
                f,
                "{} holds no install; nothing was removed",
                path.display()
            ),
        }
    }
}

impl error::Error for InstallError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Layout(e) => Some(e),
            Self::Io { source, .. } => Some(source),
            Self::Desktop { .. } | Self::NotAnInstall(_) => None,
        }
    }
}

impl From<LayoutError> for InstallError {
    fn from(e: LayoutError) -> Self {
        Self::Layout(e)
    }
}

impl From<StateError> for InstallError {
    fn from(e: StateError) -> Self {
        Self::Layout(e.into())
    }
}

fn io_err(path: &Path) -> impl Fn(io::Error) -> InstallError + '_ {
    move |source| InstallError::Io {
        path: path.to_owned(),
        source,
    }
}

/// Something the person should know after an install.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Warning {
    /// The launcher's folder is not on `PATH`, so the app does not start by its name in a terminal.
    BinNotOnPath(PathBuf),
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BinNotOnPath(bin) => write!(f, "{} is not on PATH", bin.display()),
        }
    }
}

/// What an install placed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// The release now current.
    pub release: ReleaseId,
    /// The launcher.
    pub launcher: PathBuf,
    /// The desktop entry.
    pub desktop: PathBuf,
    /// The icon, where the release ships one.
    pub icon: Option<PathBuf>,
    /// What the person should know.
    pub warnings: Vec<Warning>,
}

/// Installs the release folder `from` (the one the running program was unpacked into) as the release of `info`,
/// makes it current and good, and places the launcher, desktop entry and icon. A release with the same id that is
/// kept already is used as it is.
///
/// The person started this release by hand, so it counts as good at once.
///
/// # Errors
///
/// Copying the release, writing the state or placing a file failed.
pub fn install(
    home: &Home,
    app: &App<'_>,
    from: &Path,
    info: &ReleaseInfo,
) -> Result<Installed, InstallError> {
    let layout = home.layout(app);
    let id = ReleaseId::of(&info.version, info.commit.as_deref()).map_err(LayoutError::BadId)?;
    if !layout.release_dir(&id).is_dir() {
        layout.add_dir(from, info)?;
    }
    layout.switch(&id)?;
    trial::mark_good(&layout, &id)?;
    place(home, app, &id)
}

/// Adds a local build as a new release, makes it current on trial and places the launcher, desktop entry and icon:
/// what `just install` does.
///
/// # Errors
///
/// Copying the build, writing the state or placing a file failed.
pub fn install_local(
    home: &Home,
    app: &App<'_>,
    build: &LocalBuild<'_>,
) -> Result<Installed, InstallError> {
    let layout = home.layout(app);
    let id = layout.add_local_build(build)?;
    layout.switch(&id)?;
    place(home, app, &id)
}

/// Places the launcher, desktop entry and icon of the kept release `id`, each through a temporary file renamed
/// over the old one.
///
/// # Errors
///
/// A file of the release is missing or malformed, or one could not be written.
pub fn place(home: &Home, app: &App<'_>, id: &ReleaseId) -> Result<Installed, InstallError> {
    let release = home.layout(app).release_dir(id);
    let launcher = home.launcher(app);
    copy_atomic(&release.join(app.launcher), &launcher, 0o755)?;

    let desktop_src = release.join(app.desktop);
    let entry = desktop_entry(&read_desktop(&desktop_src)?, &launcher, app.desktop_id).map_err(
        |problem| InstallError::Desktop {
            path: desktop_src.clone(),
            problem,
        },
    )?;
    let desktop = home.desktop(app);
    fs::create_dir_all(&home.applications).map_err(io_err(&home.applications))?;
    write_atomic(&desktop, entry.as_bytes())?;

    let icon = match app.icon {
        Some(name) => {
            let to = home.icon(app);
            copy_atomic(&release.join(name), &to, 0o644)?;
            Some(to)
        }
        None => None,
    };

    let mut warnings = Vec::new();
    if !on_path(home.path.as_deref(), &home.bin) {
        warnings.push(Warning::BinNotOnPath(home.bin.clone()));
    }
    Ok(Installed {
        release: id.clone(),
        launcher,
        desktop,
        icon,
        warnings,
    })
}

/// What an uninstall removed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uninstalled {
    /// The files and folders removed.
    pub removed: Vec<PathBuf>,
}

/// Removes the launcher, desktop entry, icon and every kept release with `state.toml`. The person's settings and
/// data, which live elsewhere, stay.
///
/// # Errors
///
/// The releases folder exists but holds no `state.toml`, so it is not removed; or a removal failed.
pub fn uninstall(home: &Home, app: &App<'_>) -> Result<Uninstalled, InstallError> {
    let layout = home.layout(app);
    let root = layout.root().to_owned();
    if root.exists() && !layout.state_path().is_file() {
        return Err(InstallError::NotAnInstall(root));
    }
    let mut removed = Vec::new();
    for file in [home.launcher(app), home.desktop(app), home.icon(app)] {
        match fs::remove_file(&file) {
            Ok(()) => removed.push(file),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(io_err(&file)(e)),
        }
    }
    if root.exists() {
        fs::remove_dir_all(&root).map_err(io_err(&root))?;
        removed.push(root);
    }
    Ok(Uninstalled { removed })
}

/// The desktop cache tools [`refresh_caches`] runs.
const CACHE_TOOLS: [&str; 2] = ["update-desktop-database", "gtk-update-icon-cache"];

/// What [`refresh_caches`] did per tool.
#[derive(Debug)]
pub enum Refresh {
    /// It ran and succeeded.
    Ran(&'static str),
    /// It is not installed.
    Missing(&'static str),
    /// It failed.
    Failed(&'static str, io::Error),
}

/// Tells the desktop about a changed entry and icon: runs `update-desktop-database` and `gtk-update-icon-cache`
/// where they are installed. Blocks until they finish; call it off the UI thread.
pub fn refresh_caches(home: &Home) -> Vec<Refresh> {
    let icons_root = home
        .icons
        .ancestors()
        .nth(2)
        .unwrap_or(&home.icons)
        .to_owned();
    CACHE_TOOLS
        .into_iter()
        .map(|tool| {
            let mut command = Command::new(tool);
            if tool == "update-desktop-database" {
                command.arg(&home.applications);
            } else {
                command.args(["-f", "-t"]).arg(&icons_root);
            }
            match command.output() {
                Ok(out) if out.status.success() => Refresh::Ran(tool),
                Ok(out) => Refresh::Failed(
                    tool,
                    io::Error::other(format!("exited with {}", out.status)),
                ),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Refresh::Missing(tool),
                Err(e) => Refresh::Failed(tool, e),
            }
        })
        .collect()
}

/// Copies `from` to `to` through a temporary file beside `to`, with `mode`.
fn copy_atomic(from: &Path, to: &Path, mode: u32) -> Result<(), InstallError> {
    let parent = to.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(io_err(parent))?;
    let mut tmp_name = to.file_name().unwrap_or_default().to_owned();
    tmp_name.push(".tmp");
    let tmp = to.with_file_name(tmp_name);
    fs::copy(from, &tmp).map_err(io_err(from))?;
    let file = File::open(&tmp).map_err(io_err(&tmp))?;
    file.set_permissions(fs::Permissions::from_mode(mode))
        .map_err(io_err(&tmp))?;
    file.sync_all().map_err(io_err(&tmp))?;
    fs::rename(&tmp, to).map_err(io_err(to))?;
    Ok(())
}

fn read_desktop(path: &Path) -> Result<String, InstallError> {
    let mut text = String::new();
    File::open(path)
        .map_err(io_err(path))?
        .take(DESKTOP_BYTES_MAX + 1)
        .read_to_string(&mut text)
        .map_err(io_err(path))?;
    if text.len() as u64 > DESKTOP_BYTES_MAX {
        return Err(InstallError::Desktop {
            path: path.to_owned(),
            problem: "over its size cap",
        });
    }
    Ok(text)
}

/// The release's desktop entry with every `Exec=` starting `launcher` by its absolute path, `TryExec=` the launcher
/// (a plain path, not `Exec=` syntax) and `Icon=` the installed icon's name.
fn desktop_entry(text: &str, launcher: &Path, icon: &str) -> Result<String, &'static str> {
    let path = launcher.to_str().ok_or("the launcher path is not UTF-8")?;
    let program = exec_quote(path)?;
    let mut out = String::with_capacity(text.len() + program.len());
    let mut in_main = false;
    let mut execs = 0;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('[') {
            in_main = trimmed.trim_end() == "[Desktop Entry]";
        }
        let (key, value) = match trimmed.split_once('=') {
            Some((key, value)) if !trimmed.starts_with('#') => (key.trim_end(), value.trim_start()),
            _ => ("", ""),
        };
        match key {
            "Exec" => {
                execs += 1;
                out.push_str("Exec=");
                out.push_str(&program);
                out.push_str(exec_args(value)?);
            }
            "TryExec" if in_main => {
                out.push_str("TryExec=");
                out.push_str(&path.replace('\\', "\\\\"));
            }
            "Icon" if in_main => {
                out.push_str("Icon=");
                out.push_str(icon);
            }
            _ => out.push_str(line),
        }
        out.push('\n');
    }
    if execs == 0 {
        return Err("no Exec= line");
    }
    Ok(out)
}

/// What follows the program in an `Exec=` value, its leading space included.
fn exec_args(value: &str) -> Result<&str, &'static str> {
    if let Some(quoted) = value.strip_prefix('"') {
        let mut escaped = false;
        for (at, c) in quoted.char_indices() {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => return Ok(&quoted[at + 1..]),
                _ => {}
            }
        }
        return Err("an Exec= program without its closing quote");
    }
    Ok(value.find([' ', '\t']).map_or("", |at| &value[at..]))
}

/// The `Exec=` program `path`, quoted as the Desktop Entry Specification asks: inside double quotes with `"`,
/// `` ` ``, `$` and `\` escaped, then backslashes doubled for the string value, and `%` doubled for the field codes.
fn exec_quote(path: &str) -> Result<String, &'static str> {
    if path.chars().any(char::is_control) {
        return Err("a control character in the launcher path");
    }
    let mut quoted = String::from("\"");
    for c in path.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    Ok(quoted.replace('\\', "\\\\").replace('%', "%%"))
}

/// Whether `bin` is one of the folders of `path`.
fn on_path(path: Option<&OsStr>, bin: &Path) -> bool {
    path.is_some_and(|path| env::split_paths(path).any(|dir| dir == bin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_lines_point_at_the_launcher() {
        let text = "[Desktop Entry]\nName=Scopewright\nExec=scopewright %U\nTryExec=scopewright\nIcon=scopewright\n\
                    # Exec=commented\n\n[Desktop Action new]\nExec=\"scope wright\" --new-window\nIcon=other\n";
        let entry = desktop_entry(
            text,
            Path::new("/home/a b/.local/bin/scopewright"),
            "tech.vhrd.Scopewright",
        )
        .expect("an entry");
        assert_eq!(
            entry,
            "[Desktop Entry]\nName=Scopewright\nExec=\"/home/a b/.local/bin/scopewright\" %U\n\
             TryExec=/home/a b/.local/bin/scopewright\nIcon=tech.vhrd.Scopewright\n# Exec=commented\n\n\
             [Desktop Action new]\nExec=\"/home/a b/.local/bin/scopewright\" --new-window\nIcon=other\n"
        );
        assert_eq!(
            desktop_entry("[Desktop Entry]\nName=x\n", Path::new("/b"), "i"),
            Err("no Exec= line")
        );
        assert!(desktop_entry("[Desktop Entry]\nExec=\"open\n", Path::new("/b"), "i").is_err());
    }

    #[test]
    fn exec_quoting_follows_the_spec() {
        assert_eq!(exec_quote("/usr/bin/x"), Ok("\"/usr/bin/x\"".to_owned()));
        assert_eq!(
            exec_quote("/h/100%/\"a\"/$b/`c`"),
            Ok(r#""/h/100%%/\\"a\\"/\\$b/\\`c\\`""#.to_owned())
        );
        assert_eq!(
            exec_quote(r"/h/back\slash"),
            Ok(r#""/h/back\\\\slash""#.to_owned())
        );
        assert!(exec_quote("/h/new\nline").is_err());
    }

    #[test]
    fn exec_args_follow_a_quoted_or_bare_program() {
        assert_eq!(exec_args("x %U"), Ok(" %U"));
        assert_eq!(exec_args("x"), Ok(""));
        assert_eq!(exec_args(r#""a \" b" --new"#), Ok(" --new"));
    }

    #[test]
    fn the_launcher_folder_is_looked_up_in_path() {
        let path = OsString::from("/usr/bin:/home/a/.local/bin");
        assert!(on_path(Some(&path), Path::new("/home/a/.local/bin")));
        assert!(!on_path(Some(&path), Path::new("/home/b/.local/bin")));
        assert!(!on_path(None, Path::new("/usr/bin")));
    }
}
