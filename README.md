# vhrd_egui

egui building blocks and helpers: the common platform for the in-house egui apps.

What works and what is planned: [FEATURES.md](FEATURES.md). Changes: [CHANGELOG.md](CHANGELOG.md).

See everything: `just demo` (or `cargo run -p ve_demo`) opens the demo of every crate in one window, one page each,
on the `ve_app` shell; `just demo --page NAME` starts at one (`--help` lists them).

The widget frame: `ve_frame` is the frame every widget sits in (header with LED, title, ⓘ, size switch and menu;
footer; sides; rectangle or hexagon) and `Dock` moves widgets between the grid, a floating window, another OS
window and another machine. Try it with `cargo run -p ve_demo -- --page frames`: every combination of the
options in three widget sizes; click a size switch, open a ☰ menu, drag the *Auto room* slider. The shell
(`cargo run -p ve_app --example shell_demo`) hosts its widgets in the same frame.

Physics layout prototype: `ve_settle` (rectangles and convex outlines that settle under gravity, home springs,
walls and contacts; no egui dependency; with the feature `frame`, `ve_frame` widgets on the bodies). Try it with
`cargo run -p ve_demo -- --page settle`: real frames on the `ve_backdrop` grid in two scenes, Rectangles and
Hexagons, a slider on every parameter, a debug overlay, drag, add and remove
widgets, pause and single-step.

HDR digital-phosphor scope: `ve_phosphor` draws a scope picture on the GPU (a compute shader rasterises
100k+ sweeps a second into a hit buffer, persistence, log tone map) and, on an HDR screen, lets the traces glow
past SDR white while the UI stays at it. The demo: `cargo run -p ve_phosphor --release`.

- **On macOS** (an XDR or other EDR display) the window runs on an `Rgba16Float` extended-sRGB surface; the status
  line says `HDR` with the display's headroom (re-read twice a second: lower the brightness and it grows). Look at
  the split view: left the HDR tone map, right the classic SDR one on the same picture. In *Clock + glitches* the
  main trace glows white-hot while the runt pulse, the late edge and the rare spike (1 in a million sweeps) stay as
  faint ghosts beside it; in *Spectrum (DPX)* the carrier glows 90 dB over a dim noise floor and a hopping burst
  every 3 s leaves faint marks; *Eye diagram* shows marginal bits inside the eye. `--sdr` runs the same in SDR,
  `--headroom X` overrides what the display reports; *Wipe* puts a draggable divider through one picture; the
  *Age* palette colours each pixel by how long ago it was hit.
- **Elsewhere** (Linux today) the surface is 8-bit; the status line says `SDR` and why, and the HDR side is shown
  at 1/peak so its gradation still shows.
- **Without a window**: `ve_phosphor --headless DIR` renders every scene to PNGs (as an SDR screen shows it, the HDR
  frame clipped, the HDR frame scaled down by its peak); `ve_phosphor --bench` measures the waveforms per second.

Graph canvas: `ve_graph` lays out nodes, edges, hyperedges and clusters with its own force-directed layout and
draws them with pan, zoom, hover and selection; the caller gives ids, labels, colours, sizes and tooltips. Try it
with `cargo run -p ve_demo -- --page graph`: an agent graph of 50 nodes on 5 PCs, a slider on every force, the settle
time and frame rate on screen (README in the crate).

Charts: `ve_chart` turns data into the shapes of a chart: scales, ticks with units, panes with a shared axis, names that
make room, millions of points in a millisecond, SVG for paper and a checker. It has no egui and no GPU in it.
`ve_chart_ui` shows it in a window, with a card, zoom, pins and the keyboard: `cargo run -p ve_demo -- --page chart`.
`ve_chart_kinds` has ready kinds of charts over it, and `ve_chart_doc` draws one from a small JSON document.
`ve_chart_typst` is the same as a package for Typst.

Ruler: `ve_ruler` has the rules of a ruler without egui (exact time, steps, tick lengths, labels, the pointer's tag), for a
timeline and for the axes of a chart; `ve_ruler_ui` paints it.

Board: `ve_board` has the rules of a page of widgets that a person arranges on a grid or freely in points, without egui;
`ve_board_ui` is the hand, by mouse and keyboard. Try it with `cargo run -p ve_demo -- --page board` (README in each
crate).

Layered diagram: `ve_diagram` draws what feeds what from left to right: nodes with rows and ports in nested frames,
right-angled edges that keep clear of them, switches in edges, folding, and an SVG export. Try it with
`cargo run -p ve_demo -- --page diagram` (README in the crate).

Terminal: `ve_terminal` draws a program's or a serial port's bytes as a terminal in the theme's colours, and `ve_pty`
runs a program behind it. Try them with `cargo run -p ve_demo -- --page terminal` (README in each crate).

SpaceMouse: `ve_spacemouse` pans and zooms a view with a 3Dconnexion puck through spacenavd and opens a pie menu
on its buttons (tap for one action, hold for a ring of eight); a calibrate step measures which way is which. Try it
with `cargo run -p ve_demo -- --page spacemouse` (README in the crate).

New app: `just new NAME` (the `ve_template` command, `egui_app_skill/SKILL.md`) generates an app with the stack's
basics, theme, launcher entry, `--version`, headless UI tests and a `ve_app.json` that lets an agent upgrade it later.
