//! Starting a program in a PTY.

use std::collections::HashMap;
use std::fmt;
use std::io;
use std::path::PathBuf;

use alacritty_terminal::event::WindowSize;
use alacritty_terminal::tty::{self, Options, Shell};

use crate::reader::{self, Pty, Sink};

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
            num_lines: size.rows.max(1),
            num_cols: size.columns.max(1),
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
    /// The folder is not there or is no folder.
    NoFolder(PathBuf),
    /// A `conpty.dll` in `PATH`, outside the app's own folder, would be loaded in place of the system's (Windows).
    ForeignConpty(PathBuf),
    /// The system refused the PTY or the program.
    System(io::Error),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFolder(folder) => write!(f, "{} is not a folder", folder.display()),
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

/// Starts a program in a PTY; `sink` gets its output on the PTY's thread. The program sees `TERM=xterm-256color` and
/// `COLORTERM=truecolor` unless `start` says otherwise.
///
/// # Errors
/// When the folder is missing, or the system refuses the PTY or the program.
// TODO(TERM-5): refuse a foreign conpty.dll on Windows.
pub fn start(start: Start, sink: impl Sink) -> Result<Pty, StartError> {
    if let Some(folder) = start.folder.as_ref().filter(|folder| !folder.is_dir()) {
        return Err(StartError::NoFolder(folder.clone()));
    }
    let mut env = start.env;
    for (name, value) in [("TERM", "xterm-256color"), ("COLORTERM", "truecolor")] {
        env.entry(name.to_owned())
            .or_insert_with(|| value.to_owned());
    }
    let options = Options {
        shell: Some(Shell::new(start.program, start.args)),
        working_directory: start.folder,
        drain_on_exit: true,
        env,
        #[cfg(windows)]
        escape_args: true,
    };
    let pty = tty::new(&options, start.size.into(), 0).map_err(StartError::System)?;
    reader::run(pty, sink).map_err(StartError::System)
}
