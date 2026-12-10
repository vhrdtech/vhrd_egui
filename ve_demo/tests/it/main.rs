//! Headless UI tests of the demo's pages through egui_kittest, each driven like a person. They test the crates
//! the pages show off: ve_bits, ve_frame, ve_graph, ve_settle (with ve_frame's widgets), ve_spacemouse's pie menu.
//! `cli.rs` runs the binary for its command line.
//!
//! After an intended visual change: `UPDATE_SNAPSHOTS=1 cargo test -p ve_demo --test it` and commit the PNGs under
//! `tests/snapshots/`.

mod bits;
mod cli;
mod frame;
mod frame_motion;
mod glow;
mod graph;
mod motion;
mod pie;
mod settle;
mod shell;
