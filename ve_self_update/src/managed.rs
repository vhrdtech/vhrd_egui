//! [`SelfManaged`]: the update bar's source for an app that installs and updates itself, and how an app tells
//! whether it does ([`detect`]).

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::thread;

use ve_release::layout::{Layout, ReleaseId};
use ve_release::manifest::{Attached, Keys};
use ve_release::unpack::Limits;
use ve_release::view::{Releases, Running, View};

use crate::settings::Settings;
use crate::worker::{Command, Event, Shared, Worker};

/// The folder of kept releases under an install's root, as `ve_release::layout` names it.
const RELEASES: &str = "releases";

/// Most commands waiting for the updater's thread; a click past that is dropped and says so.
const COMMANDS_MAX: usize = 16;

/// The target triple this crate was built for, as manifests list payloads: `x86_64-unknown-linux-gnu`.
pub const TARGET: &str = env!("VE_SELF_UPDATE_TARGET");

/// What an app does with the texts attached to a manifest ([`Attached`]).
///
/// It is called after each check, once per manifest read, whether or not the manifest names a newer release: after the
/// signature, the app, the channel and the serial were accepted and the serial was recorded. A manifest without a text
/// gives an empty [`Attached`]. A refused manifest, and a check that failed on another one, give nothing. It runs on
/// the check's thread, so it may take its time.
#[derive(Clone)]
pub struct OnAttached(Arc<dyn Fn(&Attached) + Send + Sync>);

impl OnAttached {
    /// Calls `take` with the texts.
    pub fn new(take: impl Fn(&Attached) + Send + Sync + 'static) -> Self {
        Self(Arc::new(take))
    }

    pub(crate) fn tell(&self, attached: &Attached) {
        (self.0)(attached);
    }
}

impl fmt::Debug for OnAttached {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OnAttached")
    }
}

/// What the updater needs to know of its app.
#[derive(Clone, Debug)]
pub struct Config {
    /// The app's name as its manifests give it.
    pub app: String,
    /// The program file in each release folder, with `.exe` on Windows.
    pub program: String,
    /// The program this process runs, as `std::env::current_exe()` gives it.
    pub exe: PathBuf,
    /// Where the manifests are: `URL/CHANNEL.json` and `URL/CHANNEL.json.minisig`. HTTPS, or plain HTTP to the
    /// own machine only.
    pub manifests_url: String,
    /// The release key and the backup key; `None`: a build without them, which never checks for updates but
    /// still lists, switches and ends trials of the kept releases.
    pub keys: Option<Keys>,
    /// Told the texts attached to each manifest a check accepted: `None`, nobody.
    pub attached: Option<OnAttached>,
    /// The app's target triple, usually [`TARGET`].
    pub target: String,
    /// What Restart starts: the launcher; `None`: the installed release's program.
    pub launcher: Option<PathBuf>,
    /// The launcher's file in each release folder. A release that proved itself puts it in place of
    /// [`launcher`](Self::launcher) where that lies in the install's root (Windows); `None`: never.
    pub launcher_file: Option<String>,
    /// The limits of a release archive's unpack.
    pub unpack: Limits,
    /// Set when a distribution's package installed the app: updates come from its package manager, in these
    /// words, and the updater stays off.
    pub packaged: Option<String>,
    /// Where an update places the new release's launcher, desktop entry and icon; `None`: nowhere.
    #[cfg(target_os = "linux")]
    pub place: Option<Place>,
}

/// The files an update places in the home on Linux, as [`ve_release::install::place`] does at the install.
#[cfg(target_os = "linux")]
#[derive(Clone, Debug)]
pub struct Place {
    /// The home.
    pub home: ve_release::install::Home,
    /// The launcher's name on `PATH`.
    pub name: String,
    /// The launcher file in each release.
    pub launcher: String,
    /// The `.desktop` file in each release.
    pub desktop: String,
    /// The SVG icon file in each release, if it ships one.
    pub icon: Option<String>,
    /// The desktop entry's id.
    pub desktop_id: String,
    /// The program file in each release.
    pub program: String,
}

