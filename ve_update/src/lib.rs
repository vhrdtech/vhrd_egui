//! The update bar of a native app (CHR-9).
//!
//! An installer may put a new release of the app in place while the old process keeps running, and keep older
//! releases for a way back. This crate shows that in the app's title or status bar and acts on it:
//!
//! - [`UpdateBar`]: "New version installed: 0.4.2 (a1b2c3d, 2 h ago) · Restart" when the installed release is not
//!   the running one, the running version otherwise; its menu lists every kept release with "Switch to this one",
//!   disabled with the reason where the installer would refuse. Restart asks first while the app says it is busy.
//! - [`UpdateBadge`]: the same in the top bar's build badge (`ve_theme::topbar::TopBar::badge_extra`, CHR-60): the
//!   channel after the version, a mark once a newer release is installed, the progress and Restart beside the badge,
//!   the kept releases and the check first in its menu.
//! - [`Releases`]: where the bar's data comes from. The app's installer implements it (which release runs, which is
//!   installed, which are kept, how to switch); the crate knows no installer.
//! - [`Relaunch`]: the restart itself. The bar asks for it and closes the window; after `ve_native::run_native`
//!   returns, `main` returns [`Relaunch::finish`]'s code. Under a watching launcher ([`Watcher`]) that code asks
//!   the launcher for the restart; otherwise `finish` starts the installed program with the same arguments (on Unix
//!   in the same process, so its pid and parent stay). [`Placement`] carries the window's size and position over
//!   where the platform lets the app set them.
//!
//! - [`CrashNotice`]: the last run closed unexpectedly, as the launcher noted it: shown once, first in the bar, with
//!   the note and a way to reopen what was open.
//!
//! Not a web crate: it starts processes and reads files.

mod badge;
mod bar;
mod crash;
mod progress;
mod relaunch;

pub use badge::{UPDATES, UpdateBadge};
pub use bar::{CHECK, DOWNLOAD, RESTART, SWITCH, UpdateBar};
pub use crash::{CRASH_NOTE, CrashNotice, DISMISS, REOPEN, REPORT};
pub use progress::{DOWNLOAD_NOW, FOLLOW, PAUSE, RESUME, SWITCH_NEWEST, TRY_NOW};
pub use relaunch::{Placement, PlacementStore, Planned, Relaunch, Watcher};
pub use ve_release::manifest::Channel;
pub use ve_release::view::{
    Fate, Line, Newest, Release, Releases, Running, Tone, UpdateState, Updates, View,
};
