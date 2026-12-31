//! `ve-release sign` run as the owner runs it, against the fake `gh`, with throwaway keys in scratch folders.

mod attach;
mod downloads;
mod drift;
mod harness;
mod refuses;
mod signs;
#[cfg(unix)]
mod site;
#[cfg(unix)]
mod typed;
#[cfg(unix)]
mod web;
