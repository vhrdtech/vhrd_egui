ve_i18n::locales!();

fn main() {
    let _ = ve_i18n::t!("hidden-n", count = 3);
}
