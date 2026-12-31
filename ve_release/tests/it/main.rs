//! ve_release's integration tests, in scratch folders only.

mod archives;
mod attached;
/// The manifest reader of commit f6072e24, word for word, from before a manifest carried texts (CHR-74): apps out there
/// have it, and a new manifest must still pass it.
#[expect(dead_code, unused_imports, reason = "a frozen copy of a whole module")]
mod before;
#[cfg(target_os = "linux")]
mod install;
mod layout;
mod manifest;
mod nightly;
mod seeds;
mod support;
mod unpack;
