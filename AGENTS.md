# Working on vhrd_egui

Guidance for AI agents and contributors. Read this before changing code.

vhrd_egui is the common egui platform for our in-house GUI apps (several existing ones and future ones): the
widget trait apps are built on, shared helpers, and a set of small helper crates. Pieces that grow big graduate into
crates of their own (egui_tabular, eventfull). It is early: no app uses it yet; `ve_app` is the shell new apps
start from.

## FEATURES.md is the source of truth

[FEATURES.md](FEATURES.md) lists every feature with its status, every known bug, and what is planned, with stable
IDs per area (`WID-2`, `EXT-3`, ...).

- **Read the relevant area before starting.** Most planned work is moving code out of an app; the item names the
  source files.
- **Name IDs with a short slug when talking to the user** (answers, plans, summaries, tables):
  `EXT-1 device-watcher`, never a bare `EXT-1`. The slug is 2-4 kebab-case words from the item's title. Commit
  messages, CHANGELOG and code `TODO`s keep the bare ID.
- **Update it in the same commit** as the code: mark items ✅/🚧/🐛 with a pointer to the code, add bugs you find
  but don't fix (next free ID of the area), move obsolete items to *Dropped and superseded*. Never renumber or
  reuse IDs.
- Don't track status anywhere else (README checklists, TODO files). Code `TODO`s that matter reference an ID:
  `// TODO(WID-3): ...`.

## CHANGELOG.md records every change

[CHANGELOG.md](CHANGELOG.md) is the history, FEATURES.md the current state; keep both.

- Every change a user of the crates would notice gets an entry under `## [Unreleased]` in the same commit:
  `### Added`, `### Changed`, `### Fixed`, `### Removed`. Short, with the feature ID in parentheses. Mark API
  breaks with **Breaking:**.
- Record egui/eframe version bumps: every app on vhrd_egui has to follow them.
- Pure refactors and typo fixes don't need an entry.
- A commit that bumps the version (see *Versions*) moves the `[Unreleased]` entries under a new
  `## [x.y.z] - YYYY-MM-DD` heading and leaves `[Unreleased]` empty, so every version has its own section.