#[cfg(target_os = "linux")]
impl Place {
    /// The app's names as the install takes them.
    pub(crate) fn app(&self) -> ve_release::install::App<'_> {
        ve_release::install::App {
            name: &self.name,
            program: &self.program,
            launcher: &self.launcher,
            desktop: &self.desktop,
            icon: self.icon.as_deref(),
            desktop_id: &self.desktop_id,
        }
    }
}

/// What the worker keeps of the config.
pub(crate) struct Source {
    pub(crate) app: String,
    pub(crate) manifests_url: String,
    pub(crate) keys: Option<Keys>,
    pub(crate) attached: Option<OnAttached>,
    pub(crate) target: String,
    pub(crate) unpack: Limits,
    /// The launcher that runs and its file in each release.
    pub(crate) launcher: Option<(PathBuf, String)>,
    #[cfg(target_os = "linux")]
    pub(crate) place: Option<Place>,
}

/// Who manages the program a process runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Install {
    /// A release folder of an install: `ROOT/releases/ID/PROGRAM`.
    Managed {
        /// The install.
        layout: Layout,
        /// The release that runs.
        running: ReleaseId,
    },
    /// Anything else, such as a development build, in words.
    Unmanaged(String),
}

/// Who manages `exe`, by its path alone: a release folder of an install, `ROOT/releases/ID/PROGRAM`, or not.
/// The updater checks the install's state file on its own thread.
pub fn detect(exe: &Path, program: &str) -> Install {
    let unmanaged = || {
        Install::Unmanaged(format!(
            "A development build ({}): not installed by its installer, so it does not update itself.",
            exe.display()
        ))
    };
    let Some(name) = exe.file_name() else {
        return unmanaged();
    };
    let Some(folder) = exe.parent() else {
        return unmanaged();
    };
    let Some(releases) = folder.parent() else {
        return unmanaged();
    };
    let Some(root) = releases.parent() else {
        return unmanaged();
    };
    let id = folder
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| ReleaseId::new(n).ok());
    match id {
        Some(running) if name == program && releases.file_name() == Some(RELEASES.as_ref()) => {
            Install::Managed {
                layout: Layout::new(root, program),
                running,
            }
        }
        _ => unmanaged(),
    }
}

/// The update bar's source for an app that installs and updates itself, with its updater on a thread of its own.
///
/// - Checks at the start (after `start_delay`) and every `check_interval`, and when a person asks; with mode
///   `download` it downloads, verifies, unpacks and switches to a newer release, which Restart then runs.
/// - Every file and network step runs on the updater's threads. The UI only reads the last [`View`] and sends
///   commands without waiting, so no network, a slow link or a hanging server never delays or blocks the app.
/// - A switch takes effect at once, also while a download runs. One to an older release holds: newer releases are
///   still downloaded, but wait for a switch or [`Releases::follow`], across restarts too.
/// - A download that broke off or was stopped goes on where it was, after a restart too.
/// - Dropping it stops the threads at their next look and never waits for them: a quit needs no question.
pub struct SelfManaged {
    shared: Arc<Shared>,
    commands: Option<SyncSender<Event>>,
    layout: Option<Layout>,
    launcher: Option<PathBuf>,
}

impl SelfManaged {
    /// Starts the updater for the process `config` describes. `notify` is called from the updater's thread after
    /// each change of the view, such as to ask for a repaint.
    pub fn start(
        config: Config,
        settings: Settings,
        notify: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let install = match &config.packaged {
            Some(words) => Install::Unmanaged(words.clone()),
            None => detect(&config.exe, &config.program),
        };
        let (layout, running) = match install {
            Install::Managed { layout, running } => (layout, running),
            Install::Unmanaged(why) => {
                return Self {
                    shared: Arc::new(Shared::new(
                        View {
                            running: Running::Other(why),
                            ..View::default()
                        },
                        Box::new(notify),
                    )),
                    commands: None,
                    layout: None,
                    launcher: config.launcher,
                };
            }
        };
        let first = View {
            running: Running::Release(running.as_str().to_owned()),
            ..View::default()
        };
        let shared = Arc::new(Shared::new(first, Box::new(notify)));
        let source = Source {
            app: config.app,
            manifests_url: config.manifests_url,
            keys: config.keys,
            attached: config.attached,
            target: config.target,
            unpack: config.unpack,
            launcher: config.launcher.clone().zip(config.launcher_file),
            #[cfg(target_os = "linux")]
            place: config.place,
        };
        let (tx, rx) = sync_channel(COMMANDS_MAX);
        let worker = Worker::new(
            layout.clone(),
            running,
            source,
            settings,
            Arc::clone(&shared),
            tx.clone(),
        );
        let spawned = thread::Builder::new()
            .name("ve_self_update".to_owned())
            .spawn(move || worker.run(&rx));
        let commands = match spawned {
            Ok(_) => Some(tx),
            Err(e) => {
                shared.edit(|v| v.problem = Some(format!("The updater could not start: {e}")));
                None
            }
        };
        Self {
            shared,
            commands,
            layout: Some(layout),
            launcher: config.launcher,
        }
    }

