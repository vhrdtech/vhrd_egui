# ve_demo

Every vhrd_egui crate's demo in one window, on the `ve_app` shell: one page per crate, picked in the left panel.

```sh
cargo run -p ve_demo                       # the page last shown
cargo run -p ve_demo -- --page bits        # start at one page; --help lists them
cargo run -p ve_demo -- --socket PATH      # another spacenavd socket for the SpaceMouse and 3D view pages
```

| Page | Crate | Shows |
|---|---|---|
| `gallery` | ve_theme | every egui widget and helper dark and light, property panel, icons, side panel, settings, top bar |
| `dash` | ve_dash | a simulated mesh dashboard, burndown and Gantt chart |
| `bottom-bar` | ve_dash | the bottom bar, its jobs and messages; narrow the window to see it collapse |
| `frames` | ve_frame | every option of the widget frame, rectangles and hexagons, docking and moving |
| `settle` | ve_settle | real frames settling on the physics layout, every parameter a slider |
| `backdrop` | ve_backdrop | the animated grid behind frames, every setting a slider |
| `view3d` | ve_view3d | meshes, preset views, picking, measuring, the SpaceMouse |
| `spacemouse` | ve_spacemouse | a canvas the puck moves, pie menus, the mapping and calibration |
| `bits` | ve_bits | bytes and registers bit by bit, field table, editing |

The left panel lists the pages with their icons; the picked one fills the centre and is made the first time it
shows. The panel collapses to a rail of the icons (Ctrl+B) and hides behind its button at the top bar's left end
(Ctrl+Shift+B); the picked page and the panel's place are saved.

Two demos keep their own window: `cargo run -p ve_backdrop --example backdrop_playground` (real window
transparency) and `cargo run -p ve_phosphor --release` (its high-dynamic-range host).

The kittests built on the pages are in `tests/it/`: `UPDATE_SNAPSHOTS=1 cargo test -p ve_demo --test it` after an
intended visual change.

Completion: `source <(COMPLETE=bash ve_demo)`.
