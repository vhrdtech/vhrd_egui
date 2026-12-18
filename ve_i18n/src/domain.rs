//! A crate's messages in every language it has, and the lookup `t!` expands to.

use std::borrow::Cow;
use std::sync::OnceLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

use crate::language;

type Bundle = FluentBundle<FluentResource>;

/// One embedded `.ftl` file, as [`locales!`](crate::locales) writes it.
#[derive(Clone, Copy, Debug)]
pub struct Source {
    /// The language directory it is in: `en`, `pt-BR`.
    pub lang: &'static str,
    /// Its file name: `my_crate.ftl`, `terms.ftl`.
    pub file: &'static str,
    /// Its text.
    pub text: &'static str,
}

/// A crate's translations: its embedded files, made into Fluent bundles on the first lookup.
pub struct Domain {
    name: &'static str,
    sources: &'static [Source],
    built: OnceLock<Built>,
}

struct Built {
    langs: Vec<LanguageIdentifier>,
    bundles: Vec<Bundle>,
    english: Option<usize>,
    pseudo: OnceLock<Bundle>,
}

impl Domain {
    /// A domain named `name` (the crate's package name) over `sources`.
    #[must_use]
    pub const fn new(name: &'static str, sources: &'static [Source]) -> Self {
        Self {
            name,
            sources,
            built: OnceLock::new(),
        }
    }

    /// The crate's package name.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The embedded files.
    #[must_use]
    pub fn sources(&self) -> &'static [Source] {
        self.sources
    }

    /// The languages this domain has files for.
    #[must_use]
    pub fn languages(&self) -> Vec<LanguageIdentifier> {
        self.built().langs.clone()
    }

    /// The message `id` (or its `attribute`) in the language in use: what `t!` expands to.
    #[must_use]
    pub fn format<const N: usize>(
        &self,
        id: &str,
        attribute: Option<&str>,
        args: [(&'static str, FluentValue<'_>); N],
    ) -> String {
        let lang = language::current();
        self.format_in(&lang, id, attribute, args)
    }

    /// The message `id` (or its `attribute`) in `lang`: what `t!(in lang, ...)` expands to.
    ///
    /// It falls back to `lang`'s base language, then to English. A message English lacks gives its id: `t!`
    /// checked English when the crate compiled, so that only happens to a call written by hand.
    #[must_use]
    pub fn format_in<const N: usize>(
        &self,
        lang: &LanguageIdentifier,
        id: &str,
        attribute: Option<&str>,
        args: [(&'static str, FluentValue<'_>); N],
    ) -> String {
        let args = (N > 0).then(|| FluentArgs::from_iter(args));
        let built = self.built();
        for bundle in built.chain(lang, self.sources) {
            let Some(message) = bundle.get_message(id) else {
                continue;
            };
            let pattern = match attribute {
                None => message.value(),
                Some(a) => message.get_attribute(a).map(|a| a.value()),
            };
            if let Some(pattern) = pattern {
                let mut errors = Vec::new();
                let text = bundle.format_pattern(pattern, args.as_ref(), &mut errors);
                debug_assert!(
                    errors.is_empty(),
                    "{}: {id} in {lang}: {errors:?}; the locales check rejects such a file",
                    self.name
                );
                return text.into_owned();
            }
        }
        debug_assert!(
            !self.has_english(id, attribute),
            "{}: {id} is in English but no bundle gave it",
            self.name
        );
        id.to_owned()
    }

    fn has_english(&self, id: &str, attribute: Option<&str>) -> bool {
        let built = self.built();
        built.english.is_some_and(|i| {
            built.bundles[i]
                .get_message(id)
                .is_some_and(|m| match attribute {
                    None => m.value().is_some(),
                    Some(a) => m.get_attribute(a).is_some(),
                })
        })
    }

    fn built(&self) -> &Built {
        self.built.get_or_init(|| {
            language::mark_built();
            let mut langs: Vec<LanguageIdentifier> = Vec::new();
            for s in self.sources {
                let parsed = s.lang.parse::<LanguageIdentifier>();
                debug_assert!(
                    parsed.is_ok(),
                    "{}: locales/{} is no language tag; the locales check rejects it",
                    self.name,
                    s.lang
                );
                if let Ok(l) = parsed
                    && !langs.contains(&l)
                {
                    langs.push(l);
                }
            }
            let bundles = langs
                .iter()
                .map(|l| bundle(l, self.files(l), None))
                .collect();
            let english = langs.iter().position(is_english);
            Built {
                langs,
                bundles,
                english,
                pseudo: OnceLock::new(),
            }
        })
    }

    /// The texts of the files in `lang`'s directory.
    fn files(&self, lang: &LanguageIdentifier) -> impl Iterator<Item = &'static str> {
        let tag = lang.to_string();
        self.sources
            .iter()
            .filter(move |s| s.lang == tag)
            .map(|s| s.text)
    }
}