    /// Marks the running release good, once its window has drawn and its self-check passed: it ends its trial.
    pub fn mark_good(&self) {
        self.send(Command::MarkGood);
    }

    /// Fails the running release's trial because its self-check failed: the next start runs the last good release.
    pub fn fail(&self, why: &str) {
        self.send(Command::Fail(why.to_owned()));
    }

    /// Takes new settings. Off ends a check and a download, another channel ends them and checks that one, and what
    /// arrived is kept; the rest applies from the next check or try on.
    pub fn set_settings(&self, settings: Settings) {
        self.send(Command::Settings(Box::new(settings)));
    }

    fn send(&self, command: Command) {
        let Some(tx) = &self.commands else {
            return;
        };
        match tx.try_send(Event::Ask(command)) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => self.shared.edit(|v| {
                v.problem = Some("The updater is busy; try again in a moment.".to_owned());
            }),
            Err(TrySendError::Disconnected(_)) => self.shared.edit(|v| {
                v.problem = Some("The updater has stopped.".to_owned());
            }),
        }
    }
}

impl Drop for SelfManaged {
    fn drop(&mut self) {
        self.shared
            .stop
            .store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(tx) = &self.commands {
            // wakes the thread; a full channel keeps it awake as it is, and it looks at the flag each time
            tx.try_send(Event::Quit).ok();
        }
    }
}

impl Releases for SelfManaged {
    fn view(&self) -> Arc<View> {
        self.shared.view()
    }

    fn switch(&self, id: &str) {
        self.send(Command::Switch(id.to_owned()));
    }

    fn program(&self) -> Result<PathBuf, String> {
        if let Some(launcher) = &self.launcher {
            return Ok(launcher.clone());
        }
        let layout = self
            .layout
            .as_ref()
            .ok_or_else(|| "This build was not installed by its installer.".to_owned())?;
        let installed = self
            .view()
            .installed
            .clone()
            .ok_or_else(|| "No release is installed.".to_owned())?;
        let id = ReleaseId::new(&installed).map_err(|bad| format!("{bad:?} is no release id"))?;
        Ok(layout.program(&id))
    }

    fn check(&self) {
        self.send(Command::Check { manual: true });
    }

    fn download(&self) {
        self.send(Command::Download);
    }

    fn pause(&self) {
        self.send(Command::Pause);
    }

    fn follow(&self) {
        self.send(Command::Follow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_folder_of_an_install_is_managed_and_anything_else_not() {
        let exe = Path::new("/home/a/.local/lib/app/releases/0.28.0-ef34aa1/app");
        assert_eq!(
            detect(exe, "app"),
            Install::Managed {
                layout: Layout::new("/home/a/.local/lib/app", "app"),
                running: ReleaseId::new("0.28.0-ef34aa1").expect("an id"),
            }
        );
        for (exe, program) in [
            ("/home/a/git/app/target/debug/app", "app"),
            (
                "/home/a/.local/lib/app/releases/0.28.0-ef34aa1/other",
                "app",
            ),
            ("/home/a/.local/lib/app/kept/0.28.0-ef34aa1/app", "app"),
            ("/home/a/.local/lib/app/releases/.staging-1/app", "app"),
            ("/app", "app"),
        ] {
            assert!(
                matches!(detect(Path::new(exe), program), Install::Unmanaged(_)),
                "{exe}"
            );
        }
    }
}
