ve_i18n::locales!();

fn main() {
    assert_eq!(ve_i18n::t!("quit"), "Quit App?");
    assert_eq!(ve_i18n::t!("hidden-n", n = 1), "1 more item");
    let left = 5_usize;
    assert_eq!(ve_i18n::t!("hidden-n.tooltip", n = left), "Show the 5 hidden");
    let en: ve_i18n::LanguageIdentifier = "en".parse().unwrap();
    assert_eq!(ve_i18n::t!(in &en, "hidden-n", n = 2), "2 more items");
}
