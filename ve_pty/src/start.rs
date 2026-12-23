//! Starting a program in a PTY.

use std::collections::HashMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use alacritty_terminal::event::WindowSize;
use alacritty_terminal::tty::{self, Options, Shell};

use crate::reader::{self, Pty, Sink};

/// Most cells per row and most rows: Windows counts them in 16 bits with a sign.
const SIDE_MAX: u16 = i16::MAX.unsigned_abs();

/// The size of a PTY in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PtySize {
    /// Cells per row.
    pub columns: u16,
    /// Rows.
    pub rows: u16,
}

impl From<PtySize> for WindowSize {
    fn from(size: PtySize) -> Self {
        Self {
            num_lines: size.rows.clamp(1, SIDE_MAX),
            num_cols: size.columns.clamp(1, SIDE_MAX),
            // no program behind a cell grid needs the pixels; 0 would say that pictures are possible
            cell_width: 1,
            cell_height: 1,
        }
    }
}

/// What to start.
#[derive(Clone, PartialEq, Eq)]
pub struct Start {
    /// The program: a path, or a name found in `PATH`.
    pub program: String,
    /// Its arguments, each as the program gets it.
    pub args: Vec<String>,
    /// Variables beside those of this process; one of the same name goes before it.
    pub env: HashMap<String, String>,
    /// The folder it starts in; `None` for this process's own.
    pub folder: Option<PathBuf>,
    /// The size at the start.
    pub size: PtySize,
}

impl fmt::Debug for Start {
    /// Names the variables without their values, which may be secret.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Start")
            .field("program", &self.program)
            .field("args", &self.args)
            .field("env", &self.env.keys())
            .field("folder", &self.folder)
            .field("size", &self.size)
            .finish()
    }
}

impl Start {
    /// `program` without arguments, in this process's folder.
    pub fn new(program: impl Into<String>, size: PtySize) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            env: HashMap::new(),
            folder: None,
            size,
        }
    }
}

/// Why a program did not start.
#[derive(Debug)]
#[non_exhaustive]
pub enum StartError {
    /// The folder is not there, is no folder or may not be entered.
    NoFolder(PathBuf),
    /// A `conpty.dll` in `PATH`, outside the app's own folder, would be loaded in place of the system's (Windows).
    ForeignConpty(PathBuf),
    /// The system refused the PTY or the program.
    System(io::Error),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFolder(folder) => write!(
                f,
                "{} is not a folder that can be entered",
                folder.display()
            ),
            Self::ForeignConpty(file) => write!(
                f,
                "{} would run in place of the system's console host; remove it from PATH",
                file.display()
            ),
            Self::System(_) => write!(f, "the program did not start"),
        }
    }
}

impl std::error::Error for StartError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::System(cause) => Some(cause),
            Self::NoFolder(_) | Self::ForeignConpty(_) => None,
        }
    }
}

/// The first `conpty.dll` that the system would load from outside `own`, the app's folder. One in `own` goes before all
/// others, so then there is none.
fn foreign_conpty(
    own: Option<&Path>,
    others: impl IntoIterator<Item = PathBuf>,
    is_file: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    const NAME: &str = "conpty.dll";
    if own.is_some_and(|own| is_file(&own.join(NAME))) {
        return None;
    }
    let mut files = others.into_iter().map(|folder| folder.join(NAME));
    files.find(|file| is_file(file))
}

/// Refuses a `conpty.dll` from the current folder or `PATH`: alacritty_terminal loads the first one the system finds.
fn check_conpty() -> Result<(), StartError> {
    let app = std::env::current_exe().ok();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let others = std::env::current_dir()
        .into_iter()
        .chain(std::env::split_paths(&path));
    let own = app.as_deref().and_then(Path::parent);
    match foreign_conpty(own, others, Path::is_file) {
        Some(file) => Err(StartError::ForeignConpty(file)),
        None => Ok(()),
    }
}

/// `env` with what the program should know of its terminal. Where names have no case (Windows) they become upper case:
/// alacritty_terminal writes a variable given in two cases to the log, value and all.
fn terminal_env(env: HashMap<String, String>, has_case: bool) -> HashMap<String, String> {
    let mut env: HashMap<_, _> = if has_case {
        env
    } else {
        let upper = |(name, value): (String, String)| (name.to_uppercase(), value);
        env.into_iter().map(upper).collect()
    };
    for (name, value) in [("TERM", "xterm-256color"), ("COLORTERM", "truecolor")] {
        env.entry(name.to_owned())
            .or_insert_with(|| value.to_owned());
    }
    env
}

