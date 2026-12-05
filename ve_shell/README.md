# ve_shell

The application shell's chrome on a plain `egui::Context`, without eframe or winit: the top bar with its menus
of actions, a left (one view or tabs) and a right side panel, the bottom bar, the centre the app fills (one view or a split), the
Settings, About and Debug windows, and a state saved through the `Load` and `Save` traits.

An app keeps a `ve_shell::Shell` in its own state and calls `Shell::show(ui, Slots)` each frame. The host that
runs egui passes its storage in and calls `Shell::save`; `ve_app::host` has the adapters for eframe, and
`MemoryStorage` keeps the state in memory for tests and headless runs. `ve_app::Shell` builds on it with tiles
of widgets.
