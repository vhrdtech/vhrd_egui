# vhrd_egui features and roadmap

This file is the single source of truth for what vhrd_egui does, what is broken and what is planned, for humans
and AI agents alike. [CHANGELOG.md](CHANGELOG.md) records what changed and when; this file records the current
state.

Last full review: 3 Dec 2026 (commit `cd375e1`, 0.41.1). Statuses and names were checked against the code.

## How to use this file

- **Status** of each item:
  - ✅ done
  - 🚧 in progress or partially done (the note says what is missing)
  - 🐛 implemented, but with known bugs
  - ⬜ stub: types or API exist but do nothing yet
  - 📋 planned
  - 💡 idea, not committed to
  - ⛔ blocked (the note says on what)
  - 🔍 probably done or obsolete, needs a check before closing
- **IDs** (`WID-2`, `EXT-3`) are stable: never renumber or reuse one. New items take the next free number of their
  area. Use the ID in commit messages, CHANGELOG entries and code `TODO`s (`// TODO(WID-3): ...`).
- **Shape**: an item's first line holds its status, ID and slug in bold (`**WID-3 slug**`) and a one-line summary.
  A short list under it says what it does, where it lives (`Code:`), how it is tested (`Tests:`), what is missing
  (`Missing:`), what triggers a bug (`Bug:`) and its references (`Refs:`). History belongs in the CHANGELOG.
- Items are grouped by area and sorted by ID within it.
- When finishing work, update the item in the same commit: mark it ✅ and add a pointer (crate, module, test).
  Don't delete done items. Items that turn out obsolete go to [Dropped and superseded](#dropped-and-superseded)
  with a one-line reason.
- A bug you find but don't fix gets an entry (🐛 on the feature, or a new item) with what triggers it.
- Small code-level gaps stay as `TODO` comments; only those that limit users or block a feature get an item.

## Crates

| Crate | Role |
|---|---|
| `ve_widget` | `Widget` trait (with its frame hooks), `WidgetInfo` registry, shared `Context`. |
| `ve_macro` | Proc macros for widget implementations (`svt!`). |
| `ve_basics` | Small basics every app wants: build info, the app menu on the version badge, label selectability, hover cross-reference highlight. |
| `ve_native` | The eframe `NativeOptions` every app starts from: vsync off on Wayland, where a hidden window would block the event loop. |
| `ve_theme` | The design system: brand tokens, dark and light egui styles, fonts and type scale, icons, `UiExt` helpers, gallery. |
| `ve_shell` | The application shell's chrome on a plain `egui::Context`, without eframe or winit (CHR-14): top bar, two side panels and bottom bar (CHR-11), the app's slots and centre split, the app menu, Settings / About / Debug windows, quit dialog, state through `Load` / `Save`. |
| `ve_app` | The shell of eframe apps on `ve_shell`'s chrome: tiles of framed widgets that can float or move to other OS windows, or the app's own view, persisted layout; the eframe adapters for an app that keeps a `ve_shell::Shell` itself. |
| `ve_dash` | btop-style dashboard building blocks: theme, sparkline, meter, status light, stat tile, titled panel. |
| `ve_backdrop` | Animated app background: a grid of dots or squares reacting to the pointer and to widget frames; wgpu shader with a CPU-painted fallback. |
| `ve_phosphor` | GPU digital-phosphor scope view (compute-shader sweeps, persistence, log tone map up to an HDR peak), an HDR host on an `Rgba16Float` surface, the demo. |
| `ve_frame` | The frame every widget sits in: header (LED, title, ⓘ, width and height switches, menu), body scroll, footer, sides, hexagon shape, moves between grid, window, OS window and machine. |
| `ve_settle` | Physics layout prototype: bodies that settle under gravity, home springs, walls and contacts; no dependencies. With the feature `frame`: `ve_frame` widgets on the bodies. |
| `ve_spacemouse` | 3D mouse input through spacenavd (pure-Rust socket client), axis mapping with a guided calibration, a pie menu on the device's buttons. |
| `ve_view3d` | 3D view of meshes, edges and marks: offscreen wgpu render with depth and 4x MSAA, orbit camera with preset views, CPU picking with a BVH, the SpaceMouse on six axes. |
| `ve_settings` | Typed layered settings on the settings panel: the rows made from vc_settings entries, with value, origin, problem and Reset. |
| `ve_update` | The update bar of a native app: a newer installed release and Restart, the kept releases to switch to. |
| `ve_release` | Releases of a native app for its own updater: the signed release manifest and its check (CHR-47), safe unpack, release folders, trials and the Linux install (CHR-48); no egui. |
| `ve_launch` | The launcher of an installed native app (CHR-50) and the install's `state.toml`, `release.toml` and trial it reads; std only, no dependencies. |
| `ve_self_update` | The background updater of a native app that installs itself (CHR-51): scheduled checks, rustls downloads, the update bar's source. |
| `ve_release_cli` | The `ve-release` command: writes a release's unsigned manifest (CHR-52), signs and publishes the release (CHR-56) and its web build (CHR-70). |
| `ve_gpu` | wgpu building blocks for egui widgets: paint-callback plumbing, an instanced shape batch, range columns, a headless harness. |
| `ve_bits` | Bit layouts: every bit of a buffer or register coloured by its field, a field table, editing. |
| `ve_device` | The controls of a device panel, each in every state: switch in a wire, value, limit, choice, dip, pin, lane, steps. |
| `ve_graph` | Graph canvas: nodes, edges, hyperedges and clusters on a force-directed layout, pan, zoom, hover, selection. |
| `ve_picture` | Pictures of an app from its own frame with the widgets on them, passwords blanked, and tools to point at anything. |
| `ve_report_ui` | The window of a bug report on `vhrd_report`: every part whole with its switch, an issue, a private send or a file, and a read-only view of a report from outside. |
| `ve_board` | The rules of a board without egui: blocks on a grid or freely in points, moved, stretched, packed, undone, put right. |
| `ve_board_ui` | The hand and the picture of a board in egui: drag, stretch, keyboard, motion, tools on a block. |
| `ve_ruler` | The rules of a ruler without egui: exact time, the ladder of steps, tick lengths, labels that fit, the pointer's tag. |
| `ve_ruler_ui` | Paints a ruler of `ve_ruler` with egui: ticks on whole pixels, labels, the pointer's tag. |
| `ve_chart` | The core of every chart, without egui or a GPU: scales, ticks with units, marks, panes, names, hit test, reduction to pixels, SVG, a checker. |
| `ve_chart_benchmarks` | Benchmarks of `ve_chart`: frames and hit tests of 10 million points against 1 ms; a warm frame's allocations. |
| `ve_chart_kinds` | Ready kinds of charts over `ve_chart`: analog, timing, radio, the sciences. Numbers in, a chart and its readings out. |
| `ve_diagram` | Layered diagram: nodes with rows and ports in nested frames, right-angled edges clear of them, switches, SVG export. |
| `ve_terminal` | A terminal's screen: escape codes onto a grid with scrollback, painted in the theme's colours, with keys, selection, search and links. |
| `ve_pty` | A program in a pseudoterminal on a thread of its own; one unsafe call. |
| `ve_demo` | Every crate's demo in one app on the `ve_app` shell, one tab per crate; the kittests built on the demos. |
| `ve_alloc_count` | A counting global allocator, process-wide; unsafe code, as in `ve_pinch` only. |
| `ve_pinch` | A trackpad pinch on Wayland as egui's zoom, through the pointer gestures protocol on winit's own connection; one unsafe call. |
| `ve_basics_benchmarks` | Benchmarks of `ve_basics`: the frame recorder's cost per frame and per scope, on and off. |
| `ve_theme_benchmarks` | Benchmarks of `ve_theme`: the first raster of an SVG icon per size. |
| `ve_gpu_benchmarks` | Benchmarks of `ve_gpu`: frames of shape batches and range columns, per step and on the GPU, and a warm frame's allocations. |
| `ve_os` | Facts about the process and the OS from procfs: UI-thread page faults, resident and swapped memory, mappings, the own cgroup, the swap rehearsal. |
| `ve_os_cli` | The `ve_os` command: `watch` follows any process's main-thread faults, CPU and swap. |
| `ve_template` | The app template as a command: `new`, `check-answers`, `compare`, `version` (`egui_app_skill/`). |
| `ve_i18n` | Translations: a Fluent domain per crate, the compile-checked `t!` lookup, the language in use with English under it, the locale check. |
| `ve_i18n_ftl` | The `.ftl` analysis `ve_i18n`'s macros and its check share: ids, attributes, variables, terms, plural selectors. |
| `ve_i18n_macros` | `ve_i18n`'s proc macros, `locales!` and `t!`; used through `ve_i18n`. |

## Platform (`PLT`)

- 🚧 **PLT-1 one-egui-version**: one egui, eframe and egui_kittest version for every crate and app on the vhrd egui
  stack.
  - Pin: the root `[workspace.dependencies]`, egui / eframe / egui_kittest 0.38 (egui_tiles 0.19 with them).
  - On the pin: vhrd_egui, egui_tabular 0.2, an in-house app and the mesh dashboard app.
  - Policy for apps: `egui_app_skill/references/stack.md`; what an app changes for 0.38:
    `egui_app_skill/references/egui-0.38.md`.
  - Missing: eventfull and two more in-house apps finish their port from 0.33.
- 🚧 **PLT-2 app-template-skill**: an agent skill and the `ve_template` command that generate a vhrd egui app and
  keep it upgradable.
  - Skill: `egui_app_skill/` (`SKILL.md`, `templates/`, `references/`); supersedes eframe_template.
  - Command: `ve_template` with `new`, `new --answers`, `check-answers`, `compare`, `version`; `ve_template/src/`.
  - A generated app has ve_basics (build info, labels, hover link, startup guard, app menu), ve_native, ve_theme,
    app id, icon, `.desktop` file and `just install`, `build.rs` and `--version`, egui_kittest tests with a wgpu
    snapshot, a justfile and AGENTS / FEATURES / CHANGELOG skeletons.
  - It starts with `ve_native::run_windows`, its `App` is a `WindowApp` (PLT-25).
  - Comes back from swap: `ResumeGuard` in `WindowApp::logic`, content through `resume::part`, a trim after a long hide
    (`templates/src/app.rs.j2`; CHR-32, BAS-13).
  - `ve_app.json` records the template version and commit, the answers, upgrades, rejected changes and nuances,
    for upgrades and adoption.
  - Tests: unit tests in `ve_template/src/` (`every_template_renders`, `names_are_validated`,
    `record_round_trips`, `an_app_starts_on_windows_that_do_not_wait`); a generated app must pass `just lint && just test` (SKILL.md "Maintaining the
    template").
  - Missing: `--layout shell` on `ve_app` (WID-8; `ve_template/src/generate.rs` still refuses it), a run of the
    Windows console output (PLT-6).
- 🚧 **PLT-3 tests-and-ci**: headless egui_kittest tests with wgpu image snapshots for the UI crates.
  - `ve_dash/tests/ui.rs` (with `ui/bar.rs`, `ui/bar_items.rs`): AccessKit queries for labels and tooltips,
    snapshots in `ve_dash/tests/snapshots/`, updated with `UPDATE_SNAPSHOTS=1`.
  - `ve_app/tests/ui.rs` and `ve_app/tests/ui/chrome.rs`: menus, the open-widget menu from the registry, the quit
    dialog, persistence, frame recording; snapshots `shell`, `shell_tokyo_night`, `slots_*`.
  - Missing: CI.
- ✅ **PLT-4 crash-recovery**: a start that died before its first frame moves the saved state aside.
  - `ve_basics::StartupGuard`: a marker file in the app's storage dir, written before the window opens, removed
    after the first frame.
  - Found at startup: `app.ron` moves to `app.ron.broken-<unix seconds>` and `recovered` names it; the template's
    top bar says so once.
  - Code: `ve_basics/src/startup_guard.rs`; wired in the template's `main.rs`.
  - Tests: `ve_basics/src/startup_guard.rs` (`stale_marker_moves_state_aside`, `clean_start_leaves_state_alone`,
    `no_dir_is_a_noop`).
- ✅ **PLT-5 egui-skill**: `egui_app_skill/SKILL.md` carries the rules for writing and testing egui apps on the
  stack.
  - UI guide rules with code: `references/ui-guide.md` (tooltips, hover highlight, labels, segments, theme
    tokens).
  - egui_kittest testing rules: `references/kittest.md` (clicks, typing and snapshots, headless).
  - Version policy: `references/stack.md`; launcher icon, app id and the upgrade flow: `references/upgrade.md`.
  - Installed by a symlink into the agent's skills directory, like `firmware_template_skill`.
- 🚧 **PLT-6 windows-console-output**: the template's `--version` attaches to the parent console before printing,
  so a release build without a console window still reaches the terminal.
  - `AttachConsole(ATTACH_PARENT_PROCESS)` through windows-sys, in `egui_app_skill/templates/src/main.rs.j2`.
  - Missing: a run on Windows.
- ✅ **PLT-7 wasm-clean-dash-crates**: `ve_dash`, `ve_theme` and `ve_basics` call nothing that panics on
  `wasm32-unknown-unknown`.
  - `ve_dash::Sparkline`'s hover readout and `ve_basics::StartupGuard` take the time from `web-time` (native: a
    re-export of `std::time`; web: `Performance.now()` / `Date.now()`).
  - The remaining `std::fs` uses are in tests or in `ve_theme/build.rs`, which runs on the host.
  - `just check-wasm` clippies the crates for `wasm32-unknown-unknown` and runs in `just lint`; PLT-9's
    `disallowed-methods` lists catch a new runtime call.
- 🐛 **PLT-8 template-wasm-build**: a generated app does not compile for `wasm32-unknown-unknown`.
  - Bug: `egui_app_skill/templates/src/main.rs.j2` calls `eframe::storage_dir(APP_ID)` for
    `ve_basics::StartupGuard::begin` (PLT-4) unconditionally; eframe has `storage_dir` only off wasm32.
  - Fix: `cfg(not(target_arch = "wasm32"))` around the call, `None` on the web (as an app without a storage
    dir).
- ✅ **PLT-9 wasm-gate-frames**: `just check-wasm` also gates `ve_frame` and `ve_settle`, so a web dashboard can
  take the widget frame and the physics layout.
  - `ve_settle` is checked with its `frame` and `serde` features; `ve_backdrop` twice (BACK-3).
  - Each web crate has a `clippy.toml` with a `disallowed-methods` list: `std::time::Instant::now`,
    `std::time::SystemTime::now`, `std::thread::spawn` / `sleep`, `std::process::Command::new` and the common
    `std::fs` functions, listed by hand.
  - `web_time` resolves to `std::time` on native, so clippy flags it too: each legitimate call and native-only
    test or example carries a local `allow` or `expect` of `clippy::disallowed_methods` with a reason.
  - Code: `justfile` (`check-wasm`), the crates' `clippy.toml`, AGENTS.md "Web crates", `ve_frame/README.md` "On
    the web" (`Dock::show_viewports` falls back to embedded windows; `ViewportCommand::CursorPosition` does
    nothing there).
- ✅ **PLT-10 ux-guide-page**: `docs/ux-guide.md` states every UI rule once, with why, an example and its source.
  - Section 2 holds the rules every UI shares; the vhrd_cli CLI guide links to it.
  - `egui_app_skill/references/ui-guide.md` holds the egui code per rule and links back; AGENTS.md "UI guide
    rules" points to both.
  - Refs: ops#3nov-0804b.
- ✅ **PLT-11 wayland-safe-native-options**: `ve_native::native_options()`, the eframe options every app starts
  from, turns vsync off on Wayland.
  - Wayland (`WAYLAND_DISPLAY` or `WAYLAND_SOCKET` set and not empty, as winit picks): glow `vsync` off, wgpu
    `PresentMode::AutoNoVsync`; X11, Windows and macOS keep vsync.
  - Why: wlroots compositors such as Hyprland send no frame callbacks to a window on a hidden workspace, so a
    vsync swap blocks the event loop and trips the "not responding" dialog.
  - Features `glow` and `wgpu` pick the renderers it sets; `Session`, `options_for` and `present_mode` serve hosts
    that drive wgpu themselves (`ve_phosphor`).
  - Used by every example, the template (`main.rs.j2`) and `ve_phosphor`'s host. Code: `ve_native/src/lib.rs`.
  - Tests: unit tests per session in `ve_native/src/lib.rs`; `ve_native/tests/env.rs` reruns itself with
    `WAYLAND_DISPLAY` set and unset.
  - The loop without frame callbacks: PLT-24's tests, on a headless compositor.
- ✅ **PLT-12 requirements-follow-version**: every path dependency between members names the workspace version, so
  apps taking the crates from git resolve them.
  - Form: `ve_basics = { path = "../ve_basics", version = "0.41" }`; cargo resolves each requirement against the
    member's version.
  - `just lint` first runs `cargo metadata --locked`, which fails, named by cargo, on a requirement the version
    does not meet.
- 🐛 **PLT-13 vulkan-loader-crash**: kittest binaries crash in the Vulkan loader when harnesses on parallel test
  threads each create a wgpu instance.
  - Bug: concurrent `vkEnumerateInstanceExtensionProperties` (wgpu_hal `desired_extensions`, from
    `egui_kittest::wgpu::create_render_state`) jumps to a null pointer in libvulkan, with Mesa and the NVIDIA
    ICD.
  - `ve_dash`'s `ui` binary segfaults in 7 to 10 runs of 20 under `cargo test`, after every test reported ok;
    nextest (a process per test) does not race. `ve_demo`'s `it` binary crashes the same way in 2 runs of 5
    (main at 0.74.0).
  - `just test` runs nextest, so it does not race; a plain `cargo test` still can.
  - Fix: one wgpu instance per test process, shared by the harnesses (`WgpuSetup::Existing`), through a test-only
    crate.
- ✅ **PLT-16 snapshots-alone-and-workspace**: a crate's kittest snapshots come out the same tested alone
  (`cargo nextest run -p CRATE`) and in the workspace. Alone, egui went without its `default_fonts` (the emoji and
  symbol fallbacks), which the workspace turns on through eframe, so glyphs like ⚙ were missing and seven
  `ve_theme` panel snapshots and the props snapshots differed.
  - Every crate with kittests takes egui with `default_fonts` and `monochrome_emoji_fonts` as a dev-dependency, as every
    app has them. egui 0.38 keeps the fallbacks behind the second one; `ve_theme`'s feature `fonts` turns it on.
- ✅ **PLT-14 one-demo-app**: `ve_demo` shows every crate's demo in one window on the `ve_app` shell, its pages
  grouped by crate: the shell's parts first (top bar, bottom bar, settings, tiles), then the theme's
  widgets, property panel and icons, dashboard, frame playground, physics layout, backdrop, 3D view, SpaceMouse, bit
  layouts.
  - The pages are the places of the shell's navigation list (CHR-18), each with its icon, under a caption per
    group, with a light that is on once the page is made; the picked one fills the centre. The top bar and bottom
    bar pages drive the window's own bars; the side panels are the window's own two, the right one showing every
    row state. The tiles page is the
    shell's own tiles of three small widgets (`pages/tiles/`), each tile under the frame-header tab bar (WID-14). A page is made the first time it shows: the SpaceMouse pages open their socket then, the GPU pages
    take their window's wgpu state (`ve_native::render_state`). The shell owns theme, density and the panel; pages follow them. The top bar holds
    the one theme switch and the one command palette: no page draws its own.
  - `ve_demo --page NAME` starts at a page, `--socket PATH` points the SpaceMouse pages at another spacenavd,
    `--version` names the commit; completion through `COMPLETE=bash ve_demo`. The 3D view's camera is saved.
  - Kept apart: `ve_backdrop`'s `backdrop_playground` (real window transparency needs its own window; the page shares
    its `Playground`), the `ve_phosphor` binary (its own HDR host), ve_app's `shell_demo` and `slots_demo` (fixtures
    of ve_app's tests, which ve_demo cannot be without a dependency cycle).
  - Code: `ve_demo/src/lib.rs` (`Demo`, `App`, `places`), `ve_demo/src/pages/` (`Key`, `PAGES`, `Start`, `Page`).
  - Tests: `pages::tests` (every page has its place and command-line name); `ve_demo/tests/it/` holds the kittests
    built on the pages (`bits.rs`, `frame.rs`, `settle.rs`, `pie.rs`) and the app's (`shell.rs`: every page from
    `--page`, a pick in the list, no page palette or theme switch, snapshots `nav_open`, `nav_rail`).
- ✅ **PLT-15 screen-reader-feature**: the workspace takes eframe, egui and egui_kittest without default features;
  `ve_app`'s `screen_reader` feature (default on) forwards eframe's `accesskit`.
  - Why: AccessKit pulls the D-Bus stack (zbus) into every app and a clean build gets slower.
  - Off: `ve_app = { ..., default-features = false }`; `cargo tree -p ve_app --no-default-features -e normal -i zbus` is empty.
  - Each crate names what it uses: libraries only `persistence` where needed, examples and tests
    `default_fonts`, `wayland`, `wgpu`, `x11`. `ve_native` takes the workspace's eframe.
  - `clipboard` is on in the workspace's eframe: since 0.38 the system clipboard is a feature of its own.
  - Not carried over from eframe's defaults: `links`, `web_screen_reader` and `winit/default` (apps choose them).
  - Left: tests and examples of `ve_app`, tests of `ve_settle` and `ve_demo` use `egui_kittest/eframe`, which turns
    AccessKit on in their dev builds.
- 🚧 **PLT-17 ime-echo-filter**: `ve_native::ImeEchoFilter` drops the input method's empty preedits and commits
  while nothing is being composed, so an echo no longer counts as input that paints the next frame.
  - Cause: with a text field focused, egui-winit sends the field's place to the input method on every frame with
    input. fcitx5 behind Hyprland answers each time, and winit turns the answer into an empty `Preedit`. The app
    repaints without end while a field has the focus; heavy frames then starve the loop into "not responding".
  - An empty one that ends a composition passes, so cancelling one still clears it.
  - `ve_app::Shell` runs it from `eframe::App::raw_input_hook`; a wrapper forwards that hook (`ve_demo`'s `App`).
  - Code: `ve_native/src/ime.rs`, `ve_app/src/lib.rs`, `ve_demo/src/lib.rs`. Tests: unit tests in `ime.rs`.
  - Left: the template's `App` (`egui_app_skill/templates/src/app.rs.j2`) does not run it yet.
  - No test drives a real input method.
- ✅ **PLT-21 wayland-pinch**: `ve_pinch::Pinch` turns a trackpad pinch on Wayland into `egui::Event::Zoom`, so
  `zoom_delta` sees it as on macOS.
  - Cause: winit 0.30 makes a pinch event only on macOS and iOS. A Wayland compositor sends a pinch only through
    `zwp_pointer_gestures_v1`, and only to the client whose surface has the pointer, so a second connection gets none.
  - `Pinch::start(ctx, window)` takes eframe's `CreationContext` or a winit `Window`. It binds the gestures and the seat's pointer on winit's own display (`Backend::from_foreign_display`,
    the crate's one unsafe call), on an event queue a thread of its own reads; each step wakes the context.
    `Pinch::feed` adds the zoom since the last frame to the raw input. eframe keeps the display open while the app
    lives; the drop stops and joins the thread.
  - Each window has a `Pinch` that keeps only the pinches over its own surface.
  - `ve_app::Shell` starts and feeds it in each of its windows; an app on `ve_shell` alone does both itself.
  - Code: `ve_pinch/src/lib.rs`, `ve_pinch/src/wayland.rs`, `ve_app/src/lib.rs`. Tests: unit tests in `lib.rs`; in
    `wayland.rs` the reader binds on a display shared with the test's own connection, on the session's compositor
    (skipped off Wayland); `a_pinch_zooms_only_the_window_it_is_over`.
  - Left: X11 (XInput 2.4 gestures) feeds nothing, and neither do the other windows that eframe draws. No test drives a real pinch.
- ✅ **PLT-23 wasm-shell-app**: `ve_shell` and `ve_app` build for `wasm32-unknown-unknown`, so a web app runs on the
  shell.
  - Cause: `ve_theme::Look` (THM-18) and `omarchy_colors_path` were cfg'd off on wasm32, and `ve_shell` keeps a
    `Look`. Now `Look` builds everywhere; on the web it reads no file and starts no thread, so the desktop source gives
    the brand colours.
  - The shell's presence and trims take the time per frame from `web_time::Instant` (in `ve_os::presence`,
    `prefetch`, `watch` too): std's clock panics in the browser.
  - `just check-wasm` clippies both with `eframe/wgpu`, the renderer an app picks; both have the web crates'
    `clippy.toml`.
  - Left: no test runs the shell in a browser; `ve_os` reads procfs there and gets errors, not panics.

- ✅ **PLT-24 hidden-windows**: `ve_native::run_native`, in place of `eframe::run_native`: on Wayland each window goes
  on while another one is hidden.
  - Cause: eframe draws a `show_viewport_immediate` window inside the main window's frame; winit holds that frame
    until the compositor's frame callback, and a window on a hidden workspace gets none. With the main window
    hidden plain eframe stood still: 0 frames of any window and 0 runs of `App::logic`.
  - The runner wraps eframe's `create_native` handler, no fork. A redraw asked for that does not come in 170 ms marks
    its window hidden (`WindowEvent::Occluded`); the next one that comes marks it seen. While the main window is
    hidden, a seen window's redraw runs the main one's frame, unpainted; with all hidden only `App::logic` runs, at
    most ten times a second.
  - A main window at rest is found hidden too: a redraw that eframe leaves to the main window's frame counts as a
    wish for that frame.
  - `show_window` in place of `show_viewport_immediate`: a hidden window is neither run nor painted (`Dock` uses it).
  - A window is painted again only once the frame callback of its last frame came. On OpenGL (EGL) Mesa's present
    waits for that callback without a limit, `AutoNoVsync` or not, so painting a window just hidden stopped the event
    loop until it was seen again, and Hyprland called the app not responding.
  - A window on `show_viewport_immediate` itself has no such guard: it is painted while hidden, and on OpenGL the app
    then stands still while the main window is seen.
  - X11, Windows and macOS: `eframe::run_native` as it is.
  - Measured on a headless sway at 60 Hz, frames a second of the main and the other window, before → after: main
    hidden 0 → 57; other hidden 62 of both → 62 of the main one alone; all hidden 0 runs of `logic` → 10, 1 ms of CPU
    a second.
  - Code: `ve_native/src/run.rs`, `pace.rs` (the rules, without winit), `textures.rs`, `window.rs`.
  - Tests: unit tests there; `ve_native_fixture/tests/it/` on a sway of its own (skipped without sway or a GPU), and on
    a Hyprland nested in it whose windows are tabs of one group (`hyprland/`); on OpenGL and Vulkan;
    `just hidden-windows` prints the rates, plain eframe first.
  - An error of eframe while the app runs is only in the log; `run_native` tells it from a quit by the main window
    that is still open, and returns an error that names the log. No test makes the graphics fail.
  - Left: work that must go on with every window hidden has to be in `App::logic`; `ui` does not run then.
- 🚧 **PLT-25 window-rates**: each OS window repaints at its own rate and only when it has something new, and a slow
  one does not slow the others. Why and the measurements: [docs/design/window-threads.md](docs/design/window-threads.md).
  - ✅ `ve_native::run_windows` (`ve_native/src/windows/`): a window is a `WindowApp`, opened by `Windows::open` from any
    thread. On Wayland with wgpu each has a thread and an egui `Context` (`threads/`); elsewhere eframe hosts them
    (`hosted.rs`) and they keep one rate.
  - ✅ The windows share one GPU device. wgpu refuses to fit a surface to its window while another thread submits, and
    on OpenGL panics when a second painter lists the adapters: `threads/painter.rs` keeps the two apart and lists them
    once.
  - ✅ A window paints only on a redraw that winit let go after its last frame (`threads/pace.rs`). A paint before that
    can wait for the compositor while it holds the OpenGL context, and wgpu panics in another window after 1 s.
  - ✅ `ve_app::Shell` and `ve_frame::Dock` on it (WID-24, FRM-26).
  - ✅ `ve_demo`, the examples of `ve_app` and the app template on it (WID-24, PLT-2).
  - ✅ `ve_native::render_state(ctx)`: the GPU of the window a context draws, for a widget that came from another one.
  - Tests: `ve_native_fixture` runs PLT-24's on each loop, and a slow neighbour, opening again, typing, pasting, a
    screen reader and a resize while hiding on threads.
- ✅ **PLT-26 bug-report**: a report of any app as one file that a person sees whole before it is saved or sent.
  - ✅ The file: a zip, `manifest.ww` first, a readable `report.md`, then the parts that are on. `pack` names the part
    that is over a limit; `Packed::save` writes whole or not at all.
  - ✅ The reader takes every byte as an attacker's: limits hold while unpacking, sizes and names of the file are not
    trusted, a newer format is an error, hidden characters are made visible, pictures are measured before decoding.
  - ✅ `Sender::send` posts once over HTTPS, refuses redirects, gives up after 20 s of silence; typed errors.
  - ✅ `Issue::address`: a GitHub issue filled in with title, text and versions, at most 6 KiB. `code` and `fenced` keep
    text of others as text in its Markdown.
  - Code: the crate `vhrd_report` in [vhrd_report](https://github.com/vhrdtech/vhrd_report) (FMT-1 there), once
    `ve_report` here: `limits.rs`, `wire.rs` (the entries), `write.rs`, `read.rs`, `png.rs`, `send.rs`, `issue.rs`.
  - Tests: there too: hostile files, a file saved by `ve_report`, a server for each way sending ends, the real server;
    `just fuzz report` there.
  - No test sends over TLS: the server of the tests is on the loopback address.
  - Its window is PLT-27.
- ✅ **PLT-27 bug-report-window**: the window of a bug report for every app, on PLT-26.
  - `Draft`: every part with its switch, shown to its last line; a click takes a log line out, another brings it back.
  - The picture has switches of the app. A changed switch drops the picture and asks for a new one
    (`Request::Picture`); nothing can leave until it is there.
  - Three ways out side by side: a GitHub issue, a private send, a file. Each gives a `Request` with the report packed
    from what is shown; the app carries it out. A way that is off says why below it and in its tooltip.
  - `Draft::send` sends on a thread, once; the window shows the receipt, or the failure with what to do. After a 503 it
    says that the report may have arrived.
  - `Draft::send_ended` gives the app the receipt or the `SendFailure`, once, also when nobody draws the window.
  - `Draft::fill`: words of an agent in named boxes, each marked with who wrote it. A text the person changed stays.
    The file and the issue name who wrote it too, and in the issue it stays plain text.
  - After a change nothing leaves until all of the changed part was on the screen, and then 2 s.
  - `Outside`: a report from a stranger, read only: plain text without links, hidden characters visible, version and
    time as claims.
  - In a browser the private way is always off.
  - Code: `ve_report_ui/src/`; the demo page `ve_demo/src/pages/report.rs`.
  - Tests: `ve_report_ui/tests/it/`, `ve_demo/tests/it/report.rs`.
- ✅ **PLT-28 state-file-mended**: a cut or broken `app.ron` costs only the entries that are damaged.
  - `run_native` and `run_windows` check the file before it is opened. Of one that does not parse, every whole entry is
    taken, the others come from `app.ron.before`, the file of the last start, and the broken file stays as
    `app.ron.unread`.
  - On Wayland the file is written beside itself, synced and then renamed. eframe's own writer elsewhere is not atomic; the
    check at the next start covers it.
  - `MENDED_KEY` in the storage tells the app; the shell says it in its one message (CHR-72).
  - Code: `ve_native/src/mend.rs`. Tests: unit tests there, with a file cut at every byte.

## Widgets (`WID`)

- ✅ **WID-1 widget-trait**: `Widget`, the trait every hosted widget implements, serialized through `typetag`
  (`#[typetag::serde(tag = "type")]`).
  - Methods: `init` (rebuild transient state after load), `base_title` / `widget_text`, `ui`, `is_closeable`,
    `logic` (runs before `ui` and while hidden), `seed` / `set_seed`.
  - Frame: `frame_spec` returns a `FrameSpec` (LED, ⓘ text, stats, sizes, scroll) for the frame around it (FRM-7);
    `ui_sized` arranges the body for a `Size` (min / nom / wide) and a `Height` (min / nom / tall) (FRM-11). Both
    have defaults.
  - Code: `ve_widget/src/lib.rs`.
- ✅ **WID-2 widget-registry**: `WidgetInfo` registers a widget type with `inventory` for the host's menus.
  - Fields: `base_title`, `group_path` (menu path), `tags`, `spawn_fn`.
  - Code: `ve_widget/src/lib.rs`; `ve_app::registered_widgets` lists them.
- ✅ **WID-3 widgets-in-tiles**: `ve_app::Shell` shows widgets as egui_tiles panes with tabs, splits and drag and
  drop.
  - Open-widget menu (*View → Open widget* and the ➕ of each tab bar) from the `WidgetInfo` registry, one submenu
    per `group_path` segment, filtered by `ShellOptions::widget_filter` (e.g. by tags).
  - Calls `logic` on every widget each frame; each pane sits in a `ve_frame::WidgetFrame` and can leave the tiles
    (WID-10).
  - Saves and restores the layout through eframe storage (JSON); it is read part by part
    (WID-28).
  - Code: `ve_app/src/tiles.rs`, `ve_app/src/widget_menu.rs`, `ve_app/src/state.rs`.
  - Tests: `ve_app/tests/ui.rs` (`open_widget_menu_follows_group_paths`,
    `layout_is_saved_and_restored_with_version_guard`, `a_save_from_before_the_split_keeps_its_widgets`).
- ✅ **WID-4 shared-context**: `Context` holds the app's state for every widget as
  `Arc<tokio::sync::RwLock<Box<dyn Any + Send + Sync>>>`.
  - Code: `ve_widget/src/context.rs`.
- ✅ **WID-5 svt-macro**: `svt!` destructures `self` into `seed: s`, `visual: v` and `t` from `transient`, and
  returns early when `transient` is `None`.
  - It matches what the shell persists: seed and visual are saved, transient state is rebuilt in `init`.
  - Used by the `Note` widget of `ve_app/examples/shell_demo`; re-exported from `ve_app::prelude`.
  - Limit: the field names are hard-coded.
  - Code: `ve_macro/src/lib.rs`.
- ⬜ **WID-6 util-module**: `ve_widget::util`, a module for widget helpers.
  - `ve_widget/src/util.rs` is empty.
- 💡 **WID-7 widget-grid-canvas**: a widget grid or canvas and richer indicator and gauge widgets.
  - Sources: one sibling GUI app (Widget Canvas, indicators and gauges) and another (Widget grid).
  - Basic indicators exist in `ve_dash` (DASH); this item keeps the grid or canvas and richer gauges.
- ✅ **WID-8 app-shell-windows**: `ve_app::Shell`, the eframe app shell on `ve_shell`'s chrome (CHR-11, CHR-14),
  with its menus and windows.
  - `Shell::new(cc, cx, ShellOptions)` turns on `ve_theme`'s look and `ve_basics::setup_labels` and implements
    `eframe::App`; `Shell::ui` and `Shell::show` serve apps that wrap it.
  - *Windows › Center on screen* is greyed with its reason on Wayland (the compositor places windows) and on
    wasm32 (no window to move); the session comes from `ShellOptions::session`, detected when `None`.
  - Menus in the top bar: *File* (Settings, Quit), *View* (Open widget, the panels, Dark theme, Reset layout),
    *Windows* (Debug, Center on screen), *Help* (About, Reset UI memory, which keeps the layout and the theme's
    styles).
  - About and the top bar's build badge open the app menu (BAS-4); its confirmed reset brings back the default
    layout and widgets, the panels, splits and bars, closes the windows, lets the theme follow the system and
    forgets egui's memory.
  - Side panels: left and right (`ShellOptions::side_panel(title, ui)`, `right_panel`, or per frame through
    `Slots`), on `ve_theme::panel::SidePanel::show_ui` (dock, float, rail, hide, resize), places saved with the
    layout (CHR-6).
  - Windows: Settings (CHR-10's panel: appearance, top bar, bottom bar, `ShellOptions::settings`), About, Debug
    (tab bar settings, tile tree, egui inspection); which are open is saved.
  - The app's settings rows per frame: `Slots::settings(|s| ..)` declares categories, sections and rows on the
    Settings window's panel with the app's state at hand (labels, search, Reset, Undo); a category under a key of
    the shell's (`input`) adds to that page. `Shell::open_settings(Some(key))` opens the window at a page.
    Test: `the_app_settings_join_the_settings_window`.
  - `Repainter` wakes the UI from background work; `ve_app::prelude` holds what widget code needs. Every control
    has a tooltip.
  - Code: `ve_app/src/lib.rs`, `ve_shell/src/windows.rs`, `ve_shell/src/actions.rs`,
    `ve_basics/src/repaint.rs` (BAS-20); demo `cargo run -p ve_app --example shell_demo`.
  - Tests: `ve_app/tests/ui.rs` (`menus_have_their_entries`, `help_shows_name_description_and_build`,
    `reset_storage_from_the_badge_brings_back_the_defaults`, `shell_snapshot`), snapshot
    `ve_app/tests/snapshots/shell.png`.
- ✅ **WID-9 quit-asks-when-busy**: Quit asks first only while an open widget says it is busy.
  - File → Quit and the window's close button close at once unless a widget's `is_closeable()` is false; then a
    modal names the busy widgets with *Cancel* / *Quit anyway* (Esc cancels).
  - A busy widget's tab has no close button.
  - Code: `ve_shell/src/close_dialog.rs`, `ve_app/src/tiles.rs`.
  - Tests: `ve_app/tests/ui.rs` (`quit_asks_only_when_a_widget_is_busy`).
- ✅ **WID-10 floating-widget-windows**: a widget's ☰ menu moves it between its tile, a floating egui `Window` and
  other OS windows, saved with the layout.
  - Built as part of the widget frame: FRM-4, FRM-7.
  - Tests: `ve_app/tests/ui.rs` (`widget_pops_out_of_the_tiles_and_back`,
    `widget_goes_to_another_os_window_and_is_restored_there`).
- ✅ **WID-11 shell-records-frames**: the shell records every frame into a `ve_basics::perf` recorder (BAS-10),
  piece P2 of the performance panel.
  - `ShellOptions::recorder` (a `RingRecorder` by default), installed in the egui context
    (`ve_basics::perf::recorder`, fetched once). One frame spans egui's passes: begins at pass 0, ends when no
    discard follows.
  - Scopes: each widget's `ui` is named by its `base_title` with the widget's slot as instance, a row per widget;
    the `logic` of all widgets runs in one scope, `LOGIC_SCOPE`, a row that names no widget (half the cost per
    frame).
  - Causes: input when the frame had input, egui's `repaint_causes` (up to `CAUSES_PER_FRAME_MAX`, 16), else
    "window or system".
  - Host: eframe's CPU time of the whole previous frame replaces the shell's measure (`Shell::host_frame`); the
    display's refresh is read from winit's monitor every 2 s on native, measured on the web.
  - Readout: `Shell::readout` holds the numbers, updated before each frame; `ShellOptions::readout` takes a
    `Readout`, so out-of-range settings are the app's typed error. After the recorder's idle line
    (`Settings::idle_after`) the shell wakes once, 100 ms later, to show idle, and records neither that wake-up
    nor its scopes.
  - The bottom bar shows the frame time (`ShellOptions::frame_readout`, CHR-11); the panel itself is P3 to P5.
  - Per frame the shell allocates one vector, egui's `repaint_causes` copy.
  - Code: `ve_shell/src/perf.rs`, `ve_shell/src/lib.rs`, `ve_app/src/host.rs`.
  - Tests: kittests on a hand-moved clock in `ve_app/tests/ui.rs`
    (`frames_are_recorded_with_rows_per_widget_and_the_panel_left_out`, `two_widgets_of_one_type_have_a_row_each`,
    `a_discarded_pass_is_part_of_its_frame`, `the_readout_says_idle_after_a_pause`, `repaint_causes_are_recorded`);
    `recording_a_frame_allocates_only_egui_s_cause_list` in `ve_shell/src/perf.rs`.
- ✅ **WID-12 app-views**: the app's own views as tiles, drawn each frame from the app's state, which need not be
  `Send` and never goes into the widgets' `Context`.
  - `ShellOptions::views` names them (`ViewInfo`: key, title, about, group path); `Shell::show_views` draws them
    through the app's `Views`. The tiles hold a `View` widget naming the key (`Widget::app_view`).
  - One tab per view. *View → Open widget* and every ➕ list the views with the widgets; opening an open view
    brings its tab forward. A closed view keeps its state, since the app holds it.
  - The frame's ⓘ says `ViewInfo::about`; `Views::frame_spec` adds an LED, stats or sizes.
  - `Shell::with_load` builds the shell on a plain egui context from any `Load`; `Shell::save` writes to any
    `Save`. eframe's `new` and `save` go through them.
  - Code: `ve_app/src/views.rs`, `ve_app/src/tiles.rs`, `ve_app/src/actions.rs`.
  - Tests: `ve_app/tests/ui/views.rs`.
- ✅ **WID-13 default-layout-tree**: `ShellOptions::default_layout` takes a `Layout` of splits with shares, tabs,
  widgets and views for a fresh start and *View → Reset layout*; `default_widgets` is its tabs case.
  - Code: `ve_app/src/layout.rs`.
  - Tests: `layout.rs` (`splits_keep_their_order_and_shares`), `ve_app/tests/ui/views.rs`.
- ✅ **WID-14 tile-tab-bar**: the tiles' tab bar is the frame header, so a widget in a tile takes one row of
  chrome.
  - The bar has the header's band and line; each tab shows the widget's LED and title (the header's font), a ×
    when it can close, and a `focus` bar under the active one when the bar holds several.
  - Right of the tabs: the active widget's header items, ⓘ, size switches, overflow warning and ☰
    (`WidgetFrame::show_controls`), then the ➕ open-widget menu in the header's button look.
  - Under the pointer the LED shows its text and the help cursor, the × its "Close"; the tab's own tooltip and grab
    cursor show on the rest of the tab only. That tooltip says the LED's text and the owner, then how to drag the tab as
    a quiet last line.
  - A tab is never wider than its bar's strip: the title is cut with an ellipsis, and the tooltip then starts with the
    whole one. LED and icon (FRM-29) stay; the × goes once the title has no room beside it, a middle click still closes.
  - In a tile the frame leaves its header out (`WidgetFrame::header_shown`); floating, it keeps it.
  - Code: `ve_app/src/tab.rs`, `ve_app/src/tiles.rs` (`Spec`, `Pass::tab_ui`, `top_bar_right_ui`).
  - Tests: `ve_app/tests/ui.rs` (`a_tiled_widget_has_one_row_of_chrome`), `ve_app/tests/ui/led.rs`, snapshots
    `shell`, `shell_tokyo_night`.
- ✅ **WID-15 tiles-per-page**: each page (a place of `Slots::nav`) has a desk of its own: widgets, the main
  window's tiles, its floating windows and its other OS windows.
  - The desk of a page is made from `ShellOptions::page_layout(place, layout)`, else `default_layout`, the first
    time the page shows. `Shell::page` names the page shown; `ve_shell::Body::place` tells the body each frame.
  - Floating windows show over their page only; the OS windows of every page stay open, titled
    `app · page · Window N`. Window ids differ per page (`Dock::scoped`, FRM-21).
  - *View → Reset layout*, *Open widget*, `open_widget`, `open_view` and `is_view_open` act on the page shown;
    logic, quitting, memory and trims cover every page. `Shell::page_widgets(page)` lists a page's widgets.
  - `Shell::is_page_empty(page)`: the app gives such a page as a place without `Tab::body`, so its centre shows
    the app's empty state; once a widget opens there, the tiles take over.
  - Saved per page and, one level up, per owner (WID-20).
  - Code: `ve_app/src/body.rs`, `ve_app/src/state.rs` (`Desk`, `Layouts`), `ve_app/src/lib.rs`,
    `ve_shell/src/lib.rs` (`Body::place`).
  - Tests: `ve_app/tests/ui/pages.rs`.
- ✅ **WID-18 splits-out-of-tabs**: a tab bar holds widgets only, splits sit directly in splits.
  - A tab dropped on a half of a tile splits that tile; the tile's other tabs stay with the pane that was split.
  - A saved layout, an arrangement or a `Layout::Tabs` with a split in a tab bar is repaired when it is drawn: the
    split takes the bar's place and share, the other tabs join its first tile. No widget closes.
  - Of several splits in one tab bar the open one stays, the widgets of the others become tabs of its first tile.
  - Splits left with one child go (`prune_single_child_containers`).
  - Code: `ve_app/src/nest.rs` (`flatten`), `ve_app/src/tiles.rs` (`show`). Tests: `ve_app/src/nest.rs`,
    `ve_app/tests/ui/nest.rs`.
- ✅ **WID-20 layout-per-owner**: each owner (a project, a session) keeps its own tiles, floating windows and OS windows
  on every page; the window shows those of the owner in front.
  - The app calls `Shell::show_owner(key)` with an `Owner::key`; `""` is the desk of no owner, in front until then.
    `open_widget`, `open_view`, `is_view_open`, `page_widgets`, `is_page_empty` and *Reset layout* act on the owner in
    front. Logic, quitting, memory, trims, `widgets` and `retain` cover every owner.
  - A widget without an owner of its own stays on the desk it was opened on; it is not shared between owners.
  - The id a widget is drawn with holds its desk, so the widgets of two owners or pages share no egui state.
  - The OS windows of every owner stay open. A page an owner never showed gets its fresh layout.
  - Saved with the shell (`SHELL_VERSION` 4: older layouts go to the main owner, WID-28). Which owner is in front is not saved: the app
    says it after a start. `Shell::owners` lists the layouts kept, `Shell::close_owner` closes and forgets one.
  - Code: `ve_app/src/state.rs` (`Desks`, `Page`), `ve_app/src/body.rs`, `ve_app/src/lib.rs`. Tests:
    `ve_app/tests/ui/desks.rs`.
- ✅ **WID-21 reveal-widget**: a message's link leads to a widget that is open behind another tab, on another page or
  of another owner.
  - `Shell::reveal_widget(matches)` makes the tab of the first widget that matches the active one of its tile and
    returns the `Revealed` owner and page; the app shows them with `show_owner` and `pick_place`.
  - Searched in order: the page shown, the other pages of the owner in front, the other owners.
  - A floating widget, or one alone in its OS window, stays where it is.
  - Code: `ve_app/src/lib.rs`, `ve_app/src/body.rs` (`reveal_in`). Tests: `ve_app/tests/ui/pages.rs`.
- ✅ **WID-22 open-widget-beside**: an app opens a widget as a tile beside the open ones.
  - `Shell::open_widget_beside(widget, side, share)`: a tile at the left, right, top or bottom of all the open tiles,
    over `share` of the room. Their tabs, splits and open tabs stay; closing the widget gives them the room back.
  - A widget of the same type, or the same app view, open on the page comes forward instead of a second tile.
  - Code: `ve_app/src/tiles.rs` (`open_beside`), `ve_app/src/body.rs` (`open_beside_in`). Tests:
    `ve_app/tests/ui/beside.rs`.
- ✅ **WID-23 open-widget-at**: an app opens a widget at the tile of one it names.
  - `Shell::open_widget_at(widget, matches, at)`: `At::Side` splits that tile's room, `At::Tab` adds a tab in front of it.
    Every other tile keeps its place and size.
  - It opens in the OS window of that tile, beside an open widget of its type too.
  - No such widget on the page, or one that floats or is alone in its OS window: the widget comes back to the app.
  - An OS window that runs by itself (WID-24) opens it on its own thread; the main one leaves it there with the ask.
  - Code: `ve_app/src/at.rs`, `ve_app/src/windows.rs` (`DeskShare::receive`). Tests: `ve_app/tests/ui/beside.rs`,
    `ve_app/tests/ui/windows.rs`.
- 🚧 **WID-24 windows-apart**: a widget's other OS window has its own widgets, tiles, thread and egui context.
  - `Shell::in_window` in an app started with `ve_native::run_windows`; every other shell draws its OS windows in the
    main one's frame, as before.
  - `Widget` is `Send`. `Widget::moved` tells a widget that it is in another egui context: it drops textures and gives
    its threads a new waker.
  - The main window has copies of the others' widgets, for `Shell::widgets`, `reveal_widget`, `arrangement` and the save.
    A widget on its way is in them too, so an app that looks for one never opens a second.
  - `Shell::retain` runs in every window, so its closure is `Send + Sync + 'static`.
  - App views stay in the main window; their menu entries are off with the reason. `can_leave_main_window(widget)` and
    `ViewInfo::can_leave_main_window` tell an app the same for its own menus.
  - A busy widget keeps its window, and that window says why. At the app's end each window saves its own part.
  - The other windows take the main one's fonts, styles, tokens, theme and zoom (`ve_theme::copy_look`).
  - The shell's keys work in every window and run in the main one, also while it is hidden: `Shell::take_fired`
    (`ve_shell/src/shortcuts.rs`). The palette opens in the window that asked, without the
    app's own groups. Settings, About and Debug open in the main window; on Wayland it asks for attention and the
    asking window says so.
  - Each window has a frame recorder; the readout shows the focused window's, the stall log has all
    (`ve_shell/src/window_frames.rs`, CHR-28).
  - Hover partners light up across windows (`ve_basics::share_hover_links`); a trim's report counts every window.
  - To try it: the tiles page of `ve_demo` (`ve_demo/src/pages/tiles/`), with a frame rate per widget and a slow one.
  - Code: `ve_app/src/windows.rs`. Tests: `ve_app/tests/ui/windows.rs`; on threads, with a slow widget in the second
    window, `ve_native_fixture` (`src/shell.rs`); the demo: `ve_demo/tests/it/tiles.rs`, `app.rs`.
- ✅ **WID-25 ask-before-close**: a widget can take its closing over and ask first, such as one whose work still runs.
  - `Widget::close_asked` is called by the X of its tile or tab, its menu's Close and *Send to another machine*, its OS
    window's close button and *View → Reset layout*, which puts the default widgets beside those that stay.
    `true`: it stays, its tab comes to the front, and it asks in its own `ui`. The app closes it with `Shell::retain`.
  - A widget that is not closeable is not asked. A busy one is not sent or reset either. Quit asks as before (WID-9).
  - Code: `body::leaves` and `reset_page` in `ve_app/src/body.rs`. Tests: `ve_app/tests/ui/windows.rs`,
    `ve_app/tests/ui/beside.rs`.
- ✅ **WID-26 open-widgets**: an app reads which widgets are open, with the owner and the page of each and its frame.
  - `Shell::open_widgets`: every one of every owner and page, those behind too. `Open::frame` says where it is now.
  - Code: `ve_app/src/open.rs`. Tests: `ve_app/tests/ui/desks.rs`.
- ✅ **WID-27 grids-as-values**: an app reads the tiles of a desk as plain values and sets them back whole, as one change.
  - `Shell::grids(owner, page)`: per OS window the splits with their shares, the tabs, what floats or is alone, and each
    tile's size. `Shell::set_grids` moves, resizes, tabs, pops out and brings back; every widget stays the one it was.
  - `Shell::hands`: whether the person holds the pointer down or types in a tile, in any window of the desk.
  - A tile's contents have the same ids wherever it goes, so the keyboard focus and scrolling stay when it moves.
  - `Open::tile` and `drawn_tile` name a tile by a key that stays the same while its widget is open, in any window.
  - `clicked_header` tells a widget that its header, a tab in a tile, was clicked: one of several of its kind turns active.
  - `Shell::open_widget_by` opens a widget at the tile of a key, whichever desk and page is shown.
  - `ve_frame::Dock::place` puts a widget into any window, also under a number nobody has.
  - Code: `ve_app/src/grid.rs`, `ve_app/src/windows.rs` (`MainShare::set`). Tests: `ve_app/tests/ui/grid.rs`,
    `ve_app/tests/ui/windows.rs`.
- ✅ **WID-28 layout-by-part**: a saved layout that does not read whole loses only the broken part.
  - A widget that does not read keeps its tile, its frame and its saved data. The tile says so, why, and has *Start
    afresh*, off with the reason when this build has no such widget. Every start tries the data again.
  - Of a widget that reads in part, only the fields that do not are reset. Fields a newer build added stay in the save
    (`Slot::carried`, which goes with the widget to other desks and windows, not to another machine).
  - A tile tree that does not read is made anew from its widgets, a tab each. A desk without widgets starts fresh alone.
  - `restore::migrate` takes the shell formats 1 to 3 to 4. `ShellOptions::migrate_layout` is the app's own step when it
    raises `layout_version`; without one the tiles start fresh and the old layout is kept beside.
  - `Shell::arrange` and `arrange_beside` read the same way; another version or no arrangement at all is still an error.
  - What was reset is kept and told as in CHR-72. `Widget::replacement` lets any widget put another in its place.
  - Code: `ve_app/src/restore.rs`, `ve_app/src/state.rs`. Tests: `ve_app/tests/ui/restore.rs`, with the storage two
    releases of an app wrote in `ve_app/tests/fixtures/saved/`.
- ✅ **WID-29 tab-order**: when the open tab of a group leaves, the one shown before it comes to the front.
  - Closing, popping out, sending to another machine, another OS window, a drag to another tile and `Shell::retain` alike.
    Without an order the neighbour opens: the next tab to the right, else to the left.
  - The order is saved with the desk (`shown`), for its other OS windows too. A layout without it opens as before.
  - Code: `ve_app/src/shown.rs`. Tests: there, `ve_app/tests/ui/shown.rs`, `ve_app/tests/ui/windows.rs`.

## Dashboard building blocks (`DASH`)

btop-style pieces for status dashboards and day charts, crate `ve_dash`. First consumer: a private mesh node
dashboard app. The in-repo demo is the Dashboard page of ve_demo (`ve_demo/src/pages/dash.rs`), synthetic data only, rendered through wgpu with
continuous repaint. Dark-first: the dark theme is the VHRD brand dark variant (vhrd_brand `web/palette.json`), with
the series accents derived from the brand CAN-teal and analog-purple signal hues, darkened into the chart lightness
band. The pair's CVD separation sits in the labels-required band, so every chart carries a direct text label, and
status colours always come with a text label.

- ✅ **DASH-1 theme**: `Theme`, the dashboard colour tokens with the `heat` good → warn → crit gradient.
  - Colours from `ve_theme::Tokens` (`Theme::from_tokens`, `Theme::dark` / `Theme::light`, `DARK`) (THM-1);
    `Theme::apply` sets egui visuals.
  - Code: `ve_dash/src/theme.rs`.
  - Tests: `ve_dash/src/theme.rs` (`dark_from_tokens_is_unchanged`, `heat_endpoints_and_garbage`).
- ✅ **DASH-2 history**: `History`, a fixed-capacity ring buffer feeding the charts.
  - Code: `ve_dash/src/history.rs`.
  - Tests: `ve_dash/src/history.rs` (`wraps_and_stays_ordered`, `sanitizes_non_finite`, `min_capacity_is_two`).
- ✅ **DASH-3 sparkline**: `Sparkline`, a thin line with a gradient fill, auto or fixed range, and a hover
  crosshair with a value readout.
  - Code: `ve_dash/src/sparkline.rs`.
  - Tests: `ve_dash/tests/ui.rs` (`sparkline_survives_garbage_values`,
    `sparkline_with_too_few_points_renders_placeholder`, `dash_panel_snapshot`).
- ✅ **DASH-4 meter**: `Meter`, a segmented block meter lit along the heat gradient by position or in a fixed
  colour, with optional value text.
  - `Meter::blocks(Blocks)`: `Ten` by default so bars across an app stay comparable; `Twenty`, `TwentyFive`,
    `Fifty`, `Hundred`, `Custom(n)` (1 to 200) for finer steps; `Auto` grows the count with the width, for where the
    width itself carries meaning.
  - A fixed count keeps its blocks and stretches their width to fill, shrinking the gap (2 → 1 → 0 px) before a
    block goes under 1 px; it never drops a block.
  - Lit blocks round to the nearest, and any non-zero value lights at least one; tooltip `63 % (6 of 10 blocks)`.
  - Code: `ve_dash/src/meter.rs`.
  - Tests: `ve_dash/src/meter.rs` (`count_is_fixed_except_for_auto`,
    `layout_shrinks_the_gap_before_the_block_and_never_drops_a_block`), `ve_dash/tests/ui.rs`
    (`meter_shows_percent_and_block_count_tooltip_on_hover`, `meter_fixed_blocks_stay_fixed_across_widths`).
- ✅ **DASH-5 status-light**: `StatusLight`, a glowing dot with a label, for a `Status` (good, warn, crit, info,
  off). Off is a hollow ring without a glow, so it differs in shape too.
  - The LED of a widget frame is this dot (FRM-1); `StatusLight::dot_only` only where the label sits next to it.
  - `StatusLight::share` draws the share done as a pie in place of the dot (`ve_theme::paint::pie`, also `menu::StateMark`'s); an unknown share turns a
    sector once in 1.5 s (`paint::turning_pie`), still under reduced motion.
  - `StatusLight::paint_at` paints it through a painter, for eventfull's lane heads.
  - Code: `ve_dash/src/status.rs`.
  - Tests: `ve_dash/tests/ui.rs` (`status_light_label_is_accessible`, `an_unknown_share_turns_while_it_shows`,
    `an_unknown_share_stands_still_under_reduced_motion`).
- ✅ **DASH-6 stat-tile**: `StatTile`, a small label over a big monospace value with a unit.
  - Code: `ve_dash/src/stat.rs`.
- 💡 **DASH-8 more-blocks**: more blocks as demand appears.
  - Candidates: braille-density graph, arc gauge, mini table, log tail view, a theming hook into `ve_widget`.
- ✅ **DASH-9 brand-fonts**: IBM Plex Sans and Plex Mono (the vhrd_brand web faces) as the primary proportional and
  monospace faces.
  - The fonts live in `ve_theme` (THM-3); `ve_dash::install_fonts`, `PLEX_SANS` and `PLEX_MONO` are deprecated
    forwarders (feature `fonts` → `ve_theme/fonts`).
  - The `dash_panel.png` snapshot renders with them.
- ✅ **DASH-10 decay-smoother**: `Decay`, an asymmetric exponential attack and release, for a VU-meter needle feel
  on jumpy per-frame values.
  - Code: `ve_dash/src/decay.rs`.
  - Tests: `ve_dash/src/decay.rs` (`rises_fast_falls_slow`, `converges_and_ignores_garbage`,
    `zero_tau_passes_through`).
- ✅ **DASH-11 load-colors**: a chart shows how close to capacity it runs without losing its series colour.
  - `load_color`: the series colour up to half load, warn at 3/4, crit at full.
  - `Sparkline::load(max)` colours each segment by `value / max`.
  - Code: `ve_dash/src/theme.rs`, `ve_dash/src/sparkline.rs`.
  - Tests: `ve_dash/src/theme.rs` (`load_color_keeps_series_then_alarms`).
- ✅ **DASH-12 steady-widths**: `steady_width` and `StatTile::steady()` keep the widest width a piece of UI has
  had, so live values changing length don't move what follows.
  - Growth is immediate; shrinking happens only by compaction (DASH-20).
  - Code: `ve_dash/src/steady.rs`.
  - Tests: `ve_dash/tests/ui.rs` (`steady_width_and_tile_keep_their_widest`,
    `steady_width_keeps_room_over_a_few_frames`).
- ✅ **DASH-13 segbar-into-meter**: `SegBar` and `Segments` are folded into `Meter` and its `Blocks` count
  (DASH-4).
  - `Segments::Five` is `Blocks::Custom(5)`, `Segments::Ten` is `Blocks::Ten`.
  - `SegBar`, `Segments` and `lit_segments` stay as `#[deprecated]` forwarders to `Meter` / `Blocks`; new code
    uses `Meter::blocks`.
  - Code: `ve_dash/src/segbar.rs`, `ve_dash/src/meter.rs`.
  - Tests: `ve_dash/tests/ui.rs` (`deprecated_segbar_still_forwards_to_meter`).
- ✅ **DASH-14 steady-column**: `SteadyColumn`, the first cell of list rows as wide as the widest row has needed,
  so the cells after it line up.
  - Capped at `max_width` with an ellipsis and the full text on hover; no hard-coded width.
  - `steady_of` returns the learned width of a measured piece before drawing, to decide what fits; a growing
    steady width re-runs the pass, so nothing lags a frame.
  - `SteadyColumn::link` is a clickable cell; `info_icon` is a painted ⓘ whose tooltip holds the details a row has
    no room for.
  - Code: `ve_dash/src/column.rs`, `ve_dash/src/info.rs`, `ve_dash/src/steady.rs`; shown in ve_demo's Dashboard page.
  - Tests: `ve_dash/tests/ui.rs` (`steady_column_aligns_rows_and_truncates`, `steady_of_keeps_the_widest`,
    `info_icon_shows_its_tooltip`, `steady_column_link_truncates_keeps_neighbours_and_clicks`).
- ✅ **DASH-27 hover-tests-flaky**: the hover and tooltip tests of `ve_dash/tests/ui.rs` pass on every run, alone
  and in the workspace. The cause was missing fonts, not timing: before PLT-16, `ve_dash` tested alone built egui
  without `default_fonts`, so every glyph was blank. `steady_column_link_truncates_keeps_neighbours_and_clicks`
  then hovered a cell of no width, and the `sparkline_axis` and `sparkline_gradient` snapshots were recorded
  without their axis labels and readout. The snapshots are re-recorded with text; `harness_has_egui_fonts` fails
  when egui lacks its fonts; the steady column test hovers the cell's own rectangle.
- ✅ **DASH-15 action-chip**: `ActionChip`, a clickable text chip (language switch, mode toggles) that lights up
  under the pointer and presses in.
  - Rounded background, pointing-hand cursor, tooltip, `min_width` for a learned width, `active` for a switched-on
    mode; labelled for accessibility.
  - `SteadyColumn::lit` is a non-clickable cell that lights up the same way; `SteadyColumn::was_hovered` is
    public. `SteadyColumn::link` keeps its hover memory per cell.
  - `reset_steady(ctx)` forgets every learned width; call it when the language switches.
  - Code: `ve_dash/src/chip.rs`, `ve_dash/src/column.rs`.
  - Tests: `ve_dash/tests/ui.rs` (`action_chip_clicks_and_has_a_tooltip`, `reset_steady_forgets_learned_widths`),
    `link_hover_marks_only_its_own_cell` in `ve_dash/src/column.rs`.
- ✅ **DASH-16 sparkline-time-axis**: `Sparkline::every(Duration)`, the time between samples, draws a light time
  axis and puts each sample's age into the hover readout.
  - Axis: `-1m`, `-30s`, `now`, monospace, a tick each, on charts at least 26 px high; its text is the muted
    colour pulled 40 % toward the text colour.
  - `age_label` formats ages; `Sparkline::clock(fn(i64) -> String)` adds the sample's absolute time beside its
    age (`1.2 · -12m · 21:40`).
  - Code: `ve_dash/src/sparkline.rs`; shown in ve_demo's Dashboard page.
  - Tests: `ve_dash/tests/ui.rs` (`sparkline_time_axis`, snapshot `sparkline_axis`), `ages_read_short` in
    `sparkline.rs`.
- ✅ **DASH-18 sparkline-colour-by-value**: `Sparkline::color_by(|v| colour)` colours the line, its fill and the
  hover dot smoothly by value.
  - A colour table sampled over the range and a path stroke coloured by height, so any chart can show green → red
    or any ramp.
  - Code: `ve_dash/src/sparkline.rs`; shown in ve_demo's Dashboard page.
  - Tests: `ve_dash/tests/ui.rs` (`sparkline_color_by_value_and_readout_flips`, snapshot `sparkline_gradient`).
- ✅ **DASH-19 sparkline-readout-placement**: the hover readout is drawn on the tooltip layer, not clipped to the
  chart.
  - Above the point when that fits in the window, else flipped below, always shifted inside the window
    (`place_readout`).
  - Tests: `readout_goes_above_flips_below_and_stays_on_screen` in `ve_dash/src/sparkline.rs`; snapshot
    `sparkline_gradient` hovers near the top edge.
- ✅ **DASH-20 steady-widths-compact**: steady widths shrink back after a quiet spell instead of keeping the widest
  forever.
  - Applies to `steady_width`, `SteadyColumn` and `StatTile::steady()`.
  - After `COMPACT_AFTER` (180 s) without growth the width glides (THM-23 `Glide`, 0.4 s, eased, slowed in slow
    motion) down to the widest the content needed since, never while the content's width is still changing (5 s); growth stays immediate.
  - `reset_steady` forgets everything.
  - Code: `ve_dash/src/steady.rs`.
  - Tests: `ve_dash/src/steady.rs` (`grows_at_once_and_keeps_until_compaction_is_due`,
    `compacts_to_the_recent_peak_after_a_quiet_spell`, `never_compacts_while_the_content_is_still_changing`,
    `growth_after_compaction_is_immediate`).
- ✅ **DASH-21 snapshot-pixel-budget**: the `ve_dash` image snapshots allow 20 failing pixels, for anti-aliasing
  that differs between PCs' wgpu renderers.
  - Applies to `sparkline_gradient`, `sparkline_axis` and `dash_panel`, which differed by 2 to 9 pixels on an
    aarch64 PC.
  - Code: `tolerant()` in `ve_dash/tests/ui.rs` (egui_kittest `SnapshotOptions::max_failed_pixels`).
  - FRM-19 draws snapshots on a CPU rasteriser everywhere; the budget may go once these pictures are redrawn on
    one.
- ✅ **DASH-22 burndown-chart**: `Burndown`, open work per day for several series over `Day`s, plain painter, no
  plotting crate.
  - Each `BurnSeries` (name, colour): open per day as a line with a fading area, closed per day as bars side by
    side, ideas open as a band above the line, an ideal and a trend line dashed, as a tracker's burndown data
    gives them.
  - Axes: a value axis in round steps, a day axis with month, week and day ticks by zoom (`AxisStyle`,
    `day_ticks`); a today line.
  - A legend with the latest counts; a hover tooltip per day naming every series' value;
    `BurndownResponse::hovered`.
  - Every size, dash and strength is a field of `BurndownStyle`.
  - `Day`: civil dates without a date crate (`from_ymd`, `parse` with month-only dates, `month_end`, `weekday`,
    `label`).
  - Code: `ve_dash/src/burndown.rs`, `ve_dash/src/day.rs`; shown in ve_demo's Dashboard page. Made for the mesh dashboard app's
    tasks view.
  - Tests: unit tests in `burndown.rs` and `day.rs`; `ve_dash/tests/ui.rs` (`burndown_snapshot_and_hover`,
    `burndown_survives_empty_and_garbage`).
- ✅ **DASH-23 gantt-chart**: `Gantt`, grouped rows of bars and milestones on a day axis with dependency arrows,
  zoom and pan.
  - `GanttRow`s grouped under headers in the order given, each with `GanttBar`s (start, end, colour, soft end for
    month-only dates: fades out, `~Nov 2026` in the tooltip) and `GanttMilestone` diamonds.
  - `GanttLink`: finish to start, elbow-routed, round when the next starts earlier, highlighted when either end is
    hovered.
  - A today line; a fixed label column as wide as the widest label (learned) up to a share; the day axis on top.
  - The wheel over the time area zooms around the pointer (consumed, so a scroll area around it doesn't scroll);
    drag and horizontal wheel pan. The range is a `GanttView` the caller keeps and persists (`span <= 0` fits the
    data).
  - A tooltip per item or row; `GanttResponse` answers the clicked and hovered row and item ids and
    `view_changed`. All sizes, zoom limits and speeds are in `GanttStyle`.
  - Code: `ve_dash/src/gantt.rs`; shown in ve_demo's Dashboard page.
  - Tests: unit tests in `gantt.rs` (`zoom_keeps_the_anchor_and_the_limits`, `arrows_route_forward_and_round`,
    `groups_get_headers_when_they_change`); `ve_dash/tests/ui.rs` (`gantt_snapshot`,
    `gantt_clicks_zooms_and_pans`).
- ✅ **DASH-24 gantt-schedule-overlay**: a scheduling engine's critical-path output drawn over the Gantt chart
  (DASH-23).
  - `GanttMarker`: a dated vertical line across the chart with a label, a milestone's forecast, in
    `GanttStyle::risk_color` or `met_color` by its `at_risk` flag.
  - `GanttBar::latest_start` draws a tick on the bar; `latest_finish` a lighter slack tail from `end` to there, or
    the overrun past it in `risk_color`; `critical` a stroke in `critical_color`. The tooltip spells out latest
    start, slack or overrun days and the critical flag.
  - A `GanttLink`'s `to` may name a marker, so a critical bar points at the milestone it drives.
  - Every size and colour of the overlay is a `GanttStyle` field, not the `Theme`'s: `marker_width`,
    `marker_font_size`, `risk_color`, `met_color`, `critical_width`, `critical_color`, `tick_color`, `tick_width`,
    `tick_overhang`, `slack_alpha`.
  - Code: `ve_dash/src/gantt.rs`; shown in ve_demo's Dashboard page.
  - Tests: `gantt.rs` (`data_range_includes_markers`, `schedule_overrun_detection`); `ve_dash/tests/ui.rs`
    (`gantt_schedule_snapshot`).
- ✅ **DASH-25 status-glyph-tone**: a status glyph on Gantt rows and burndown legend entries is drawn in its own
  colour, the label in the text colour.
  - `Glyph { glyph, color }` and `Glyph::job`: a layout job with the glyph in its colour, a space and the label.
  - `GanttRow::glyph` and `BurnSeries::glyph` (both `Option`) put it before the row label (the label column
    measures it too) and the legend entry.
  - Why: egui paints every glyph as a one-colour coverage mask, so a status emoji written into a label takes the
    label's colour.
  - Rule: ux-guide "A status glyph is drawn in its tone" (THM-15).
  - Code: `ve_dash/src/glyph.rs`.
  - Tests: `the_glyph_has_its_own_colour_the_text_the_text_colour` in `glyph.rs`; `ve_dash/tests/ui.rs`
    (`glyphs_take_their_own_colour`, reading the painted text shapes' colours), snapshots `gantt`, `burndown`.
- ✅ **DASH-26 settled-states-status-slot**: a state shows at once and leaves only after it has been gone for a
  hold; a status slot keeps its room.
  - `Settle<T>` shows a value other than its rest at once and goes back to the rest only after the raw value has
    been the rest for `hold` (`HOLD_S`, 3 s); `release` skips the hold for a dismissed state.
  - `until_released` keeps a state until `release` (`release_settled` in egui memory): content that moves the
    layout never leaves by itself.
  - `settled` (and `settled_with`, `settled_in`) keeps one in egui memory and asks for the repaint when it
    leaves.
  - `StatusSlot` is a reserved one-line status (`SlotLine`: light, text cut with an ellipsis, hover) that takes
    its room with or without a line.
  - Rule: ux-guide "States show at once and never move the layout".
  - Code: `ve_dash/src/settle.rs`.
  - Tests: unit tests and a doctest in `settle.rs`; `ve_dash/tests/ui.rs`
    (`status_slot_keeps_its_room_and_names_its_line`, `settled_shows_at_once_and_leaves_after_the_hold`,
    `until_released_stays_until_dismissed`).
- ✅ **DASH-28 field-readout**: a live number is written by an exact_units `Field`, so nothing in it and nothing
  beside it moves.
  - `Reading`: a `Field`, the value or none, and the unit; `plain` for a number with a word or no unit. `range`
    settles the prefix and the width, `least` keeps a small value from a smaller prefix.
  - What a place has shown (`Held`) sits in egui memory under the ui's id; another field, unit or range starts anew.
    `reset_steady` forgets it. The width does not shrink by itself.
  - Shown by `Readout`, `StatTile::reading`, `ActionChip::reading`, and by every `ve_device::Number` (DEV-6).
    `steady_width` is for text that is no number.
  - A screen reader gets the name and the value of a readout, a tile and a chip.
  - The app decides how often a value changes; the design asks for at most 4 a second.
  - Code: `ve_dash/src/reading.rs`, `readout.rs`. Tests: units in `reading.rs`, `ve_dash/tests/ui/reading.rs`.

## Basics (`BAS`)

Small helpers every app uses, crate `ve_basics`. The UI rules that go with them: `docs/ux-guide.md` and
`egui_app_skill/references/ui-guide.md` (AGENTS.md "UI guide rules").

- ✅ **BAS-1 build-info**: the build's version, commit, profile and age as a small label with a tooltip that spells
  it out.
  - `build_info!()` captures the calling crate's name, version, `GIT_SHA`, `BUILD_TIME`, `GIT_COMMIT_UNIX` and
    `cfg!(debug_assertions)` into a `BuildInfo`.
  - `build_info_label`: `version · sha · debug|release · 28 h ago` (the age from `ago`, left out without
    `GIT_COMMIT_UNIX`), the debug marker in orange.
  - The app's `build.rs` sets the variables; the snippet is in the macro docs.
  - Code: `ve_basics/src/build_info.rs`.
  - Tests: `ve_basics/tests/ui.rs` (`build_info_macro_captures_the_callers_crate`,
    `build_info_label_shows_marker_and_spells_out_on_hover`, `short_appends_the_commit_age`),
    `age_buckets_and_their_edges` in `build_info.rs`.
- ✅ **BAS-2 label-selection**: labels are not selectable app-wide; ids, paths and commands opt back in.
  - `setup_labels(ctx)` turns `selectable_labels` off; `copyable_label` draws one selectable label.
  - Code: `ve_basics/src/labels.rs`.
  - Tests: `ve_basics/tests/ui.rs` (`labels_not_selectable_after_setup_but_copyable_is`).
- ✅ **BAS-3 hover-link**: hovering one item highlights every item registered under the same key.
  - `hover_link(ui, key, &response)`: the highlight shows from the next frame; state in ctx memory, no repaint
    while the pointer rests.
  - Code: `ve_basics/src/hover_link.rs`.
  - Tests: `ve_basics/tests/ui.rs` (`hover_highlights_every_item_with_the_key_and_clears`).
- ✅ **BAS-4 app-menu**: one app menu every vhrd egui app shares, opened from its version badge.
  - Contents: name, description, the build in full (version, commit, build time, profile; copyable), built with
    egui, and *Reset storage to defaults…*.
  - The reset asks first (Cancel, Esc or a click outside keep everything) and returns
    `AppMenuAction::ResetStorage`; the app puts its saved state back to the defaults.
  - `reset_egui_memory` forgets egui's window positions, scroll offsets and folds, and keeps the styles, fonts,
    zoom and theme preference.
  - API: `AppMenu::badge` draws the badge (as `build_info_label`), `attach` puts the menu on the app's own badge,
    `contents` and `dialog` go into an existing menu; `title`, `description`, `resets` set its texts.
  - Users: `ve_shell` in *Help → About* and on the top bar's badge (WID-8), the template's top bar (PLT-2), the
    mesh dashboard app (APP-116).
  - Code: `ve_basics/src/app_menu.rs`.
  - Tests: `ve_basics/tests/ui.rs` (`app_menu_opens_from_the_badge_and_confirms_the_reset`,
    `reset_egui_memory_keeps_the_style`), snapshot `app_menu`.
- ✅ **BAS-5 fold-rest**: a list cut for room ends in a fold with the rest, never a bare "N more".
  - `FoldRest`: header in the caller's own row, body below; collapsed by default, `default_open`, `is_open`; in a
    grid the header alone, and the caller draws the rest as rows while open. `fold_rest` does both in one call.
  - The header is the caller's text with a small triangle after it (right folded, down open), all of it
    clickable, labelled for accessibility.
  - The body slides open like a collapsing header; its state lives in egui memory (`reset_egui_memory` folds it
    again).
  - Shown in the ve_theme gallery (Containers); used by the mesh dashboard app. Rule: ux-guide "Nothing is
    hidden".
  - Code: `ve_basics/src/fold_rest.rs`.
  - Tests: `ve_basics/tests/ui.rs` (`fold_rest_starts_folded_and_opens_to_every_item`,
    `fold_rest_split_header_and_default_open`, `fold_rest_header_alone_in_a_grid`, `fold_rest_snapshots`),
    snapshots `fold_rest_folded`, `fold_rest_open`.
- ✅ **BAS-6 checklist**: a dropdown of checkboxes that stays open while they are ticked.
  - Only a click outside, Esc or its button closes it; egui 0.38's `ui.menu_button` closes after every click
    inside.
  - `Checklist::new(text).ui(ui, |ui| rows)` (`from_button` for a styled button, `max_height`; the list scrolls),
    `ve_theme::checklist_item(ui, &mut picked, &value, text)` for a plain row (ve_theme has the check box),
    `Checklist::is_open`.
  - Rule: `egui_app_skill/references/ui-guide.md`. Used by the mesh dashboard app's task filters.
  - Code: `ve_basics/src/checklist.rs`, `ve_theme/src/checklist.rs`.
  - Tests: `ve_theme/tests/ui/checklist.rs` (`checklist_stays_open_while_ticking_and_closes_outside_or_on_esc`,
    `checklist_keeps_open_when_a_fold_inside_opens`).
- ✅ **BAS-7 copyable-region**: `copyable(ui, |ui| ..)` makes every label drawn inside selectable, in an app with
  labels off (BAS-2).
  - For a region worth copying from (a detail panel, a log); widgets inside keep their clicks.
  - Code: `ve_basics/src/labels.rs`.
  - Tests: `ve_basics/tests/ui.rs` (`copyable_region_selects_and_copies_its_labels`).
- ✅ **BAS-8 scroll-strip**: a row wider than its room scrolls sideways in place instead of wrapping or cutting to
  "+N".
  - `ScrollStrip::new(id).show(ui, |ui| ...)` lays the row out left to right in the width left.
  - An arrow on each side shows that it scrolls and moves it by 80 % of a view; an arrow with nothing more on its
    side is disabled and says why (at the start, at the end, all of it fits), never hidden. `StripTexts` holds the
    app's own words.
  - The arrows are egui's ⏴ ⏵ (▶ is a picture in the emoji subset, ◀ is not); the strip fits a room narrower than
    egui's smallest scroll area (64), so the right arrow stays inside.
  - Code: `ve_basics/src/scroll_strip.rs`.
  - Tests: `ve_basics/tests/ui.rs` (`a_scroll_strip_scrolls_with_its_arrows_and_disables_them_at_the_ends`,
    `a_scroll_strip_that_fits_disables_both_arrows`, `a_scroll_strip_in_a_narrow_room_keeps_its_right_arrow_in_it`).
- ✅ **BAS-9 icon-loader**: `load_icon(ctx, name, png_bytes)` decodes a PNG into an egui texture, the same on
  native and the web.
  - An app's icon PNG feeds both its window icon and the top bar's `ve_theme::topbar::Logo::Image` (CHR-8).
  - Pure-Rust decode (`image` with `png` only); `None` for bytes that are not a PNG.
  - Code: `ve_basics/src/icon.rs`.
  - Tests: `ve_basics/tests/ui.rs` (`load_icon_decodes_a_png_and_rejects_garbage`).
- 🚧 **BAS-10 frame-recorder**: `perf::FrameRecorder`, the trait a performance panel reads, and
  `perf::RingRecorder`, its default; piece P1 of the performance panel.
  - Frames: a host marks frame begin and end (`FrameBegin::continuous`, `FrameEnd::causes`);
    `previous_frame_cpu` takes the host's full measure (eframe's `cpu_usage`).
  - Scopes: `Recorder::scope`, `scope_of(name, instance)` for one row per instance, nested (a scope inside one of
    the same name is part of it); `scope_not_counted` for the panel itself, out of the frame's CPU time, every
    statistic and the scopes around it. Also counters and gauges.
  - Scopes belong to the frames' thread; others, ones outside a frame, out of order or past a limit are counted in
    `health()`.
  - Reads take any `Span` of the recorder's clock, so a paused panel reads the past. `stats`: frames, fps over
    the covered part; interval and CPU as last, mean, median, p95, p99 and worst from a fixed log `Histogram`
    within 1.6 %.
  - Dropped frames: an interval of k budgets counts k - 1, only between continuous frames. A gap past
    `Settings::idle_after` (a begin minus the previous end) is a pause, not drops; a long frame is a stall with
    its drops. Budget from the display, else measured, else 60 Hz, or `BudgetSource::Hz`.
  - `breakdown`: rows by `ScopeId` (it carries its history's generation: after `clear`, a new retention or
    granularity, or off and on, an old one names nothing) with name, instance, per-frame summary, total, self
    time, share, and the rest as "egui and OS"; one pass; `covered` says how far scope history reaches.
  - Also `causes` (a cause no held frame names makes room for a new one), `counters`, `gauges`,
    `FrameSeries::bins` (min, max, mean, median, p99 per column) and `histogram`. Names in results are `Arc<str>`;
    `ScopeToken` is opaque.
  - Settings: `Settings` (retention S26, granularity S27, budget S19, the idle line) and `ReadoutSettings`,
    validated (`SettingsError`). Rings sized by `Sizing` (rate, entry bytes) within `RECORDS_MAX`, `ENTRIES_MAX`
    and the other named limits; allocated when recording turns on, dropped when off (S18).
  - `Readout` ticks at S15 (5 Hz) and holds the worst of the last S16 (1 s) for S16 more; updated before a frame
    begins, it shows idle.
  - Memory: `rss_bytes` (Linux `VmRSS`); with the feature `alloc-count`, `alloc.count` and `alloc.bytes` per frame
    from `ve_alloc_count`. Time from a `Clock` (`ManualClock`, feature `test-support`).
  - Code: `ve_basics/src/perf/`.
  - Tests: `ve_basics/src/perf/tests.rs` (unit tests, a model check over 399 seeds); `ve_basics_benchmarks/tests/it`
    checks a recorded frame allocates nothing; `cargo bench -p ve_basics_benchmarks` measures the cost.
  - Missing: memory on the web (`performance.memory`) and the GPU's buffer bytes.
- ✅ **BAS-12 worker-snapshot**: a worker publishes an `Arc` snapshot that `ui()` takes each frame, with a repaint
  wake; part of the UI rule "comes back fast" (`docs/ux-guide.md` §9).
  - `snapshot::channel(ctx)` gives a `Publisher` and a `Reader`; the lock is held only to swap or clone the `Arc`.
  - `publish` wakes the viewport the reader last took from, and frees the replaced snapshot on the worker.
  - A dropped publisher, a panicked worker included, wakes the UI and sets `Reader::is_closed`; a dropped reader
    makes `publish` return `false`.
  - No thread inside, so it is wasm-clean; the worker is the caller's.
  - Code: `ve_basics/src/snapshot.rs`; rule code in `egui_app_skill/references/ui-guide.md` "Comes back fast".
  - Tests: unit tests in `ve_basics/src/snapshot.rs` and its doc example.

- ✅ **BAS-13 trim-registry**: memory the app can rebuild is dropped on request, with a report of each part's
  bytes; piece S2 of the swap-resume plan.
  - `trim::register(ctx, &Arc<impl Trimmer>)`: a part (name, `bytes`, `trim(level)`) joins the registry in the
    egui context while its owner keeps the `Arc`. Levels: `TrimLevel::Hidden` (what the first frame back does
    not need) and `Pressure` (everything rebuildable).
  - `trim::run` trims every part, then `ve_alloc_count::trim()` (glibc `malloc_trim(0)`) and reads RSS; the
    `TrimReport` holds each part's bytes before and after. `trim_parts` / `TrimReport::add` / `finish` let an
    owner add parts it trims itself. `trim::parts` lists the bytes without trimming.
  - egui's image loaders are a part of every registry: decoded images on Hidden, all on Pressure.
  - The icon cache (`ve_theme::icons::TRIM_NAME`): Hidden keeps the icons the last pass drew, Pressure drops all.
  - ve_gpu's renderer (`ve_gpu::TRIM_NAME`, registered by `ve_gpu::install(ctx, render_state)`, native only):
    Hidden drops the staging copies, Pressure also shrinks the GPU buffers to their starting 64 KiB.
  - ve_backdrop's emulated glass (`ve_backdrop::TRIM_NAME`): Hidden drops the decoded wallpaper and keeps the
    blurred texture drawn (a blur change decodes again), Pressure drops both and the next frame decodes again.
  - Owned memory (`trim::Owned`, `TrimReport::trim_owned`): `Widget::trim` / `trim_bytes` (default: nothing),
    the app's own through `ShellOptions::trim` (ve_shell and ve_app), listed under the app's name.
  - `ve_shell::Shell::trim` / `trim_with` and `ve_app::Shell::trim`: the registry, the body's widgets, the app,
    then the heap; `last_trim` keeps the report. The Debug window's *Memory* section lists every part's bytes,
    has a *Trim (hidden)* and a *Trim (pressure)* button and shows the last report (each part before → after,
    the heap release, resident memory before → after). It is the only trigger until S3 adds presence and
    pressure.
  - Measured (ve_demo headless on kittest's wgpu renderer, every page shown once): RSS 218.2 MiB, a pressure
    trim 207.2 MiB (icon cache 150 KiB → 0, the rest the heap release), 215.6 MiB after the next frame.
  - Wasm-clean: the heap release says `Unsupported` there.
  - Code: `ve_basics/src/trim.rs`, `ve_alloc_count/src/lib.rs` (`trim`, `HeapTrim`), `ve_theme/src/icons/cache.rs`,
    `ve_gpu/src/trim.rs`, `ve_backdrop/src/glass.rs`, `ve_widget/src/lib.rs` (`Widget::trim`),
    `ve_shell/src/memory.rs`, `Shell::trim_with` in `ve_shell/src/lib.rs`, `impl Body for Tiles` in `ve_app/src/lib.rs`.
  - Tests: `trim::tests` in `ve_basics/src/trim.rs`, `trim_runs_and_says_what_it_did` in `ve_alloc_count`,
    `a_trim_drops_the_cache_and_the_next_frame_looks_the_same` in `ve_theme/tests/icons`,
    `ve_gpu/tests/it/trim.rs`, `a_trim_drops_the_pixels_and_the_wallpaper_comes_back` in `ve_backdrop/src/glass.rs`,
    `the_memory_section_lists_and_trims_the_body` in `ve_shell/tests/it/body.rs`,
    `a_trim_reaches_the_widgets_and_the_app` in `ve_app/tests/ui.rs`.
  - Not covered: ve_view3d's and ve_phosphor's GPU buffers (their scene and state, not caches); no ve_demo
    page installs ve_gpu's batch renderer yet.

- ✅ **BAS-14 phase-timing**: with the feature `phase-timing`, a recorded frame shows eframe's, egui's and
  egui-wgpu's own phases as scopes: tessellate, texture upload, submit, present.
  - `FrameRecorder::host_scope_begin`: a scope the host opens; after the frame's end and before the next begin
    it is part of the frame's tail and books into the frame that ended (eframe paints after the app's ui).
    `close_tail` ends a tail for a frame the host does not record.
  - `perf::phase::PhaseLayer`: a `tracing` layer turning the spans of `profiling` (`profile-with-tracing`) under
    `PhaseSettings::targets` into host scopes; `function_scope!` names keep the type and function, at most
    `CALLSITES_MAX`. `PhaseSettings::not_counted` (default `get_current_texture`, `Queue::submit`, `present`) are
    waits for the display, out of the frame's CPU time as eframe counts it. `phase::install` sets it globally.
  - Code: `ve_basics/src/perf/phase.rs`, `ve_basics/src/perf/ring/mod.rs`.
  - Tests: `ve_basics/src/perf/tests.rs` (`host_scopes_after_the_end_book_into_the_frame_that_ended`,
    `host_scopes_outside_a_frame_or_its_tail_count_nowhere`), `ve_basics/src/perf/phase.rs`
    (`eframe_s_spans_become_scopes_of_the_frame`).

- ✅ **BAS-16 draft-undo**: `Draft<T>`, a draft edited apart from the value in force, with bounded undo, for an
  editor that applies its edits only when asked (a policy, a settings form).
  - `Draft::new(in_force)`; `follow(in_force)` takes a new value in force, and an unedited draft follows it;
    `edited()` says whether the draft differs (the title's "edited, not saved", an enabled Save).
  - `edit(|draft| ..)` changes the draft; a call that changed it keeps the state before as one undo step. `undo()`
    takes back the last step; `can_undo`, `undo_len`. Steps stay over a `follow`, so an undo goes back past a save.
  - At most `DRAFT_UNDO_MAX` (32) steps, the oldest dropped first; `with_undo_max` sets another limit.
  - Pure logic, no egui. Steps are not named: the caller's Undo tooltip says what Undo takes back.
  - Source: Scopewright `crates/ui/sw_actors_ui/src/policy.rs` (`Editor`).
  - Code: `ve_basics/src/draft.rs`.
  - Tests: unit tests in `ve_basics/src/draft.rs` and its doc example.

- ✅ **BAS-17 frame-polled-calls**: a panel's calls as `im_promise` promises that run on the app's runtime, never in
  a frame, and whose answer asks for a frame; the UI half of EXT-4 promise.
  - Each call is an `im_promise::Promise` (re-exported as `calls::im_promise`): a `Spec` per call (a read retries
    transient errors, a command runs once), dropping cancels, a logweaver span per call where the app turns it on.
  - `calls::Feed<T, E, G = Refresh>`: a panel's reads, started by a `Trigger` (`Refresh` or the app's own, such as
    a change feed), and its commands beside them, so waiting commands never hold a read back. `send` takes a maker,
    not called when `commands_max` (`COMMANDS_MAX` 16) wait; a finished command tells the trigger and `Refresh`
    reads again. A failed read stays on `read_failure()`; Retry runs it again and its answer is told.
  - `calls::status`: one promise drawn: nothing for `StatusStyle::spinner_after` (200 ms), then a spinner with its
    progress (count, bytes, step) or the time to its next try, then the failure in the error colour with Retry
    (off with its reason when the call cannot run again). Texts through `t!`.
  - `calls::waker(ctx)`: a `Waker` that repaints the viewport current when it was made, for any API that takes a
    waker to tell the UI of a change.
  - `calls::Refresh`: a timer on egui's input time; the first frame reads, then one read each period, one at a
    time; it asks for the frame of the next read. `read_within` brings the next read forward.
  - No runtime of its own: ve_basics takes im_promise without tokio, so it stays wasm-clean; the app makes the
    runtime.
  - Code: `ve_basics/src/calls/`; rule code in `egui_app_skill/references/ui-guide.md` "Calls as promises"; the
    demo page `ve_demo/src/pages/calls.rs`.
  - Tests: `ve_basics/src/calls/tests.rs` (the wake to the polling viewport, the timer, the feed's reads,
    commands, bound, order and a failed read retried), `ve_basics/tests/ui/calls.rs` (a panel in kittest frames:
    timer reads, a command's answer reads again, a full feed disables its button, a failure with Retry, the late
    spinner), `ve_demo/tests/it/calls.rs` (the demo page on a manual runtime).
  - Source: Scopewright `crates/ui/sw_panels/src/calls.rs`, `refresh.rs` and the timer half of `panel.rs`.

- ✅ **BAS-18 countdown-text**: `countdown(now, until)` puts the time left as minutes and seconds, `"4:05"`, beside
  `ago`.
  - Both in seconds on one clock, as `ago` takes them. The minutes do not roll over into hours (`"75:00"`); a time
    past reads `"0:00"`.
  - Source: Scopewright `crates/ui/sw_actors_ui/src/text.rs` (`left`).
  - Code: `ve_basics/src/build_info.rs`.
  - Tests: `countdown_as_minutes_and_seconds_and_its_edges` in `build_info.rs`.

- ✅ **BAS-19 hover-link-outline**: a linked item may wear its highlight in a stroke of its own.
  `hover_link_outline(ui, key, &response, stroke, radius)` is `hover_link` (BAS-3), with the outline drawn in
  `stroke` and `radius`, one stroke width off the item, instead of the default selection-coloured one.
  - Code: `ve_basics/src/hover_link.rs`.
  - Tests: `ve_basics/tests/ui.rs` (`hover_link_outline_draws_the_callers_stroke_instead_of_the_default`).
  - Source: Scopewright `crates/ui/sw_actors_ui/src/actors.rs` (`link`: an accent outline around a linked actor).

- ✅ **BAS-20 wake-without-context**: a thread wakes the window and never keeps its `egui::Context` alive. A thread that
  was the last owner freed the renderer while the process exited, and the app crashed in libEGL on closing.
  - `RepaintOwner` is the UI's end and owns the context; every `ve_shell` and `ve_app` shell keeps one, a host without
    a shell keeps its own. `Repainter` is the thread's end; it does nothing once the last owner is gone.
  - A wake without an owner logs a warning once per context and is made up for when an owner comes.
    `Repainter::has_owner` is the check for a host's test.
  - On it: `calls::waker`, `snapshot`, `Look` (THM-18), the Hyprland listener (OS-5), the pressure watcher (OS-6), the
    swap rehearsal (OS-3), `SpaceMouse`, `Pinch`, the glass's decoder and the handles of `BottomBar`.
  - Closing joins the threads that can be woken: `Look`, Hyprland, pressure, `SpaceMouse`, `Pinch`. The rehearsal and
    the glass's decoder are not joined; they hold a `Repainter` only.
  - Missing: `im_promise::Wake::egui` still stores a context; use `Wake::from_fn` with a `Repainter`.
  - Code: `ve_basics/src/repaint.rs`.
  - Tests: unit tests there and one per place; `ve_shell/tests/it/closing.rs` closes the shell 20 times while its
    threads run.

## Theme (`THM`)

The VHRD design system, crate `ve_theme`, ideas from Rerun's `re_ui` (licence check in the crate docs). Apps opt
in with one call, `ve_theme::setup(&cc.egui_ctx)`: brand fonts plus a dark and a light `egui::Style`, installed
with `ctx.set_style_of(Theme::Dark | Theme::Light, ..)` so egui follows the system preference (fallback dark).
`ve_theme::setup_with(ctx, dark, light)` takes overridden tokens; `Look` (THM-18) takes the colours from the
desktop theme.

Token model: one `Tokens` value per theme holds everything a look needs: `Palette` (named colours, status ramps,
categorical hues, identifier colours), `Space` (xs 2, s 4, m 8, l 12, xl 16, xxl 24), `Radius` (s 2, m 3, l 6),
`Strokes` (thin 1, medium 1.5, thick 2), `Elevation` (popup, window and floating shadows), `TypeScale`, `Chrome`
(bar and row sizes per `Density`) and `Perforation`. `Tokens::apply` turns it into the egui style for one theme and
stores it in ctx memory; widgets and helpers read it back with `Tokens::of_ui(ui)` (by the `Ui`'s dark / light
visuals), never from globals. Colours are vhrd_brand (`web/palette.json`); deviations for a dense tool UI are
listed in `ve_theme/src/tokens.rs`. Interaction (primary, focus, selection) is the brand red, the brand's accent;
crit / danger is a crimson apart from it, and the first chart series (`accent`) stays the CAN teal. Text is WCAG AA on every background (unit-tested); status colours always come with a text label.

- ✅ **THM-1 theme-tokens**: `Tokens` fills a whole egui style from named colours, spacing, radii, strokes, shadows
  and type scale.
  - `Tokens::apply(ctx, theme)` / `apply_to_style` fill text styles, spacing and every visual: all `WidgetVisuals`
    states (noninteractive, inactive, hovered, active, open), window and panel frames, popup and window shadows,
    tooltips, selection, hyperlinks, separators, scroll bars, text cursor, warn / error text.
  - `Tokens::of(ctx, theme)` / `of_ui(ui)` give the installed set back, else the built-in one.
  - Code: `ve_theme/src/tokens.rs`, `ve_theme/src/lib.rs` (`setup`, `setup_with`).
  - Tests: `tokens::tests::apply_installs_both_styles_and_remembers_tokens`; kittest `setup_follows_theme` in
    `ve_theme/tests/ui.rs`.
- ✅ **THM-2 light-and-dark**: `Tokens::dark()` and `Tokens::light()`, both `const`, from the brand dark and light
  sets, with text kept AA.
  - `contrast` module: WCAG luminance, `contrast`, `ensure_contrast`; `Tokens::legible` nudges a colour toward
    `text` until AA, `Tokens::on(fill)` picks the text colour for a fill.
  - `Tokens::high_contrast_dark()` / `high_contrast_light()`: AAA text (7:1), lines at 4.5:1.
  - Code: `ve_theme/src/tokens.rs`, `ve_theme/src/contrast.rs`.
  - Tests: `tokens::tests` `text_is_aa_on_every_background` (text and muted text on bg, surface, raised, hover),
    `derived_text_colors_are_aa` (link, warn, error, selected item),
    `high_contrast_sets_reach_aaa_text_and_strong_lines`; `contrast::tests::ensure_contrast_darkens_until_legible`.
- ✅ **THM-3 typography-and-fonts**: IBM Plex Sans / Mono as the brand faces and a type scale on egui's text styles.
  - Feature `fonts` (default) embeds the faces (OFL files and licence in `ve_theme/fonts/`); `install_fonts` puts
    Plex first in the proportional and monospace families, egui's fonts stay as fallback.
  - `TypeScale`: Small 10.5/14, Body 13/18, Button 13/18, Monospace 12.5/18, Heading 20/26, plus
    `TextStyle::Name("title")` 15/20 and `"caption"` 11/14 (`typography::title()`, `caption()`).
  - egui keeps only the size per text style; line heights apply through `TypeStep::format` and the helpers.
  - Code: `ve_theme/src/typography.rs`, `ve_theme/src/fonts.rs`.
- ✅ **THM-4 widget-styles**: `UiExt` on `egui::Ui` for what `Style` cannot express, each helper with its tooltip.
  - Helpers: `primary_button`, `danger_button`, `section_header`, `panel_title_bar`, `toolbar`, `muted_label`,
    `badge` (`Tone`: neutral, accent, good, warn, crit, off).
  - A state badge takes its brand status ramp (`Tone::badge_colors`: soft fill, line, solid caption raised to
    AAA, `contrast::AAA_TEXT`) and a bold mono caption; accent takes the teal figure fill under `accent`, the
    first series, never `focus`'s brand red, which beside crit would read as an error.
  - ve_dash's `Theme` is built with `Theme::from_tokens`.
  - Code: `ve_theme/src/ui_ext.rs`.
  - Tests: `ve_theme/tests/ui.rs` (`helpers_are_accessible_and_have_tooltips`, `buttons_are_buttons_and_click`,
    `panel_title_bar_returns_right_side_and_title`); `ui_ext::tests` (badge contrast in both themes).
- ✅ **THM-5 theme-gallery**: `ve_theme::gallery::Gallery` shows every egui widget, every helper and the palette
  swatches, the tuning tool.
  - `cargo run -p ve_demo -- --page gallery`: dark and light side by side; further pages for the property panel
    (THM-17), icons (CHR-7), side panel (CHR-6), settings (CHR-10) and top bar (CHR-8).
  - Code: `ve_theme/src/gallery.rs`, `ve_demo/src/pages/gallery.rs`.
  - Tests: snapshots `gallery_dark` / `gallery_light` (wgpu) and AccessKit checks on the helpers (labels, button
    role, click, tooltips) in `ve_theme/tests/ui.rs`.
- 💡 **THM-6 token-hot-reload**: in debug builds, read the tokens from a RON file and re-apply on change, as
  re_ui's `hot_reload_design_tokens` does, so tuning needs no rebuild.
  - Missing: serde on the token types (the `serde` feature covers only `ColorSource` and `Density`), the file
    format and the watcher.
- ✅ **THM-7 number-font**: IBM Plex Mono Bold as the `ve-number` family, so live numbers have bold tabular digits.
  - `number_font(ctx, size)` / `number_text(ctx, text, size)`; every digit has one width, so a ticking value does
    not shift its neighbours.
  - Falls back to plain monospace until the fonts are installed (`NUMBER_FAMILY`).
  - Code: `ve_theme/src/fonts.rs`.
  - Tests: kittest `number_font_digits_are_tabular` in `ve_theme/tests/ui.rs`.
- ✅ **THM-8 brand-font**: IBM Plex Sans Bold as the `ve-brand` family for wordmarks.
  - `brand_font(ctx, size)`, the size a token: `TypeScale::brand`, 21 pt.
  - Falls back to the proportional face until the fonts are installed (`BRAND_FAMILY`).
  - Code: `ve_theme/src/fonts.rs`, `ve_theme/src/typography.rs`.
- ✅ **THM-9 identifier-colours**: `Palette::slug` and `Palette::task` colour identifier text apart from every
  series, status and model colour.
  - `slug` (pale mint / deep mint) for an agent session's slug, `task` (gold / deep gold) for a task name or id;
    ve_dash's `Theme::slug` / `task` carry them; shown in the gallery swatches.
  - Tests: `tokens::tests::identifier_colors_are_legible_and_distinct` (legibility, distance, out of the alert
    hues).
- ✅ **THM-10 categorical-hues**: `ve_theme::hue` lets apps test that categorical colours stay out of the alert hues
  and apart from each other.
  - OKLab distance (`oklab`, `delta_e`), OKLCH hue (`hue_deg`, `hue_gap`), `ALERT_HUES` 5° to 85°, `is_alert_hue`:
    labels, chips, series, hosts and models keep out of the red / orange range reserved for error and warning.
  - The identifier tokens (THM-9) and the axis colours (THM-17) are checked the same way.
  - Code: `ve_theme/src/hue.rs`.
  - Tests: `hue::tests` (`reds_and_oranges_are_alert_hues`, `distance_is_symmetric_and_zero_for_equal`).
- ✅ **THM-11 brand-export-tokens**: every brand colour of `Tokens::dark` / `light` comes from a copy of vhrd_brand's
  palette export.
  - `ve_theme/brand/palette.json` is a copy of vhrd_brand's `web/palette.json` (`just brand` refreshes it);
    `build.rs` turns it into the `ve_theme::vhrd` constants.
  - `Palette::status` holds the brand status groups (`Status`: error, warning, ok, info, neutral, each a `Ramp` of
    solid, soft, line, hover), `Palette::cat` the five categorical hues.
  - `good` / `warn` / `crit` are the solids of ok, warning and error: error apart from the brand red, warning
    apart from the power orange.
  - ve_dash's `Theme` carries `status`, `cat` and `highlight()` (info hover and line, the cross-reference
    highlight).
  - Tests: `tokens::tests` `status_groups_keep_their_contrast`,
    `error_and_warning_are_apart_from_brand_red_and_power_orange`, `palette_copy_matches_the_brand_export`
    (THM-12).
- ✅ **THM-12 palette-copy-test**: the test that the palette copy equals the brand export reads no host state.
  - `tokens::tests::palette_copy_matches_the_brand_export` compares `ve_theme/brand/palette.json` with the file
    `VHRD_BRAND_EXPORT` names, and prints "skipped: vhrd_brand export missing" without it.
  - `just brand-check` sets it to the sibling vhrd_brand checkout's `web/palette.json`.
- ✅ **THM-14 emoji-fallback**: a Noto Emoji subset after Plex, so status and tracker emoji draw their own glyph.
  - `install_fonts` adds `NOTO_EMOJI` (`fonts/NotoEmoji-subset.ttf`, 35 KB, Noto Emoji Regular, monochrome, OFL,
    licence in `fonts/LICENSE-NotoEmoji.txt`) right after Plex and ahead of egui's built-in emoji fonts, which
    lack newer emoji or draw another picture (📋 as a tag).
  - The code points are in `fonts/emoji-glyphs.txt`; add a line there when an app needs another emoji.
    `just emoji-font` downloads the current release and regenerates the subset (fonttools through uv).
  - Not covered: ✓ and ✗ (not in Noto Emoji; egui's fonts draw them).
  - Tests: snapshot `status_vocab_emoji` in `ve_theme/tests/ui.rs`.
- ✅ **THM-15 status-colour**: `ve_theme::status` maps the task tracker's status words onto a glyph and a `Tone`.
  - `STATUS_GLYPHS` covers `[task_status]`, `[project_status]` and `[log_kinds]`; `status_glyph(name)` looks one
    up.
  - `status_icon(ui, name, tooltip)` draws a status by its config key (an unknown name draws the bare word in the
    neutral tone); `status_icon_with(ui, glyph, tone, tooltip)` draws any glyph for an app's own vocabulary.
  - The bundled emoji fonts have outlines alone: such a glyph is one coverage mask tinted by the text colour, so
    tinting a status glyph is colouring a label. egui 0.38 draws a colour font of the system in its own colours; it is
    asked only for characters the bundled fonts lack.
  - Code: `ve_theme/src/status.rs`.
  - Tests: `status::tests` (`known_name_resolves_and_unknown_does_not`, `names_are_unique`); kittest
    `status_icon_shows_tooltip_and_falls_back_for_unknown_names`, snapshot `status_vocab_color`.
- ✅ **THM-16 neutral-status-glyphs**: status glyphs in the neutral tone stay legible: they ink in `text_muted`, not
  in a hairline colour.
  - `Tone::ink(tokens)`, the colour of text or a glyph in a tone: `Tone::color`, except `Neutral`, which inks in
    `text_muted` (6.8:1 dark, 5.3:1 light) rather than its base `line_strong` (2.2:1).
  - `status_icon` and `status_icon_with` draw with it, so 📋 planned, 💡 idea and ⬜ stub stand out.
  - Tests: kittest `status_glyphs_stand_out_in_both_themes` (the painted colour at least 3:1 on the background in
    dark and light), snapshot `status_vocab_color`.
- ✅ **THM-17 property-panel-widgets**: `ve_theme::props`, the parts of an editor's side panel, styled from the
  tokens in dark and light.
  - Containers: `Pane` (tool buttons on top, a quiet title, the body), `SubPane` (header row with title, centre
    text and summary or badges; folds, and folded the summary says what is inside), `Group` (a lighter rounded
    box with a quiet title), `PropertyRow` (a small label above its input), `Facts` (read-only label and value
    pairs, long values cut and whole on hover).
  - Inputs: `ScalarField` (drag sideways, Shift finer, click or Enter to type, Esc cancels, `,` as decimal point,
    a unit at the right, an axis chip at the left, tabular digits, fixed decimals; `parse_number`), `VecField`
    (two or three fields with X, Y, Z chips in `axis_colors`: categorical pink, lime and blue, out of the alert
    hues), `Segmented`, `ToggleChip`.
  - Lists: `ListView` with `ListRow` (selected-row fill, a status word in a learned-width lead column, a slim
    neutral scroll bar), `filter_field`; `notice` and `hint`.
  - Every interactive part takes its tooltip and a `disabled_because` reason; a segment or chip that is off is
    hatched (THM-41). `style_ui` gives one `Ui` the ve_theme style in an app that keeps egui's.
  - Code: `ve_theme/src/props.rs`; the gallery's *Property panel* page (`gallery::PropsGallery`).
  - Tests: `ve_theme/tests/props.rs` (snapshots `props_dark` / `props_light`, `scalar_field_drags`,
    `scalar_field_types_and_cancels`, `vec_field_axes`, `segmented_picks_and_disabled_says_why`, `list_rows_pick`,
    `sub_pane_folds`, `facts_settle_when_a_value_grows` and more); unit tests in `ve_theme/src/props.rs`.
  - Refs: P2605#13nov-1624.
- ✅ **THM-18 desktop-theme-colours**: `ColorSource` chooses where the colours come from: the desktop theme, the
  brand, or the brand with a fixed accent.
  - `ColorSource` is a setting saved as `"desktop"`, `"brand"` (the default: the brand set, its red accent) or
    `"#rrggbb"`; serde behind the `serde` feature. A new app starts on the red brand whatever the desktop theme;
    *Fixed accent* starts at the teal series colour.
  - *Desktop* reads omarchy's `colors.toml` (`omarchy_colors_path`, `DesktopColors::parse`): its accent goes into
    `accent`, `primary`, `focus` and the selection of both styles (`Tokens::with_accent`); its background,
    lighter background, foreground, dark foreground and selection into the style of its mode
    (`Tokens::with_desktop`; a mid-grey background is moved toward black or white first). No file: the brand.
  - Every text, line, status and fill colour is then made legible again, moved only as far as needed;
    `Tokens::contrast_problems` lists the THM-2 promises that fail.
  - `Look` (native only) installs it in place of `setup` and reads the file once a second on a thread,
    re-applying on a theme switch; `Look::ui` is the control, with a status line naming the theme and the file or
    why there is none.
  - The shell (`ve_shell`, and `ve_app`'s `Shell` on it) uses `Look`: the setting in its Settings window, saved
    with the layout; `ShellOptions::desktop_theme` names the file (`None` in tests). The app template's
    `main.rs` still calls `setup`.
  - Code: `ve_theme/src/desktop.rs`, `ve_theme/src/look.rs`.
  - Tests: `desktop::tests` (`parses_omarchy_colors`, `the_setting_round_trips`, `desktop_colours_go_where_they_fit`,
    `every_source_keeps_the_contrast`), `look::tests` (`follows_the_file_and_falls_back_to_brand`,
    `the_watcher_applies_a_switch_by_itself`); `ve_app/tests/ui.rs` (`colours_follow_the_desktop_theme_and_the_setting`,
    `snapshot_with_a_desktop_theme`: snapshot `shell_tokyo_night`); `ve_shell/tests/it/chrome.rs`
    (`a_new_app_starts_on_the_red_brand`).
- ✅ **THM-21 figure-colour-pairs**: `Palette::figure` (`Figure` of `Pair`s: ink and fill) holds the kind colours of
  figures: blue, green, purple, teal, pink and neutral, the same values as the docs' figures (vhrd_zensical
  `vz-figures.css`, the WireWeaver `bits` fence) in dark and light; pink stands in for the docs' amber, an alert hue.
  First user: `ve_bits` (BITS-2).
  - Code: `ve_theme/src/tokens.rs` (`FIGURE_DARK`, `FIGURE_LIGHT`).
  - Tests: `figure_pairs_are_categorical_distinct_and_legible` (no alert hue, inks apart, ink legible on its fill).
- ✅ **THM-22 compact-window-header**: `ve_theme::window::Window`, a floating window whose header is a widget frame's
  (26 pt band, 12.5 pt title, fold caret, close button) instead of egui's title bar, a heading plus the window
  margin above and below it.
  - A drag on the header moves the window, a double click folds it; a drag on the body does not move it. Folded,
    the header keeps the window's width. `is_moving` tells a dragged window for the backdrop's light.
  - Used by the shell's About, Settings and Debug windows, the SpaceMouse calibrate window, the backdrop
    playground.
  - The Settings window's panel has no title row of its own (`title_row(false)`): one header band names it.
    Test: `the_settings_window_names_itself_once_in_its_header`.
  - Code: `ve_theme/src/window.rs`. Tests: its unit tests (header height, fold, drag, close).
- ✅ **THM-23 motion-tokens**: `Tokens::motion` (`Motion`: hover 0.12 s, toggle 0.14 s, panel 0.18 s, glide
  0.12 s, loop 1.6 s, blink 0.6 s for 8 s, `Easing::CubicOut`) and `ve_theme::motion`, so every animated piece
  shares its times: `fade` (hover time), `toggle` (toggle time), `slide` (panel time), `Glide` (a value, point or
  rectangle running to a new target over the glide time; `jump` for a move too far), `duration` for any other
  time, `blink` and `blink_after` (THM-50).
  - `Glide` starts from where it was drawn the frame before and moves on the frame the target changes. Each frame
    moves it by the frame's time, at most `GLIDE_STEP_MAX_SECS` (1/30 s), so a slow frame (a page built on a
    click) never skips the glide. One not drawn the frame before shows its target, never a run from a stale place.
    `within(origin)` glides relative to its control, so a scroll carries it: the motion demo's strip, the card
    picker's marker, the frame edge's light.
  - Reduced motion: `Style::animation_time` 0 makes every transition 0 s; the loop keeps its period and `reduced`
    tells a loader to show its still form. Slow motion: `set_slow` multiplies every duration; `slow_switch` (×4)
    sits in the shell's Debug window and the gallery.
  - Time from egui's input only (web-clean); repaints only while something moves.
  - Gallery: the Widgets sheet's *Motion* section (token values, a fade swatch, a toggle knob, a glide plate). The
    swatch and the knob are controls too: a click on either flips *Animate*.
  - Code: `ve_theme/src/motion.rs`; the switch in `ve_shell/src/windows.rs`.
  - Tests: `motion::tests` (brand set, easing ends, slow and reduced, toggle timing, glide retarget, jump, slowed,
    reduced, first frame, slow frame, stale glide, within); `ve_theme/tests/ui/motion.rs` (frames a glide repaints:
    normal, ×4, reduced; a scroll mid-glide carries the plate; switch and tooltips; swatch and knob flip *Animate*);
    `ve_shell/tests/it/body.rs` (`the_body_adds_debug_sections_and_runs_its_actions`: the Debug switch).
  - Design: P2605 `design/ui-sandbox-ideas.md`, Foundations.
- ✅ **THM-24 gradient-painter**: `ve_theme::paint`, meshes whose vertex colours follow a function: n-stop linear
  gradient over a rounded rectangle, OKLCH hue ramp, conic arc strip, ring along any outline with a radial falloff,
  additive colour. CPU only, so glow, wgpu, the browser and kittest snapshots all draw it.
  - `fill` (columns and rows at most 4 pt apart, exact corners), `ring`, `arc`, `strip` (a `Spot` per vertex:
    position, place along, side); `Gradient` (`Mix::Gamma` or `Oklab`), `HueRamp`, `Oklch` with chroma gamut
    clipping; `linear`, `radial`, `conic` place a ramp on a shape; `additive` is premultiplied alpha 0. Edges get a
    one-pixel feather, as egui's shapes.
  - A mesh leaves `paint::` whole or not at all (`add_mesh`, with a `debug_assert`): a rectangle narrower than the
    feather draws nothing, never vertices without triangles, which wgpu refuses.
  - Shown in the gallery's Gradients section.
  - Code: `ve_theme/src/paint/` (`mod.rs`, `color.rs`, `mesh.rs`, `demo.rs`).
  - Tests: `paint::color::tests`, `paint::mesh::tests` (area, step, feather, outline direction, ring width, arc
    `along`, thin strips, slivers empty or whole); `ve_theme/tests/ui/paint.rs` (snapshots `paint_{dark,light}_{1x,2x}`, captions and
    tooltips in a wrapping row).
  - Design: P2605 `design/ui-sandbox-ideas.md`, Foundations.
- ✅ **THM-25 animated-switch**: `props::Switch`, a 28 × 16 pt track whose 12 pt knob slides over the toggle time, a
  check mark drawn in the knob, a hover ring, a knob that stretches 3 pt while pressed. Label, tooltip,
  `disabled_because`; reads as a checkbox to accessibility tools.
  - Colours from `Tokens` only; time and easing from `ve_theme::motion` (`toggle`, `fade`), so slow and reduced
    motion apply. Shown in the gallery's props page, sub-pane Switches.
  - The knob's mark keeps 3:1 against the knob (`knob_mark`, toward `Tokens::on`): `legible` pushed it toward
    `text`, the knob's own colour, so it vanished in the dark theme.
  - Code: `ve_theme/src/props/switch.rs` (`Switch`). Tests: `ve_theme/tests/props/switch.rs` (click, disabled,
    repaint only while moving, reduced motion); `props::switch::tests::the_knob_mark_stands_out_from_the_knob`.
  - Design: P2605 `design/ui-sandbox-ideas.md`, block 7.
- ✅ **THM-26 animated-checkbox**: `props::Checkbox`, a 14 pt box whose mark draws itself (`trace`) over the toggle
  time and which bounces once on checking (out-back); an indeterminate bar (`indeterminate(true)`, a look only).
  - A press squashes the box (15 % wider and lower) over the hover time, as the switch's knob stretches; the box
    of a `ToggleChip` is the same check box (`paint_check_box`), 12 pt.
  - Code: `ve_theme/src/props/switch.rs` (`Checkbox`, `paint_check_box`, `trace`). Tests: `props::switch::tests`
    (trace), `ve_theme/tests/props/switch.rs` (click, indeterminate, disabled,
    `a_check_box_press_squashes_like_the_switch`).
  - Design: P2605 `design/ui-sandbox-ideas.md`, block 6.
- ✅ **THM-27 icon-expand-button**: `props::IconExpandButton`, a 24 pt icon button that widens into icon and label
  on hover or focus, painted over its neighbours on a foreground layer so nothing moves. UI playground block 1.
  - Filled at rest, no edge (`props::control_fill`, a step over the raised pane), as the playground's icon
    buttons; the fill runs to `primary` and the label fades in over the hover time (`motion::fade`);
    `leftwards` opens it to the left at a right edge; `disabled_because` still opens it and says why on hover.
  - Shown in the Property panel gallery's *Icon buttons* sub-pane.
  - Code: `ve_theme/src/props/icon_expand.rs`. Tests: `ve_theme/tests/ui/icon_expand.rs` (24 pt slot, neighbour
    stays, click), gallery snapshots.
  - Design: P2605 `design/ui-sandbox-ideas.md`.
- ✅ **THM-28 gradient-hover-button**: `GradientButton`, a plain button at rest (egui's button fill and edge, body text)
  whose cover slides off along
  a 13 pt slant (`SLANT`) over the panel time on hover or focus and reveals a gradient from `primary` to the new
  `Palette::primary_2`. UI playground block 3.
  - The label is split where the edge crosses its middle (`cover_edge_x`): body text over the cover,
    `Tokens::on(primary)` over the gradient, AA on both ends and between (unit tests). `disabled_because` greys it
    and the tooltip says why. The sweep and its repaints come from THM-23, the gradient from THM-24.
  - `cover_polygon` is the covered part of the rounded rectangle.
  - Code: `ve_theme/src/gradient_button.rs`; `primary_2` in `tokens.rs`; the Widgets sheet, section *Buttons*.
  - Tests: `gradient_button::tests` (AA across the gradient, cover all/none/half, slant); `ve_theme/tests/ui/gradient_button.rs`
    (click, disabled, sweep frames normal and ×4, snapshots `gradient_button_{dark,light}`).
  - Design: P2605 `design/ui-sandbox-ideas.md`.
- ✅ **THM-30 loading-indicators**: `ve_theme::loading`: `Spinner` (ring with a fading tail), `TypingDots`,
  `RunningBar` (no total), `SkeletonRows` (placeholder rows with a sweep), `ProgressRing` (known value). They run
  in step from the clock and keep a still busy form under reduced motion. UI playground blocks 45 to 48 and 50.
  - Phase from egui's clock over `Motion::loop_secs` (`loading::phase`), so slow motion slows all together;
    `.animated(false)` or `animation_time` 0 shows the still form (three-quarter ring, level dots, dotted track,
    grey rows) and stops the repaints. Every loader takes `.waiting_for(..)`: tooltip and accessible label;
    `ProgressRing` reports its percent.
  - Sizes, colours from `Tokens`, tails and fills from THM-24's `paint::arc` and `paint::fill`. As the playground's:
    the spinner runs over a dim `line` track with a round head; the ring fills blue (THM-61) with round
    ends and a smaller `%` after the number; the running bar's segment ends in the full blue; skeleton lines are
    pills.
  - The bottom bar's job strip (CHR-5) does not use `RunningBar` yet.
  - Gallery: the Widgets sheet's *Loading* section, with a switch that runs the loaders (off by default).
  - Code: `ve_theme/src/loading.rs`. Tests: `loading::tests`; `ve_theme/tests/ui/loading.rs` (repaints, shared
    phase, slow motion, labels, ring value, whole meshes over a loop at 1 ms steps).
  - Needs: THM-23, THM-24. Design: P2605 `design/ui-sandbox-ideas.md`.
- ✅ **THM-31 tag-field**: `props::TagField` over `Vec<String>`: chips in a field that grows a row as they wrap;
  Enter or a comma adds, × or two Backspaces remove, a paste splits, a refused tag says why. UI playground block 53.
  - Backspace on the empty editor marks the last chip and the line under the field says so; a second removes it.
  - Refused (a duplicate in any case, past `TAG_CHARS_MAX` / `TAGS_MAX` or the caller's `max_chars` /
    `max_tags`, the caller's `validate`): the text stays typed and the line under the field says why
    (`Refused`) while the text is unchanged.
  - Optional `suggestions` in a list under the field, matched as the palette matches
    (`ve_basics::actions::match_query`, shared with `Actions::find`), tags left out; arrows pick, Enter or a
    click adds. Chips tinted as the playground's: `primary` fill at 14 % over the field, a 55 % `primary` edge,
    `primary` text; `category` tints a tag with its `Palette::cat` colour the same way. `disabled_because` keeps
    the chips. The `hint` ("Add a tag" without one) stays after the last chip while nothing is typed.
  - Sizes: field 24 pt, chips 18 pt high, 6 pt padding, pill radius 9 pt, 4 pt gaps, 11 pt text, × 8 pt in a
    14 pt hit area; a row adds 22 pt.
  - Not built: the design's optional one-row form for a table cell, ending in `+N` with a popup.
  - Code: `ve_theme/src/props/tag_field.rs`; the gallery's *Property panel* page, sub-pane *Tags*.
  - Tests: `ve_theme/tests/props/tag_field.rs` (`tag_field_enter_and_comma_add`, `tag_field_paste_splits`,
    `tag_field_removes_by_cross_and_two_backspaces`, `tag_field_refusal_says_why`, `tag_field_suggestion_by_keys`,
    `tag_field_suggestion_by_click`, `tag_field_disabled_says_why`; snapshots `tag_field_rows`,
    `tag_field_suggestions`); unit tests in `props::tag_field::tests`.
  - Design: P2605 `design/ui-sandbox-ideas.md`.
- ✅ **THM-32 path-field**: `props::PathField`: a path as clickable steps, edited as text on F2 or a click past the
  end; inner label, browse button firing the caller's picker, middle steps folded into a popup; no I/O inside.
  UI playground blocks 52 and 8.
  - Any separator char (`/`, `\`, `.`, `›`); a leading one is a root step. Steps but the last are links that
    return the path through them (`PathFieldResponse::picked`); the caller decides what a pick does.
  - Enter applies a typed path through the caller's `validate`, Esc keeps the old one; a refusal stays beside
    the field in a line reserved whenever there is a `validate`. Typed text is capped at `PATH_CHARS_MAX`.
  - Steps that do not fit fold into `…`, whose menu lists them; the first step and at least the last two stay.
  - Disabled: no picks, edits or browse; the field's tooltip gives the reason over every part.
  - Shown on the gallery's props page (sub-pane *Paths*).
  - Code: `ve_theme/src/props/path_field.rs`. Tests: its unit tests (split, fold), `ve_theme/tests/props/path_field.rs`
    (pick, fold menu, click and F2 editing, refusal, Esc, browse, disabled reason; snapshots
    `path_field_{dark,light}_{1x,2x}`).
  - Design: P2605 `design/ui-sandbox-ideas.md`.
- ✅ **THM-33 scalar-stepper**: `ScalarField::stepper(step)`: − and + buttons that repeat while held, keys step, the
  wheel only with focus, a button at its limit disabled with the reason. UI playground block 58.
  - One 24 pt box around the three with one edge and the field's focus edge; − and + are 20 pt squares inset 2 pt
    (`props::control_fill`, lighter on hover and press); the value and its unit centred together.
  - Code: `ve_theme/src/props/stepper.rs`, `props.rs` (`ScalarField::stepper`); gallery: Property panel sheet;
    tests in `ve_theme/tests/props.rs`.
  - Design: P2605 `design/ui-sandbox-ideas.md`.
- ✅ **THM-34 card-picker**: `props::CardPicker`: one choice out of a few as stacked cards, as the playground's:
  a 16 pt icon top left and the radio mark top right, the title under them, a muted description under it; cards
  72 pt high (`CARD_HEIGHT`), a caption line more when a description needs two, all alike; raised fill, radius l;
  the picked card a 1.5 pt `focus` edge over an 8 % `primary` wash, its radio a `focus` disc with a check mark;
  140 pt narrowest (`CARD_WIDTH_MIN`); cards wrap, arrows move the pick over cards that are on, a card that is off says
  why and is hatched (THM-41). One tab stop (feature `phosphor`); the selection marker glides (`motion::Glide`).
  UI playground block 59.
  - Code: `ve_theme/src/props/card_picker.rs`; gallery: Property panel sheet, sub-pane "Cards"; tests in
    `ve_theme/tests/props/card_picker.rs` (`a_long_description_makes_the_cards_taller`; snapshots
    `card_picker_{dark,light}`).
  - Needs: THM-23. Design: P2605 `design/ui-sandbox-ideas.md`.
- ✅ **THM-35 drop-zone**: `props::DropZone`: a dashed 72 pt box (32 pt one-row form) that lights while files hover
  the window, returns the dropped files and fires the caller's picker on click. UI playground block 36.
  - Files come back as `egui::DroppedFileHandle` (path on desktop, bare name on the web, bytes through the handle),
    only those dropped with the pointer on the box. A click or Enter / Space reports `browse`; no I/O inside.
  - `accept` refuses a file with a reason, `max_files` caps a drop; reasons stay in a reserved line under the box
    until the next drop. Lit state: radial `paint::fill` glow and `motion::fade`, "Release to drop".
  - Disabled: nothing dropped or browsed; the box's tooltip gives the reason.
  - As the playground's: no fill at rest, radius l, the upload icon (`ph::UPLOAD_SIMPLE`, muted, the accent while
    lit, lifting 2 pt) 20 pt above the text, 16 pt left of it in the one-row form; none without `phosphor`.
  - Shown on the gallery's props page (sub-pane *Drop zones*).
  - Code: `ve_theme/src/props/drop_zone.rs`. Tests: `ve_theme/tests/props/drop_zone.rs` (heights, drop on and
    beside the box, click, refusal, cap, disabled, hover; snapshots `drop_zone_{dark,dark_lit,light}`).
  - Design: P2605 `design/ui-sandbox-ideas.md`.
- ✅ **THM-38 raised-inputs**: every input box is raised: `props::input_fill` (fields, lists, segmented tracks,
  tag, path and stepper fields, cards) and egui's `extreme_bg_color` / `text_edit_bg_color` are halfway from
  `surface_raised` to `hover` in dark (white in light), a step over the raised sub-pane, as the UI playground's
  inputs; they were darker than the surfaces. Owner's answer to P2605 Q22 (7 Dec 2026).
  - Code: `ve_theme/src/props.rs` (`input_fill`, `control_fill`), `tokens.rs` (`visuals`).
  - Design: P2605 `design/ui-sandbox-ideas.md`, *Fidelity review*.
- ✅ **THM-41 disabled-hatch**: one disabled look: a surface that is off wears diagonal hatch lines in
  `line_strong`, 6 pt apart (`HATCH_PITCH`), clipped exactly to its rounded outline, fading to 30 % under its labels
  (`HATCH_UNDER_LABEL`) so they stay legible; its label is muted, it takes no hover ground and no click, and its
  tooltip still says why.
  - Worn by a `Segmented` segment, a `CardPicker` card and a `ToggleChip` that are off.
  - Their labels were laid out in a fixed colour, so the muted and the selected ink never showed; they take the
    paint's colour now.
  - Code: `ve_theme/src/hatch.rs` (`paint_disabled_hatch`, `hatch_segments`); callers in `props.rs`,
    `props/card_picker.rs`. Tests: `hatch::tests` (inside the outline, pitch, fade under a label);
    `ve_theme/tests/props/disabled.rs` (hatch, no hover ground, no click, reason, muted label; snapshots
    `segmented_disabled_{dark,light}`).
- ✅ **THM-45 two-state-controls**: every two-state control is a `props::Switch` or a `props::Checkbox`, both
  animated the same way (press squash, motion tokens); `UiExt::check` and `UiExt::switch` stand in for egui's
  `ui.checkbox` and `toggle_value`.
  - Every crate, demo page and settings window uses them; clippy's `disallowed-methods` refuses egui's
    `Ui::checkbox`, `Ui::toggle_value` and `Checkbox` (the root `clippy.toml`, repeated in each crate's own).
  - Code: `ve_theme/src/ui_ext.rs` (`check`, `switch`), `clippy.toml`. Tests: `ve_theme/tests/props/switch.rs`
    (`ui_check_and_switch_are_the_props_controls`).
- ✅ **THM-70 rows-name-their-controls**: a screen reader and a test find the control of a property row or a settings
  row by the name of its row.
  - A control without a label takes the name of its row before its tooltip: egui 0.38 gives a control without a name the
    text of its tooltip.
  - Code: `ve_theme/src/props/row_name.rs`. Used by `PropertyRow`, the settings rows, `ScalarField`, `TextField`,
    `Switch` and `CheckBox`.
  - Test: `a_setting_a_later_layer_decides_says_why_it_cannot_change_here` (`ve_settings/tests/it/main.rs`).
- ✅ **THM-71 theme-picker**: `theme_picker` chooses the system's theme, dark or light in words. egui 0.38's own picker
  shows icons only. Used by the shell's settings and the backdrop playground.
  - Test: `the_theme_is_chosen_in_words` (`ve_shell/tests/it/chrome.rs`).
- 🐛 **THM-72 icon-shadowed-by-hack**: in a label or an `ActionButton`, `ph::ARROWS_OUT` draws a padlock. egui's Hack font
  has glyphs of its own at U+E0A0 to E0A2 and U+E0B0 to E0B3 and comes before the Phosphor font there. An `IconImage` or
  a `Picture` is right. Fix: put the icon font before Hack, or take these code points out of it.
  - Code: `ve_theme/src/fonts.rs`.
- ✅ **THM-40 inline-property-row**: `PropertyRow::inline`: the label left and the control right on one line, as the
  UI playground's settings card ("Clip length … [− 45 s +]"); the label column is learned per pane, the control
  keeps its natural width (learned per row), the row stacks when the pane is too narrow for both.
  - `hint` (a muted line under the row) and `disabled_because` (control off, the reason shown under the row) work
    inline and stacked. Gallery: group "Inline rows" (stepper, switch, segmented, a disabled row).
  - Code: `ve_theme/src/props.rs` (`PropertyRow`, `inline_row`), `ve_theme/src/gallery.rs`. Tests:
    `ve_theme/tests/props/inline_row.rs` (wide, narrow, snapshots `inline_row_*`).
  - Design: P2605 `design/ui-sandbox-ideas.md`, *Fidelity review*, "Not built".
- ✅ **THM-39 linear-animations-off-tokens**: every UI transition runs on THM-23's motion helpers, with the
  brand easing, slow motion and reduced motion; none uses egui's linear `animate_*` with a time of its own.
  - Moved: the top bar's panel toggle icon (`Glide` over the panel time, `ve_theme/src/topbar/parts.rs`), the
    frame's fold (`motion::slide`, `ve_frame/src/frame.rs`; `FOLD_SECS` is gone), ve_dash's steady width
    compaction (`Glide`, `ve_dash/src/steady.rs`).
  - Found in the sweep and moved: the command palette's fade (`FADE_SECS` is gone, `command_palette/mod.rs`),
    the frame's landing glow (`frame.rs`) and pluck hop (`ve_frame/src/dock.rs`), the panel's reveal flash
    (`panel/reveal.rs`; it still shows under reduced motion).
  - Left on their own clocks: simulations, not transitions (ve_settle's cooling, the backdrop's field, the pie
    menu's input).
  - For code without a `Ui`: `Motion::of_ctx`, `motion::reduced_in`, `duration_in`; `Motion::progress` eases a
    transition timed from its start.
  - Tests: `topbar/parts.rs` (`the_glyph_eases_over_the_panel_time_and_slows`), `steady.rs`
    (`the_compaction_eases_and_slows_in_slow_motion`), `panel/reveal.rs` (`the_flash_eases_and_slows_in_slow_motion`),
    `ve_theme/tests/ui/command_palette.rs` (`the_sheet_comes_in_eased_and_slows_in_slow_motion`),
    `ve_demo/tests/it/frame_motion.rs` (fold, glow, pluck).
- ✅ **THM-42 click-places-cursor**: a click on a field's text puts the cursor at the char clicked, nothing
  selected; a click in its free space (padding, unit, the empty part) keeps the field's default: the whole number
  selected in `ScalarField`, `VecField` and the stepper, the cursor at the end in `PathField`. A drag over text being
  typed selects that range; a drag over a number not being typed still changes the number.
  - A click on `PathField`'s last step opens the edit box with the cursor at that char. `TagField`'s input and
    `filter_field` are egui text boxes and did so already; the tests keep them so.
  - Code: `ve_theme/src/props/text_cursor.rs`; `scalar_look.rs` (where the number sits), `props.rs`
    (`ScalarField`), `path_field.rs` (`LastStep`).
  - Tests: `ve_theme/tests/props/field_interaction.rs` (`scalar_click_on_text_places_the_cursor`,
    `scalar_click_in_free_space_selects_all`, `scalar_drag_over_text_while_typing_selects_the_range`,
    `vec_click_on_text_places_the_cursor`, `stepper_click_on_text_places_the_cursor`,
    `path_click_on_last_step_places_the_cursor`, `path_edit_click_and_drag_on_text`,
    `tag_input_click_on_text_places_the_cursor`, `filter_click_on_text_places_the_cursor`).
- ✅ **THM-43 vec-edge-over-band**: a field with an axis chip (`VecField`, `ScalarField::axis`) draws its edge
  after the chip, so the hover and focus edge runs its whole length: one open line from the band's top right, along
  the top, round the rounded right corners, back along the bottom to the band. With focus the edge takes the axis
  colour (X pink, Y lime, Z blue as the band) instead of `focus`; hover stays `line_strong`.
  - Code: `ve_theme/src/props/scalar_look.rs` (`edge_from_band`, `ScalarField::paint_box`), `props.rs`.
  - Tests: `ve_theme/tests/props/field_interaction.rs` (`vec_edge_meets_the_band_in_the_axis_colour`); snapshots
    `props_dark` / `props_light`.
- ✅ **THM-44 path-field-one-hover**: `PathField` has one hover state: the box's edge lights the same wherever the
  pointer is inside it (a step link, the last step, an arrow, the browse button), and shows `focus` only while the
  field has focus or is being edited. The steps and the browse button sit on top of the field, so its own hover was
  lit only over the arrows.
  - Code: `ve_theme/src/props/path_field.rs` (`paint_frame`).
  - Tests: `ve_theme/tests/props/field_interaction.rs` (`path_hover_is_one_state_for_the_whole_field`).
- ✅ **THM-47 empty-state**: `EmptyState`: what a view says while it has nothing to show. A title, a line saying
  what will appear there, and the actions that fill it. An action that cannot run yet stays visible, disabled,
  with its reason under it and on hover. The content sits centred a fifth down the view, at most 420 pt wide.
  - Code: `ve_theme/src/empty_state.rs`.
  - Tests: `ve_theme/tests/props/empty_state.rs`.
- ✅ **THM-48 commit-text-field**: `props::TextField`: a text set on Enter, Tab or a click elsewhere, taken back
  with Escape. The field shows a value the caller keeps and sets nothing: `TextFieldResponse::committed` holds the
  typed text once, in the frame it is committed, when it differs from the value.
  - The draft lives in egui memory under the field's id (`id_salt`), so a new read of the value underneath (a
    device polled, settings loaded again) leaves the text being typed alone.
  - A caller that cannot take the text calls `TextFieldResponse::refuse`: it stays in the field as a draft, to be
    fixed or taken back. `trim` drops blanks at the ends; typed text is capped at `TEXT_CHARS_MAX`.
  - Tooltip with how to set it; `disabled_because` shows the value greyed, the reason on hover, and drops a draft.
  - Shown on the gallery's props page (sub-pane *Texts*).
  - Code: `ve_theme/src/props/text_field.rs`. Tests: `ve_theme/tests/props/text_field.rs` (Enter, Escape, a click
    elsewhere, the same text, a new value under a draft, a refused text, disabled); snapshots `props_{dark,light}`.
  - Source: Scopewright `crates/ui/sw_devices_ui/src/edit.rs` (`Draft`) and the text half of `control()` in
    `crates/product/scopewright/src/settings.rs`.

- ✅ **THM-49 why-not-buttons**: `ActionButton`: a plain, primary, danger or icon button with its tooltip as an
  argument, off with the reason it says (`disabled_because(Option<..>)`, as `props::Switch`). Off, every role wears
  the one disabled look (THM-41): the plain rest fill, never the role's, hatched, the label muted, as wide as on;
  no click, no focus, the reason on hover. An icon button is named for screen readers apart from its glyph.
  - `UiExt::primary_button` and `danger_button` are built on it. Gallery: the Buttons section, a row off.
  - Code: `ve_theme/src/action_button.rs`, `ui_ext.rs`, `hatch.rs` (`disabled_hatch`).
  - Tests: `ve_theme/tests/ui/action_button.rs` (clicks and tooltips, off says why, no fill and hatched in both
    themes, the same size off, inside a disabled `Ui`); snapshots `gallery_{dark,light}`.
  - Source: Scopewright `sw_devices_ui/src/list.rs` (`button`), `sw_actors_ui/src/policy.rs` (`icon`, `save`),
    `actors.rs` (`stop_all`), `waiting.rs` (`tab_ui`), `sw_devices_ui/src/roles.rs` (Remove).
- ✅ **THM-50 blink-in-place**: a thing that needs attention blinks in place (UX guide "Interruptions match their
  weight"). `motion::blink` is on for `Motion::blink_secs` (0.6 s) and off as long, for as long as it is called;
  every blink on screen keeps one phase. `motion::blink_after(ui, since)` blinks for `Motion::blink_for_secs` (8 s)
  after `since`, then stays on.
  - Reduced motion: steady on. Slow motion stretches both times. Time from egui's input; each asks for a repaint
    at its next flip, never every frame, and none once it stays on. `blink_in` and `blink_after_in` take a
    `Context`.
  - Gallery: the Motion section's *waiting* badge and *Arrive* with its *arrived* badge.
  - Code: `ve_theme/src/motion.rs` (`blink`, `blink_after`, `blink_phase`).
  - Tests: `motion::tests` (`a_steady_blink_flips_each_half_and_names_the_next_flip`,
    `a_blink_after_arrival_stops_on_after_its_run`, `a_blink_before_its_start_or_without_a_half_stays_on`,
    `blink_asks_for_a_repaint_at_the_flip_and_stays_on_when_reduced`,
    `blink_after_blinks_for_its_run_then_stops_asking_for_repaints`); snapshots `gallery_dark` / `gallery_light`.
  - Source: Scopewright `crates/ui/sw_actors_ui/src/lib.rs` (`blink`) and `waiting.rs` (`Waiting::tab_badge`).

- ✅ **THM-51 confirm-button**: `ConfirmButton`: the helper for the ux-guide rule "a tap that throws work away
  asks first". A click arms it in place, no popup: the question in plain words, a plain Cancel and the confirm in
  the crit tone, never filled or prominent. Cancel or Escape disarms it; `show` returns whether the confirm was
  clicked this frame. The armed state is transient, in egui memory under its id. Armed from the keyboard, the
  focus moves to Cancel. `disabled_because` turns it off with the reason (THM-49); going off disarms it.
  - `ActionButton::tone` gives a plain button a tone's ink; the confirm uses `Tone::Crit`.
  - Code: `ve_theme/src/confirm_button.rs`, `action_button.rs` (`tone`). Gallery: the Buttons section.
  - Tests: `ve_theme/tests/ui/confirm_button.rs` (arms in place, Cancel, Escape, confirm once, keyboard focus on
    Cancel, off says why, crit and never filled in both themes); snapshots `confirm_button_armed_{dark,light}`.
  - Source: Scopewright `sw_devices_ui/src/roles.rs` ("Remove…", then "Cancel" and "Confirm remove").

- ✅ **THM-52 group-as-card**: a `props::Group` may stand as a card. `Group::raised` fills it with
  `surface_raised` instead of `surface`. `Group::edge(Option<Tone>)` draws its edge thick, in the tone's colour
  while one is set and in the line colour while `None`, so an edge that comes and goes moves nothing.
  - Code: `ve_theme/src/props.rs` (`Group`); gallery `ve_theme/src/gallery.rs` (`cards_ui`, "Card groups").
  - Tests: `ve_theme/tests/props/group.rs`, snapshots `props_dark` / `props_light`.
  - Source: Scopewright `crates/ui/sw_devices_ui/src/list.rs` (the device card) and
    `crates/ui/sw_actors_ui/src/approvals.rs` (`card`: a waiting call's edge lit in the warn colour).

- ✅ **THM-53 modal-dialog**: `Dialog`: the ux-guide's one modal layer. A title, the caller's body and a row of
  `ActionButton`s over a scrim, through egui's modal layer. Each button gives a typed answer; `show` returns
  `DialogOutcome::Answer(A)`, `DialogOutcome::Dismissed` on Escape or a click outside, or `None` while it stays
  open. Enter answers with the first primary button that is on, unless a field holds the keyboard.
  - Code: `ve_theme/src/dialog.rs`, `action_button.rs` (`answers_enter`).
  - Tests: `ve_theme/tests/ui/dialog.rs` (a button answers, an off one says why, Enter only while the primary is
    on, Escape and a click outside dismiss); snapshots `dialog_{dark,light}`.
  - Source: Scopewright's import question (FILE-5), which asks where a picked file goes.
- 📋 **THM-54 dialog-ports**: the modals built by hand move onto `Dialog` (THM-53), so every one closes alike.
  - `ve_shell/src/close_dialog.rs` (quit while busy), `ve_basics/src/app_menu.rs` (the reset confirm),
    `ve_spacemouse/src/panel.rs` (leave the calibration), Scopewright's close ask
    (`sw_session_ui/src/keep/ask.rs`, which keeps the ask open while its Save runs).
- ✅ **THM-55 menu-blocks**: `ve_theme::menu`, the parts a settings menu is built from.
  - `menu_panel` is the frame. `Header` carries a name, a picture, a `StateMark` and `IconButton`s. `Group` has a
    title, a note and an optional fold. `Row` puts a label beside its control. `footer` has a left and a right side.
  - Inputs: `Tiles`, `StopSlider`, `SplitBar`, `CountField`, `DigitsPicker`, `ColorRow` (with a colour of its own),
    `ColorMapRow`, `LevelBar`.
  - `NotFor` names what does not apply in one greyed line, each name with its reason on hover.
  - Every part takes a tooltip and a `disabled_because` reason, and works from the keyboard. An off part is dimmed.
  - `Segmented` (THM-17) takes pictures; `in_menu` gives it a row's height and width.
  - Code: `ve_theme/src/menu/`, `ve_theme/src/props/segmented.rs`; demo `ve_demo/src/pages/menus/`.
  - Tests: `ve_demo/tests/it/menus.rs`, snapshots `menus_*`; unit tests in `ve_theme/src/menu/digits.rs`.
  - Refs: P2605#22dec-1009. `StateMark` comes from eventfull's `widget/status.rs`.
- ✅ **THM-56 flyout-menu**: `menu::FlyoutMenu`: short rows, each a picture, a name and the current value. A row
  opens its controls beside it, by a resting pointer, a click, Right or Enter; Escape closes them first.
  - An off row keeps its place and says why. The flyout turns to the other side at the window's edge.
  - Code: `ve_theme/src/menu/flyout.rs`. Tests: `ve_demo/tests/it/menus.rs`. Refs: P2605#22dec-1009b.
- ✅ **THM-57 side-tabs**: `menu::SideTabs`: tabs down the side of a panel that keeps one size for every content; a
  longer one scrolls. An off tab says why.
  - Code: `ve_theme/src/menu/side_tabs.rs`. Tests: `ve_demo/tests/it/menus.rs`. Refs: P2605#22dec-1009b.
- ✅ **THM-58 segmented-control**: `ve_theme::segments::Segments`, the one control for a group of buttons: one
  piece per subject, a full-height line between sections that do different things.
  - Sections: a choice (one of), toggles, actions, menus, a value to drag or type, a label. A pick or an on toggle
    is turned round: a light ground with dark content, the other way in the light theme. Each kind has its own role.
  - The same mark (`Tokens::turned`) is on every button that is on: the bottom bar's toggles, `ve_device`'s `Choice` and
    `Tile`, `ToggleChip`, `ActionChip`, the transport's loop key. Tabs, picked rows and cards keep their red mark.
  - Segments hold text, a picture or both. An off one is hatched, keeps its place and says why.
  - `in_bar` and `strip` draw it as a piece of a bar, without an outer edge. Three sizes; `height` for others.
  - In little `room` segments stand closer, then texts give way to pictures, then a choice becomes a menu.
  - On it: `Segmented` (THM-17), the top bar's controls, tab strips, the frame's switches, the panels' tools, the
    settings of the backdrop and the 3D mouse.
  - Code: `ve_theme/src/segments/`; demo page *Segmented control*. Tests: `ve_theme/tests/ui/segments.rs`,
    snapshots `segments_page_*`. Refs: P2605#22dec-1056.
- ✅ **THM-59 transport**: `ve_theme::transport::Transport`: record, play, stop, jumps, loop, speed and a playhead
  display, one piece of a bar.
  - The host gives a `TransportState` and gets a `TransportAsk`; the widget keeps only its motion.
  - The record light is grey, breathes red while recording, and is a hollow ring while another place records.
  - Play turns into pause; playback is green. Under the display runs the playhead's place and the looped range.
  - With little `room` the display gives way, never a key; tooltips keep what it said. Names come from
    `TransportWords`.
  - Code: `ve_theme/src/transport/`; demo page *Transport*. Tests: `ve_theme/tests/ui/transport.rs`, snapshots
    `transport_page_*`. Refs: P2605#22dec-1056b.
- ✅ **THM-60 kind-colours**: `Palette::kinds` (`Kinds`): one colour per kind of measured value (voltage, current,
  power, data, side band, contract, header, level), in dark and light; `Palette::wash`: the neutral ground of a pick.
  - `ve_device::Kind` paints with them: `color` for a mark (3:1 on a panel), `ink` for a word (4.5:1).
    The token gives way toward the text only where it falls short (light: current and data).
  - Code: `ve_theme/src/tokens.rs`, `ve_device/src/kind.rs` (test `every_kind_stands_off_the_panel`).
- ✅ **THM-61 brand-red-marks**: brand red is a thin mark of what is picked and where the person is, never the fill of a
  state; the one main action keeps its red fill. The rule: docs/ux-guide.md.
  - Green (`good`): a `Switch` and a check box that are on, `StateMark::Live`, the recording light of the bottom bar.
  - Blue (`status.info`): `Spinner`, `TypingDots`, `RunningBar`, `ProgressRing`, `StateMark::Computing`, the progress of
    the bottom bar.
  - Neutral (`wash`, `selection`): the picked tab, card and row, a count pill.
  - Code: `ve_theme/src/tokens.rs` and the widgets; the snapshots of both themes show it.
- ✅ **THM-62 neutral-picks-and-save**: red is left to the main button, Record, links, the wordmark and the thin mark.
  - Picked text and icons take the text colour: `visuals.selection.stroke`, the menus' tool buttons, a picked panel row.
  - A list's scroll bar is grey, 3:1 on the list. A desktop accent no longer tints `selection`.
  - A Save is a plain button. `ActionButton::takes_enter` makes it the answer of Enter in a `Dialog`.
  - `props::focus_edge` and `TextField::focus_edge` keep the thin edge of the field that has the keyboard, neutral since THM-65.
  - Not red any more: a changed setting's bar and word, a tag without a category, the palette's matched letters
    (`accent`), what `Segment::held_back` shows.
  - Tests: `ve_theme/tests/ui/red_marks.rs`, `enter_takes_a_plain_save_that_is_not_red`.
- ✅ **THM-64 button-card**: `Tip`: the one card a button shows on hover: its name in the menu's words, its key, and
  what a click does now. While the button is off the reason takes the text's place, after "Off:".
  - Opens after half a second of rest; on a control that is off also with the keyboard on it. A text that only repeats
    the name is left out; lines wrap at 302 points.
  - Used by `ActionButton`, `GradientButton`, `Segments`, `Transport`, the menu parts, the panels and their rail, the top
    bar and `EmptyState`; by `ve_device`'s parts, with the value in the key's place, and `ve_dash`'s `ActionChip`.
  - `ActionButton::key`, `Segment::key` and `KeyText::key` give the key; the top bar and the panels take it from their
    actions and bindings.
  - Still with egui's plain tooltip: property rows, toggle chips, list rows, document tabs, plain labels, and the
    buttons of ve_frame, ve_app, ve_update and ve_spacemouse that are egui's own.
  - Code: `ve_theme/src/tip.rs`, its word in `ve_theme/locales/`. Tests: `ve_theme/tests/ui/tip.rs`. Design: eventfull
    `docs/design/mockups/tooltips/`. Refs: P2605#22dec-1829.
- ✅ **THM-65 keyboard-ring**: the ring of the keyboard focus is thin and neutral (`Palette::focus`), in every widget.
  - `shows_focus` says when to draw it: a key that moves the focus or a value was the last thing used, not a press of the
    pointer. A field being typed in keeps its edge either way.
  - Marks of a pick, links and the text cursor take `primary`. A desktop accent leaves the ring neutral, 3:1 on every
    ground.
  - Code: `ve_theme/src/focus.rs`. Tests: `ve_theme/tests/ui/focus.rs`, `a_field_with_the_keyboard_has_a_neutral_edge`.
- ✅ **THM-66 slider-by-its-handle**: a control of fixed steps moves only when its handle is dragged, or by the keys.
  - `StopSlider`: a press on the rail does nothing. The value beside it opens the list of its stops, one click for any.
    `stops_off` turns single stops off in that list, each with its reason.
  - `LevelBar`: the names under the scale are what a click picks; the scale itself takes no press.
  - Code: `ve_theme/src/menu/stop_slider.rs`, `drop_down.rs`, `color_map.rs`. Tests: `ve_demo/tests/it/menus.rs`.
- ✅ **THM-67 even-colour-row**: dots, dividing lines and the wheel of a `ColorRow` stand on whole pixels with one gap.
  - The picked colour, there and in a `ColorMapRow`, has a neutral outline with room to its colour, off its neighbours.
  - Code: `ve_theme/src/menu/color_row.rs`, `Look::swatch`. Tests: `ve_theme/tests/ui/color_row.rs`.
- ✅ **THM-68 equal-segments**: `Segments::fill_width` gives every segment one width, so two controls under each other
  line up. A segment whose words need more keeps them whole, and the others share the rest.
  - Code: `ve_theme/src/segments/layout.rs`. Tests: `ve_theme/tests/ui/segments.rs`.
- ✅ **THM-69 transport-by-recordings**: one key plays to the end of a recording, one all the way, two jump between starts
  and ends.
  - The plain triangle asks `TransportAsk::Stretch`: play to the end of a recording. While anything plays it is pause.
  - The triangle with a double tip asks `Through`: play all the way, also on from a play of the first kind. It is green
    while that runs (`TransportState::through`), and a click then asks `Pause`.
  - Two jump keys take the place of rewind: `Back` and `Next`. With Shift they ask `BackFine` and `NextFine`, the next
    start or end on any one track. `Back` clicked with Ctrl (Cmd on macOS) asks `Rewind`.
  - A `JumpKey` says each click in words, on a line that names it ("Shift+Click: "); it is off only when none of them
    goes anywhere.
  - The host decides what a recording is and when a key is off; the pictures are as large as play's.
  - With less room than it needs, the display with no run gives up its spare width before it goes.
  - Code: `ve_theme/src/transport/`. Tests: `ve_theme/tests/ui/transport.rs`, snapshots `transport_page_*`.
    Refs: P2482#23dec-1818.
## Widget frame (`FRM`)

One frame every widget sits in, crate `ve_frame`: a header, the body, an optional footer and sides, size switches
per axis, and a menu that moves the widget between the grid, an egui `Window`, another OS window and another
machine. It takes the place of `ve_dash::Panel` (DASH-17) and carries the status light (DASH-5), the `Widget`
trait's frame hooks (WID-1) and floating windows (WID-10); ve_settle (SETL-5, SETL-7) lays frames out. The frame
keeps no state of its own and moves nothing: `show` returns the menu pick, and the widget's owner (a `Dock` or the
app) carries it out. It depends on `egui`, `serde`, `ve_theme`, `ve_dash` and `ve_backdrop` (CPU side only, for
notices); `ve_widget` and `ve_settle` (feature `frame`) depend on it.

- ✅ **FRM-1 frame**: `WidgetFrame` draws the header, body and optional footer, every control with a tooltip and
  colours from the `Ui`'s theme tokens.
  - Builder: `WidgetFrame::new(title)` with `.led(status, why)`, `.about(text)` and `.info(|ui| ..)` (the ⓘ
    tooltip), `.sizes(hints)` (the size switches), `.moves(&moves)` / `.menu(|ui| ..)` (the ☰ menu),
    `.footer(|ui| ..)`; `.fill(true)` takes the room given (tiles), `.bare(true)` drops its own background,
    `.title_shown(false)` leaves the title to a tab, `.header_shown(false)` the whole header to a tab bar, which
    draws the controls with `show_controls` and the tab with `header_led`, `title_font` (WID-14).
  - `show(ui, &mut state, |ui, size| ..)` returns `FrameResponse { inner, size, height, overflow, action, response,
    body_rect, side_clicks }`; `show_area` hands the body a `BodyArea`.
  - The title is cut with an ellipsis when the frame is narrow; ⓘ, switches and ☰ have no box and light up only
    under the pointer; the ☰ looks pressed while its menu is open (`menu_open_look`, `FrameState::menu_open`).
  - The header is the strongest band (`header_fill`); sides and footer are a quiet step off the body
    (`quiet_fill`), in rectangles and hexagons.
  - A click on a size switch keeps the switch under the pointer: a floating window takes the next form's size and
    moves around the switch (staying on screen; where it cannot follow, the pointer is moved with
    `ViewportCommand::CursorPosition`, which Wayland ignores); in a grid the enclosing scroll area scrolls back.
  - Code: `ve_frame/src/frame.rs`.
  - Tests: `frame::tests::header_is_the_strongest_band`; `ve_demo/tests/it/frame.rs`
    (`info_and_led_explain_themselves`, `the_header_stands_out_from_sides_and_footer`,
    `the_menu_button_shows_that_its_menu_is_open`, `the_size_switch_stays_under_the_pointer`,
    `the_size_switch_anchor_keeps_the_window_on_screen`, `the_size_switch_stays_put_in_a_scrolled_grid`).
- ✅ **FRM-2 sizes**: the width axis: `SizeMode` auto / min / nom / wide, chosen on the switch or by the room.
  - `SizeHints { min, nom, wide }` are body sizes (`width_for`; `outer_width` for layouts); the body is told its
    `Size`. min is exactly `hints.min`, clipped; nom and wide get at least their hint; on auto the body fills the
    room given.
  - `auto_size(prev, width, hints)`: the widest that fits, a step up needing `AUTO_HYSTERESIS` (24 pt) to spare,
    so a frame on the edge does not flip.
  - For a layout that chooses sizes itself (ve_settle): `FrameState::set_auto_pick(Some(size))` overrules auto's
    choice; `body_rect()`, `drawn_rect()` and `is_hex()` say what the frame takes around a body;
    `set_layout_size(Some([w, h]))` gives a hexagon in a grid its whole size (faces at 60°, the body never under
    the smallest hint, SETL-20).
  - Code: `ve_frame/src/size.rs`, `ve_frame/src/state.rs`.
  - Tests: `size::tests`, `frame::tests` (`min_is_exact_whatever_the_room`, `nom_and_wide_get_at_least_their_hint`);
    `ve_demo/tests/it/frame.rs` (`size_switch_cycles_and_the_body_follows`, `auto_follows_the_room_without_flipping`,
    `min_body_is_exactly_the_hinted_size`, `a_layouts_pick_overrules_what_auto_would_choose`,
    `a_layout_gives_a_hexagon_in_the_grid_its_size`).
- ✅ **FRM-3 sides-and-hexagons**: side columns for rectangles; `Shape::Hex`, a flat-topped hexagon with bars or
  wings along its slanted faces.
  - `.left(|ui| ..)` / `.right(|ui| ..)`: columns beside a rectangle's body, laid out top to bottom.
  - `Shape::Hex`: faces at 60°, any width, header and footer on the flat faces, a body of exactly the hinted
    size; on auto it is chosen by its whole outline, so it never gets wider than the room.
  - Side bars: `.hex_side(HexFace, items)` draws a band along a slanted face, `.hex_bar_thickness(pt)` thick
    (`hex::BAR_THICKNESS`, 18), looking like the footer; the two bars of a side meet in a level seam at the vertex
    and the body moves in (`hex::bar`, `bar_reach`).
  - Bar items are painted turned with the face: `SideItem::text`, `led`, `meter(frac, segments)`, and the controls
    `button(text)` and `toggle(text, on)`, whose clicks come back in `FrameResponse::side_clicks` /
    `side_clicked(face, index)`; hit, hover and tooltip go through the inverse rotation. What does not fit is cut:
    a text shortened, anything else an "…" whose tooltip counts what is missing. egui cannot rotate arbitrary UI,
    hence items instead of a closure.
  - Wings: `.hex_wings(true)` (off by default) gives the body the two regions beside it; `show_area` hands over
    `BodyArea { wings }`, each `Wing` with `polygon`, `rect`, `span_at(y)`, `inscribed()` and `contains(p)`. egui
    clips to rectangles only, so the content keeps inside the outline with those helpers.
  - Code: `ve_frame/src/hex.rs`.
  - Tests: `hex::tests` (`bars_run_along_the_faces_and_meet_at_the_vertex`, `a_turned_box_is_hit_through_the_rotation`,
    `wings_narrow_to_the_vertex_and_hold_their_rectangle`); `ve_demo/tests/it/frame.rs` (`sides_work_on_both_shapes`,
    `hexagon_wings_hold_content_when_asked_for`, `a_rotated_button_in_a_side_bar_clicks_and_explains_itself`,
    `a_short_side_bar_says_what_it_left_out`), snapshots `frames_hex`, `hex_bars`, `hex_wings`.
- ✅ **FRM-4 moves**: the ☰ menu pops a widget out as a floating window, sends it to another OS window, or closes
  it; `Dock<W>` carries the move out.
  - State: `FrameState { size, height, placement, window_size, window_pos, collapsed, left_slot, grid_height,
    grid_width, .. }` (serde) with `Placement { viewport: ViewportSlot, floating }`. The menu reports a
    `FrameAction` (`PopOut`, `DockBack`, `SendToViewport`, `SendToMachine`, `Close`, `Tidy`).
  - `Dock<W>` owns the widgets (`Slot`) and keeps each value as it is on a move: `ids(viewport, floating)` lists a
    window's grid, `show_windows` shows the floating ones as chrome-less egui `Window`s, `show_viewports` the extra
    OS windows through `show_viewport_immediate` (embedded as windows where the backend has one viewport). An
    extra window exists while it holds a widget; closing it closes them (FRM-25).
  - A floating frame has its own size and place: popping out (`FrameState::pluck_out`) opens it on the rectangle
    it had in the grid and lifts it 10 pt for `PLUCK_SECS` (0.3 s, THM-23 easing and slow motion). A rectangle resizes by its right edge, bottom
    edge and corner, a hexagon by its right vertex, bottom face and lower right face, never below what the frame
    needs.
  - Every move makes the frame glow where it landed (`FrameState::land`, the accent, fading over `GLOW_SECS`
    0.6 s with THM-23's easing and slow motion). With `Style::animation_time` 0 (reduced motion) nothing glows, hops or animates.
  - Float look (`WidgetFrame::float_look(FloatLook { elevation, focus })`, both on by default): the raised
    surface, a `line_strong` border and `Tokens::shadow.floating`; the window on top gets an accent border
    (`FrameState::is_focused`).
  - Ghost slot: `ghost_slot(ui, title, size, shape)` draws where a floating widget came from
    (`FrameState::left_slot`, `Dock::ids_in`) as a dashed outline; a click puts it back.
  - Folding: the ▾ or a double click on the bare header folds a floating frame to its header and back
    (`FrameState::collapsed`, saved; `openness()`), over the panel time (`motion::slide`), clipped, never rescaled.
    `WidgetFrame::fold_in_grid(true)` folds in a grid too, unfolding to `FrameState::open_size()`.
  - Landing out of view (`WidgetFrame::land_mode(LandMode)`): `Stay` (default) puts a marker with the title on
    the edge of the view toward it, a click scrolls there, and the glow waits until it is seen (`AWAY_SECS` 60 s
    at most); `Follow` scrolls there. With nested scroll areas the host calls `forward_scroll(ui)` in the outer
    one.
  - Code: `ve_frame/src/dock.rs`, `state.rs`, `menu.rs`, `ghost.rs`.
  - Tests: `dock::tests`; `ve_demo/tests/it/frame.rs` (`pops_out_as_a_window_and_back`,
    `goes_to_another_os_window_and_back`, `a_floating_window_resizes_within_its_minimum`,
    `a_floating_window_does_not_grow_by_itself`, `a_popped_out_widget_opens_where_it_sat`,
    `a_floating_hexagon_resizes`, `a_moved_widget_glows_where_it_landed_then_stops`,
    `a_floating_window_stands_out_and_the_one_on_top_is_marked`, `a_ghost_keeps_the_slot_and_puts_the_widget_back`,
    `a_floating_window_folds_down_to_its_header`, `a_double_click_on_the_header_folds`,
    `folding_cuts_the_frame_off_without_rescaling_it`, `a_frame_folds_in_a_grid_when_the_layout_asks_for_it`,
    `a_widget_landing_out_of_view_is_pointed_at_from_the_edge`, `the_view_follows_a_widget_that_lands_out_of_view`,
    `a_widget_out_of_view_is_pointed_at_for_a_minute_at_most`, `a_widget_landing_in_view_just_glows`), snapshot
    `moved`.
- ✅ **FRM-5 send-to-machine**: the ☰ menu sends a widget to another machine through a `Remote` the app
  implements.
  - Trait `Remote { machines(), send(machine, Parcel) }`, offered through `Moves::remote` /
    `Dock::moves(Some(&remote))`.
  - `Dock::send` packs the widget into a `Parcel` (title, serialized widget, width and height modes;
    `Parcel::frame_state()`) and removes it only when the send worked.
  - Without a `Remote` the entry is disabled with `NO_REMOTE` as its tooltip; an unreachable `Machine` is a
    disabled entry with its own reason.
  - No transport ships with it: that is the app's.
  - Code: `ve_frame/src/remote.rs`, `ve_frame/src/menu.rs`.
  - Tests: `dock::tests` (`a_sent_widget_leaves_only_when_the_send_worked`,
    `menus_offer_the_remote_only_when_there_is_one`); `ve_demo/tests/it/frame.rs`
    (`goes_to_another_machine_and_arrives_with_its_state`, `no_transport_keeps_the_entry_disabled_with_the_reason`).
- ✅ **FRM-6 playground**: `cargo run -p ve_demo -- --page frames` shows every option of the frame, and the
  kittests drive it headless.
  - Two tabs: *Rectangles* (2⁶ options: LED, ⓘ, size switch, menu, footer, sides, × tiny / medium / big = 192)
    and *Hexagons* (288: the options with no sides, side bars or wings; everything-on first), titled by their
    options (`tiny LISMFX`).
  - The ⓘ of every example says what it is, which parts are on and what to try.
  - Controls: an *Auto room* slider, scale filters, *elevation*, *focus border*, *ghost slots*, *follow*,
    *tall forms*, *body scroll*, *backdrop*, *glass*, *backdrop settings*, and *transport* (a loopback machine
    with *Receive*; off shows the disabled entry). A cell is never wider than its row.
  - Backdrop: a `ve_backdrop::Backdrop` behind everything (the wgpu shader with a render state, else the CPU
    painter), lit by every frame in view as a `Lit` (drawn rectangle, floating, focused; at most `MAX_LIT`); a
    hexagon goes by its bounding rectangle. The shader comes in as a dev-dependency only.
  - `draw_hosted` / `Host` let a hosting app (the ve_settle sandbox) draw the playground's frames.
  - Tests: `ve_demo/tests/it/frame.rs` (`the_matrix_has_every_combination`, `nothing_goes_past_the_right_edge`,
    `the_playground_has_a_tab_per_shape`, `an_example_explains_itself`, `the_backdrop_is_drawn_and_lit_by_the_frames`),
    snapshots `frames_rect`, `frames_hex`, `matrix`, `tab_hexagons`, `backdrop`, `playground_pair_dark` / `_light`,
    within 40 failing pixels (`tolerant()`).
- ✅ **FRM-7 shell-on-frame**: `ve_app::Shell` draws each widget in a `WidgetFrame` and moves it with a `Dock`.
  - `Widget` has `frame_spec() -> FrameSpec { led, about, stats, sizes, scroll }` and
    `ui_sized(ui, cx, id, size, height)`, both with defaults.
  - `Shell` keeps its widgets in a `Dock<Box<dyn Widget>>`; in a tile the frame fills the pane without a border
    or header, which the tab bar shows (WID-14).
  - The ☰ pops a widget out and back, sends it to another OS window (tiles of its own, `Desk::extra`), closes it
    (disabled with the reason while busy) or sends it to another machine through `ShellOptions::remote`
    (`Shell::receive(parcel)` on the other side; the bottom bar says how the send went).
  - Placements, size switches and the extra windows' tiles are saved (`SHELL_VERSION` 2: older layouts are
    dropped); `Shell::frames()` lists the frame states.
  - Code: `ve_widget/src/lib.rs`, `ve_app/src/tiles.rs` (`Pass`, `framed`, `sync`), `ve_app/src/state.rs`,
    `ve_app/src/lib.rs`.
  - Tests: `ve_app/tests/ui.rs` (`widget_pops_out_of_the_tiles_and_back`,
    `widget_goes_to_another_os_window_and_is_restored_there`, `widget_goes_to_another_machine_and_is_received`,
    `unavailable_menu_entries_stay_visible_and_disabled`). Not checked on a real second monitor: the tests run with
    egui's embedded viewports.
- ✅ **FRM-8 drop-panel**: the mesh dashboard app's panels are `WidgetFrame`s, and `ve_dash::Panel` is gone.
  - `ve_dash::Panel`, `PanelSize`, `panel()` and `SizeMode: From<PanelSize>` were dropped (DASH-7, DASH-17).
  - ve_dash's `dash_panel` snapshot uses `WidgetFrame`, so ve_dash dev-depends on ve_frame; so does ve_demo's
    Dashboard page.
  - Refs: the mesh dashboard app APP-108.
- 💡 **FRM-9 open-ends**: known gaps of the frame, each small.
  - A hexagon cannot `fill` a tile; it keeps its own size.
  - egui 0.38 has no reduced-motion flag of its own: glow, hop and folding follow `Style::animation_time`.
  - In a wrapping grid the size switch can still move sideways when its cell changes row.
  - The pointer fallback at a screen edge is untried on X11 and Windows and does nothing on Wayland.
  - A folded window has no shadow under its cut edge; a third click soon after two is a triple click in egui and
    does not fold; several out-of-view markers can overlap; side bar controls have square corners.
  - `ve_app` does not offer ghost slots, the land mode or the float look as settings. ve_settle does not use
    `set_auto_pick_height`, so a frame on auto height there chooses by its body's room.
  - Adding a control to the playground's control row once broke 20 kittests (clicks no longer arrived): the tests
    depend on that row's layout.
  - Idea: a second chrome with the title on the border line, if the dash wants that look.
  - Refs: SETL-18.
- ✅ **FRM-10 app-ui-hooks**: generic hooks put an app's own UI in the header and the menu; the frame knows nothing
  of what they are.
  - `WidgetFrame::header_item(width, ui)` puts the app's item right of the title, its room counted in the header's
    least width; called again, it adds more, left to right.
  - `WidgetFrame::menu` adds a group each time it is called, so a widget's entries and the host's share the ☰
    menu; `layout_menu` adds the layout's entries.
  - The layout hooks (`set_auto_pick`, `body_rect`, `open_size`, `is_hex`, `set_layout_size`, `fold_in_grid`) are
    about laying frames out, not about one layout.
  - `ve_frame/README.md` documents the hooks; the playground's ☆ (on in the app, off in the tests) is one.
  - Tests: `ve_demo/tests/it/frame.rs` (`an_apps_header_item_works`, `own_menu_entry_reaches_the_widget`).
- ✅ **FRM-11 height-switch**: a height axis beside the width, with its own switch, and both switches painted as
  glyphs.
  - `HeightMode` (auto / min / nom / tall) in `FrameState::height` (saved; travels in a `Parcel`); the body is told
    `Height` (`BodyArea::height`, `FrameResponse::height`, `FrameState::shown_height`).
  - Hints per axis: widths `min.x`, `nom.x`, `wide.x`; heights `min.y`, the width form's own `y`, and
    `SizeHints::tall(h)`, which turns the height switch on. Without it the height switch is faint and disabled,
    its tooltip says why, and the height follows the width (`SizeHints::follow`).
  - `auto_height(prev, room, size, hints)` picks the tallest that fits, with the same `AUTO_HYSTERESIS`; min
    height is exact, nom and tall at least their hint; a pinned tall takes the column when that is more.
    `set_auto_pick_height` and `set_layout_height` are the layout's per-axis hooks.
  - The switches (`ve_frame/src/switch.rs`) sit side by side, width then height: a painted body whose length
    shows the step, a tick per step (the shown one solid), grey at rest (`icon_ink`), the accent under the
    pointer; auto is dashed with a double arrow. The height glyph is the width one turned onto y.
  - Tooltips say what the switch does, what auto shows now and what the next click gives; each switch stays under
    the pointer when clicked (`FrameState::height_switch_pos`).
  - ve_widget's `ui_sized` gets the height; `shell_demo`'s level widget has a tall form.
  - Tests: `switch::tests` (`height_glyph_mirrors_the_width_glyph`, `the_body_shows_the_step`); `ve_frame/tests/axes.rs`
    (`vertical_auto_follows_the_room_height_without_flipping`, `a_hexagon_picks_its_height_too`,
    `pinned_tall_and_min_heights_hold`, `the_pair_of_switches_cycles_independently`,
    `without_heights_the_height_switch_is_disabled_and_says_why`), snapshots `switch_pair_dark` / `_light`.
- ✅ **FRM-12 body-scroll**: a body bigger than its place scrolls, on request or as a fallback that warns in the
  header.
  - `WidgetFrame::scroll(Vec2b)` (off by default) puts the body in an `egui::ScrollArea` on those axes, held to
    what the frame gives (a tile, a sized window, the size step, a min form, a hexagon's body).
  - With scroll off, an axis that overflows scrolls anyway (`scroll_fallback(true)`, the default): from
    `OVERFLOW_ON` (1 pt) too big until the content fits. A ⚠ in the warning colour sits left of the switches, its
    tooltip giving the overflow per axis and what fixes it; it takes its room from the title, never from the
    frame's size.
  - The ids in the body are the same with and without the scroll (`unscrolled` in `frame.rs`), so folds, scroll places
    and focus in it stay as the fallback turns on or off.
  - An axis where the frame grows with its content (a grid frame's height) never overflows.
  - `FrameResponse::overflow`, `FrameState::overflow()` / `overflow_scroll()`; `ve_widget::FrameSpec::scroll` for
    shell widgets.
  - Tests: `ve_frame/tests/axes.rs` (`a_scrolled_body_reaches_content_past_the_edge`,
    `overflow_without_scroll_falls_back_to_scrolling_and_warns`, `content_that_fits_shows_nothing`,
    `without_the_fallback_the_content_pushes_the_frame_out`, `scroll_on_one_axis_leaves_the_other_alone`,
    `a_body_keeps_its_state_as_the_scroll_turns_on_and_off`).
- ✅ **FRM-14 one-row-header-icons**: the header's icons are one family on one line, the title text's optical
  centre.
  - The family: `ve_dash::ICON` (13 pt box), `ICON_STROKE` (1.2 pt), `icon_ink` (muted / lit), `icon_center`
    (pixel-snapped). The ⓘ (`paint_info`, through `info_icon`, label "info") and the ☰ (`paint_menu`, label "☰")
    are painted geometry; the switches, the ⚠ and the fold ▾ are centred in their box.
  - The line is halfway between the middles of a capital and a lower-case letter, measured from the glyphs; the
    title moves onto it. `FrameState::header_line()` gives it to an app's header item.
  - The ⓘ tooltip: the title in the theme's title step, the about text muted, the stats under a rule, theme
    spacing, at most 320 pt wide.
  - Tests: `switch::tests::the_glyph_is_centred_in_its_box`; `ve_frame/tests/axes.rs`
    (`header_icons_line_up_with_the_title_text`: every icon's centre within 0.5 pt of the title's at 1× and
    1.5×), snapshots `switch_pair_*`, `info_tip_dark` / `_light`, `playground_pair_*`.
- ✅ **FRM-15 grid-width**: a rectangle in a grid keeps a width the user gave it, whatever its layout's room.
  - `FrameState::grid_width` (saved; `None` when not set) beside `grid_height`; with a held size the frame fills
    it, the body scrolls where its content wants more, and switches on auto pick by that room.
  - Refs: with ve_settle SETL-42.
- ✅ **FRM-16 out-of-view-notice**: a frame in a grid that turns red while out of view raises a backdrop notice
  until it is seen.
  - A frame whose LED is `Status::Crit` (or `Warn`, with the backdrop's `notify_warn` on) while out of view (its
    middle or half of it outside the `Ui`'s clip) raises a `ve_backdrop::Notice` each frame until seen: scrolled
    into view, or its ring or arrow clicked, which scrolls there (through outer scroll areas too,
    `forward_scroll`).
  - Seen once, it stays quiet until it turns good and red again, or a seen warning turns red.
  - Frames in view when they turn red, floating frames and a layout's measuring passes raise nothing.
  - Code: `ve_frame/src/notice.rs`, one call in `show_area`.
  - Tests: `notice::tests`; `ve_frame/tests/notice.rs` (`a_red_frame_out_of_view_is_noticed_one_in_view_is_not`,
    `the_arrow_scrolls_to_the_frame_and_it_is_quiet_after`,
    `scrolled_into_view_it_is_seen_and_stays_quiet_when_scrolled_away`).
- ✅ **FRM-17 switch-pick-list**: a right click on a size switch opens its four modes, and a pick jumps straight
  there.
  - Width: auto, min, nom, wide; height: auto, min, nom, tall. The one set is marked, each has a tooltip
    (`pick_list` in `ve_frame/src/switch.rs`, egui's context menu).
  - A left click still steps to the next mode; the tooltip's first line says both (`width: nom, click for wide,
    right-click to pick one`). A disabled height switch opens no list.
  - Tests: `ve_frame/tests/axes.rs` (`a_right_click_on_a_switch_picks_a_mode_straight`), snapshot
    `switch_pair_hovered`.
- ✅ **FRM-18 tidy-direction**: "Tidy up" in the ☰ menu offers four directions for a physics layout.
  - `Toward` (up, left, down, right; `label`, `from_label`, `arrow`, serde), `FrameAction::Tidy(Toward)` and
    `Applied::Tidy(Toward)`.
  - `WidgetFrame::layout_menu`'s "Tidy up" is a submenu of the four ways; `tidy_ui` draws the same entries for a
    host's own menus (a chip, a page's background).
  - Refs: with ve_settle SETL-43.
- ✅ **FRM-19 cpu-snapshots**: snapshot tests draw the same picture on every PC, on a CPU rasteriser.
  - egui_kittest takes a CPU rasteriser where wgpu offers one (lavapipe); `.cargo/config.toml` sets
    `LIBGL_ALWAYS_SOFTWARE=1`, so Mesa offers llvmpipe on a PC without lavapipe. A GPU antialiases edges a level
    or two differently, past the threshold on a few hundred pixels.
  - Only software GL is switched: the example windows paint through wgpu on Vulkan.
  - The pixel budgets of ve_dash's `tolerant()` (DASH-21) and ve_frame's `tolerant()` answer the same cause.
  - Refs: as the mesh dashboard app APP-105.
- ✅ **FRM-20 glow-edge**: `WidgetFrame::edge(Edge::Glow(..))`: a 1.5 pt edge along the frame's outline (rectangle
  and hexagon) lit by a gradient whose centre follows the pointer (`Follow`), turns (`Spin`) or stays (`Still`);
  a faint inner wash; the body keeps its size. UI playground block 14.
  - `Edge` (`Plain`, the default, or `Glow(GlowMode)`; `ALL`, `label`, `about`, serde). The band lies just inside
    the outline (inner corner radius 6 − 1.5 pt, hexagon faces moved in parallel); the wash fills the rest of the
    8 pt pad and fades toward the body. Both are `ve_theme::paint` rings, `primary` at the light's centre turning
    `primary_2` as it falls off, as the playground's edge.
  - `Follow` and `Still`: a radial falloff over 0.6 of the frame's longer side (0.65 with the pointer on it); the
    wash at 6 % (10 %). `Follow` glides to the pointer with `motion::Glide` and back to the top left corner when
    it leaves. `Spin`: a conic lobe turning once in four loop times; under reduced motion it stands at the top left.
    Repaints only while the light moves; a bare frame has no glow.
  - Shown on the frames page (*edge* picker, `ve_demo/src/pages/frame.rs`).
  - Code: `ve_frame/src/edge.rs`; the builder and one call in `show_area` (`ve_frame/src/frame.rs`).
  - Tests: `edge::tests` (parallel insets, falloff, lobe, spin period); `ve_demo/tests/it/glow.rs` (glide frames,
    reduced motion, spin repaints, body size, bare frame, the page's picker and tooltips; snapshots
    `glow_{dark,light}_{1x,2x}`).
  - Design: P2605 `design/ui-sandbox-ideas.md`.

- ✅ **FRM-21 own-os-window**: a widget alone in an OS window of its own, the fourth place of a widget beside its
  grid, a floating egui window and another OS window's grid.
  - `FrameAction::OwnWindow` opens a new OS window sized to the frame drawn last; `Placement::alone` marks it.
    The window takes no other widget: `Dock::moves` leaves it out of *Send to OS window*, and a send there opens a
    new window. `Dock::alone_in(viewport)` names its widget.
  - The ☰ menu: *Own OS window* (disabled with the reason where the widget is alone already); alone, *Back into
    the main grid*, *Pop out as a window* disabled with the reason. A pop out from there floats over the main window.
  - `Dock::show_viewports` opens the window at the size and place kept in `FrameState::window_size` and
    `window_pos`, and keeps them as the platform reports them. `ve_app` draws the widget filling the window with
    its header (`Seat::Alone`).
  - `Dock::scoped(scope)`: the egui ids of a dock's floating windows and OS windows (`Dock::viewport_id`) are its
    own, for several docks in one app (a page each, WID-15). `ViewportSlot::viewport_id` gave way to it.
  - Saved with the dock; saves without `alone` or a scope load.
  - Code: `ve_frame/src/dock.rs`, `ve_frame/src/menu.rs`, `ve_frame/src/state.rs`, `ve_app/src/body.rs`.
  - Tests: `dock::tests` (`a_widget_alone_has_an_os_window_of_its_own`, `scoped_docks_have_window_ids_of_their_own`);
    `ve_app/tests/ui.rs` (`widget_takes_an_os_window_of_its_own_and_comes_back`).
- ✅ **FRM-24 flush-body**: a frame whose body meets its edges, with no padding, for a body that draws to its edges
  (a timeline, a plot, a map). `WidgetFrame::flush(true)`; a widget asks for it with `FrameSpec::flush`, which
  `ve_app` passes on. A hexagon keeps its padding.
  - Code: `ve_frame/src/frame.rs` (`body_pad`), `ve_widget/src/lib.rs`, `ve_app/src/tiles.rs`.
  - Tests: `ve_demo/tests/it/frame.rs` (`a_flush_frame_gives_its_body_the_whole_place`).
- ✅ **FRM-25 close-closes**: closing an extra OS window closes its widgets, each as from its own ☰ menu.
  - `Dock::show_viewports` returns a `FrameAction::Close` per widget of the closed window, docked and floating; the
    host applies them with its other picks, so its question or undo is the same. The window stays while one is kept.
  - `ve_app`: a busy widget (`Widget::is_closeable`) stays with its window, and a message says why.
  - Back into the grid: the ☰ menu, or `Dock::bring_back` for a host's own command. The tooltips of the ☰ entries
    say what closing does.
  - The app's quit closes nothing: the windows come back at the next start.
  - Code: `ve_frame/src/dock.rs`, `ve_frame/src/menu.rs`, `ve_app/src/body.rs`.
  - Tests: `dock::tests` (`closing_an_os_window_asks_to_close_each_of_its_widgets`,
    `a_close_counts_when_a_widget_discards_the_pass`); `ve_app/tests/ui.rs`
    (`closing_an_os_window_closes_its_widget_unless_busy`).
- ✅ **FRM-26 dock-per-window**: a `Dock` per OS window, each on a thread of its own, that pass widgets to each other.
  - `Dock::share` keeps the main window's widgets and leaves the others; `DockWindows::dock` is another window's end.
  - A move takes the widget out here and leaves it there, connections included. No window waits for another.
  - A host opens a window on `Applied::Opened`; `DockWindows::add_beside` leaves a new widget in the window of another.
  - Each window tells what it holds (`Dock::publish`): id, place, title, whether it may close.
  - `Moves::leave` turns the ways to another OS window off, with a reason.
  - Code: `ve_frame/src/wing.rs`, `ve_frame/src/dock.rs`. Tests: `wing::tests`, `dock::tests`.
- ✅ **FRM-27 place**: `FrameState::place` says where a frame is on the screen now: window, visible rectangle, layer.
  - `None` for a tab behind another one or a closed page. `ve_picture` cuts a tile's picture by it (PIC-1);
    `ve_app::Shell::frames` has every open widget's.
  - Code: `ve_frame/src/{state,frame}.rs`. Tests: `ve_app/tests/ui/pictures.rs`.
- ✅ **FRM-28 over-windows**: an app draws over the widgets of each extra OS window, as over the main one.
  - `ShellOptions::over_windows`: called last in the frame of each, in its context, for a grid and for a lone widget.
  - Code: `draw_over` in `ve_app/src/tiles.rs`. Tests: `ve_app/tests/ui.rs`.
- ✅ **FRM-29 title-icon**: an icon between the LED and the title, in a frame's header and on a tab.
  - `TitleIcon::new(side, paint)`: the app draws it into a square of at most 18 points and gets the title's colour.
    Given with `WidgetFrame::icon` or `FrameSpec::icon`.
  - In a narrow place the title is cut; the LED and the icon stay.
  - Code: `ve_frame/src/icon.rs`, `ve_app/src/tab.rs`. Tests: `ve_app/tests/ui/led.rs`, snapshots `tab_icons_*`.
- 📋 **FRM-22 drag-between-windows**: drag a tile from one OS window's grid into another's. egui_tiles drags only
  inside one `Tree`, and each OS window has a tree and a pointer of its own: the drop needs a target that the
  other viewport sees while the drag runs in the first. Today the ☰ menu moves it (FRM-7, FRM-21).

## Physics layout (`SETL`)

Dash panels laid out by a small physics simulation instead of a grid, crate `ve_settle`. The UX to match is Gridstack.js
with gravity up and Packery's "others flow around the dragged one": panels never wander and never jump. A `World` holds
by default and settles when asked (SETL-38); its core has no dependencies, and `ve_settle::frames` (feature `frame`)
puts `ve_frame` widgets on its bodies. The mesh dashboard app lays its page out with it (SETL-29).

- ✅ **SETL-1 settle-core**: a `World` of axis-aligned bodies that settle under gravity, homes, walls and contacts, in
  fixed deterministic steps.
  - Bodies: a wanted, minimum and maximum size (`BodyDesc`); the size follows the wanted one at `grow_speed`.
  - Forces while the world settles (SETL-38): gravity toward a side, a home spring per body (homes drift with
    `home_drift`), damping; walls per side (`Walls`).
  - Contacts never let two solid bodies overlap; where there is no room, bodies are squeezed (`tension` against
    `restore`).
  - Nothing jumps: a body added or dropped onto others is lifted and they part at `glide_speed`, as do bodies left
    outside walls that moved; a dragged body floats and the others flow around it.
  - Rest: a world at rest runs no steps until something changes (`World::is_at_rest`, `World::wake`).
  - Debug readouts per body (`gravity_pull`, `home_pull`, `vel`, `squeeze`, `pressure`) and the step's contacts
    (`World::contacts`).
  - Code: `ve_settle/src/` (`world.rs`, `params.rs`, `geom.rs`). Tests: `ve_settle/tests/core.rs`; doc examples in
    `lib.rs`.
- ✅ **SETL-2 settle-sandbox**: a ve_demo page with real `ve_frame` widgets on a world, a slider on every parameter
  and a debug overlay.
  - Run: `cargo run -p ve_demo -- --page settle`; the *Hexagons* tab is the second scene.
  - Scenes: the tabs *Rectangles* (the default) and *Hexagons* above the arena (`Scene`), the frame playground's demo
    widgets on the `ve_backdrop` grid (SETL-7). Each fills 1.8 windows, so the arena runs past the bottom and scrolls;
    it is seeded once the arena has a real size and topped up below the lowest widget when the window grows.
  - Controls: Pause / Resume and Step, Add widget (or a double click on empty arena), Remove selected, Homes here, Clear
    scene (keeps the parameters), Reset, Default parameters (the scene's own), Drop sets home.
  - Overlay layers, off at the start: bodies, forces, tension, home spots, corner snaps, collision shapes, grid pitch,
    vertex pulls.
  - A hovered slider shows what it does in the world (`Effect`: gravity field, home springs, speeds, gap, pressure, snap
    and attraction ranges, friction, nest range, grid, the last step's contacts, rest); "Keep the hovered parameter
    shown" pins it.
  - Speed: frames per second, a chart of the frame times of the last 10 s with min / p50 / max / p95 / p99, and the
    solver's time per frame (`Perf`, `percentile`).
  - "Grow to the right" turns the scene a quarter: gravity left, the right side open, scrolling sideways.
  - Code: `ve_demo/src/pages/settle.rs`. The first plain-box scenes live on as headless worlds in
    `ve_settle/tests/scenes.rs`.
- ✅ **SETL-3 sandbox-ui-tests**: egui_kittest drives the sandbox like a person and checks the layout's promises on every
  frame.
  - Every frame: no two rectangles overlap, nothing moves more than 32 points (a hexagon 40), a hexagon is at most 16
    points deep in a neighbour; at rest nothing overlaps.
  - Rest within 960 frames (16 s) of the last change.
  - The sandbox's own: it starts with rectangles and fills the window as it grows, the wheel scrolls and moves nothing,
    Add widget, a double click, Remove selected, Clear scene and Reset, pause and step, window resize, the overlay
    switches.
  - Tests: `ve_demo/tests/it/settle.rs` (`the_sandbox_starts_with_rectangles_and_fills_the_window_as_it_grows`,
    `scrolling_shows_the_bottom_and_moves_nothing`, `adding_and_removing_widgets`,
    `pause_stops_the_world_and_step_runs_one_step`, `resizing_the_window_keeps_everything_between_the_walls`,
    `the_overlay_layers_switch`); the frames kittests are SETL-7's.
- ✅ **SETL-4 convex-polygon-bodies**: a body can have a convex outline of up to 12 vertices instead of its rectangle, so
  hexagons nest and triangles fill notches.
  - Outline: in unit coordinates of the body's rectangle (`Body::outline`, `BodyDesc::outline`, `World::set_outline`),
    so size, minimum, squeeze and walls work on the rectangle and the outline is resized with it.
  - Shapes: `Poly::unit_rect`, `unit_hexagon`, `unit_half_hexagon(flat)` (closes a honeycomb against a side),
    `unit_triangle(tip)`.
  - Contacts: `sat` on the two shapes (`outline_hit` in `world.rs`); two shapes apart are kept the gap apart by their
    true distance (`apart` in `geom.rs`). Along a slanted edge a body slides at most half a glide per step, and nested
    neighbours together move an outline no more than a glide per step.
  - Outlines do not bulge, never yield and do not corner-snap (SETL-8); `World::max_overlap` measures them by their
    outline. The solver never moves a vertex: vertex attraction resizes the body as a whole (SETL-12).
  - Editing: `World::insert_vertex(id, at)` (a plain rectangle gets its four corners first), `move_vertex(id, index,
    to)` (as near as it can go with the outline convex and inside its rectangle, never under 2 % of the area:
    `Poly::clamp_convex`), `remove_vertex` (a triangle keeps three).
  - Tests: `ve_settle/tests/polygon.rs` (shapes, a dragged vertex, insert and drag, nesting, the notch, a mixed pile,
    `hexagons_tip_to_tip_part_by_their_true_distance`).
  - Limits: convex only; walls and rectangle neighbours see the rectangle, also of an outline whose vertex was dragged
    off a side; outline vertices line up only face to face (SETL-20).
- 🚧 **SETL-5 layout-picks-sizes**: for `ve_frame` widgets on auto the layout picks min, nom or wide from the room in
  their row, instead of only squeezing.
  - `Frames::pick_pass` in `ve_settle/src/frames.rs`, outside the solver: the pick (`Frames::pick`) goes to the frame
    through `FrameState::set_auto_pick`, starting at nom.
  - Four times a second (`PICK_EVERY`) one frame may change, the top left one first. It steps up where its row stands
    still and has the room for the next size with `AUTO_HYSTERESIS` (24) to spare (`frames::row_room`: the width between
    the walls less every body that shares some of its height).
  - It steps down when pressed along its row (`Body::load`) for two looks in a row, without waiting for the row to stand
    still. One that stepped down stays there until something changes: a widget added or gone, a size switch, a drop, new
    bounds.
  - Off by default: `Frames::auto_pick` is false; the sandbox's "Layout picks sizes" turns it on. A frame with a size of
    its own shows the forms that fit that size instead (SETL-42).
  - Tests: kittest `the_layout_picks_the_size_of_a_frame_on_auto_from_the_room_in_its_row` (`ve_demo/tests/it/settle.rs`).
  - Missing: the pick inside the solver (a row is judged by rectangles, also for hexagons that nest); heights; weighing
    which frame of a row gets the room; a frame that went wide gives the room back only when pressed, not when a new
    neighbour would fit beside it at nom.
- ✅ **SETL-6 pile-sticks-out**: rigid bodies piled on one spot spill sideways and stay inside the walls, instead of
  parting into a column past them.
  - The jammed bodies bulge and spill sideways through the pillow (SETL-9).
  - Tests: `a_rigid_pile_spills_sideways_and_stays_inside_the_walls` (`tests/pillow.rs`).
- ✅ **SETL-7 frames-on-bodies**: `ve_settle::frames` draws `ve_frame` widgets on the bodies of a world and tells the
  world what each frame needs.
  - Feature `frame` (pulls in egui and `ve_frame`, not `ve_backdrop`); the core stays without dependencies.
  - `Frames<W>` owns the widgets (a `ve_frame::Dock`) and keeps one body per widget in the layout; the `World` stays the
    host's (bounds, steps, other bodies). `Frames::show(ui, &mut world, View { offset, clip, scrolls }, draw)` draws
    each `WidgetFrame` on its body (`draw` as for `Dock::show_windows`) and returns `Shown`; what it learns from the
    drawing reaches the world a frame late.
  - Outline: a rectangle is a plain body; a hexagon gets the frame's outline (`frames::hex_outline`: flat top and
    bottom, faces at 60° whatever its width), so hexagons nest; while its body grows, the outline is that of the body as
    it is now. Sides, side bars and wings lie inside the frame's shape.
  - Sizes: a rectangle on wide or auto with size hints wants `hints.of(size).x` plus what the frame takes around its
    body, never less than its header needs, and on auto can be squeezed to its smallest form's width. Any other frame
    (min, nom, a hexagon, no hints) is rigid at the size it draws. Heights are what the frame drew.
  - Opening at its sizes: `Frames::measure` draws each frame out of sight in its three sizes, `Frames::outer` knows
    them, `Frames::set_pick` / `place` (and `World::put`) seat a body at its size at once, and `Frames::hold_picks`
    keeps the layout from widening anything until something changes; `Frames::lay_out` lays a scene out (SETL-29).
    `Frames::clear` empties a scene and keeps the ids going, so a new widget never takes an old one's learned sizes.
  - Moves: `Frames::apply(id, action)` carries a menu pick out through the dock. A widget that floats or goes to another
    OS window loses its body and the others close up; put back, it lands where it sat or where its window was
    (`Frames::land_at`: `LandAt::Home` / `Window`) and glows; out of view, its `ve_frame::LandMode` points at it or
    scrolls there. With `Frames::ghosts` a floating widget keeps its body, drawn as `ve_frame::ghost_slot`; a click puts
    it back.
  - A click on the size switch holds the switch's corner through the body's home, where homes are on. With
    `WidgetFrame::fold_in_grid(true)` a frame folds in the layout: its body becomes as small as the header (a hexagon's:
    the band that still shows).
  - Drag: dragging a frame by anything that is not a control moves its body (a hexagon is held by its outline); the
    frame's controls keep their clicks. `Frames::placed` lists every frame as drawn, which is all a `ve_backdrop::Lit`
    needs.
  - Sandbox scenes (SETL-2): the frame playground's `Demo` widgets (`ve_demo/src/pages/frame.rs`),
    twelve kinds mixed (`mixed`, `seat` in `ve_demo/src/pages/settle.rs`), on the `ve_backdrop` grid lit by the frames
    (floating ones first, at most `MAX_LIT`); switches for the size pick, ghost slots, landing place, follow, fold,
    backdrop and glass. `Scene::params`: the bottom open, homes off (`home_stiffness` 0), `max_speed` the glide speed,
    `push_out` on.
  - Tests: unit tests in `src/frames.rs` (outline, folded band, cleared ids, free room, room of a row, size estimates);
    kittests in `ve_demo/tests/it/settle.rs` (`each_scene_fills_the_window_runs_past_the_bottom_and_rests`,
    `the_size_switch_changes_the_body_and_the_neighbours_make_room`, `a_hexagons_body_and_outline_follow_its_size`,
    `popping_out_and_back_keeps_the_world_calm`, `a_ghost_keeps_the_place_of_a_widget_that_floats`,
    `a_widget_put_back_out_of_view_is_followed_or_lands_where_its_window_is`,
    `a_folded_frame_is_a_body_as_small_as_its_header`, `dragging_a_frame_moves_its_body_and_the_others_flow_around`,
    `the_scene_opens_at_its_sizes`), with SETL-3's checks on every frame.
- ✅ **SETL-8 corner-snapping**: a corner of a free body near a corner of another body or of the walls is pulled to line
  up with it, so panels align at their corners.
  - Range `snap_range` (20); the gap is kept where two bodies face each other. Firmness `snap_stiffness` (1500); the
    pull fades toward the edge of the range and is critically damped against the other body's motion, so bodies moving
    together are not slowed.
  - Only a body's nearest corner pulls, so panels of nearly the same height line up by their tops or their bottoms, not
    in between. It measures the corners without vertex attraction's stretch (`Body::rest_rect`); outlines do not snap.
  - It acts while the world settles (`Params::held` turns it off, SETL-38).
  - Overlay: `World::snaps`, `World::snap_anchors`, `Body::snap_pull`; the sandbox's two sliders and "Corner snaps"
    layer.
  - Code: `snap_pass` in `ve_settle/src/world.rs`. Tests: `tests/core.rs`
    (`a_corner_near_another_bodys_corner_snaps_onto_it`, `corners_farther_apart_than_the_range_are_left_alone`,
    `snap_range_zero_turns_snapping_off`, `a_corner_snaps_into_a_corner_of_the_walls`,
    `snapping_holds_against_gravity_and_home`, `bodies_snapped_together_fall_as_fast_as_one_alone`).
  - Limits: no snapping to a wall's edge or a neighbour's edge away from its corners; none while dragging (it acts after
    the drop).
- ✅ **SETL-9 one-polygon-solver**: every contact goes through convex polygons, rectangles as their limit; bodies pressed
  too hard bulge, and one slides out of a full row.
  - Polygons: `Poly` (at most 12 vertices, on the stack) and an own separating axis test `sat` in `geom.rs`.
  - Pillow: a body's shape (`Body::shape`) is its rectangle with a vertex in the middle of each edge pushed out by a
    bulge; two bulged edges meet at one unstable ridge, so bodies pressed too hard slide off each other. The UI and the
    walls see the plain rectangle.
  - Pressure law: bulge = `bulge_rest` (0) + `bulge_gain` (1) × (load − `bulge_from` (2)), capped at `bulge_max` (24)
    and a quarter of the edge, following at `bulge_speed` (120). Load is squeeze plus `Body::jam`, both let go at
    `restore`. A calm row and a stack at rest under gravity stay plain rectangles.
  - Gap: between two pillows the gap shrinks by both bulges along the normal, so tips meeting keep the edges `gap` apart
    and a growing bulge takes no room; the rectangles stay at least a quarter gap apart.
  - One yielder per world (`Body::yielding`: the most bulged, the newest on a tie, kept while bulged and at least half
    as bulged as the most bulged one) meets its neighbours as a pillow; ties push it away from gravity's side and toward
    the middle. Every other pair meets as rectangles. The yielder lets go of its corner snaps and its home in step with
    its bulge, and its home drifts along.
  - Slide: a slanted contact also pushes sideways (`Body::slide_pull`: bulges × slope, at most `SLIDE_MAX`, 4 × the
    default gravity). Slopes move a body sideways at most half a glide per step, and it keeps no more speed than
    `glide_speed`.
  - A row overfilled by one widget sends exactly one to the next row with nothing left squeezed; a full column spills
    one to the side; a calm row stays put.
  - Code: `geom.rs` (`Poly`, `sat`), `world.rs` (`touch_at`, `pick_yielder`, `resize`). Sandbox: "Pillow" sliders,
    "Collision shapes" layer (the yielder thicker, marked "yields"). Tests: `tests/pillow.rs`
    (`a_row_overfilled_by_one_widget_sends_one_to_the_next_row`, `rigid_panels_in_an_overfilled_row_slide_off_too`,
    `an_overfilled_column_spills_to_the_side`, `a_calm_row_stays_put_and_lined_up`).
  - Limits: one yielder per world, so two overfilled rows take turns.
- ✅ **SETL-10 grid-pitch**: touching bodies are guided to line up their edges at whole steps of one global pitch along
  each contact, like studs meshing.
  - Body under body: their left edges; side by side: their tops; against a wall: whole steps from the walls' corner.
  - A washboard force along each contact, not kinks on the edges (those would make shapes non-convex): a sine of the
    offset with one pitch (`grid_pass`, `washboard` in `world.rs`), strongest a quarter pitch off a step and half
    critically damped near one, so it never jumps.
  - Depth `grid_stiffness` (1/s² near a step; default 0, off, since it changes where every panel rests); pitch
    `grid_pitch` (24). It fades in as two bodies slow down against each other (`GRID_CALM_SPEED`, 120 points/s), so free
    motion stays smooth.
  - With corner snapping it agrees for panels of the same size and competes for others.
  - Overlay: `Body::grid_pull`; the sandbox's "Grid" sliders and "Grid pitch" layer (ticks every pitch along each
    panel's edges and along the walls).
  - Tests: `tests/grid.rs` (`widgets_released_off_grid_settle_on_grid_steps`,
    `the_grid_works_across_the_other_axis_too`, `without_grid_stiffness_bodies_rest_where_they_come_to`).
- ✅ **SETL-11 packed-field-squeezed**: a field whose every row is overfilled gives way row by row and rests with nobody
  squeezed.
  - When the yielder, pressed out along its row, runs into the row ahead, that row and everything beyond it shift on
    together by the depth (at most half a glide per step, no speed), so a slot opens; panels of that row then rise
    beside it (`pairs_pass` in `world.rs`).
  - The field gives way from gravity's side outward: of the bodies bulged near the most, the one nearest gravity's wall
    yields first, and a slope always sends the yielder away from gravity.
  - With the wall across from gravity open (`Params::free_axis`, a dash running past the bottom), nothing on gravity's
    axis is squeezed or felt as pressure.
  - No panel ends more than one row past a panel that started below it.
  - Tests: `a_packed_field_gives_way_row_by_row_without_crushing` (`tests/pillow.rs`),
    `a_full_field_runs_past_the_open_bottom_lines_up_and_sleeps` (`tests/scenes.rs`).
  - Limits: the rows it leaves are not packed tight (10 rows where 8 would do).
- ✅ **SETL-12 vertex-attraction**: a widget close in size or position to its neighbours is resized so their edges line
  up.
  - Vertices pull on what is within `attract_range` (16); the pull moves the edges at the vertex, not the body, within
    the minimum and maximum size (`Body::stretch_lo`, `stretch_hi`, `Body::stretch`), at `attract_strength` (12, the
    share of the distance per second). Code: `attract_pass` in `world.rs`.
  - Two kinds: into line with a neighbour's edge that ends near one of the edge's vertices (side by side: their bottoms;
    stacked: their sides), and flush against an edge or a wall it faces, only into free room. An edge goes at most half
    the way per step, so two meet in the middle.
  - Every pull closes, each edge by itself. One with less than 0.25 points left is locked (`Pull::locked`,
    `Pull::LOCKED`) and held until the two are 1.1 × the range apart without their stretch. Aligned means flush: one
    line, or the gap between two that face each other.
  - Range is judged on `Body::rest_rect` (without the stretch), so a pull does not keep itself alive. The edge on
    gravity's side holds no stretch, and a hanging body does not grow into what lies under it.
  - Pressure wins: a body under load does not grow and gives growth back; bulged, lifted and dragged bodies neither pull
    nor are pulled to. The pull is proportional only; the world stays awake until an edge moves less than a fifth of
    `rest_eps`.
  - The solver never moves a vertex: a body with an outline is resized as a whole, its outline kept in its rectangle.
  - Overlay: `World::pulls`; the sandbox's "Vertex attraction" sliders and "Vertex pulls" layer (pulling: ring and
    arrow; locked: a filled square).
  - Tests: `tests/attract.rs` (5 apart end equal, 60 apart stay, limits, column widths, wall and neighbour, letting go,
    off at 0, three in a row), `tests/polygon.rs` (`the_solver_never_changes_an_outline_however_strong_the_pull`,
    `a_polygon_is_resized_as_a_whole_to_line_up`), `tests/scenes.rs`
    (`a_full_field_runs_past_the_open_bottom_lines_up_and_sleeps`).
  - Limits: no pulls while dragging; width and height are pulled separately, so a preset shape may end up to the range
    off its proportions; under gravity up the top edge does not line up by itself.
- ✅ **SETL-14 tile-drop-jumps**: a tile dropped onto a tight honeycomb glides in without a jump.
  - All the pushes on an outline together move it no more than a glide per step (half a glide where it is put back onto
    a slope, SETL-15), and a body put back onto a slope keeps next to no speed.
  - Tests: `a_honeycomb_rests_and_tiles_dropped_on_it_glide_in` (`tests/scenes.rs`: a honeycomb of tiles and panels,
    loose and tight, tiles dropped on it, every frame checked for a jump; an outline may dip up to 16 points into a
    neighbour while the pack moves, SETL-17).
- ✅ **SETL-15 seated-shapes-hold**: a tile seated on a slanted face stays there, and a world that only trembles goes to
  sleep.
  - Friction: a pair with an outline whose contact slope is no steeper than `Params::friction` (2: holds on a hexagon's
    60° edges; 0: ice) parts along gravity's axis alone, so each stays where it sat down (`pairs_pass`). A tile that
    touches a slope off-centre stays off-centre.
  - Sleep: after 2 s (`SLEEP_STEPS`) in which nothing moved more than 4 × `rest_eps` per step, the world rests; no step
    runs until a real change wakes it.
  - Sandbox: the "friction" slider under "Outlines".
  - Tests: `a_nested_hexagon_holds_on_the_slope_it_sat_down_on` (`tests/polygon.rs`: holds with friction, slides out on
    ice); `tests/scenes.rs` (`a_full_field_runs_past_the_open_bottom_lines_up_and_sleeps`,
    `a_honeycomb_rests_and_tiles_dropped_on_it_glide_in`: 120 frames with identical bodies and no step).
- 🚧 **SETL-16 outline-pile-stuck**: a pile seeded tighter than it fits, with hexagons in it, comes apart only with
  `Params::push_out`.
  - With `push_out` (SETL-19, on in the sandbox's scenes) it comes apart and rests with no overlap and nobody lifted.
    Rectangles alone come apart without it (SETL-11); seeded in rows that fit, such a pile rests either way.
  - Tests: `a_pile_seeded_tighter_than_it_fits_comes_apart_with_hexagons_in_it`; ignored:
    `a_pile_seeded_tighter_than_it_fits_comes_apart_with_hexagons_in_it_without_push_out` (`tests/polygon.rs`).
  - Missing: without `push_out`, 4 points of overlap stay; an outline has to be able to give way out of a row (outlines
    never bulge or yield, SETL-9).
- 🚧 **SETL-17 hexagon-dips-in**: a hexagon that a neighbour is pushed onto keeps up with it instead of staying deep in
  it.
  - The glide-per-step budget of an outline (SETL-14) is the distance it ends up moved by (`spend_net` in `pairs_pass`);
    what a wall takes back counts against it; on a flat face it is a whole glide, on a slope half.
  - `World::max_overlap` measures a bulged rectangle against an outline as they meet: rectangle and outline.
  - With `Params::push_out` (SETL-19) the hexagon keeps up altogether.
  - Tests: `a_hexagon_keeps_up_with_the_neighbour_that_is_pushed_onto_it` (`tests/polygon.rs`); the frames kittests
    allow 16 points (`OUTLINE_DIP` in `ve_demo/tests/it/settle.rs`).
  - Missing: without `push_out` (worlds with homes) up to 9 points remain; a row made too full by hand between hard
    walls leaves a hexagon up to 14 points deep until it has left the row (SETL-18); a hexagon dragged through a pack
    dips up to 18 points (SETL-28).
- 💡 **SETL-18 frames-not-fitting-yet**: what frames on bodies (SETL-7) still do not do well.
  - Heights do not stretch: a frame is as tall as its content, so vertex attraction cannot put a row's bottoms on one
    line. It needs a frame that fills a given height without losing the height it wants; a height that gives under
    pressure does not help a dash (SETL-29 (e)).
  - A frame is drawn at its new size at once and clipped to its body while the body follows at `grow_speed`: a size
    switch shows the new form cut off for about a quarter second.
  - The size switch stays under the pointer only through the body's home; with homes off (the sandbox's scenes) it can
    move away from the pointer, where FRM-1 keeps it in a grid.
  - A widget added without `Frames::measure` starts at a guess (`Seat::guess`: its normal size plus a plain frame) that
    leaves out footers, sides and the header's controls, so its first frames shuffle.
  - A hexagon is hit and lit by its rectangle: egui's interaction rectangle covers the corners (a drag starting there is
    ignored, but it takes the click from what nests under it), and a `Lit` is a rounded rectangle (BACK-1).
  - Rigid bodies: only rectangles on auto or wide can be squeezed, so a row made too full by hand is sorted out by the
    size pick, by a rectangle yielding (SETL-9), or not at all with only hexagons left (SETL-16). A hexagon there sits
    up to 14 points deep in a neighbour and moves up to 33 points in a frame until it has left the row (SETL-17).
  - `ve_frame` keys what it learned of a frame's sides and footer by its id salt, so a host that reuses ids hands a new
    widget the old one's sides (`Frames::clear` keeps the ids going); a frame could forget on a new title or new sides
    instead.
  - Other OS windows have no world: a widget sent to one sits in plain rows there. Sending to a machine has no transport
    in the sandbox.
  - The backdrop lights at most 32 frames (`MAX_LIT`): floating ones first, then the dock's order, not the nearest to
    the pointer.
  - Speed: about 15 ms a frame for 22 frames in a debug build, most of it drawing the frames, also at rest; release not
    measured.
- ✅ **SETL-19 robust-settling**: hard walls, cores and ramped parameter changes keep any world sane, and every world
  comes to rest.
  - Hard walls (`hard_pass`): a closed wall is a position constraint. After the solver's passes every solid body is put
    back inside it, and a body standing at a hard wall does not move through it: what pushes it moves instead. In a
    scene that scrolls, the side the world grows to is open, holds nothing and pulls nothing back. A wall moved inward
    does not push: bodies left outside glide in and the hard wall follows the outermost one in. `World::max_escape`
    measures it.
  - In a closed box too full for rigid bodies, they overlap instead of leaning out of the walls
    (`tension_zero_is_rigid`).
  - Cores: no two bodies share a middle. A rhombus half as wide and high as the body (`CORE`) is kept out of every other
    body's as a position constraint (`core_depth`, `World::max_core_overlap`); a lifted pair parts at a glide.
  - Lifted passes: a body dropped onto others lands after 3 s at the latest (`LIFT_STEPS`) and parts as a solid one;
    dropped past a closed wall, it stays lifted until it has glided in.
  - Parameters (`World::set_params`): made sane first (`Params::sanitized`: no NaN, nothing negative, a step between
    1/1000 and 1/20 s), then every force, speed and size ramps to its new value over `PARAM_RAMP_STEPS` (30 steps, a
    quarter second; `Params::toward`, `World::live_params`); no body keeps more speed than a glide. Gravity's side and
    the walls apply at once.
  - Cooling: a world still moving `COOL_AFTER` (12 s) after the last change from outside fades its forces and speeds
    over `COOL_SECS` (3 s) and rests where it is, so every world rests within 15 s of the last change. A cooled rest is
    not an equilibrium: the next change can wake the cycle again.
  - Push outward (`Params::push_out`, off by default, on in the sandbox's scenes): in a world open away from gravity, a
    contact along gravity's axis moves only the body farther out, by the whole of it; an outline on a slanted face keeps
    to its glide. Eject (`eject_pass`): two solid bodies left in each other side by side in such a world, the outer one
    goes out that way, a little under a glide per step.
  - Sandbox: "Default parameters" goes back to the scene's own defaults.
  - Tests: `tests/robust.rs` (`any_parameters_then_the_defaults_in_a_world_that_grows_down`,
    `any_parameters_then_the_defaults_in_a_world_that_grows_to_the_right`, `a_change_of_parameters_puts_no_energy_in`);
    kittests `any_parameters_then_default_parameters_in_a_scene_that_scrolls_down` and
    `any_parameters_then_default_parameters_in_a_scene_that_scrolls_sideways` (`ve_demo/tests/it/settle.rs`).
  - Limits: with wild parameters bodies may overlap beyond their cores while they move; the top or left side cannot be
    the open one (content cannot grow to negative coordinates).
- 🚧 **SETL-20 hexagon-vertex-attraction**: two outlines lying face to face line up the vertices at the ends of those
  faces, by sliding and, where allowed, stretching.
  - Faces: antiparallel, the gap apart within the attraction range, side by side (`face_pairs` in `world.rs`, used by
    `attract_pass`).
  - Slide: what both ends are off alike moves the body along the face of its nearest such neighbour, a share per step
    (`attract_strength`), at most a glide, without speed, faded by cooling. Only into free room: a slide that would go
    deeper into anything but that face, or past a closed wall, waits until something changes (`slide_blocked`, cleared
    by `World::wake`).
  - Who slides: not the body toward gravity's side, nor one held by its home; a rigid outline in a notch (faces of two
    directions) is wedged and asked for no slide.
  - A rigid body lines up the nearer end of the face (vertex meets vertex); its pulls show only what the slide does, and
    its box gets no pulls.
  - Length: a stretchable body takes half the difference in face length through its height (slanted face) or width (flat
    face), on its free edges. An outline is not squeezed by contacts, grows only into the faces it lines up with, and
    gives way to pressure.
  - Frames: hexagon frames are rigid and line up by sliding. `Frames::stretch_hexagons` ("Hexagons stretch to line up",
    off) lets attraction resize one by up to the range around its hinted size, drawn at the body's size
    (`FrameState::set_layout_size`), the outline following quietly (`World::follow_outline`).
  - Tests: `nested_hexagons_end_vertex_to_vertex` (`tests/polygon.rs`),
    `one_strength_lines_up_a_pair_of_rectangles_and_of_hexagons_alike`,
    `a_rigid_hexagon_lines_up_one_end_with_a_wider_neighbour` (`tests/attract.rs`), kittest
    `the_pulls_of_the_hexagons_scene_are_done_at_rest`.
  - Missing: `stretch_hexagons` stays off: with it on, a hexagon growing flush to a wall and one nested under it sliding
    back take turns until the world cools. A body pressed between two walls cannot slide and stays off by up to the
    range. Faces of a rectangle and an outline are not paired.
  - Refs: a honeycomb under gravity is laid out cell by cell instead (SETL-28); SETL-31, SETL-34 and SETL-36 refine the
    slide.
- ✅ **SETL-21 pushed-stacks-glide**: what pushes a stack moves it at most a glide a step, so a frame put back on a full
  stack, or a row's yielder, never throws the frames under it.
  - What a lifted body pushes into others, every pass and pair together, is a glide a step (as for outlines, SETL-17);
    the yielder keeps at most half a glide of speed (`World::step`).
  - Tests: kittests `popping_out_and_back_keeps_the_world_calm`,
    `the_size_switch_changes_the_body_and_the_neighbours_make_room` (`ve_demo/tests/it/settle.rs`).
  - Limits: a field seeded into itself (thirty panels at once) moves up to 35 points in a frame while it comes apart
    (`FIELD_FRAME_MOVE`, 40, in `tests/scenes.rs`).
- ✅ **SETL-22 group-drag**: dragging one of a group of bodies stuck together moves the group; Alt takes the grabbed one
  alone.
  - `World::cluster` finds the group when the drag starts: a flood fill over solid bodies within the gap +
    `CLUSTER_SLACK` (1 point) of each other, by their true shapes (hexagons face to face too). A group with a member
    against a closed wall belongs to the wall, and the grabbed one goes alone; pinned bodies stay out (SETL-27).
  - `ve_settle::frames` grabs every member, keeps each one's offset from the grabbed one and lets them go together; Alt
    held when the drag starts breaks the grabbed one off.
  - Tests: `tests/cluster.rs`; kittest `dragging_one_of_a_group_moves_the_group_and_alt_takes_it_alone`.
  - Open: whether locked pulls should join bodies into a group, and whether a small group at a wall should drag as one.
- ✅ **SETL-23 friction-by-default**: bodies brake above a speed, so a frame pushed aside stops within a short way and a
  drop near an edge stays.
  - `Params::drag` (0.05; the sandbox's slider 0 to 0.5; 0 is a glass table): on top of `damping` (10/s), a drag that
    grows with the speed above `DRAG_FROM` (120 points/s), so settling under gravity keeps its pace. A pushed frame runs
    on about 62 points (113 without drag); the stack a frame is dropped into moves 48 points instead of 89.
  - Stronger drag is not the default: from 0.1 a full row no longer shifts on in order (SETL-11,
    `a_packed_field_gives_way_row_by_row_without_crushing`) and the open-bottom full field does not lock its pulls at
    rest. A shorter run needs a push that gives less lasting speed (SETL-21).
  - A corner does not snap to a body faster than `SNAP_MOVING` (120 points/s), so a frame dropped near the open bottom
    does not run off after the frames it pushed out.
  - A push that would take a body through a hard wall moves it up to the wall first, and only the rest moves its
    neighbour (`hard_take` in `World::pairs_pass`): a row a little too full between two walls does not shuttle its
    middle body back and forth.
  - Tests: `tests/core.rs` (`a_pushed_body_stops_within_a_short_way`); kittests in `ve_demo/tests/it/settle.rs`
    (`a_frame_dropped_near_the_bottom_stays_where_it_is_dropped`,
    `resizing_the_window_keeps_everything_between_the_walls`).
- ✅ **SETL-24 record-and-replay**: the sandbox records a session from Rec to Stop, and a test replays it frame by frame.
  - **Rec** (a round button in the arena's top right corner, or F9) starts recording: the button turns red with the time
    ("REC 0:12"). **Stop** (the same button, or F9) saves `ve_settle-recording-<unix time>.json` in the temp folder and
    shows "Saved <path>" with Copy path; the last path stays in the Simulation section.
  - A `Recording` holds the scene, the pixels per point, a `Snapshot` of the world at Rec (parameters, growth direction,
    scroll, every widget with its frame state, body rectangle and pin, the next widget's number and the generator's
    state) and per frame (`RecFrame`) egui's time, the world's step, the window size, the modifier keys and the pointer,
    wheel and key events. Floating widgets are left out of the snapshot.
  - The live sandbox sets itself up from the same snapshot at Rec, so a replay starts from exactly that state. A replay
    from a snapshot waits for the test to start it (`Sandbox::replay`, `Sandbox::start_replay`), so the harness's own
    first frames do not swallow the recording's first ones. A recording without a snapshot replays from the scene's
    start (`tests/recordings/drag-into-a-big-frame.json`). A pass egui discards neither steps the world nor records a
    frame.
  - `VE_SETTLE_REPLAY=<file> cargo test -p ve_settle --test sandbox replay -- --nocapture` replays a recording with the
    promises of `Watch` (no overlap, no jump) and prints each drop; a recording worth keeping goes to
    `ve_settle/tests/recordings/` with an assertion.
  - Code: the sandbox page (`ve_demo/src/pages/settle.rs`); the optional `serde` feature (`Params`, `Walls`, `Side`,
    `Settling`) carries the snapshot.
  - Limits: typed text (the sandbox has no text fields) and touch are not recorded.
  - Tests: `ve_demo/tests/it/settle.rs` (kittests `the_recorder_records_from_rec_to_stop_and_shows_the_saved_path`,
    `a_recorded_session_replays_to_the_same_world`; `replay`).
- ✅ **SETL-25 drop-stays-put**: a frame dropped at a wall or next to a widget stays there: corrections of its place give
  it no speed.
  - What the walls' gap lines move a body by (`walled`, `World::walls_pass`) gives it no speed beyond stopping its own
    (`coast`), for a body that is not pressed or was let go less than half a second ago (`LANDED_STEPS`). A pressed body
    keeps that speed: it is part of a full row a wall sends on its way (SETL-11).
  - A frame dragged past a side wall and let go glides back in at a glide (900 points/s) and rests against the wall.
  - What a held body pushes out of its way (`shoved`, `World::drag_pass`) is no speed, and counts against the glide a
    step that lifted bodies push together (`spend_net`, SETL-21): a small frame dragged up into a big one does not throw
    it.
  - Two bodies let go next to each other rest flush.
  - Tests: `tests/core.rs` (`two_bodies_dropped_next_to_each_other_stay_together`); kittests in `ve_demo/tests/it/settle.rs`
    (`a_frame_dropped_past_a_side_wall_comes_to_rest_against_it`;
    `recording_a_frame_dragged_into_a_big_one_does_not_throw_it`, which replays
    `tests/recordings/drag-into-a-big-frame.json`).
- ✅ **SETL-26 snap-range-circles**: the debug overlay draws snap range circles and snap lines where corner snapping
  measures.
  - Corner snapping measures from the box without vertex attraction's stretch (`Body::rest_rect`, public; SETL-12) and
    leaves outlines out (a hexagon lines up by its faces, SETL-20).
  - The overlay draws `World::snap_anchors` (the rest corners of the bodies that snap); `World::snaps` start where the
    step left their corners.
  - Tests: `tests/core.rs` (`every_snap_starts_at_a_snap_anchor_and_hexagons_have_none`).
- ✅ **SETL-27 pin-in-place**: a pinned widget never moves; whatever meets it takes the whole push.
  - `World::set_pinned` / `Body::pinned`: a pinned body never moves, gives, stretches or slides; in every contact pass
    the other body takes the whole push, as at a hard wall. A held body may lie over it. It is never the yielder and
    snaps nothing itself (others snap to it).
  - `World::grab` does nothing on it and `World::cluster` leaves it out: dragging a group leaves a pinned member behind
    (a second way to break a group, besides Alt).
  - Dragging a pinned frame is refused: the cursor shows "not allowed" and a tooltip at the pointer says how to unpin.
  - Sandbox: a pin in each frame's header (a drawing pin, filled while pinned) and "Pin in place" / "Unpin" in the ☰
    menu, both through ve_frame's generic hooks (FRM-10). A recording keeps it.
  - Limits: no keyboard shortcut.
  - Tests: `tests/pin.rs`; kittest `a_pinned_frame_stays_put_and_unpins_from_its_menu` (`ve_demo/tests/it/settle.rs`).
- ✅ **SETL-28 hexagon-honeycomb**: hexagons are laid out as a honeycomb, and a hexagon let go near the pack glides into
  a free cell.
  - Gravity alone packs hexagons tip to tip against its wall, so the pack is laid out, not waited for. Once nested, the
    solver holds it: a hexagon on a 60° face is seated (SETL-15) and pushes its neighbours along gravity only.
  - Free cells (`ve_settle/src/nest.rs`, no dependencies): every place where a face of the outline lies on a face of a
    neighbour (antiparallel, the gap apart, side by side for a quarter of the shorter face) with the ends lined up
    either way, centred, or slid along until a closed wall stops it; on two faces at once (the notch between two
    neighbours); or flat against gravity's wall. None lies in anything or past a closed wall.
  - `World::free_cells(id)`; `World::pack_cell(id, later)` takes the cell nearest gravity's wall, then the low end
    across it, among those against a body (a held one first, SETL-33); `World::release_to_cell(id, rehome)`: a lone
    outline let go within `Params::nest_range` (80 points, 0 off) of a free cell glides into it (the one against most
    neighbours, then the nearest), a glide a step over the others without pushing them, then lands (`Body::nesting`).
  - Vertex attraction around it (SETL-20): a rigid outline in a notch is wedged and asked for no slide; a pair's pulls
    are drawn once it is known which face the body slides along; a rigid outline's pull shows only its slide.
  - Sandbox: the Hexagons scene is seeded cell by cell (`seed_frames`); `ve_settle::frames` lets a frame dragged alone
    go into a cell; the "nest range" slider shows the range around every hexagon and the selected one's free cells.
  - Limits: with the sandbox's four sizes (heights 86 to 236) a honeycomb without holes is impossible; the greedy pack
    takes the frames in the scene's order and leaves some (about 60 % of the area is frames). Dragging a hexagon through
    the pack pushes the hexagons on its way, which may dip up to 18 points into a neighbour for a moment (SETL-17). A
    frame added later (Add, a window that grows) is dropped lifted, not packed.
  - Tests: `tests/nest.rs` (`hexagons_of_one_size_pack_as_a_honeycomb`,
    `hexagons_of_the_sandboxs_sizes_pack_and_rest_as_laid_out`,
    `a_hexagon_dropped_near_the_pack_glides_into_a_free_cell`,
    `without_gravity_only_the_cell_brings_a_dropped_hexagon_to_the_face`); kittests
    `the_hexagons_scene_is_a_honeycomb_at_rest`, `a_hexagon_let_go_near_a_free_cell_glides_into_it`,
    `the_pulls_of_the_hexagons_scene_are_done_at_rest`.
- ✅ **SETL-29 frames-for-dashboards**: what `ve_settle::frames` needs to carry a live dashboard: touch, new hints, a
  layout in the library, a repaint signal.
  - Touch: `Frames::hands` (`Hands::All`, the default; `Hands::MouseOnly`: on a touch screen a drag over a frame scrolls
    the page, except the first touch after the mouse was used, since egui hit-tests by the last frame; `Hands::Off`: a
    kiosk, clicks only). Hands taken away mid-drag let go.
  - Hints: `Frames::set_hints`, `set_title`, `seat`. New hints forget what was learned of the old sizes, and the body
    takes them with the next show; the same hints change nothing and the world stays at rest.
  - Layout: `Frames::lay_out(world, order, LayOut)` puts frames in rows that fit at normal size in reading order, each
    body right under what lies above it, or in columns (`LayOut::columns`); a row's leftover goes to frames with a wide
    form with `AUTO_HYSTERESIS` to spare (`LayOut::widen`); then `Frames::hold_picks`. `Frames::snap` settles to rest in
    one call, within 30 s of world time. The sandbox opens with none of its 21 frames changing size.
  - Repaint: `Shown::moving` is true while anything is under way (the world not at rest, a size pick or size change
    waiting, a frame pressed, glowing, hopping or folding, a drag going on); a host requests a repaint while it is.
  - Measured at 60 fps: a panel whose content changes by 20 points once a second for 30 s rests within 25 frames each
    time; nothing above it or beside it moves; the panel under it runs up to 4 points past and comes back.
  - Not part of it: a height that gives (masonry's squeeze of a scrolling panel in a column that sticks out). A world
    has no columns, and its solver moves a neighbour to another place instead of squeezing, so the dash caps such a
    panel itself.
  - Limits: `Frames::auto_pick` and `Frames::stretch_hexagons` stay off by default; the sandbox's recorder does not
    record touch (SETL-24).
  - Tests: `tests/dash.rs` (`a_touch_drag_over_a_panel_scrolls_the_page_unless_hands_say_otherwise`,
    `with_all_hands_a_finger_moves_a_panel`, `new_hints_resize_a_panel_and_the_same_ones_wake_nothing`,
    `a_dash_laid_out_before_it_is_shown_opens_at_rest`, `a_live_panel_moves_only_what_is_under_it_and_rests`).
  - Refs: dash-egui plan 2/6; the mesh dashboard app's APP-109.
- ✅ **SETL-30 growth-in-full-row**: a body growing in a row full between walls grows only into the room it has and never
  overlaps a neighbour.
  - A body jammed on an axis (`Body::jam`, taken on in the last step) grows there only as far as its rectangle has room
    to its nearest neighbour, a `RECT_FLOOR` share of the gap kept (`World::measure_room`, `resize`). The jam still
    sends the row's yielder out (SETL-11), and the body grows on once there is room.
  - Tests: `tests/robust.rs` (`a_body_growing_in_a_full_row_never_overlaps_its_neighbours`, fifteen widths); kittest
    `the_size_switch_changes_the_body_and_the_neighbours_make_room`.
- ✅ **SETL-31 hexagon-pulls-lock**: a pull counts as done by a body only where its slide really runs, so every pull of
  the Hexagons scene locks at rest.
  - A hexagon on gravity's side of the one it faces leaves the slide along that face to the other one; where that slide
    is blocked, the pull is not drawn as done by the first (`World::attract_pass`).
  - Tests: kittest `the_pulls_of_the_hexagons_scene_are_done_at_rest`.
- ✅ **SETL-32 yielder-no-jump**: the body that gives way in a too-full row moves at most a glide a step, never by a
  jump.
  - All the contacts of a step together move the yielder (SETL-11) no more than a glide (`spend_net`, as for outlines,
    SETL-17); what it does not take, the next passes and steps do (`World::pairs_pass`).
  - Tests: `tests/robust.rs` (`a_window_narrower_than_its_rows_moves_nothing_by_a_jump_whatever_the_widths`: seven extra
    widths, narrowed and widened); kittest `resizing_the_window_keeps_everything_between_the_walls`.
- ✅ **SETL-33 pack-held-cells**: a pack takes a free cell where gravity holds the outline, so a packed hexagon rests
  face to face.
  - A cell says whether gravity holds the outline there (`nest::Cell::held`: moved `HOLD_PROBE` toward gravity's side it
    is in something or past the wall); a cell on a neighbour's face across from gravity's side is free but not held.
    `World::pack_cell` takes a held one where there is one (`nest::pack_pick`).
  - Tests: `tests/nest.rs` (`a_pack_rests_face_to_face_whatever_the_widths`: nine extra widths, two arena widths);
    kittest `the_hexagons_scene_is_a_honeycomb_at_rest`.
- ✅ **SETL-34 slide-keeps-hold**: a slide away from gravity's side never takes a hexagon off what holds it.
  - A slide away from gravity's side is blocked where it would take the body off something on that side it touches (the
    gap and `LIFT_REACH` apart) or off gravity's wall; along the face it rests on it still slides
    (`World::attract_pass`).
  - Tests: kittest `a_hexagon_let_go_near_a_free_cell_glides_into_it`.
- ✅ **SETL-35 ghost-lets-world-rest**: the ghost of a floating widget lets the world rest: its limits follow only a real
  change of size.
  - The ghost (SETL-7) takes its body's size as limits every frame; the limits follow only a change of more than
    `SIZE_SLACK` (0.05 points), as the hexagon outline does (`Frames::show_one`).
  - Tests: kittest `a_ghost_keeps_the_place_of_a_widget_that_floats`; no test fails without it, since SETL-37 took the
    tremble away.
- ✅ **SETL-36 slide-along-not-across**: a slide along a face meets a face-to-face neighbour only a hair deeper, so it
  never pushes that neighbour off.
  - A slide that lines a vertex up (SETL-20) is blocked where it would take the body deeper into anything; a neighbour
    it lies face to face with may be met deeper only by `PARTNER_HAIR` (a quarter) of the slide: along its face, not
    across it (`World::attract_pass`).
  - Tests: kittest `a_hexagon_let_go_near_a_free_cell_glides_into_it`.
- ✅ **SETL-37 seat-gives-no-speed**: putting an outline back onto the slope it sits on moves its place, not its speed.
  - What contacts move an outline by to put it back onto its seat (SETL-15) counts with the body's `shoved` (SETL-25) on
    gravity's axis (`World::pairs_pass`), so lifting a neighbour out of a pack sends nothing off at a seat's speed
    (`SEAT_SPEED`, 60 points/s).
  - Tests: `tests/nest.rs` (`lifting_a_hexagon_out_of_the_pack_pushes_nothing_away_whatever_the_widths`: nine extra
    widths, two arena widths, the sandbox's order of sizes, the tiny ones free to narrow).
- ✅ **SETL-38 settle-on-demand**: a world holds by default; settling is an action, "Tidy up".
  - `Settling::Hold` (the default): no gravity, corner snap, vertex attraction or grid pull (`Params::held`); bodies
    stay where they are put (drag, resize, add) and contacts only keep them apart.
  - `World::settle_once` (a "Tidy up") runs every force of the `Params` until the world rests, then holds again
    (`Settling::Once`); `Settling::Always` settles all the time (`World::with_settling`, `World::set_settling`).
  - ve_frame: `FrameAction::Tidy` / `Applied::Tidy`; `WidgetFrame::layout_menu(true)` puts "Tidy up" and "Push
    neighbours" (SETL-40) in the ☰ menu. `Frames::tidy_up` serves a page's own entry; `Frames::apply` carries out the ☰
    one.
  - Sandbox: "Settle all the time" (on there), "Tidy up".
  - Tests: `tests/hold.rs`, `tests/frames_hold.rs`; the older tests settle all the time (`Settling::Always`).
- ✅ **SETL-39 resize-handle**: every frame `Frames` draws has a resize handle in its bottom right corner.
  - `RESIZE_GRIP` (14 points square). Dragged, a preview follows the pointer, up to the neighbours' edge for a frame
    that does not push them (`room_from`); let go, the frame keeps that size (SETL-42).
  - Double click: auto and the frame's own size again.
  - `Shown::resized` (`Resized`) reports it for hosts that keep the frame states themselves.
  - A hexagon keeps its shape: its width snaps to a form (SETL-42).
  - Tests: kittest `the_resize_handle_keeps_the_size_it_was_let_go_at` (`tests/frames_hold.rs`).
- ✅ **SETL-40 push-neighbours**: whether a frame pushes its neighbours is its own setting, off by default for frames.
  - Core: `Body::pushes` (`BodyDesc::pushes`, `World::set_pushes`; on by default in the core).
  - A body that does not push floats over the others while dragged (they stay); dropped on them or growing into them it
    takes the whole contact (`moves_alone`): it is put out of them as a place, not speed, stops at their edge and grows
    only into the room it has (walls and the full gap kept).
  - Dropped where it finds no free place within half a second (`REFUSE_STEPS`), it glides back where it was picked up.
  - A frame with no room to grow is drawn as tall as its body, which scrolls (`FrameState::set_layout_height`), and
    grows to its content once there is room.
  - `FrameState::push` (saved, off by default) is the frame's setting, the ☰ "Push neighbours" toggle
    (`WidgetFrame::layout_menu`); `Frames` gives each body its frame's. Sandbox: "New widgets push their neighbours" (on
    there).
  - Tests: `tests/hold.rs` (`a_body_that_does_not_push_floats_over_its_neighbour_and_stops_at_its_edge`,
    `a_body_that_pushes_moves_its_neighbour_out_of_the_way`,
    `a_body_that_does_not_push_grows_no_further_than_its_neighbour`,
    `a_body_that_does_not_push_and_finds_no_room_goes_back`); kittest
    `a_frame_that_cannot_grow_scrolls_and_its_neighbour_stays` (`tests/frames_hold.rs`).
- ✅ **SETL-41 still-while-held**: while a world holds, nothing moves by itself: a body nobody moves is a wall to the
  solver.
  - A body nobody moves is `Body::still`. Not still: one held, one let go and not yet landed, one gliding into a cell,
    one that pushes (moving or growing) and what it reaches. A still body is not moved, squeezed or given speed, as a
    pinned one.
  - `Params::held` has no squeeze (`tension` 0): a dropped body that does not fit is put out of what it lies in alone,
    or goes back where it was picked up (SETL-40); nothing coasts after it is let go.
  - Walls still bring in a body outside them.
  - Tests: `tests/still.rs` (a drop into free room, onto a neighbour, onto a full-width one, a resize, a body that
    pushes: nothing else moves over 1200 steps); the mesh dashboard app's `a_drop_moves_no_other_panel`.
- ✅ **SETL-42 resize-keeps-size**: a resized rectangle keeps exactly the size it is let go at, and its size switches go
  to auto.
  - The size goes to `FrameState::grid_width` (FRM-15) and `FrameState::grid_height` (`Resized::grid_width`,
    `Resized::grid_height`); `Frames` gives the world a rigid body at that size (`Limits::rigid`).
  - Both switches go to auto: auto shows the forms that fit that size (`Frames` leaves the pick to the frame's room,
    `FrameState::set_auto_pick(None)`), and the body scrolls where its content wants more (ve_frame's scroll fallback).
    A fixed form picked on the switch afterwards keeps the size and scrolls.
  - The preview shows the size in points; the corner follows the pointer from where it took the handle.
  - Double click: auto and the frame's own size again. A hexagon keeps its shape: its width snaps to a form.
  - Tests: kittest `the_resize_handle_keeps_the_size_it_was_let_go_at` (`tests/frames_hold.rs`); the mesh dashboard
    app's `a_resize_keeps_its_size_and_moves_nothing_else`.
- ✅ **SETL-43 tidy-toward-side**: "Tidy up" packs toward a chosen side: up, left, down or right.
  - `World::settle_once_toward(side)` settles once with gravity pulling to that side whatever `Params::gravity_side`
    says, then holds again (SETL-41). Where that side has no wall (a page open at the bottom), the bodies' farthest edge
    that way stands in for one while it settles.
  - It first packs at once (`World::pack_toward`): from the body nearest that side on, each slides that way to the gap
    from the wall or from what lies before it across its width. Pinned bodies stay and stop the others; nothing moves
    away from the side; sizes and limits are kept. So a long way is not cut short when a glide cools to rest half way.
  - `Frames::tidy_up(world, toward)` and the ☰'s `FrameAction::Tidy(Toward)` (FRM-18) carry the way; `frames::side_of`
    turns it into a `Side`.
  - Sandbox: "Tidy up" is a menu of the four ways.
  - Tests: `tests/hold.rs` (`a_tidy_up_toward_each_side_packs_that_way_and_holds`); the mesh dashboard app's
    `a_tidy_up_toward_each_side_packs_that_way_and_holds`,
    `a_tidy_up_is_picked_from_the_background_the_chip_and_the_menu`.
- ✅ **SETL-44 held-frame-scrolls-view**: a frame moved or resized near the edge of a scrolling view scrolls the view and
  goes on with it.
  - Within `EDGE_ZONE` (40 points) of the edge of a view that scrolls, the view scrolls that way
    (`Ui::scroll_with_delta` to the host's scroll area, no animation): 900 points/s at the edge, up to twice that past
    it (`frames::edge_delta`).
  - `View::scrolls` says on which axes the host's view scrolls. `Shown::reach` is the world point the host's canvas
    reaches while a frame is held: the frame (or its resize preview) plus the zone and one scroll step, never short of
    the view's end. So the view has room to scroll on, and the canvas does not shrink under a frame moved back.
  - A resize keeps its handle when the view scrolls the corner out of sight.
  - Folding: a frame in the layout folds only where the host asks for it (`WidgetFrame::fold_in_grid`); a frame that
    cannot fold where it is drawn is opened (`FrameState::collapsed` cleared: a window folded and put back, or a saved
    fold). Sandbox: "Fold in the layout" (on there; a change seeds the scene again).
  - Tests: `the_edge_zones_scroll_toward_their_edge` (`frames.rs`); `tests/dash.rs`
    (`a_panel_held_at_the_bottom_edge_scrolls_the_page_on_past_its_end`,
    `a_panel_resized_at_the_bottom_edge_grows_past_it`); kittest
    `a_frame_in_the_layout_folds_only_when_the_host_lets_it` (`ve_demo/tests/it/settle.rs`; its `Watch` follows a held body from
    where it is let go); ve_frame's `a_frame_folds_in_a_grid_when_the_layout_asks_for_it`.
- 🐛 **SETL-45 overlap-while-settling** (bug): at some window widths two frames overlap by up to 0.4 points for a moment
  while the world settles. At rest they never do.
  - Trigger: the sandbox's rectangles with a page 890.7 points wide overlap at step 110. With egui 0.36 the same
    happened at 4 of 16 window widths around 1100 and 1700 points. The cause is not known yet.
  - Test: `resizing_the_window_keeps_everything_between_the_walls` (`ve_demo/tests/it/settle.rs`) fails in a window
    1250 points wide; it runs with 1258.

## Backdrop (`BACK`)

The app background as its own piece (`ve_backdrop`). Playground: `cargo run -p ve_backdrop --example
backdrop_playground`.

- ✅ **BACK-1 animated-grid-backdrop**: `ve_backdrop::Backdrop` draws a calm grid of dots or squares that reacts to the
  pointer and to widget frames.
  - Marks (`Mark`: dots or small squares) react to the pointer (a soft lens that pushes, grows and lights marks; a ring
    that spreads from a click) and to widget frames (`Lit`: rectangle, corner radius, strength, `focused`, `floating`,
    an optional id so changes fade): light gathers under and around frames, more under the focused or floating one.
  - Two renderers with the same math (`field.rs`, mirrored in `backdrop.wgsl`): the wgpu shader as an `egui_wgpu` paint
    callback (`Backdrop::with_wgpu(render_state)`; `with_wgpu_target(render_state, ve_gpu::Target)` for multisampling or
    a depth buffer) and a CPU painter of plain egui shapes for glow and wasm (`Backdrop::new()`, also
    `--no-default-features`); `set_renderer` switches at run time. Shader squares have their edges on pixel boundaries,
    so they read as squares at 2 points too.
  - Colours from the current theme's `ve_theme` tokens (`Colors::from_tokens`: marks `line_strong` on `bg`, frames
    gather `accent`, the pointer `text_muted`).
  - Settings: every number a field of `Settings` (calm defaults, `sanitized`, optional `serde`); `Settings::ui` is the
    form, with a tooltip per control; `Settings::reduced_motion` freezes it (no drift, lens, ripples or fades; frames
    still gather light). Repaints are asked for only while something moves, at `Settings::fps` (30) for the drift.
  - API for whoever knows the frames: `paint(painter, rect, &[Lit])`, `reserve` + `fill` (paint under widgets laid out
    afterwards), `paint_background(ctx, ..)`, `shape`, and `light(ctx, Lit)` / `take_lit(ctx)` to announce a frame from
    deep in the widget tree.
  - Limits: at most `MAX_LIT` (32) frames reach the renderer (the strongest) and `MAX_RIPPLES` (4) click rings; one
    `Backdrop` is painted once per frame (one uniform buffer). Not wired into `ve_app` or the template.
  - Code: `ve_backdrop/src/`; `playground::Playground` and the `backdrop_playground` example.
  - Tests: unit tests in `ve_backdrop/src/`; `tests/ui.rs` (egui_kittest on the wgpu test renderer: `shader_renders`,
    `fallback_painter_renders`, `shader_and_painter_agree`, `reduced_motion_freezes`, `motion_moves`,
    `settings_form_has_tooltips_and_toggles`, `squares_differ_from_dots`; snapshots with a tolerance in
    `tests/snapshots/`).
- 🚧 **BACK-2 emulated-transparency**: frosted glass: a blurred copy of the desktop wallpaper under the grid, lined up
  with the real one where the window's place is known.
  - `Settings::glass` draws the wallpaper under the grid, dimmed by the theme's background (`glass_dim` 0.97: a faint
    hint of it; `glass_blur` 0.0: no blur), so a window looks like frosted glass where the compositor does not blur.
    `Settings::background_opacity` below 1 is the real thing for a transparent window. Feature `glass` (default; pulls
    `image` and, on Unix, `ve_os`).
  - Wallpaper (`wallpaper.rs`, `find`): `VE_WALLPAPER` or `Backdrop::set_wallpaper`; else on Linux omarchy's
    `current/background` link, hyprpaper.conf (per output), a running swaybg's command line, KDE's appletsrc, GNOME's
    gsettings (the dark variant in the dark theme); on Windows the `TranscodedWallpaper` file; on macOS System Events
    through `osascript`; on wasm none.
  - Decoding (png, jpeg, webp; size and memory limits) runs off the UI thread; the blur (three box blurs) runs on the UI
    thread, about a millisecond once decoded. The working resolution follows the blur (`wallpaper::working_width`): at
    no blur the window's monitor resolution in physical pixels (the position provider's monitor size, else the
    viewport's, else the image's own), shrinking towards `Settings::glass_min_width` (320) as the blur grows;
    `glass_max_side` and `glass_max_alloc` cap the decoder. A blur or monitor change beyond a quantized step decodes
    again on the worker thread and keeps the picture shown meanwhile; `GlassStatus::Shown` reports the working
    resolution.
  - Position (`position.rs`): egui's `inner_rect` on X11, Windows and macOS. On Hyprland `ve_os::hyprland` (OS-5) asks
    the compositor's sockets (`j/clients` by pid, `j/monitors`: position, scale, rotation, output name) from a thread
    that listens on the event socket and asks again after every burst of events, a few times a second while the window
    floats (dragging sends no event), once a second otherwise. Other compositors plug in through the `PositionProvider`
    trait (`Backdrop::set_position_provider`; a `Placement` is a fixed one). Unknown position (GNOME, KDE, sway on
    Wayland): the wallpaper is fitted to the window.
  - `Backdrop::glass_status` (`GlassStatus`, `text()`) says which file is shown, at what resolution, lined up or fitted,
    or why none; `reload_wallpaper` looks again. One textured rectangle, so it works on wgpu and glow.
  - Tests: `wallpaper.rs` (parsers, blur, `working_width_follows_the_blur`); `glass.rs` (UV mapping); ve_os's
    `hyprland.rs` (a fake Hyprland on Unix sockets); `tests/ui.rs` (`glass_fits_the_wallpaper_to_the_window`,
    `glass_lines_up_when_the_position_is_known`, `glass_without_a_wallpaper_falls_back`,
    `glass_at_no_blur_is_at_least_monitor_resolution`, `snapshot_glass_dark`, `snapshot_glass_light`); the ignored
    `real_hyprland` and `real_desktop` run against the desktop they are on (a wallpaper reads in 0.1 s in release, 4 s
    in debug).
  - Missing: the Windows and macOS lookups have never run; no swww / awww lookup and no sway position; a changed
    wallpaper is picked up only by `reload_wallpaper` or a move to another output.
  - Limits: whether the compositor really blurs cannot be detected, so real or emulated is the app's or the user's
    choice; only the wallpaper is copied, not the windows behind (that needs a screen capture permission); several
    monitors are assumed to show the same picture scaled to each (except hyprpaper's per-output lines); the monitor's
    physical pixel count is an estimate (the position provider's or the viewport's monitor size times
    `pixels_per_point`).
  - The glass belongs to its context (`Glass::enter`) and finds its window on Hyprland by title
    (`Hyprland::own_window` in `ve_os`); of two with one title it takes the one focused last.
- ✅ **BACK-3 backdrop-on-web**: `ve_backdrop` builds for the web: the shader on WebGPU and WebGL2, the CPU painter on glow, and a
  still mode for hosts that repaint on data.
  - A web crate (PLT-9): only its `glass` feature is native (wallpaper files, Hyprland sockets), and it is cfg'd off on
    wasm32.
  - Shader on WebGPU: with `--features wgpu` on wasm32 the crate gives wgpu its WebGPU backend (a wasm32 target section
    in `ve_backdrop/Cargo.toml`: `fragile-send-sync-non-atomic-wasm`, `std`, `webgpu`, `wgsl`, as a dash's WebGPU bundle
    has it; no naga WebGL path), since the workspace takes egui-wgpu without default features and egui-wgpu
    (0.36) did not compile on the web without a backend. With `--features webgl` the shader runs on WebGL2 too (GPU-9); a glow
    bundle uses `--no-default-features` and the CPU painter.
  - Gate: `just check-wasm` clippies `ve_backdrop` twice (`--no-default-features`, `--features wgpu`);
    `ve_backdrop/clippy.toml` has the web crates' disallowed-methods list; the native-only `wallpaper` and `hyprland`
    modules and the kittests carry an allow.
  - Still: the drift (`Settings::fps`) is the only steady repaint; ripples and fades ask for a repaint a 60th of a
    second ahead while they run. `Settings::still()` turns all three off (no drift, no ripples, a frame's light jumps);
    light comes from frames and the pointer lens only. `paint`, `fill` and `paint_background` return whether they asked
    egui for a repaint; `Backdrop::repaint_after` says when.
  - CPU painter cost (`cargo run --release -p ve_backdrop --example backdrop_bench`: one egui shape per mark, 12 lit
    frames and the pointer, mean of 200 frames, release, Ryzen AI 9 HX 370; ranges for 1 and 2 pixels per point):

    | rect | marks | build | tessellate | vertices | indices |
    |---|---|---|---|---|---|
    | 1400 x 900, dots | 2624 | 0.68 ms | 0.06-0.08 ms | 10 504 | 15 774 |
    | 1920 x 1200, dots | 4840 | 1.48 ms | 0.17 ms | 19 148 | 28 740 |
    | 1400 x 900, squares | 2624 | 0.71 ms | 0.37-0.42 ms | 21 000 | 78 750 |
    | 1920 x 1200, squares | 4840 | 1.54 ms | 0.56-0.66 ms | 38 288 | 143 580 |

  - Tessellation stays under 1 ms, so the marks are not batched into one `Mesh`. The larger cost is the build, sampling
    the field once per mark (`field.rs`), 1.5 ms at 1920 x 1200; wasm is expected to take a few times that. Not measured
    in a browser.
  - Tests: `still_never_asks_for_a_repaint_with_the_pointer_at_rest` (`lib.rs`): with the pointer resting over a lit
    frame at 60 frames a second, 0 repaint requests over 5 s, neither from the backdrop nor in egui's output after
    egui's own pass that follows any input.
  - Refs: dash-egui plan.
- ✅ **BACK-4 notice-ripples**: a widget that needs a look while out of view sends rings across the backdrop from its
  centre, with an arrow on the view's edge.
  - `Notice` (id, rect, `Severity` `Crit` or `Warn`, title) is announced per frame with `notify` (read back with
    `notices`); `Backdrop` picks it up by itself, so an app needs no code. `ve_frame` raises one for every frame with a
    red LED (FRM-16).
  - Rings reuse the click ripples' field math, per ring (`Ring`: width, light, grow, push and colour; mirrored in
    `backdrop.wgsl`; `MAX_RINGS` 8 = `MAX_RIPPLES` 4 click + `MAX_NOTICE_RINGS` 4 notice rings). Red for critical
    (`Colors::crit`), amber for warnings when `Settings::notify_warn` (off by default).
  - A ring starts where it first reaches the view, not at the widget, and ends past the view's farthest corner, so its
    curve shows which way to scroll. A new one comes every `Settings::notify_interval` (6 s) until the widget was seen;
    then the live ones fade within 0.4 s.
  - A round arrow on the view's edge points at the widget (tooltip: title, severity, what a click does). A click on it
    or on a ring (on the bare backdrop, not on a frame) asks the widget's owner to show it (`go_to`, `take_go_to`).
  - Settings (`Settings`, serde): `notify` (off: nothing), `notify_speed`, `notify_interval`, `notify_width`,
    `notify_light`, `notify_warn`; a *Notices* section in the form. `reduced_motion` leaves the arrows only; `still()`
    keeps them (rings repaint only while one is alive; between rings one repaint when the next is due).
  - Both renderers, wasm too (egui's time, no OS clock). The dash's phone layout builds no backdrop, so it shows none.
  - Code: `ve_backdrop/src/notice.rs`.
  - Tests: unit tests in `notice.rs` (ring start, crossing and repeat, fade when seen, settings, click on the crest,
    arrow place, the per-pass store); `field.rs` (`a_notice_ring_tints_marks_in_its_colour`: colour and curvature);
    `tests/notice.rs` (`a_red_ring_crosses_the_view_from_below`, `shader_and_painter_draw_the_ring_alike`,
    `notices_off_draw_nothing`, `reduced_motion_shows_the_arrow_only`, `a_click_on_the_arrow_asks_to_go_there`,
    `a_click_on_the_ring_asks_to_go_there`, snapshot `backdrop_notice_ring`).
  - Limits: checked headless only, in the mesh dashboard app through wgpu; not watched in a live window.

## Phosphor (`PHOS`)

A digital-phosphor scope view made to show what an HDR screen adds (`ve_phosphor`, a hobby side quest).

- ✅ **PHOS-1 hdr-phosphor-scope**: a digital-phosphor scope on the GPU, shown HDR beside SDR on a float surface.
  - `ve_phosphor::Phosphor` keeps the picture on the GPU: a compute shader rasterises the frame's sweeps
    (`Settings::sweeps_per_s`, up to `Settings::MAX_SWEEPS_PER_FRAME`, 65 535 a frame) into atomic hit counts; a second
    pass folds them into a density that fades with the persistence (`d' = d·k + hits`, `k = exp(-dt/τ)`, or infinite)
    and an age (seconds since the last hit); a separable blur blooms what is above the threshold.
  - `PhosphorView` draws it in an egui wgpu paint callback with a log tone map (`level = ln(1+d)/ln(1+full)`, luminance
    from the ghost floor to the side's peak, evenly in stops): HDR | SDR side by side (`Mode::Split`, the buffer at half
    width) or a draggable divider (`Mode::Wipe`), palettes phosphor / temperature / age (`Palette`), a dim dotted
    graticule; `settings_ui` is the form.
  - Scenes (`Scene`): a clock with jitter, ringing, noise and rare runt (1e-5), spike (1e-6) and late edge (1e-4);
    spectrum persistence with a frequency-hopping burst every 3 s, a carrier 90 dB over the floor, a harmonic and a
    spur; an eye diagram with ISI, marginal bits and spikes; streamed sweeps (`push_sweeps`).
  - Code: the tone map and decay maths in `tonemap.rs`, mirrored by `common.wgsl` (change both together); the parameter
    block in `gpu.rs`; shaders `compute.wgsl`, `bloom.wgsl`, `view.wgsl`.
  - Host (`ve_phosphor` binary, feature `host`, default on): `host.rs` drives winit + wgpu + `egui_wgpu::Renderer`
    itself (eframe's surface is always 8-bit) on `Rgba16Float` + `SurfaceColorSpace::ExtendedSrgb`, which holds what
    egui's gamma path writes, so egui is unchanged. A linear-only (scRGB) surface goes through an offscreen float target
    and `paint::Present`; without a float surface it falls back to egui's 8-bit format and says why (`choose`).
  - Headroom from `display_hdr_info` (EDR current, else potential while it ramps up; `--headroom`; `ASSUMED_HEADROOM` 8x
    where the display does not say), read again every 0.5 s. `demo.rs` puts the scope and the controls in `ve_frame`
    frames, the mode in the status line.
  - Headless: `headless.rs` renders PNGs (on `ve_gpu::headless`, `Rgba16Float`) and `--bench` (clock 679k, spectrum
    331k, eye 1.1M waveforms/s on an M1 Max under Asahi Vulkan).
  - Tests: unit tests in `tonemap.rs`, `gpu.rs` (the parameter block; naga validates the WGSL in `the_shaders_compile`),
    `host.rs` (`choose`, `headroom_follows_edr`) and `paint.rs`; `tests/gpu.rs`
    (`hdr_goes_past_white_and_sdr_stays_below_it`, on a real GPU, skipped without one).
  - Limits: the window has not been run on a macOS EDR display; that check is by hand.

## SpaceMouse (`SPM`)

3D mouse input for egui apps through spacenavd, and a pie menu on its buttons (`ve_spacemouse`, README there). Used by
`ve_view3d` and a sibling app's footprint review.

- ✅ **SPM-1 spacenavd-client**: `SpaceMouse` reads spacenavd's socket on a thread of its own, in pure Rust without
  libspnav.
  - Protocol: `/var/run/spnav.sock`, eight `i32`s per event: motion with six axes, button press and release
    (`event.rs`).
  - `poll` drains a channel per frame; `axes` and `held` are the state now; `with_repaint` asks egui for a frame per
    event.
  - Reconnects every `Options::retry` (2 s) and says why it is down with the next step (`Status::Down`); a lost
    connection releases the held buttons and puts the axes at rest.
  - `FakeSpacenavd` (`fake.rs`) serves the same protocol for tests and for running without the device.
  - Code: `client.rs`, `event.rs`, `fake.rs`.
  - Tests: unit tests in `event.rs`; `tests/socket.rs`.
- ✅ **SPM-2 mapping-and-calibration**: a `Mapping` from raw axes to what the content does, derived by a guided calibrate
  step or edited by hand.
  - `Mapping` (serde; shared by every app through SPM-5): a raw axis and sign per `Output`, in what the content does
    (move right / up, grow, tilt forward, spin clockwise, turn clockwise on the screen: SPM-9), the `Convention`, full
    scale, dead zone, speeds, the left and right button numbers; `apply` gives a `Nav` per second.
  - `Convention`: by default the content follows the puck (slide right and the page moves right, push away and it gets
    smaller, rock right and it turns clockwise on the screen); `Convention::Camera` turns every output around.
  - `Calibration` asks for one physical `Motion` at a time (slide right, lift up, push away, tilt, rock, twist; hold
    about 2 s, let go) and each button once, records the events, takes the dominant axis and its sign, and derives the
    mapping from `Motion::drives`. The full scale is 80 % of the median peak. It flags a mixed motion, an axis used
    twice or a too-short hold.
  - `calibration_ui` shows a table of what the page does, with a redo per row and the convention choice; `mapping_ui`
    edits the mapping by hand with live bars.
  - Code: `mapping.rs`, `calibrate.rs`, `settings_ui.rs`.
  - Tests: unit tests in those files; `tests/calibrate.rs`, `tests/convention.rs` (a calibration through the fake
    socket, the derived signs).
- ✅ **SPM-3 pie-menu**: `PieMenu` / `PieState`, a pie menu on the device's buttons with the reference menu's behaviour.
  - A tap fires the button's centre slot; a hold opens a ring at the pointer after 0.25 s (`PieStyle::tap_s`); crossing
    the outer circle or a click fires the slot under the pointer (it flies off).
  - The menu stays open while held, so actions chain (re-armed in the centre); release closes it; both buttons give a
    third ring.
  - Every slot shows its phosphor icon and name; a free or disabled slot says why below the circle.
  - Drawn on the foreground layer with ve_theme tokens, taking the clicks while open; names exposed to AccessKit.
  - Code: `pie.rs`; the `demo` example.
  - Tests: unit tests in `pie.rs`; `ve_demo/tests/it/pie.rs` (kittest with snapshot).
- 💡 **SPM-4 icon-animations**: icons in the pie menu animate once it has been held 1.3 s, as in the reference menu.
  - The reference's animations: a spin, a stretch along the diagonal, scissors that snip, a floppy that flies up.
  - Plan: a `Slot::animation` drawn in `pie.rs`.
- ✅ **SPM-5 one-settings-file**: one `spacemouse.toml` for every app, found as Cargo finds its config, and one settings
  panel apps embed.
  - Lookup (`Config`, `config.rs`): `.config/spacemouse.toml` in the current folder and each parent, then
    `$XDG_CONFIG_HOME` / `~/.config/spacemouse.toml` (read once when the walk met it); merged per key, the nearest file
    winning (`axes` is one key). A broken file or a wrong type is skipped and said; an unknown key is said.
  - `Config::save` writes into one file the keys it had and those that differ from the farther files and the defaults,
    and reports the keys a nearer file still overrides. `Config::adopt` moves an app's old per-app mapping into the
    user's file once, the file's own keys winning.
  - `SettingsPanel` (`panel.rs`): Calibrate… (`CalibrateSteps::TwoD` / `Full`), the mapping with a *From* column (user,
    the project's folder, default, changed), the two saves of SPM-6, Reload, and the files found with their keys plus
    the places looked at under a fold.
  - Users: ve_demo (one panel for its pages, SPM-12), better_erc_app's footprint review.
  - Limits: no pie slot editor, since no app has one.
  - Tests: unit tests on temp folder trees in `config.rs`; `tests/panel.rs` (kittest).
- ✅ **SPM-6 save-and-leave-guard**: the panel saves to ~/.config or locally, shows what is unsaved, and asks before a
  window with unsaved changes closes.
  - *Save to ~/.config* (the user's file) and *Save locally* (`.config/spacemouse.toml` in the current folder, made when
    missing; `SaveTarget::User`, `SaveTarget::Local`), each off with the reason when nothing changed or no file can be
    named.
  - The tooltip names the file and the keys it will then hold (`Config::plan`, no disk access); the note after saving
    names the file and the keys written (`Saved::line`).
  - The changed keys show as *Unsaved* in the warning colour; a calibration taken is in use and unsaved until saved.
  - `SettingsPanel::leave_guard` holds a window close with unsaved changes and asks: save (then close), *Close without
    saving* or *Stay*. The demos and better_erc_app call it.
  - Code: `panel.rs`, `config.rs`.
  - Tests: `tests/panel.rs` (kittest: both files written on a temp tree, the close question three ways).
- ✅ **SPM-7 pie-names-in-full**: every slot's name in the pie menu shows in full, and no slice covers a neighbour's
  name.
  - The fills are drawn first and the names over them.
  - Every name is fitted into its slot: one text size for the ring and one for the centre, from the style's down to
    `MIN_SIZE` (SPM-8), with a wrap width that breaks no word, checked row by row against the slice. Where even the
    smallest size does not fit, the centre and then the ring grow (up to twice the style's), and the larger radii are
    the ones hit-tested (`PieState::radii`).
  - The fit is cached in egui's memory until a name or the style changes.
  - Code: `pie.rs` (`fit_with`, `inside_slice`, `inside_half`).
  - Tests: `ve_demo/tests/it/pie.rs` (`long_names_show_in_full`: better_erc-like names on ten slices, each inside its slice, none
    overlapping, snapshot).
- ✅ **SPM-8 compact-pie**: the pie menu is compact like the reference: a smaller ring, smaller text and icons, names in
  at most two rows.
  - `PieStyle` defaults: ring 150, centre 52; text 12 (centre 11) down to `MIN_SIZE` 10; icons 20 (centre 16); the icon
    over the name.
  - Each name takes at most `PieStyle::max_lines` rows (2; the narrow centre halves one more), and a slice's name may
    move out or in along its slice (five places) to where it fits.
  - The ring still grows when nothing fits, so every name shows in full; better_erc's names take a ring of 178.
  - Code: `pie.rs` (`fit_with`, `fit_width`).
  - Tests: `ve_demo/tests/it/pie.rs` (`long_names_show_in_full`: at most two rows and a ring of at most 190).
- ✅ **SPM-9 rotation-on-screen-axes**: the three rotation outputs are the screen's axes, so rock and twist turn 3D views
  the way the prompts say.
  - In the frame the puck is read in (x right, y up, z towards the viewer): `TiltForward` about x (rx), `SpinClockwise`
    about y (twist), `TurnClockwise` about z (rock); `Motion::drives` maps rock to `TurnClockwise` and twist to
    `SpinClockwise`.
  - `ve_view3d::nav_turn` is the one rotation every 3D consumer takes.
  - The calibrate step's table and prompts say what the content does in full (its right side going down / coming towards
    you).
  - Code: `mapping.rs`, `calibrate.rs`, `ve_view3d/src/camera.rs`.
  - Tests: `ve_view3d/tests/puck_calibration.rs` (a real device's calibration through the fake socket into the camera,
    each motion turning the cube as its prompt said); `tests/convention.rs`.
- ✅ **SPM-10 flat-page-turns-with-twist**: flat content turns with the twist and ignores rock and tilt.
  - `Nav::turn_flat` is the turn of a page lying on the desk under the puck, clockwise on the screen; 3D views keep
    all of `Nav::rotate` (SPM-9).
  - The demo's canvas takes it.
  - Code: `mapping.rs`, `ve_demo/src/pages/spacemouse/mod.rs`.
  - Tests: `tests/convention.rs`.
- ✅ **SPM-12 one-settings-widget**: ve_demo has one SpaceMouse client and one settings panel, shared by its pages.
  - The SpaceMouse page shows the panel; the 3D view page shows the status and a link to that page. Both navigate with
    the mapping in use, unsaved changes included.
  - The app runs the calibration window and the question on closing once per frame, whichever page shows.
  - Started when the first of the two pages is made.
  - Code: `ve_demo/src/pages/puck.rs` (`Puck`), `Start::puck`, `Page::take_link`.
  - Tests: `ve_demo/tests/it/spacemouse.rs` (the app against a fake spacenavd).

## 3D view (`V3D`)

A 3D view of meshes for egui apps (`ve_view3d`, README there). It knows meshes, not CAD files. First user: a sibling
app's footprint review, which shows STEP models and measures their faces.

- ✅ **V3D-1 3d-view-widget**: `View3d` shows meshes, edges and labelled marks with an orbit camera, picking and the
  SpaceMouse.
  - Scene: a `Scene` of `Mesh`es (triangles grouped into faces with ids and colours), `LineSet`s (edges as polylines
    with ids) and overlay `Mark`s (points and segments with labels, drawn over the model by egui's painter).
  - Rendering: offscreen into a texture of its own with depth and 4x MSAA through egui_wgpu's render state
    (`register_native_texture`), shown as an egui image; a frame renders only when the camera, size, hover, selection or
    scene changed. `Rgba8Unorm` target with sRGB encoding in the shader.
  - Look: faces two-sided, lit by a headlight with a faint specular and a soft light from above; edges are
    screen-space quads of a fixed width in points, pulled toward the eye, clipped at the near plane.
  - `Camera` (serde): turntable orbit, pan that follows the pointer, zoom about the point under the pointer, fit, top /
    bottom / front / back / left / right / iso, perspective or orthographic, clip planes from the scene's bounds; the
    SpaceMouse's `Nav` on all six axes (`View3d::navigate`).
  - `Picker`: a ray against the triangles, a BVH past 10,000 triangles (`Picker::BVH_THRESHOLD`), edges within a
    tolerance that no face hides; a `Pick` names mesh, face, triangle, edge and point. Hover and selection (click,
    ctrl+click, up to 16 highlighted), double-click centres on a point, the view menu on right-click (`menu_ui`), a note
    in the view without wgpu (`View3d::without_gpu`).
  - Code: `ve_view3d/src/` (`camera.rs`, `pick.rs`, `scene.rs`, `shapes/`, `gpu/`, `view.rs`); ve_demo's
    3D view page (board, chip, capacitor, ball, two-click measure, a 176,000-triangle ball).
  - Tests: unit tests in `camera.rs`, `pick.rs`, `shapes/`; `ve_view3d/tests/render.rs` (kittest on a real GPU,
    `snapshot_of_the_iso_view`); `tests/puck_calibration.rs` (a calibration through a fake spacenavd turns the view as
    its prompts said, SPM-9).
  - Not checked with a real SpaceMouse. On the web: V3D-9.
  - `View3d::moved` takes the view to another window: the texture changes renderers, buffers and pipelines stay. Tests:
    `ve_view3d/tests/windows.rs`.
- ✅ **V3D-2 measure-dx-dy-dz**: between two picks, the offset along X, Y and Z, the distance, and what the two faces
  say.
  - `Measurement::between(a, b, scene)` gives the signed offsets, the distance and a `Relation`.
  - `Relation`: two parallel flat faces (normals within 0.5°) give their gap along the normal; two points on one
    cylindrical face (all normals square to one axis) give its diameter from the picks' blended normals; a sphere or an
    edge pick gives none.
  - `line` writes it as the footprint review's ruler does (`12.345 mm · dx … · dy … · dz …`), `relation_line` the
    relation, `label` the segment mark's text.
  - Code: `ve_view3d/src/measure.rs`; ve_demo's 3D view page shows dX, dY, dZ, the distance and the relation.
  - Tests: `measure.rs` (`delta_and_distance_are_signed_in_the_models_axes`,
    `top_and_bottom_of_a_board_are_parallel_faces`, `two_points_on_a_cylinder_give_its_diameter`,
    `a_sphere_is_no_cylinder`).
- ✅ **V3D-3 snap-to-side**: a turn that lets go finishes, eased, onto the nearest of the 24 axis-aligned orientations.
  - `axis_rotations` (the 24 signed-permutation rotations), `nearest_axis_rotation` (the smallest turn, on the
    quaternion's side for a short slerp), `angle_to_nearest`, `SnapAnim` (ease-out slerp over `SnapSettings::duration`,
    0.25 s, landing exactly on the side), `Release` (a turn let go), `SnapSettings::ui`.
  - `View3d::snap` (off by default; a checkbox and the time in the view menu): a SpaceMouse turn or an orbit drag that
    lets go snaps; Alt held at release keeps the free angle; a pan or a zoom never snaps.
  - `View3d::paint_overlay` renders the scene through the camera into a rectangle with a tint and no input (a layer over
    a drawing); `View3d::render_offscreen` renders it without showing it and hands over the egui texture and the wgpu
    view (for an app's blend pass); `Camera::set_ortho_scale` and `points_per_unit` fix the scale.
  - Code: `ve_view3d/src/snap.rs`, `view.rs`.
  - Tests: `snap.rs` (the 24, the nearest from given rotations, the easing, the release); `tests/snap.rs` (kittest: puck
    release, drag release, Alt, off); `tests/render.rs` (`the_overlay_draws_at_its_scale`: 20 points per unit on a real
    GPU).
  - Refs: first user better_erc_app's model over the page (P2503).
- ✅ **V3D-4 xray-hidden-edges**: X-ray fades the faces and draws the edges behind them thinner, solid or dashed.
  - `View3d::xray` (off by default; a checkbox in the view menu and `xray_ui`) fades the faces to
    `View3dStyle::xray_opacity` (0.25) over a depth prepass (premultiplied alpha, only the nearest surface).
  - Hidden edges: a reversed depth test, thinner (`View3dStyle::hidden_width`, 0.6), solid or dashed
    (`HiddenEdges::Thin`, `Dashed` by default); visible edges stay as they are.
  - A hidden edge picks in X-ray (`Picker::pick_through`). Works in `show`, `paint_overlay` and `render_offscreen`.
  - Code: `gpu/pipelines.rs` (the depth, faded and hidden-edge pipelines), `gpu/view3d.wgsl` (`vs_edge_hidden`,
    `fs_edge_hidden`), `view.rs`.
  - Tests: `pick.rs` (`a_visible_edge_wins_and_a_hidden_one_does_not`: a hidden edge picks through), `tests/render.rs`
    (`xray_shows_the_edges_behind_the_faces`: faded faces, a solid thin and a dashed hidden edge, visible edges
    unchanged, a hidden edge hovered).
  - Refs: first user better_erc_app's 3D view and model over the page (P2503).
- ✅ **V3D-5 ortho-or-perspective**: orthographic or perspective projection, with the vertical field of view a setting.
  - `View3d::projection_ui` (and `projection_ui` for a camera kept outside a view) switches the projection and sets the
    field of view (`Camera::FOV_MIN` 5° to `FOV_MAX` 120°), off in orthographic with the reason; the view menu shows it.
  - `Camera::set_fov_y` keeps the scale at the target, so only the depth looks different; `Camera::set_scale` fixes the
    scale at the target and keeps the projection (in perspective it holds only on the target's plane);
    `Camera::magnification` says how much larger a nearer point looks.
  - Tests: `camera.rs` (`the_scale_at_the_target_holds`), `tests/projection.rs` (`the_switch_and_the_field_of_view`).
  - Refs: first user better_erc_app's 3D view and model over the page (P2503).
- ✅ **V3D-6 moving-parts**: a view shows the meshes and line sets of its scene as `Part`s that move without an upload.
  - `Part`: a mesh, a line set or both, with place, turn, scale, tint and opacity; `View3d::parts` is set every frame.
    `None` shows the scene at rest, pixel for pixel as before.
  - The GPU gets 72 bytes for each mesh or line set of a part (instance attributes) and one draw for each mesh and set;
    `View3d::stats` counts uploads, bytes, passes and draws.
  - See-through parts come after the solid ones, with a depth pass before them: they show what is behind them, not
    their own inside and not each other.
  - Hover, selection (`View3d::selected_parts`) and measuring work on moved parts: `Pick::part`, `Picker::ray_parts`,
    `Measurement::between_parts`. A guide (`Part::as_guide`) is neither picked nor fitted to.
  - `Model` shares a scene's upload between views and windows of one graphics device.
  - Code: `part.rs`, `model.rs`, `gpu/` (`list.rs`: instances and draws, `uploaded.rs`), `pick.rs`.
  - Tests: `tests/parts.rs` (`sixty_four_parts_move_without_an_upload`, `two_windows_share_one_upload`), `pick.rs`
    (`a_moved_part_picks_like_a_moved_mesh`), `tests/render.rs` (`snapshot_of_the_parts`); ve_demo's Moving parts page.
  - Measured by `cargo bench -p ve_view3d_benchmarks` for 64 parts at 1280 x 720: 0.11 ms of CPU, done after 0.36 ms on
    a GTX 1080 Ti, 27 ms on llvmpipe.
- ✅ **V3D-7 cell-pages**: `Cells` draws one model in many poses into a page of small pictures, in one pass.
  - A `CellPage` is a texture of 1024 x 1024 pixels: 64 cells of 128. Each `Cell` has a turn, a tint and an opacity; the
    cells not drawn keep their pictures. `CellPage::texture_in` shows it in any window of the device.
  - The sphere around the model fits the cell, so no turn takes it out; `CellLook::camera_for` is the camera of a view
    that shows the same.
  - Drawing takes 38 MB of targets, shared by all pages; `Cells::trim` lets them go.
  - Code: `gpu/cells.rs`.
  - Tests: `tests/cells.rs` (`sixty_four_poses_draw_in_one_pass_and_none_leaves_its_cell`,
    `a_cell_shows_what_a_view_of_its_pose_shows`).
  - Measured for 64 cells: 0.28 ms of CPU, done after 0.73 ms on a GTX 1080 Ti, 59 ms on llvmpipe.
- ✅ **V3D-8 guides-and-orientation-model**: a grid, axes, straight and curved arrows, and a model that shows its turn.
  - `shapes::grid`, `axes` (X red, Y green, Z blue), `arrow`, `curved_arrow`; `Part::arrow` stretches one shaft and one
    head between two points without an upload.
  - `shapes::orientation`: a flat body, a long white nose (+X), a fin (+Z), left orange (+Y), right violet, with axes.
  - Code: `shapes/guides.rs`, `shapes/orientation.rs`. Tests: there, and the snapshots `parts` and `cells`.
- ✅ **V3D-9 3d-view-on-the-web**: ve_view3d builds for wasm32 and draws on WebGL2 (feature `webgl`) as it does natively.
  - No storage buffer, no first instance, 11 of 16 attributes; `tests/webgl2.rs` translates the shader to GLSL ES 3.0,
    `tests/parts.rs` and `tests/cells.rs` run within WebGL2's limits. `just check-wasm` lints the crate.
  - `ve_view3d_web` is the check: a page and a runner that compares its pictures with the native ones
    (`just view3d-web`). It needs chromium, and firefox with sway: Firefox has no WebGL without a display.
  - Checked on 31 Dec 2026 on software renderers: Firefox 162 differs in 4 pixels at most, Chromium 159 in 0.3 to 2.6 %
    of the pixels, all of them along outlines. Not checked on a real GPU in a browser, nor on WebGPU.
  - ve_view3d adds 107 KB (brotli) to an egui page (`just view3d-web-size`).

## GPU building blocks (`GPU`)

wgpu building blocks for egui widgets that draw more than egui's shapes carry cheaply (`ve_gpu`, README there). Generic:
no app's types. First user: eventfull's lanes (event glyphs, series envelopes). ve_backdrop (`Target`), ve_view3d
(`GrowBuffer` for the scene) and ve_phosphor (`GrowBuffer` for streamed sweeps, the headless harness) are on it.

- ✅ **GPU-1 paint-callback-plumbing**: what any wgpu paint callback in egui needs: target, screen uniform, buffers, a
  retained callback.
  - `Target`: egui's pass (format, multisampling, depth); colour target with egui's blend.
  - `ScreenUniform` and `COMMON_WGSL`: points to pixels at the frame's pixels per point, egui's colours, rounding and
    box-filter coverage, linear output on sRGB targets.
  - `GrowBuffer` grows to a power of two and is reused; `RetainedCallback` is one callback handed to egui each frame for
    a reference count.
  - `install`, `install_with`, `install_in` put the pipelines into egui_wgpu's callback resources (`is_installed`);
    `frame_stats` reads what the last frame drew and uploaded (`FrameStats`).
  - Code: `ve_gpu/src/plumbing/`, `renderer.rs`.
- ✅ **GPU-2 shape-batch**: `Batch` draws instanced shapes in the order added through one paint callback, antialiased in
  the shader.
  - Shapes: rects with corner radius and an inner stroke (`RectStyle`), segments with width and dashes (`LineStyle`,
    `Dash`), diamonds with fill and stroke, hatching with width, period, slant and an anchor that keeps it in phase with
    the caller's axis (`Hatch`).
  - Rects and axis-aligned segments round to pixels as egui's tessellator does (`snap`). Per-batch clip within the
    painter's (`set_clip`).
  - All batches of a frame go up in one write per buffer; a warm frame allocates nothing in ve_gpu's code (feature
    `alloc-count`, `FrameStats::allocations`).
  - Shaders stay within wgpu's downlevel WebGL2 limits: no storage buffers.
  - Code: `ve_gpu/src/batch/`, `shaders/shapes.wgsl`.
  - Tests: `ve_gpu/tests/it/render.rs` (pixels, clip, order, 2 pixels a point, one upload per frame, the software
    adapter, `every_scene_draws_within_webgl2_limits`), `tests/it/shaders.rs` (naga GLSL ES 3.0, no storage buffers),
    `tests/it/snapshots.rs` (each primitive in both themes and at 2 pixels a point),
    `ve_gpu_benchmarks/tests/it/main.rs` (`a_warm_frame_allocates_nothing`).
  - A batch may move to another window: it keeps its place per renderer (`Shared::spots` in `ve_gpu/src/batch/mod.rs`).
    Each window with a renderer of its own needs `ve_gpu::install`. Tests: `ve_gpu/tests/it/windows.rs`.
- ✅ **GPU-3 range-columns**: `Batch::columns` draws a run of `Column`s, each a value's lowest, highest and mean, as
  band, edges and mean line.
  - `Column` (`along`, `min`, `max`, `mean`) mapped by `ColumnStyle`: a linear value map (`value_lo`, `value_hi` onto
    `across_lo`, `across_hi`), clip, colours.
  - The band covers whole pixels from lowest to highest, at least a pixel high; columns of one pixel fold into one.
  - The two edges are egui strokes of their width (GPU-7), mitred at joins; then the mean line. Each part is drawn only
    when its colour is not transparent.
  - Code: `ve_gpu/src/batch/columns.rs`, `shaders/columns.wgsl`.
  - Tests: `tests/it/render.rs` (`a_band_spans_the_mapped_values_in_whole_pixels`, `edges_and_mean_follow_the_columns`).
- ✅ **GPU-4 headless-harness**: renders egui frames with ve_gpu offscreen, reads the pixels back and times each step.
  - `headless::Headless` picks an adapter (`AdapterPick`: `Gpu`, `Software`, `Any`) and renders through egui's renderer
    with ve_gpu installed; `read` gives a `ColorImage`.
  - `FrameTimes`: `ui`, `tessellate`, `prepare`, `encode`, `wall`, and `gpu` from timestamps where the adapter has them.
  - `HeadlessOptions`: `webgl2_limits` holds the device to WebGL2's limits; `format` picks another target format
    (`Rgba16Float`), read back with `read_f32`.
  - Native only. Code: `ve_gpu/src/headless.rs`.
  - Tests: `tests/it/render.rs` (`a_float_target_reads_back_values_past_white`).
  - `Headless::another_window`: a second egui renderer on the same device, for tests of moves between windows.
- ✅ **GPU-5 columns-down-y**: a column run along y with values across x, for timelines with time down.
  - `ColumnStyle::axis` (`Axis::X`, `Axis::Y`); values across it (`ColumnStyle::across_lo`, `across_hi`), position along
    it `Column::along`.
  - Band, edges and mean are turned in `columns.wgsl` (`place`).
  - Tests: `tests/it/render.rs` (`a_band_down_y_spans_the_mapped_values_across_x`,
    `edges_and_mean_follow_columns_down_y`).
- ✅ **GPU-6 gradient-rect**: `Batch::gradient` fills a rect from one colour to another along x or y.
  - Antialiased, corners on whole pixels (`KIND_GRADIENT` in `shapes.wgsl`).
  - Tests: `tests/it/render.rs` (`a_gradient_runs_from_its_start_colour_to_its_end_colour`).
- ✅ **GPU-7 column-edge-width**: column edges drawn at a stroke's width in points, as egui strokes an open line.
  - `ColumnStyle::edge` is a `Stroke`, drawn as egui's `stroke_path` draws an open line.
  - Wider than 0.9 pixels: a core a pixel narrower than the line, a pixel of fade either side and past each end.
    Thinner: a ridge of the colour times the width in pixels, without ends.
  - A column run keeps its look at 2 pixels a point (eventfull TL-96).
  - Code: `columns.wgsl` (`edge`: three rings of four vertices, sixteen triangles a piece).
  - Tests: `tests/it/render.rs` (`edges_one_point_wide_match_egui_at_two_pixels_a_point`, `thick_edges_match_egui`,
    `thin_edges_match_egui`, `hairline_edges_match_egui`: 1 point at 2 pixels a point, 2.5 points, 0.3 points and the
    hairline, pixel for pixel against egui's painter).
- ✅ **GPU-8 moved-paint**: `Batch::paint_moved` draws a batch's picture moved by an offset, its clips moved with it.
  - Every paint of a frame draws the one upload of the batch: a picture in two places costs its draws twice, not its
    instances (eventfull TL-197, a sweep's two parts).
  - The offset is whole pixels, so the picture moves unchanged; the painter's clip cuts each paint.
  - Code: `batch/mod.rs`, `renderer.rs` (the moves buffer, slot 0 all zero), `moved_px` in `shapes.wgsl` and `columns.wgsl`.
  - Tests: `tests/it/render.rs` (`a_moved_paint_draws_the_same_picture_elsewhere_from_one_upload`,
    `a_moved_paint_moves_columns_and_the_painter_s_clip_cuts_it`, `a_moved_paint_moves_by_whole_pixels`).
- 🚧 **GPU-9 web-backend-choice**: one web bundle with WebGPU and WebGL2; the page, a setting or `?renderer=` picks.
  - Feature `webgl` of `ve_gpu` and `ve_backdrop` adds wgpu's WebGL2 backend; without it a bundle holds WebGPU alone.
  - `web::Choice` (`Auto`, `WebGpu`, `WebGl`; `from_query`, `from_word`), `web::configuration` for eframe's
    `WebOptions::wgpu_options`, `web::in_use` for the name of the backend that runs.
  - `Auto`: WebGPU on a secure page with an adapter, else WebGL2. A forced backend that is missing fails the start.
  - The device asks for textures up to 8192 pixels a side, less where the adapter has less.
  - Code: `ve_gpu/src/web.rs`. Tests: its unit tests; `tests/it/shaders.rs` translates ve_backdrop's shader to WebGL2;
    `just check-wasm` checks both bundles.
  - Left: `ve_demo` has no web build that shows the backend in use.

## App chrome (`CHR`)

The application chrome every app shares: top bar, side panels, bottom bar, menus, command palette, keyboard. Pieces K1
to K13 of the chrome design; the parts sit in `ve_basics`, `ve_theme`, `ve_dash`, `ve_update`, `ve_shell` and `ve_app`.

- ✅ **CHR-1 action-registry-keymap**: actions declared where they live, a TOML keymap, and dispatch of chords, menus and
  clipboard keys.
  - `Action` (id, title, menu group, icon, default chords, order, help, scope, mnemonic, repeat, toggle, destructive) is
    built with `const` builders and registered with `inventory::submit!` (re-exported); `Actions::from_registry`,
    `from_list`, `ids` for a test of the registered set, `menu_order` (`DEFAULT_MENU_ORDER`).
  - Declaration problems are reported, never a panic (`problems`, `warnings`): bad or repeated ids (the first by file
    and line kept), bad groups, mnemonics, chords taken or unparsable, Enter on a destructive action, a global
    Alt+letter that opens a menu (`menu_mnemonic`), chords a text field keeps.
  - State and dispatch: `set_enabled(id, Err(reason))` (refused with `Refused::Disabled`), `set_checked`, `set_scopes`;
    `handle_input(ctx)` takes bound presses and the platform's Copy, Cut and Paste (at most `PASTED_BYTES_MAX`, else
    `Refused::PasteTooLarge`) and runs `on` handlers or queues `Fired` for `take_fired` (at most `FIRED_MAX`, drops
    counted); `trigger` for menus and buttons.
  - `Focus` (recorded before egui handles the frame's input, `attach`) leaves typing, editing chords and clipboard keys
    to a text field, Enter, Space, Escape, Tab and arrows to a focused widget or popup, and most keys to a widget with a
    grab (CHR-69). Scoped chords win inside their scope.
  - A chord with Shift on a digit or a symbol is found by the key's place too: Ctrl+Shift+1 is Ctrl+! on a US keyboard.
  - `Chord` parses `Ctrl+Shift+S` in any case, `Ctrl` being the platform's command key (`Platform`, `of_press`,
    `label`); one key per chord, no sequences.
  - Keymap: `apply_keymap(text, file)` (problems with file and line, the rest applies; sizes bounded by
    `KEYMAP_BYTES_MAX`, `KEYMAP_ENTRIES_MAX`, `KEYMAP_PROBLEMS_MAX`); `rebind` and `reset_keys` refuse to take another
    action's chord; `save_keymap(current)` patches the file as it is on disk, keeping comments, order and unknown ids
    (`KeymapSaveError::Changed`, `Unreadable`); `keymap_text`.
  - Lookups: `find(query, limit)` (fuzzy by title and id, matched characters for marking), `menu_tree`, `by_chord`,
    `by_chord_in`, `bound_to`, `get`, `iter`.
  - Code: `ve_basics/src/actions/`. Tests: `ve_basics/src/actions/tests/` (`chords.rs`, `declare.rs`, `dispatch.rs`,
    `focus.rs`, `keymap.rs`, `lookup.rs`, `save.rs`).
- ✅ **CHR-69 key-grab**: a focused widget gets its keys before the app's actions, as a terminal needs it.
  - `KeyGrab::declare(&response)` each frame: while the widget has the focus it keeps every chord but Ctrl+Shift ones
    (on macOS: but Command ones), and of those the ones named in `KeyGrab::new`.
  - An action bound to Ctrl+X only is reached there with Ctrl+Shift+X, when neither an action nor the widget has that
    chord. The shortcut shown beside the action stays the same.
  - The grab ends with the declaration, and while a popup, a menu, the palette or a dialog is open (`is_covered`).
  - A release and the repeats of a key go where its press went, also when the focus moves meanwhile;
    `Actions::take_held_keys` hands the keys that are down to a new registry.
  - `is_grabbed(ctx, chord)` is for code that reads keys without an action: the top bar's F10 and Alt+letter, the side
    panels' Ctrl+B. egui's own Ctrl+Q does not close the window either.
  - Left: on Windows Ctrl+Shift+Delete arrives as a cut, so it can reach an action bound to Ctrl+X.
  - Code: `ve_basics/src/actions/` (`grab.rs`, `held.rs`, `input.rs`). Tests: `ve_basics/src/actions/tests/grab.rs`,
    `ve_theme/tests/props/panel_keyboard.rs`, `ve_demo/tests/it/tiles.rs`.
- ✅ **CHR-64 owner-band**: each tile's tab or header carries a band in its owner's colour while tiles of more than one
  owner (project, session) are open; with one owner, none.
  - A widget names its owner with `Widget::owner` (per instance, so two projects' widgets of one type differ), an
    app view with `Views::owner(key)`: `ve_frame::Owner` (key, name, optional colour). Asked every frame.
  - Colour: the owner's own, else `ve_theme::Palette::owner(turn)`, the categorical colours in turn. An owner keeps
    its turn while it has tiles open; a freed turn goes to the next new owner.
  - The band runs along the tab's top edge (a floating or alone frame's header: `WidgetFrame::band`); the tab's
    tooltip names the owner. `Shell::owner_band` gives the colour for the app's own lists.
  - The ve_demo tiles page: each widget picks project Alpha or Beta.
  - Code: `ve_app/src/owners.rs`, `ve_app/src/tab.rs`, `ve_frame/src/band.rs`. Tests: `ve_app/src/owners.rs`,
    `ve_app/tests/ui/owners.rs` (rendered band pixels), `ve_demo/tests/it/shell.rs`
    (`the_tiles_page_bands_the_tabs_of_two_projects`).
- ✅ **CHR-65 shell-arrangement**: an app takes the shell's arrangement and applies one in place, such as a project's
  own layout.
  - `Shell::arrangement()`: every page's widgets with seeds and frame state and their tile trees, as JSON, without
    the chrome (theme, panels, bars) and without a scope. `Shell::arrange(value)` replaces the widgets and tiles,
    reseated to its own scope and initialised; the chrome, messages and jobs stay.
  - Refused, changing nothing: another layout version or an unreadable shape (`ArrangementError`).
  - Code: `ve_app/src/lib.rs`, `ve_app/src/state.rs`. Tests: `ve_app/tests/ui/arrange.rs`.
- ✅ **CHR-66 arrange-beside**: an app keeps one owner's part of the arrangement and adds it beside the open
  widgets, such as a project that restores its own tabs and windows beside other projects'.
  - A tab is a child of the root tabs container of a page's grid or of an extra OS window's grid; a root that is
    no tabs container is one tab; a floating widget, or one alone in its OS window, is a tab of its own.
    `keep(widget, tab)` gets the widget and all widgets of its tab.
  - `Shell::arrangement_of(owner, keep)`: one owner's layout (WID-20) cut to the widgets kept, without its key. Splits
    keep their shares, emptied containers and tabs go, extra OS windows keep only what is left, pages left empty are
    not in it. Reads only.
  - `Shell::arrange_beside(owner, value)`: a page the owner has no layout of takes the arrangement's as it is, splits
    included; on a page it has, the tabs and extra OS windows are added to those open. Open widgets stay the same
    instances with their state, slots and OS windows; added ones get fresh slot and OS window numbers and are the only
    ones initialised. A root split becomes the first tab of a tabs container until the page is drawn (WID-18); the
    added tab active in the arrangement is active, else the first added. An app view open on the page already is not
    added again (views are one of each). An error changes nothing.
  - `Shell::retain(keep)`: closes the widgets not kept, without asking (a busy widget too, unless kept).
  - Code: `ve_app/src/arrange.rs`, `ve_app/src/lib.rs`. Tests: `ve_app/src/arrange.rs`,
    `ve_app/tests/ui/arrange.rs`.
- ✅ **CHR-62 panels-shown**: the app picks how much of each side panel a fresh layout shows: open, rail or hidden.
  - `ShellOptions::panels_shown(left, right)` (also on `ve_app::ShellOptions`), both open by default. A saved layout
    keeps its own panels.
  - Code: `ve_shell/src/state.rs` (`State::new`). Tests: `ve_shell/tests/it/storage.rs`
    (`a_fresh_layout_shows_the_panels_as_the_options_say`, `a_saved_layout_keeps_its_panels_over_the_options`).
- ✅ **CHR-60 badge-extra**: another crate adds to the top bar's build badge, such as an updater's state.
  - `TopBar::badge_extra(BadgeExtra)`: `channel` is in the badge's hover and on its card; `mark` puts an
    info dot before the version, its meaning first in the badge's hover; `beside(width, add)` draws a part right of
    the badge; `menu(add)` comes first in the app menu the badge opens.
  - The ladder counts the mark and the part with the badge. Folded, the part is an item of the menu
    button's menu under the extra's label, and the head stays first in the About submenu.
  - The badge itself shows the version only, and "debug" after it on a debug build; commit, channel, date and
    profile are in the hover and on the card a click opens.
  - `ve_basics::AppMenu::status`, `channel` and `attach_with` carry the hover line, the channel and the menu head.
  - `ve_shell::Slots::badge` passes it to the shell's top bar.
  - `ve_update::UpdateBadge` fills it with the updates: the channel the check reads (`Updates::channel`);
    the mark and "New version VERSION installed" once a newer release is installed; beside the badge only
    what asks for attention (`RESTART`, the download's progress, `DOWNLOAD`, "Update failed" with the reason on
    hover, a switch at work, a problem, the crash notice, Restart's question while `busy`), its width that of the
    last frame up to 480 points; the menu head is `CHECK`, the last check and the kept releases with `SWITCH`.
  - Code: `ve_theme/src/topbar/badge.rs`, `parts.rs`; `ve_update/src/badge.rs`. Tests:
    `ve_theme/tests/ui/badge_extra.rs` (snapshots `badge_extra_*`), `ve_update/tests/it/badge.rs` (snapshots
    `update_badge_*`: current, newer, confirm, available, downloading, failed, menu), `ve_shell/tests/it/badge.rs`.
- ✅ **CHR-59 tab-rename**: a document tab's name is edited in place.
  - `DocTab::renamable(max_chars)`: a double-click on the tab, or F2 on the focused one, turns the name into a text
    field with the name selected; Enter or leaving the field keeps it, Escape drops it. `DocTab::rename_off(why)`
    offers it off: the tab's tooltip says why.
  - `DocTabsOutput::rename` holds a `DocRename { document, name }` for a kept, trimmed, non-empty, changed name; the app
    renames.
  - Code: `ve_theme/src/topbar/tabs.rs`. Tests: `ve_theme/tests/ui/doc_tabs.rs`, snapshot `doc_tabs_renaming`.
- ✅ **CHR-54 dynamic-menu-entries**: a submenu whose entries the app gives at run time, such as File > Recent.
  - `Actions::set_dynamic(DynamicMenu)` each frame (`clear_dynamic`, `dynamic`): `DynamicMenu::new(id, "File/Recent")`
    with `order`, `when_empty(label, reason)` and `entries` (at most `DYNAMIC_ENTRIES_MAX`, shown as given);
    `DynamicEntry::new(key, label)` with `mark` (badge), `tooltip`, `disabled_because`.
  - A pick queues `Fired { id: menu id, key: Some(entry key), source: Menu }` for `take_fired`
    (`Actions::trigger_entry`, refused when unknown or disabled). `MenuItem::Dynamic(id)` marks its place in `menu_tree`.
  - The top bar draws it in the menu row and the folded menu button's menu, keyboard as any entry; an empty list is one
    disabled entry with its reason.
  - Not yet: the command palette lists no dynamic entries; an app adds its own `Group` there (`TODO(CHR-54)`).
  - Code: `ve_basics/src/actions/dynamic.rs`, `ve_theme/src/topbar/menus.rs`. Tests: `ve_basics/src/actions/tests/dynamic.rs`;
    `ve_theme/tests/ui/dynamic_menu.rs` (snapshots `dynamic_menu_{dark,light}`). Guide: `egui_app_skill/references/ui-guide.md`.
- ✅ **CHR-2 perforated-light**: `ve_theme::PerforatedLight`, a status light drawn as a square of holes lit from behind,
  crisp at any scale.
  - `new(color)`, `tone(tone, tokens)`, `lit`, `holes` (1 to `HOLES_MAX`, 16; `HOLES_DEFAULT` 3; from 4 holes a disc).
  - Hole and gap (`Tokens::perforation`, 1 pt each) round to whole pixels; the corner snaps to a pixel; one untextured
    mesh of axis-aligned quads.
  - Glow (`Perforation::glow`, 0.14 dark, 0.10 light) fills only the metal between two lit holes; unlit holes are
    `line_strong`; holes of 3 px and more have their corner pixels at 40 %.
  - `LightStyle` (`Perforated`, `Dot`) picks it app-wide (`Tokens::chrome.lights`); the side panel and the bottom bar's
    recording light draw it. `ve_dash::StatusLight` does not.
  - Code: `ve_theme/src/perforation.rs`. Tests: unit tests there (`every_edge_sits_on_the_pixel_grid` at 1x, 1.25x, 2x);
    `ve_theme/tests/ui.rs` (`perforation_snapshots`: `perforation_{dark,light}_{1x,1_25x,2x}`).
- ✅ **CHR-4 chrome-tokens**: the chrome's sizes per density, scrim, debug badge and high-contrast colour sets.
  - `Density` (comfortable, compact) and `Chrome::for_density`: bar, row, panel and control sizes, all on the 4 px grid
    but `text_size`, `wordmark_size`, `toast_max` and `dirty_dot`.
  - `colors.scrim` (black at 50 % dark, 25 % light; under the command palette and the narrow-window drawer);
    `colors.debug: DebugBadge` (text, fill, line) for the debug-build badge, apart from the status ramps.
  - `ve_basics::AppMenu::badge` and `build_info_label` take the badge's text colour per theme (inlined: ve_basics sits
    below ve_theme).
  - `Tokens::high_contrast_dark`, `high_contrast_light`: a black or white ground, AAA text (7:1), lines at 4.5:1.
  - Code: `ve_theme/src/tokens.rs`; the gallery's Palette shows `scrim` and `debug.*`.
  - Tests: `tokens.rs` (`chrome_sizes_are_on_the_4px_grid`, `high_contrast_sets_reach_aaa_text_and_strong_lines`,
    `debug_badge_text_is_legible_on_fill_and_surface`).
- ✅ **CHR-5 bottom-bar**: `ve_dash::BottomBar`, the status bar: items, readouts, a progress strip, jobs, messages and
  controls.
  - Left items (`Item::link`, `recording` / `paused`, `text`, then the bar's messages and jobs); right readouts
    (`Item::readout(id, label, value, chars)`: a right-aligned mono cell `chars` wide, so a value never moves its
    neighbours; `tone` for a frame time over budget).
  - A popover follows its content while it is open, up to the room above the item, then it scrolls
    (`bar/popover.rs`; test `a_popover_grows_and_shrinks_with_its_content`).
  - Progress strip (`ProgressStrip`, S8): a plain line by default, a vernier, or off. The vernier is the plain
    line with a main scale (the ruler) hanging from it, every `space.m`, a long tick every `long_tick_every`, lit
    where done, fixed to the bar. Ahead of the fill only the unlit scale shows (`bar/paint.rs` `ruler`; tests
    `nothing_slides_ahead_of_the_fill`, `vernier_snapshots`). Hovering the strip names each running job with its
    percent (and time left where the fraction and elapsed time make a guess worth showing; `JobView::eta`) — the
    exact percent a reading-tick used to give; in vernier mode a line adds that the bar's context menu switches it
    (`cells::strip_tooltip`; test `hovering_the_strip_lists_jobs_and_how_to_read_it`).
  - `Jobs` / `Job` (any thread, injectable `Clock`; one job shows name, bar and percentage, several fold into "n jobs"
    with time left and Cancel; `BarOutput::progress`) and `Messages` / `Message` (at most `MESSAGES_MAX`, a history
    popover with ages and counts, an action id in `BarOutput::action`).
  - The bar counts only warnings and errors not seen yet: a message is seen once its row was on screen in the open
    list, and it stays in the history. "4 more not seen" under the list scrolls to the next one (`bar/popover.rs`; test
    `a_long_list_counts_what_was_not_on_screen`).
  - `Messages::push` answers a `MessageHandle` that changes or withdraws its message. A `Message::lasting` one, such as a
    question that waits, counts until then, seen or not (test `a_lasting_message_counts_until_it_is_changed`).
  - `Job::uncancellable(reason)`: a job that cannot be stopped shows its progress with no Cancel, `reason` in its
    tooltip instead (CHR-41, tests `an_uncancellable_job_shows_no_cancel`, `uncancellable_keeps_the_reason`).
  - Values and toggles: an item that only shows a value (link, recording, text, readout) has no hover ground and
    reads as a label. An item that opens a popover (messages, jobs, the fold, a choice, a popover item) is its toggle:
    a hover ground, a stronger neutral ground while open, a second click or Escape closes it. An `Item::toggle`
    that is on is turned round (THM-58); no item has a button frame.
  - Controls: `Item::button`, `Item::toggle` (report `BarOutput::clicked`), `Item::choice` (reports
    `BarOutput::chosen`), `Item::popover` (the app's content, `BottomBar::content`; stays open on clicks inside, closes
    on a click outside or Escape; picks, buttons and actions close it themselves), `Item::disabled_because` (muted,
    reachable by Tab, the reason in its tooltip). Only a popover closed from the keyboard gives the focus back to its
    item; a click away leaves no focus ring (`a_click_away_leaves_no_focus_ring`).
  - Collapse ladder: message text, job label, recording size, readouts, then the left items fold into a "⌃ n" item that
    keeps what each can do; items sit below the strip while it shows, centred in the bar otherwise. Context menu on the
    bar and every item (S8, S10).
  - Density from `Tokens::chrome` (S3), lights from `Tokens::chrome.lights` (S29); `BarSettings` (strip, hidden
    readouts) is serde with the `serde` feature; every shape is pixel-aligned quads (`draw.rs`).
  - Code: `ve_dash/src/bar/`; the `bottom_bar` example. Tests: `ve_dash/tests/ui/bar.rs` (widths, overlap, 240 to 1600
    px in both themes and densities, keyboard, jobs, snapshots), `ve_dash/tests/ui/bar_items.rs` (controls,
    `a_value_is_not_a_button`, `an_open_popover_item_carries_the_line`, `a_popover_item_closes_on_a_second_click`,
    snapshots `bar_controls_{dark,light}`, `bar_open_toggle_{dark,light}`), unit tests in `bar/`.
  - Open: the message counts' icons are drawn shapes, not CHR-7 icons; notices and toasts are K6; one Tab stop per item
    until the keyboard regions (K8).
- ✅ **CHR-6 side-panel-rail**: `ve_theme::panel::SidePanel`, a tree panel that collapses to a rail, docks, floats or
  hides.
  - Model, filled each frame from a closure: `Group` (title or `key`), `Row` (children, `Icon`, mono `value`, status
    `light`, `Count` with an unread pill, `selected`, `disabled_because`, `tooltip`); one model in two widths, the list
    and its rail of groups.
  - Header: title, the app's `actions`, the ⋯ menu (dock left or right, float, collapse to rail, hide, reset width).
  - Hidden, it leaves a vertical tab on its edge, or nothing with `restored_from(control)` for a host with its own
    toggle (CHR-17).
    Filter: `/` focuses, matches marked, the rest folds into "Not matching N", Esc clears.
  - Keyboard: ↑ ↓ move, ← → fold, Enter picks, `row_menu` on right click, a disabled row is a Tab stop showing why;
    Ctrl+B to the rail, Ctrl+Shift+B hides (`keys` changes them).
  - Resize on the inner edge: double click resets, Ctrl+Alt+← → step, under `Chrome::side_panel_min` it snaps to the
    rail, at most `Chrome::side_panel_max_share` of the room. A narrow window drops a docked panel to its rail or tab
    without changing the choice.
  - Only rows in sight are laid out; limits `ROWS_MAX`, `GROUPS_MAX`, `FOLDS_MAX`.
  - `SidePanelState` (serde): side, floating, `Shown` (open, rail, hidden), width, folds, view; not the filter. `hide`,
    `unhide`. `PanelSettings`: `PanelForm` (S6), `Follow` (S28), `lights` (S29) over `Tokens::chrome.lights`.
  - `RevealLink`: a click in the tree reveals the row in the view and back (unfold, scroll, a flash for
    `Chrome::flash_secs`, eased, slowed in slow motion), hover lights both; `_at` methods take the caller's clock. `show_ui` holds free content
    instead of rows; `ShellOptions::side_panel` is built on it.
  - The rail draws each icon at `Chrome::rail_icon`, its live area as wide as the top bar's panel switch, in buttons
    that fit it; ink muted at rest, the text colour hovered or picked, as on the switch. An `Icon` is a glyph, an SVG
    icon with colour slots (`Icon::Svg`) or a painter. A row disabled with a reason, or a `View::off(why)`, is drawn
    in the off colour with the reason on its card. `Chrome::rail_width` is the top bar's edge on both sides of a
    bar button, so a rail's icons stand under the panel switch.
  - Code: `ve_theme/src/panel/`; the gallery's *Side panel* page (`PanelGallery`).
  - Tests: unit tests in `panel/model.rs`, `list.rs`, `state.rs`, `reveal.rs`; `ve_theme/tests/props/panel.rs`,
    `panel_edges.rs` (`panel_cost`, ignored), `panel_keyboard.rs`; `ve_app/tests/ui.rs`
    (`side_panel_collapses_hides_and_is_restored`); snapshots `panel_*`, compared only on the renderer that drew them
    (llvmpipe).
- ✅ **CHR-7 chrome-icons**: `ve_theme::icons`, the Phosphor font and SVG icons whose shapes name colour slots, cached as
  tinted masks.
  - Feature `phosphor`: the Phosphor regular font as its own family (`ICON_FAMILY`) and a fallback after every text
    face, so `icons::ph::GEAR_SIX` works in a label; MIT, `ve_theme/fonts/LICENSE-Phosphor.txt`.
  - Feature `icons` (default, adds resvg): SVG icons with `class="f-ink"` fills and `class="s-accent"` strokes (`Slot`:
    ink, muted, accent, good, warn, crit); the set in `ve_theme/icons/` (`icons::own`: `CAN_FRAME`, `PROBE`, `DONGLE`,
    `TAPE`, `SIDEBAR_LEFT`, `SIDEBAR_RIGHT`); an app adds its own with `SvgIcon::new(name, include_str!(..))`.
  - Checked at load, each break a typed `IconError` (unknown class, unslotted shape, view box not square, text, images,
    gradients, clips, masks, filters, past `SVG_BYTES_MAX`, `ELEMENTS_MAX` or `LAYERS_MAX` 16; `RASTER_BYTES_MAX` 4 MiB
    at render).
  - `Shapes::parse` once; `Shapes::render` gives one mask per run of one slot in paint order, 4 times supersampled;
    strokes become filled outlines.
  - Masks cached per context and (icon, size in pixels), at most `CACHE_BYTES_MAX` (32 MiB), least recently used out,
    idle ones dropped after `CACHE_IDLE_PASSES_MAX`; tinted at paint, texel for pixel, so a theme switch re-tints
    without rasterising (`raster_count`).
  - `IconImage` is the widget (`Tokens::chrome.icon`, 16 pt; `size`, `color(slot, c)`, `ink`); a broken SVG draws a
    `crit` box. `ve_spacemouse::icons` re-exports `icons::ph`.
  - Code: `ve_theme/src/icons/`; the gallery's Icons page (`icons::gallery::IconsGallery`). `just check-features` builds
    every feature set.
  - Tests: `ve_theme/tests/icons/mod.rs` (`icons_snapshots`: `icons_{dark,light}_{1x,1_25x,2x}` and compact, re-tint,
    slots, the cache); `cargo bench -p ve_theme_benchmarks` (first raster of an icon: 47 to 112 µs).
- ✅ **CHR-8 top-bar**: `ve_theme::topbar::TopBar`, the top bar: brand, menus, command field, slot items, badge, global
  actions, window controls.
  - Slots, left to right: macOS window controls, the brand (`Brand`: name, `BuildInfo`, description; `Logo::None`,
    `Image`, `Themed`, `Placeholder`), the menus from the action registry (CHR-1), the app's `left` items, the command
    field (document name and unsaved dot), the app's `right` items, the build badge (opens `ve_basics::AppMenu`), the
    global actions (`globals`, icons by `Icon::named`), the window controls by `Desktop::detect`; the side panels'
    toggles at both ends (`panel_toggles`, CHR-17).
  - Everything is an action: menu entries fire with `Source::Menu`, global actions and the field with `Source::Toolbar`;
    the field and *Command palette* fire `app.palette` (`palette_action`, Ctrl K).
  - `TopBarOutput`: `app_menu`, `refused`, `problems` (`Problem::UnknownAction`, `UnknownIcon`), `folded`. The empty bar
    drags the window; a double click maximises or restores.
  - `TopBarSettings` (serde): `MenuStyle` (S1), `WindowControls` (S4), `BadgePlace` (S5), `FieldMode` (S13, S24),
    `MenuButton` (S23).
  - Collapse ladder (`ladder.rs`): field narrower, menus into the menu button, badge to the version, field to a search
    button, slot items, breadcrumb, wordmark, global actions and badge into the menu, last the name cut; every plan fits
    from 240 pt and keeps `chrome.drag_min` free.
  - Keyboard: F10 focuses the first menu, Arrow Down or Enter opens it, the arrows walk entries, Alt shows and opens the
    menus' letters. Arrow Right and Left across submenus, Escape and focus return are the keyboard regions' (K8).
  - Sizes from `Tokens::chrome` at both densities; shapes and menu shadows on whole pixels (`pixels.rs`).
  - Code: `ve_theme/src/topbar/`; gallery page *Top bar*. Tests: unit tests on the ladder, pixel grid, shadow,
    `fit_middle`, `fit_end`, the desktop probe; `ve_theme/tests/ui/topbar.rs` (layout at 13 widths, clicks at 7 widths,
    keyboard, 27 snapshots `topbar_*` compared pixel for pixel from a software rasteriser).
  - Not checked in a real window under Hyprland, GNOME, Windows or macOS.
- ✅ **CHR-9 update-bar**: `ve_update::UpdateBar`, the running version and Restart into a newer installed release, or a
  switch to a kept one.
  - Once the installed release is not the running one: "New version installed: VERSION (commit, age)" and `RESTART`. The
    version's menu lists every kept release with `SWITCH`, off with the reason.
  - Restart is off with the reason while a switch runs or no program is known; with `busy(Some(why))` it asks first,
    in one row: the answers always show and the question takes the room left, whole on hover. The question clears
    after an answer, or once `busy` is `None` again.
  - Data from the `Releases` trait (`view`, `switch`, `program`, `check`, `download`) in `ve_release::view`, which
    needs no egui: the crate knows no installer.
  - An installer's own update check (`View::updates`) shows Zed's states: checking and "Up to date" only after a
    check a person asked for, "New version VERSION available" with `DOWNLOAD`, downloading with a progress bar,
    verifying, "Update failed: REASON". The menu starts with `CHECK`, off while a check runs or updates are off, the
    last check and newest release seen, and what a check sends.
  - A close the person cancels takes the plan back with `Relaunch::cancel`, called by the app after its own save ask
    or on `ShellOutput::quit_cancelled` of the shell's quit dialog; else the next quit would restart.
  - `Relaunch` plans the restart and closes the window; `Relaunch::finish` gives `main`'s exit code. Under a
    watching launcher (`Relaunch::watched`) that is the launcher's restart code; otherwise it replaces the process on
    Unix. The window's `Placement` waits in a `PlacementStore` (`$XDG_RUNTIME_DIR/ve_update`) for
    `PlacementStore::take_restarted` and `Placement::apply` on the new window.
  - Code: `ve_update/src/` (`bar.rs`, `relaunch.rs`), `ve_release/src/view.rs`; `ve_basics::ago` words the age.
  - Tests: unit tests in `view.rs`, `relaunch.rs`; `ve_update/tests/it/main.rs` (snapshots
    `update_bar_{current,newer,confirm,menu,available,downloading,failed,menu_check}`).
- ✅ **CHR-10 settings-panel**: `ve_theme::settings::SettingsPanel`, settings in categories with search, reset and undo,
  wide or narrow.
  - `SettingsPanel::show(ui, &mut SettingsState, |s| ..)` runs the closure twice a frame (collect, then draw); the app
    edits its values in place.
  - `s.category`, `s.section`, `s.value(Setting, &mut T, &T, control)` (bound to its default: "changed", Reset, Undo of
    the reset), `s.row` (the app says `modified`, handles `reset_clicked`), `s.custom` (free content).
  - `s.row_with_below`: a row with more under its control, on also while the row is off.
  - `Setting`: key, label, description, keywords, `default_text`, `problem`, `disabled_because`, tooltip.
  - `title_row(false)` in a window whose header names it: no title row; wide, the search field heads the sidebar.
  - A category declared again under its key is the same page: the rows join it, the first title stays.
    Test: `a_category_declared_twice_is_one_page`.
  - Wide from `narrow_below` (`NARROW_BELOW_DEFAULT`, 560 pt): a sidebar of categories with counts. Narrow: categories
    as cards, a page with "‹ Settings" back.
  - Search: every word matches label, description, keywords, section or category, case-insensitive; the rest folds into
    "N settings not matching"; Esc clears, Ctrl+F focuses.
  - `SettingsState` (serde): the open category and page; not the search. `ListEditor`: an ordered string list with Up,
    Remove and Undo, Add with a checked field (`validate`).
  - Code: `ve_theme/src/settings/`; the gallery's *Settings* page (`SettingsGallery`).
  - Tests: unit tests in `settings/mod.rs`, `settings/search.rs`; `ve_theme/tests/props/settings.rs` at 412×915, 915×412
    and 1280×800 (snapshots `settings_{phone_list,phone_page,landscape,desktop}_{dark,light}`,
    `settings_desktop_search_dark`).
- ✅ **CHR-11 shell-on-chrome**: `ve_app::Shell` draws the chrome: top bar, bottom bar, two side panels, one action
  registry.
  - Top bar (CHR-8) and bottom bar (CHR-5) replace egui's menu bar and the shell's own status bar.
  - One registry (`Shell::actions_mut`, CHR-1): the shell's actions (`SETTINGS`, `QUIT`, `THEME`, `LEFT_PANEL`,
    `RIGHT_PANEL`, `RESET_LAYOUT`, `DEBUG`, `CENTER`, `ABOUT`, `RESET_UI_MEMORY`), one *Open widget* action per
    registered widget, the app's (`ShellOptions::actions`, returned in `ShellOutput::fired`).
  - Bottom bar: the app's items, `Shell::messages`, `Shell::jobs`, the frame time (`ShellOptions::frame_readout`, from
    WID-11).
  - `Shell::show(ui, Slots)`: the document, top bar slot items, bottom bar items, panel contents, and the centre: one
    view (`centre`) or two with a split (`centre_split`, CHR-12).
  - Settings window on CHR-10's panel: theme, colours, density (S3), lights (S29), the bars' settings, the app's own.
    Saved with the layout; old saves load.
  - The top bar starts with the menu row and the command field in the centre (form C); a click on the field opens
    the command palette (CHR-22).
  - Examples `shell_demo` (tiles), `slots_demo` (a single-view app).
  - Tests: `ve_app/tests/ui.rs`, `ve_app/tests/ui/chrome.rs` (snapshots `shell`, `shell_tokyo_night`,
    `slots_{1600,900}_{dark,light}`).
  - Open: keyboard regions (K8), settings rows S6,
    S7, S14 to S19, S26 to S28, S11's narrow steps.
- ✅ **CHR-12 two-area-split**: `ve_theme::split::Split`, two areas side by side or stacked with a draggable divider.
  - `Split::horizontal`, `vertical` (`SplitAxis`); each area in its own clipped child `Ui`.
  - The first area's share is a ratio in `SplitState` (serde; `None` or `NaN` is the default), so it survives a restart
    and follows the window.
  - A 1 px divider; its handle reaches `space.s` either side and wins the pointer. The side panel's handle look on
    hover, drag and focus.
  - Double click resets (`default_ratio`); arrows step by `space.xl`; `min_sizes`; accessible as a slider named by
    `names`.
  - Code: `ve_theme/src/split.rs`. Tests: unit tests there; `ve_theme/tests/props/split.rs`.
  - Refs: zyablik's G5.
- ✅ **CHR-13 settings-snapshot-version**: the settings gallery's About row takes its version from a field, so tests fix
  it.
  - `SettingsGallery::version` (the crate's by default); `ve_theme/tests/props/settings.rs` sets `1.2.3`, so a release
    leaves the snapshots alone.
- ✅ **CHR-14 shell-without-eframe**: `ve_shell`, the shell's chrome on a plain `egui::Context`, without eframe or winit.
  - `Shell::new(&egui::Context, Option<&dyn Load>, ShellOptions)`, `show(ui, Slots) -> ShellOutput` (or `ui`),
    `save(&mut dyn Save)`, `host_frame(cpu, refresh_hz)`, `actions_mut`, `messages`, `jobs`, `recorder`, `readout`,
    `repainter`.
  - Holds everything of CHR-11 that is not widgets: both bars, both side panels, slots and the centre split, the shell's
    actions, Settings / About / Debug windows, *Reset storage to defaults*, Quit through `egui::ViewportCommand::Close`,
    the frame recording.
  - `Load` and `Save` read and write strings by key; `MemoryStorage` keeps them in memory. The chrome's state is saved
    under `ve_shell`.
  - `Body` fills the rest, called at fixed points of `show_with`: `begin`, `centre` (`free` without a slot centre),
    `end`, `debug`, `action`, `busy`, `reset`.
  - `ve_app::Shell` is this chrome with the widgets as its body: `ve_app::ShellOptions` holds the chrome's in `shell`
    and keeps its tiles under `ve_app_shell`; `ve_app::host` (`EframeLoad`, `EframeSave`, `host_frame`) for an eframe
    binary.
  - `just check-shell-deps` (in `just lint`) fails when `ve_shell` gains eframe, winit, egui_tiles or ve_widget. Not a
    web crate: `ve_theme::Look` is native-only.
  - Tests: `ve_shell/tests/it/` (`chrome.rs`, `body.rs`, `storage.rs`: menus, keys, badge, settings, slot item, bar
    controls, panels and split through a restart, Quit, saved state, the body's hooks; snapshots
    `shell_{1600,900}_{dark,light}`).
  - Refs: zyablik's review window.
- ✅ **CHR-15 pinned-app-colours**: `ShellOptions::fixed_colors(ColorSource)` pins the chrome's colours for an app with a
  palette of its own.
  - The shell takes that source whatever the saved *Colours* setting, so a desktop theme does not tint the chrome around
    fixed-colour content; the saved setting wins again once the app stops pinning.
  - The Settings window shows the *Colours* row off with the reason.
  - Tests: `ve_shell/tests/it/chrome.rs` (`fixed_colours_win_over_the_desktop_theme`).
  - Refs: zyablik's timeline.
- ✅ **CHR-16 left-panel-tabs**: the shell's left panel as tabs: a rail of their icons beside the picked one,
  collapsing to the rail alone.
  - `Slots::left_tabs(title, Vec<Tab>, add)`: `Tab` has an id, icon, name, hover summary and count; `add` draws the
    tab whose id it is given. A click on a rail icon opens the panel at that tab.
  - The picked tab is saved by its id; `Shell::left_tab` reads it and `Shell::open_left_tab` picks it and opens
    the panel. A floating panel keeps its rail.
  - `ve_theme::panel`: `SidePanel::show_view_ui` draws free content per view of form B1; `View::summary`.
  - `ve_theme::install_icon_font` gives the Phosphor glyphs to an app with text faces of its own.
  - `Tab::off(why)`: the tab's icon is drawn in the off colour and its hover card says why; a click still picks it.
  - Tests: `ve_shell/tests/it/tabs.rs`, `ve_shell/tests/it/rail.rs` (icon as big as the panel switch and under it, an off tab).
  - Refs: zyablik's REVIEW-29.
- ✅ **CHR-17 top-bar-panel-toggles**: each side panel's toggle at its end of the top bar is the panel's only
  control: a click steps it open, rail, hidden, open; its icon draws the state and animates between them.
  - `TopBar::panel_toggles(left, right)` takes `PanelToggle`s (the action a click runs, the panel's title, its
    `SidePanelState`): square buttons first and last in the bar that never fold. The icon is a window outline
    with the panel as a strip on its side, wide open, narrow on its rail, gone hidden, set in while it floats;
    the strip moves over the style's animation time.
  - A right-click opens the panel's menu on the toggle: open, rail, hidden (with Ctrl+B, Ctrl+Shift+B), dock left
    or right, float, reset width (`state_menu`, shared with a free panel's ⋯).
  - `SidePanel::controlled_by(control)`: the panel has no buttons of its own (no ⋯, collapse, dock or hide in its
    header, no open button at its rail's foot) and no tab on its edge while hidden; its keys still work.
    `SidePanelState::show` and `cycle` set and step the state.
  - `ve_shell` passes `LEFT_PANEL` and `RIGHT_PANEL`, whose actions now step the panel, and reads the state back
    with `Shell::left_panel_state` and `right_panel_state`.
  - Code: `ve_theme/src/topbar/mod.rs`, `ve_theme/src/topbar/parts.rs` (`panel_toggle`, `panel_glyph`),
    `ve_theme/src/panel/`, `ve_shell/src/chrome.rs`.
  - Tests: `ve_app/tests/ui.rs` (`side_panel_collapses_hides_and_is_restored`), `ve_shell/tests/it/nav.rs`
    (`the_toggles_menu_sets_the_state_docks_and_floats`); snapshots `shell_*`, `slots_*`, `nav_*`.
- ✅ **CHR-18 side-nav-list**: the app's places (pages, views) as the left panel: their icons and names in a list,
  the picked one in the centre.
  - `Slots::nav(title, places, centre)` takes `Tab`s (id, icon, name, summary as the tooltip, count) and draws the
    picked one through `centre`; it takes the place of the left panel and the centre.
  - `Tab::group(caption)`: a run of places with the same caption sits under it as a folding group; the rail shows
    each place's icon. `Tab::body()`: picked, the place shows the shell's body (a `ve_app` shell's tiles).
    `Tab::light(tone)`: a status light at the row's end, in the shell's light style.
  - Three states: the list; collapsed, a rail of the icons whose click picks the place and keeps the rail (Ctrl+B);
    hidden, only its toggle at the top bar's left end (CHR-17).
  - The pick is saved by its id, the first place until one; `Shell::pick_left_tab` picks one without opening the
    panel, `left_tab` reads it.
  - `ve_theme::panel::SidePanel::nav`: rows whose rail holds every top-level row, no footer.
  - Code: `ve_shell/src/chrome.rs` (`nav_panel`), `ve_shell/src/slots.rs`, `ve_theme/src/panel/mod.rs`.
  - Tests: `ve_shell/tests/it/nav.rs`; `ve_demo/tests/it/shell.rs`.
- ✅ **CHR-21 right-panel-list**: the right side panel as a list like the left one: `Slots::right_list(title,
  build)` takes `ve_theme` panel rows (icons, lights, counts, folding groups) with a filter and, collapsed, a rail
  of the icons; the row clicked comes back as `ShellOutput::right_clicked`. Its toggle at the top bar's right end
  steps it open, rail, hidden (CHR-17).
  - `ve_demo` shows every row state there (`ve_theme::panel::row_states`, shared with the panel gallery).
  - Code: `ve_shell/src/slots.rs` (`ListFill`), `ve_shell/src/chrome.rs` (`panels`).
  - Tests: `ve_demo/tests/it/shell.rs` (`the_right_panel_lists_the_row_states`).
- ✅ **CHR-19 command-palette**: chrome piece K7, refined by UI playground block 60. `CommandPalette` searches the
  actions and the app's own groups (pages `@`, tracks `#`); `>` narrows to the commands. It opens in place of the
  top bar's field (`TopBarOutput::palette_anchor`) over a scrim that leaves the bar clear, through egui's modal
  layer, fading in over the panel time (THM-23; none with animations off).
  - Groups in order (commands first), best match first in each, matched letters bold in `primary` (CHR-1's `find`,
    `match_query`). Rows of `Chrome::row` with an icon column, where each lives and key chips; at most 12 show, the
    rest scroll.
  - Keys: Up, Down, Page Up, Page Down move; Enter runs; Tab fills in; Escape closes and gives the focus back. A
    disabled entry stays listed with its reason in the row, its tooltip and the footer.
  - The frame it closes in shows the window as it is underneath, never the scrim without its sheet; a click that
    closes it gives no focus back (`a_click_outside_closes_without_a_flash`, snapshot `palette_click_away_dark`).
  - Its selection plate glides on a key (CHR-20). A row under a moving pointer is selected before it is painted,
    and the plate jumps under it on that frame, so hover never lags the pointer. `ve_shell` opens it (CHR-22).
  - Code: `ve_theme/src/command_palette/` (`mod.rs`, `results.rs`, `draw.rs`, `gallery.rs`); the anchor in
    `ve_theme/src/topbar/mod.rs` (`palette_from`). ve_demo shows it from its top bar (CHR-22);
    `PaletteGallery` is the sheet for an app's debug window.
  - Tests: `ve_theme/tests/ui/command_palette.rs`, snapshots `palette_*`; unit tests in `results.rs`.
  - Design: P2605 `design/ui-sandbox-ideas.md`; the chrome design's section F.
- ✅ **CHR-20 nav-selection-glide**: the selected-row marker of `ve_theme::panel` lists (plate and a 2 pt accent bar)
  glides 0.12 s (THM-23 `Glide`, the glide time) to the new row, moving on the click's frame; a move over more
  than 6 rows, or a marker that was not there, jumps; reduced motion shows it at its row at once. Panel list (so
  the nav list and right list), the rail's active item and the command palette's plate (CHR-19).
  - The marker is one shape painted under the rows; the glide runs on the offset from the top of the content, so
    scrolling carries it. `Glide` no longer repaints for a jump (from = to).
  - As the playground's side menu: the list's plate is inset from the sides with radius m, its bar on the panel's
    edge outside the plate, the picked row's icon in `primary` (3:1 on the plate); hover grounds share the radius.
  - Code: `ve_theme/src/panel/glide.rs`, `ve_theme/src/panel/list.rs` (`draw`), `ve_theme/src/panel/rail.rs`,
    `ve_theme/src/command_palette/draw.rs` (`list`).
  - Tests: `ve_theme/tests/props/nav_glide.rs` (frames, far jump, reduced, first-frame position),
    `ve_theme/tests/ui/command_palette.rs`
    (`the_selection_plate_glides_between_rows`, `the_hovered_row_is_selected_with_its_plate_on_the_same_frame`),
    `ve_demo/tests/it/motion.rs` (the nav list in the app: the plate moves from its row on the click's frame).
  - Design: P2605 `design/ui-sandbox-ideas.md`.
- ✅ **CHR-22 shell-palette**: `ve_shell` opens `ve_theme::command_palette` from its action `app.palette` (Ctrl K,
  the top bar's field, the menu's *Command palette*), in place of the field (`TopBarOutput::palette_anchor`).
  - It lists the shell's and the app's actions; Enter fires one as the menus do, so an app action comes back in
    `ShellOutput::fired`. A refused one stays listed with its reason and is also said on the bottom bar.
  - `Slots::palette_group(title, prefix, items)` adds a list of the app's own (`PaletteItem`s) after the
    commands; the entry picked comes back as `ShellOutput::palette_picked` (`PalettePick`: group, id).
    `Shell::palette_open` says whether it is open.
  - `ve_demo`: its pages are the group *Pages* (`@`); a pick shows that page (`Shell::pick_left_tab`).
  - `PALETTE_NOT_BUILT` is gone, with its Settings text and its re-export in `ve_app`.
  - Code: `ve_shell/src/lib.rs` (`Shell::palette`, `run_fired`), `ve_shell/src/slots.rs`, `ve_demo/src/lib.rs`
    (`palette_pages`).
  - Tests: `ve_shell/tests/it/palette.rs`; `ve_demo/tests/it/shell.rs` (`a_pick_in_the_palette_shows_that_page`,
    `escape_closes_the_palette_with_the_focus_back`).
- ✅ **CHR-24 view-scale**: *View → Scale* in the shell's top bar: the UI scale from 75 % to 200 % as egui's
  zoom factor, saved with the shell's state.
  - Entries *Zoom in* (Ctrl+Plus, Ctrl+=), *Zoom out* (Ctrl+Minus), *Actual size* (Ctrl+0), then one per step
    (`SCALE_STEPS`: 75, 90, 100, 110, 125, 150, 175, 200 %), checked at the current scale; all in the command
    palette. At an end the zoom entry is off with the reason.
  - One mechanism: the shell turns egui's own zoom keys off (`Options::zoom_with_keyboard`) and sets the zoom
    factor from its state each frame, so egui's saved memory does not compete.
  - Settings → Appearance → *Scale*: the same steps. `Shell::view_settings`, `view_settings_mut`; a saved scale
    that is not a step loads as 100 %.
  - Code: `ve_shell/src/view.rs`, `ve_shell/src/windows.rs` (`scale_section`); ids re-exported by `ve_app`.
  - Tests: unit tests in `view.rs`; `ve_shell/tests/it/view.rs` (keys step once per press, the end says why, the
    menu's pick survives a restart).
- ✅ **CHR-25 scroll-speed**: trackpad and mouse wheel scroll speeds, multiples of egui's own, in Settings →
  Input, saved.
  - Cause of the slow trackpad: winit passes Wayland's `wl_pointer.axis` surface pixels, egui-winit divides
    them by the pixels per point, and egui scrolls one point per pixel. GTK 4 scrolls 2.5 times that
    (`MAGIC_SCROLL_FACTOR`) and goes on kinetically after the fingers lift.
  - `ScrollSpeed { trackpad, wheel }`: `TRACKPAD_SPEED_DEFAULT` 2.5 (GTK 4's), `WHEEL_SPEED_DEFAULT` 1 (egui's
    40 points a notch), each from `SCROLL_SPEED_MIN` 0.25 to `SCROLL_SPEED_MAX` 8; out of range on load, the
    default.
  - An egui plugin (`ScrollPlugin`, `input_hook`) multiplies `MouseWheelUnit::Point` and `Line` events before
    egui reads them, on every host (eframe, kittest, a raw wgpu host); `ScrollSpeed::apply` on a `RawInput`.
  - Code: `ve_shell/src/view.rs`, `ve_shell/src/windows.rs` (`scroll_settings`).
  - Tests: `view.rs` unit test on the units; `ve_shell/tests/it/view.rs` (a synthetic smooth scroll and a
    wheel notch scroll by the speed).
  - Open: no kinetic scroll after the fingers lift (egui has none); egui drops a move that arrives in the same
    frame as the fingers' lift (`WheelState`, `TouchPhase::End` clears the delta first).
  - Not checked by hand on a real trackpad.
- ✅ **CHR-26 palette-ime-loop**: the open command palette asks for its input's focus only when the input lacks
  it. Asking every frame interrupted the input method each frame; on Wayland its answer is input, so the palette
  repainted without end and Hyprland called the app not responding.
  - Code: `ve_theme/src/command_palette/mod.rs` (`Sheet::run`). Test: `ve_theme/tests/ui/command_palette.rs`
    (`an_open_palette_does_not_interrupt_the_input_method_every_frame`).
- ✅ **CHR-27 cached-pixel-shadow**: the pixel-grid shadow under the command palette and the top bar's menus is
  rasterised once per size and kept while drawn, not rasterised every frame.
  - It cost 4.6 ms a frame at 2x under the open palette, nine tenths of the palette's frame; now 0.2 ms.
  - The shadow's rectangle snaps to whole pixels first, so a moved shadow is the cached one, moved.
  - Code: `ve_theme/src/topbar/pixels.rs` (`Pixels::shadow`, `ShadowCache` in egui's caches). Tests: unit tests
    there (`a_shadow_is_rasterised_once_while_it_stays`, `a_cached_shadow_matches_one_rasterised_in_place`).
- ✅ **CHR-28 shell-process-watch**: the shell records what the OS did to the UI thread beside the frames, and
  keeps a log of stalls.
  - Faults: the UI thread's major and minor page faults (`ve_os::ThreadFaults`, OS-1) between two frame begins
    count into the frame that ended, its tail included (`ui.majflt`, `ui.minflt`); no allocation per frame.
  - Memory: resident and swapped memory (`vm.rss`, `vm.swap` gauges) read when a frame follows a pause of the
    recorder's idle line, so the swap an app came back to shows.
  - Stall log: a frame whose CPU time (the host's, else the shell's ui) reaches `ProcessSettings::stall_after`
    is kept with its faults, the swap before it, whether it followed a pause and its largest scopes;
    `Shell::stalls`. A `Stall` prints as one line (`Display`); `ve_demo --stall-log MS` sets the threshold and
    prints each stall to stderr with the Unix time, to line it up with samples taken outside the app.
  - The Debug window's *Process* section shows the faults of the last 10 s, the memory and the stall log;
    what is off says why.
  - Settings: `ProcessSettings` in `ShellOptions::process` (faults, memory after a pause, threshold, stalls and
    scopes kept within `STALLS_KEPT_MAX`, `STALL_SCOPES_MAX`).
  - Phase timing (BAS-14): with the feature `phase-timing` of ve_shell, ve_app or ve_demo, the shell installs
    the phase layer (`ShellOptions::phases`); a frame the shell does not record ends its tail.
  - Code: `ve_shell/src/process.rs`, `ve_shell/src/perf.rs`, `ve_demo/src/main.rs` (`--stall-log`).
  - Tests: `ve_shell/src/perf.rs` (`process_tests`), `ve_shell/tests/it/body.rs`
    (`the_body_adds_debug_sections_and_runs_its_actions`), `ve_demo/tests/it/cli.rs`.
  - The log has the slow frames of other OS windows with their titles; `Stall::seq` counts them by arrival.
- ✅ **CHR-61 shell-calls-watch**: the shell shows the app's calls in flight and warns of slow frames with the calls
  started in them.
  - `ShellOptions::calls` takes the app's `im_promise::Runtime`. The Debug window's *Calls* section lists
    `Runtime::in_flight()`, oldest first: name, kind, age, try; without a runtime it says so.
  - Slow frame: a frame whose CPU time reaches `ProcessSettings::slow_frame` (50 ms in debug builds, off in
    release) logs a warning on target `ui.frame.slow` with its largest scopes and the calls started in it that
    still run.
  - Code: `ve_shell/src/calls.rs`, `ve_shell/src/process.rs` (`slow_line`, `started_in`).
  - Tests: `ve_shell/tests/it/calls.rs`, `ve_shell/src/perf.rs`
    (`a_slow_frame_line_names_the_calls_started_in_it`).
- ✅ **CHR-29 shell-resume-wiring**: the shell keeps the presence (OS-5) and the pressure watcher (OS-6) and acts on
  them.
  - Surely hidden (minimized, occluded, Hyprland's workspace not shown) for `trim_after`: one trim at
    `TrimLevel::Hidden` per stretch of Hidden. A pressure edge: a trim at `TrimLevel::Pressure`, at most one within
    `pressure_trim_gap`.
  - Logic and ui apart: `Shell::logic_with` (presence, pressure, trims, `Body::logic`) runs every frame, also the
    ones eframe runs without drawing (`eframe::App::logic` in ve_app, ve_demo, the slots demo); `show_with` runs it
    when the host did not. Widget logic moved from `Body::begin` to `Body::logic`.
  - While surely hidden, `show_with` draws the chrome alone: no app slots, no centre, no floating widgets; the
    other OS windows stay. On Hyprland, where winit sends no `Occluded` yet, eframe still draws hidden frames, so
    this keeps them cheap. The trade: on return, the chrome-only frame may show until Hyprland's event wakes the
    next one.
  - Settings: `ResumeSettings` in `ShellOptions::resume` (`trim_after`, the idle rule's times, `hyprland`,
    `pressure`, `pressure_trim_gap`); `ShellOptions::pressure_watcher` takes a watcher the app made (tests: a fake).
  - The Debug window's *Presence and pressure* section: the presence, sure or a guess, each source's report, the
    trim state; each pressure file watched or why not, its edges and averages.
  - Code: `ve_shell/src/resume/mod.rs`, `ve_shell/src/lib.rs` (`logic_with`). Tests: `ve_shell/tests/it/resume.rs`,
    `ve_app/tests/ui.rs` (`surely_hidden_runs_widget_logic_without_ui`).
- ✅ **CHR-31 folded-menu-hover-seep** (bug): with the menu row folded into the menu button, moving the pointer
  over the menu and into a submenu lit up what lay under the menus (tabs, a side panel's edge, the bar's grip).
  - Cause: egui's hit test lets the hover through to lower layers wherever no widget of the top layer covers the
    pointer's interact radius: along a menu's edges and in the 2 point seam the pointer crosses into a submenu.
  - Fix: each menu's ground holds the pointer, out to the interact radius and over the seam at its sides, under
    its entries; the menu row's menus get the same ground.
  - Code: `ve_theme/src/topbar/menus.rs` (`body`). Test: `ve_theme/tests/ui/topbar.rs`
    (`folded_menus_keep_the_hover_to_themselves`).
- ✅ **CHR-32 shell-coming-back**: a return from hidden or swapped out (OS-9) answers at once: the chrome first,
  then the app part by part under a frame budget.
  - `ResumeGuard` keeps the presence, the stage (`Warming`, then `Full`), the prefetch (OS-7) started on the
    return's edge, and the warm gate. Hyprland's shown event starts the prefetch early, before the first frame.
    The shell keeps one; an app without the shell keeps its own and calls `frame` once per frame.
  - `resume::part(ui, id, add)`: while warming, a part not drawn since the return is drawn only while the frame
    took less than `frame_budget` (250 ms), at least one new part a frame; the rest show a muted "Coming back…"
    with a tooltip, frame chrome kept. ve_app gates each tile's body, the shell each side of the app's centre.
  - `ResumeSettings` gained `frame_budget`, `rules` (the causes, `warm_max`) and `prefetch`; the Settings window's
    *Coming back* category changes part by part, the budget, the longest warming and the prefetch, saved with the
    shell's state.
  - Every frame whose time on the recorder reached the budget is counted (`OverBudget`); the Debug window's
    *Coming back* section shows the stage, its cause, the returns, the parts warm and waiting, the prefetch and
    the frames over the budget.
  - Code: `ve_shell/src/resume/` (`guard.rs`, `warm.rs`, `page.rs`), `ve_app/src/tiles.rs` (`framed`). Tests:
    `ve_shell/tests/it/resume.rs` (each cause, each end, a costly part, an app without the shell, Settings),
    `ve_app/tests/ui/views.rs` (`a_returning_app_draws_its_views_part_by_part`, snapshot `views_half_warm.png`).
- ✅ **CHR-34 panel-title-label**: a side panel's title is a label node, so a screen reader reads it and a test
  finds it by name. Painted text had no node of its own. Code: `ve_theme/src/panel/parts.rs` (`header`). Test:
  `ve_theme/tests/props/panel.rs` (`the_title_has_an_accessible_label`).
- ✅ **CHR-35 layered-settings-rows**: `ve_settings::Layered`, the settings panel's rows made from vhrd_cli's
  `vc_settings` entries, never written by hand per setting.
  - A row per setting of a section (`Layered::category`, `rows`): the key's doc line, its value, its origin on
    hover, its problem under it, Reset where the user's file sets it (`default_text` from the schema's default),
    the variable's name as a search word.
  - One of a few texts is a row of buttons, a menu where they have no room (`choices.rs`), each with its doc line.
  - A yes or no is a `props::Switch`; the rest a `props::TextField` (THM-48), read as its variable is (`8080`,
    `true`). A change goes into the user's file, which keeps its comments, and the layers load again.
  - A later layer (a variable, a `--set` flag) fixes the row and says so: "Comes from the environment X, which wins
    over your settings file: change it there". Without a user file (the web) every row is off with `NO_USER_FILE`.
  - `Layered::reset_writes(key)`: Reset writes the default into the file, where "the file says so" differs from silence.
  - A change not saved stays in its field as a draft and comes back from `take_failed` as a `WriteError`.
  - `category_with_below` and `rows_with_below`: the app draws a second value of a setting, one outside these layers,
    under the control of its row. It stays on where the row is off; a row it draws nothing for looks as before.
    Tests: `a_second_value_changes_below_a_row_that_is_off`, `a_row_without_a_second_value_looks_as_before`.
  - Code: `ve_settings/src/` (`layered.rs`, `row.rs`, `sources.rs`). Tests: `ve_settings/tests/it/main.rs` (a
    switch and a number written with comments kept, Reset, a text, a refused value, later layers, a bad value at
    the start, no user file); snapshot `layered_page`.
  - Source: Scopewright `crates/product/scopewright/src/settings.rs` (`Layered`, `Sources`).
  - Missing: a choice (`Key::choices`) as a segmented control, a number as `props::ScalarField`, the config portal's
    form from the same schema (P2619).
- ✅ **CHR-36 places-on-rail**: the app's places (CHR-18) on the rail of a left panel of tabs (CHR-16): their
  icons first, a divider, then the tabs. `Slots::left_tabs` with `Slots::nav`; there is no list of places.
  - A click on a place picks it for the centre and leaves the panel as it is: open, on its rail, the tab picked.
    The place picked and the tab picked are lit each, and kept apart: `Shell::place` and `Shell::pick_place`,
    `Shell::left_tab`, `pick_left_tab` and `open_left_tab`; both saved with the shell's state. A saved tab that is
    gone shows the first.
  - A place's icon has its hover card (name, summary, off reason), unread count and light (`Tab::light`).
  - `ve_theme::panel`: `SidePanel::places(views, picked)` above the views, `PanelResponse::place_clicked`,
    `View::light`.
  - Code: `ve_shell/src/chrome.rs` (`tabs_panel`), `ve_theme/src/panel/mod.rs` (`views_rail`),
    `ve_theme/src/panel/rail.rs` (`divider`). Tests: `ve_shell/tests/it/tabs.rs` (the rail, the collapsed rail, the
    hover card, a saved tab that is gone; snapshots `places_rail_{dark,light}`),
    `ve_theme/tests/props/panel_views.rs` (`a_place_on_the_rail_leaves_the_view_and_the_panel`).
- ✅ **CHR-37 tool-panels**: tool panels as an IDE docks its lower tool windows: toggles in a group at the foot
  of the left panel's rail, under a divider, drawn pressed while open (a sunken `line` plate, no marker), apart from
  the pages above them (lit with the marker and its bar).
  - The open tool takes a lower split of the left panel under the page's own panel, the picked tab or the panel's
    content, with a head of its name and a hide button; it fills the panel where there is none. With neither, the
    panel shows its rail alone and stays open in its state. One tool is open at a time.
  - A page may have a left panel of its own (`Tab::panel`, drawn by `Slots::place_panel`): it shows only with
    that page.
  - The open tool (`Shell::tool`, `open_tool`, `close_tool`) and the split's ratio are saved with the layout. A
    press on a collapsed rail opens the panel; a saved tool that is gone leaves none open. A fresh layout
    opens `ShellOptions::first_tool`.
  - A tool without a toggle on the rail (`Tab::off_rail`, `View::off_rail`): a control of the app opens and closes
    it; it docks, splits and is saved as any other.
  - `ve_theme::panel`: `SidePanel::tools`, `tool_ui`, `empty`, `PanelResponse::tool_pick` (`ToolPick`).
  - Code: `ve_shell/src/chrome.rs` (`rail_panel`), `ve_shell/src/slots.rs` (`Slots::tools`, `place_panel`),
    `ve_theme/src/panel/tool.rs`, `ve_theme/src/panel/rail.rs` (`foot_items`, `pressed_plate`). Tests:
    `ve_shell/tests/it/tools.rs` (snapshots `tools_rail_{dark,light}`), `ve_theme/tests/props/panel_views.rs`
    (`a_tool_fills_an_empty_panel_and_its_hide_button_closes_it`).

- 🚧 **CHR-38 document-tabs**: the open documents as tabs in the top bar, between the menus and the command
  field, which stays centred (CHR-42).
  - A tab: name (cut in the middle), unsaved dot, a colour band along its top, a short tag (`read-only`) whose
    reason shows on hover with the path, a close button. The focused tab is raised. A `+` after the tabs asks
    for a new document, labelled by the app.
  - Tabs that do not fit fold under a control saying what it holds ("2 more projects"); its menu lists every
    document. The focused tab stays while it fits. Narrower, every tab folds behind a square button, last
    into a submenu of the menu button's menu (ladder steps `TabsFolded`, `TabsToMenu`).
  - Nothing closes or switches by itself: a click picks, the close button or a middle click asks to close, `+`
    asks for a new one, each reported by the document's id for the app to act on.
  - `ve_theme::topbar`: `TopBar::documents`, `DocTabs`, `DocTab`, `DocTabsOutput`, `close_label`;
    `TopBarOutput::documents`, `Folded::tabs`, `Folded::tabs_in_menu`; tokens `Chrome::doc_tab`, `doc_tab_min`.
  - Code: `ve_theme/src/topbar/tabs.rs`, `ve_theme/src/topbar/ladder.rs`, `menus.rs` (`doc_menu`). Tests:
    `ve_theme/tests/ui/doc_tabs.rs` (snapshots `doc_tabs_{dark,light}`).
  - `ve_shell`: `Slots::documents` hands them to the top bar, `ShellOutput::documents` gives back what the
    person did; `Slots::document` keeps the one document in the field. Test: `ve_shell/tests/it/doc_tabs.rs`.

- 🚧 **CHR-39 scoped-shell**: several shells in one `egui::Context`, such as a window per document, each drawn
  in a viewport of its own beside the root window's.
  - `ShellOptions::scope(key)` keeps every egui id of the shell apart from another shell's: the panels, the
    Settings, About and Debug windows, the settings pane, the command palette, the close dialog, and in `ve_app`
    each page's dock (floating and OS windows), tile trees, widget ids and frames. An unscoped shell keeps the
    ids and saved keys it had.
  - A scoped shell saves under keys of its own (`scoped_key`: `ve_shell.KEY`, `ve_app_shell.KEY`); a restored
    desk takes its scope's ids whatever it was saved with.
  - Colours, density, lights and view settings stay one for all shells: a change in one reaches the others
    (`ve_shell/src/appearance.rs`). The frame recorder and the resume gate are each shell's own while it draws.
  - The close dialog acts on the viewport the shell is drawn in: Quit in the root window, Close in another;
    `ShellOutput::closing` says the window closes now.
  - An app's own ids (a `Split`, a window) take the scope through `Shell::scoped_id` or `ve_shell::scoped_id`.
  - Code: `ve_shell/src/scope.rs`, `ve_shell/src/lib.rs` (`enter`, `leave`), `ve_shell/src/close_dialog.rs`,
    `ve_app/src/state.rs` (`Desk::dock_scope`, `tree_id`, `reseat`), `ve_frame/src/dock.rs` (`Dock::set_scope`).
    Test: `ve_app/tests/ui/scope.rs`, two scoped shells, one in an immediate viewport drawn by a fake renderer.

- 🚧 **CHR-40 doc-tab-menu**: a document tab's context menu (secondary click) with the app's entries
  (`DocTabs::menu`, `DocMenuEntry` with a tooltip). An entry that cannot be used is disabled with why, on every
  tab (`DocMenuEntry::off`) or on one (`DocTab::menu_off`). A pick comes back as `DocTabsOutput::menu`
  (`DocMenuPick`: document and entry ids), in the shell through `ShellOutput::documents`.
  - Code: `ve_theme/src/topbar/tabs.rs`, `menus.rs` (`doc_tab_menu`). Test: `ve_shell/tests/it/doc_tabs.rs`
    (`a_tab_menu_entry_comes_back_with_its_document`).
  - A document folded out of the bar has no context menu yet; its entry in the fold's menu only picks it.
- ✅ **CHR-44 bar-slot**: a bottom bar cell the app draws itself, for a widget's own controls on the app's bar (a
  timeline's readout and tools when it is the window's only one). `Item::slot(id, name, width)` on either side; the
  closure of `BottomBar::content` (`Slots::bottom_content` in the shell) under the same id draws into the cell every
  frame. The cell takes no click of its own and shows no tooltip: the app's widgets carry theirs. Folded, the fold
  lists the slot by `name` with its widgets under it.
  - Code: `ve_dash/src/bar/` (`ItemKind::Slot`, `Popover::Slot`, `draw_slot`). Tests: `ve_dash/tests/ui/bar_slot.rs`
    (`a_slot_holds_the_apps_widgets`, `a_slot_cell_is_no_button`, `a_folded_slot_keeps_its_widgets`).
  - `Item::pinned(least)`: a slot that never folds. On a narrow bar all else folds first, then it narrows to `least`
    points: for what must stay in reach, as the button that stops a recording. Tests: `a_pinned_slot_*` there.

- ✅ **CHR-42 search-beside-tabs**: with document tabs the command field stays a full box centred on the bar; the
  tabs take the room between the left group and the field, and fold what does not fit there.
  - The field moves right only when not even the tabs' square fold button fits on its left; the drag stretch
    stays free on its right. Narrower, the field narrows beside the tabs first (CHR-45).
  - Code: `ve_theme/src/topbar/mod.rs` (`lay_out_centre`). Tests: `ve_theme/tests/ui/doc_tabs.rs`
    (`the_field_stays_centred_beside_the_tabs`, snapshots `doc_tabs_{dark,light}` with no, one and three
    documents).
- ✅ **CHR-45 field-gives-way-first**: as the bar narrows, the command field gives up room before the menus or
  the tabs fold. Beside tabs it narrows from its full width toward `field_width_min` and moves right of centre, so
  the tabs keep their whole names. At 1100 points the menu row and two or three short tabs stand.
  - Ladder order: the field to its mid width, then shrunk, the badge to the version, the tabs narrowed to their
    least (`TabsNarrowed`), the field to a button, the menu row to a button, then the tabs fold.
  - Code: `ve_theme/src/topbar/ladder.rs` (`Widths::tabs_want`, `Step::TabsNarrowed`), `ve_theme/src/topbar/mod.rs`
    (`lay_out_centre`), `ve_theme/src/topbar/tabs.rs` (`measure`). Tests: `ladder.rs`
    (`the_field_and_the_tabs_give_way_before_the_menu_row`), `ve_theme/tests/ui/topbar.rs`
    (`the_ladder_folds_in_order`), `ve_shell/tests/it/doc_tabs.rs`
    (`at_1100_points_the_menus_and_two_short_tabs_stand`, snapshot `doc_tabs_1100`).
- ✅ **CHR-43 dock-meets-edges**: the body's dock fills the centre to its edges: its tab row starts right under
  the top bar, at the side panel's or rail's edge, and reaches the window's right edge and the bottom bar. The
  centre drew egui's 8-point margin around it.
  - An app's own centre (`Slots::centre`, a split) keeps a margin of `Space::m`. An OS window of the dock meets its
    edges the same way.
  - Code: `ve_shell/src/lib.rs` (the centre panel), `ve_frame/src/dock.rs` (`show_viewports`). Test:
    `ve_app/tests/ui.rs` (`a_docked_panel_meets_the_side_panel_and_the_window_edges`, snapshots `shell`,
    `shell_tokyo_night`, `views_half_warm`).
- ✅ **CHR-47 signed-release-manifest**: `ve_release::manifest`, the signed release manifest an app's own updater
  trusts, and its check. The app embeds two minisign public keys, the release key and an offline backup.
  - Schema 1: app, channel (`stable`, `beta`), serial, version, commit, optional published time, notes URL and
    launcher version, and per target the payload's URL, size and SHA-256. Unknown fields are ignored; `to_json`
    writes it.
  - `check` refuses, in order: a manifest over 64 KiB or signature over 16 KiB, a signature by neither key (legacy
    unhashed ones too), another schema, invalid values, another app or channel, a serial below the one seen, no
    entry for the app's target, a payload over the app's limit. An equal serial passes, so a failed download is
    retried. The app check matters when one key signs several apps.
  - `Verified::is_newer_than` compares by semver precedence; `newest` gives the beta channel the newer of beta and
    stable (`Channel::manifests`). `PayloadCheck` holds a download to the entry's size and SHA-256.
  - Code: `ve_release/src/manifest/` (`mod.rs`, `keys.rs`, `payload.rs`). Tests: `ve_release/tests/it/manifest.rs`
    with keys made per run (good, backup key, SLH-DSA, forged, replayed, other app or channel, oversized, snapshot
    `snapshots/manifest-schema-1.json`); fuzz target `fuzz/src/manifest.rs` on `fuzz/props/manifest.rs`, its seeds
    in `fuzz/seeds/manifest/` replayed by `tests/it/seeds.rs`, `just fuzz-smoke` in `just test`.
- ✅ **CHR-48 release-folders**: `ve_release`'s per-user install of a native app: kept release folders, the
  switch, trials, the safe unpack of a release archive, and `self install` on Linux.
  - `unpack`: tar.gz and zip into an empty folder. Only regular files and folders; names are printable ASCII,
    relative, without `..`, Windows device names or case clashes; links, devices, sparse and encrypted entries are
    refused; `Limits` caps entries (folders made for a path included), total bytes as written, path length and
    depth; the tar stream itself is capped, so no header makes the reader hold more.
  - `layout`: release folders under `ROOT/releases/ID`, each staged under a hidden name and renamed once complete,
    never changed after; `release.toml` in each (version, commit, source, when added). `state.toml` (current,
    good, trial, trial starts, failed, the last fall back) is a flat TOML subset read and written
    by `ve_launch`, shared with the launcher: a synced temporary file and rename under `state.lock`. Add from an archive,
    a folder or a local build (`VERSION-COMMIT-localN`), switch, and prune to `keep_releases` (default 3) beyond
    the current, good, trial and running releases, sweeping leftovers of an interrupted add or prune; `failed`
    keeps the releases prune removes, so an updater never fetches one again.
  - `trial`: a switch to a release that is not the good one starts a trial; `start` counts starts and goes back
    to the good release after `trial_starts_max` (default 2) starts without `mark_good`, or at once on `fail`;
    the reason is kept for one notice.
  - `install` (Linux): `install` adds the unpacked release folder, makes it current and good, and places the
    launcher in `~/.local/bin`, the desktop entry (absolute, spec-quoted `Exec=`) and a copy of the icon;
    `install_local` does the same for a local build on trial (`just install`); a warning when `~/.local/bin` is not
    on `PATH`; `refresh_caches` runs the desktop cache tools where installed. `uninstall` removes these and the
    releases, only from a folder with `state.toml`, and keeps settings and data. Every path comes from `Home`.
  - Code: `ve_release/src/unpack.rs`, `ve_release/src/layout/`, `ve_release/src/install.rs`; the state, the flat
    format and the trial in `ve_launch/src/` (`install.rs`, `state.rs`, `flat.rs`, `trial.rs`). Tests: unit tests on names, ids, the flat format and `Exec=` quoting; `ve_release/tests/it/unpack.rs` (good archives, escapes, links and devices,
    clashes, caps, a gzip bomb, truncation, encrypted and bzip2 zips); `ve_release/tests/it/layout.rs` (install,
    switch, a failed trial back to the good release, prune, a local build, a damaged state file);
    `ve_release/tests/it/install.rs` (install, a local build, uninstall keeping user data, refusals), all in
    scratch folders and homes; fuzz target `fuzz/src/unpack.rs` (tar, tar.gz, zip) on `fuzz/props/unpack.rs`, its
    seeds in `fuzz/seeds/unpack/` written and replayed by `tests/it/seeds.rs`, `just fuzz-smoke` in `just test`.
- 🚧 **CHR-50 release-launcher**: `ve_launch`, the launcher at an install's stable place (`~/.local/bin/APP`,
  `APP.exe` in the Windows install folder) that starts the current release. Plain `std`, no dependencies.
  - Done: `ve_launch` holds `state.toml`, `release.toml` and the trial, moved from ve_release, which re-exports
    them at the same paths. A current release whose program is gone gives way to the good release at the next
    start, recorded as a fall back like a failed trial.
  - Done: `Launcher::main` finds the install from its own path, counts a graphical start of a release on trial,
    and starts the release. Command-line starts such as `--version` or `mcp` pass through: `exec` on Unix, the
    launcher's console and exit code on Windows. The release reads `Launched::from_env` and calls `set_app_id`
    for its AppUserModelID.
  - Done: a graphical start runs the release as a child and waits (`launch/watch.rs`). SIGHUP, SIGINT and SIGTERM
    reach the release once, from the launcher (`unix.rs`); on Windows Ctrl+C, Ctrl+Break, close, log-off and
    shut-down post WM_CLOSE to its windows, and no console window stays (`windows.rs`). The launcher exits with
    the release's code, 128 + N for signal N.
  - Done: an exit with `RESTART_CODE` (75) starts the current release again, counting its trial; restarts in a
    row are bounded (`Watch::restarts_max`). `Launched::watcher` and `restart_code` tell the release.
  - Done: an exit that is no quit (a signal other than a stop request, an abort, a code not in `exit_codes`) writes
    a crash note `ROOT/crashes/TIME-RELEASE.toml` (time, release, exit, stderr tail), named in `state.toml` until
    `crash::take_unseen` reads it once. Notes are kept to `Watch::crash_notes_max` (8).
  - Done: a start that meets a busy program file (`ETXTBSY`, a sharing violation) tries again, 6 times at most.
  - Done: on Windows `NUL` takes the place of standard handles that name nothing, as inherited or once the console is
    let go of (`windows.rs`), so the release starts whatever the launcher inherited.
  - Done: `Install::place_launcher` (`place.rs`) puts a release's launcher in place of the running one in the root; on
    Windows the running one is renamed to `NAME.oldN.tmp` first, and removed once nothing runs it.
  - Code: `ve_launch/src/` (`install.rs`, `state.rs`, `flat.rs`, `trial.rs`, `crash.rs`, `place.rs`, `launch/`, `launched.rs`).
  - Tests: unit tests in `crash.rs`, `launch/`; `ve_launch_fixture/tests/it/starts.rs` starts copies of a launcher
    and fake releases (good, crashing, failing their self-check, missing) in scratch installs, in both layouts;
    `watch.rs` covers a clean quit, a panic, an abort, a kill, the note bound, restart codes and stop requests, and on
    Windows a restart after the console is gone and a start on dead standard handles.
    `.github/workflows/windows.yml` runs them, ve_release's layout tests and clippy on windows-latest.
- ✅ **CHR-51 background-updater**: `ve_self_update::SelfManaged`, the updater of an app that installs itself, and
  the source of `ve_update::UpdateBar` for it.
  - A thread of its own takes the commands and owns the install's files; a check and a download each run on a thread
    beside it, so a command is handled at once whatever the network does (CHR-71). The UI reads the last `View` and
    sends commands through a bounded channel without waiting. Dropping it never joins, so a hanging request never
    holds a quit.
  - Commands while a download runs: a switch, `mark_good` and `fail` take effect at once. A check does nothing. Mode
    off ends the download, another channel ends it and checks that channel at once, and what arrived is kept;
    under notify it goes on; the timeouts and limits count from the next try.
  - Checks `start_delay` (30 s) after the start, then every `check_interval` (24 h), and on Check for updates.
    One GET of `CHANNEL.json` and its `.minisig` per channel read; beta reads stable too. A 404 on a channel's
    manifest means it has no release yet, not a failed check: beta then falls back to stable's.
  - Settings (serde, JSON schema): `mode` (download, notify, off), `channel` (stable, beta), `check_interval`,
    `keep_releases`, `download_max` (512 MiB), connect, manifest and stall timeouts, `retries_max`, `retry_wait`.
  - Replay: the serial per channel sits in `ROOT/updates.json`, written atomically under a lock; a lower one is
    refused across restarts. A malformed file is an error, not a fresh start.
  - Download over rustls (ring, WebPki roots; plain HTTP only to loopback, redirected only
    there) into `ROOT/downloads/`, through `PayloadCheck` chunk by chunk, with progress; then unpack into a new release
    folder, switch (the new release starts on trial), prune and, on Linux, `place`. A failure changes nothing
    that runs; the part file stays to go on from (CHR-71). Releases in `failed`, kept already or not newer are not fetched.
  - `mark_good` of the good release puts its launcher (`Config::launcher_file`) in place of the one in the install's
    root, so on Windows a fix of the launcher arrives with an update. A release on trial leaves it.
  - `detect` tells a managed install by the program's path; a development build or a distribution's package
    (`Config::packaged`) gets a bar with its version only.
  - `Config::keys` `None`, a build without its release keys: no scheduled check, Check and Download do nothing,
    and the bar's check and about line say why. Kept releases, switch, `mark_good` and `fail` work as with keys.
  - Code: `ve_self_update/src/` (`managed.rs`, `worker/`, `fetch.rs`, `record.rs`, `schedule.rs`, `settings.rs`).
    Tests: unit tests per module; `ve_self_update/tests/it/` on a loopback HTTP fixture (`server.rs`): an update
    at the start, notify then Download, no network, a server that never answers, a stalled download, a bad
    signature, short, broken off, oversized and altered bodies, a release over `download_max`, a replay after a
    restart, a failed trial release, beta against stable, a channel with no manifest yet, switch and a failed
    self-check, a build without keys (no request, switch works), a development build.
- ✅ **CHR-71 update-resume**: a person's switch wins over a download, a broken download goes on where it was, and the
  bar and menu say what happens to the newest release. On CHR-51 and CHR-9.
  - Choice: a switch to anything but the newest release is kept in `ROOT/choice.json`. Newer releases are then
    downloaded, added and offered ("0.36.1 is ready", Switch), never switched to, across restarts. It ends with a
    switch to the newest or Follow updates. Launchers and apps of older releases ignore the file, so an older app
    that runs still updates by its own rules. An unreadable file holds until the person chooses.
  - Resume: a download that ends early keeps `downloads/ID-SIZE-SHA256.part`; files of any other name are swept and
    links are removed, never followed. The kept bytes go through `PayloadCheck` again, then a Range request asks for
    the rest. Only 206 with the exact Content-Range is gone on with, else it begins again from 0. A resumed file with
    a wrong SHA-256 is dropped and downloaded once more. Redirects are followed hop by hop, each with the Range
    header: HTTPS to HTTPS, loopback to loopback.
  - After a network error or a 5xx answer it goes on by itself, `retries_max` (5) times, 5 s to 21 min apart; the
    count starts anew once another MiB arrived. After that the next check goes on.
  - Pause keeps what arrived and holds until Resume or Download now, across restarts (`choice.json`).
  - Shown: speed over 10 s and a coarse time left, changed once a second in a space that keeps its width; stalled
    after 5 s without a byte; the wait before the next try. The newest release has a row in the menu: "downloads in
    20 s", "downloading 12 %", "paused", "failed its trial here"; a kept one says "newest, ready" in its own row.
    A quit asks nothing for a download.
  - Code: `ve_self_update/src/` (`choice.rs`, `stored.rs`, `pace.rs`, `fetch.rs`, `worker/mod.rs`, `worker/part.rs`,
    `worker/show.rs`), `ve_release/src/view.rs` (`Newest`, `Fate`, `Line`), `Layout::switch_if`,
    `ve_update/src/progress.rs`. Tests: `ve_self_update/tests/it/choice.rs` and `resume.rs` on the loopback fixture,
    `ve_update/tests/it/progress.rs` (snapshots `update_menu_*`), unit tests per module.
- ✅ **CHR-73 nightly-channel**: a third release channel with a key of its own, for an app that embeds that key. On
  CHR-47 and CHR-51.
  - Key: `Keys::with_nightly` gives the app the channel. The channel asked for picks the key: the nightly key counts
    for nightly alone, the release key never does there. The backup key counts there too, so one nightly signed with
    it carries the app over to a new nightly key. A nightly key equal to one of the others is refused.
    An app without it has no such channel (`Keys::has`), asks for no manifest there and says so.
  - Version: `X.Y.Z-nightly.YYYYMMDD.N`, read by `Nightly::of`; the manifest's serial must be the one that follows
    from it (`Nightly::serial`). A stable or beta manifest with a nightly version is refused. So is a nightly dated
    more than two days ahead (`Refused::Ahead`), before anything of it is kept.
  - `Channel::manifests`: nightly reads only `nightly.json`, stable and beta never read it, so no update changes the
    channel.
  - A person's choice of the channel moves the install to or from nightly at once, also to a release that semver
    orders lower, and to a kept one without a download. A manifest older than the last one seen on that channel
    stays refused. A switch to a kept release of the other kind holds.
  - An install leaves nightly only because a settings file that reads names another channel. The app says what names the
    channel (`Settings::channel_from`): with `Unread` the install stays on its channel, with `Elsewhere` (a default, a
    variable, a flag) it stays on nightly, and the bar says why.
  - A nightly installed by hand follows nightlies until the setting changes, also where the app never kept a channel. A
    stable or beta install whose settings name nightly moves there at the first start.
  - What was seen on nightly sits in `ROOT/updates-nightly.json`, the highest serial per key: older releases refuse an
    `updates.json` that names the channel.
  - `ve-release manifest --channel nightly` writes one; `ve-release sign` refuses a nightly, its build service signs it.
  - Code: `ve_release/src/manifest/` (`nightly.rs`, `keys.rs`, `mod.rs`), `ve_self_update/src/` (`record.rs`,
    `worker/`). Tests: `ve_release/tests/it/nightly.rs` (each key against each manifest and channel),
    `ve_self_update/tests/it/nightly.rs`, `ve_update/tests/it/badge.rs`, the property in `fuzz/props/manifest.rs`.
- ✅ **CHR-74 manifest-texts**: a release manifest carries a few texts for the app, such as a signed list, so the app gets
  them with the check for updates that runs already. On CHR-47, CHR-51 and CHR-56.
  - `Manifest::attached` (`Attached`): texts by name, at most 8 and 32 KiB together, each held to the limits before it is
    copied. A manifest over them is refused whole. Schema 1 stays: a reader from before the field ignores it.
  - `Config::attached` (`OnAttached`) is called on the check's thread for each manifest read, once signature, app, channel
    and serial were accepted and the serial was recorded, also without a newer release. A refused check gives nothing.
  - The updater reads none of the texts. On nightly the build service's key signs them, so a text only a person's key may
    speak for has a signature of its own.
  - `ve-release manifest --attach NAME=FILE` writes them. `ve-release sign` keeps those of the published manifest that the
    draft has no other of.
  - `ve-release attach --channel stable|beta NAME=FILE...` signs the published manifest anew for the same release: the
    next serial, the same questions as `sign`, the fixed `manifest` release alone. `sign` of that release then says it is done.
  - Limit: a nightly's serial follows from its version, so its texts change with the next nightly only.
  - Code: `ve_release/src/manifest/attached.rs`, `ve_self_update/src/managed.rs`, `ve_release_cli/src/attach.rs`,
    `ve_release_cli/src/sign/attach.rs`. Tests: `attached.rs` in `ve_release/tests/it/` (with the frozen older reader in
    `before/`) and `ve_self_update/tests/it/`, `ve_release_cli_fixture/tests/it/attach.rs`, `typed.rs`.
- ✅ **CHR-72 state-by-part**: a saved state is read down to the single field; what does not read falls back alone.
  - `ve_shell::saved::read` tries each field, map entry and list element. It returns the value, what did not read
    (`Unread`) and what to save beside it (`Carried`): fields this build does not know, and old values with what stands in
    for them. A build that reads them gets them back, unless the person changed the field since.
  - `Shell::keep_unread` keeps what did not read under `ve_shell_unread`, the newest 32 values and 512 KiB at most, and
    names it in one message on the bottom bar. A value told once is not told again.
  - The chrome's state no longer depends on the app's `layout_version`, which is about the tiles.
  - `ve_app::settings::Saved` reads an app's own settings in eframe's storage the same way, in eframe's format.
  - Code: `ve_shell/src/saved.rs`, `ve_shell/src/state.rs`, `ve_app/src/settings.rs`. Tests: unit tests there,
    `ve_shell/tests/it/storage.rs`.
- ✅ **CHR-52 release-manifest-cli**: `ve_release_cli` (bin `ve-release`), the owner's and a release workflow's CLI
  on `ve_release::manifest`. `ve-release manifest --app --channel --version --commit --serial --base-url
  [--notes-url] [--published] [--launcher-version] [--out] TARGET=FILE...` measures and hashes each built package
  streamed (never read whole), sets its URL to the base URL and the file's own name, and writes the unsigned
  manifest's JSON to `--out` or stdout. `ve-release sign` is CHR-56.
  - Done: refuses what `Manifest::to_json` refuses, a missing file and a duplicate target, with a typed error; a
    round trip through `Manifest::parse` gives back the right sizes and digests.
  - Code: `ve_release_cli/src/manifest.rs`. Tests: unit tests in the same file.
- ✅ **CHR-55 crash-notice**: `ve_update::CrashNotice`, the last run's crash as the launcher noted it (CHR-50), first in
  the update bar at the next start: "APP closed unexpectedly AGE: EXIT.", the same on every OS.
  - `CrashNotice::take` reads the unseen note once (`ve_launch::crash::take_unseen`); `UpdateBar::crash` shows it.
  - `REOPEN` calls the hook the app fills with `CrashNotice::reopen` (its saved workspace), off with the reason
    without one. `CRASH_NOTE` lists release, exit, file and stderr tail, with Copy and Open file. `DISMISS` hides it.
  - In the app bar (`UpdateBadge`) it is one row: the buttons, and the sentence cut where they leave no room.
  - Code: `ve_update/src/crash.rs`. Tests: `ve_update/tests/it/crash.rs` (snapshot `update_bar_crash`).
- ✅ **CHR-56 release-signing**: `ve-release sign --app --repo --version --keys DIR KEY [--workflow] [--wait]
  [--yes | --dry-run] [--gh]` signs a draft release on the owner's PC and publishes it, through the `gh` command
  logged in as the owner.
  - KEY is one of: `--secret-key FILE` (`-` for stdin) with `--passphrase-stdin` or a typed passphrase;
    `--key-database FILE` or `--key-database-env VARIABLE` with `--key-entry` and `--key-attachment`, read from
    KeePassXC through `--keepassxc-cli` (`vc_release_key`).
  - The key: a stock `minisign -G` secret key, encrypted; an unencrypted one is refused. Passwords and the key are
    held in zeroized memory, never an argument, in the environment, printed or written. The key must be
    `release.pub` or `backup.pub` of `--keys`, the files the app embeds.
  - Whatever is missing is named before any `gh` call: the keys folder, the variable, the database, its program, the
    key file, a terminal. A key with its passphrase on stdin opens there too.
  - The person acts at yellow frames (`vc_prompt`): the database's password, the key's password, the question to
    publish. The first shows app, release, repository, channel, serial and the manifest's SHA-256, after every check.
    A typed character shows a `*`; a wrong password can be typed again, 3 tries in all.
  - No is the default answer and exit 0: nothing is uploaded, and the command to go on later is printed. `--yes`
    answers for a script. Without a terminal a run that would ask is refused.
  - Each slow step is a `vc_steps` line with a spinner, then its duration.
  - Downloads run side by side (`DOWNLOADS_MAX` 4), each with a bar: amount, speed, time left, or how long nothing has
    come; without a terminal a plain line once a minute. The first that fails ends the others and is the error.
  - Finished downloads stay in the user's cache folder (`ve-release/OWNER/NAME/TAG`, mode 0700, one run at a time) and go
    once the release is published. A kept file is used only when its SHA-256 is the `digest` GitHub lists now; a link,
    another digest or none means a new download (a `gh` as old as 2.46 lists none). Every check runs on kept files too.
  - The draft: `vVERSION`; a `-beta.N` version is the beta channel and must be a pre-release, any other pre-release
    part is refused. Every asset is downloaded (at most `ASSETS_MAX` 64, each `ASSET_MAX` 1 GiB, plain names only)
    and its size and listed SHA-256 checked. `gh attestation verify` checks each but the `.sha256` files: built by the release workflow
    from the tag, on a hosted runner. Each `.sha256` must name and match its package; the manifest must name the
    app, channel and version, and each target's URL must be the release's own download of an asset with the
    manifest's size and SHA-256.
  - The serial rises above the channel's published manifest, which is checked as the app checks it; a newer
    published version is refused. The manifest is signed as `minisign -S` signs (pre-hashed, `timestamp` and
    `file` in the trusted comment) and checked with `ve_release::manifest::check` for every target.
  - Then the signature (and the manifest when its serial rose) goes on the draft, the draft is published (the latest
    release only on stable), and `CHANNEL.json` with its `.minisig` goes on the fixed `manifest` release (created
    when missing, never the latest). A run stopped after the publish resumes there, without the key, after a yes; a
    release whose channel is at it already is said to be done, and nothing is asked. An
    older published release never rolls the channel's manifest back. `--wait` waits for the tag's workflow run
    first; `--dry-run` stops before the upload.
  - Code: `ve_release_cli/src/sign/` (`mod.rs` the flow, `args.rs`, `check.rs` the draft's files, `downloads.rs`, `kept.rs` the
    cache folder and what holds there, `secret.rs` the key's
    sources, `person.rs` the frames and questions, `forge.rs` the host's port, `gh.rs` it on `gh`). Tests: unit tests per module;
    `ve_release_cli_fixture/tests/it/` runs the binary against a fake `gh` and a fake `keepassxc-cli` with throwaway
    keys in scratch folders, `typed.rs` in a pty with typed passwords and answers:
    stable, beta, a raised serial, the backup key, a dry run, a resume, `--wait`; refused: a failed attestation,
    a package against its checksum or the manifest, an older version, a rollback, a wrong passphrase, an
    untrusted or unencrypted key, a stable version on a pre-release, a missing release. No passphrase or key reaches the
    output, the host or the work folder. Signatures are checked with `check` always, with stock `minisign -Vm`
    where it is on PATH. `downloads.rs`: four at once, one that fails, kept files used, refused and deleted. Drift tests
    hold the fake `gh` to the real one: the flags in its `--help`, a download that grows on the disk, a cut one.
    `.github/workflows/release-sign.yml` runs them on Ubuntu with minisign installed and `MINISIGN_REQUIRED` set,
    so there a missing minisign fails instead of skipping.
- ✅ **CHR-70 web-publish**: a release's web build on its site, from the owner's PC: the last step of `ve-release sign` with
  `--web-host`, and alone as `ve-release web-publish --version`, which also moves the site back to an older version.
  - Options: `--web-host --web-port --web-user --web-folder`, `--web-entry PATH[=LIBRARY]` for each entry point (`{api}` for a
    version X.Y), `--web-key-env VARIABLE`, `--web-later COMMAND`, `--web-ssh`, `--web-rsync`.
  - The build is the asset `APP-VERSION-web.tar.gz`: `manifest.json` and the files it names, in `app/VERSION/` or an entry
    point. It passes the digest, attestation and checksum checks of the other assets. The release's manifest must be signed
    with a key of `--keys`, and the attestation must name the commit of that manifest. Links, paths elsewhere, unnamed
    files and a compressed twin of an entry point refuse it whole (`LIMITS` in `bundle.rs`).
  - The server needs `rrsync -wo -no-del` for the upload user, no reading and no deleting: a dry run by checksum tells what is
    there. ssh signs in once, asks for the key's passphrase itself, and rsync runs through that connection. The server's key must
    be in `known_hosts` already, whatever the ssh config says, and the upload key goes into no agent.
  - A file of a published version that differs on the site ends the step. The missing files go first, with a bar, and are
    compared again; the entry points move last, each with one rename. A broken upload goes on inside a file.
  - An entry point with a LIBRARY moves only when the build's manifest names that library at X.Y or newer. The others go on.
  - In `sign`, a yes to the release covers its site. No key, no site or a broken upload leave the release good: the reason
    and the command for later are said, and the exit is 0. A beta moves no site. `--dry-run` lists what would change.
  - Code: `ve_release_cli/src/sign/web/` (`mod.rs` the flow, `bundle.rs`, `entry.rs`, `site.rs` ssh and rsync, `args.rs`). Tests:
    `ve_release_cli_fixture/tests/it/web.rs` on a scratch site (`site.rs`) behind the real sshd, rrsync and rsync, joined
    by a pipe; `SITE_REQUIRED` fails them where a program is missing.

## Bit layouts (`BITS`)

Every bit of a buffer or a register, coloured by the field that holds it, for analyzers and controllers of
low-level data (`ve_bits`, README there). The look follows the `bits` figure of the WireWeaver book ("Where each bit
goes"). A web crate: no clock, threads or files.

- ✅ **BITS-1 bit-layout-model**: `Layout` of `Field`s over a buffer, checked, with values read, written and typed.
  - A field: name, `Kind` (header, tag, flag, value, coded, padding, skipped), `Span`s of bits (more than one for a
    split field, e.g. a length read from the back), `Endian` across bytes, `Interp` (unsigned, signed, bool, named
    values, bits), depth, type, text shown in place of the number, note, `Access` (read-only with a reason).
  - `BitOrder::MsbFirst` (ShrinkWrap, CAN Motorola) or `LsbFirst` (CAN Intel, a register's bit numbers).
  - `Layout::new` refuses overlaps, empty spans, numbers over 64 bits and more than `LEN_BYTES_MAX` bytes or
    `FIELDS_MAX` fields (`LayoutError`).
  - `raw`, `set_raw` (only the field's bits change), `value`, `display`, `flip`, `bit`; `parse` takes decimal, `0x`,
    `0b`, `0o`, a name or `true`/`false`, with the range in its error. A short buffer is an error, never a panic.
  - Code: `ve_bits/src/layout/`. Tests: `layout/tests.rs` (the book's reading, both orders and endians, split spans,
    64-bit fields, bad layouts, parsing).
- ✅ **BITS-2 byte-strip-view**: `BitStrip` draws bytes as eight bit cells, most significant on the left, the hex under
  each, wrapped to the width with row offsets.
  - Drawn as the docs' `bits` figure: each kind's soft fill with its digits in the kind's ink (`kind_colors`, the
    theme's figure pairs, THM-21), a bar where a field starts (on the side its first bit faces), skipped bits
    hatched, the hex under each byte at the digits' size. The cells keep inside the byte's rounded box, bars
    included (`Cells::paint_box`, shared with the registers). Highlight by colour only: the lit field brighter,
    the bit under the pointer in its colours swapped. Missing bytes dashed; bits in no field dim.
  - Tooltips: bit, byte and position, field, kind and value, what a click does; on the hex the byte in hex, decimal,
    octal and binary. Hex digits are capitals everywhere in ve_bits. With `editable` a click flips the bit; a read-only field's bits stay and say why.
  - Only visible rows are laid out and painted. Each byte is an accessibility node (`byte 6: 0x80`).
  - Code: `ve_bits/src/strip.rs`. Tests: `ve_demo/tests/it/bits.rs` (`every_byte_is_named_with_its_hex`,
    `a_short_buffer_shows_its_missing_byte`, `a_click_flips_the_bit_under_it`).
- ✅ **BITS-3 register-word-view**: `BitRegister` draws words of 8 to 64 bits (`Word`) as a datasheet does: bit
  numbers above, cells, field names below (written upwards where a field is too narrow), the word's hex at the right.
  - `LsbFirst` makes a word little endian with bit `n` the layout's bit `n`; `MsbFirst` a big-endian word. A word
    wider than the room splits into rows of 32, 16 or 8 bits.
  - Hover, tooltips and editing as in the strip. Each row is an accessibility node (`word 0 bits 31-0: 0x8045_800D`).
  - Code: `ve_bits/src/register.rs`. Tests: `a_read_only_bit_does_not_flip`, `the_register_view_names_its_rows`.
- ✅ **BITS-4 field-table-editing**: `FieldTable` has one row per field (first bit, bits on the kind's colour, name
  indented by depth, value, type and note); `Legend` the kinds used; `BitFigure` puts a summary line with the bytes
  as hex to copy, the strip or the registers (`View`), the legend and the table together.
  - Looks like the docs' table: hairlines between rows, names as code, bits on their kind's colours; the app's text
    size, whatever the bits' scale.
  - Editing: a number is typed in (Enter sets it, Esc drops it, a wrong one keeps its message under the box), a flag
    is a check box, named values a drop-down. Read-only fields' controls are disabled and say why.
  - Views with the same `id_salt` light up the hovered field in each other; `highlight` lights one from outside.
    `BitsResponse` gives the hovered field and the `Edit` made, with the bytes before it for the app's undo.
  - ve_demo's Bit layouts page: a WireWeaver reading, a UART control register, a CAN frame that can arrive short; Undo
    in each frame's footer.
  - Code: `ve_bits/src/table.rs`, `figure.rs`. Tests: `a_typed_value_sets_the_field`,
    `a_value_out_of_range_says_so_beside_the_field`, `hovering_a_row_names_its_field`, snapshots `demo_dark`,
    `demo_light`.
- ✅ **BITS-6 bit-view-scale**: `BitStyle::scale` (`with_scale`, `SCALE_MIN` 0.5 to `SCALE_MAX` 4) grows the drawn
  bits (cells, gaps, digits, hex, bit numbers, names) of the strip and the registers apart from the app's zoom; the
  summary, legend and table keep the app's text size.
  - Feature `serde`: `BitStyle` as serde types, so an app keeps its size with its settings; a scale that is no
    number reads as 1.
  - The demo's Bit size slider (starts at 150 %) and Reset to 100 %, a System / Dark / Light switch, and a grip on
    each frame's corner to see the bytes wrap, a register split into rows and the body scroll.
  - Code: `ve_bits/src/look.rs` (`resolved`, `scale_ui`). Tests: `the_scale_grows_the_bits`, snapshot `demo_dark` at
    150 %, `demo_light` at 100 %.
- ✅ **BITS-7 nibble-octal-grouping**: `BitStrip::grouping` (and `BitFigure::grouping`) splits each byte of the strip:
  `Grouping::Bytes` one box with two hex digits, `Nibbles` two boxes of four bits with a hex digit each, `Octal` boxes
  of two, three and three bits with an octal digit each (`0o245`).
  - Each part is a box of its own, rounded as a byte is, `BitStyle::group_gap` apart; bytes keep `byte_gap`. Clicks
    and hover find the bit across the gaps. Registers keep whole bytes.
  - The demo's Bytes / Nibbles / Octal switch beside the Bit size slider.
  - Code: `ve_bits/src/strip.rs` (`Grouping`, `parts`). Tests: `strip::tests`, `a_click_in_an_octal_part_flips_its_bit`,
    `split_bytes_are_wider_by_their_gaps`, snapshot `groupings`.
- 📋 **BITS-5 wireweaver-explain-adapter**: a `Layout` from what `ww_self::explain` read (`Part`: front bits, back
  nibbles, kind, label, type, value), so `ww explain` and a WireWeaver analyzer show any message this way.
  - Lives in wire_weaver, next to `ww_self`; vhrd_egui stays free of wire_weaver.

## Device panels (`DEV`)

What the panel of a device (a sound card, a bus, a port, a probe) is made of (`ve_device`, README there). Every part
draws what the app passes and hands back what the person asked for; none talks to a device. A web crate.

- ✅ **DEV-2 controls-in-every-state**: twelve kinds of control in ten states each, and a panel around them. Supersedes DEV-1.
  - `WireSwitch`, `Wire`, `PlugEnd` (a switched path in a `wire_row`, or laid out by the panel), `Value` of a `Number`
    (on exact_units), `LimitBar`, `WordSwitch`, `PanelButton`, `Choice`, `Tile`, `Dip`, `Pin`, `Lane`, `Steps`,
    `TextEntry`, `Tick` (one of several that go together), `ContactBox` (a switch in a box of its own), `row`.
  - `PanelCard`: who the device is, how it stands, `Section`s and `block`s, and a foot line that also says what the
    device never offers. The foot is always there, so a line that comes moves nothing.
  - One `State` for all: ready, busy with a share, not read, not now, gone, warning, trouble. `Asked` gives back what
    the person wants; the value changes when the device answers.
  - `Kind`: one colour (THM-60), one sign and one name per kind of value. `link` lights up everything about one value.
  - With the pointer on an item of a `Choice` the whole control is lit, also while it takes no click, so nothing flickers.
  - A sample of a `Lane` that is not a number leaves its place empty.
  - `TextEntry::wrapped` grows by lines, for notes (`TextField::wrapped`).
  - Tab, Enter and the arrow keys work every control; names, values and reasons reach a screen reader.
  - Smaller forms of a panel: `PanelLine`, 28 points with the one control used most (when the room gets short the second
    fact goes, then the lane, then the name), and `Strip`, 64 points for a narrow edge.
  - The example to copy: `gallery/power.rs`, a whole panel on plain data that gives back what was asked for;
    `gallery/small.rs` has the same device as lines and as a strip.
  - Code: `ve_device/src/`, a file per control; `gallery.rs` is the demo page `device`. Tests: `tests/it/behaviour.rs`,
    snapshots `states`, `cards`, `power`, `lines` and `strips`.

- ✅ **DEV-3 board-picture**: a circuit board as it lies on the bench, and the contacts of a USB-C plug where they sit,
  in the colour of what they carry (`BandTone`).
  - `Board`: the outline, parts, contacts and holes in millimetres, the outline and the line work as SVG paths; a path
    that cannot be read is a `PathError`. Built once, outside the frame.
  - A `BoardPart` is a box, or has the outline of its `shape`. `header` is a row of pins, `pin` and `first_pin` place
    pins anywhere, such as two rows.
  - `BoardPicture` colours contacts, copper and chips, and names the pins of a header. `BoardShown` puts names and
    tooltips on parts and contacts and says where a millimetre is on the screen, so a control can sit there.
  - `PlugFront`: 24 `PlugContact`s, each with a tooltip; `turned` shows the plug the other way round.
  - Unread and gone take every colour away, as on all parts.
  - Code: `ve_device/src/board/`, `plug_front.rs`; the example is `gallery/board.rs`. Tests: `board/` units,
    `tests/it/behaviour.rs`, snapshots `board_*`.

- ✅ **DEV-4 back-flow-and-totals**: a lane that goes below zero, and charge and energy as numbers, for a meter.
  - `Lane::bottom`: the value at the lower edge. A line at zero shows when the span holds both signs, and the area under
    the trace starts there. The app passes the span, so it stays while the values move.
  - `Number::amp_hours` and `watt_hours` take coulombs and joules: two decimals in mAh and mWh, three from 1.2 Ah and
    1.2 Wh. The units are declared in `number.rs`, as exact_units has neither.
  - `Value` keeps the room of `mAh` and `mWh` when the prefix goes.
  - Code: `ve_device/src/lane.rs`, `number.rs`; the example is `gallery/meter.rs`. Tests: units there,
    `tests/it/behaviour.rs`, snapshots `meter_*`.

- ✅ **DEV-6 numbers-on-fields**: a `Number` is a `ve_dash::Reading` (DASH-28): one way to write a live number.
  - The prefix changes with the field's margin. Milli stays the smallest prefix (`Reading::least`).
  - The memory of a `Value` belongs to its name and what it is about, so a value and its limit keep a width each.
  - `Number::from` takes any `Reading`, for a unit or a precision the ready-made ones lack.
  - Code: `ve_device/src/number.rs`. Tests: units there.

## Style book (`BOOK`)

How our panels look: a page per topic with a picture in dark and light, when to use a part, when not, and its code
(`style_book/`, `just book` into `site/`, opened from the folder). The rules stay in docs/ux-guide.md, linked.

- ✅ **BOOK-1 style-book-pages**: the states of every control, how to compose a panel, colours, type and numbers,
  buttons, menus, tooltips and
  timeline heads. The pictures and the code shown come from the tests in `ve_demo/tests/it/style_book/`;
  `just book-pictures` draws them again. Track heads, the lane menu and the item card are eventfull's: the book links
  to their drawings.

## Graph canvas (`GRAPH`)

A generic graph canvas (`ve_graph`, README there): the caller gives ids, labels, colours, sizes and tooltips; the
crate lays the graph out and draws it. First user: the agent graph of a work dashboard (sessions as nodes, PCs
as clusters, channels as hyperedges). A web crate: no clock, threads or files.

- ✅ **GRAPH-1 graph-data-model**: `Graph` of `Node`s, `Edge`s and `Cluster`s with the caller's ids, labels,
  tooltips, colours and sizes.
  - A node: `NodeId`, label, tooltip, colour, radius (within `RADIUS_RANGE`), `NodeKind` (point or group hub),
    cluster. An edge: ends, tooltip, colour, width, `directed`, `dashed`, `strength`. A cluster: id, label,
    tooltip, colour.
  - `Graph::hyperedge`: a group as a hub node with one member edge per `Member`, ten edges for a group of ten.
  - `Graph::problems`: duplicate ids, edges to unknown nodes, unknown clusters, self loops, more than
    `NODES_MAX` (2000) nodes or `EDGES_MAX` (20000) edges; the canvas lists them under a fold and leaves them out.
  - `EdgeId`: an edge's ends and its place among the edges between them, stable across rebuilds.
  - Code: `ve_graph/src/model.rs`. Tests: `model::tests`.
- ✅ **GRAPH-2 force-directed-layout**: `Layout`, own code: springs on edges, repulsion between all pairs, each
  cluster pulled to its centre, gravity, cooled from hot to still as d3-force does (`Params`, every force a field).
  - Collisions between nodes and the separation of cluster outlines (and of nodes outside clusters from them) are
    position corrections apart from the heat, so they hold once cold. `Phase`: moving, settled, or stopped after
    `STEPS_MAX` steps.
  - Nodes keep their places by id across `sync`; new ones start in their cluster or at their neighbours, and the
    layout warms only a little. `pin` holds a dragged node; `restart` lays out again. Deterministic.
  - `advance(dt)`: 600 steps a second, at most `STEPS_PER_FRAME_MAX` steps and `PAIRS_PER_FRAME_MAX` pairs a
    frame, none once settled.
  - 50 nodes in 5 clusters settle in under 300 steps, half a second at 600 steps a second.
  - Code: `ve_graph/src/layout/`. Tests: `layout/tests.rs` (settles and stays still, clusters apart, nodes not
    overlapping, nodes inside their outline, places kept across a change, pins, the frame budget, larger graphs).
- ✅ **GRAPH-3 graph-canvas-view**: `GraphView` draws the layout and takes the input.
  - Cluster outlines with labels, edges bent apart where two join the same nodes, arrow heads, dashes; points as
    circles, group hubs as hollow rounded squares; labels from `LABELS_ZOOM_MIN` (50 %) and on lit nodes.
  - Scroll or pinch zooms at the pointer (`ZOOM_RANGE`), dragging the background pans, dragging a node moves it
    while the rest follows. The camera follows the graph until the user pans or zooms; Fit or a double click
    follows again.
  - Hover lights the item with its neighbours (a cluster with its nodes) and dims the rest; tooltips name the
    item, the caller's text and what a click does. A click selects, Esc clears; `GraphResponse` gives hovered,
    clicked and whether the selection changed. `highlight` lights an item from outside.
  - Overlay: Fit, Re-layout, the zoom, the layout's state with steps and heat, the problems under a fold.
  - Each node is an accessibility node named by its label; the canvas says its counts.
  - The canvas under the overlay takes no pointer; a camera that reached its fit stops repainting.
  - Code: `ve_graph/src/view/`. Tests: `view::paint::tests`, `ve_demo/tests/it/graph.rs` (hover tooltips of a
    node and an edge, click and Esc, scroll zoom and Fit, the problems fold).
- ✅ **GRAPH-4 agent-graph-demo**: the demo page `cargo run -p ve_demo -- --page graph`: sessions on 1 to 8 PCs
  (clusters), parents, shared files and tasks as edges, three channels as hyperedges.
  - Sliders for the PCs, the sessions per PC and every force; Churn swaps a session every 5 s as a rebuilding
    dashboard would; Keep it moving holds the heat.
  - Measured on screen: the last settle (ms, steps, frames), the frame rate and worst frame, the canvas's CPU
    time a frame. A card for the selected item.
  - Code: `ve_demo/src/pages/graph.rs`. Tests: `the_demo_graph_settles_within_a_second_at_sixty_frames`.
- ✅ **GRAPH-5 calm-hover**: dimming starts after the pointer rests on one item (`GraphView::hover_delay`, 150 ms)
  and fades in and out over `hover_fade` (120 ms).
  - The hovered item sticks while the pointer stays within `HOVER_STICK` (10 points) of a node or edge, so a moving
    layout or a pointer between two nodes does not flip it; a cluster gives way at once. `highlight` skips the delay.
  - `GraphView::dimming` reads the fade; `GraphResponse::animating` says whether a frame was asked for.
  - Code: `ve_graph/src/canvas/hover.rs`. Tests: `canvas::hover::tests`, `ve_demo/tests/it/graph.rs`
    (`the_hovered_item_holds_near_it_and_the_rest_dims_after_the_delay`).
- ✅ **GRAPH-6 edge-flow**: `Edge::flow(per_minute)`: dots move along the edge from `from` to `to`, faster and
  denser as the rate grows (log scale, capped at `FLOW_RATE_CAP`, 1000); 0 draws a still edge.
  - The phase is kept per `EdgeId` (`GraphView::flow_phase`), so a changed rate changes the speed without a jump.
    A repaint is requested only while an edge with flow is in view.
  - Demo: a rate per edge and a `flow` slider scaling them.
  - Code: `ve_graph/src/view/flow.rs`. Tests: `view::flow::tests`, `ve_demo/tests/it/graph.rs`
    (`the_flow_phase_moves_faster_with_a_higher_rate`, `a_still_graph_asks_for_no_frame_and_a_flowing_one_keeps_asking`).
- ✅ **GRAPH-7 shared-canvas**: `ve_graph::canvas`, what a canvas of any graph shares: `Viewport` (zoom, pan, fit and
  follow) on `Camera`, `Hover` over any item type, `Overlay` (controls and the problems' fold). `ve_diagram` stands on
  it too (DIAG-3).
  - Code: `ve_graph/src/canvas/`. Tests: `canvas::hover::tests`, `ve_demo/tests/it/graph.rs`.

## Layered diagram (`DIAG`)

Boxes in columns from left to right, joined by right-angled edges (`ve_diagram`, README there), for anything that flows
or depends. A crate beside `ve_graph`: that layout is a simulation which settles, this one is computed once per change.
It stands on `ve_graph::canvas` and takes `ve_device`'s `State`. First user: better_erc's diagrams. A web crate.

- ✅ **DIAG-1 diagram-model**: `Diagram` of `Node`s, `Edge`s and nested `Frame`s with the caller's ids.
  - A node: title, header colour, `Row`s of label and value, named `Port`s on its left and right, folded, dimmed, held
    in the first or last `Column`. An edge: two `End`s (node, or port), arrow, dashes, dimmed.
  - `Flow` says what a node or edge carries, `State` how far it can be believed. An edge can hold a `Switch`.
  - `Diagram::problems`: duplicates, unknown ends and frames, what is over a limit (`NODES_MAX` 1000, `EDGES_MAX`
    4000, `FRAMES_MAX` 200, `DEPTH_MAX` 8, `LINES_MAX` 64); the canvas lists them.
  - Code: `ve_diagram/src/model.rs`, `boxes.rs`. Tests: there.
- ✅ **DIAG-2 layered-layout**: `Layout`: per frame, columns, order against crossings, places, edges through channels.
  - Edges from one port share their way until they part. No edge runs through a node or a foreign frame; it enters a
    frame at a pin.
  - The same diagram gives the same picture. The order before is kept across a change; a changed value or state moves
    nothing. 300 nodes take about 20 ms.
  - Edges whose ways need more than `BENDS_MAX` bends are left out and said.
  - Code: `ve_diagram/src/layout/`. Tests: `layout/tests.rs`.
- ✅ **DIAG-3 diagram-view**: `DiagramView`: pan, zoom, fit, calm hover, selection, `highlight` from outside, as
  `GraphView`.
  - The caller keeps folds and switches: `DiagramResponse::fold_clicked`, `switch_wanted`.
  - Colours from the theme's tokens only; each status has a sign beside its colour.
  - Code: `ve_diagram/src/view.rs`, `picture.rs`. Tests: `ve_demo/tests/it/diagram.rs`.
- ✅ **DIAG-4 svg-export**: `DiagramView::to_svg`: the canvas and the SVG draw the same `Picture` of shapes.
  - The SVG names its fonts and does not carry them.
  - Code: `ve_diagram/src/svg.rs`. Tests: there.
- ✅ **DIAG-5 diagram-demo**: the page `cargo run -p ve_demo -- --page diagram`: a bench's supplies live, not read and
  away, switches that answer late, a list that lights nodes, 300 nodes; and the style book's page on diagrams.
  - Code: `ve_demo/src/pages/diagram.rs`, `style_book/diagrams.md`. Tests: `ve_demo/tests/it/diagram.rs`,
    `style_book/diagram.rs`.

## Board (`BOARD`)

A page of widgets that a person arranges: on a grid or freely in points. `ve_board` has the rules, `ve_board_ui` the hand
(README in each). It lies inside one tile; `ve_frame` stays the way to arrange tiles. First user: Scopewright's boards.
Web crates.

- ✅ **BOARD-1 grid-rules**: `ve_board::Grid`: 24 columns, places in cells, no block ever over another, outside or lost.
  - `Change` is one deed: add, remove, move, stretch, data, lock, order, fill the gaps. A block that is moved trades
    places with one of its size, takes a near free place, or makes its neighbours shrink and then give way.
  - `Kinds` name the least and the offered sizes. A locked block never moves and stops a stretch.
  - `Editor::packed`: the same blocks in 12 or 6 columns, for showing only.
  - Limits: `BLOCKS_MAX` 500, `ROWS_MAX` 1000, `COLUMNS_MAX` 64.
  - Code: `ve_board/src/grid.rs`, `room.rs`, `change.rs`. Tests: `ve_board/tests/it/` (`random.rs`: random series).
- ✅ **BOARD-2 free-page**: `ve_board::Free`: places and sizes in whole points, the order of drawing, snapping.
  - `snap_move` and `snap_stretch`: edges and centres of the other blocks and the page, else a grid of points, with the
    guides to draw.
  - Code: `ve_board/src/free.rs`. Tests: `ve_board/tests/it/free.rs`.
- ✅ **BOARD-3 undo-events-repair**: `Editor`: preview and change by the same code, 100 undo steps, redo, revert to where
  editing began; `Event`s say what is different after each.
  - `Editor::open` puts a board right and says what it changed (`Repair`). A block of an unknown kind keeps its place and
    its data.
  - Feature `serde`. The crate knows no file format; the fields map onto a cell and a span, or a place and a size.
  - Code: `ve_board/src/editor.rs`, `repair.rs`. Tests: `ve_board/tests/it/saved.rs`, `editing.rs`.

- ✅ **BOARD-4 board-hand**: `ve_board_ui::BoardView`: in use a widget gets every click; while editing a block is dragged
  by any place and stretched by its sides and corners.
  - What is seen in a drag is what letting go does: neighbours glide aside, a ghost marks the place, a sentence says what
    happens or why not. Esc gives up the drag alone. Near the edge of the view it scrolls.
  - On a block: a menu (sizes, lock, order), the gear, which asks the app, and the cross. A plus in empty cells.
    `BoardView::bar`: Edit, undo, redo, back to the start, fill the gaps, add.
  - What is in a block gets its new size once, when the block has come to rest. Only blocks in sight are drawn; a board
    at rest or out of sight asks for no frame. Motion follows the reduced-motion setting.
  - Code: `ve_board_ui/src/view.rs`, `hand.rs`, `tools.rs`, `bar.rs`. Tests: `ve_demo/tests/it/board.rs`.
- ✅ **BOARD-5 board-keyboard**: Tab picks a block, arrows move it, with Shift they stretch it, Enter opens its settings,
  Delete removes it, Shift+F10 opens its menu, Ctrl+Z and Ctrl+Shift+Z undo and redo.
  - On a free page an arrow goes one step of the grid of points, with Ctrl one point. Alt in a drag switches snapping off.
  - Code: `ve_board_ui/src/view.rs`. Tests: `ve_demo/tests/it/board.rs`.
- ✅ **BOARD-6 board-demo**: the page `cargo run -p ve_demo -- --page board`: a bench on a grid and freely, two boards at
  once, a board from an old file with an unknown kind.
  - Code: `ve_demo/src/pages/board.rs`. Tests: `ve_demo/tests/it/board.rs`.
- ✅ **BOARD-7 board-in-a-page**: a board whose blocks come from elsewhere, such as a file, inside a page of the app.
  - `Editor::rising`: after a change of places every block that is not locked rises into the gap over it; the preview
    shows it. Opening changes nothing. `Editor::step`: a step down goes past the block below.
  - `Editor::reopen`: the board from its file again after somebody else changed it; editing and rising go on.
  - `BoardView::places_only`: no adding, removing, locking or settings. `undo_of_app`: the undo keys stay with the app.
  - `BoardView::listed_order`: in use, Tab follows the order of the file.
  - `BoardView::inline`: as tall as its blocks, scrolled by the page around it, also by a drag near the edge.
  - Code: `ve_board/src/editor.rs`, `grid.rs`; `ve_board_ui/src/view.rs`. Tests: `ve_board/tests/it/grid.rs`, `random.rs`,
    `ve_demo/tests/it/board_inline.rs`.

## Ruler (`RUL`)

One ruler for the timeline of eventfull and the axes of the charts. Moved out of `eventfull_view` and
`eventfull_timeline`, which keep what knows a recording: device clocks, landmarks, folds, selection and flags. Web crates.

- ✅ **RUL-1 ruler-rules**: `ve_ruler`: what a ruler shows, in points along its axis, without egui.
  - `Grid` and `Instant`: a clock's ticks and every step of the ladder down to them, exact in whole numbers.
  - `Rung`, `ladder`, `levels`, `chain`: 1, 5, 10 up to 10 s, then minutes to days, the calendar or days; the levels
    drawn at a zoom. `comb`: each tick as long as its coarsest level is wide.
  - `label_level`: the finest level whose labels fit wherever the window stands, their shared prefix, the edge label;
    `place`: labels that fade near what takes their room.
  - `tag`: the pointer's value as exact as a point, and the place of its tag. `text`: times, dates, seconds.
  - Code: `ve_ruler/src/`. Tests: there, `ve_ruler/tests/it/`.
- ✅ **RUL-2 ruler-painter**: `ve_ruler_ui`: a comb's ticks, a row of labels and the pointer's tag, across or down, in
  the caller's colours, fonts and sizes. `PixelGrid`: a pan moves all lines by the same whole pixels.
  - Code: `ve_ruler_ui/src/`. Tests: `ve_ruler_ui/tests/it/`.

## Charts (`CHART`)

One core for every chart (`ve_chart`, README there): a `Chart` goes in, a `Scene` of shapes comes out, for a painter, for
SVG and for the checker. It knows no egui, no store and no GPU. A web crate.

- 🚧 **CHART-1 chart-core**: from a chart to its shapes, the same bits on every target (libm).
  - Scales: linear, log, decibel, angle, time, square root, reciprocal, probability, each also reversed; a second axis
    computed from the first; Smith, polar and triangle planes.
  - Ticks: main and fine lines (`Chart::fine_lines`, on by default), two numbers or more on every axis, one prefix.
    `Axis::whole`: ticks at whole values only, for counts.
  - Axes: a line out of the plot with an arrow where the values grow, its name level at the arrow, faint lines at the other
    sides. `Axis::line_at_zero`: the line across at 0. Ticks by `ve_ruler` (RUL-1), two rows of numbers for time. A name
    without room is cut on screen, and gets smaller or breaks in print (`NameFit`). A small chart drops names first.
  - `Scene::axes`: where the name and the numbers of each axis are. `Layout::tag`: the value of an axis at the pointer.
  - Marks: lines, points with errors, bars, sticks, areas, bands, regions, rules, cells, contours, circles, outlines,
    arrows, names. Panes can share an axis: residuals, pulls.
  - `Layout` keeps its panes still while values change. A name moves, is shortened, then is listed in
    `Scene::left_out`.
  - `Look::marked`: a symbol here and there along a line, so that lines differ without colour or name.
    `Axis::of_names_at`: names at values here and there. Errors too close to be told apart are drawn as one.
  - Speed: 10 million sorted points, bins or cells take under 1 ms a frame; a warm frame allocates nothing. An unsorted
    curve is simplified to a quarter of a pixel, and drawn as boxes where it is too much for a frame.
  - `hit`, `read` and `describe` for a pointer, a cursor and an agent; `check` finds the faults a chart must not have.
  - The types of `chart.rs` keep their names and meaning. New fields, marks and scales come at the end.
  - Missing: an unsorted curve of 10 million points with many turns can take a little over 1 ms.
  - Code: `ve_chart/src/`. Tests: there, `ve_chart/tests/it/` (SVG pictures), `ve_chart_benchmarks/`.
- 📋 **CHART-2 live-data**: append rows to a `Series` without making its extremes again, for a trace that is recorded
  while it is shown.
- ✅ **CHART-3 chart-painter**: `ve_chart_ui`, the widget that paints a `Scene` in the theme's colours.
  - `ChartView`: a card at the mark that is read, at most three rows until P pins it; a ring on every mark at a linked
    moment; a layer that stands out; buttons for the fine grid lines and the whole chart; `to_svg` of what is shown.
  - The wheel zooms with its key or over the numbers of an axis, a drag draws a box or moves the chart (`Drag`), the
    middle button moves, a drag of the numbers stretches their axis; `zooms` says which axes the wheel takes. The keyboard reads mark by mark, by peaks and by
    faults.
  - The wheel's keys are one type for every view of an app: `WheelKeys`, `StripKeys` and `WheelPreset` in the core, read
    by `WheelTurn`, `ChartTurn` and `StripTurn` here. These need no theme: without the default feature `view` the crate
    has nothing else, no fonts and no icons.
  - `ChartView::steer`: a `Motion` per second, as a 3D mouse gives it, pans and zooms in one step (`View::steer`), with
    the wheel's axes and limits. No dependency on `ve_spacemouse`: the app maps the device and chooses the chart.
  - `Layer::movable`: a cursor or a limit that a person drags. `Dress`: an app paints under the marks and fills the card.
    `View::is_open`: past the ends of the data. `set_heat`: an app's colours of a map. `swatch`: a look in a legend.
    `set_name`: what a chart without a title is called; `follow`: its marks in rows that were read anew.
  - A tag on each axis at the pointer with the value there, over the numbers it covers. `ChartView::axes` (`AxisSpot`): the
    place of each name and of the numbers, for a button of the app; `set_name_room` keeps room beside the names.
  - `ChartPainter` alone paints a scene; painted again, it allocates nothing. It draws plain egui meshes, which work
    with every renderer: `ve_chart` leaves only as many points as there are pixels.
  - In the core: `View`, the part of each axis that is shown; it never leaves the chart. `step`, `next_peak` and
    `next_fault`: how a keyboard goes from mark to mark.
  - Missing: a Smith chart, a polar one and a triangle do not zoom.
  - Code: `ve_chart_ui/src/`, `ve_chart/src/view.rs`, `ve_chart/src/walk.rs`, the demo's page `chart`. Tests:
    `ve_demo/tests/it/chart.rs`, `chart_axes.rs` and `chart_hands.rs`, `ve_chart/tests/it/view.rs` and `wheel.rs`, `ve_chart_benchmarks/tests/it/`.
- ✅ **CHART-4 chart-kinds-needs**: what the ready kinds need from the core.
  - `Axis::of_names`: a line for each name, as many names as have room. `Axis::folded`: a pause as a narrow band with
    its length. `Axis::text`: one value as the axis counts it.
  - `Bins::on` and `Bins::with_base`: bars on bars. `Mark::Boxes`: many boxes in one layer. `Layer::shaded`: points,
    circles and boxes in the colour of a value. `Chart::notes`: text under the panes, wrapped.
  - Missing: a frame looks at every coloured point in the pane, and reads the colour of every box in it. 10 million
    boxes in eight rows take about 7 ms a frame at 3000 pixels.
  - Code: `ve_chart/src/` (`fold.rs`, `axis_text.rs`, `ticks/names.rs`, `draw/shaded.rs`, `layout/notes.rs`).
- ✅ **CHART-5 analog-kinds**: loops as Bode plots with their margins, steps with rise, overshoot and settling.
  - `Bode`: every crossing of 0 dB and of the critical phase with its margin, the phase unwrapped; a step of over 90°, a
    gap or low coherence hides a crossing, and the chart says so. No verdict on stability.
  - `Step`: levels with their noise, rise time, overshoot, settling into a band; a reason where one cannot be read.
  - Code: `ve_chart_kinds/src/analog/`. Tests: `ve_chart_kinds/tests/it/analog/`.
- ✅ **CHART-6 timing-kinds**: edge timing, eyes with a mask, bathtubs, from edges or samples in memory.
  - Edge timing: time interval error, period and cycle to cycle over time with a histogram beside them. The clock is a
    least-squares line; it starts anew after a pause. Errors come from blocks, so they hold for wander too.
  - Eye: clock recovered, given or from a clock line; levels, height, width; each mask hit names its bit and moment.
  - Bathtub: counted part solid, dual-Dirac fit of the ends dashed. Ends that do not fall off as random jitter does are
    not extrapolated, and the chart says why.
  - `Value` (`value.rs`): a number with its standard error, for all kinds.
  - Missing: a clock recovery that follows slow wander, as a receiver's loop does.
  - Code: `ve_chart_kinds/src/timing/`. Tests: there, `ve_chart_kinds/tests/it/timing.rs` (jitter put in, pictures).
- ✅ **CHART-7 radio-kinds**: `ve_chart_kinds::radio`: the Smith chart with circles of standing wave ratio, noise, gain and
  stability (`smith.rs`, the formulas in `twoport.rs`), S-parameters with markers (`sweep.rs`, `network.rs`), the
  constellation with the faults behind its error (`constellation.rs`), the spectral mask with its margin (`mask.rs`), and
  a Touchstone reader for versions 1 and 2 without chart types (`touchstone.rs`, fuzz target `touchstone`). Tested
  against published examples, named in `tests/it/radio/`.
- ✅ **CHART-8 science-kinds**: the most used charts of chemistry, nuclear physics and materials.
  - Fit with residuals (`Fit`): line, polynomial, decay, saturation, power, Gaussian, Lorentzian; errors unknown, given or
    of counts; a 95 % band, chi-square or scatter. Checked against the certified values of NIST.
  - Calibration line (`Calibration`): detection and quantification limits, unknowns read back with their error.
  - Groups (`Groups`): a box with every point for each; no box under 5 values. One distribution (`Sample`): histogram,
    normal plot with its 95 % band, the test of Anderson and Darling.
  - Optical spectra (`Spectrum`): infrared, Raman, UV-Vis, fluorescence; absorbance or transmittance, named bands, curves
    above each other, photon energy or wavelength on a second axis.
  - Chromatogram (`Chromatogram`): area over the base line with its error, plates, tailing, retention factor, resolution.
  - Mass spectrum (`MassSpectrum`): sticks, and the isotope pattern of a formula beside the measured one.
  - Cyclic voltammogram (`Voltammogram`): peaks, their distance and ratio, half-wave potential, both sign conventions.
  - Impedance of a cell (`CellImpedance`): Nyquist and Bode, one of six circuits fitted with the error of each part.
  - Gamma spectrum (`Gamma`): energy scale, net area over its background, position and width of each line, or the
    detection limit.
  - Decay curve (`Decay`): half-life with its error, dead time, background, decay within a count.
  - Diffraction (`Diffraction`): lines of known phases, spacings, peaks of no phase, a computed pattern with Rwp, Rexp and
    chi-square.
  - A reading that the data do not allow says why, in the chart too. The equation, values and assumptions stand under the
    chart and in `notes()`.
  - Missing: calibration with weights; the Kramers-Kronig test and inductors for impedances; several scan rates in one
    voltammogram; mass spectra as profiles; the second line of an X-ray tube; peaks on a wide hump in a chromatogram.
  - Code: `ve_chart_kinds/src/science/`. Tests: `ve_chart_kinds/tests/it/science/`, `ve_chart_kinds/tests/it/science.rs`.
- ✅ **CHART-9 protocol-kinds**: `ve_chart_kinds::protocol`, and the waterfall with its spectrum in `radio`.
  - `Ladder`: messages as arrows with time running down, answer times at their bar, tries bracketed, errors crossed, late
    and missing answers marked, long silences folded with their length. Each row of a layer names its message.
  - `AnswerTimes`: histogram with percentiles and a limit over the answers one by one, the slowest named. A percentile
    needs an answer beyond it; else the chart says why it is missing. Questions without an answer are told apart.
  - `BusLoad`: stacked by the five largest addresses or ids and the rest, with peak, mean and free part over a stated
    window. Time not recorded is neither taken nor free; two frames at once count once.
  - `Waterfall`: mean power, highest level and a chosen row above the levels over time, on one axis of frequency.
  - Missing: a ladder of over 10 000 messages; the caller gives a stretch.
  - Code: `ve_chart_kinds/src/protocol/`, `src/radio/waterfall.rs`. Tests: `ve_chart_kinds/tests/it/protocol/`,
    `radio/waterfall.rs`.
- ✅ **CHART-10 chart-document**: `ve_chart_doc`: a chart as a JSON document, for agents, reports and the command line.
  - Every kind of `ve_chart_kinds` and a plain one, `lines`. Data inline, in a table within the document, or in a CSV file
    that the caller gives; units are turned into those of the field.
  - A table that the app keeps, `"data": {"table": name}`: only the columns that the chart takes are read.
  - A column of another table names it, `{"column": "gain", "table": name}`: one chart compares several, at most 64.
  - `Kind::fields` gives the inputs one by one, for an app with a form.
  - `line_at_zero` of an axis: whether the line of the other axis stands at 0. A long name is never cut.
  - Answers with a picture, with what was read as data and as text, and with every default that was taken.
  - `Schema` lists each kind with its fields, units, defaults and an example, made from the code that reads them.
  - `paper` look: white, thin lines, curves told apart without their colours, sizes in mm and pt. SVG; PNG and PDF with
    the feature `print`, in pure Rust. Named limits, errors with the field, fuzz target `chart_doc`.
  - Missing: tracks of a store as sources; error bars across and in two directions in `lines`.
  - Code: `ve_chart_doc/`; a kind: `src/kinds/` and `examples/`. Tests: `ve_chart_doc/tests/it/`, `fuzz/props/chart_doc.rs`.
- ✅ **CHART-11 chart-typst**: `ve_chart_typst`: the Typst package `scopewright-charts`, the same code as a wasm plugin.
  - A function for each kind, `chart` for a whole document, `answer` for what was read, `schema` for all of it.
  - Data as `csv()`, a text, arrays or columns; the page gives the files that a document names.
  - The width of the place and the page's font: the page measures the letters and sets the texts itself.
  - `just typst-install` puts it among the local packages. Missing: the package in the Typst universe.
  - Code: `ve_chart_typst/`, `ve_chart_typst/package/lib.typ`. Tests: `ve_chart_typst/tests/it/`.

## Terminal (`TERM`)

A terminal inside an app: `ve_terminal` draws bytes and gives back what the person types (a web crate), `ve_pty` runs a
program behind it (not a web crate). First user: Scopewright, for agents and for a device's serial port.

- ✅ **TERM-1 terminal-model**: `Terminal` and `SharedTerminal`: bytes in, a `Snapshot` of the visible rows out.
  - The grid, scrollback (`SCROLLBACK_MAX` 10,000 rows), reflow and escape codes are alacritty_terminal's; none of its
    types is public.
  - A reader thread feeds a `SharedTerminal` in pieces, so the UI gets its turn in a flood of output. While the thread
    holds it, the view draws the last snapshot again and asks for a frame.
  - A row that did not change is the same `Arc<Row>` as before; the painter keeps its layout.
  - `Access` says what the program may do. `DEVICE`: no clipboard, title, status or app links. `PROGRAM`: the clipboard
    up to `CLIPBOARD_MAX` (64 KiB, a longer text is refused whole), title and status. Reading the clipboard is always
    refused.
  - `Report`: answers for the program, title, bell, clipboard text, `Status`, notice; at most `ANSWERS_MAX` (64) per
    `feed`.
  - `Status` from OSC 7501: the phases idle, working, blocked, done, error, and clear; a `Notice` from OSC 9. Both are
    found when cut between two reads, ended by BEL or ST, at most `SCAN_MAX` bytes; texts lose control characters and
    are cut to `TEXT_MAX`.
  - Colour and size requests are answered from the `ViewFacts` that the view hands over. While a program updates the
    screen in one piece, `is_updating` holds the old picture, at most 10 snapshots without new bytes.
  - Code: `ve_terminal/src/model.rs`, `model/`, `shared.rs`, `snapshot.rs`, `status.rs`. Tests: there.
- ✅ **TERM-2 terminal-painter**: `TerminalView` paints a snapshot in the theme's colours.
  - The 16 ANSI colours are theme tokens, so they follow dark and light; exact colours stay as the program gave them.
  - Bold, dim, italic, underline, strikeout and inverse; wide characters take two cells and never shift the rest of the
    row; combining marks join their character.
  - Lines, corners, blocks, shades and braille are shapes, so they join between cells whatever the font.
  - The cursor as block, underline or beam, an outline without the keyboard; text being composed shows at the cursor.
  - A bold and an italic face, and a font with CJK glyphs once one is needed.
  - A new size goes out at most every 50 ms. With every row changed a frame at 200 by 62 cells
    takes about 1.2 ms to paint, with nothing changed about 0.15 ms.
  - The system's CJK font is found and read on a thread of its own; until then, and without one, a box stands there.
  - `TerminalView::moved` for a view that goes to another egui context (WID-24): letters are laid out anew, clocks and
    held keys and buttons go; the place in the scrollback, the selection and the search stay.
  - It takes exactly the space it is given, so it fills a tile without making it scroll. It fills that space with the
    theme's ground, which programs are told of, wherever it lies: in a tile, floating, in a window.
  - Code: `ve_terminal/src/paint.rs`, `paint/`, `boxes.rs`, `fonts.rs`, `view.rs`. Bench: `cargo bench -p ve_terminal`.
- ✅ **TERM-9 terminal-symbols**: the symbols of prompts and file lists, signs and emoji, without a font installed.
  - Bundled in `ve_terminal`: Symbols Nerd Font Mono 3.5.1, Noto Emoji in one colour, part of Noto Sans Symbols 2.
    They add 3.2 MB to a program, 2.1 MB compressed. Without the feature `symbols` (on by default) they are left out.
  - A symbol of the private use area fills its cell, or two where a blank follows; centred, never cut, and the text
    after it stays in place. Such a code never shows the app's own icon font.
  - Powerline separators fill their cell and have the exact colour of the ground they carry on. U+E0B0 to U+E0BF, the
    sextants (U+1FB00 to U+1FB3B) and U+23BF are shapes.
  - Missing: the rest of the legacy computing symbols (U+1FB3C and up), a font of the person's choice.
  - Code: `ve_terminal/src/symbols.rs`, `paint/glyphs.rs`, `boxes.rs`; `just symbol-fonts` makes the fonts. Tests: there,
    `ve_demo/tests/it/terminal.rs` (`nerd_font_symbols_look_right_at_both_scales`).
- ✅ **TERM-3 terminal-input**: keys, mouse, paste and input methods as the bytes a program expects.
  - Every key of the shared encoding: application cursor and keypad modes, F1 to F12, modifiers, Alt as escape, control
    characters. The kitty keyboard protocol when the program asks for it, with releases, repeats and alternate keys.
  - The mouse in the SGR, UTF-8 and old encodings, as the program's modes say; Shift keeps it for selecting. The wheel
    scrolls the history, and sends arrow keys on the alternate screen.
  - A paste loses control characters and is put between marks when the program asked for them.
  - Ctrl+C and Ctrl+V go to the program; Ctrl+Shift+C, V and F copy, paste and search, on macOS Cmd+C, V and F.
  - Ctrl+V over a picture reaches the program as Ctrl+V: egui-winit swallows the press, the release tells of it.
  - The keyboard's gain and loss are told to a program that asks; for a terminal that is not drawn, `TerminalView::hidden`.
  - On Windows Ctrl+C reaches the program at its release, as egui tells Ctrl+Insert as the same copy.
  - Missing: the keypad's own codes, as egui does not tell its keys from the others.
  - Code: `ve_terminal/src/input.rs`, `keys.rs`, `kitty.rs`, `mouse.rs`, `paste.rs`. Tests: there and
    `ve_demo/tests/it/terminal.rs`.
- ✅ **TERM-8 terminal-keys-first**: a focused terminal gets its keys before the app's shortcuts (CHR-69).
  - All but Ctrl+Shift chords go to the program; of those the terminal has C, V and F. On macOS the app has the
    Command chords but C, V and F.
  - `TerminalView::set_read_only` for a screen whose program is gone: it sends nothing, its keys are the app's; copy,
    search and scrolling stay.
  - An open menu or dialog has the keyboard: the terminal reads no keys then.
  - Code: `ve_terminal/src/view.rs`. Tests: `ve_demo/tests/it/terminal.rs`, `tiles.rs`
    (`a_focused_terminal_gets_its_keys_before_the_apps_actions`).
- ✅ **TERM-4 terminal-selection-search-links**: select and copy, find, follow links.
  - Drag selects characters, a double click words, a triple click lines, Alt a rectangle; a drag past the edge scrolls;
    copied wrapped lines are joined.
  - Search by regular expression through the scrollback, older and newer, the match selected and in view; a bad pattern
    says why.
  - Links: `http` and `https` addresses, hyperlinks of the program (OSC 8) with an allowed scheme, and the app's own
    (`AppLinks`), drawn as chips with the name the app gives through `Links`. Hover and click come back as `LinkUse`; the
    view opens nothing itself. Addresses are at most `URI_MAX` bytes.
  - A chip is filled in the accent, taller than its row, with the icon of its kind. It glows softly at rest, more while it
    is new and under the pointer; a gone target is grey. No motion where the system asks for less; no frames at rest.
  - What does not fit goes in steps: the icon, then the end of the name, then the name for the link's number. A long form
    (`sw:12/the-dip`) keeps the room.
  - A plain click on a chip is the app's also while the program takes the mouse. Every other button, click with a key,
    drag and the wheel stay the program's. Only a link that `Links::chip` knows is a chip, so a program cannot draw one.
  - A search reads at most 1,100 rows per frame and counts over later frames. Hidden text is never copied.
  - Code: `ve_terminal/src/select.rs`, `search.rs`, `search/`, `links.rs`, `paint/chips.rs`, `pointer.rs`. Tests: there,
    `ve_demo/tests/it/terminal.rs`, snapshots `terminal_chip_*`.
- 🚧 **TERM-5 pty**: `ve_pty::start` runs a program in a PTY on a thread of its own; a `Sink` gets its output.
  - Size, folder, variables; `TERM` and `COLORTERM` are set. `Debug` of a `Start` names variables without values.
  - `Pty::send`, `resize` and `end` never wait. A full queue and an ended program are errors.
  - All output comes before `Sink::ended`, which says the exit code or the signal.
  - `Pty::end`, also on drop: a hang-up, then after `GRACE` (3 s) a kill of the program and its children.
  - A `conpty.dll` in `PATH` outside the app's folder is refused by name (Windows).
  - Children end the same way, also when the program exits by itself and also a shell's jobs in process groups of their
    own. One that made a session of its own stays.
  - Bytes that a program does not take are bounded at `WAITING_MAX` (4 MiB).
  - A batch file on Windows gets its arguments quoted for `cmd.exe`, so none of them runs as a command.
  - Missing: on Windows the last output can be lost; a run on macOS. Windows runs in CI only.
  - Code: `ve_pty/src/`. Tests: `ve_pty/tests/it/programs.rs` (real shell scripts).
- ✅ **TERM-6 terminal-demo**: the page `cargo run -p ve_demo -- --page terminal`: a recorded screen with every kind of
  text, and on a click the person's shell.
  - The same as a widget of the tiles page, for a window of its own: the shell goes on there and wakes that window
    (`Waker`).
  - Code: `ve_demo/src/pages/terminal.rs`, `tiles/terminal.rs`. Tests: there, `ve_demo/tests/it/terminal.rs`,
    `tiles.rs`.

## Pictures (`PIC`)

What the app shows, as a picture and as text, for an agent or a report: crate `ve_picture`. The app decides who gets
one.

- ✅ **PIC-1 pictures**: a window's own frame read back with the widgets on it.
  - `take(ctx, window)` asks for a frame, `answer` gives it as a `Shot` or says why not: `Late` when the window drew
    nothing in `WAIT_SECS` (hidden, minimised), `Busy` over `ASKED_MAX`. Nothing is focused or moved.
  - `Shot::picture` cuts out the window, a `Place` (a tile or a part of it) or an `Outline`, at a scale and a pixel limit.
    `Picture::png` (feature `png`) makes it smaller until it fits a byte limit.
  - `Part`: each visible widget's role, name, value and rectangle, from the accessibility tree, which is on for
    those frames only. A value of which the picture shows less than half is left out.
  - Password fields are blanked and have no value. A place has its own widgets only; what floats over it is blanked.
    The frames between asking and answer are all read, so a field that moved meanwhile is blanked in every place.
  - Code: `ve_picture/src/{camera,shot,cut,place}.rs`. Tests: `ve_picture/tests/ui/main.rs`.
- ✅ **PIC-2 lasso**: the person draws around anything in any window of the app; armed as one of the tools (PIC-3).
  - A line without an inside counts too: `MARGIN` around the line belongs to its picture.
  - `Mark` keeps showing the outline faintly with its name, lit while hovered.
  - Code: `ve_picture/src/{outline,mark}.rs`. Tests: `ve_picture/tests/ui/{outline,drawing}.rs`, snapshot `mark`.
- ✅ **PIC-3 drawing-tools**: a rectangle, a lasso or a stroke, drawn once over any window of the app.
  - `arm_tool` takes the next drag before the widgets see it: nothing is pressed, an open menu stays open. The crate
    has no buttons; `Arm::by` keeps what armed the tool, `Arm::before` what the app had picked before.
  - `tool_ended` tells once: `Drawn` with the `Outline` (tool, window, path in points), or `GivenBack` with the reason
    and what was before. Esc, a click without a drag (`DRAG_MIN`) or the loss of the focus gives it back. Esc and its
    release never reach the app.
  - Going to another window of the app is no loss of the focus: it counts after `FOCUS_GRACE_SECS` without any.
  - `Outline::touches`: a rectangle and a lasso pick what they touch inside, a stroke what its line touches. Exact.
  - `beside` places a menu right, left, below or above the drawing, the first side with room, else in the window's
    corner farthest from the drawing's centre.
  - Windows on one egui context share the tool by themselves; those with a context each join one `Drawing`.
  - Missing: `ve_app`'s extra windows with threads of their own do not join a `Drawing` by themselves; the app calls
    `Drawing::join` for each context.
  - Code: `ve_picture/src/{outline,beside}.rs`, `ve_picture/src/drawing/`. Tests:
    `ve_picture/tests/ui/{outline,drawing,beside,windows}.rs`, snapshots `tool_*` and `marks`.
- ✅ **PIC-4 widget-context**: a widget says while it draws what it holds; pictures are blanked by that.
  - `tell(ui, rect, holds, answer)` with `Holds::{Plain, Recorded, Terminal}`. Without a question a call is one push into
    a list. `SPOTS_MAX` per window and pass: past it nothing counts as told.
  - `ask_about(ctx, window, region)` runs the closures of the widgets a `Region` (rectangle, closed or open path)
    touches, `told` gives the `Answers`, or `Late` and `Busy` as for a picture. A widget wholly under something opaque
    is left out.
  - `Told`: kind, title, one line, fields, `Cells` and a value of the app's own type. Each list has a named limit and
    counts what it left out.
  - `Shot::picture_without(blank, ...)` covers the kinds in `Blank`, by default `Terminal`, and drops the names and
    texts of the widgets there. `Shot::picture` blanks passwords only.
  - `Region::from(&outline)` asks about what a drawing (PIC-3) picks. A `Mark` tells `Plain` for itself; what lies under
    it stays blanked.
  - What nobody told about counts as `Terminal`: `Picture::untold` says that some of it is blanked for that. An app
    tells `Plain` for its bars and panels to have them shown.
  - It goes by what was painted, layer by layer: something private is covered where it shows through a popup, and an
    opaque popup over it is shown. A pixel that is private in any frame between asking and answer is covered. What
    cannot be read for sure is blanked.
  - Code: `ve_picture/src/{context,blank}.rs`. Tests: `ve_picture/tests/ui/{context,blank}.rs`; the leak tests draw an
    app with two different secrets at five scales and compare the pictures byte for byte.
- ✅ **PIC-6 reel**: every frame a window draws, for a film of it.
  - `reel(ctx, window, rate_max, wake)` starts it, `next_frame` gives a `ReelFrame` on any thread: the `Shot`, the time it
    was drawn and how many were left out before it. `end_reel` ends it. At most `REELS_MAX` run at once.
  - A window at rest gives one frame. Its picture is compared again once a second, as only a new picture is given out.
  - The rate is a limit, and the last change before a rest is never left out. `REEL_FRAMES_MAX` frames wait to be read.
  - Passwords and what the widgets hold are blanked as in a picture: each frame knows every pass until its pixels came.
  - The window's thread only collects. `next_frame` compares the pictures and reads the widgets, on the thread that calls
    it. In a window with a thread of its own (PLT-25) `ve_native` reads the pixels on another thread, in reused buffers.
  - Cost for the window's thread, 600 widgets on a loaded laptop (Ryzen AI 9, Radeon 890M, Vulkan): 0.5 to 1.8 ms a frame
    at 1920 × 1080 and at 2560 × 1440, the middle of 900 frames. The film's thread takes 1 to 2 ms.
  - On OpenGL, and in windows that eframe draws, egui-wgpu still copies the pixels on the window's thread: 2 to 8 ms more.
  - Open: on Mesa's software OpenGL a picture can have tiles that were not drawn yet, in 1 of 48 films on a loaded PC. The
    cause is not known. On Vulkan none of 48 had any.
  - Code: `ve_picture/src/reel.rs`, `ve_native/src/windows/threads/{pictures,ring}.rs`. Tests:
    `ve_picture/tests/ui/reel.rs`, `ve_native_fixture/tests/it/threads.rs` with a real window;
    `ve_native/examples/reel_cost.rs` measures.
- ✅ **PIC-7 float-owner**: what floats on a picture, each with the tile that drew it.
  - An app that may not show every tile covers what those floated beyond themselves: a link card, a menu, a tooltip.
  - `FloatsOf::begin` and `end` go around what a tile draws; `ve_frame` calls them for every frame. A layer whose widgets
    all came in between is of that tile's `Place::root`.
  - `Shot::floats` gives layer, rectangle and owner in every frame between asking and the pixels. No owner: the app's own
    windows and notices, and a layer that several draw on.
  - Missing: what is only painted on a layer without an area, as a splitter's grip or the readout of `ve_dash`'s
    sparkline, is not listed. egui does not tell which such layers there are.
  - Code: `ve_picture/src/owner.rs`. Tests: `{ve_picture/tests/ui/owner,ve_app/tests/ui/pictures}.rs`.

## OS facts (`OS`)

What the process and the OS around an app do, for measuring a switch-back after swapping (`ve_os`, `ve_os_cli`).
Linux procfs and cgroupfs; native only. No eframe, so `ve_shell` can take it; egui only behind the feature `egui`.

- ✅ **OS-1 proc-facts**: the process's own facts, parsed from procfs with every read bounded.
  - `ThreadFaults`: the calling thread's major and minor faults from `/proc/thread-self/stat`, kept open and read
    with `pread` into a fixed buffer, so a counter per frame allocates nothing. `TaskStat` of any task.
  - `Status`: VmRSS (anon, file, shmem), VmSwap, threads; `MemInfo`: memory and swap of the machine.
  - `smaps`: mappings with Rss, Anonymous and Swap; `Breakdown`: anon against file-backed, groups by name, the most
    swapped.
  - `Cgroup`: the own cgroup v2, its processes, `memory.reclaim` (`EAGAIN` is `Reclaimed::Less`, not an error).
  - Code: `ve_os/src/{stat,status,smaps,cgroup}.rs`. Tests: unit tests on synthetic files, one per file on the test
    process itself.
- ✅ **OS-2 watch-command**: `ve_os watch PID|NAME` samples a process's main thread and memory at an interval.
  - Rows for samples with faults, CPU or a swap change (`--all`: every sample); totals and the worst sample at the
    end (`--for SECS` or the process's exit). Works on any app, no change in it.
  - A name is matched exactly against `/proc/PID/comm`; several matches or a name over 15 bytes are errors that say
    what to give instead. Completion offers running process names with their ids.
  - Code: `ve_os/src/watch.rs`, `ve_os_cli/src/main.rs`. Tests: `watch.rs` unit tests, `ve_os_cli/tests/it/`.
- ✅ **OS-3 swap-rehearsal**: push the app's memory to swap through its own cgroup, as real pressure would, then
  record the frames that bring it back.
  - `Rehearsal::start` on its own thread: check, settle, reclaim (`N swappiness=200` into `memory.reclaim`), hold,
    wake. `Target::check` refuses, with the reason, unless `cgroup.procs` holds this process alone, the file is
    writable and the machine has swap. `RehearsalSettings` holds every tunable. `SwitchBack` prints the report.
    The host is not woken while the pages go out or stay out: a frame would fault them back.
  - The shell: *Rehearse a swap-out* in the Debug window's *Swap rehearsal* section (disabled with the reason
    while one runs or recording is off), `Shell::rehearse` / `rehearsal_finished`, `ShellOptions::rehearsal`;
    the frames from the wake on, with CPU time and UI-thread faults, become the report. While it records, the shell
    asks for each next frame; after `RehearsalSettings::record_limit` (30 s) it gives up
    (`RehearsalOutcome::TimedOut`) with the frames it has.
  - `systemd-run --user --scope ve_demo --rehearse-swap` runs one at start, prints the report (a refusal to
    stderr, exit code 1) and quits.
  - Code: `ve_os/src/rehearse.rs`, `ve_shell/src/rehearse.rs`, `ve_demo/src/main.rs`. Tests: `rehearse.rs` unit
    tests in both, `ve_shell/tests/it/rehearse.rs`, `ve_demo/tests/it/cli.rs`.
- ✅ **OS-4 rehearsal-idle-hang** (bug, fixed): the swap rehearsal (OS-3) never ended on an app nobody touched,
  as nothing asked for the frames after the wake. Code: `Rehearsing::frame` in `ve_shell/src/rehearse.rs`. Tests:
  `the_switch_back_ends_on_an_idle_window` and the record limit's, there.
- ✅ **OS-5 window-presence**: whether the person can see the app: Shown, Background or Hidden, each source saying how
  sure it is.
  - Sources: the window system (`ViewportFacts` from egui's `ViewportInfo`: minimized and occluded are sure; winit
    reports occlusion on X11 and macOS, on Wayland once winit PRs 4709 / 4710 land), the desktop (`DesktopFacts`
    from Hyprland), the idle rule (unfocused without input: Background after `background_after`, a guess of Hidden
    after `guess_hidden_after`).
  - `Tracker::update` combines them: a sure Hidden wins, a sure shown gives Shown or Background, else the idle
    rule's guess; `Change` on an edge, `next_change_in` for a wake-up, `reports` per source for the Debug window.
  - Hyprland (`hyprland.rs`, moved from ve_backdrop): the listener also says whether the window's workspace is
    shown on a powered monitor (`Window::shown`, `focused`). One listener per process serves presence and
    ve_backdrop's glass and ends with its last handle (BAS-20); `for_context` (feature `egui`) wakes a context only
    for what it read. `Hyprland::own_window` follows one window by its title.
  - Code: `ve_os/src/presence.rs`, `ve_os/src/hyprland.rs`. Tests: unit tests on a fake clock in `presence.rs`;
    `hyprland.rs` (`shown_follows_the_workspace_power_and_group`, a fake Hyprland that switches workspaces).
  - `Hyprland::desktop` speaks for all windows of the process; `on_shown` runs when the first of them comes back.
- ✅ **OS-6 memory-pressure**: PSI triggers on `/proc/pressure/memory` and the own cgroup's `memory.pressure`
  (`psi::Trigger`: `some 150000 2000000` by default, the file kept open), watched by a thread on `POLLPRI` that
  counts each edge and wakes the UI (`psi::Watcher::set_wake`).
  - A file that cannot be opened or armed is reported with the reason; the cgroup going away closes its source.
    Between edges the thread reads each file's averages every `read_every` (`psi::read_pressure`, OS-7).
  - The trigger is written with a trailing NUL: procfs replaces the last byte written with one.
  - Feature `fakes`: `Watcher::fake` watches a `FakePsi` a test fires by hand, through the real thread.
  - Code: `ve_os/src/psi/trigger.rs`. Tests: unit tests there (the trigger bytes, a fake source through the thread,
    the real files arm or say why).
- ✅ **OS-7 swap-prefetch**: bring the process's swapped memory back on worker threads before the UI thread
  touches it, started on the first sign of a return.
  - `Prefetch::start(settings, hot, wake)` returns at once; `progress` (stage, planned and read bytes), `cancel`,
    `outcome` (`Report` with MiB/s, or the skip reason). Dropping it cancels it.
  - Pages: swapped pages of private mappings (`/proc/self/maps`, the pagemap's swapped bit), heap and stack
    first, and the absent pages of mapped code (readahead). A `HotSet` captured before the app went away puts its
    pages first and leaves cold file pages out. Devices, shared and guard mappings are never read.
  - Reads through `/proc/self/mem` (safe code, no `madvise`) by 4 threads taking 1 MiB pieces in plan order.
  - Bounds: `bytes_max`, `file_bytes_max`, `MemAvailable` above `available_reserve_bytes`; skipped while PSI
    `full avg10` is over `pressure_full_max_pct`. `ve_os::psi` reads the averages.
  - `ve_os prefetch-trial` measures it per thread count on a buffer of its own; the numbers and the default are
    in `ve_os/README.md`. Not wired to a presence signal yet: S4a resume makes the call.
  - Code: `ve_os/src/prefetch/`, `ve_os/src/psi/mod.rs`, `ve_os_cli/src/main.rs`. Tests: unit tests per file
    (plan bounds, spans, gate, cancel), `ve_os/tests/it/prefetch.rs` (runs itself in its own scope; prints
    `skipped:` without swap room), `ve_os_cli/tests/it/`.
- 🐛 **OS-8 rehearsal-keeps-hot-pages** (bug): the swap rehearsal (OS-3) understates a real switch-back. Its
  frames took 1 major fault in total, against 135 to 430 on the first frame after reclaiming a hidden app's scope
  in rounds. The one `memory.reclaim` pass runs while the window is still drawn, and the pages of its last frames
  stay resident (23 of 27 MiB of anon went out). Fix: reclaim after the app went idle, in rounds until `VmSwap`
  stops growing, and drop the mapped file pages too.
- ✅ **OS-9 resume-stages**: when a return from hidden or swapped out starts and ends, for hosts that warm up in
  stages (`resume::Machine`, pure: each frame's facts with the time on the host's clock).
  - Starts on the first of: a sure Hidden that ended (`Cause::Shown`), a frame after `Rules::gap` (2 s) with
    `swap_bytes_min` (4 MiB) in swap, swap shrinking by `swap_drop_bytes` (16 MiB) between two reads, a frame
    with `majflt_spike` (64) major faults. Faults and a swap drop wait `gap` after a warming: its own frames fault.
  - `Stage::Warming { cause, since_ns }`, then `Stage::Full` when the prefetch finished, when no prefetch reads
    and a warming frame held no part back, or after `warm_max` (3 s). `wants_swap` says when to read VmSwap
    (after a gap, else every `swap_read_every`).
  - `Prefetcher`: one prefetch (OS-7) at a time, shared with a listener's thread. `start_early` before the first
    frame; the return claims that run (`begin_return`) or starts its own. Feature `fakes`: `Prefetcher::fake`,
    runs finished by hand.
  - `Probe`: the UI thread's major faults since the last read and the process's swap; `SelfProbe` from procfs,
    `FakeProbe` (feature `fakes`) set by a test.
  - `Hyprland::on_shown`: a hook run on the listener thread when the window's workspace comes back into view,
    before the wake; the place for `start_early`.
  - Code: `ve_os/src/resume/`, `ve_os/src/hyprland.rs`. Tests: `resume/tests.rs` (each cause, each end, the claim
    of an early run), `follows_events_from_a_fake_hyprland`.

## Translations (`I18N`)

Every text a person sees comes from Fluent files, one domain per crate, English always complete (`ve_i18n`). The
crate authors' guide: [docs/i18n.md](docs/i18n.md).

- ✅ **I18N-1 ve-i18n-crate**: the translation setup: per-crate `.ftl` files, a checked lookup, one language per
  process with English under it.
  - `ve_i18n::locales!()` embeds `locales/<lang>/*.ftl` as the crate's `LOCALES` domain; `t!("id")`,
    `t!("id.attr", n = x)`, `t!(in lang, "id")` fail to compile when English lacks the message or attribute, or
    when the variables differ.
  - Lookup falls back from the language to its base language, then English; no lock on the way (a per-thread copy
    keyed on `generation()`). Integers and floats choose plural forms; numbers always use the dot.
  - `init(&LOCALES)` with the app's domain: its languages are the shipped ones, its `terms.ftl` replaces the default
    terms (`-app-name`, `-widget`) in every crate. `system_language()` and `pick()` for the first start,
    `language_name()` for a picker, `UnitSymbols` for the unit-symbol setting.
  - Pseudo-language `en-XA`: English with accented letters and doubled vowels, to find text outside the files.
  - The check, a test `locales!()` adds to each crate: files on disk against embedded, syntax, duplicates,
    translations against English, undefined terms and references, missing plural categories, unused English ids.
  - Code: `ve_i18n/src/{domain,language,pseudo}.rs`, `ve_i18n/src/check/`, `ve_i18n_ftl`, `ve_i18n_macros`.
    Tests: unit tests per module, `check::tests` on `tests/fixtures/broken`, `ve_i18n/tests/it/` (`init`, terms,
    switch), `ve_i18n_macros` tests of each `t!` refusal.

## Extracted from apps (`EXT`)

Code that lives in an app today and belongs here. Port the app in the same piece of work.

- 📋 **EXT-1 device-watcher**: USB device discovery and a hotplug list, moved here from a sibling app.
  - Source: `device_watcher_ui`, about 500 lines.
  - Two other in-house GUI apps then depend on it from here.
  - Missing: none of it is in this repo.
- 📋 **EXT-2 bit-field-editor**: an editor of bit fields, moved here from a sibling app.
  - Source: `bit_coder_ui` and `bit_coder_core`, about 1,800 lines.
  - See also the bitfield_introspect idea.
  - Missing: none of it is in this repo.
- 📋 **EXT-3 demo-overlay-player**: a scripted demo or tutorial over the app: cursor, arrows and fading text.
  - Source: a sibling app's `src/demo`, about 470 lines.
  - Missing: none of it is in this repo.
- ✅ **EXT-4 promise**: one promise type for UI code waiting on background work, from the two latest designs.
  - It is the crate im_promise (github.com/romixlab/im_promise): calls on a runtime (tokio natively, the browser's
    on wasm), retry per call, progress, a span per call, `Runtime::in_flight`; wire_weaver_client's `Promise` is
    built on it.
  - Here: BAS-17 (`ve_basics::calls`: `Feed`, `status`) and CHR-61 (the shell's list of calls, slow frames).
  - Sources: a sibling app's `promise.rs` and `wire_weaver_client/src/client/promise.rs`; another sibling GUI app's
    `src/promise.rs` with `UiRepainter` is older. `ve_basics::Repainter` (BAS-20) replaces `UiRepainter`.
- 💡 **EXT-5 byte-array-editor**: a view and editor of byte arrays (`byte_array_ui`) from a sibling app.
  - Barely developed; it stays in the app until it grows.
- 💡 **EXT-6 small-helpers**: small helpers from a sibling app's `util.rs`: `PersistentFileDialog`, `label_click_tooltip`
  and similar.

## Dropped and superseded

- **CHR-33 places-tab**: the navigation list of places as one tab of a left panel of tabs (`Tab::places`, the
  shell's own *Pages* tab when none was marked); replaced by the places on the tabs' rail (CHR-36). `ve_theme`'s
  `View::list` and `SidePanel::show_views`, a view holding the panel's rows, stay.
- **CHR-3 anodised-tint**: a per-app tint of the chrome (`ShellOptions::app_color`, the *Anodised tint* setting,
  `Tokens::anodised`, `Bars`); removed because the chrome design keeps it out.
- **DASH-7 titled-panel**: a dashboard panel with a title (`ve_dash::panel()`); replaced by `ve_frame::WidgetFrame`
  (FRM-1, FRM-8).
- **DASH-17 panel-header**: a panel header with size switches (`ve_dash::Panel`, `PanelSize`, `SizeMode:
  From<PanelSize>`); replaced by `WidgetFrame` with `.info`, `.about` and `.sizes` (FRM-1, FRM-2), the mesh dashboard
  app moved over (FRM-8).
- **SETL-13 sandbox-shape-tiles**: the sandbox's shape tiles ("Add hexagon", "Add half hexagon", "Add triangle"),
  its *shapes* and *tight* scenes and outline editing (`Outline`, `add_shape`, `vertex_ui`, `seed_shapes`); removed
  when the sandbox became real `ve_frame` widgets only (SETL-2). The editing API stays in SETL-4, the scenes are
  headless worlds in `ve_settle/tests/scenes.rs`.
- **THM-19 topbar-brand-strip**: the top bar's brand strip with a breathing icon (`topbar::show`, `Brand::icon`,
  `Brand::connected`); replaced by `TopBar` (CHR-8), whose `Brand` takes a `Logo`.
- **THM-29 spectrum-button**: a prism-lit button (`ve_theme::SpectrumButton`); removed as the owner finds it looks
  strange (owner's call, 7 Dec 2026).