- Questions like "what's new" or "what changed since X" are answered from CHANGELOG.md, newest sections first
  (the user's version or date as the cutoff), with FEATURES.md for current status.

Our internal tooling reads this file to log progress, so a missing entry means work nobody sees.

## Layout

Cargo workspace, edition 2024, one shared version (`[workspace.package]`).

- `ve_widget/` — the `Widget` trait (serializable with `typetag`, registered with `inventory` through
  `WidgetInfo`; `frame_spec` and `ui_sized` for the frame around it), `Context` (shared user state behind a
  tokio `RwLock`).
- `ve_macro/` — proc macros for widget implementations (`svt!` destructures `self` into seed / visual /
  transient).
- `ve_theme/` — the design system: brand `Tokens` (colors, spacing, radii, strokes, shadows, type scale) applied
  as egui dark and light styles, IBM Plex fonts, `UiExt` helpers (primary / danger button, section header,
  panel title bar, toolbar, muted label, badge), the card of a button on hover (`Tip` in `tip.rs`), icons (`icons/`: the Phosphor font, SVG icons from
  `ve_theme/icons/` with colour slots, rasterised by resvg into cached masks; `ve_theme_benchmarks/` times the
  raster), the property-panel widgets (`props.rs`: pane, sub-pane, group, property row, scalar and vec fields,
  toggle chip, list view), the segmented control behind every group of buttons (`segments/`), the transport
  (`transport/`), the parts of settings menus, the flyout menu and side tabs (`menu/`), the top bar (`topbar/`:
  `TopBar`, the collapse ladder in `ladder.rs`, the pixel-grid painter in `pixels.rs`).
- `ve_dash/` — live numbers that do not move (`Reading`, an exact_units `Field` in egui memory, `reading.rs`;
  `Readout`), btop-style dashboard blocks (theme from `ve_theme` tokens, sparkline, meter with a fixed or
  auto block count, tiles) and day charts (`Day`, burndown, Gantt; every tunable in a `*Style` struct).
- `ve_phosphor/` — the HDR digital-phosphor scope: `Phosphor` (GPU state: compute sweeps into atomic hit counts,
  decay, bloom; `gpu.rs`, `compute.wgsl`, `bloom.wgsl`, `view.wgsl` on `common.wgsl`), `PhosphorView` and
  `settings_ui` (`widget.rs`), the tone map and decay maths in `tonemap.rs` (mirrored by `common.wgsl`: change both
  together); with the default feature `host`: `host.rs` (winit + wgpu + egui on an `Rgba16Float` extended-sRGB
  surface, the 8-bit fallback), `paint.rs`, `headless.rs` (PNGs, bench), `demo.rs`, the `ve_phosphor` binary.
  Not a web crate (winit, pollster, threads in the host).
- `ve_backdrop/` — the animated app background: a grid of dots or squares reacting to the pointer and to widget
  frames (`Backdrop`, `Lit`, `Settings`), a wgpu shader (`backdrop.wgsl`) with a CPU-painted fallback; the
  math lives once in `field.rs` and the shader mirrors it, so change both together. Emulated transparency
  (`glass.rs`: blurred wallpaper from `wallpaper.rs`, window position from `position.rs` / `ve_os::hyprland`);
  whatever blocks runs on a thread. The playground example.
- `ve_frame/` — the frame every widget sits in: `WidgetFrame` (header with LED, title, ⓘ, the width and height
  switches drawn in `switch.rs`, menu; body scroll and its overflow fallback; footer; sides; rectangle or
  hexagon), sizes per axis (`SizeMode` / `HeightMode`, `SizeHints`, `auto_size` / `auto_height`), `Dock`
  (moves between grid, egui window, OS window), `DockWindows` (a dock per OS window, `wing.rs`), `Remote` (send to
  another machine).
- `ve_settle/` — the physics layout: `World` of bodies (rectangles, convex outlines) that settle under gravity,
  homes, walls and contacts, no dependencies (`world.rs`, `geom.rs`, `params.rs`; `nest.rs`: free cells for an
  outline, the honeycomb pack); with the feature `frame`, `frames.rs` draws `ve_frame` widgets on the bodies
  (`Frames`: outline and size from the frame, pop out and back, the size pick for frames on auto);
  `tests/scenes.rs` keeps the first plain-box scenes as headless worlds.
- `ve_shell/` — the shell's chrome on a plain `egui::Context`, no eframe (`just check-shell-deps`): top bar, two
  side panels, bottom bar (`chrome.rs`), the shell's actions (`actions.rs`), `Slots` (`slots.rs`), Settings /
  About / Debug windows, quit dialog, `Load` / `Save` (`storage.rs`), a saved state read part by part (`saved.rs`), `Body` for what fills the rest, faults,
  memory and stall log on `ve_os` (`process.rs`), trims on presence and memory pressure, the return part by
  part under a frame budget (`resume/`: `ResumeGuard`, the warm gate `part`), the keys and frame recorders of other OS
  windows (`shortcuts.rs`, `window_frames.rs`).
- `ve_app/` — the shell of eframe apps: `Shell` (an `eframe::App`) on `ve_shell`'s chrome with egui_tiles of
  widgets from the `WidgetInfo` registry as its body, persisted layout; eframe adapters in `host.rs`; saved widgets that do not read and older formats in `restore.rs`; `shown.rs`: which tab was shown before; the app's own settings in `settings.rs`; its other OS
  windows, each by itself (`windows.rs`, `Shell::in_window`);
  `ve_app::prelude` for widget code, the `shell_demo` and `slots_demo` examples.
- `ve_spacemouse/` — 3D mouse input through spacenavd: `SpaceMouse` (the socket client on a thread, `client.rs`;
  the protocol in `event.rs`; `FakeSpacenavd` in `fake.rs` for tests), `Mapping` and `Nav` (`mapping.rs`), the
  calibrate step (`calibrate.rs`) and `mapping_ui` (`settings_ui.rs`), `PieMenu` (`pie.rs`).
  Not a web crate (Unix socket, a thread).
- `ve_view3d/` — the 3D view: `Scene` of `Mesh`es, `LineSet`s and `Mark`s (`scene.rs`), `Camera` and `Projector`
  (`camera.rs`), CPU picking with a BVH (`pick.rs`), moving `Part`s (`part.rs`) and the shared `Model` (`model.rs`), the
  offscreen wgpu renderer with depth and 4x MSAA (`gpu/`; `cells.rs`: many poses into a page), the `View3d` widget
  (`view.rs`), procedural `shapes/`. `ve_view3d_benchmarks/` times it; `ve_view3d_web/` checks it in browsers.
  Rendering needs eframe's wgpu renderer; without it the view says so and picking still works.
- `ve_gpu/` — wgpu building blocks for egui widgets: `plumbing/` (`Target`, `ScreenUniform` with `COMMON_WGSL`,
  `GrowBuffer`, `RetainedCallback`), `Batch` (`batch/`: shapes and range columns, drawn in order through one
  callback), the GPU side in egui_wgpu's callback resources (`renderer.rs`, `shaders/`: within WebGL2's limits),
  `headless.rs` (offscreen frames, readback, timings, a second window's renderer). `ve_gpu_benchmarks/` times 50 batches of 1000 shapes and
  checks that a warm frame allocates nothing.
- `ve_bits/` — bit layouts: `Layout` of fields over a buffer (`layout/`: value read, write and parse), `BitStrip`,
  `BitRegister`, `FieldTable`, `Legend`, `BitFigure`; the shared look and hover link in `look.rs`.
- `ve_device/` — the controls of a device panel, a file each: `WireSwitch` with `Wire` and `PlugEnd`, `Value` of a
  `Number`, `LimitBar`, `WordSwitch`, `PanelButton`, `Choice`, `Tile`, `Dip`, `Pin`, `Lane`, `Steps`, `TextEntry`,
  `Tick`, `ContactBox`; a circuit board from data (`board/`: `Board`, `BoardPicture`) and a USB-C plug from its front
  (`PlugFront`); the panel as a card (`panel.rs`), a line (`line.rs`) and a strip (`strip.rs`). All take one
  `State` (`state.rs`) and only ask (`asked.rs`); colours and marks in `look.rs`, tooltip, focus and names in
  `base.rs`; `gallery/` draws all of them in every state, `gallery/power.rs` is the panel to copy.
- `ve_graph/` — the graph canvas: `Graph` of nodes, edges, hyperedges and clusters (`model.rs`), the
  force-directed `Layout` in own code (`layout/`), `GraphView` with pan, zoom, hover and selection (`view/`).
- `ve_picture/` — pictures of the app from its own frame: `take` and `answer` (`camera.rs`), every frame for a film (`reel.rs`), the frame with its widgets
  (`shot.rs`), crop, blanks and PNG (`cut.rs`), the drawing tools (`drawing/`,
  `outline.rs`, `mark.rs`), a menu's place (`beside.rs`), where a tile is (`place.rs`), what the widgets say they hold
  (`context.rs`) and the blanking by it (`blank.rs`).
- `ve_report_ui/` — the window of a bug report on `vhrd_report`, the report as a file with its reader and sender, which has a
  repository of its own (github.com/vhrdtech/vhrd_report): `Draft` (`draft.rs`: the parts and what leaves), the ways out
  (`ways.rs`), the send on a thread (`sending.rs`), every part whole (`body.rs`, `rows.rs`, `picture.rs`), `Outside` for a
  report from a stranger (`outside.rs`). It only asks (`Request`); the app saves, sends and opens.
- `ve_ruler/` — the rules of a ruler, no egui: exact time (`exact.rs`), calendar (`date.rs`), steps (`ladder.rs`), ticks
  (`comb.rs`), labels (`fit.rs`, `labels.rs`), the pointer's tag (`tag.rs`), `text.rs`. `ve_ruler_ui/` paints it. eventfull's timeline
  is to use both: a change must keep its pictures.
- `ve_chart/` — the core of every chart, no egui, no GPU: `Chart` (`chart.rs`), its data with extremes per level (`data/`),
  scales and planes (`scale.rs`, `place.rs`), `ticks/`, `Layout` (`layout/`), the reduction to pixels (`draw/`), names
  (`labels.rs`), the axes (`layout/axes.rs`: lines, arrows, names, on `ve_ruler`; the pointer's tag in `layout/tag.rs`), `Scene` (`scene.rs`), `svg.rs`, `hit.rs`, the part shown (`view.rs`), the way from mark to mark (`walk.rs`), the checker (`check.rs`). Floats only through `math.rs` (libm).
  `ve_chart_benchmarks/` times 10 million points and checks that a warm frame allocates nothing.
  The Touchstone reader of `ve_chart_kinds` has the fuzz target `touchstone`.
- `ve_chart_doc/` — a chart as a JSON document (`document.rs`): the values as written (`tree.rs`), fields with their
  schema from one macro (`take.rs`), tables and units (`table.rs`, `units.rs`), looks (`look.rs`), what was read
  (`read.rs`), PNG and PDF (`print.rs`). A new kind of `ve_chart_kinds` gets its inputs in `src/kinds/`, a line in
  `kinds.rs` and an example in `examples/`. Fuzz target `chart_doc`.
- `ve_chart_ui/` — a chart in egui: `ChartView` (`view/`: the wheel, box and keys in `input.rs`, what lies over the marks
  in `overlay.rs`, a device's motion in `steer.rs`, names and tags of the axes in `axes.rs`), its `Card` (`card.rs`), `ChartPainter` (`painter.rs`, shapes as
  meshes in `pencil.rs`), the theme's colours (`colours.rs`), a look for a legend (`swatch.rs`), the wheel read with an
  app's keys (`turn.rs`; the keys are in `ve_chart/src/wheel.rs`).
- `ve_chart_typst/` — the Typst package `scopewright-charts` (`package/lib.typ`) and its wasm plugin on `ve_chart_doc`
  (`src/plugin.rs`: the protocol, a crate with unsafe code). A new kind gets a line at the end of `lib.typ` and its name
  in `package/README.md`. Its tests build the plugin and run `typst` where it is installed.
- `ve_board/` — the rules of a board, no egui: `Board` of blocks on a `Grid` or a `Free` page (`board.rs`, `place.rs`), a deed
  as a `Change` with its preview (`change.rs`), who makes room and how (`grid.rs`, free cells in `room.rs`), snapping
  (`free.rs`), undo (`editor.rs`), a broken file put right (`repair.rs`). What is kept has whole numbers only.
- `ve_board_ui/` — a board in egui: `BoardView` (`view.rs`: the frame, the blocks, keys, what was asked), a block in the
  hand (`hand.rs`), the tools and menus on a block (`tools.rs`), the bar (`bar.rs`), what it draws (`paint.rs`) and says
  (`words.rs`), distances (`look.rs`).
- `ve_diagram/` — the layered diagram, on `ve_graph::canvas` and `ve_device`'s `State`: `Diagram` (`model.rs`), what a
  node looks like inside (`boxes.rs`), `Layout` (`layout/`: per frame `columns`, `order`, `place`, `route`), the shapes
  that canvas and SVG share (`picture.rs`, `svg.rs`), `DiagramView` (`view.rs`).
- `ve_terminal/` — a terminal's screen, fed with bytes by its host: the grid on alacritty_terminal (`model.rs`,
  `shared.rs`), the rows the painter reads (`snapshot.rs`, `status.rs`), the painter (`paint.rs`, `boxes.rs`,
  `fonts.rs`, `symbols.rs`), input as bytes (`input.rs`, `keys.rs`, `kitty.rs`, `mouse.rs`, `paste.rs`), `select.rs`,
  `search.rs`, `links.rs`, the widget (`view.rs`). alacritty's types stay inside the crate.
- `ve_pty/` — a program in a PTY on a thread of its own: `start.rs`, the loop in `reader.rs`, `end.rs`. Its one unsafe
  call registers the PTY with the poller; one of the crates with unsafe code. Not a web crate (processes).
- `ve_demo/` — every crate's demo in one app on the `ve_app` shell, run by `ve_native::run_windows` (`ve_demo --page NAME`): the crates' pages in
  `src/pages/`, grouped by crate in the shell's navigation list, made when first shown; the kittests in `tests/it/`
  (bits, board, chart, diagram, frame, graph, settle, pie, terminal). A crate's own example stays only where it needs its own window (backdrop
  transparency, ve_phosphor) or is a test fixture (ve_app's shell and slots demos).
- `style_book/` — the style book (`zensical.toml`, `just book`): pages on the parts, their pictures and code from
  `ve_demo/tests/it/style_book/`. A part that changes its look gets `just book-pictures` in the same commit.
- `ve_basics/` — build info, non-selectable labels, hover cross-reference highlight, the fold for the rest of a
  cut list (`FoldRest`), a draft with bounded undo (`Draft`), startup crash guard, the worker's snapshot for
  `ui()` (`snapshot.rs`), the wake of the window from a thread (`repaint.rs`: a thread holds a `Repainter`, never an
  `egui::Context`; BAS-20), calls as `im_promise` promises with the panel's `Feed` and `status` (`calls/`), the
  frame recorder (`perf/`: the `FrameRecorder` trait, the ring behind it in `ring/`, its reads in `ring/read.rs`).
  `ve_basics_benchmarks/` measures what the recorder costs; `ve_alloc_count/` is the counting allocator, one of the
  crates with unsafe code (the workspace forbids it).
- `ve_pinch/` — a trackpad pinch on Wayland as egui's zoom (`Pinch`, one per window): the pointer gestures protocol bound on winit's
  own display, read by a thread of its own (`wayland.rs`). Its one unsafe call shares that display; one of the
  crates with unsafe code.
- `ve_update/` — the update bar (`UpdateBar` in `bar.rs`): Restart into a newer installed release, the kept releases to
  switch to, a download's progress (`progress.rs`); its data from `ve_release::view::Releases`, the restart in `relaunch.rs` (`Relaunch`, `Placement`), the
  crash notice in `crash.rs`. Not a web crate (processes, files).
- `ve_release/` — the app's own updater, no egui: the signed release manifest and its check (`manifest/`: schema and
  `check` in `mod.rs`, the two keys in `keys.rs`, `PayloadCheck` in `payload.rs`), the archive unpack (`unpack.rs`),
  release folders (`layout/`, on ve_launch's state), the Linux install (`install.rs`). The security core: the updater
  runs downloaded code. Its fuzz targets sit in the root `fuzz/` (outside the workspace, `just fuzz TARGET`), their
  properties in `fuzz/props/`, seeds in `fuzz/seeds/TARGET`, replayed by `tests/it/seeds.rs`. `ve_release_cli/` is the
  `ve-release` command on it: `manifest` writes a release's unsigned manifest from its built packages; `sign` checks
  a draft's attestations and checksums, signs its manifest and publishes it through `gh`; `web-publish` (`sign/web/`) puts its
  web build on a site over rsync. `ve_release_cli_fixture/`
  is its test-only fake `gh` and `keepassxc-cli` with the integration tests, run with stock minisign by
  `.github/workflows/release-sign.yml`.
- `ve_launch/` — the launcher's library, std only and without dependencies: the install's `state.toml` and
  `release.toml` (`install.rs`, `state.rs`, the flat TOML subset in `flat.rs`), the launcher's own update
  (`place.rs`) and the trial (`trial.rs`), which ve_release re-exports; the crash notes (`crash.rs`); the launcher (`launch/`: the watching parent in `watch.rs`, signals in `unix.rs`,
  the console and Windows calls in `windows.rs`; a crate with unsafe code), the release's side (`launched.rs`).
  `ve_launch_fixture/` is its test-only launcher and fake release with the integration tests (unsafe allowed, it
  never ships), run on Windows by `.github/workflows/windows.yml`.
- `ve_self_update/` — the background updater (`SelfManaged` in `managed.rs`, the update bar's source): the state
  machine in `worker/` (the threads of a check and a download in `update.rs`, part files in `part.rs`), HTTPS in
  `fetch.rs`, the serial per channel in `record.rs`, a person's choice in `choice.rs`, `pace.rs`, `schedule.rs`,
  `settings.rs`; `tests/it/` on a loopback HTTP fixture. Not a web crate. It builds C: ring, rustls'
  crypto (the provider with post-quantum key exchange, aws-lc-rs, needs cmake and more C; trust rests on minisign).
- `ve_settings/` — typed layered settings on the settings panel: `Layered` (`layered.rs`) makes a row per entry of
  vhrd_cli's `vc_settings` (value, origin, problem, Reset, why a later layer fixes it), the control per value in
  `row.rs`, the layers' sources in `sources.rs`. Rows are never written by hand per setting.
- `ve_i18n/` — translations (docs/i18n.md): `Domain` per crate (`domain.rs`), the language in use (`language.rs`),
  the check `locales!()` adds as a test (`check/`, native only); `ve_i18n_macros` (`locales!`, `t!`) and the
  runtime share the `.ftl` analysis in `ve_i18n_ftl`. Every text a person sees goes through `t!`.
- `ve_native/` — what every app starts with: the eframe `NativeOptions` (`native_options()`: vsync off on Wayland, where
  a hidden window gets no frame callbacks and a vsync swap would block the loop; `Session` for hosts on raw wgpu) and
  the event loop (`run_native` in `run.rs`, its rules in `pace.rs`: hidden windows neither freeze the others nor
  cost anything; `show_window` for the app's other windows; a broken state file in `mend.rs`). Apps and examples use both, never
  `NativeOptions::default()`, `eframe::run_native` or `show_viewport_immediate`. `run_windows` (`windows/`) is the loop
  of windows that do not wait for each other: `WindowApp`, `Windows`; a thread per window on Wayland (`threads/`:
  `window.rs`, its rules in `pace.rs`, `painter.rs`, `store.rs`), eframe elsewhere (`hosted.rs`). `ve_native_fixture/`
  is its test-only app of two windows, with the tests on a headless sway of their own.
- `ve_os/` — process and OS facts from procfs, egui only behind the feature `egui`: UI-thread faults (`stat.rs`),
  VmRSS / VmSwap (`status.rs`), mappings (`smaps.rs`), the own cgroup and `memory.reclaim` (`cgroup.rs`), the swap
  rehearsal (`rehearse.rs`), the sampler of `watch` (`watch.rs`), PSI averages and triggers (`psi/`), the prefetch
  back from swap (`prefetch/`), presence (`presence.rs`) with the Hyprland listener (`hyprland.rs`). `ve_os_cli/` is
  the `ve_os` command on it (`watch`, `prefetch-trial`). Not web crates.
- `ve_template/` — the app template as a command (`new`, `check-answers`, `compare`); the files it renders and the
  agent skill around it live in `egui_app_skill/` (`SKILL.md`, `templates/`, `references/`). A change to what gets
  generated gets a CHANGELOG entry marked `(PLT-2)` with upgrade notes; `cargo test -p ve_template` renders every
  template, and a generated app must pass `just lint && just test` (SKILL.md "Maintaining the template").

New helpers go into a crate of their own with the `ve_` prefix when they have their own dependencies, otherwise
into an existing one. When moving code from an app, port the app to use it in the same piece of work (or add a
task for it) so the copies don't drift.

## Commands

```sh
cargo build --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
just test        # nextest, the doctests, a short run of the fuzz targets; a plain `cargo test` can crash (PLT-13)
just demo        # every crate's demo (cargo run -p ve_demo); `just demo --page bits` starts at one
just book        # the style book into site/, opens without a server; `just book-pictures` draws its pictures again
just install     # the ve_template command onto PATH; works anywhere, uses a release-management tool's stack if present
just check-wasm  # ve_dash, ve_theme, ve_basics, ve_frame, ve_settle, ve_bits, ve_device, ve_graph, ve_ruler, ve_ruler_ui, ve_chart, ve_chart_doc, ve_chart_ui, ve_diagram, ve_board, ve_board_ui, ve_terminal, ve_settings, ve_i18n, ve_picture, ve_report_ui, ve_shell, ve_app, ve_view3d: wasm-clean (PLT-7, PLT-9, PLT-23)
```

Before declaring a change done: build, clippy without warnings, fmt, tests. If you changed UI behavior and can't
run a GUI, say so and describe the manual check.

### Web crates

A web dashboard build (the mesh dashboard app, on wasm32-unknown-unknown) pulls in `ve_dash`, `ve_theme`, `ve_basics`,
`ve_frame` and `ve_settle` (with its `frame` and `serde` features), and can take `ve_backdrop` (BACK-3), `ve_bits` (BITS), `ve_device` (DEV), `ve_graph` (GRAPH), `ve_ruler` with `ve_ruler_ui` (RUL), `ve_chart` with `ve_chart_ui` (CHART), `ve_diagram` (DIAG), `ve_board` with `ve_board_ui` (BOARD), `ve_terminal` (TERM), `ve_view3d` (V3D-9), `ve_picture` (PIC) and `ve_report_ui` (PLT-27, its private way off) on `vhrd_report` (PLT-26, without saving and sending): their code
must never call something that panics in the browser (no OS clock, threads, filesystem or process).
`ve_settings` is one too: a web build shows its settings with every row off, since `vc_settings` writes the user's
file only where one exists, and there is none on wasm32. So is `ve_i18n`: every app's texts go through it.
So are `ve_shell` and `ve_app`, for a web app on the shell (PLT-23): checked with `eframe/wgpu`, the renderer the
app picks; `ve_theme::Look` reads no desktop theme there.
`just check-wasm` clippies these for `wasm32-unknown-unknown` (`ve_backdrop` twice: `--no-default-features`, the CPU
painter for glow, and `--features wgpu`, the shader of a WebGPU bundle; then with `ve_gpu` and `webgl`, both backends in
one bundle, which `ve_gpu::web` picks from (GPU-9)), and each carries its own
`clippy.toml` with a `disallowed-methods` list (`std::time::Instant::now`, `std::time::SystemTime::now`,
`std::thread::spawn`/`sleep`, `std::process::Command::new`, the common `std::fs` functions) so a new unguarded call
fails lint instead of needing a by-hand audit (PLT-9). `web_time::Instant`/`SystemTime` are the sanctioned
replacements (native: a re-export of `std::time`, web: `Performance.now()`/`Date.now()`) — because they resolve to
the same path as `std::time` on native, clippy still flags them, so the few legitimate call sites (and native-only
test/example code that never ships to wasm, e.g. `ve_backdrop`'s wallpaper
lookup, which is cfg'd off on wasm32) carry a local `#[allow(clippy::disallowed_methods)]`
with a short reason; a new one needs the same conscious annotation, not a blanket allow.

Not web crates, and why: `ve_widget` (tokio, `typetag` and `inventory`, which need
`ctor` support on wasm; it builds there under `ve_app` but has no lint list), `ve_os` (procfs; it builds under
`ve_shell`, and what the shell calls per frame takes `web_time`), `ve_spacemouse` (a Unix socket and a thread;
it builds there under `ve_view3d`), `ve_gpu` (it builds and is checked there, but has no lint list: `headless`, which takes the time, is native).

## UI guide rules

Every app on vhrd_egui follows the UX guide, [docs/ux-guide.md](docs/ux-guide.md): each rule once, with why, an
example and its source (nothing hidden, disabled things say why, tooltips, hover links, theme tokens and colours,
learned widths, the frame, and the rest). Its egui half,
[egui_app_skill/references/ui-guide.md](egui_app_skill/references/ui-guide.md), has the helper and a snippet for
each rule; read both before writing UI. Change a rule in the guide, its code in ui-guide.md.

## Code conventions

- One egui version for the whole stack (FEATURES.md PLT-1). Keep `egui`/`eframe` in the root
  `[workspace.dependencies]` and don't bump them without saying which apps then need to follow.
- Widgets keep three kinds of state: *seed* (what the user configured, serialized), *visual* (layout and view
  state, serialized) and *transient* (connections, caches, rebuilt in `Widget::init`). Never serialize transient
  state.
- Keep the UI thread free: no blocking I/O inside `ui()`; long work runs elsewhere and is polled per frame.
- Public API gets doc comments; these crates exist to be reused.
- No `unwrap`/`expect` on data from disk, the network or the user.

## Tests

Pure logic: unit tests. UI behavior: headless egui_kittest tests, as egui_tabular does
(`../egui_tabular/tests/ui/`). A bug fix starts with a failing test when the bug can be reproduced in one.

## Commits

Conventional Commits with the crate as scope: `feat(ve_widget): ...`, `fix(ve_macro): ...`, `build: ...`.
Short imperative summary, blank line, body with what and why; reference feature IDs
(`feat(ve_widget): add widget menu builder (WID-3)`).

Commit on your own initiative: work happens on a session branch, each finished step is one commit with FEATURES.md
and CHANGELOG.md updated in it. When the work is done and the user agrees, it lands on main; pushing happens on its
own schedule afterward. Anything that reaches clients (prod deploy, firmware/OTA release, registry publish) still
waits for the user's OK.

## Versions

Landing bumps the version, not each work commit, so any build from main traces back to a release commit:
- Session commits add CHANGELOG entries under `[Unreleased]` without bumping. Landing turns them into the next
  version's section with the manifest bump in one `release: x.y.z` commit: minor for Added/Changed/Removed/Deprecated,
  else patch; major only when the owner says so.
- In a workspace, bump the changed crates by hand on the branch before landing; it then lands without a further
  bump. Docs-only, CI-only and no-behaviour-change refactors land without a bump.
- CLIs print version, git SHA and build time in `--version`, e.g. `tool 0.4.2 (a1b2c3d-dirty, built 3 Oct 2026
  18:20)`: a small `build.rs` without extra crates (`git rev-parse --short HEAD`, `-dirty` when
  `git status --porcelain` isn't empty, `rerun-if-changed` on `.git/HEAD` and `.git/index`, `unknown` without
  git). Firmware reports the same through `fw_info`. When touching a CLI that lacks it, add it.
