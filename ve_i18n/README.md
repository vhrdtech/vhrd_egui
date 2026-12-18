# ve_i18n

Translations for vhrd_egui apps: every text a person sees comes from Fluent (`.ftl`) files, one domain per crate,
in the language in use with English under it.

```rust,ignore
ve_i18n::locales!(); // at the crate root: embeds locales/<lang>/*.ftl, adds the locale check test

ui.label(t!("height-auto"));
ui.button(t!("hidden-n", n = left)); // fails to compile if English lacks `hidden-n` or `$n`
```

The guide for crate and app authors: [docs/i18n.md](../docs/i18n.md).
