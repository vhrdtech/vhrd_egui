//! The launcher of an installed native app, and the install's state it reads. Plain `std`, no dependencies.
//!
//! - [`install`]: an install's root, its `state.toml` (current, good, trial, failed releases; the last manifest
//!   serial) and each release's `release.toml`, read and changed under a lock by an atomic rename.
//! - [`trial`]: a new release runs on trial until it marks itself good; after `trial_starts_max` starts without
//!   that, a failed self-check or a missing program, the next start runs the last good release.
//!
//! ve_release writes the release folders and re-exports these types; the launcher and ve_release share one
//! reader and writer of the files.

pub mod install;
pub mod trial;

mod flat;
mod state;

pub use flat::FlatError;
pub use install::{Install, RELEASE_TOML, StateError};
pub use state::{Fallback, ReleaseId, ReleaseInfo, SCHEMA, Source, State};
