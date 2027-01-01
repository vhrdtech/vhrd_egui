//! Typed layered settings on the settings panel (CHR-35): the rows of [`ve_theme::settings`] made from
//! [`vc_settings`]' entries, never written by hand per setting.
//!
//! `vc_settings` declares the settings as one serde type with a schema, and merges its layers: the defaults, the
//! system, user and project files, the `TOOL_*` variables and the flags, the later over the earlier, with the
//! origin of every value. This crate shows them:
//!
//! - [`Sources`]: where the layers come from, the files, the variables read once at the start and the
//!   `--set KEY=VALUE` flags; read again after each change.
//! - [`Layered`]: the settings in use and what was wrong on the way. [`Layered::category`] and
//!   [`Layered::rows`] declare a row per setting of a section: its value, its origin, its problem, Reset where the
//!   user's file sets it, and why it cannot change here where a later layer decides it. A yes or no is a
//!   [`Switch`](ve_theme::props::Switch), one of a few texts is a row of buttons
//!   ([`Segments`](ve_theme::segments::Segments)) with the doc line of each on hover; the rest is a [`TextField`](ve_theme::props::TextField), whose text is
//!   read as its variable's is (`8080`, `true`, `["a", "b"]`).
//! - A change goes into the user's file, which keeps its comments, and the layers load again. A change the setting
//!   does not take stays in its field as a draft and comes back from [`Layered::take_failed`] as a
//!   [`WriteError`], for the app's bottom bar.
//! - A second value of a setting, kept by the app outside these layers, shows under the control of its row:
//!   [`Layered::category_with_below`] and [`Layered::rows_with_below`] hand each row's entry to the app, which draws
//!   it there.
//!
//! ```ignore
//! let tool = vc_settings::Tool::<MySettings>::new("my_app", env!("CARGO_PKG_VERSION"));
//! let sources = Sources::new(&tool, vc_settings::Files::of_process("my_app"), |k| std::env::var_os(k), sets);
//! let mut layered = Layered::load(tool, sources);
//! // in the Settings window:
//! panel.show(ui, &mut state, |s| layered.category(s, "net", "Network", "Where the app listens"));
//! for failed in layered.take_failed() {
//!     bar.warn(format!("The setting was not saved: {failed}"));
//! }
//! ```
//!
//! A web crate (PLT-9): it builds for wasm32, where there are no files. There every row is off and says why
//! ([`NO_USER_FILE`]).

mod choices;
mod layered;
mod row;
mod sources;

pub use layered::Layered;
pub use sources::{NO_USER_FILE, Sources, WriteError};
