//! The background updater of a native app that installs itself (CHR-51), and the update bar's source for it.
//!
//! [`SelfManaged`] runs the updater on a thread of its own and implements [`ve_release::view::Releases`], so
//! `ve_update::UpdateBar` shows its states: checking (after a check a person asked for), a newer release
//! available, downloading with progress, verifying, failed, and Restart once a newer release is installed.
//!
//! - **When:** `start_delay` after the start, then every `check_interval`, and when a person asks. With
//!   [`Mode::Download`] a newer release is downloaded and installed at once, with [`Mode::Notify`] on a click,
//!   with [`Mode::Off`] never.
//! - **What a check sends:** one GET of `CHANNEL.json` and its signature per channel read (beta reads stable too).
//!   No id, no version, nothing else.
//! - **Trust:** the manifest passes [`ve_release::manifest::check`] (signature, app, channel, serial, size); the
//!   serial per channel is kept in `ROOT/updates.json`, so a replayed older manifest is refused across restarts.
//!   The download goes through [`ve_release::manifest::PayloadCheck`] chunk by chunk: a byte past the announced
//!   size, a short body or another SHA-256 stops it. Only then is it unpacked into a new release folder and
//!   switched to; it starts on trial.
//! - **Resumed:** a download that broke off or was stopped keeps its part file in `ROOT/downloads/`, named after the
//!   release, size and SHA-256. The kept bytes go through the payload check again and only the rest is asked for; a
//!   server that gives no exact rest, or bytes that do not add up, begin it again.
//! - **A person's choice wins:** a switch to an older release is kept in `ROOT/choice.json`; newer releases are then
//!   added and offered, never switched to, until the person switches to the newest or follows updates again.
//! - **Nightly:** an app that embeds a nightly key has a third channel, whose updates are nightlies only. A person's
//!   choice of the channel moves the install there or back, also to a release that semver orders lower; no update
//!   does, and neither do settings that did not read or that no file holds ([`ChannelFrom`]). A nightly installed by hand
//!   follows nightlies until a person chooses another channel. The highest serial of each key seen there is kept in
//!   `ROOT/updates-nightly.json`, so a new key counts anew.
//! - **Never in the way:** every file and network step runs on the updater's threads, with connect, manifest and
//!   stall timeouts. The UI reads the last [`View`](ve_release::view::View) and sends commands without waiting.
//!   Nothing of a failed check or download changes what runs or what is installed.
//! - **Texts for the app:** a manifest may carry a few ([`Attached`](ve_release::manifest::Attached)). [`Config::attached`]
//!   gets those of every manifest a check accepted, so an app needs no request of its own for them.
//! - **No keys, no checks:** an app built without its release keys ([`Config::keys`] `None`) never checks; the bar
//!   says why, and the kept releases still switch.
//! - **Who manages the install:** [`detect`] tells by the program's path. A development build or a distribution's
//!   package ([`Config::packaged`]) gets a bar with its version only.
//!
//! HTTPS goes through rustls with ring's crypto and the Mozilla roots compiled in; plain HTTP only to the own
//! machine, for tests and local mirrors.
//!
//! ```no_run
//! # fn demo(keys: Option<ve_release::manifest::Keys>, settings: ve_self_update::Settings) -> std::io::Result<()> {
//! use ve_self_update::{Config, SelfManaged, TARGET};
//! let config = Config {
//!     app: "scopewright".to_owned(),
//!     program: "scopewright-app".to_owned(),
//!     exe: std::env::current_exe()?,
//!     manifests_url: "https://github.com/romixlab/scopewright/releases/download/manifest".to_owned(),
//!     keys, // None: built without its release keys, so it never checks
//!     attached: None,
//!     target: TARGET.to_owned(),
//!     launcher: None,
//!     launcher_file: None,
//!     unpack: ve_release::unpack::Limits::default(),
//!     packaged: option_env!("SW_UPDATE_EXPLANATION").map(str::to_owned),
//!     #[cfg(target_os = "linux")]
//!     place: None,
//! };
//! let releases = SelfManaged::start(config, settings, || { /* repainter.repaint(), a ve_basics::Repainter */ });
//! // each frame: UpdateBar::new(&releases, &relaunch).show(ui);
//! // once the window has drawn and the self-check passed:
//! releases.mark_good();
//! # Ok(()) }
//! ```

mod choice;
mod fetch;
mod managed;
mod pace;
mod record;
mod schedule;
mod settings;
mod stored;
mod worker;

pub use fetch::{DownloadError, FetchError};
#[cfg(target_os = "linux")]
pub use managed::Place;
pub use managed::{Config, Install, OnAttached, SelfManaged, TARGET, detect};
pub use settings::{ChannelFrom, Hours, Mib, Mode, Secs, Settings};
pub use stored::RecordError;
pub use worker::UpdateError;
