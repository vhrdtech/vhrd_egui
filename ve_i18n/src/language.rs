//! The language in use and the app's choices: one for the whole process, so a lookup from a worker thread or a
//! `Display` impl needs no `egui::Context`.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, OnceLock, PoisonError, RwLock};

use unic_langid::LanguageIdentifier;

use crate::Domain;

/// The pseudo-language: English with accented letters and longer words, to spot text that bypasses the files and
/// layouts that clip longer translations.
pub const PSEUDO: &str = "en-XA";

static GENERATION: AtomicU64 = AtomicU64::new(0);
// The language is process-wide by design: a lookup from a worker thread or a `Display` impl has no context to
// carry it. Written by `set_language` alone, read by `current` once per change per thread.
// spirit-level: allow(static-interior-mutability) one process-wide setting; a write swaps one Arc
static CURRENT: LazyLock<RwLock<Arc<LanguageIdentifier>>> =
    LazyLock::new(|| RwLock::new(Arc::new(english())));
static UNITS: AtomicU8 = AtomicU8::new(UnitSymbols::Language as u8);
static APP: OnceLock<&'static Domain> = OnceLock::new();
static BUILT: AtomicBool = AtomicBool::new(false);

// spirit-level: allow(thread-local-state) a per-thread cache only `current` touches
thread_local! {
    // Each thread's copy of CURRENT with the generation it was read at: a lookup reads one atomic instead of the
    // lock. Owned by `current` alone.
    static SEEN: RefCell<Option<(u64, Arc<LanguageIdentifier>)>> = const { RefCell::new(None) };
}

pub(crate) fn english() -> LanguageIdentifier {
    LanguageIdentifier::from_parts(
        "en".parse().expect("`en` is a language subtag"),
        None,
        None,
        &[],
    )
}

/// The pseudo-language [`PSEUDO`] as an identifier.
#[must_use]
pub fn pseudo() -> LanguageIdentifier {
    PSEUDO.parse().expect("`en-XA` is a language tag")
}

/// The language in use; English until [`set_language`].
#[must_use]
pub fn language() -> LanguageIdentifier {
    (*current()).clone()
}

pub(crate) fn current() -> Arc<LanguageIdentifier> {
    SEEN.with(|seen| {
        let generation = GENERATION.load(Ordering::Acquire);
        let mut seen = seen.borrow_mut();
        match &*seen {
            Some((g, lang)) if *g == generation => Arc::clone(lang),
            _ => {
                let lang = Arc::clone(&CURRENT.read().unwrap_or_else(PoisonError::into_inner));
                *seen = Some((generation, Arc::clone(&lang)));
                lang
            }
        }
    })
}

/// Makes `lang` the language in use from the next lookup on, on every thread. The UI redraws in it on its next
/// frame; ask egui for one.
pub fn set_language(lang: LanguageIdentifier) {
    // A write is one Arc swap: a panic elsewhere cannot leave the value half-written, so poison is ignored.
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(lang);
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

/// Counts the changes of the language and of the unit symbols. Caches of measured text (learned widths) keep the
/// generation they measured at and measure again when it moves.
#[must_use]
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// Which unit symbols formatted values carry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum UnitSymbols {
    /// The language's own symbols (Russian `мВ`); in English the same as `Latin`.
    #[default]
    Language,
    /// The SI symbols in Latin letters (`mV`) in every language.
    Latin,
}

/// The unit symbols in use; [`UnitSymbols::Language`] until [`set_unit_symbols`].
#[must_use]
pub fn unit_symbols() -> UnitSymbols {
    if UNITS.load(Ordering::Acquire) == UnitSymbols::Latin as u8 {
        UnitSymbols::Latin
    } else {
        UnitSymbols::Language
    }
}

/// Sets the unit symbols formatted values carry from the next lookup on; moves [`generation`].
pub fn set_unit_symbols(units: UnitSymbols) {
    UNITS.store(units as u8, Ordering::Release);
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

/// Why [`init`] refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitError {
    /// `init` ran before.
    Twice,
    /// A lookup came first and made bundles without the app's terms.
    AfterLookup,
}