impl Built {
    /// The bundles a lookup in `lang` tries, in order: `lang`, its base language, English. The pseudo-language is
    /// English with every text transformed.
    fn chain<'a>(
        &'a self,
        lang: &LanguageIdentifier,
        sources: &'static [Source],
    ) -> impl Iterator<Item = &'a Bundle> {
        let mut order: Vec<&'a Bundle> = Vec::with_capacity(3);
        if *lang == crate::pseudo() {
            order.push(self.pseudo.get_or_init(|| {
                let en = sources.iter().filter(|s| s.lang == "en").map(|s| s.text);
                // English plural rules: the pseudo-language has none of its own.
                bundle(
                    &crate::language::english(),
                    en,
                    Some(crate::pseudo::transform),
                )
            }));
            return order.into_iter();
        }
        let exact = self.langs.iter().position(|l| l == lang);
        let base = self
            .langs
            .iter()
            .position(|l| l.language == lang.language && l.region.is_none() && l.script.is_none());
        for i in [exact, base, self.english].into_iter().flatten() {
            let b = &self.bundles[i];
            if !order.iter().any(|o| std::ptr::eq(*o, b)) {
                order.push(b);
            }
        }
        order.into_iter()
    }
}

fn is_english(l: &LanguageIdentifier) -> bool {
    l.language.as_str() == "en" && l.region.is_none() && l.script.is_none()
}

/// A bundle of `lang` with the default terms, the files, then the app's terms over them.
fn bundle(
    lang: &LanguageIdentifier,
    files: impl Iterator<Item = &'static str>,
    transform: Option<fn(&str) -> Cow<'_, str>>,
) -> Bundle {
    let mut b = Bundle::new_concurrent(vec![lang.clone()]);
    // No Unicode isolation marks around placeables: egui draws them as boxes.
    b.set_use_isolating(false);
    b.set_transform(transform);
    if let Some(terms) = terms_of(&crate::LOCALES, lang) {
        // A fresh bundle: nothing to clash with.
        let added = b.add_resource(resource(terms));
        debug_assert!(added.is_ok(), "ve_i18n's terms.ftl: {added:?}");
    }
    for text in files {
        b.add_resource_overriding(resource(text));
    }
    if let Some(app) = language::app()
        && let Some(terms) = terms_of(app, lang)
    {
        b.add_resource_overriding(resource(terms));
    }
    b
}

/// A domain's `terms.ftl` in `lang`, else in English.
fn terms_of(domain: &Domain, lang: &LanguageIdentifier) -> Option<&'static str> {
    let tag = lang.to_string();
    let find = |l: &str| {
        domain
            .sources
            .iter()
            .find(|s| s.lang == l && s.file == "terms.ftl")
            .map(|s| s.text)
    };
    find(&tag).or_else(|| find("en"))
}

fn resource(text: &'static str) -> FluentResource {
    match FluentResource::try_new(text.to_owned()) {
        Ok(r) => r,
        Err((r, errors)) => {
            debug_assert!(
                errors.is_empty(),
                "{errors:?}; the locales check rejects such a file"
            );
            r
        }
    }
}

/// A value `t!` can pass to a message: numbers become Fluent numbers, text stays text.
pub trait ToArg {
    /// The value as Fluent sees it.
    fn to_arg(&self) -> FluentValue<'_>;
}

impl ToArg for str {
    fn to_arg(&self) -> FluentValue<'_> {
        FluentValue::from(self)
    }
}

impl ToArg for String {
    fn to_arg(&self) -> FluentValue<'_> {
        FluentValue::from(self.as_str())
    }
}

