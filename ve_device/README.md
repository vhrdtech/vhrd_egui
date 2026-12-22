# ve_device

The parts of a device panel for egui: the panel of a sound card, a bus, a port or a probe. Every part draws what the
app passes and hands back what the person asked for. None of them talks to a device.

- `PanelHeader`: the line at the top, with the role, the state and the device's name.
- `Fold`: a section that closes to one line; its summary says what it holds.
- `row`: a name and its value.
- `Reading`: a live number and its unit that hold still while the number changes.
- `LevelBar`: a level with its peak, the highest peak and the limit.
- `HardwareSwitch`: on and off in the device itself. It asks and moves only when the device answered; it shows a
  request under way, a refusal with its reason and a state nobody knows.
- `Notice`: something to know, with what to do about it and a button that does it.
- `SettingRow`: a setting, who set it and a reset to the default.
- `ChannelTable`: pins, channels or formats, a row each.
- `PartState`: nothing here yet, waiting, gone, or not offered by the device.
- `kept`: the last values of a device that is away, faded.

The state badge, the button that asks first and the button that says why it is off are in `ve_theme`: `UiExt::badge`,
`ConfirmButton` and `ActionButton`.

See them on a made-up sound card: `cargo run -p ve_demo -- --page device`.

![A device panel in the dark theme](tests/snapshots/panel_dark.png)
