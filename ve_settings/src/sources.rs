//! [`Sources`]: where the layers come from; [`WriteError`]: why a change was not saved.

use std::ffi::OsString;
use std::fmt;
use std::path::Path;

use vc_settings::{Files, Layer, Layers, SaveError, Settings, Tool};

/// Why no setting can be changed, where there is no user file.
pub const NO_USER_FILE: &str = if cfg!(target_arch = "wasm32") {
    "The web build keeps no settings file"
} else {
    "There is no settings file to write: HOME and XDG_CONFIG_HOME are not set"
};

/// The flag a `--set KEY=VALUE` came from, as an origin names it: "flag --set".
const SET_FLAG: &str = "--set";

/// Where the settings come from: the files, the `TOOL_*` variables and the `--set KEY=VALUE` flags.
#[derive(Debug, Clone, Default)]
pub struct Sources {
    files: Files,
    /// The variable of each setting that was set, read once at the start.
    vars: Vec<(String, OsString)>,
    /// Each `--set`, as key and text.
    sets: Vec<(String, String)>,
}

impl Sources {
    /// The `files` of `tool`, the variables of its settings as `env` gives them, and `sets`, one per `--set`.
    pub fn new<T: Settings>(
        tool: &Tool<T>,
        files: Files,
        env: impl Fn(&str) -> Option<OsString>,
        sets: Vec<(String, String)>,
    ) -> Self {
        let vars = tool
            .keys()
            .into_iter()
            .filter_map(|key| env(&key.env).map(|value| (key.env, value)))
            .collect();
        Self { files, vars, sets }
    }

    /// The layers of `tool` from these sources, the later over the earlier.
    pub fn layers<'t, T: Settings>(&self, tool: &'t Tool<T>) -> Layers<'t, T> {
        let var = |name: &str| {
            self.vars
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, value)| value.clone())
        };
        let layers = tool.layers().files(&self.files).env(var);
        self.sets.iter().fold(layers, |layers, (key, text)| {
            layers.flag_text(key, SET_FLAG, text)
        })
    }

    /// The user's file, which a change is written to; none without a home folder, and on the web.
    pub fn user_file(&self) -> Option<&Path> {
        self.files.path(Layer::User)
    }
}

/// Why a change of a setting was not saved.
#[derive(Debug)]
pub enum WriteError {
    /// There is no user file to write to.
    NoUserFile,
    /// The change is not one the setting takes, or the file could not be read or written.
    Save(SaveError),
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoUserFile => f.write_str(NO_USER_FILE),
            Self::Save(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for WriteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NoUserFile => None,
            Self::Save(error) => Some(error),
        }
    }
}
