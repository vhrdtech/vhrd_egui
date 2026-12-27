//! ve_release's integration tests, in scratch folders only.

mod archives;
#[cfg(target_os = "linux")]
mod install;
mod layout;
mod manifest;
mod nightly;
mod seeds;
mod support;
mod unpack;
