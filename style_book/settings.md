---
level: basic
---

# Settings

A settings row shows the name, the control, who set the value, and a way back to the default.

<div class="shots" markdown>

![A changed setting, a setting with a problem, and a setting that is fixed for now, dark](pictures/settings_dark.png) ![A changed setting, a setting with a problem, and a setting that is fixed for now, light](pictures/settings_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:setting"
```

Use a [`SettingRow`] for a setting that lives in the device or in the project. The row shows a problem and a reason for
being fixed below the control, so both can be read without a hover.

Do not write rows by hand for the app's own settings. The crate `ve_settings` makes those from the settings' definition,
as [the UX guide](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#7-controls-menus-and-dialogs) describes.

How "set by" looks is not decided: see [open choices](open_choices.md).
