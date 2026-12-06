# ve_demo

Every vhrd_egui crate's demo in one window, on the `ve_app` shell: one tab per crate.

```sh
cargo run -p ve_demo                       # every page, the layout as it was left
cargo run -p ve_demo -- --page bits        # one page brought forward; --help lists them
cargo run -p ve_demo -- --socket PATH      # another spacenavd socket for the SpaceMouse and 3D view pages
```

| Page | Crate | Shows |
|---|---|---|
| `gallery` | ve_theme | every egui widget and helper dark and light, property panel, icons, side panel, settings, top bar |
| `dash` | ve_dash | a simulated mesh dashboard, burndown and Gantt chart |
| `bottom-bar` | ve_dash | the bottom bar, its jobs and messages; narrow the tab to see it collapse |
| `frames` | ve_frame | every option of the widget frame, rectangles and hexagons, docking and moving |
| `settle` | ve_settle | real frames settling on the physics layout, every parameter a slider |
| `backdrop` | ve_backdrop | the animated grid behind frames, every setting a slider |
| `view3d` | ve_view3d | meshes, preset views, picking, measuring, the SpaceMouse |
| `spacemouse` | ve_spacemouse | a canvas the puck moves, pie menus, the mapping and calibration |
| `bits` | ve_bits | bytes and registers bit by bit, field table, editing |

Each page is made the first time its tab shows. The tabs move, split and close like any of the shell's, and the
layout is saved.

Two demos keep their own window: `cargo run -p ve_backdrop --example backdrop_playground` (real window
transparency) and `cargo run -p ve_phosphor --release` (its high-dynamic-range host).

The kittests built on the pages are in `tests/it/`: `UPDATE_SNAPSHOTS=1 cargo test -p ve_demo --test it` after an
intended visual change.

Completion: `source <(COMPLETE=bash ve_demo)`.
