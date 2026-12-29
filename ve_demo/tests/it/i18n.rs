//! The translations page (I18N-1): a pick of the pseudo-language redraws the page's texts from the files in it, and
//! a pick of English brings them back; the count picks the plural form; the demo's name reaches a shared message.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_demo::pages::Page as _;
use ve_demo::pages::i18n::Page;

fn page() -> Harness<'static, Page> {
    let mut h = Harness::builder()
        // The pseudo-language has letters that no bundled font has.
        .allow_missing_glyphs()
        .with_size(vec2(900.0, 500.0))
        .build_ui_state(|ui, page: &mut Page| page.ui(ui), Page::default());
    h.run_steps(2);
    h
}

#[test]
fn the_pseudo_language_redraws_the_page_and_english_comes_back() {
    let _language = crate::LANGUAGE.lock();
    let mut h = page();
    assert!(h.query_by_label("Unit symbols").is_some(), "English first");
    assert!(
        h.query_by_label("3 more items").is_some(),
        "the plural of 3"
    );

    let pseudo = ve_i18n::language_name(&ve_i18n::pseudo());
    h.get_by_label(&pseudo).click();
    h.run_steps(2);
    assert_eq!(ve_i18n::language(), ve_i18n::pseudo());
    assert!(
        h.query_by_label("Unit symbols").is_none(),
        "no English left on the page"
    );
    assert!(
        h.query_by_label_contains("ŬŬƞīīŧ").is_some(),
        "the label in the pseudo-language"
    );

    h.get_by_label("English").click();
    h.run_steps(2);
    assert_eq!(ve_i18n::language().to_string(), "en");
    assert!(h.query_by_label("Unit symbols").is_some(), "English again");
}