impl std::fmt::Display for InitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Twice => "ve_i18n::init ran twice",
            Self::AfterLookup => {
                "ve_i18n::init came after the first lookup; call it before the first frame"
            }
        })
    }
}

impl std::error::Error for InitError {}

/// Hands ve_i18n the app's own domain, once, before the first lookup: its languages are the ones the app ships
/// ([`languages`]), and its `terms.ftl` replaces the default terms in every crate's messages.
///
/// # Errors
///
/// [`InitError::Twice`] on a second call, [`InitError::AfterLookup`] after a lookup.
pub fn init(app: &'static Domain) -> Result<(), InitError> {
    if BUILT.load(Ordering::Acquire) {
        return Err(InitError::AfterLookup);
    }
    if APP.set(app).is_err() {
        return Err(InitError::Twice);
    }
    Ok(())
}

pub(crate) fn app() -> Option<&'static Domain> {
    APP.get().copied()
}

pub(crate) fn mark_built() {
    BUILT.store(true, Ordering::Release);
}

/// The languages the app ships, English first: those of the domain given to [`init`], else English alone.
#[must_use]
pub fn languages() -> Vec<LanguageIdentifier> {
    let mut langs = app().map_or_else(|| vec![english()], Domain::languages);
    langs.sort_by_key(|l| (*l != english(), l.to_string()));
    langs
}

/// A language's name in that language, for a language picker: "English".
#[must_use]
pub fn language_name(lang: &LanguageIdentifier) -> String {
    crate::t!(in lang, "language-name")
}

/// The system's language: `LC_ALL`, `LC_MESSAGES` or `LANG` on Linux, the browser's on the web. `None` when it
/// says nothing or nothing parseable.
#[must_use]
pub fn system_language() -> Option<LanguageIdentifier> {
    sys_locale::get_locale()?.parse().ok()
}

/// Which of `shipped` serves `wanted`: the same tag, else the same language (`pt-BR` for `pt-PT`), else English.
#[must_use]
pub fn pick(wanted: &LanguageIdentifier, shipped: &[LanguageIdentifier]) -> LanguageIdentifier {
    shipped
        .iter()
        .find(|l| *l == wanted)
        .or_else(|| shipped.iter().find(|l| l.language == wanted.language))
        .cloned()
        .unwrap_or_else(english)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lang(s: &str) -> LanguageIdentifier {
        s.parse().expect("a test language tag")
    }

    #[test]
    fn pick_prefers_the_tag_then_the_language_then_english() {
        let shipped = [lang("en"), lang("pt-BR"), lang("ru")];
        assert_eq!(pick(&lang("ru"), &shipped), lang("ru"));
        assert_eq!(pick(&lang("pt-PT"), &shipped), lang("pt-BR"));
        assert_eq!(pick(&lang("de"), &shipped), lang("en"));
    }

    #[test]
    fn a_language_names_itself() {
        assert_eq!(language_name(&english()), "English");
        assert_ne!(language_name(&pseudo()), "English");
    }

    #[test]
    fn a_switch_reaches_lookups_and_moves_the_generation() {
        let before = generation();
        assert_eq!(crate::t!("language-name"), "English");
        set_language(pseudo());
        assert!(generation() > before);
        assert_ne!(crate::t!("language-name"), "English");
        set_language(english());
        assert_eq!(crate::t!("language-name"), "English");
    }

    #[test]
    fn unit_symbols_switch_and_move_the_generation() {
        let before = generation();
        set_unit_symbols(UnitSymbols::Latin);
        assert_eq!(unit_symbols(), UnitSymbols::Latin);
        set_unit_symbols(UnitSymbols::Language);
        assert_eq!(unit_symbols(), UnitSymbols::Language);
        assert!(generation() >= before + 2);
    }

    #[test]
    fn without_init_english_is_the_one_language() {
        assert_eq!(languages(), vec![english()]);
    }
}
