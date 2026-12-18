//! Translations for vhrd_egui apps (I18N-1): every text a person sees comes from Fluent files, in the language in
//! use, with English under it.
//!
//! Each crate that shows text is one domain. Its files live beside its manifest, English always complete:
//!
//! ```text
//! my_crate/
//!   locales/
//!     en/my_crate.ftl
//!   src/lib.rs        ve_i18n::locales!();
//! ```
//!
//! [`locales!`] embeds every `locales/<lang>/*.ftl` into a `pub(crate) static LOCALES` and adds a test that checks
//! the files ([`check`]). [`t!`] looks a message up in the calling crate's domain and checks, while the crate
//! compiles, that the message exists in English and takes exactly the variables given:
//!
//! ```ignore
//! ui.label(t!("height-auto"));
//! ui.button(t!("hidden-n", n = left)).on_hover_text(t!("hidden-n.tooltip", n = left));
//! let name = t!(in &lang, "language-name"); // in another language than the one in use
//! ```
//!
//! One language holds for the whole process ([`set_language`]); a lookup falls back from it to its base language
//! and then to English. The app passes its own domain to [`init`] once: its languages are the ones it ships, and
//! its `terms.ftl` replaces the default terms (`-app-name`, `-widget`) in every crate's messages.
//!
//! A web crate: no clock, threads or files at run time. The guide for crate and app authors is `docs/i18n.md`.

extern crate self as ve_i18n;

mod domain;
mod language;
mod pseudo;

#[cfg(not(target_arch = "wasm32"))]
pub mod check;

pub use domain::{Domain, Source, ToArg};
pub use fluent_bundle::FluentValue as Value;
pub use language::{
    InitError, PSEUDO, UnitSymbols, generation, init, language, language_name, languages, pick,
    pseudo, set_language, set_unit_symbols, system_language, unit_symbols,
};
pub use unic_langid::LanguageIdentifier;

/// Declares the calling crate's domain: `pub(crate) static LOCALES: ve_i18n::Domain`, with every
/// `locales/<lang>/*.ftl` under the crate's manifest embedded, and a test `ve_i18n_locales_check` that runs
/// [`check::assert_domain`] on it.
///
/// Call it once, at the crate root. A file added later is embedded when the crate next rebuilds; until then the
/// check fails and says so.
pub use ve_i18n_macros::locales;

/// A message of the calling crate's domain as a `String`: `t!("id")`, `t!("id.attribute")`,
/// `t!("id", n = count, name = text)`, `t!(in &lang, "id")`.
///
/// While the crate compiles, the message or attribute must exist in `locales/en/*.ftl`, every variable it uses
/// (through the messages it references) must be given, and nothing else. Integers and floats become Fluent numbers
/// (they choose plural forms); strings stay strings. Without `in`, the language in use ([`language`]).
pub use ve_i18n_macros::t;

locales!();
