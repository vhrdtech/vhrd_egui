//! Releases of a native app: what the app's own updater trusts and installs.
//!
//! - [`manifest`]: the signed release manifest of a channel and its check (CHR-47). A manifest names the newest
//!   release, its version and commit, and per target the payload's URL, size and SHA-256. It is accepted only with
//!   a minisign signature by one of two keys the app embeds, for the app's channel, with a serial no lower than the
//!   one seen before, and with a payload no larger than the app allows.
//! - [`unpack`]: the release archive (tar.gz, zip) into an empty folder, only regular files and folders below it,
//!   within caps on entries and bytes (CHR-48).
//!
//! A model crate: no egui, so a command line tool or a test uses it as the app does. Not a web crate: it reads and
//! writes files.

pub mod manifest;
pub mod unpack;
