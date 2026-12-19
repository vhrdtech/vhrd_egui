//! The launcher of an installed native app, and the install's state it reads. Plain `std`, no dependencies.
//!
//! - [`launch`]: the launcher, a [`Launcher`] and a `main` of three lines per app: finds the install from its own
//!   path, picks the release (counting a trial's starts), and starts it: `exec` on Unix, a console hand-off on
//!   Windows.
//! - [`Launched`]: the release's side, what the launcher told it (root, release, trial, the launcher to restart).
//! - [`install`]: an install's root, its `state.toml` (current, good, trial and failed releases, the last fall
//!   back) and each release's `release.toml`, read and changed under a lock by an atomic rename.
//! - [`trial`]: a new release runs on trial until it marks itself good; after `trial_starts_max` starts without
//!   that, a failed self-check or a missing program, the next start runs the last good release.
//!
//! ve_release writes the release folders and re-exports these types; the launcher and ve_release share one
//! reader and writer of the files.

pub mod install;
pub mod launch;
pub mod trial;

mod flat;
mod launched;
mod state;

pub use flat::FlatError;
pub use install::{Install, RELEASE_TOML, StateError};
pub use launch::{LaunchError, Launcher, Mode, Plan};
pub use launched::{Launched, LaunchedError};
pub use state::{Fallback, ReleaseId, ReleaseInfo, SCHEMA, Source, State};
