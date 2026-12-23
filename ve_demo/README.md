# ve_demo

Every vhrd_egui crate's demo in one window, on the `ve_app` shell: the crates' pages, grouped by crate in the
left panel, the shell's own parts first.

```sh
just demo                                  # the page last shown (cargo run -p ve_demo from the root)
just demo --page bits                      # start at one page; --help lists them
just demo --socket PATH                    # another spacenavd socket for the SpaceMouse and 3D view pages
```

| Page | Group | Shows |
|---|---|---|
| `top-bar` | Shell | this window's top bar settings, and the bar at a width you pick to see its collapse ladder |
| `bottom-bar` | Shell | this window's bottom bar: its strip, jobs and messages; narrow the window to see it collapse |
| `settings` | Shell | the settings panel: categories, search, reset with undo, problems |
| `tiles` | Shell | the `ve_app` shell's own tiles of widgets, the frame header as each tile's tab bar; each widget shows its window's frame rate, *Sleep* makes one slow, a 3D view moves between windows |
| `widgets` | ve_theme | every egui widget and helper, in the window's theme |
| `props` | ve_theme | the property-panel widgets |
| `icons` | ve_theme | the Phosphor and SVG icons with their colour slots |
| `dash` | ve_dash | a simulated mesh dashboard, burndown and Gantt chart |
| `frames` | ve_frame | every option of the widget frame, rectangles and hexagons, docking and moving |
| `settle` | ve_settle | real frames settling on the physics layout, every parameter a slider |
| `backdrop` | ve_backdrop | the animated grid behind frames, every setting a slider |
| `view3d` | ve_view3d | meshes, preset views, picking, measuring, the SpaceMouse with the `spacemouse` page's mapping |
| `spacemouse` | ve_spacemouse | a canvas the puck moves, pie menus, the mapping and calibration |
| `bits` | ve_bits | bytes and registers bit by bit, field table, editing |

The left panel lists the pages with their icons under a caption per group. The picked one fills the centre and is
made the first time it shows; its light then comes on.

The panel collapses to a rail of the icons (Ctrl+B). Ctrl+Shift+B hides it behind its button at the top bar's left
end. The app saves the picked page and the panel's place.
The right panel shows every state a panel row can be in; its toggle is at the top bar's right end.

Two demos keep their own window: `cargo run -p ve_backdrop --example backdrop_playground` (real window
transparency) and `cargo run -p ve_phosphor --release` (its high-dynamic-range host).

The kittests built on the pages are in `tests/it/`: `UPDATE_SNAPSHOTS=1 cargo test -p ve_demo --test it` after an
intended visual change.

Completion: `source <(COMPLETE=bash ve_demo)`.
