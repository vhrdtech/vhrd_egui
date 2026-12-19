//! Releases of a native app: what the app's own updater trusts and installs.
//!
//! - [`manifest`]: the signed release manifest of a channel and its check (CHR-47). A manifest names the newest
//!   release, its version and commit, and per target the payload's URL, size and SHA-256. It is accepted only with
//!   a minisign signature by one of two keys the app embeds, for the app's channel, with a serial no lower than the
//!   one seen before, and with a payload no larger than the app allows.
//! - [`unpack`]: the release archive (tar.gz, zip) into an empty folder, only regular files and folders below it,
//!   within caps on entries and bytes (CHR-48).
//! - [`layout`]: the kept release folders, each written once, and `state.toml`, which names the current, good and
//!   trial release and changes by an atomic rename; switch and prune (CHR-48). The state's reader and writer are
//!   ve_launch's, shared with the launcher.
//! - [`trial`]: a new release runs on trial until it marks itself good; one that fails goes back to the last good
//!   release (CHR-48). Re-exported from ve_launch, whose launcher counts the starts.
//! - [`view`]: what an update bar shows of an install and how it acts on it, the [`view::Releases`] trait; any
//!   installer implements it, the update bar (`ve_update`) draws it.
//! - [`install`] (Linux): the launcher, desktop entry and icon placed in a person's home, and their removal with
//!   the releases; settings and data stay (CHR-48).
//!
//! A model crate: no egui, so a command line tool or a test uses it as the app does. Not a web crate: it reads and
//! writes files.

#[cfg(target_os = "linux")]
pub mod install;
pub mod layout;
pub mod manifest;
pub mod unpack;
pub mod view;

pub use ve_launch::trial;