impl ToArg for Cow<'_, str> {
    fn to_arg(&self) -> FluentValue<'_> {
        FluentValue::from(self.as_ref())
    }
}

impl<T: ToArg + ?Sized> ToArg for &T {
    fn to_arg(&self) -> FluentValue<'_> {
        (**self).to_arg()
    }
}

macro_rules! number_arg {
    ($($t:ty),*) => {$(
        impl ToArg for $t {
            fn to_arg(&self) -> FluentValue<'_> {
                FluentValue::from(*self)
            }
        }
    )*};
}

number_arg!(
    u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, f32, f64
);

#[cfg(test)]
mod tests {
    use super::*;

    static PLURALS: Domain = Domain::new(
        "test",
        &[
            Source {
                lang: "en",
                file: "a.ftl",
                text: "hidden-n = { $n ->\n    [one] { $n } more item\n   *[other] { $n } more items\n}\n    .tooltip = Show them\nonly-en = Only English\nquit = Quit { -app-name }?\n",
            },
            Source {
                lang: "ru",
                file: "a.ftl",
                text: "hidden-n = { $n ->\n    [one] ещё { $n } элемент\n    [few] ещё { $n } элемента\n   *[many] ещё { $n } элементов\n}\n",
            },
            Source {
                lang: "pt-BR",
                file: "a.ftl",
                text: "only-en = Só no Brasil\n",
            },
        ],
    );

    fn lang(s: &str) -> LanguageIdentifier {
        s.parse().expect("a test language tag")
    }

    #[test]
    fn plural_forms_follow_the_language() {
        let en = lang("en");
        let ru = lang("ru");
        assert_eq!(
            PLURALS.format_in(&en, "hidden-n", None, [("n", 1.to_arg())]),
            "1 more item"
        );
        assert_eq!(
            PLURALS.format_in(&en, "hidden-n", None, [("n", 5.to_arg())]),
            "5 more items"
        );
        assert_eq!(
            PLURALS.format_in(&ru, "hidden-n", None, [("n", 1.to_arg())]),
            "ещё 1 элемент"
        );
        assert_eq!(
            PLURALS.format_in(&ru, "hidden-n", None, [("n", 3.to_arg())]),
            "ещё 3 элемента"
        );
        assert_eq!(
            PLURALS.format_in(&ru, "hidden-n", None, [("n", 11.to_arg())]),
            "ещё 11 элементов"
        );
    }

    #[test]
    fn a_missing_message_or_attribute_falls_back_to_english() {
        let ru = lang("ru");
        assert_eq!(PLURALS.format_in(&ru, "only-en", None, []), "Only English");
        assert_eq!(
            PLURALS.format_in(&ru, "hidden-n", Some("tooltip"), [("n", 2.to_arg())]),
            "Show them"
        );
    }

    #[test]
    fn a_region_falls_back_to_its_base_language_then_english() {
        assert_eq!(
            PLURALS.format_in(&lang("ru-UA"), "hidden-n", None, [("n", 3.to_arg())]),
            "ещё 3 элемента"
        );
        assert_eq!(
            PLURALS.format_in(&lang("pt-BR"), "only-en", None, []),
            "Só no Brasil"
        );
        assert_eq!(
            PLURALS.format_in(&lang("pt-PT"), "only-en", None, []),
            "Only English"
        );
    }

    #[test]
    fn the_default_terms_reach_every_domain() {
        assert_eq!(
            PLURALS.format_in(&lang("en"), "quit", None, []),
            "Quit App?"
        );
    }

    #[test]
    fn the_pseudo_language_transforms_english() {
        let text = PLURALS.format_in(&crate::pseudo(), "only-en", None, []);
        assert_ne!(text, "Only English");
        assert!(
            text.chars().count() > "Only English".chars().count(),
            "{text}"
        );
    }

    #[test]
    fn args_take_numbers_and_text() {
        let s = String::from("x");
        assert!(matches!(3usize.to_arg(), FluentValue::Number(_)));
        assert!(matches!(2.5f64.to_arg(), FluentValue::Number(_)));
        assert!(matches!(s.to_arg(), FluentValue::String(_)));
        assert!(matches!("y".to_arg(), FluentValue::String(_)));
        assert!(matches!((&&s).to_arg(), FluentValue::String(_)));
    }
}
