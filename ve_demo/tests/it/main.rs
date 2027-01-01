//! Headless UI tests of the demo's pages through egui_kittest, each driven like a person. They test the crates
//! the pages show off: ve_basics' calls, ve_bits, ve_board_ui, ve_chart_ui, ve_diagram, ve_frame, ve_graph, ve_settle (with ve_frame's widgets),
//! ve_spacemouse's pie menu and the puck the pages share. `host.rs` puts the whole app into the harness.
//! `cli.rs` runs the binary for its command line.
//!
//! After an intended visual change: `UPDATE_SNAPSHOTS=1 cargo test -p ve_demo --test it` and commit the PNGs under
//! `tests/snapshots/`.

mod app;
mod bits;
mod board;
mod board_inline;
mod calls;
mod chart;
mod chart_axes;
mod chart_hands;
mod cli;
mod device;
mod diagram;
mod frame;
mod frame_motion;
mod glow;
mod graph;
mod host;
mod i18n;
mod menus;
mod motion;
mod parts;
mod pie;
mod report;
mod settle;
mod shell;
mod spacemouse;
mod style_book;
mod terminal;
mod tiles;

/// Held by every test that switches ve_i18n's language or reads a translated text: the language is one for the
/// process, and `cargo test` runs the tests on threads of one process.
static LANGUAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());
