# ve_settings

Typed layered settings on the settings panel (CHR-35). [vc_settings](https://github.com/vhrdtech/vhrd_cli) declares the settings as one serde type with a schema and merges the defaults, the system, user and project files, the `TOOL_*` variables and the flags, with the origin of every value. This crate makes the rows of `ve_theme::settings` from those entries: no row is written by hand per setting.

Each row shows the value, its origin on hover, its problem under it, Reset where the user's file sets it, and why it cannot change here where a variable or a flag decides it. A yes or no is a switch; the rest is a text field committed on Enter. A change goes into the user's file, which keeps its comments.

```rust
let tool = vc_settings::Tool::<MySettings>::new("my_app", env!("CARGO_PKG_VERSION"));
let sources = ve_settings::Sources::new(&tool, vc_settings::Files::of_process("my_app"), |k| std::env::var_os(k), sets);
let mut layered = ve_settings::Layered::load(tool, sources);
// in the Settings window:
panel.show(ui, &mut state, |s| layered.category(s, "net", "Network", "Where the app listens"));
for failed in layered.take_failed() {
    bar.warn(format!("The setting was not saved: {failed}"));
}
```

A second value of a setting, kept by the app outside these layers, goes under the control of its row: `Layered::category_with_below` hands each row's entry to the app, which draws it there, also where the row itself is off.

It builds for the web, where there are no files: every row is off there and says why.
