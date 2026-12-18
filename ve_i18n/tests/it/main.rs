//! The process-wide side of ve_i18n: the app's domain handed to `init`, its terms in another crate's messages, its
//! languages, the switch between them. One test, because all of it is one process's state in order.

use ve_i18n::{Domain, InitError, LanguageIdentifier, Source, ToArg};

/// The app: its own terms, English and Russian.
static APP: Domain = Domain::new(
    "app",
    &[
        Source {
            lang: "en",
            file: "terms.ftl",
            text: "-app-name = Scopewright\n",
        },
        Source {
            lang: "ru",
            file: "terms.ftl",
            text: "-app-name = Скоупрайт\n",
        },
        Source {
            lang: "en",
            file: "app.ftl",
            text: "title = { -app-name }\n",
        },
    ],
);

/// A shared crate: uses the app's term and the default `-widget`; Russian lacks `close`.
static SHARED: Domain = Domain::new(
    "shared",
    &[
        Source {
            lang: "en",
            file: "shared.ftl",
            text: "quit = Quit { -app-name }?\nclose = Close this { -widget }\nhidden-n = { $n } hidden\n",
        },
        Source {
            lang: "ru",
            file: "shared.ftl",
            text: "quit = Выйти из { -app-name }?\n",
        },
    ],
);

fn lang(s: &str) -> LanguageIdentifier {
    s.parse().expect("a test language tag")
}

#[test]
fn the_app_domain_sets_terms_and_languages() {
    assert_eq!(ve_i18n::init(&APP), Ok(()));
    assert_eq!(ve_i18n::init(&APP), Err(InitError::Twice));
    assert_eq!(ve_i18n::languages(), vec![lang("en"), lang("ru")]);

    let en = lang("en");
    assert_eq!(SHARED.format_in(&en, "quit", None, []), "Quit Scopewright?");
    assert_eq!(
        SHARED.format_in(&en, "close", None, []),
        "Close this widget"
    );
    assert_eq!(
        SHARED.format_in(&en, "hidden-n", None, [("n", 3.to_arg())]),
        "3 hidden"
    );

    ve_i18n::set_language(lang("ru"));
    assert_eq!(SHARED.format("quit", None, []), "Выйти из Скоупрайт?");
    // The English fallback keeps the English term: one language per sentence.
    assert_eq!(SHARED.format("close", None, []), "Close this widget");
    ve_i18n::set_language(lang("en"));

    let other: &'static Domain = Box::leak(Box::new(Domain::new("other", &[])));
    assert_eq!(ve_i18n::init(other), Err(InitError::AfterLookup));
}
