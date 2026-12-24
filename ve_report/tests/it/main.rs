//! Reports written, read back, attacked, saved and sent.
#![expect(
    clippy::disallowed_methods,
    reason = "native tests: files in a temporary folder and a server on threads"
)]

mod format;
mod hostile;
mod saving;
mod seeds;
mod sending;
mod server;
mod zips;