/// `program` as the first word of a Windows command line. Without the quotes `C:\Program Files\a.exe` would start
/// `C:\Program.exe` where there is one.
fn quoted(program: &str) -> String {
    if program.contains([' ', '\t']) && !program.starts_with('"') {
        format!("\"{program}\"")
    } else {
        program.to_owned()
    }
}

/// Starts a program in a PTY; `sink` gets its output on the PTY's thread. The program sees `TERM=xterm-256color` and
/// `COLORTERM=truecolor` unless `start` says otherwise.
///
/// # Errors
/// When the folder is missing or may not be entered, the system refuses the PTY or the program, or a `conpty.dll` from
/// outside the app's folder would run (Windows).
pub fn start(start: Start, sink: impl Sink) -> Result<Pty, StartError> {
    // The dot asks for the right to enter it, too; a program that cannot would start in this process's folder.
    let is_open = |folder: &PathBuf| folder.join(".").is_dir();
    if let Some(folder) = start.folder.as_ref().filter(|folder| !is_open(folder)) {
        return Err(StartError::NoFolder(folder.clone()));
    }
    if cfg!(windows) {
        check_conpty()?;
    }
    let program = if cfg!(windows) {
        quoted(&start.program)
    } else {
        start.program
    };
    let options = Options {
        shell: Some(Shell::new(program, start.args)),
        working_directory: start.folder,
        drain_on_exit: true,
        env: terminal_env(start.env, !cfg!(windows)),
        #[cfg(windows)]
        escape_args: true,
    };
    let size = start.size.into();
    reader::run(move || tty::new(&options, size, 0), sink).map_err(StartError::System)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn a_foreign_conpty_is_named() {
        let planted = Path::new("tools").join("conpty.dll");
        let is_file = |file: &Path| file == planted;
        let found = foreign_conpty(Some(Path::new("app")), folders(&["bin", "tools"]), is_file);
        assert_eq!(found.as_ref(), Some(&planted));
        let error = StartError::ForeignConpty(planted.clone()).to_string();
        assert!(error.contains(&planted.display().to_string()), "{error}");
        let found = foreign_conpty(Some(Path::new("app")), folders(&["bin"]), is_file);
        assert_eq!(found, None);
    }

    #[test]
    fn the_apps_own_conpty_goes_first() {
        let found = foreign_conpty(Some(Path::new("app")), folders(&["tools"]), |_| true);
        assert_eq!(found, None);
        let found = foreign_conpty(None, folders(&["tools"]), |_| true);
        assert_eq!(found, Some(Path::new("tools").join("conpty.dll")));
    }

    #[test]
    fn a_variable_of_the_app_goes_before_the_terminals() {
        let given = HashMap::from([("Term".to_owned(), "dumb".to_owned())]);
        let env = terminal_env(given.clone(), false);
        assert_eq!(env.get("TERM").map(String::as_str), Some("dumb"));
        assert_eq!(env.len(), 2);
        let env = terminal_env(given, true);
        assert_eq!(env.get("TERM").map(String::as_str), Some("xterm-256color"));
        assert_eq!(env.len(), 3);
    }

    #[test]
    fn a_program_with_a_space_in_its_path_is_quoted() {
        assert_eq!(
            quoted(r"C:\Program Files\a.exe"),
            "\"C:\\Program Files\\a.exe\""
        );
        assert_eq!(quoted("\"C:\\a b.exe\""), "\"C:\\a b.exe\"");
        assert_eq!(quoted("cmd.exe"), "cmd.exe");
    }

    #[test]
    fn no_size_is_too_small_or_too_large() {
        let size = WindowSize::from(PtySize {
            columns: 0,
            rows: u16::MAX,
        });
        assert_eq!((size.num_cols, size.num_lines), (1, SIDE_MAX));
    }

    #[test]
    fn debug_hides_the_values_of_variables() {
        let size = PtySize {
            columns: 80,
            rows: 24,
        };
        let mut start = Start::new("agent", size);
        start.env.insert("TOKEN".to_owned(), "secret".to_owned());
        let text = format!("{start:?}");
        assert!(text.contains("TOKEN"), "{text}");
        assert!(!text.contains("secret"), "{text}");
    }
}
