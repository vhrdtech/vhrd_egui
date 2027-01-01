# Changelog

All notable changes to the vhrd_egui crates. The format follows [Keep a Changelog](https://keepachangelog.com/),
versions follow [Semantic Versioning](https://semver.org/). Feature IDs refer to [FEATURES.md](FEATURES.md).

## [Unreleased]

### Added

- `ve_view3d`: `View3d::parts` moves, tints and fades the meshes of a scene without uploading a triangle (V3D-6).
- `ve_view3d`: moved parts are picked, selected and measured where they are; `View3d::selected_parts` (V3D-6).
- `ve_view3d`: `Model` shares one upload between views and windows (V3D-6).
- `ve_view3d`: `Cells` draws one model in up to 64 poses into a page of small pictures in one pass (V3D-7).
- `ve_view3d`: `shapes` has a grid, axes, straight and curved arrows, and a model that shows its turn (V3D-8).
- `ve_view3d`: it builds for wasm32 and draws on WebGL2 with the feature `webgl` (V3D-9).
- **Breaking:** `ve_view3d`: `FacePick` and `EdgePick` have a new field `part`; only code that constructs them changes (V3D-6).
- `ve_settings`: `Layered::category_with_below`: an app draws a second value of a setting under the control of its row (CHR-35).
- `ve_theme`: `SettingsUi::row_with_below` draws more under a row's control, on also while the row is off (CHR-10).
- `ve_theme`: `Tokens::turned` and `Tokens::on_turned`, the ground, ink and colours of a button that is on (THM-58).
- **Breaking:** `ve_release`: `Manifest::attached` carries texts for the app, at most 32 KiB; older readers ignore them (CHR-74).
- **Breaking:** `ve_self_update`: `Config::attached` gets the texts of each manifest a check accepted, without another request (CHR-74).
- `ve-release attach` puts texts into a channel's published manifest, signed anew with the next serial (CHR-74).
- `ve-release manifest --attach NAME=FILE`; `ve-release sign` keeps the published texts a new release does not replace (CHR-74).
- `ve_board`: a new crate, the rules of a board: blocks on a grid that move, trade places, shrink and give way (BOARD-1).
- `ve_board`: a free page in points with snapping, guides and an order of drawing (BOARD-2).
- `ve_board`: undo, redo, revert, events, and broken boards put right instead of refused (BOARD-3).
- `ve_board_ui`: a new crate, `BoardView`: drag, stretch, add and remove blocks, neighbours gliding aside (BOARD-4).
- `ve_board_ui`: all of it by keyboard: Tab, arrows, Shift and arrows, Enter, Delete, Ctrl+Z (BOARD-5).
- `ve_demo`: a page of boards on a grid and freely in points (BOARD-6).
- `ve_board`: `Editor::rising` closes the gaps of a grid upward after every change of places (BOARD-7).
- `ve_board_ui`: `BoardView::places_only`: a person moves and stretches blocks, and adds, removes or sets none (BOARD-7).
- `ve_board_ui`: `BoardView::undo_of_app` leaves the undo keys to an app with one history of its own (BOARD-7).
- `ve_board_ui`: `BoardView::inline`, a board as tall as its blocks inside a page that scrolls (BOARD-7).
- `ve_ruler`: the timeline's ruler as a crate: exact time, the ladder of steps, tick lengths, labels, the pointer's tag (RUL-1).
- `ve_ruler_ui` paints a ruler with egui: ticks on whole pixels, labels, the pointer's tag (RUL-2).
- `ve_chart`: `Axis::line_at_zero` puts the line across at 0, by itself where values go both ways alike (CHART-1).
- `ve_chart`: a time axis has two rows of numbers; the coarse one, such as the date, stands once (CHART-1).
- `ve_chart`: `Scene::axes`, `Canvas::name_room` and `Layout::tag`: names, numbers and the value at the pointer (CHART-1).
- `ve_chart_ui`: a tag on each axis follows the pointer with the exact value (CHART-3).
- `ve_chart_ui`: `ChartView::axes` tells where names and numbers are; `set_name_room` keeps room beside them (CHART-3).
- `ve_chart_ui`: a cut axis name is whole in its tooltip; the wheel over a name zooms its axis (CHART-3).
- `ve_chart_doc`: `line_at_zero` of an axis (CHART-10).
- `ve_chart_ui`: `ChartView::steer` pans and zooms a chart by a `Motion`, as a 3D mouse gives it (CHART-3).
- `ve_chart_ui`: a chart that is always whole says so on its disabled Whole chart button (CHART-3).
- `ve_settings`: a setting that is one of a few texts shows as buttons, each with its doc line on hover (CHR-35).
- `ve_report_ui`: `Draft::send_ended` gives the app the receipt of a private send or its `SendFailure`, once (PLT-27).
- `ve_theme`: `theme_picker` chooses the system's theme, dark or light in words (THM-71).
- `ve_theme`: property rows and settings rows name their controls for screen readers and tests (THM-70).
- **Breaking:** `ve_release`: new variant `Channel::Nightly` with a key of its own, `Keys::with_nightly`; apps without that key keep two channels (CHR-73).
- `ve_self_update`: choosing or leaving the nightly channel moves the install at once; no update ever does (CHR-73).
- `ve_release`: the backup key counts on nightly too, so a new nightly key reaches apps with one update (CHR-73).
- **Breaking:** `ve_release`: `Expect::now` and `Refused::Ahead`: a nightly dated over two days ahead is refused (CHR-73).
- `ve_self_update`: serials seen on nightly are kept per key; a new key counts anew (CHR-73).
- `ve_self_update`: `Settings::channel_from`: only a settings file that names another channel takes an install off nightly (CHR-73).
- `ve_settings`: `Layered::reset_writes`: Reset writes a setting's default into the file instead of removing the line (CHR-35).
- `ve-release manifest --channel nightly` writes the manifest of a nightly, version `X.Y.Z-nightly.YYYYMMDD.N` (CHR-73).
- `ve_device`: `BoardPart::shape` gives a part its real outline, `pin` and `first_pin` place pins anywhere (DEV-3).
- `ve_device`: `Board::cutout` shows what is cut out of a board (DEV-3).
- `ve_device`: `PanelCard::action_off`, a button of the head that is off and says why; signs `LOCKED` and `UNLOCKED` (DEV-2).
- `ve_device`: `PanelCard::action_switch`, a button of the head that says whether it is on (DEV-2).
- `ve_board_ui`: `BoardView::listed_order` has Tab follow the order of the blocks in the file (BOARD-7).
- `ve_board`: `Editor::reopen` takes the board from its file again while a person arranges it (BOARD-7).
- `ve_picture`: `Shot::floats` lists the cards, menus and windows on a frame, each with the tile that drew it (PIC-7).
- `ve_dash`: `Item::pinned` keeps a slot of the bottom bar in reach on a narrow window: it narrows, never folds (CHR-44).
- `ve_frame`: `drawn_root` tells a widget which frame it is drawn in, for a picture of what it floats (PIC-7).
- `ve_picture`: `reel` films a window: every frame it draws, blanked as a picture, none while it rests (PIC-6).
- `ve_native`: a window with its own thread is filmed for under 2 ms a frame, except on OpenGL (PIC-6).
- `TextEntry::wrapped` and `TextField::wrapped`: a long text goes on in the next line and the field grows (DEV-2).
- **Breaking:** `ve_chart_ui`: `ChartView` and `ChartPainter` need the feature `view`, on by default; the wheel's readers do not (CHART-3).
- `ve_chart`: `Axis::whole`, an axis of counts with ticks at whole values only (CHART-1).
- `ve_chart_doc`: a chart as a JSON document: 26 kinds, units, CSV, what was read, a look for paper (CHART-10).
- `ve_chart_doc`: `data.table` names a table of the app, read by column through `Sources::table` (CHART-10).
- `ve_chart_doc`: a column may name its own table, `{"column": "gain", "table": "runs/cold"}`, so one chart compares several (CHART-10).
- `ve_chart_doc`: `Kind::fields` gives the inputs of a kind one by one, for a form (CHART-10).
- `ve_chart_doc`: SVG, and PNG and PDF in pure Rust with the feature `print` (CHART-10).
- `ve_chart_typst`: the Typst package `scopewright-charts` draws every chart while a page is compiled, in its font (CHART-11).
- `ve_chart::Svg`: size in millimetres, thinner lines, fonts, and a picture without its texts (CHART-10).
- `ve_chart_kinds::protocol`: ladders of messages, answer times with percentiles, bus load by address or message id (CHART-9).
- A ladder has a dot at each partner that a message to all passes on its way (CHART-9).
- `ve_chart_kinds::radio`: a waterfall under its mean, highest and chosen spectrum (CHART-9).
- `ve_chart_ui`: `ChartView` shows a chart in egui with a card, zoom, pan, pins and the keyboard (CHART-3).
- `ve_chart`: `WheelKeys`, `StripKeys` and `WheelPreset`, one type for the wheel's keys of every view (CHART-3).
- `ve_chart_ui`: `WheelTurn`, `ChartTurn`, `StripTurn` and `zoom_factor` read the wheel with those keys (CHART-3).
- `ve_chart_ui`: `Drag::Pan` moves a chart with a drag, Shift draws a box; an axis is stretched by its numbers (CHART-3).
- `ve_chart_ui`: `ChartView::zooms` says which axes the wheel zooms; a move along one axis leaves the others (CHART-3).
- `ve_chart_ui`: a layer that is `movable` is dragged; `ChartResponse` tells its value and the pointer's (CHART-3).
- `ve_chart_ui`: `Dress` paints under the marks, `set_heat` takes a map's colours, `swatch` draws a look (CHART-3).
- `ve_chart_ui`: `ChartView::set_name` names a chart for a screen reader, `follow` keeps its marks when rows are read anew (CHART-3).
- `ve_chart`: where no curve stands at the left, the grid lines belong to the axis at the right (CHART-1).
- `ve_chart_ui`: the wheel zooms a chart also over a handle that an app lays on it (CHART-3).
- `ve_chart`: `Cells::keeping` keeps the lowest of many cells in a pixel; missing cells among many are hatched too (CHART-1).
- `ve_chart`: `View::is_open` lets a person go past the ends of the data (CHART-3).
- `ve_chart`: `Look::marked` lines have symbols; `Axis::of_names_at` has names at values here and there (CHART-1).
- `ve_chart`: `Layer::over` lays a limit over the data that makes no room for itself; the checker finds two colour scales on one bar (CHART-1).
- `ve_chart`: `View` shows a part of a chart; `step`, `next_peak` and `next_fault` go from mark to mark (CHART-3).
- `ve_chart_kinds::science`: boxes with points, distributions, optical and mass spectra, chromatograms, voltammograms, cell impedance and diffraction (CHART-8).
- `ve_chart_kinds::analog`: Bode plots with every margin, step responses with rise time, overshoot and settling (CHART-5).
- `ve_report_ui`: `Draft::ask` presses a way out for the person; a report shows several pictures (PLT-27).
- `ve_update`: `CrashNotice::report` adds a button that starts a bug report with the crash note (PLT-27).
- `ve_report_ui`: `Draft::fill` takes words an agent wrote and marks them; what the person changed stays (PLT-27).
- `ve_widget`: `Widget::close_asked` lets a widget take its closing over, to ask first (WID-25).
- `ve_dash`: `Messages::push` answers a `MessageHandle` that changes or withdraws its message (CHR-5).
- `ve_dash`: `Message::lasting` counts in the bar, seen or not, until its handle ends it (CHR-5).
- `ve_native::run_native`: on Wayland every window goes on while another one is hidden (PLT-24).
- `ve_native::show_window`: a window next to the main one that is not drawn while hidden (PLT-24).
- `ve_native::run_windows`: on Wayland with wgpu each window has a thread; a slow one slows no other (PLT-25).
- `ve_native`: features `persistence` and `accesskit`, for windows with threads of their own (PLT-25).
- `ve_terminal`: a terminal's screen in the theme's colours, fed with bytes, with its scrollback (TERM-1).
- `ve_terminal`: a program's status, notices, and answers to its colour and size requests (TERM-1).
- `ve_terminal`: lines, blocks and braille as shapes, bold and italic faces, the system's CJK font (TERM-2).
- `ve_terminal`: Nerd Font symbols, signs and emoji from bundled fonts (3.2 MB, the default feature `symbols`) (TERM-9).
- `ve_terminal` sends every key, the kitty keyboard protocol, mouse and focus reports to the program (TERM-3).
- `ve_terminal`: select and copy, search the scrollback, web and app links with a card (TERM-4).
- `ve_terminal`: `TerminalView::hidden` tells a program of a terminal that is not drawn that the keyboard is gone (TERM-3).
- `ve_terminal`: `TerminalView::moved` for a terminal that goes to another OS window (TERM-2, WID-24).
- `ve_pty`: a program in a pseudoterminal on a thread of its own (TERM-5).
- `ve_pty` kills a program and its children, a shell's jobs too, 3 s after the hang-up (TERM-5).
- `ve_pty` bounds the bytes a program does not take (TERM-5).
- `ve_pty` gives batch files on Windows their arguments quoted, so none of them runs as a command (TERM-5).
- `ve_app`: `Shell::open_widget_at` opens a widget beside, below or as a tab at another one's tile (WID-23).
- `ve_demo`: the Terminal page, a recorded screen and your shell (TERM-6).
- `ve_demo`: a Terminal widget, whose shell goes on in an OS window of its own (TERM-6).
- `ve_app`: `Shell::in_window` gives each other OS window its own widgets, thread and context (WID-24).
- `ve_app`: `can_leave_main_window` and `ViewInfo::can_leave_main_window` say whether a tile can move, and why not (WID-24).
- `ve_widget`: `Widget::moved` tells a widget that it is drawn in another egui context (WID-24).
- `ve_frame`: `Dock::share` and `DockWindows`, a dock per OS window; `Moves::leave` with a reason (FRM-26).
- `ve_theme`: `copy_look` gives an egui context the look of another (WID-24).
- `ve_native`: feature `windows`, the windows' API without a renderer (PLT-25).
- `ve_native::render_state` finds the GPU of a context's window, for a widget that moved there (PLT-25).
- `ve_gpu`: a `Batch` drawn in another window is uploaded there and leaves the old one (PLT-25, GPU-2).
- `ve_gpu`: `Headless::another_window`, a second egui renderer on the same device for tests (GPU-4).
- `ve_view3d`: `View3d::moved` takes a view to another window with its scene, camera and selection (V3D-1).
- `ve_os`: `Hyprland::windows` lists every window of the process; `Window` has `address` and `title` (OS-5).
- `ve_app`: a trackpad pinch zooms in every OS window, only the one it is over (PLT-21).
- `ve_app`: the shell's keys work in every OS window; the palette opens there, Settings and About in the main one (WID-24).
- `ve_native`: `WindowFrame::refresh_hz`, the refresh rate of the window's monitor (PLT-25).
- `ve_shell`: `WindowRecorder` gives each OS window a frame recorder; readout and stall log name it (CHR-28).
- `ve_basics`: `share_hover_links` lights hover partners across windows (WID-24).
- `ve_app`: a trim's report counts what the other OS windows gave back (BAS-13).
- `ve_shell`: `Shell::shortcuts` and `WindowShortcuts`, the shell's keys for another OS window (WID-24).
- `ve_app`: `Shell::take_fired` returns actions fired from other windows while the main one is hidden (WID-24).
- `ve_demo`'s tiles page: each widget shows its window's frame rate, *Sleep* makes the load slow, a 3D board (WID-24).
- `ve_gpu::web`: one web bundle with WebGPU and WebGL2 (feature `webgl`); `?renderer=` or a setting picks (GPU-9).
- `ve_os`: `Hyprland::own_window` follows one window by its title (OS-5).
- The transport's first play key stops at a recording's end; new keys play all the way and jump between ends (THM-69).
- `ve_picture`: a window, a tile or a lasso's area as a picture with its widgets, passwords blanked (PIC-1).
- `ve_picture`: a lasso the person draws around anything in any window of the app (PIC-2).
- `ve_picture`: `arm_tool` draws a rectangle, a lasso or a stroke once; `beside` places its menu (PIC-3).
- `ve_picture`: `Drawing::join` shares the armed tool between windows with an egui context each (PIC-3).
- `ve_picture`: `Region::path` gives back the tool and the points of an area (PIC-4).
- `ve_picture`: `tell` lets a widget say what it holds, `ask_about` asks the widgets of an area (PIC-4).
- `ve_picture`: `Shot::picture_without` blanks what is private, by default terminals and what nobody told about (PIC-4).
- `ve_frame`: `FrameState::place` says where a frame is on the screen now (FRM-27).
- `ve_app`: `Shell::open_widgets` lists every open widget with its owner, page and frame (WID-26).
- `ve_app`: `Shell::grids` reads a desk's tiles as values; `Shell::set_grids` sets them as one change (WID-27).
- `ve_app`: `Shell::hands` tells whether the person holds the pointer down or types in a tile (WID-27).
- `ve_frame`: `TileKey` names an open tile the same in every OS window: `Open::tile`, `Shell::tile`, `drawn_tile` (WID-27).
- `ve_frame`: `clicked_header` tells which tile's header or tab was clicked, for a widget to turn active (WID-27).
- `ve_app`: `Shell::open_widget_by` opens a widget at the tile of a `TileKey`, on any page (WID-27).
- `ve_app`: `Shell::desks` lists the desks shown so far, each by its owner and page (WID-27).
- `ve_frame`: `Dock::place` puts a widget into the grid, over or alone in any OS window (WID-27).
- `FrameSpec::icon` and `WidgetFrame::icon`: an icon the app draws between the LED and the title, tabs too (FRM-29).
- `ve_app`: `ShellOptions::over_windows` draws over the widgets of each extra OS window (FRM-28).
- `ve_terminal`: chips are accent-filled, taller, with an icon and a soft glow, stronger when new or pointed at (TERM-4).
- `ve_terminal`: a plain click on a chip works while the program takes the mouse, and stays hidden from it (TERM-4).
- `ve_terminal`: a focused terminal gets its keys before the app's shortcuts; the app keeps Ctrl+Shift, on macOS Command (TERM-8).
- `ve_terminal`: Ctrl+Shift+X reaches an action bound to Ctrl+X from a focused terminal (TERM-8).
- `ve_terminal`: `TerminalView::set_read_only` for a screen whose program ended (TERM-8).
- `ve_basics`: `KeyGrab` lets a focused widget keep keys from the actions; `is_grabbed`, `is_covered` tell of it (CHR-69).
- `ve_basics`: `Actions::take_held_keys` hands the keys that are down to a new registry (CHR-69).
- `ve_report`: a bug report as one zip, with a reader for files from strangers that holds every limit (PLT-26).
- `ve_report` saves a report whole or not at all, and sends it once over HTTPS for a receipt (PLT-26).
- `ve_report`: the address of a GitHub issue filled in with title, text and versions (PLT-26).
- `ve_report` sends no `User-Agent` and no `Accept` header, so the client's version stays private (PLT-26).
- `ve_report` shows variation selectors and format controls, which can hide text, as their numbers (PLT-26).
- `ve_report` shows private use characters as their numbers: a report cannot draw the app's icons (PLT-26).
- `ve_report` marks a line break inside a log line or a field, so it cannot pass for another one (PLT-26).
- `ve_report::pack` refuses a PNG with text chunks or bytes after its end, which no window shows (PLT-26).
- `ve_report_ui`: the window of a bug report; every part has a switch, and it goes out three ways (PLT-27).
- `ve_report_ui`: `Outside` shows a report from a stranger read only, as plain text without links (PLT-27).
- `ve-release sign` downloads four files at once, each with a bar: amount, speed and time left (CHR-56).
- `ve-release sign` keeps finished downloads in the user's cache folder until the release is published (CHR-56).
- `ve_self_update`: a stopped or broken download goes on where it was, after a restart too (CHR-71).
- `ve_self_update`: `Settings::retries_max` and `retry_wait` space the tries after a network error (CHR-71).
- `ve_self_update`: a switch to an older release holds; newer ones are downloaded and offered, not installed (CHR-71).
- `ve_update`: Pause and Resume for a download, which shows its speed, time left and a stalled line (CHR-71).
- `ve_update`: the menu lists the newest release and what happens to it, with Download now (CHR-71).
- `ve_release`: `Releases::pause` and `follow`, `Updates::newest` and `held`, `View::went_back`, `Layout::switch_if` (CHR-71).
- `ve-release sign --web-host` also puts the release's web build on its site; a failure there leaves the release good (CHR-70).
- `ve-release web-publish` moves a site to a published version, newer or older, and goes on after a broken upload (CHR-70).
- A site takes only the web build of a signed release, built from the commit its signed manifest names (CHR-70).
- The web upload signs in only to a server whose key is in `known_hosts`; the upload key goes into no agent (CHR-70).
- `ve_chart`: the core of every chart, without egui or a GPU: scales, ticks, marks, panes, names, hit test (CHART-1).
- `ve_chart`: the types of a chart are stable: built with constructors, later fields and marks break no caller (CHART-1).
- `ve_chart`: `svg` writes a chart for paper, `check` finds what a chart must not have (CHART-1).
- `ve_chart`: an axis of names, folded pauses with their length, and `Axis::text` for one value (CHART-4).
- `ve_chart`: a steep line has no steps, and names keep off points and their errors (CHART-1).
- `ve_chart`: bars on bars, boxes, points and circles coloured by a value, notes under the panes (CHART-4).
- `ve_shell::saved`: a saved state read down to the field; what does not read falls back alone (CHR-72).
- `ve_shell`: values that did not read are kept beside the state and named in one message (CHR-72).
- `ve_app::settings::Saved` reads an app's settings from eframe's storage field by field (CHR-72).
- `ve_app`: a widget that does not read keeps its place and data; its tile offers to start afresh (WID-28).
- `ve_app`: `ShellOptions::migrate_layout` takes a saved layout to a raised `layout_version` (WID-28).
- `ve_app`: layouts of the shell formats 1 to 3 open instead of starting fresh (WID-28).
- `ve_widget`: `Widget::replacement` lets a widget put another one in its place (WID-28).
- `ve_native`: a state file cut short loses only its damaged entries; the file of the last start fills them (PLT-28).
- `ve_chart_kinds::timing`: edge timing with jitter, eyes with a mask, bathtubs with the extrapolated part apart (CHART-6).
- `ve_chart_kinds`: fits with residuals, calibration lines, gamma spectra and decay curves, read with their errors (CHART-8).
- `ve_chart_kinds::radio`: Smith charts with circles, S-parameters, constellations and spectral masks; reads Touchstone files (CHART-7).
- `ve_theme::command_palette`: `Item::also` names what else finds an item, such as an id or a date (CHR-19).

### Changed

- **Breaking:** `ve_chart`: axes are arrows with level names; `Palette`, `Axis`, `Canvas`, `Ink` and `Part` gain members (CHART-1).
- `ve_chart_doc`, `ve_chart_typst`: the same axes in print; a long name gets smaller or breaks, never cut (CHART-10, CHART-11).
- `ve_theme`: segments and picture buttons that are on are turned round: light ground, dark picture (THM-58).
- What is on is turned round everywhere: bottom bar toggles, `Choice`, `Tile`, `ToggleChip`, `ActionChip`, the loop key, the theme pickers (THM-58).
- `ve_dash`: an open item of the bottom bar has a neutral ground in place of the red line (CHR-5).
- **Breaking:** `ve_dash`: `BarStyle::toggle_line_pitches` is gone with the line under a toggle (CHR-5).
- **Breaking:** `ve_theme`: `SegmentLook` has `on` and `ink_on` in the place of `wash` and `accent` (THM-58).
- `ve_chart`: small arrowheads instead of a solid line tell where values lie above or below the plot (CHART-1).
- **Breaking:** `ve_report` is now `vhrd_report`, from git `vhrdtech/vhrd_report`: `ve_report::X` becomes `vhrd_report::X`, files open unchanged (PLT-26).
- **Breaking:** every crate moves to egui 0.38.1, egui_tiles 0.19 and egui-phosphor 0.15; wgpu stays at 30.
- `egui_app_skill`: generated apps use egui 0.38; upgrade: follow `references/egui-0.38.md` line by line (PLT-2).
- The place of an app's main window is forgotten once, since eframe saves it in a new form.
- Text fields have wider padding at the sides, as buttons have, and are 2 points higher.
- The top bar's build badge shows the version only, plus "debug" on debug builds; its card has the rest (WID-8).
- **Breaking:** `BadgeExtra::tag` is now `channel`, shown on the badge's card; `Folded::badge` is gone (CHR-60).
- **Breaking:** `ve_chart`, `ve_chart_doc`, `ve_dash` and `ve_device` need exact_units 0.3.1 (CHART-1, DASH-28, DEV-2).
- Takes shrink_wrap 8c9e7c3, as wire_weaver 0.27.0 does; the bytes of a report stay the same (REP-1).
- The bottom bar counts only warnings and errors not on screen yet; its list says how many are left (CHR-5).
- **Breaking:** `ve_terminal::Chip` has a field `icon`, the kind of its target; `None` draws the name alone (TERM-4).
- `ve_terminal`: a chip without room for its name shows the link's number, never a stump of the name (TERM-4).
- **Breaking:** `ve_widget::FrameSpec` has a field `icon`; a literal without `..FrameSpec::default()` names it (FRM-29).
- `ve_dash`: `StatusLight` draws `Status::Off` as a hollow ring, not a filled grey dot (DASH-5).
- `ve_app`: a tab's tooltip says its LED's state first, how to drag it as a quiet last line (WID-14).
- `ve_app`: a tab wider than its bar cuts its title; LED and icon stay, the × goes last (WID-14).
- better_erc, zyablik, Portwright, Scopewright, eventfull: start with `ve_native::run_native` instead of `eframe::run_native` (PLT-24).
- Work that goes on with every window hidden belongs in `App::logic`: `ui` does not run then (PLT-24).
- **Breaking:** closing an OS window of widgets closes them, as their menus do; it no longer docks them back (FRM-25).
- **Breaking:** `Dock::show_viewports` returns the picks of closed windows; hand them to `Dock::apply` (FRM-25).
- **Breaking:** `Dock::close_viewport` is `Dock::bring_back` (FRM-25).
- better_erc, zyablik, Portwright: apps on `ve_app::Shell` get the closing without a change; a busy widget stays (FRM-25).
- **Breaking:** `ve_widget::Widget` is `Send` (WID-24).
- **Breaking:** `Shell::retain` takes a `Send + Sync + 'static` closure; other windows run it too (WID-24).
- **Breaking:** app views stay in the main window; their menu entries for other OS windows are off with the reason (WID-24).
- **Breaking:** `Applied::Opened`: the host opens that window; only a shared dock returns it (FRM-26).
- `ve_gpu`: a `Batch` in a window without `ve_gpu::install` logs one warning instead of nothing (GPU-2).
- `ve_demo`, `shell_demo` and `slots_demo` run on `run_windows`: each OS window draws by itself on Wayland (WID-24).
- **Breaking:** `ve_pinch::Pinch::start` takes the egui context and a window; pass `&cc.egui_ctx, cc` (PLT-21).
- **Breaking:** `ve_shell::Stall` has `seq`, its number by arrival, and `window`, the other window's title (CHR-28).
- `egui_app_skill`: generated apps start with `ve_native::run_windows`, their `App` is a `WindowApp`; upgrade notes below (PLT-2).
  - `main.rs`: `ve_native::run_windows(APP_ID, options, move |cx| Ok(Box::new(App::new(cx, Some(guard)))))`, no `Box` around the closure. It must be `Send`.
  - `Cargo.toml`: `ve_native` gets the features `persistence` and `accesskit`. Without `persistence` nothing is saved on Wayland.
  - `eframe::CreationContext` -> `ve_native::WindowCx`: `egui_ctx` and `storage` as before, `wgpu_render_state` -> `render_state`.
  - `impl eframe::App` -> `impl ve_native::WindowApp`; `&mut eframe::Frame` -> `&mut WindowFrame<'_>` in `logic` and `ui`.
  - `raw_input_hook` -> `raw_input`; `on_exit(gl)` -> `on_exit()`.
  - `save`, `auto_save_interval`, `clear_color`, `persist_egui_memory`: unchanged.
  - `Frame::wgpu_render_state()` -> `render_state()`; `info().cpu_usage` -> `cpu_usage()`; `storage_mut()` unchanged.
  - `CreationContext::gl` and `Frame::gl()` have no counterpart: take the glow context in a paint callback.
  - On Wayland with wgpu `event_loop_builder` and `centered` of the options do nothing.
  - `show_viewport_immediate`, `show_viewport_deferred`, `ve_native::show_window` -> `window.windows().open(key, builder, make)`.
  - `tests/ui.rs`: start the app with `ve_native::app_creator` in the `Host` wrapper; `h.state()` is no longer the `App`.
- `egui_app_skill`: generated apps start with `ve_native::run_native`; upgrade: replace `eframe::run_native` in `main.rs` (PLT-2).
- **Breaking:** `TransportState` and `TransportWords`: `rewind` is gone; `stretch`, `back` and `next` are new (THM-69).
- **Breaking:** `TransportAsk` gains `Stretch`, `Back` and `Next`; `Rewind` is the jump back clicked with Shift (THM-69).
- eventfull, Scopewright: give `back` where `rewind` was and handle the new asks (THM-69).
- `Transport::room`: a display with no run narrows to its word before it goes (THM-69).
- `ve_os`: one Hyprland listener per process; a window wakes only for what it read, never for a title (OS-5).
- **Breaking:** `ve_os`: `Hyprland::connect` and `with_sockets` take a `Sync` wake (OS-5).
- **Breaking:** `ve_shell`: `Body::action` takes the egui context (WID-25).
- `ve_app`: *Reset layout* and *Send to another machine* leave a widget that is busy or asks first (WID-25).
- **Breaking:** `TransportState` and `TransportWords`: `rewind` is gone; `through`, `back` and `next` are new (THM-69).
- **Breaking:** `TransportAsk`: `Stretch`, `Through` and `Pause` take the place of `PlayPause` (THM-69).
- **Breaking:** `TransportAsk` gains `Back` and `Next`; `Rewind` is the jump back clicked with Shift (THM-69).
- **Breaking:** transport jumps are `JumpKey`s: Shift+click stops at any track's start or end, Ctrl+click rewinds (THM-69).
- **Breaking:** `ve_basics::actions::Focus` gains `Grab` (CHR-69).
- `ve_basics`: a key's release and repeats go where its press went, also when the focus moves meanwhile (CHR-69).
- `ve_theme`: F10, Alt+letter and the side panels' Ctrl+B stay with a focused widget that grabs them (CHR-69).
- **Breaking:** `ve_release`: `Updates` has `newest` and `held`, `UpdateState::Downloading` has `line`; `Paused` is new (CHR-71).
- **Breaking:** `ve_self_update`: `FetchError::Status` and `UpdateError::Thread` are new variants (CHR-71).
- `ve_self_update`: Off ends a running download; another channel is checked at once (CHR-71).
- **Breaking:** `ve_frame::Slot` has a field `carried`; `Slot::new` makes one, `Dock::add_slot` adds one (WID-28).
- `ve_shell`: a raised `layout_version` no longer resets the panels, bars, density and colours (CHR-72).
- `ve_app`: `Shell::arrange` takes an arrangement with a widget that does not read; it shows as a tile (WID-28).
- Scopewright: load the app's settings with `ve_app::settings::Saved` in place of `eframe::get_value` (CHR-72).

### Fixed

- `ve_theme`: a segment that is on and disabled shows its picture and text; they had the colour of its ground (THM-58).
- `ve_theme`: the picked segment of a choice keeps its light ground under the pointer; its dark text was unreadable there (THM-58).
- `ve_frame`: folds, scroll places and focus in a body stay when its fallback scroll turns on or off (FRM-12).
- `ve_chart`: the up and down keys read marks at the same height one after the other instead of going back and forth (CHART-3).
- `ve_report_ui`: after a 503 of the server the window says that the report may have arrived (PLT-27).
- `ve_native`: a closing window waits for the thread that reads its pictures, which held the GPU at exit (PIC-6).
- `ve_theme`: the raised minus of powers of ten is there from the first frame; it was a box in it (THM-3).
- `ve_chart_kinds`: the power fit and the circuits of impedances use letters that the fonts have, no boxes (CHART-8).
- `ve_report_ui`: a full server no longer says "Not sent": the report may have arrived (PLT-27).
- `ve_theme`: a menu row or group that is off shows its reason also over a control with a tooltip (THM-55).
- `ve_app`: closing, popping out or sending the open tab shows the tab shown before it, not the first (WID-29).
- `ve_device`: a `Choice` and what is linked to it stay lit under the pointer while a request is on its way (DEV-2).
- `ve_device`: a `Lane` draws nothing where a sample is not a number, where it drew zero (DEV-2).
- `ve_chart_doc`: errors, limits and curves beside values are read in the unit of those, or in their own (CHART-10).
- `ve_chart_ui`: the raised minus of `10⁻⁶` is drawn, not a box (CHART-3).
- `ve_chart`: the pointer reads the pane it is in, not one close beside it (CHART-1).
- `ve_chart`: a scale of colours keeps its title and unit where a number stands at its very top (CHART-1).
- `ve_chart`: a name keeps off upright bars as narrow as its letters are high (CHART-4).
- `ve_chart`: bars far outside a fixed range are cut near the pane (CHART-1).
- `ve_chart`: `hit` finds a line before an area or a shaded mark close by (CHART-1).
- `ve_chart`: `hit` finds a point under the pointer before a line through it (CHART-1).
- `ve_chart`: where names have no room for all, the upper layers keep theirs (CHART-1).
- `ve_chart`: values past all places, tiny second axes and thousands of names no longer panic, hang or slow a frame (CHART-1).
- `ve_chart`: a dense line has no notch beside a steep peak; a missing first value draws no stray line (CHART-1).
- `ve_chart`: `check` takes one name as enough for an axis of names (CHART-1).
- `ve_app`: a tile that moves keeps the keyboard focus and the scroll positions inside it (WID-27).
- `ve_report`: `code` and `fenced` keep text as text in Markdown; versions in an issue stay as given (PLT-26).
- `ve_report_ui`: an issue and a file say who filled words in; an issue shows them as plain text (PLT-27).
- `ve_report_ui`: a part somebody else changed has to be scrolled to before anything leaves (PLT-27).
- `ve_update`: a crash notice in the app bar is one row; its buttons no longer wrap out of sight (CHR-55).
- `ve_terminal` paints its own ground, so a floating terminal is as black as one in a tile (TERM-2).
- `ve_dash`: a bottom-bar popover grows and shrinks with its content while it is open (CHR-5).
- `ve_basics`: Ctrl+Shift with a digit fires its action on keyboards where Shift makes it a symbol (CHR-1).
- `ve_terminal`: an open menu or dialog no longer shares its keys with the terminal under it (TERM-8).
- `ve_terminal`: a terminal that fills its tile no longer takes 4 points too many and makes it scroll (TERM-2).
- A window moved to a hidden workspace no longer freezes the app and its other windows (PLT-24).
- A window goes on when the main one was moved to a hidden workspace while nothing moved in it (PLT-24).
- `App::logic` goes on when the last seen windows are hidden shortly after each other (PLT-24).
- A hidden window that is told to close goes while the main one is hidden too (PLT-24).
- On OpenGL an app no longer stands still when a `show_window` window is hidden, as behind a tab (PLT-24).
- `ve_native::run_native` returns an error when the graphics fail while the app runs, as eframe does (PLT-24).
- Closing an OS window closes its widgets also when a widget discards that pass (FRM-25).
- `ve-release sign` of a release signed before says so and stops; it no longer asks or uploads again (CHR-56).
- `ve_backdrop`: with several windows on Hyprland each glass lines up with its own window (BACK-2).
- `ve_os`: an app counts as shown while any of its windows is, not only the one focused last (OS-5).
- `ve_os`: a window on a monitor Hyprland does not name no longer makes the app count as hidden (OS-5).
- `ve_os`: dropping the last `Hyprland` no longer waits for its thread (OS-5).
- `ve_picture`: a password in a scaled or moved layer is blanked where it is on the screen (PIC-1).
- `ve_self_update`: a switch during a download takes effect at once and is not lost on quit (CHR-71).
- `ve_update` builds without another crate that turns on the `icons` feature of `ve_theme` (CHR-60).

## [0.82.0] - 2026-12-23

### Added

- `ve-release sign`: `--key-database` or `--key-database-env`, `--key-entry` and `--key-attachment` read the key from KeePassXC (CHR-56).
- `ve-release sign`: `--yes` publishes without the question, for scripts (CHR-56).
- `ve_basics`: `RepaintOwner` and `Repainter`, a thread's wake of the window that never keeps the egui context (BAS-20).
- `ve_theme::shows_focus`: whether a widget draws the ring of the keyboard focus (THM-65).
- `StopSlider::stops_off`: single stops off in the list of a slider's value, each with its reason (THM-66).
- `ve_app`: `Shell::open_widget_beside` opens a widget as a tile beside the open ones, which stay as they are (WID-22).

### Changed

- **Breaking:** `ve-release sign` asks before it publishes; without a terminal it needs `--yes` or `--dry-run` (CHR-56).
- `ve-release sign`: frames show what is signed, typed passwords show stars and can be retried (CHR-56).
- `ve-release sign`: each slow step shows a spinner, then its duration (CHR-56).
- `Repainter` and `calls::waker` wake only while a shell or a `RepaintOwner` lives; without one, a warning is logged (BAS-20).
- `ve_dash`: a `BottomBar` without a shell needs a `RepaintOwner` for its jobs and messages to wake the window (BAS-20).
- `egui_app_skill`: generated apps are told to wake from threads with `shell.repainter()`; upgrade: replace `ctx` clones in threads (PLT-2).
- **Breaking:** `ve_theme`: `Palette::focus` is neutral; what marks a pick, a link or the text cursor takes `primary` (THM-65).
- **Breaking:** `ve_theme`: `SegmentLook` has a `focus`, the colour of the keyboard's ring (THM-65).
- The ring of the keyboard focus is thin and neutral, and a mouse click shows none, in every widget (THM-65).
- `StopSlider` and `LevelBar` move only by their handle; the slider's value opens a list of its stops (THM-66).
- `Segments::fill_width` gives every segment one width; one with longer words keeps them whole (THM-68).

### Fixed

- Closing an app no longer crashes in libEGL now and then: no thread keeps the egui context (BAS-20).
- `ColorRow`: the gaps are even, and the picked colour has a neutral outline off its neighbours (THM-67).

## [0.81.0] - 2026-12-23

### Added

- `ve_shell`: `ShellOutput::quit_cancelled`, the frame the person cancels the quit dialog (WID-9).
- `ve_app`: each owner keeps its own tile layout: `Shell::show_owner`, `owner`, `owners`, `close_owner` (WID-20).
- `ve_app`: `Shell::reveal_widget` brings an open widget's tab forward and says whose page holds it (WID-21).
- `ve_graph`: `canvas`, its camera, calm hover and overlay for other canvases to stand on (GRAPH-7).
- `ve_diagram`: a new crate, layered diagrams with rows, ports, nested frames, folding and edges around nodes (DIAG-1, DIAG-2).
- `ve_diagram`: `DiagramView` with pan, zoom, selection, highlight and switches in edges (DIAG-3).
- `ve_diagram`: `to_svg` exports the picture as drawn (DIAG-4).
- `ve_device`: `Flow::tint`, and `State::is_dim`, `word` and `why` are public (DIAG-3).
- `ve_demo`: a page of the layered diagram, and one in the style book (DIAG-5).
- `ve_theme`: `ActionButton::takes_enter`, a plain button that Enter answers with in a `Dialog`: Save (THM-62).
- `ve_theme`: `props::focus_edge` and `TextField::focus_edge`, the edge of a field with the keyboard (THM-62).
- `ve_device`: `Kind::ink`, a kind's colour for a word (THM-60).
- `ve_dash::Reading` and `Readout`: a live number whose sign, digits, prefix and unit keep their places (DASH-28).
- `StatTile::reading` and `ActionChip::reading` show a `Reading` (DASH-28).
- Screen readers get the name and value of a `StatTile` (DASH-28).
- `ve_device::Number::from` takes any `ve_dash::Reading` (DEV-6).
- `ve_device::Number::written`: a number's digits and unit as one place keeps them, for a face of your own (DEV-6).
- `ve_theme::Tip`: the card a button shows on hover, with its name, key and text or reason (THM-64).
- `ActionButton::key`, `Segment::key` and `KeyText::key`: the key shown on the card (THM-64).

### Changed

- **Breaking:** `ve_app`: `Shell::arrangement_of` and `arrange_beside` take the owner whose layout is meant (CHR-66).
- **Breaking:** `ve_app`: a page without a layout takes the arrangement's as it is, without the fresh one (CHR-66).
- `ve_app`: layouts saved by older versions are dropped, as desks are now saved per owner (WID-20).
- **Breaking:** `ve_update`: `Relaunch::planned` gives an owned `Planned` (CHR-9).
- **Breaking:** `ve_theme`: `selection.stroke` is the text colour; take `Palette::focus` for a red mark (THM-62).
- `ve_theme`: a list's scroll bar, a picked row's icon and a changed setting are neutral, not red (THM-62).
- `ve_theme`: the menus' tool buttons that are on have neutral ink and a thin red lower edge (THM-62).
- `ve_theme`: the command palette marks matched letters in `accent`; a tag without a category is neutral (THM-62).
- `ve_theme`: an accent colour no longer tints what is picked (THM-62).
- `ve_device`: `Kind::color` reaches 3:1 on a panel in the light theme too (THM-60).
- **Breaking:** `ve_device::Number::of` takes the unit by value, `Number::count` a `&str` (DEV-6).
- A `ve_device::Number` changes its prefix with a margin, so it no longer flips at the limit (DEV-6).
- `ve_dash` and `ve_device` need exact_units 0.2.0, for `Field` (DASH-28).
- Buttons show one card on hover; the reason of one that is off follows "Off:" (THM-64).
- **Breaking:** `ve_theme::transport::KeyText` has a field `key`; build it with `KeyText::new` (THM-64).

### Fixed

- `ve_app`: widgets of two pages or owners no longer get the same id, so they share no egui state (WID-20).
- `ve_update`: `Relaunch::cancel` takes a restart back, so a quit after a cancelled close no longer restarts (CHR-9).
- `ve_device`: picked text in a `TextEntry` is readable, it had the colour of the field's edge (THM-62).
- Two `ve_device::Value`s of one name in a row keep a width each (DEV-6).

### Removed

- **Breaking:** `ve_device::Number::digits`, `unit` and its `PartialEq`; show it in a `Value` (DEV-6).

## [0.80.0] - 2026-12-23

### Added

- Style book: a page on composing a panel, with its line and its strip (BOOK-1).
- `ve_device`: the controls of a device panel, twelve kinds, each drawn in ten states (DEV-2).
- `ve_device`: `Number`, values with fixed decimals, a real minus and the unit apart, on exact_units (DEV-2).
- `ve_device`: `PanelCard`, `Section` and `block`, the card of a panel with its foot line (DEV-2).
- `ve_device`: `PanelLine` and `Strip`, a panel in one line and a device in 64 points (DEV-2).
- `ve_device`: `Tick`, `ContactBox` and a whole Power panel as the example to copy (DEV-2).
- `ve_theme`: `Kinds`, one colour per kind of measured value, and `wash`, the neutral ground of a pick (THM-60).
- `ve_theme`: `TextField::height`, `fill` and `without_tooltip`; `Piece::Arc` in line pictures (DEV-2).
- `ve_device`: `BoardPicture` of a `Board` in millimetres, and `PlugFront`, a USB-C plug's contacts (DEV-3).
- `ve_device`: `Lane::bottom`, a lane that goes below zero, with a line at zero (DEV-4).
- `ve_device`: `Number::amp_hours` and `watt_hours`, charge and energy from coulombs and joules (DEV-4).
- `ve_device`: `gallery::meter`, a Meter panel whose current can flow back, on the *Device panel* page (DEV-4).
- `ve_demo`: the *Device panel* page, every control in every state (DEV-2).
- Style book: a page per topic with pictures drawn by the parts and their code; `just book` builds it (BOOK-1).

### Changed

- **Breaking:** `ve_theme`: `Palette::selection` is neutral; a thin red bar or edge marks what is picked (THM-61).
- `ve_theme`: `Switch`, check boxes and `StateMark::Live` are green when on (THM-61).
- `ve_theme`: `Spinner`, `ProgressRing`, the other loaders and `StateMark::Computing` are blue (THM-61).
- `ve_theme`: picked segments, cards, tabs and count pills have a neutral ground (THM-61).
- `ve_dash`: the bottom bar shows progress in blue and recording in green (THM-61).
- `ve_view3d`: selected faces and edges take the theme's red mark, brighter than before (THM-61).
- `ve_theme`: the hatch of things that are off is quieter, so labels on it read better (THM-41).

## [0.79.0] - 2026-12-22

### Added

- `ve_theme`: `menu`, the parts of a settings menu: header, group, tiles, sliders, colour rows, digits, footer (THM-55).
- `ve_theme`: `menu::StateMark`, one mark for live, computing, done, stale, unsaved and failed (THM-55).
- `ve_theme`: `menu::FlyoutMenu`, short rows that open a panel of controls beside them (THM-56).
- `ve_theme`: `menu::SideTabs`, tabs down a panel's side, one size for every content (THM-57).
- `ve_theme`: `Segmented::picture_item`, `in_menu` and `digits`: pictures, a menu row's size, the number font (THM-17).
- `ve_demo`: the *Menus* page (THM-55).
- `ve_dash`: `StatusLight::share`, a pie for something under way, and `StatusLight::paint_at` (DASH-5).
- `ve_theme`: `paint::pie`, a share of a disc filled clockwise, and `paint::turning_pie` for an unknown share (THM-24).
- `ve_theme`, `ve_dash`: `StateMark` and `StatusLight` turn a sector while the share done is not known; `UNKNOWN_SHARE` is gone (DASH-5).
- `ve_theme`: `segments::Segments`, one control for choices, toggles, actions, menus and values in a group (THM-58).
- `ve_theme`: `segments::strip`, a run of controls that is a piece of its bar (THM-58).
- `ve_theme`: `transport::Transport`, record, play, stop, rewind, loop, speed and the playhead in one piece (THM-59).
- `ve_theme`: `TopBar::unmarked`, global buttons drawn without a mark for on (THM-58).
- `ve_dash`: a bar slot can fill its whole cell (THM-58).
- `ve_demo`: the *Segmented control* and *Transport* pages (THM-58, THM-59).

### Changed

- `ve_theme`: `Segmented` draws as the segmented control: a tint and an underline on the pick (THM-58).
- `ve_app`, `ve_frame`, `ve_shell`: button groups in tab strips, frames and bars are one piece each (THM-58).
- `ve_backdrop`, `ve_spacemouse`: settings choices use the segmented control (THM-58).
- **Breaking:** `im_promise` follows its default branch; apps naming it drop `branch = "next"` (BAS-17).

### Fixed

- `ve_app`: tab bars hold widgets only; a split dropped, added or saved in one takes its place (WID-18).

## [0.78.0] - 2026-12-22

### Added

- `ve_shell`, `ve_theme`: `Tab::off_rail` and `View::off_rail`, a docked tool without a toggle on the rail (CHR-37).

## [0.77.1] - 2026-12-21

### Fixed

- `ve_app`: a tab's LED shows its text and the help cursor under the pointer, its × only "Close" (WID-14).
- `ve_frame`: `header_led` shows the help cursor (WID-14).

## [0.77.0] - 2026-12-21

### Changed

- `ve_self_update`: **Breaking:** `Config::launcher_file`; a release marked good replaces the launcher in the install's root (CHR-51).

### Added

- `ve_launch`: `Install::place_launcher` replaces a running launcher with the one a release carries (CHR-50).

### Fixed

- `ve_launch`: on Windows a restart into an update starts the release; it failed with `os error 6` (CHR-50).
- `ve_launch`: on Windows a start works when the parent passed closed or missing standard handles (CHR-50).

## [0.76.1] - 2026-12-21

### Fixed

- `ve_app`: `Shell::arrange_beside` brings the arrangement's active tab to the front, not the first added (CHR-66).

## [0.76.0] - 2026-12-21

### Added

- `ve_app`: `Shell::arrangement_of`, `Shell::arrange_beside`, `Shell::retain`: one owner's tabs cut out, added beside the open ones (CHR-66).

## [0.75.0] - 2026-12-21

### Added

- `ve_app`: a band in the owner's colour on each tile's tab or header while several owners have tiles open (CHR-64).
- `ve_widget`: `Widget::owner`; `ve_app`: `Views::owner`, `Shell::owner_band`; `ve_frame`: `Owner`, `WidgetFrame::band` (CHR-64).
- `ve_theme`: `Palette::owner`, the owner colours by turn from the categorical palette (CHR-64).
- `ve_app`: `Shell::arrangement` and `Shell::arrange`: take a shell's widgets and tiles, apply them in place (CHR-65).

## [0.74.1] - 2026-12-21

### Fixed

- `ve_shell`, `ve_app`: build for `wasm32-unknown-unknown`; `ve_theme::Look` gives the brand colours there (PLT-23).

## [0.74.0] - 2026-12-21

### Added

- `ve_shell`, `ve_app`: `ShellOptions::panels_shown`, how much of each side panel a fresh layout shows (CHR-62).

## [0.73.0] - 2026-12-20

### Added

- `just demo` opens ve_demo; arguments pass through, e.g. `just demo --page view3d`.

### Changed

- `ve_spacemouse`: `Nav::turn_flat`: a flat page turns with the twist; the demo canvas no longer turns on a rock (SPM-10).
- `ve_demo`: the SpaceMouse and 3D view pages share one puck and mapping; the settings are on the SpaceMouse page (SPM-12).

## [0.72.0] - 2026-12-20

### Changed

- `ve_basics`: **Breaking:** calls are `im_promise` promises run off the UI thread; `Calls` is removed (BAS-17).
- `ve_basics`: **Breaking:** `Feed` takes the error type, `send` takes a maker, `poll` returns `Result`s (BAS-17).

### Added

- `ve_basics`: `calls::status` draws a call: a late spinner with progress or retry, a failure with Retry (BAS-17).
- `ve_shell`: `ShellOptions::calls`; the Debug window lists the calls in flight (CHR-61).
- `ve_shell`: frames over `ProcessSettings::slow_frame` log `ui.frame.slow` with the calls started in them (CHR-61).
- `ve_demo`: a calls page with a simulated device: timer reads, commands, a download, retries and Retry (BAS-17).

## [0.71.0] - 2026-12-20

### Added

- `ve_theme`: `TopBar::badge_extra` adds a tag, a mark, a part and a menu head to the build badge (CHR-60).
- `ve_update`: `UpdateBadge` shows the channel, a newer release, progress, Restart and the kept releases in the badge (CHR-60).
- `ve_shell`: `Slots::badge` adds to the top bar's build badge (CHR-60).
- `ve-release sign --secret-key -` reads the secret key from stdin, before it asks for the passphrase (CHR-56).

### Changed

- `ve_release`: **Breaking:** `view::Updates` has a new field `channel`, the channel the check reads (CHR-60).

### Fixed

- `ve_self_update`: a channel with no manifest yet (404) has no release, not a failed check; beta falls back to stable (CHR-51).

## [0.70.0] - 2026-12-19

### Changed

- `ve_update`: `Relaunch` on Windows starts the program without a console window, for the console launcher (CHR-50).
- `ve_launch`: **Breaking:** `Launcher` gains `exit_codes` and `watch`; a graphical start no longer replaces the launcher (CHR-50).
- `ve_update`: **Breaking:** `Relaunch::exec` is `finish`, giving `main`'s exit code; `Relaunch::watched` restarts through the launcher (CHR-9).
- `ve_basics`: **Breaking:** `Fired` has a new field `key`; `MenuItem` has a new variant `Dynamic` (CHR-54).
- `ve_update`: **Breaking:** the `Releases` model moved to `ve_release::view` (re-exported); `View` gains `updates` (CHR-9).

### Added

- `ve_theme`: `DocTab::renamable` edits a tab's name in place on a double-click or F2; `DocTabsOutput::rename` reports it (CHR-59).
- `ve_launch`: new std-only crate holding `state.toml`, `release.toml` and trials; ve_release re-exports them (CHR-50).
- `ve_launch`: a start whose current release lost its program runs the good release and records why (CHR-50).
- `ve_launch`: `Launcher` starts the current release: `exec` on Unix, a console hand-off on Windows (CHR-50).
- `ve_launch`: `Launched::from_env` tells a release its install, trial and launcher; `set_app_id` sets the AppUserModelID (CHR-50).
- `ve_basics`: `DynamicMenu` and `DynamicEntry` give a submenu (File > Recent) entries set each frame; a pick fires `Fired::key` (CHR-54).
- `ve_theme`: the top bar's menus and the folded menu show dynamic entries with marks, tooltips and disabled reasons (CHR-54).
- `ve_update`: the bar shows an update check: checking, available with Download, progress, verifying, failed; menu Check for updates (CHR-9).
- `ve_self_update`: new crate; background checks, rustls downloads, verify, switch; `SelfManaged` feeds the update bar (CHR-51).
- `ve_release`: feature `schemars`: a JSON schema for `Channel` (CHR-51).
- `ve_self_update`: `Config::keys` is optional; a build without release keys never checks and says why (CHR-51).
- `ve_release_cli`: new crate; `ve-release manifest` writes a release's unsigned manifest from its built packages (CHR-52).
- `ve_update`: `CrashNotice`: the last run's crash, once, first in the bar, with the note and Reopen (CHR-55).
- `ve_launch`: a graphical start waits on the release, forwards stop requests and restarts on `RESTART_CODE` (CHR-50).
- `ve_launch`: an exit that is no quit leaves a crash note, read once with `crash::take_unseen`; bounded count (CHR-50).
- `ve_release_cli`: `ve-release sign` checks a draft's attestations and hashes, signs its manifest with minisign, publishes it (CHR-56).
- `ve_release_cli`: `--color`; steps and errors are coloured on a terminal (CHR-56).

### Fixed

- `ve_release`: adding a release folder works on Windows, which refused to sync a file opened read-only (CHR-48).
- `ve_launch`: a start that meets a busy program file (`ETXTBSY`) tries again instead of failing (CHR-50).
- `ve_update`: Restart's question fits a one-row status bar: answers always show, the question is cut (CHR-9).
- `ve_update`: Restart's question clears once nothing is busy any more, instead of waiting for an answer (CHR-9).

## [0.69.0] - 2026-12-19

### Added

- `ve_theme`: `Dialog`, the one modal layer: title, body, buttons with typed answers; Escape or outside dismisses (THM-53).
- `ve_release`: new crate; `manifest` checks a minisign-signed release manifest: keys, app, channel, serial, target, size (CHR-47).
- `ve_release`: safe unpack of release archives (tar.gz, zip): no escapes, links or devices; capped entries and bytes (CHR-48).
- `ve_release`: write-once release folders, atomic `state.toml` switch, trials falling back to the last good release, prune (CHR-48).
- `ve_release`: Linux install and uninstall: launcher, desktop entry and icon in the home; settings and data kept (CHR-48).

## [0.68.0] - 2026-12-18

### Added

- `ve_i18n`: Fluent translations per crate, compile-checked `t!`, English fallback, pseudo-language, locale check test (I18N-1).
- `ve_demo`: a Translations page: English or the pseudo-language, unit symbols, plural forms, the app's term (I18N-1).
- `ve_frame`, `ve_widget`: `WidgetFrame::flush` and `FrameSpec::flush`: the body meets the frame's edges, no padding (FRM-24).

## [0.67.1] - 2026-12-18

### Fixed

- `ve_theme`: the top bar narrows the search field before folding the menus or tabs; 1100 points keeps both (CHR-45).

## [0.67.0] - 2026-12-18

### Added

- `ve_dash`: `Item::slot`, a bottom bar cell the app draws with its own widgets (CHR-44).

### Fixed

- `ve_theme`: with document tabs the search field stays centred; the tabs stand left of it (CHR-42).
- `ve_shell`, `ve_frame`: the dock meets the top bar, side panels and window edges, with no 8-point margin (CHR-43).

## [0.66.0] - 2026-12-18

### Added

- `ve_dash`: `Job::uncancellable`, a job that cannot be stopped (CHR-41).

### Fixed

- `ve_dash`: a job marked `uncancellable` shows its progress with no Cancel, the reason in its tooltip (CHR-41).

## [0.65.0] - 2026-12-18

### Added

- `ve_shell`, `ve_app`: `ShellOptions::scope`, a shell whose egui ids and saved keys stay apart from another's (CHR-39).
- `ve_shell`: `ShellOutput::closing`, `Shell::scoped_id`, `scoped_id` and `scoped_key` (CHR-39).
- `ve_frame`: `Dock::set_scope` (CHR-39).
- `ve_theme`, `ve_shell`: `DocTabs::menu`, a document tab's context menu; picks in `DocTabsOutput::menu` (CHR-40).

### Changed

- `ve_shell`: the close dialog acts on its shell's viewport and says Close outside the root window (CHR-39).
- **Breaking:** `ve_theme`: `DocTab` is no longer `Copy` (CHR-40).

## [0.64.0] - 2026-12-18

### Added

- `ve_theme`: `TopBar::documents`, the open documents as tabs with close, new and a fold of the rest (CHR-38).
- `ve_shell`: `Slots::documents` and `ShellOutput::documents`, the top bar's document tabs in the shell (CHR-38).

## [0.63.0] - 2026-12-17

### Added

- `ve_shell`: `Slots::tools`, tool panels toggled at the left rail's foot into a lower split, saved (CHR-37).
- `ve_shell`, `ve_app`: `ShellOptions::first_tool`, the tool a fresh layout opens (CHR-37).
- `ve_shell`: `Tab::panel` and `Slots::place_panel`, a page's own left panel shown only with that page (CHR-37).
- `ve_theme`: `SidePanel::tools`, `tool_ui` and `empty`; `PanelResponse::tool_pick`, `ToolPick` (CHR-37).

## [0.62.1] - 2026-12-16

### Fixed

- `ve_basics`: the app menu and the build tooltip label the commit time "committed", not "built" (BAS-4).

## [0.62.0] - 2026-12-15

### Added

- `ve_theme`: `SidePanel::places` puts places above a divider on the views rail; `View::light` (CHR-36).

### Changed

- `ve_shell`: with `Slots::nav` and `Slots::left_tabs`, the places stand on the tabs' rail, not in a list (CHR-36).

### Removed

- **Breaking:** `ve_shell::Tab::places`; the shell no longer adds a *Pages* tab of places (CHR-36).

## [0.61.1] - 2026-12-14

### Fixed

- `Tone::Accent` is the teal `accent` again, not `focus`'s brand red that read as an error (THM-4).

## [0.61.0] - 2026-12-14

### Added

- `ve_dash`: hovering the bottom bar's progress strip names each running job with its percent and time left where
  known, and in vernier mode says it can be switched (CHR-5).

### Changed

- `ve_dash`: the vernier progress strip dropped its thin rail and tall reading tick; the hover gives the exact
  percent instead (CHR-5).

## [0.60.1] - 2026-12-14

### Fixed

- `ve_os`, `ve_shell` and `ve_pinch` build for Windows; there the pressure watcher reports every source off (OS-6).

## [0.60.0] - 2026-12-14

### Added

- `ve_basics`: `Draft<T>`, a draft edited apart from the value in force, with bounded undo (BAS-16).
- `ve_basics`: `calls`: futures polled per frame, bounded, waking egui; a timer `Refresh` and a panel `Feed` (BAS-17).
- `ve_basics`: `countdown(now, until)`, the time left as minutes and seconds, "4:05" (BAS-18).
- `ve_basics`: `hover_link_outline` lights a linked item with the caller's stroke and radius instead of the default outline (BAS-19).
- `ve_settings`: the settings panel's rows made from `vc_settings` entries, with value, origin, problem and Reset (CHR-35).
- `ve_theme`: `props::TextField`, a text committed on Enter or a click elsewhere, taken back with Escape (THM-48).
- `ve_theme`: `ActionButton`, a plain, primary, danger or icon button off with the reason it says; hatched when off (THM-49).
- `ve_theme`: `motion::blink` and `motion::blink_after` blink a thing in place, steady under reduced motion (THM-50).
- `ve_theme`: `ConfirmButton`, a button that asks in place, with Cancel and a crit confirm, before it acts (THM-51).
- `ve_theme`: `ActionButton::tone` colours a plain button's label in a tone's ink (THM-51).
- `ve_theme`: `props::Group::raised` and `Group::edge(Option<Tone>)` make a group a card with a toned edge (THM-52).

### Changed

- `ve_theme`: `UiExt::primary_button` and `danger_button` in a disabled `Ui` are hatched on the plain fill, not a faded fill (THM-49).
- **Breaking:** `motion::Motion` gains `blink_secs` (0.6 s) and `blink_for_secs` (8 s) (THM-50).

## [0.59.1] - 2026-12-13

### Fixed

- `ve_theme`: a rail's icons stand under the top bar's panel switch; `Chrome::rail_width` is 52 comfortable, 48 compact (CHR-6).

## [0.59.0] - 2026-12-13

### Added

- `ve_theme`: a side panel's icon may be an SVG icon with colour slots (`panel::Icon::Svg`, `From<&'static SvgIcon>`), drawn in the theme's slot colours on rows and the rail (CHR-6).
- `ve_shell`: `Tab::off(why)` and `ve_theme`'s `View::off(why)`: the tab's icon is drawn in the off colour and its hover card says why; a click still picks it (CHR-16).

### Changed

- `ve_theme`: a side panel's rail draws each icon at `Chrome::rail_icon` (22), whose live area is as wide as the top bar's panel switch, and grows its buttons to fit; at rest an icon's ink is muted, hovered or picked it is the text colour, as on the switch. A row disabled with a reason is drawn off on the rail too, with the reason on its card, and its click is ignored (CHR-6).
- `ve_theme`: a row's Phosphor icon is drawn in the icon face at `Chrome::icon`, not as 13 pt monospace text (CHR-6).
- **Breaking:** `Chrome` gains `rail_icon`, and `panel::Icon` gains `Svg` with the `icons` feature (CHR-6).

## [0.58.1] - 2026-12-12

### Fixed

- `ve_dash`: closing a bottom-bar popover with a click away no longer flashes the item's focus ring (CHR-5).
- `ve_theme`: closing the command palette with a click no longer flashes the scrim over the window (CHR-19).

## [0.58.0] - 2026-12-11

### Changed

- `ve_theme`: the brand set's interaction colour (primary, focus, selection) is the brand red, not the CAN teal (THM-18).
- `ve_dash`: bottom-bar values have no hover ground; popover items and on toggles show a short line under them (CHR-5).

## [0.57.0] - 2026-12-10

### Added

- `ve_graph`: `Edge::flow` moves dots along an edge, faster and denser with its rate; the demo gets a rate per edge and a slider (GRAPH-6).

### Changed

- `ve_graph`: hover dims the rest only after `hover_delay` of rest and fades over `hover_fade`; the item sticks near the pointer (GRAPH-5).

## [0.56.0] - 2026-12-10

### Added

- `ve_graph`: a graph of nodes, edges, hyperedges and clusters with the caller's ids, labels, colours and tooltips (GRAPH-1).
- `ve_graph::Layout`: a force-directed layout with clusters kept apart, settling in under 300 steps for 50 nodes (GRAPH-2).
- `ve_graph::GraphView`: the graph canvas with pan, zoom, hover, selection and node drags (GRAPH-3).
- ve_demo page `graph`: an agent graph of 50 nodes with every force a slider, settle time and frame rate (GRAPH-4).

## [0.55.0] - 2026-12-09

### Changed

- *Windows › Center on screen* is greyed with its reason on Wayland and the web; `ShellOptions::session` (WID-8).

## [0.54.0] - 2026-12-09

### Added

- `ve_alloc_count::thread_allocs`: the calling thread's allocations, for measurements while other threads allocate (WID-11).
- `Slots::nav` with `Slots::left_tabs`: the places list is one tab of the left panel, marked `Tab::places` (CHR-33).
- `ve_theme::panel::SidePanel::show_views` and `View::list`: rows in one view, free content in the others (CHR-33).
- `ve_theme::EmptyState`: a view's title, what will appear, and its actions, disabled ones with their reason (THM-47).
- Each page of `Slots::nav` has its own widgets and tiles; `ShellOptions::page_layout` gives a page its fresh layout (WID-15).
- `Shell::page`, `page_widgets` and `is_page_empty`; `ve_shell::Body::place` names the page shown each frame (WID-15).
- A widget's ☰ menu opens it alone in an OS window of its own, saved with the layout (FRM-21).
- `Dock::scoped`: several docks in one app keep their window ids apart (FRM-21).

### Changed

- **Breaking:** the navigation list's pick is `Shell::place` and `Shell::pick_place`, apart from the left tab's (CHR-33).
- **Breaking:** `ViewportSlot::viewport_id` is `Dock::viewport_id`; `Placement` has `alone` (FRM-21).
- Layouts saved before pages had tiles of their own are dropped once, with a log line (WID-15).

### Fixed

- A side panel's title is a label a screen reader reads; it was painted without a node (CHR-34).

## [0.53.4] - 2026-12-08

### Added

- `ve_pinch::Pinch`: a trackpad pinch on Wayland as egui's zoom; `ve_app::Shell` feeds it (PLT-21).
- `Slots::settings`: the app declares its rows on the Settings window each frame; `Shell::open_settings` opens a page (CHR-11).
- A settings category declared again under its key joins that page, so an app adds rows to the shell's (CHR-10).
- `SettingsPanel::title_row(false)`: no title of its own in a titled window; wide, the search field heads the sidebar (CHR-10).

### Fixed

- Each settings row's Reset and Undo are named for its setting, so a screen reader tells them apart (CHR-10).
- The shell's Settings window names itself once, in its header band; the panel's second title row is gone (THM-22).

## [0.53.3] - 2026-12-08

### Added

- `ve_gpu::Batch::paint_moved`: a batch drawn again moved by an offset, from the frame's one upload (GPU-8).

## [0.53.2] - 2026-12-08

### Fixed

- The bottom bar's `Item::popover` stays open on clicks inside the app's content; a click outside or Escape closes it (CHR-5).

## [0.53.1] - 2026-12-07

### Changed

- `ResumeGuard::frame` trims at `Hidden` after `trim_after` once per hidden stretch; the shell uses the guard's trim (CHR-32).
- Template: the generated app warms its content through `ResumeGuard` and trims after a long hide (PLT-2).
  **Upgrade notes:** add `ve_shell` to `Cargo.toml`; in `app.rs` add a `resume: ResumeGuard` field, `eframe::App::logic` calling `self.resume.frame(ctx)`, and wrap `content` in `ve_shell::resume::part`.

## [0.53.0] - 2026-12-07

### Added

- `ve_demo --stall-log MS` prints each frame over MS with faults and scopes; `Stall` implements `Display` (CHR-28).
- `ve_os::resume`: a return starts on a shown edge, a gap with swap, a swap drop or a fault spike (OS-9).
- `ve_os::Prefetcher` runs one prefetch per return, started early from a listener thread or by the return (OS-9).
- `ve_os::hyprland::Hyprland::on_shown` runs a hook on the listener thread when the window's workspace is shown again (OS-9).
- `ve_shell::ResumeGuard`: on a return the chrome draws first, then the app part by part under a frame budget (CHR-32).
- `ve_shell::resume::part` shows a muted "Coming back…" for a waiting part; ve_app gates each tile's body (CHR-32).
- Settings window *Coming back*: part by part, frame budget, longest warming, prefetch; Debug counts frames over budget (CHR-32).

### Changed

- **Breaking:** `ResumeSettings` gains `frame_budget`, `rules` and `prefetch`, and is no longer `Eq` (CHR-32).

### Fixed

- Folded top bar menus no longer let the hover through to tabs and panel edges under them (CHR-31).

## [0.52.0] - 2026-12-07

### Added

- `ve_os::presence`: shown, background or hidden from the window system, Hyprland and an idle rule, each sure or guessed (OS-5).
- `ve_os::hyprland` says whether the window's workspace is shown and focused; `for_context` shares one listener per egui context (OS-5).
- `ResumeSettings`: the shell trims after the app was surely hidden for `trim_after`, and on a memory pressure edge (CHR-29).
- While surely hidden the shell draws only its chrome; widget logic still runs, also in eframe's logic-only frames (CHR-29).
- The Debug window's *Presence and pressure* section: presence with each source, pressure files, edges and averages (CHR-29).
- `ve_os::psi::Watcher`: PSI triggers on the machine's and own cgroup's memory pressure; a thread counts edges and wakes the UI (OS-6).
- `ve_os::Prefetch` brings swapped memory back on 4 worker threads, bounded, with progress and cancel (OS-7).
- `ve_os::HotSet` captures the resident pages before a hide, so a prefetch brings those back first (OS-7).
- `ve_os prefetch-trial` measures how fast a prefetch brings a buffer back from swap per thread count (OS-7).
- `ve_os::psi` reads memory pressure averages from `/proc/pressure/memory` (OS-7).

### Changed

- **Breaking:** widget logic runs in the new `Body::logic`, not `Body::begin`; ve_app implements `eframe::App::logic` (CHR-29).
- **Breaking:** `RehearsalSettings::record_limit` (30 s) and `RehearsalOutcome::TimedOut`: a rehearsal short of frames gives up (OS-4).

### Fixed

- The swap rehearsal ends on an idle app: it asks for the frames it records (OS-4).
- The Hyprland listener bounds what it reads from Hyprland's sockets: 8 MiB per answer, 64 KiB per event line (OS-5).

### Removed

- **Breaking:** `ve_backdrop::Hyprland`; the listener is now `ve_os::hyprland::Hyprland` (OS-5).

## [0.51.0] - 2026-12-07

### Added

- `ve_basics::snapshot`: a worker publishes a view `ui()` takes each frame; UX guide rule "comes back fast" (BAS-12).
- `ve_basics::trim`: parts register what memory they can rebuild; `run` drops it at a level and reports bytes per part (BAS-13).
- `ve_alloc_count::trim()` hands free heap memory back to the kernel through glibc's `malloc_trim` (BAS-13).
- The `ve_theme` icon cache, `ve_gpu`'s buffers and `ve_backdrop`'s wallpaper copy are parts of the trim registry
  (BAS-13).
- `Widget::trim` and `trim_bytes` for a widget's rebuildable state, `ShellOptions::trim` for the app's own, and
  `Shell::trim` in `ve_shell` and `ve_app` to trim it all (BAS-13).
- A *Memory* section in the Debug window: each part's bytes, *Trim (hidden)* and *Trim (pressure)* buttons, the
  last report. In ve_demo a pressure trim took RSS from 218 to 207 MiB (BAS-13).
- `ve_os`: UI-thread page faults, resident and swapped memory, mappings and the own cgroup from procfs (OS-1).
- `ve_os watch PID|NAME` follows any process's main-thread faults, CPU and swap across a switch-back (OS-2).
- Feature `phase-timing`: eframe's tessellate, upload, submit and present show as scopes of each recorded frame (BAS-14).
- The shell counts UI-thread page faults per frame, reads swap after a pause, keeps a stall log (CHR-28).
- Swap rehearsal: a Debug window button and `ve_demo --rehearse-swap` swap the app out, print the switch-back (OS-3).

### Changed

- **Breaking:** `ve_gpu::install` and `install_with` take the egui context first, to list the buffers in its trim
  registry (BAS-13).

## [0.50.0] - 2026-12-07

### Added

- `ve_native::ImeEchoFilter` drops the input method's empty echoes; `ve_app::Shell` runs it in `raw_input_hook` (PLT-17).
- `motion::slide`, `Motion::of_ctx`, `Motion::progress`, `motion::reduced_in` and `duration_in` for transitions (THM-39).
- `PropertyRow::inline`, `hint` and `disabled_because`: name left, control right, stacked when narrow (THM-40).

### Changed

- Top bar panel icon, frame fold, glow and pluck, palette fade, reveal flash, steady widths: eased, slowed in slow motion (THM-39).
- **Breaking:** `ve_frame::GLOW_SECS` and `PLUCK_SECS` are `f32` (THM-39).

### Removed

- **Breaking:** `ve_frame::FOLD_SECS` and `command_palette::FADE_SECS`; both take the panel time now (THM-39).

### Fixed

- The open command palette no longer repaints every frame on Wayland with an input method (CHR-26).
- The palette's and menus' pixel shadow is rasterised once per size, not every frame (CHR-27).

## [0.49.0] - 2026-12-07

### Added

- `paint_disabled_hatch`: disabled segments, cards and toggle chips are hatched, muted and take no hover (THM-41).
- `UiExt::check` and `UiExt::switch`: the props check box and switch in one call (THM-45).

### Changed

- **Breaking:** `checklist_item` moved from `ve_basics` to `ve_theme`, which has the check box (BAS-6).
- Every check box and toggle in the crates is ve_theme's; clippy refuses egui's `checkbox` and `toggle_value` (THM-45).
- `props::Checkbox` squashes while pressed, as the switch's knob stretches (THM-26).
- `props::ToggleChip` draws its box as an animated check box (THM-26).

### Removed

- **Breaking:** `ve_theme::SpectrumButton` and its gallery row are gone (THM-29).

### Fixed

- `props::Segmented` and `ToggleChip` labels show their muted (disabled) and selected colours again (THM-41).
- `props` fields: a click on the text puts the cursor there; a click beside it still selects the value (THM-42).
- `VecField`: the hover and focus edge runs over the axis chip to the band; focused, it takes the axis colour (THM-43).
- `PathField`: the same hover edge over steps, arrows and the browse button; no lit edge over arrows alone (THM-44).

## [0.48.0] - 2026-12-07

### Added

- `ve_shell`: *View → Scale* steps the UI from 75 % to 200 % with Ctrl+Plus, Ctrl+Minus, Ctrl+0; saved (CHR-24).
- `ve_shell`: trackpad and mouse wheel scroll speeds in Settings → Input, saved (CHR-25).
- `ve_dash::ProgressStrip::Vernier` and `BarStyle`'s tick and vernier fields are back; choosable in the shell's settings and ve_demo (CHR-5).
- `Motion::glide_secs` (0.12 s), `Glide`'s default time, and `Glide::within` to glide relative to a control (THM-23).

### Changed

- `ve_demo`: the Widgets page drops its palette sheet, the Bits page its theme buttons; the top bar has both (PLT-14).
- `props` inputs and egui text edits are raised a step over the pane instead of darker than it (THM-38).
- `props::CardPicker`: stacked cards, icon and radio on top, 72 pt, picked edge and check disc (THM-34).
- `props::TagField`: chips tinted with `primary` or their category, smaller ×, hint after the chips (THM-31).
- `ScalarField::stepper`: one box with inset − and + squares, value and unit centred (THM-33).
- `props::DropZone`: an upload icon above the text, no fill at rest, larger radius (THM-35).
- `props::IconExpandButton`: filled at rest without an edge (THM-27).
- `GradientButton`: a plain button at rest; the label turns light only over the gradient (THM-28).
- `loading`: spinner track and round head, ring `primary` → `primary_2` with round ends and %, pill skeleton lines (THM-30).
- Panel lists: rounded selection plate, its bar on the panel's edge, the picked row's icon in `primary` (CHR-20).
- `ve_frame` glow edge: the light turns from `primary` to `primary_2` as it falls off (FRM-20).
- **Breaking:** `Motion` has a `glide_secs` field; selection plates glide 0.12 s instead of 0.18 s (THM-23, CHR-20).

### Fixed

- `ve_shell`: trackpad scrolling is 2.5 times faster by default, matching GTK apps on Wayland (CHR-25).
- Vernier strip: no row of ten dots sliding ahead of the fill; the vernier rides the fill's end, one reading line (CHR-5).
- Running the gallery's loaders no longer panics in wgpu: `paint::fill` skips a rectangle narrower than one pixel (THM-24).
- The gallery's Motion section: a click on the fade swatch or the toggle knob flips Animate (THM-23).
- Status badges read clearly: brand soft fill and line, bold caption at 7:1, in dark and light (THM-4).
- `ve_dash` tests: sparkline snapshots keep their axis labels and readout; hover tests pass alone and in the workspace (DASH-27).
- `props::Switch`: the check mark in the on knob shows in the dark theme; it was white on white (THM-25).
- `Glide` moves from where it was drawn on the target's first frame; slow frames and stale glides no longer jump (THM-23).
- The motion demo's plate, the card picker's marker and the frame edge's light stay on their control when it scrolls (THM-23).
- Command palette: the row under the pointer is selected and plated on the same frame, no glide behind it (CHR-19).

## [0.47.0] - 2026-12-07

### Added

- `ve_theme::SpectrumButton`: a prism fans white light into a spectrum over a dark body; the label splits on hover (THM-29).
- `ve_theme::props::IconExpandButton`: a 24 pt icon button that opens into icon and label over its neighbours (THM-27).
- Panel lists and the rail: the selection plate and accent bar glide 0.18 s to the new row, far moves jump (CHR-20).
- `ve_shell` opens the command palette (Ctrl K, the field); `Slots::palette_group` adds app lists. **Breaking:** no `PALETTE_NOT_BUILT` (CHR-22).
- `ve_theme::command_palette`: one search over commands and app lists, opened in place of the top bar's field (CHR-19).
- `ve_theme::props::Switch` and `Checkbox`: animated knob, self-drawing mark, bounce, indeterminate bar (THM-25, THM-26).
- `ve_theme::GradientButton` and `Palette::primary_2`: a primary button whose cover slides off along a slant to show a gradient (THM-28).
- `ve_theme::loading`: `Spinner`, `TypingDots`, `RunningBar`, `SkeletonRows`, `ProgressRing`, in step from the clock, still under reduced motion (THM-30).
- `ve_theme::motion`: `Tokens::motion` durations and easing, `fade`, `toggle`, `Glide`; slow-motion switch in the Debug window (THM-23).
- `ve_theme::props::ScalarField::stepper`: − and + buttons that repeat while held, keys, wheel with focus, limits say why (THM-33).
- `ve_theme::props::TagField`: removable tag chips that wrap, refusals that say why, suggestions; `ve_basics::actions::match_query` (THM-31).
- `ve_frame::WidgetFrame::edge`: `Edge::Glow` lights the frame's edge from the pointer, a spin or a corner (FRM-20).
- `ve_theme::paint`: gradient meshes: n-stop linear, OKLCH hue ramp, conic arc, ring with falloff, additive light (THM-24).
- `ve_theme::props::CardPicker`: one choice out of a few as 64 pt cards with icon, title, description and radio mark (THM-34).
- `ve_theme::props::PathField`: a path as clickable steps, typed on F2, middle steps folded into a menu (THM-32).
- `ve_theme::props::DropZone`: a box to drop files on or click to browse, refusals say why, 32 pt compact form (THM-35).
- `ve_shell::Slots::right_list`: the right panel as a list of rows with a rail, like the left (CHR-21).
- `ve_shell::Tab::light`, `Shell::top_bar_settings` and `top_bar_settings_mut`; `ve_theme::panel::row_states` (CHR-18).

### Changed

- `ve_demo`: the top bar page drives the window's own bar; a right panel; no side panel page (PLT-14).
- `ve_demo`: the top bar page holds only the bar's settings; the theme pages show the window's theme only (PLT-14).
- `ve_theme::topbar::settings_choices`: the top bar's settings as rows of choices, for a host's own page (CHR-8).
- **Breaking:** `ve_shell::ShellOutput` gains `right_clicked` (CHR-21).

### Removed

- **Breaking:** `ve_dash::ProgressStrip::Vernier` and `BarStyle`'s vernier and tick fields; a saved vernier loads as the plain line (CHR-5).

### Fixed

- Snapshot tests render the same run per crate and in the workspace: egui's fallback fonts in both (PLT-16).

## [0.46.0] - 2026-12-06

### Added

- `ve_frame::WidgetFrame::header_shown` and `show_controls`: the header's controls drawn elsewhere, such as a tab bar (WID-14).
- `ve_theme`: `TopBar::panel_toggles` with `PanelToggle`, `SidePanel::controlled_by`, `SidePanelState::show` and `cycle` (CHR-17).
- `ve_theme`: icons `sidebar-left` and `sidebar-right`; `ve_shell::Shell::left_panel_state`, `right_panel_state` (CHR-17).
- `ve_shell::Slots::nav`: the app's places as a left panel of icons and names, the picked one in the centre (CHR-18).
- `ve_shell::Shell::pick_left_tab`, `ve_app::Shell::chrome_mut`, `ve_theme::panel::SidePanel::nav` (CHR-18).
- `ve_theme::window::Window`: a floating window with a frame-header-sized title bar (THM-22).
- `ve_shell::Shell::bottom_bar_settings` and `bottom_bar_settings_mut` (CHR-5).
- `ve_shell::Tab::group` and `Tab::body`: grouped places, and a place showing the shell's tiles (CHR-18).
- `ve_demo`: a tiles page with the shell's own tiles and their frame-header tab bars (PLT-14).

### Changed

- `ve_app`: the tiles' tab bar is the frame header; a tiled widget takes one row, not two (WID-14).
- `ve_shell`: each side panel's top-bar toggle is its only control: click steps open, rail, hidden; right-click menu (CHR-17).
- `ve_demo`: the pages are a navigation list with icons, one page in the centre; no tiles of pages (PLT-14).
- `ve_shell`: the top bar starts with the command field in the centre (CHR-11).
- `ve_shell`, `ve_spacemouse`, `ve_backdrop`: their windows take the compact header (THM-22).
- `ve_dash`: the progress strip defaults to the plain line; the vernier stays a setting (CHR-5).
- `ve_demo`: the bottom bar page drives the shell's own bar instead of drawing a second one (PLT-14).
- `ve_demo`: pages grouped by crate, the shell's first; the gallery's sheets are pages of their own (PLT-14).
- `ve_theme`: `ColorSource` defaults to the brand colours; following the desktop theme is a choice (THM-18).

## [0.45.0] - 2026-12-06

### Added

- `ve_bits::Grouping`: the strip splits each byte into nibbles or octal digits, a digit under each part (BITS-7).

### Changed

- `ve_bits`: hex digits in capitals under the bytes, in the summary, the register words and the values (BITS-2).

## [0.44.0] - 2026-12-06

### Added

- `ve_demo`: every crate's demo in one window on the `ve_app` shell, one tab each; `--page NAME` (PLT-14).

### Removed

- The demo examples of ve_bits, ve_dash, ve_frame, ve_settle, ve_spacemouse, ve_theme, ve_view3d: now ve_demo pages (PLT-14).

## [0.43.0] - 2026-12-06

### Changed

- **Breaking:** the workspace takes eframe, egui and egui_kittest with `default-features = false`; each crate turns on what it uses (PLT-15).
- `ve_app`: AccessKit (screen reader support) is the cargo feature `screen_reader`, on by default; `default-features = false` drops zbus (PLT-15).

## [0.42.0] - 2026-12-06

### Added

- `ve_bits`: `Layout` of fields over a buffer, read, written and parsed per field (BITS-1).
- `ve_bits::BitStrip`: bytes as coloured bit cells with their hex; a click flips a bit (BITS-2).
- `ve_bits::BitRegister`: words drawn as a datasheet register, bit numbers above, field names below (BITS-3).
- `ve_bits::FieldTable`, `Legend` and `BitFigure`: field rows with typed-in values, linked hover, edits for undo (BITS-4).
- `ve_bits::BitStyle::scale`: the drawn bits' size apart from the app's zoom; feature `serde` (BITS-6).
- `ve_theme::Palette::figure`: the docs' figure colour pairs (THM-21). **Breaking:** a `Palette` literal needs the field.
- `ve_shell::Slots::left_tabs`: the left panel as tabs that collapse to a column of icons, the picked one saved; `Shell::open_left_tab` (CHR-16).
- `ve_theme::panel::SidePanel::show_view_ui` and `View::summary` (CHR-16).
- `ve_theme::install_icon_font`: the Phosphor icons without the brand text faces (CHR-16).
- `ve_app` views: an app's own views as tabs, drawn from its non-`Send` state through `Shell::show_views` (WID-12).
- `ve_app::ShellOptions::default_layout`: a fresh layout of splits and tabs (WID-13).
- `ve_app::Shell::with_load` and `Shell::save`: the shell on a plain egui context with any store (WID-12).

### Fixed

- A floating side panel with a views rail keeps the rail (CHR-6).

## [0.41.1] - 2026-12-03

### Fixed

- The bottom bar's items sit centred when no progress strip shows; room for the strip is kept only while it shows (CHR-5).

## [0.41.0] - 2026-12-03

### Added

- `ve_shell::ShellOptions::fixed_colors`: an app pins its colours over the desktop theme; the Colours setting shows why it is off (CHR-15).

## [0.40.0] - 2026-12-02

### Added

- `ve_shell`: the shell's chrome on a plain `egui::Context`, without eframe or winit; state through `Load` / `Save` (CHR-14).
- `ve_app::host`: `EframeLoad`, `EframeSave` and `host_frame` for an eframe app around a `ve_shell::Shell` (CHR-14).

### Changed

- **Breaking:** `ve_app::ShellOptions` keeps the chrome's options in `shell` (`options.shell.build_info`); its setters are unchanged (CHR-14).
- `ve_app` saves the chrome's state under its own key: panels, bars and settings start fresh once; widgets are kept (CHR-14).

## [0.39.0] - 2026-12-02

### Added

- `ve_app::Shell` on the chrome: top bar, a left and a right side panel, bottom bar, one action registry; `Shell::show` with `Slots`, `ShellOutput`, `slots_demo` (CHR-11).
- `ve_theme::split::Split`: a resizable split between two areas, its ratio kept in `SplitState` (CHR-12).
- `ve_dash::Item::button`, `toggle`, `choice`, `popover` and `disabled_because`; `BottomBar::content`, `BarOutput::chosen` (CHR-5).
- `ve_dash::Settle::until_released` and `release_settled`: layout-moving content stays until dismissed (DASH-26).

### Changed

- **Breaking:** `ve_app::Shell` draws `TopBar` and `BottomBar` instead of egui's menu bar and its status bar; its menus are actions (CHR-11).
- `ve_theme::topbar::Brand::resets`, `Logo` is `Clone`, `Density` is serde (CHR-11).
- ux-guide §6: nothing waits before it shows; content that moves the layout never leaves by itself (DASH-26).

### Fixed

- The settings gallery's snapshots show a fixed version, so a release no longer fails them (CHR-13).

## [0.38.1] - 2026-12-01

### Fixed

- Internal path dependencies require 0.38 again, so apps resolve the crates from git (PLT-12).

## [0.38.0] - 2026-12-01

### Added

- `ve_dash::Settle`, `settled` and `StatusSlot`: states show at once and leave after a 3 s hold (DASH-26).
- `ve_theme::settings`: settings panel with categories, search, Reset with Undo, inline problems, phone layout, `ListEditor` (CHR-10).
- New crate `ve_update`: update bar with Restart into the installed release and a menu of kept releases (CHR-9).
- `ve_basics::ago`: how long ago a Unix time was, as the build label words it (CHR-9).
- New crate `ve_gpu`: paint-callback plumbing for wgpu widgets: `Target`, `ScreenUniform`, `GrowBuffer`, `RetainedCallback`, `install` (GPU-1).
- `ve_gpu::Batch`: instanced rects, segments, diamonds and hatching antialiased in the shader, one upload per frame (GPU-2).
- `ve_gpu::Batch::columns`: range columns (band, edges, mean line) mapped and drawn in the shader (GPU-3).
- `ve_gpu::headless`: offscreen egui frames on a chosen adapter, pixel readback, step and GPU timings (GPU-4).
- `ve_gpu::headless`: `HeadlessOptions::format` picks the target format (`Rgba16Float` for HDR), `Headless::read_f32` reads it back (GPU-4).
- `ve_gpu::Batch::gradient`: a rect filled from one colour to another along x or y (GPU-6).
- **Breaking:** `ve_basics`: the build label shows the commit's age, "28 h ago"; new field `BuildInfo::commit_unix` from `GIT_COMMIT_UNIX`, so a `BuildInfo { .. }` literal needs it (BAS-1).
- New crate `ve_native`: `native_options()` turns vsync off on Wayland, so a hidden window no longer hangs (PLT-11).
- Template (PLT-2, PLT-11): `main.rs` starts from `ve_native::native_options()`. **Upgrade notes:** add `ve_native = { git = "...", default-features = false, features = ["wgpu"] }` (the app's renderer) and replace `..Default::default()` in `NativeOptions` with `..ve_native::native_options()`.
- `ve_theme`: `topbar::TopBar`, the app's top bar: slots, menus from actions, field, badge, window controls, collapse ladder (CHR-8).
- `ve_theme`: `Chrome` sizes for the top bar's window controls, field and drag area; `DebugBadge` exported (CHR-8).
- `ve_theme`: the action `app.palette` (Ctrl K) that the top bar's field runs (CHR-8).
- `ve_theme`: `icons::Icon::named`, an icon by its kebab-case name (CHR-8).
- `ve_dash`: `BottomBar` with fixed-width readouts, vernier strip, jobs, messages and a collapse ladder; feature `serde` (CHR-5).

### Changed

- **Breaking:** `ve_gpu`: range columns run along x or y (`ColumnStyle::axis`); `Column::x` is `along`, `ColumnStyle::y_lo`/`y_hi`/`y()` are `across_lo`/`across_hi`/`across()` (GPU-5).
- **Breaking:** `ve_gpu`: `ColumnStyle::edge` is a `Stroke` drawn its width in points, not a one-pixel hairline; `edge: c` becomes `edge: Stroke::new(1.0, c)` (GPU-7).
- **Breaking:** `ve_phosphor::headless`: `Gpu` is gone; `Renderer::new(size, ppp, settings)` makes its own device on `ve_gpu::headless`, `frame` and `read` return `Result` (PHOS-1).
- **Breaking:** `ve_backdrop`: `ShaderTarget` is replaced by `ve_gpu::Target`, which `with_wgpu_target` takes with the pass's colour format (BACK-3).

### Removed

- **Breaking:** `ve_theme`: `topbar::show`, `Brand::icon`, `Brand::connected`; draw `Brand` with a `Logo` through `TopBar` (THM-19, CHR-8).

### Fixed

- `ve_phosphor`: the host presents without vsync on Wayland, so it no longer hangs on a hidden workspace (PLT-11).
- Examples start from `ve_native::native_options()`, so none hangs on a hidden Wayland workspace (PLT-11).

## [0.37.1] - 2026-11-20

### Added

- `ve_theme`: a floating side panel resizes by its right edge; `SidePanelState::hide` and `unhide` (CHR-6).

### Fixed

- `ve_theme`: side panel keyboard: focus follows collapse and hide, Tab in screen order, disabled rows reachable (CHR-6).
- `ve_theme`: side panel resize keeps the grab offset, ignores a `NaN` width, reads the width out on the footer (CHR-6).
- `ve_theme`: a side panel hidden from its rail comes back on its rail (CHR-6).

## [0.37.0] - 2026-11-20

### Added

- `ve_theme`: `panel::SidePanel`, a side panel collapsing to its rail: filter, folds, resize, dock, float, hide (CHR-6).
- `ve_theme`: `panel::RevealLink` reveals a tree row in its linked view, and a view's row in the tree (CHR-6).
- `ve_theme`: `LightStyle` (S29), app-wide as `Tokens::chrome.lights`, overridden per panel (CHR-6).
- `ve_theme`: `DebugBadge` is exported (CHR-4).
- `ve_theme`: `SidePanel::show_ui` for free content and `SidePanel::icon` (CHR-6).

### Changed

- **Breaking:** `ve_app`: `ShellOptions::side_panel(title, ui)` takes a title, kept in the new field `side_panel_title` (CHR-6).
- `ve_app`: the side panel is `ve_theme`'s `SidePanel`, saved with the layout; it takes Ctrl+B and Ctrl+Shift+B (CHR-6).

## [0.36.1] - 2026-11-20

### Fixed

- `ve_theme`: icons refuse more than 16 layers or 4 MiB of texture per raster with a typed error (CHR-7).

## [0.36.0] - 2026-11-20

### Added

- `ve_theme`: Phosphor icon font and SVG icons with colour slots bound to tokens, drawn by `IconImage` (CHR-7).
- `ve_theme`: `Chrome::icon`, the chrome's 16 pt icon size; `Chrome` and `Density` exported (CHR-7).

### Removed

- **Breaking:** `ve_spacemouse`: `install_icons`; `ve_theme::setup` now installs the Phosphor font (CHR-7).

## [0.35.1] - 2026-11-19

### Added

- `ve_theme`: chrome tokens for the app chrome (CHR-4): `Tokens::chrome: Chrome` (bar, row and panel sizes per `Density`), `colors.scrim`, `colors.debug` (the debug-build badge), `Tokens::high_contrast_dark`/`high_contrast_light` (AAA text, 4.5:1 lines).

### Changed

- `ve_basics`: the debug-build marker (`AppMenu::badge`, `build_info_label`) now matches `ve_theme`'s `colors.debug.text` per theme, instead of one fixed orange (CHR-4).

## [0.35.0] - 2026-11-19

### Added

- `ve_theme`: the vhrd_brand `kicad-layer` colours, `vhrd::kicad_layer` (THM-11).

### Removed

- **Breaking:** `ve_app`: the *Anodised tint* setting and `ShellOptions::app_color`; `ve_theme`: `Tokens::anodised`, `Bars` (CHR-3).

## [0.34.4] - 2026-11-19

### Added

- `ve_theme`: `PerforatedLight`, a status light of crisp pixel-aligned holes; `Tokens::perforation` sets hole, gap and glow (CHR-2).
- `ve_app`: the *Anodised tint* setting, off by default, washes `ShellOptions::app_color` over the bars; `Tokens::anodised` (CHR-3).

## [0.34.3] - 2026-11-19

### Added

- `ve_basics`: `perf`, a frame recorder: frame times, named scopes, counters, repaint causes, statistics over any span (BAS-10).
- `ve_alloc_count`: a counting global allocator; `ve_basics` feature `alloc-count` records allocations per frame (BAS-10).
- `ve_app`: the shell records every frame, a row per widget's ui, one for all widgets' logic, and repaint causes; `Shell::readout` holds the numbers (WID-11).
- Every crate inherits the workspace lints (`unsafe_code` forbidden) and `rust-version` 1.88.

## [0.34.2] - 2026-11-19

### Added

- `ve_basics`: `actions`, one registry of an app's actions for menus, palette and keys, with a user-editable TOML keymap (CHR-1).

## [0.34.1] - 2026-11-14

### Added

- `ve_theme`: `topbar::Brand` / `topbar::show`, the top bar's brand strip shared across apps — icon, wordmark, the version badge opening the app menu (THM-19).
- `ve_basics`: `load_icon(ctx, name, png_bytes)` decodes a PNG into a texture, native and the web alike (BAS-9).

## [0.34.0] - 2026-11-14

### Added

- `ve_view3d`: `nav_turn(nav, dt)`, the puck's turn as one rotation in the camera frame, for apps that turn their model themselves (better_erc's model over the page) (SPM-9).

### Fixed

- `ve_spacemouse`, `ve_view3d`: after a calibration, rocking the puck sideways and twisting it were swapped in 3D views (SPM-9). The calibrate step put the rock in the fourth output and the twist in the fifth, while the 3D view turned the fourth about the screen's vertical and the fifth on the screen. The outputs are now the screen's axes, as the puck is read: rock right turns the content clockwise on the screen, twist clockwise spins it about the screen's vertical, its right side coming towards you. The calibrate step's table and prompts say that in full ("the page turns clockwise on the screen, its right side going down"), so a swap shows before saving. A 2D page that turns on the screen now turns with a rock, not a twist (the demo canvas). **Breaking:** `Output::RollRight` is now `Output::SpinClockwise` (about the screen's vertical, its sign flipped in the 3D view), and `Nav::rotate[1]` means that spin. A `spacemouse.toml` calibrated with all six motions before this fix has its last two `[[axes]]` the wrong way round: calibrate again, or swap those two blocks. A two-motion (2D) calibration's file is not affected.

## [0.33.4] - 2026-11-14

### Changed

- `ve_spacemouse`: the pie menu is compact again (SPM-8). A smaller ring (150 / 52 by default), smaller text (12, down to 10 before the ring grows) and smaller icons, each name on at most two lines under its icon (`PieStyle::max_lines`; the centre halves one more), and a name may sit further out or in along its slice where it fits better. better_erc's longest names now take a ring of 178 instead of 237. Every name still shows in full.

## [0.33.3] - 2026-11-14

### Added

- `ve_theme`: colours from the desktop theme (THM-18). `ColorSource` (desktop, brand, or a fixed accent; a setting) picks them; with *desktop*, omarchy's `colors.toml` gives the accent and, in the style of its mode, background and text (`DesktopColors`, `Tokens::with_desktop`, `Tokens::with_accent`); every colour is kept legible (`Tokens::contrast_problems`). `Look::setup` replaces `setup` in an app that follows the desktop and applies a theme switch live; `Look::ui` is the setting's control. New feature `serde` for `ColorSource`.

### Changed

- `ve_app`: the Shell follows the desktop theme's colours by default; *Settings → Colours* switches to the brand colours or a fixed accent and is saved with the layout. `ShellOptions::desktop_theme` names the theme file (`None`: the brand colours, as tests want) (THM-18).

### Fixed

- `ve_spacemouse`: the pie menu shows every name in full. Fills are drawn before the names, so no slice covers its neighbour's name, and long names are fitted into their slots: smaller text (down to three quarters), wrapped between words, and a larger ring where even that is not enough. `PieState::radii` gives the radii the open menu is drawn and hit-tested with (SPM-7).

## [0.33.2] - 2026-11-13

### Added

- `ve_view3d`: orthographic or perspective with the field of view as a control. `View3d::projection_ui` (and `projection_ui` for a camera an app keeps itself) shows the switch and the vertical field of view, 5° to 120°, disabled in orthographic with the reason; the view menu uses it. `Camera::set_fov_y` changes the field of view and keeps the scale at the target, `Camera::set_scale` fixes the scale at the target without forcing orthographic, `Camera::magnification` says how much larger a point nearer the eye looks (V3D-5).

## [0.33.1] - 2026-11-13

### Added

- `ve_view3d`: X-ray. `View3d::xray` fades the faces and draws the edges behind them too, thinner and solid or dashed (`View3dStyle::hidden_edges`, `HiddenEdges`, `hidden_width`, `xray_opacity`), so a model's inside shows; in the view menu and as `View3d::xray_ui`. In X-ray a hidden edge picks too; `Picker::pick_through` does the same for an app's own picks (V3D-4).

## [0.33.0] - 2026-11-13

### Added

- `ve_spacemouse`: the settings panel says what is not saved: the changed keys in the warning colour, and `SettingsPanel::leave_guard` holds a window close while there are unsaved changes and asks to save to ~/.config, save locally, close without saving, or stay. `Config::plan` gives the keys a save would write without touching the disk (SPM-6).
- `ve_view3d`: snap to a side. `nearest_axis_rotation` finds the nearest of the 24 axis-aligned orientations (6 sides, each in 90° steps), `SnapAnim` eases a rotation onto it (or `towards` a side picked), `Release` tells when a turn lets go, `SnapSettings` (on, time) with its `ui`. `View3d::snap` (off by default; in the view menu) finishes a SpaceMouse turn or an orbit drag onto the nearest side when it lets go; Alt held keeps the free angle. `View3d::paint_overlay` draws the model without input over other content with a tint, `View3d::render_offscreen` renders it into a texture for an app's own pass (its egui texture and wgpu view), and `Camera::set_ortho_scale` / `points_per_unit` put it at a fixed scale (V3D-3).

### Changed

- **Breaking:** `ve_spacemouse::SettingsPanel` has two buttons instead of a target choice and *Save*: *Save to ~/.config* writes the user's file, *Save locally* writes `.config/spacemouse.toml` in the current folder (made when missing; before, *this project* meant the nearest project file above). Each tooltip names the file and the keys it then holds, and the note after saving says the same. `SaveTarget::Project` is now `SaveTarget::Local`; `save` takes the target, `target`/`set_target` are gone. A calibration taken is in use and shown as unsaved until saved, no longer saved at once (SPM-6). Apps call `leave_guard` once per frame.

## [0.32.18] - 2026-11-13

### Added

- `ve_theme::props`: property-panel widgets for an editor's side panel, styled from the tokens in dark and light (THM-17). `Pane` with a tool bar and a quiet title, `SubPane` sections that fold and keep a summary on their header, `Group`, `PropertyRow` (label above the input), `Facts` (read-only label and value pairs), `ScalarField` (drag to change, click to type, units, axis chips), `VecField` (X, Y, Z fields with coloured edges), `Segmented`, `ToggleChip`, `ListView` with a status lead column and an accent scroll bar, `filter_field`, `notice`, `hint`, and `style_ui` to give one panel the ve_theme style. Each interactive part takes its tooltip and a reason when disabled. The gallery has them on a second page, *Property panel*.

## [0.32.17] - 2026-11-13

### Added

- `ve_spacemouse`: one SpaceMouse mapping for every app, in `spacemouse.toml`, found the way Cargo finds its config: `.config/spacemouse.toml` in the current folder and each parent, then `~/.config/spacemouse.toml` (`$XDG_CONFIG_HOME`), merged key by key with the nearest file winning (`Config`). `SettingsPanel` is the one settings panel apps embed: *Calibrate…*, the mapping with the file each value comes from, *Save* into the user's file or the project's, *Reload*, and the files found. `Config::adopt` moves an app's old per-app mapping into the user's file once (SPM-5).
- `ve_view3d`: `Measurement` between two picks: dX, dY, dZ (signed, in the model's axes) and the distance, plus the gap of two parallel flat faces along their normal or the diameter of a cylinder picked twice; the demo shows them (V3D-2).

### Changed

- `ve_spacemouse`'s `demo` and `ve_view3d`'s `view3d_demo` take the mapping from `spacemouse.toml` through `SettingsPanel` instead of their window state; a mapping they saved before is not read (SPM-5).

## [0.32.16] - 2026-11-13

### Added

- `ve_theme`: the brand palette's KiCad rail colours (`brand::kicad_rail`: power and ground, symbol and wire), from the refreshed copy of the brand export (THM-11).
- `ve_view3d`, a new crate: a 3D view of meshes for egui apps (V3D-1). `View3d` shows meshes whose triangles are grouped into faces with ids and colours, edges as polylines and labelled marks, rendered offscreen through wgpu with depth and 4x MSAA and shown as an egui image. The camera turns, pans, zooms about the point under the pointer, fits, has top / bottom / front / back / left / right / iso views, is perspective or orthographic, and takes the SpaceMouse on all six axes through `ve_spacemouse`'s `Nav`. Picking runs on the CPU (a BVH for meshes past 10,000 triangles) and names the mesh, face, edge and point under the pointer; hover and selection are highlighted. Try it with `cargo run -p ve_view3d --example view3d_demo`.

## [0.32.15] - 2026-11-12

### Added

- `ve_spacemouse`, a new crate: 3D mouse input for egui apps through spacenavd. `SpaceMouse` is a pure-Rust client of spacenavd's socket on a thread of its own that reconnects when spacenavd restarts and says why it is down, with `FakeSpacenavd` for tests (SPM-1). `Mapping` holds the axes, signs, dead zone, speed and buttons as per-app settings, in what the content does: by default the content follows the hand (slide right and the page moves right, push away and it gets smaller, twist clockwise and it turns clockwise), and `Convention::Camera` turns that around. The calibrate step (`Calibration`, `calibration_ui`) asks for one physical motion at a time, works the mapping out from the recorded events and shows a table of what the page will do to confirm, and `mapping_ui` edits it by hand; its speed sliders reach pan 15 000 pt/s, zoom 15 and rotate 30 rad/s. Apps pan in screen points, so the speed is the same at every zoom (SPM-2). `PieMenu` is a pie menu on the device's buttons: tap for the centre slot, hold for a ring of slots at the pointer, flick out or click to fire, actions chain while held, both buttons give a third ring, phosphor icons, and disabled slots say why (SPM-3). Try it with `cargo run -p ve_spacemouse --example demo`.

## [0.32.14] - 2026-11-07

- docs: internal references removed

## [0.32.13] - 2026-11-03

### Added

- `docs/ux-guide.md`, the UX guide for every GUI on vhrd_egui (egui apps, web builds and Mini Apps, bot buttons): each rule once with why, an example and its source; `## 2. Rules for every UI` holds the rules GUI and CLI share, linked from the vhrd_cli CLI guide. `egui_app_skill/references/ui-guide.md` is now its egui half (helper and snippet per rule, linking the guide's sections), and AGENTS.md "UI guide rules" points to both (PLT-10).

## [0.32.12] - 2026-11-03

### Added

- `ve_theme`: refreshed `brand/palette.json` from vhrd_brand (`just brand`), picking up two new groups, `kicad-pin` and `kicad-wire`, as `vhrd::kicad_pin::{LIGHT, DARK}` and `vhrd::kicad_wire::{LIGHT, DARK}` `Color32` constants (THM-11).

## [0.32.11] - 2026-10-31

### Added

- `ve_phosphor`, a new crate: a GPU digital-phosphor scope view for egui on wgpu (compute-shader sweeps, 330k to 1.1M waveforms/s on an M1 Max, persistence, log tone map up to an HDR peak, HDR | SDR side by side or a wipe, clock / spectrum / eye / streamed scenes), and the `ve_phosphor` demo: its own winit + wgpu + egui host on an `Rgba16Float` extended-sRGB surface (macOS EDR, with the display's headroom), an 8-bit fallback that says why, `--headless DIR` PNG renders and `--bench` (PHOS-1).

## [0.32.10] - 2026-10-27

### Added

- `ve_basics::ScrollStrip`: a row wider than its room scrolls in place, with left and right arrows that show it and are disabled with a reason at the ends (BAS-8).
- ve_settle: a frame moved or resized with the pointer at the edge of a view that scrolls scrolls the view and goes on past the old end in one hold; `View::scrolls` says which axes scroll (a new field: hosts that build a `View` add it), `Shown::reach` how far the host's canvas reaches meanwhile (SETL-44).

### Fixed

- ve_frame: a frame that can't fold where it is drawn (in a layout without `fold_in_grid`) is not left folded; a window folded and put back opens (SETL-44).

## [0.32.9] - 2026-10-26

### Added

- `ve_basics` (BAS-7): `copyable(ui, |ui| ..)`, a region whose labels can be selected and copied (a detail panel, a log) while `setup_labels` keeps labels off app-wide; a drag selects, Ctrl+C copies, buttons inside keep their clicks.

## [0.32.8] - 2026-10-26

### Added

- `ve_basics` (BAS-6): `Checklist`, a dropdown of checkboxes that stays open while they are ticked and closes on a click outside, Esc or its button (`ui.menu_button` closes after every click inside), and `checklist_item` for a plain row; the list grows to the screen's bottom when a fold inside it opens, where a ScrollArea in a popup keeps the height it opened with; the UI guide says when to use it.
- `ve_dash` (DASH-25): `Glyph`, a status glyph painted in its own colour before a label: `GanttRow::glyph` before the row's label, `BurnSeries::glyph` before the legend entry. A glyph inside the label text took the text colour. `GanttRow` and `BurnSeries` gain a public field: a struct literal without `..Default::default()` needs `glyph: None`.

### Fixed

- `ve_theme` (THM-16): a neutral status glyph (📋 planned, 💡 idea, ⬜ stub, an unknown word) is drawn in the muted text colour, new `Tone::ink`; `status_icon` painted it in `Tone::color`, a neutral badge's hairline (`line_strong`), so a task list, mostly planned, read as uncoloured.

## [0.32.7] - 2026-10-22

### Added

- `just test --changed` runs only the workspace crates changed against main and their dependents (nextest's `rdeps()`); plain `just test` runs everything, as `just test-all` does.

## [0.32.6] - 2026-10-22

### Changed

- `just install` builds `ve_template` with the `deploy` profile and puts it on PATH through our internal release tool when it's there (kept-releases stack in ~/.local/bin), else `cargo install`; `just deploy` now pulls, installs and checks the version. `ve_template --version` shows the commit and build time

## [0.32.5] - 2026-10-21

### Added

- `ve_dash` (DASH-24): Gantt schedule overlay: `GanttMarker` (a dated vertical line across the chart, at risk or met), a bar's `latest_start` tick and `latest_finish` slack tail or overrun, a `critical` flag (stroke), a `GanttLink` to a marker. All new sizes and colours in `GanttStyle`.

## [0.32.4] - 2026-10-21

### Added

- `ve_theme` (THM-15): `status` module maps our internal task-tracker's status words (`[task_status]`, `[project_status]`, `[log_kinds]`) onto a glyph (THM-14's emoji-fallback font) and a `Tone`; `status_icon(ui, name, tooltip)` looks a status up by its config key and draws it (an unlisted name still draws the bare word, neutral tone), `status_icon_with(ui, glyph, tone, tooltip)` for any glyph. egui 0.36 has no colour-glyph (COLR/CPAL/CBDT) support — confirmed in epaint's `skrifa`-based rasteriser, every glyph is a single coverage mask tinted by the text colour — so tinting is the same as colouring any label; code only, no wasm bytes added (the glyphs already ship with THM-14's font; the table and two small functions add roughly 1-2 KB to an app that already links egui's tooltip machinery).

## [0.32.3] - 2026-10-21

### Added

- `ve_theme` (THM-14): monochrome Noto Emoji subset (`NOTO_EMOJI`, 35 KB added to the binary and the wasm bundle) installed by `install_fonts` after Plex and before egui's built-in emoji fonts, so newer emoji such as 🧪 no longer draw as a box and 📋 no longer as a tag; `just emoji-font` regenerates it from `fonts/emoji-glyphs.txt`.

## [0.32.2] - 2026-10-21

### Added

- `ve_dash` (DASH-22): `Burndown` chart: several series (open line and area, closed per day as bars, ideas band, ideal and trend dashed), value and day axes, today line, legend, hover readout per day; `BurnSeries`, `Ideal`, `Trend`, `BurndownStyle`. `Day` (civil dates, no date crate), `AxisStyle` and `day_ticks` (month, week and day ticks by zoom).
- `ve_dash` (DASH-23): `Gantt` chart: grouped rows, bars with a soft end for month-only dates, milestone diamonds, dependency arrows (`GanttLink`), today line, fixed label column, wheel zoom around the pointer, drag to pan, tooltips, click answers row and item ids; the caller keeps the `GanttView`; `GanttStyle`. Both in `dash_demo`.

## [0.32.1] - 2026-10-20

### Added

- `ve_basics` (BAS-5): `FoldRest` / `fold_rest`: the rest of a list cut for room under a fold, collapsed by default, the header saying what and how many; the UI guide rule "Nothing is hidden" in AGENTS.md and `ui-guide.md`. The ve_theme gallery shows it (`ve_theme` now depends on `ve_basics`).
- Template (PLT-2): the generated `AGENTS.md` and the skill carry the rule "Nothing is hidden" (`ve_basics::fold_rest`). Upgrade: add the bullet to your app's `AGENTS.md` "UI guide rules", or run the template upgrade.

## [0.32.0] - 2026-10-18

### Added

- `ve_settle` (SETL-43): tidy up toward a side: `World::settle_once_toward(Side)` packs every body that way at once (`World::pack_toward`) and settles once with gravity that way (against the farthest edge where that side has no wall), then holds again; `frames::side_of`. Sandbox: "Tidy up" offers the four ways.
- `ve_frame` (FRM-18): `Toward` (up, left, down, right) and `tidy_ui`, the four ways as menu entries; the ☰ menu's "Tidy up" is a submenu of them.
- `ve_frame` (FRM-17): a right click on the width or the height switch opens a list of its modes (auto, min, nom, wide / tall) to jump straight to one; a left click still cycles, and the tooltip says both.
- `ve_frame` (FRM-15): `FrameState::grid_width`, saved: the width the user gave a frame in a grid; with `grid_height` the frame keeps that size. `ve_settle::frames::Resized::grid_width`.

### Changed

- **Breaking:** `ve_frame::FrameAction::Tidy` and `Applied::Tidy` carry the way (`Tidy(Toward)`), and `ve_settle::frames::Frames::tidy_up` takes it: matches need `Tidy(_)`, callers pass a `Toward` (`Toward::Up` for the old behaviour). (FRM-18, SETL-43)
- `ve_settle` (SETL-42): the resize handle no longer snaps: a rectangle keeps exactly the size it is let go at (`grid_width`, `grid_height`), both switches go to auto so the forms that fit that size show, and the body scrolls where its content wants more; a fixed form picked afterwards keeps the size. Auto rather than a fixed form with a scroll area, because after a drag the user sees the panel at its best in the size they chose, not one form cut off. A double click gives the frame its own size back; a hexagon still snaps its width form. **Breaking:** `Resized` has a new field `grid_width`.

### Fixed

- `ve_settle` (SETL-41): a world that holds moves nothing by itself: after a drop or a resize no other body slides, is squeezed or keeps speed (before, contacts did all three, and the panels under a dashboard's full-width strip crept up for seconds). A body nobody moves is a wall to the solver (`Body::still`), `Params::held` squeezes nothing, and a dropped body stays where it was let go, or is put out of what it landed on alone, or goes back.

## [0.31.0] - 2026-10-18

### Added

- `ve_backdrop` (BACK-4): notices. `Notice`, `Severity`, `notify`, `notices`, `go_to`, `take_go_to`: a widget
  that needs a look while out of view sends red (critical) or amber (warning, opt-in) rings across the backdrop
  from where it is, repeating until it was seen, with an arrow on the view's edge; a click on either asks to
  scroll there. Settings `notify`, `notify_speed`, `notify_interval`, `notify_width`, `notify_light`,
  `notify_warn` and a *Notices* section in the form; reduced motion shows the arrows only. `MAX_NOTICE_RINGS`.
- `ve_frame` (FRM-16): a frame whose LED is red while it is out of view raises a backdrop notice until it was
  seen; a click on its ring or arrow scrolls to it. Every app with a `ve_backdrop` gets it without code.

### Changed

- **Breaking:** `ve_backdrop::Colors` has two more fields, `warn` and `crit` (`Colors::from_tokens` fills them
  from the theme's `warn` and `crit`) (BACK-4).
- `ve_frame` depends on `ve_backdrop` (no default features: no wgpu, no glass) (FRM-16).

## [0.30.0] - 2026-10-18

### Added

- `ve_settle` (SETL-38): `Settling` (`Hold`, `Once`, `Always`), `World::settling`, `set_settling`, `with_settling`,
  `settle_once`, `Params::held`; `Frames::tidy_up`. A world settles only when asked ("Tidy up"), then holds again.
- `ve_settle` (SETL-40): `Body::pushes`, `BodyDesc::pushes`, `World::set_pushes`: a body that does not push floats
  over its neighbours while dragged and stops at their edge when dropped or growing.
- `ve_settle` (SETL-39): a resize handle in the corner of every frame `Frames` draws (`RESIZE_GRIP`): the width
  snaps to min / nom / wide, the height to the height steps or to where it is let go; `Shown::resized`
  (`Resized`), `frames::room_from`.
- `ve_frame` (SETL-38, SETL-39, SETL-40): `FrameState::push` and `FrameState::grid_height` (saved, off / `None` in
  older saves), `WidgetFrame::layout_menu` ("Push neighbours" and "Tidy up" in the ☰ menu), a frame in a grid with
  `grid_height` takes that height; `FrameState::set_layout_height` / `layout_height`, a layout's cap on a
  rectangle's height (not saved).
- `ve_settle` (SETL-40): a body that does not push, let go where it finds no free place within half a second,
  glides back where it was picked up (the drop is refused); a world does not rest while one is still looking.
- `ve_settle::frames` (SETL-40): a frame that does not push and has no room to grow is drawn as tall as its body,
  which scrolls, instead of being cut off; it grows to its content once there is room.
- Sandbox: "Settle all the time", "Tidy up", "New widgets push their neighbours"; the playground's `Host::layout`.
- `ve_basics` (BAS-4): `AppMenu`, the app menu every vhrd egui app shares, on its version badge: name,
  description, the build in full, and *Reset storage to defaults…* behind a confirm dialog
  (`AppMenuAction::ResetStorage`; the app resets its own state). `badge`, `attach` for a badge the app draws,
  `contents` + `dialog` for an existing menu; `reset_egui_memory` (keeps styles, fonts, zoom, theme preference);
  `BADGE_HOVER`, the badge's accessible label.

### Changed

- **Breaking:** `ve_settle::World` holds by default: no gravity, corner snap, vertex attraction or grid pull until
  `settle_once` (or `with_settling(Settling::Always)` for the old behaviour). (SETL-38)
- **Breaking:** `ve_frame::FrameAction` has a new variant `Tidy` and `Applied` a new variant `Tidy`: exhaustive
  matches need an arm. (SETL-38)
- `ve_settle::frames`: frames do not push their neighbours unless their `FrameState::push` is on (off by
  default). (SETL-40)
- `ve_app` (WID-8, BAS-4): *Help* is the app menu (name, description, build, Reset storage to defaults), and the
  status bar's version badge opens the same menu; *Reset UI memory* stays below it. **Breaking:** the About
  window is gone, its contents are in the menu.

### Fixed

- `ve_theme`: the copy of vhrd_brand's palette export follows vhrd_brand 0.9.0 (adds the neutral `charcoal`), so
  `palette_copy_matches_the_sibling_export` passes again.
- `ve_frame`: a floating window opened low on the screen no longer jumps up on its first frame (egui sized it at
  its 400 points default before it knew its size): `Dock::show_windows` gives it the size it has, and its shadow
  is drawn whole on every side (it was cut at the top and left before).
- `ve_app`: *Reset UI memory* no longer wipes the theme's styles and fonts with egui's memory (now
  `ve_basics::reset_egui_memory`).
- Template (PLT-2, BAS-4): the top bar's build label is the app menu badge; a confirmed reset puts `Settings`
  back to the defaults. **Upgrade notes:** in `src/app.rs` replace `build_info_label(ui, &self.build)` with
  `AppMenu::new(&self.build).title(DISPLAY_NAME).resets("the settings").badge(ui)` and on
  `AppMenuAction::ResetStorage` set `self.settings = Settings::default()` and call
  `ve_basics::reset_egui_memory(ui.ctx())`; in `tests/ui.rs` the build check clicks `ve_basics::BADGE_HOVER`
  and finds the version in the menu.

## [0.29.0] - 2026-10-15

### Added

- `ve_frame` (FRM-11): a height switch beside the width switch, auto / min / nom / tall. `HeightMode` and
  `Height` (the vertical twins of `SizeMode` and `Size`), `FrameState.height` (saved; auto in older saves),
  `FrameState::shown_height`, `set_auto_pick_height`, `height_switch_pos`; `SizeHints::tall(h)` turns it on
  (`has_heights`, `height`, `body`, `height_for`, `follow`); `auto_height` with the same hysteresis as
  `auto_size`; `BodyArea::height`, `FrameResponse::height`. A widget without a tall form shows the height
  switch disabled, with the reason, and keeps its layout.
- `ve_frame` (FRM-11): both switches are drawn as a pair of painted icons, no word: a small body whose length
  shows the step, a tick per step with the shown one lit in the accent; auto dashed with a double arrow on its
  axis. The word is in the tooltip (`width: nom, click for wide`, then what the switch does) and the accessible
  label (`width: nom`).
- `ve_frame` (FRM-14): the header reads as one row: the LED, the ⓘ, the switches, the ⚠, the ☰ and the fold ▾
  are centred on the title text's optical centre (between the middle of a capital and of a lower-case letter),
  the ☰ is painted, and `FrameState::header_line()` gives that line so an app's header item can centre on it.
  The ⓘ tooltip has the title as a heading, the about text muted and the stats under a rule, spaced by the
  theme.
- `ve_dash` (FRM-14): `ICON`, `ICON_STROKE`, `icon_ink`, `icon_center`, `paint_info`, `paint_menu`: the header
  icon family (one box, one stroke, muted at rest, the text colour lit).
- `ve_frame` (FRM-12): `WidgetFrame::scroll(Vec2b)`, off by default: the body scrolls on those axes when its
  place is smaller than its content. `WidgetFrame::scroll_fallback(bool)`, on by default: with scroll off, an
  axis where the content overflows what the frame gives scrolls anyway and the header shows a ⚠ with the
  overflow in points and what fixes it. `FrameResponse::overflow`, `FrameState::overflow()` /
  `overflow_scroll()`, `OVERFLOW_ON`.
- `ve_frame`: `Parcel.height` (serde default) and `Parcel::frame_state()`, the state a received widget
  arrives with; `SizeMode::ALL`, `HeightMode::ALL`, `Size::index`, `Height::index`.
- `ve_widget`: `FrameSpec::scroll` (FRM-12); `ve_app` passes it and the height to the widget.
- Playground: "tall forms" and "body scroll" toggles; the demo widgets have a tall form (larger chart, a list
  of samples) and a min-height form.

### Changed

- `ve_frame` (FRM-14): the size switch glyphs are all grey at rest like ⓘ and ☰ (`icon_ink`), so a grid of
  frames stays quiet; the current step's tick is solid, longer and heavier than the others. Under the pointer
  (and pressed) the glyph turns to the accent; a disabled switch stays faint, without accent.
- **Breaking:** `ve_frame::SizeHints` has a new public field `tall: Option<f32>`: a struct literal needs
  `tall: None` (or use `SizeHints::new(..)`, unchanged). (FRM-11)
- **Breaking:** `ve_frame::BodyArea` and `FrameResponse` have a new public field `height` (and `overflow` on
  `FrameResponse`): code that builds them by hand must set it. (FRM-11, FRM-12)
- **Breaking:** `ve_frame::Parcel` has a new field `height` (deserializes with a default; a struct literal
  needs it). (FRM-11)
- **Breaking:** `ve_widget::Widget::ui_sized(ui, cx, id, size)` is now `ui_sized(ui, cx, id, size, height)`;
  `FrameSpec` has a new field `scroll` (`..FrameSpec::default()` covers it). (FRM-11, FRM-12)
- `ve_dash::info_icon` (FRM-14): drawn as geometry (circle, round dot, stem with rounded ends, pixel-snapped,
  the family's stroke) instead of a font's "i"; same API and "info" label.
- `ve_frame`: the header is about 6 pt wider with the switch pair (two icons, 40 pt, for the 34 pt chip);
  the AccessKit labels of the switches are now "width: auto" / "height: auto" (was "auto"). With the overflow
  fallback on by default, a body that was cut off where the frame's size is held (a tile, a sized window, a
  min form, a hexagon) now scrolls and warns instead. (FRM-11, FRM-12)
- `ve_frame` playground: a row wraps by what each frame took last time, so a frame whose header needs more
  than its cell no longer runs past the right edge.
- Upgrading an app: widgets that want a height step add `.tall(h)` to their `SizeHints` and read `area.height` in
  `show_area` (or the new `height` argument of `ui_sized`); `show(ui, state, |ui, size| ..)` is unchanged.
  Code that finds the switch by its AccessKit label ("auto", "min", ...) looks for "width: auto" etc. A host
  that wants the old cut-off behaviour sets `.scroll_fallback(false)`.

### Fixed

- `ve_settle`: a body growing in a row already full between hard walls (a frame switched to wide) no longer
  presses its rectangle into its neighbour's while the row's yielder makes room; it grows as far as there is
  room and on once there is more (SETL-30).
- `ve_settle`: a hexagon's pull along a face whose slide is left to a neighbour that cannot slide is no longer
  drawn as done, so every pull shown at rest is locked (SETL-31).
- `ve_settle`: the body that gives way out of a full row (a window made narrower) leaves at a glide a step
  whatever pushes it; it jumped 18 points in a step (SETL-32).
- `ve_settle`: a pack (`World::pack_cell`) takes only cells gravity holds where there are any, so a hexagon no
  longer floats off the face it was laid on and rests alone (SETL-33).
- `ve_settle`: a slide that lines a hexagon's vertex up no longer takes it off what holds it on gravity's
  side (SETL-34), nor across the face of a neighbour it lies against (SETL-36); a seat put back gives no speed
  (SETL-37). Lifting a hexagon out of the pack no longer shoves the others on and closes its hole.
- `ve_settle`: a widget's ghost no longer keeps the world awake by a size trembling in the last bits (SETL-35).

## [0.28.0] - 2026-10-15

### Added

- `ve_dash`: `Blocks` (DASH-4) — how many blocks a `Meter` shows: `Ten` (default), `Twenty`, `TwentyFive`,
  `Fifty`, `Hundred`, `Custom(n)` (clamped `1..=200`), or `Auto` (grows with the width, the old default
  behaviour); `Meter::blocks(Blocks)`, `Blocks::count(width)`, `Blocks::ALL` + `label()` for a settings combo
  box. A fixed count stretches its blocks to fill the width, shrinking the gap (2 -> 1 -> 0 px) before a block
  would go under 1 px, and never drops a block. `dash_demo` and the `ve_frame` playground get a live combo box
  to switch it.

### Changed

- `ve_dash::Meter` (DASH-4): default block count is now `Blocks::Ten` (was: always grows with the width, now
  `Blocks::Auto`); the heat-rounding rule that lit at least one block for any non-zero value (previously only
  on `SegBar`) now applies to `Meter` too. Tooltip is now `"63 % (6 of 10 blocks)"` (was just the percentage).
- `ve_dash`: percent bars use a fixed block count by default (10, finer with 20/25/50/100), not a width-grown
  one; `AGENTS.md`, `egui_app_skill` (`SKILL.md`, `references/ui-guide.md`, `templates/AGENTS.md.j2`) updated.

### Deprecated

- `ve_dash::SegBar`, `Segments` and `lit_segments` (DASH-13): folded into `Meter` / `Blocks` (`Segments::Five`
  is `Blocks::Custom(5)`, `Segments::Ten` is `Blocks::Ten`); kept as thin forwards, still compile.

## [0.27.0] - 2026-10-13

### Changed

- The `dash_demo` example and the `dash_panel` snapshot of ve_dash draw in a `WidgetFrame` (FRM-8).

### Removed

- **Breaking:** `ve_dash::Panel`, `ve_dash::PanelSize` and `ve_dash::panel()`, and `impl From<ve_dash::PanelSize> for
  SizeMode` (FRM-8): use `ve_frame::WidgetFrame` (`.info`, `.sizes`, `.led`). Upgrade: `panel(ui, &theme, "t", body)`
  becomes `WidgetFrame::new("t").show(ui, &mut frame_state, |ui, _size| body)`; `PanelSize::Compact` is
  `SizeMode::Min`. The mesh dashboard app (0.63.0) has already moved over.

## [0.26.0] - 2026-10-13

### Added

- ve_backdrop on the web (BACK-3): `--features wgpu` builds for wasm32 with wgpu's WebGPU backend (the shader in a
  WebGPU bundle), `--no-default-features` is the CPU painter of a WebGL2 bundle; `just check-wasm` lints both and
  `ve_backdrop/clippy.toml` holds the web crates' disallowed-methods list.
- `Settings::still()` (BACK-3): no drift, no ripples, no fades, so the backdrop never asks for a repaint by
  itself: for a host that repaints on data and input only. `Backdrop::repaint_after()` says what the last frame
  asked for.
- `backdrop_bench` example (BACK-3): what the CPU painter costs per frame (build, tessellate, vertices).

### Changed

- `Backdrop::paint`, `fill` and `paint_background` return whether they asked for a repaint (BACK-3); callers
  that ignore it in a statement compile as before.

## [0.25.0] - 2026-10-13

### Added

- ve_settle::frames, what a live dashboard needs (SETL-29): `Frames::hands` (`Hands::All`, `MouseOnly`, `Off`):
  on a touch screen a finger's drag over a frame scrolls the page, `Off` is a kiosk; `Frames::set_hints` and
  `set_title` change a widget's seat after it was added (the world wakes only when they changed), `Frames::seat`;
  `Frames::lay_out(world, order, LayOut)` lays measured frames out in rows (or columns) before they are shown,
  with a row's leftover to frames with a wide form, then holds the picks; `Frames::snap` settles to rest in one
  call (reduced motion, snapshot tests); `Shown::moving`, the one thing a host reads to request a repaint.
  **Breaking:** `Shown` has a new field (construct it with `..Default::default()`).

### Changed

- ve_settle sandbox: its scene is laid out by `Frames::lay_out` (SETL-29); it opens as before.

### Fixed

- `just lint` from a clean build: ve_theme's build script reads the brand palette with `std::fs`, which the web
  crates' disallowed-methods list (PLT-9) refused; a build script runs on the build PC, so it is allowed there
  (PLT-9).

## [0.24.0] - 2026-10-13

### Added

- `just check-wasm` also clippies `ve_frame` and `ve_settle` (with its `frame`/`serde` features) for
  `wasm32-unknown-unknown`, alongside `ve_dash`/`ve_theme`/`ve_basics`; each of the five carries a `clippy.toml`
  with a `disallowed-methods` list, so a new `std::time`/`fs`/`thread`/`process` call that would panic on the web
  fails lint instead of needing a by-hand audit (PLT-9).

### Changed

- ve_frame: README documents the web runtime fallbacks: `Dock::show_viewports` shows other OS windows embedded
  rather than as real browser windows, `ViewportCommand::CursorPosition` is a silent no-op there (PLT-9).

## [0.23.0] - 2026-10-13

### Added

- ve_settle: optional feature `serde`: `Params`, `Walls` and `Side` serialize (SETL-24).
- ve_settle: free cells and the honeycomb (SETL-28): `World::free_cells`, `World::pack_cell` (lay outlines out
  one by one, hexagons nest as a honeycomb), `World::release_to_cell` and `Params::nest_range` (80; a lone
  outline let go near a free cell glides into it), `Body::nesting`. The sandbox's Hexagons scene is packed cell
  by cell, a hexagon dragged alone and let go near a cell goes into it, slider "nest range".
- ve_settle: feature `frame` with `ve_settle::frames`: `ve_frame` widgets on the bodies of a `World`. `Frames<W>`
  keeps a `Dock` of widgets and one body each; `show` draws every `WidgetFrame` on its body and reads the body
  from it (a hexagon's outline with faces at 60°, `hex_outline`; rigid sizes for min, nom and hexagons, bodies a
  rectangle on auto or wide fills; a folded frame as small as its header); a widget that pops out leaves the
  world, or keeps its place as a ghost (`ghosts`), and comes back where it sat or where its window was
  (`LandAt`); dragging a frame moves its body; `placed()` lists the frames for a backdrop. `Seat`, `View`,
  `Shown`, `Placed`. The core stays without dependencies (SETL-7).
- ve_settle: the layout picks the size of frames on auto, a first cut: one step wider when the row has the room
  (`frames::row_room`), one step down when pressed, one frame at a time; `Frames::auto_pick`, `Frames::pick`
  (SETL-5).
- ve_settle: sandbox scene *frames* (`cargo run -p ve_settle --example sandbox -- frames`): the frame
  playground's demo widgets, rectangles and hexagons mixed, running past the bottom on the `ve_backdrop` grid,
  with switches for the size pick, ghost slots, landing place, follow, backdrop and glass (SETL-7).
- ve_frame: hooks for a layout that places frames itself: `FrameState::set_auto_pick` / `auto_pick` (which size
  a frame on auto shows), `body_rect`, `open_size`, `is_hex` (FRM-2), and `WidgetFrame::fold_in_grid(true)`, which
  lets a frame fold down to its header in a grid too (FRM-4).
- ve_settle: closed walls are hard edges and bodies have cores. After the solver's passes no solid body is past a
  closed wall and no two bodies share a middle (`World::max_escape`, `max_core_overlap`, `CORE`); an open side
  holds nothing. **Behaviour change:** in a closed box too full for rigid bodies they overlap now instead of
  leaning out through a wall (SETL-19).
- ve_settle: `World::set_params` makes parameters sane (`Params::sanitized`), ramps a change in over 30 steps
  (`Params::toward`, `World::live_params`, `PARAM_RAMP_STEPS`) and leaves no body faster than a glide;
  `World::params()` is what was set (SETL-19).
- ve_settle: a world still moving 12 s after the last change from outside cools to rest over 3 s (`COOL_AFTER`,
  `COOL_SECS`), so every world rests; a lifted body lands after 3 s at the latest (SETL-19).
- ve_settle: `Params::push_out` (off by default): in a world open away from gravity a contact along gravity's
  axis moves only the body farther out, so a push runs down a whole stack at once (SETL-19, SETL-17).
- ve_settle: `World::put` seats a body that was not shown yet at its place and size at once; `frames`:
  `Frames::measure`, `outer`, `set_pick`, `place`, `hold_picks` lay a scene out before it is shown (SETL-7).
- ve_settle sandbox, frames scene: opens at its sizes instead of growing into shape; tabs Rectangles / Hexagons
  / Mixed; frames per second with a chart of the last 10 s of frame times, min / p50 / p95 / p99 / max and the
  solver's time; each slider shows what it does in the world while the pointer is on it (gravity arrows,
  springs, ranges as circles, pressure as heat, the grid); "Grow to the right" turns the scene to scroll
  sideways (SETL-7, SETL-19).
- ve_settle: vertex attraction for outlines face to face (SETL-20): two outlines whose faces lie against each
  other line the vertices at the ends up, by sliding the body along the face (into free room only, not a body
  held by its home nor the one toward gravity's side) and by making the two faces equally long (half each,
  through height or width). `World::follow_outline` changes an outline that follows its body's size without
  waking the world. **Behaviour change:** contacts no longer squeeze a body with an outline.
- ve_settle: `Frames::stretch_hexagons` (off by default, experimental): attraction may resize a hexagon frame by
  up to its range; sandbox checkbox "Hexagons stretch to line up" (SETL-20).
- ve_settle sandbox: the iterations, rest threshold and rest steps sliders show their effect in the world too:
  the contacts of the last step, and which widgets are calm and whether the world rests (SETL-7).
- ve_settle: group drag (SETL-22): `World::cluster` finds the bodies stuck together with one (the gap and
  `CLUSTER_SLACK` apart, none against a closed wall); dragging a frame in `ve_settle::frames` moves its group
  along, Alt held takes it alone.
- ve_settle: `Params::drag` (default 0.05): a drag on speed above 120 points/s, so a frame pushed aside runs on
  about 62 points instead of about 113 like on glass; settling under gravity is unchanged;
  sandbox slider "drag" (0 is the old feel) (SETL-23).
- ve_settle sandbox: "Save recording" / F9 writes the session's input (pointer, keys, window size, frame times)
  to a file under /tmp; `VE_SETTLE_REPLAY=<file> cargo test -p ve_settle --test sandbox replay` replays it
  (SETL-24).
- ve_settle: `World::snap_anchors` (the corners corner snapping measures from) and `Body::rest_rect` public; the
  sandbox draws the snap range around those, not around every box corner (SETL-26).
- ve_frame: `WidgetFrame::header_item`: the app's own item in the header; `README.md` (FRM-10).
- ve_settle: pin a body in place: `World::set_pinned`, `Body::pinned`; pinned bodies are walls to the others,
  not grabbed, not in a group; the sandbox's pin in each frame's header and ☰ menu (SETL-27).
- ve_frame: `FrameState::set_layout_size` / `layout_size`: a layout gives a hexagon in a grid its whole size, as
  a floating one has its window's (FRM-2, SETL-20).

### Changed

- ve_settle sandbox: recording is a tape recorder: nothing is recorded until Rec (the round button in the
  arena's corner, or F9); Stop saves and shows the path. A recording carries a snapshot of the world at Rec and
  the replay starts from it; recordings without one still replay from the scene's start (SETL-24).
- ve_frame: `WidgetFrame::menu` adds a group of entries each time it is called instead of replacing the last
  (FRM-10).
- build: the workspace's dev profile builds our crates at `opt-level = 1` and every dependency at 3: debug builds
  with many widgets (egui, wgpu) run near release speed and stay debuggable; `just test` (warm) went from about
  2 minutes to under 25 s. Apps on vhrd_egui may want the same in their own `Cargo.toml` (a dependency's profile
  is not inherited). The ve_settle sandbox shows the build profile (debug / release) next to its frames per
  second.
- ve_settle: `Frames::auto_pick` is off by default: frames on auto keep their size unless the layout's size pick
  is turned on; in a busy scene the picks kept the world moving (SETL-5).
- ve_settle sandbox: one sandbox of real `ve_frame` widgets: its scenes are the tabs Rectangles (the default
  of a plain `cargo run -p ve_settle --example sandbox`) and Hexagons (`-- hexagons`); the Mixed tab, the
  plain-box scenes (full, few, shapes, tight) with their widget kinds, corner handle, grow / shrink, content by
  itself, tile buttons and outline editing are gone (`-- frames` is no longer needed). Their physics lives on as
  headless worlds in `tests/scenes.rs`, the sandbox's kittests are in `tests/sandbox.rs` (SETL-2, SETL-3,
  SETL-7).

### Fixed

- ve_settle: vertex attraction no longer shows pulls that cannot be done: a rigid outline wedged in a notch is
  asked for no slide, a pair's pulls follow the face the body really slides along, and a rigid outline's pull
  shows only its slide (SETL-20, SETL-28).
- ve_settle sandbox: a replayed recording got every input 5 frames late (the harness's own first frames); a
  pass egui runs again no longer steps the world twice or records a frame twice (SETL-24).
- ve_settle: a row a little too full between two closed walls no longer leaves two rigid bodies in each other: a
  body pushed toward a hard wall goes up to it before the rest of the push moves its neighbour (SETL-23).
- ve_settle: two outlines that do not overlap are kept the gap apart by their true distance, not by the distance
  across an edge normal: hexagons side by side meeting tip to tip were pushed 0.8 points too far each time and
  bounced, so a scene with them wobbled until it cooled (SETL-4). The hard pass runs up to 16 rounds (was 8).
  `ve_settle::contact` is that contact (`sat` keeps the gap with corners, as rectangles meet).
- ve_settle: a frame put back on a full stack, or the body that gives way out of an overfilled row, no longer
  pushes the frames under it two glides a step and more: what a lifted body pushes is a glide a step, all passes
  together, and the yielder keeps at most half a glide of speed (SETL-21).
- ve_settle: `Frames::clear` keeps handing out new ids, so a new scene's frames no longer start from what the last
  scene's widgets under the same ids learned of their side columns; the sandbox clears its frames on a new tab or
  Restart instead of making new ones. The rectangles tab opens at its sizes: 0 of 21 frames change size after
  opening (7 before), at rest after about 2 s (8 before) (SETL-7).
- ve_settle sandbox: "Default parameters" goes back to the scene's defaults, not `Params::default()`, which
  closed the bottom wall of a scene that runs past it and threw the widgets about; it sits at the top now
  (SETL-19).
- ve_settle: a body with an outline held between a neighbour and a wall, or pushed by a neighbour that is itself
  being parted, no longer stays 20 to 50 points deep in that neighbour: its glide per step is counted by where it
  ends up, not by the way it went over the solver's passes, what a wall takes back counts against it, and on a
  flat face it is a whole glide. 9 points for a few steps are left when the pushing body carries speed (SETL-17).
- ve_settle: a rigid hexagon whose face is a little shorter or longer than the one it lies against lines up the
  nearer end vertex to vertex instead of resting centred with both ends off; a rigid outline's bounding box is no
  longer pulled (it could not follow): in the sandbox's Hexagons scene every pull locks at rest (22 of 86 before)
  (SETL-20).
- ve_settle: a frame dropped near the open bottom (or anywhere next to frames it just pushed aside) no longer runs
  off after them: a corner does not snap to a body moving faster than 120 points/s (SETL-23).
- ve_settle: a frame dropped past a side wall (or within its gap) comes to rest against the wall instead of
  coasting 35 points off it: a wall gives a body that is not pressed, or was just let go, no speed beyond
  stopping it (SETL-25).
- ve_settle: a frame dragged into a resting one no longer throws it: what the held body pushes is no speed and
  counts against the glide a step lifted bodies push together (the user's recording: a big frame jumped 38 points
  in a frame) (SETL-25).
- ve_settle: `World::snaps` start where the step left the corner, not where it was before it (SETL-26).
- ve_settle: `World::max_overlap` measured a bulged rectangle against an outline by its pillow and reported
  overlaps that were not there; it measures the two as they meet (SETL-17).

## [0.22.0] - 2026-10-13

### Added

- `just check-wasm` (`cargo clippy --target wasm32-unknown-unknown -p ve_dash -p ve_theme -p ve_basics`), wired
  into `just lint` (PLT-7).

### Fixed

- ve_dash: `Sparkline`'s hover readout no longer panics on `wasm32-unknown-unknown` — its clock timestamp now
  comes from `web-time::SystemTime` instead of `std::time::SystemTime` (PLT-7).
- ve_basics: `StartupGuard::move_aside` switched the same way, for the same reason (PLT-7).

## [0.21.0] - 2026-10-11

### Added

- ve_frame, a new crate: the frame every widget sits in. `WidgetFrame` draws a header (optional LED, title,
  optional ⓘ with what the widget is and its stats, size switch, ☰ menu), the body, an optional footer and
  optional sides (left / right of a rectangle); every control has a tooltip (FRM-1, FRM-3).
- ve_frame: sizes. The switch cycles auto / min / nom / wide (`SizeMode`); the body is told `Size::Min` (exactly
  `SizeHints::min`), `Nom` or `Wide` (layout hints); auto picks the widest that fits the room, with a 24 pt
  hysteresis (`auto_size`) (FRM-2).
- ve_frame: `Shape::Hex`, a flat-topped hexagon with header and footer on the flat faces and `SideItem`s (text,
  LED) rotated along the four slanted faces (FRM-3).
- ve_frame: moves. `FrameState` (size switch and `Placement`) travels with the widget; the menu reports a
  `FrameAction` and `Dock<W>` carries it out: pop out as an egui window and back into the grid, send to a new or
  an open OS window (egui multi-viewport) where it sits in the grid or floats again (FRM-4).
- ve_frame: send to another machine through the trait `Remote` an app implements (`Machine`, `Parcel`,
  `Dock::send`); without one the menu entry is disabled and says why (FRM-5).
- ve_frame: `cargo run -p ve_frame --example playground`, the matrix of every option combination in three widget
  sizes, with a loopback machine; headless tests and snapshots (FRM-6).
- ve_frame: a floating widget is resized by its right edge, bottom edge and corner; the size is kept in
  `FrameState::window_size` and never goes below what the frame needs (FRM-4).
- ve_frame: a widget that was popped out, put back or sent to another window glows where it landed for 0.6 s
  (`FrameState::land`, `FrameState::glow`, `GLOW_SECS`); off when `Style::animation_time` is 0 (FRM-4).
- ve_frame: the faces of a hexagon that carry items are panels of their own (lighter fill, thin rules,
  `hex::band`); the ☰ menu button has no box and lights up only under the pointer (FRM-1, FRM-3).
- ve_frame: popping a widget out opens its window on the rectangle it had in the grid and makes it hop for
  0.3 s (`FrameState::pluck_out`, `pluck`, `PLUCK_SECS`, `window_pos`); off when `Style::animation_time` is 0
  (FRM-4).
- ve_frame: floating hexagons resize (right vertex, bottom face, lower right face; grips under the pointer) and
  have a shadow (FRM-4).
- ve_frame: `WidgetFrame::hex_wings(true)` and `show_area` give a hexagon's body the regions beside it as
  `BodyArea::wings` (`Wing`: `polygon`, `rect`, `span_at`, `inscribed`, `contains`); off by default; playground
  toggle *wings* (FRM-3).
- ve_frame: a click on the size switch keeps the switch under the pointer: a floating window takes the size of
  the next form and moves around it, a grid scrolls back (FRM-1).
- ve_frame: hexagon side bars: `hex_side` draws a band on the slanted face (`hex_bar_thickness`) with its items
  turned with the face; new items `SideItem::meter`, `button`, `toggle`; clicks in `FrameResponse::side_clicks`;
  what doesn't fit is cut with an ellipsis (FRM-3).
- ve_frame: floating windows stand out: `FloatLook` (elevation, focus border), `ghost_slot` with
  `FrameState::left_slot` and `Dock::ids_in` (FRM-4).
- ve_frame: floating windows fold down to their header (`FrameState::collapsed`, `openness`, `FOLD_SECS`), by
  the ▾ in the header or a double click on it (FRM-4).
- ve_frame: `LandMode` (`Stay` with a marker on the edge of the view, `Follow`), `AWAY_SECS`,
  `FrameState::is_away`, `forward_scroll` for nested scroll areas (FRM-4).
- ve_frame: the ☰ looks pressed while its menu is open (`menu_open_look`, `FrameState::menu_open`) (FRM-1).
- ve_frame playground: tabs *Rectangles* and *Hexagons*, hexagons with bars, wings and no sides, every example
  explains itself in its ⓘ, switches for elevation, focus border, ghost slots and follow (FRM-6).
- ve_frame playground: the `ve_backdrop` grid behind everything, lit by the frames (floating and focused ones
  more); switches for the backdrop, its glass and its settings panel. `ve_frame` itself doesn't depend on
  `ve_backdrop` (FRM-6).
- ve_theme: `Elevation::floating`, the shadow of a widget lifted out of its grid, in dark and light (THM-1).
- ve_widget: `Widget::frame_spec` (`FrameSpec`: LED, ⓘ text and stats, sizes) and `Widget::ui_sized`, both with
  defaults; `ve_widget::ve_frame` re-export (FRM-7).
- ve_app: every widget sits in a `ve_frame::WidgetFrame`; its ☰ menu pops it out as a floating window and back
  into the tiles, sends it to another OS window with tiles of its own, closes it, or sends it to another machine
  (`ShellOptions::remote`, `Shell::receive`); `Shell::frames`; the prelude exports `FrameSpec`, `Size`,
  `SizeHints`, `Status` (FRM-7, WID-10).

### Changed

- ve_frame: **Breaking:** the items of `hex_side` sit in a bar on the face instead of loose along it; `hex::band`
  is gone (`hex::bar`). The pop-out hop only lifts the window, it no longer scales it (FRM-3, FRM-4).
- ve_theme: **Breaking:** `Elevation` has a new field `floating`; code that builds one by hand adds it (THM-1).
- ve_frame: the header is the strongest band of a frame (`header_fill`, title in the text colour), the sides and
  the footer a quiet one (`quiet_fill`); the faces of a hexagon that carry items use the quiet fill too (FRM-1).
- ve_frame: a floating frame always has a size of its own: `FrameState::window_size` is set from the first frame
  on (it was `None` until the user dragged), from the widget's rectangle in the grid when it pops out (FRM-4).
- ve_app: saved layouts from before this version are dropped once (shell state version 2: widgets are kept with
  their frame state, tiles name them). The pane of a tile now starts with the frame's header row (FRM-7).

### Fixed

- ve_frame: a popped-out rectangle with sides and no size switch no longer grows by itself until it hits the
  window's edge (FRM-4).
- ve_frame playground: a large *Auto room* pushed frames past the right edge; a cell is never wider than its
  row now, and a hexagon on auto is chosen by its whole outline (FRM-2, FRM-6).
- ve_dash: the three UI snapshots are compared with a budget of 20 failing pixels, so `cargo test -p ve_dash`
  passes on our other dev PCs too (DASH-21).

## [0.20.0] - 2026-10-11

### Changed

- ve_backdrop: emulated transparency defaults are calmer: `glass_dim` 0.97 (a faint hint of the wallpaper
  through the theme, was 0.72), `glass_blur` 0.0 (no blur, was 0.7) (BACK-2).
- ve_backdrop: the wallpaper's working resolution follows the blur instead of always shrinking to a fixed
  320 px: sharp at no blur, it decodes at the window's monitor resolution in physical pixels, and shrinks only
  as the blur grows enough to hide the lost detail; re-decoded on the worker thread when the blur or the
  monitor estimate crosses a meaningful line, without losing the picture already shown. The old fixed numbers
  are now `Settings` fields (`glass_min_width`, `glass_max_side`, `glass_max_alloc`). **Breaking:**
  `GlassStatus::Shown` gains a `working: [usize; 2]` field with the resolution chosen (BACK-2).

## [0.19.0] - 2026-10-11

### Added

- ve_backdrop (new crate): an animated app background. `Backdrop` draws a calm grid of dots or small squares
  that reacts to the pointer (soft lens, a ripple from a click) and to widget frames passed as `Lit` (light
  gathers under and around them, more under the focused or floating one; with an id the light fades in and
  out). Drawn by a wgpu shader through an `egui_wgpu` paint callback (`Backdrop::with_wgpu`), with a
  CPU-painted fallback for glow and wasm (`Backdrop::new`). Colours from the ve_theme tokens for dark and
  light, every tunable in `Settings` with `Settings::ui` as the form, `Settings::reduced_motion` freezes it.
  `paint`, `reserve` + `fill`, `paint_background`, `light` / `take_lit`; the `backdrop_playground` example has
  a slider for every parameter (BACK-1).
- ve_backdrop: emulated transparency: `Settings::glass` draws a blurred, dimmed copy of the desktop wallpaper
  under the grid (`glass_dim`, `glass_blur`), for desktops that do not blur what is behind a window;
  `Settings::background_opacity` lets a really transparent window show through instead. The wallpaper is found
  per desktop (omarchy, hyprpaper, swaybg, KDE, GNOME, Windows, macOS; `Backdrop::set_wallpaper` or
  `VE_WALLPAPER` name it) and read on a worker thread; `Backdrop::glass_status` says what is shown or why not.
  It lines up with the real wallpaper where the window's position is known: X11, Windows, macOS, and Hyprland
  through its IPC sockets (`ve_backdrop::Hyprland`, live from the event socket); other compositors through the
  `PositionProvider` trait; fitted to the window otherwise. Feature `glass`, on by default (BACK-2).

## [0.18.0] - 2026-10-11

### Added

- ve_settle: vertex attraction: a body's vertices pull on nearby vertices and edges of other bodies and on the
  walls, and the pull resizes the body (within its minimum and maximum size) instead of moving it, so panels of
  nearly the same size end with flush edges and small gaps are filled: two panels side by side 5 points apart in
  height end equal, 60 apart stay as they are. `Params::attract_range` (16) and `attract_strength` (12), on by
  default; `Body::stretch_lo`, `stretch_hi`, `stretch()`, `World::pulls()`, `Pull` (SETL-12).
- ve_settle sandbox: a "Vertex attraction" slider section (range, strength) and a "Vertex pulls" overlay layer
  (arrows from pulled corners, the edge without its stretch, the points it grew or shrank) (SETL-12).
- ve_settle: convex polygon bodies: a body can have an outline, a convex polygon in unit coordinates of its
  rectangle (`BodyDesc::outline`, `Body::outline`, `World::set_outline`), with the shapes `Poly::unit_rect`,
  `unit_hexagon`, `unit_half_hexagon(side)` and `unit_triangle(side)`; contacts between outlines go through the
  separating axis test, so hexagons nest and a triangle settles into the notch between two of them. Editing:
  `World::insert_vertex`, `move_vertex` (clamped so the outline stays convex and inside its rectangle),
  `remove_vertex`; `Poly::fit`, `to_unit`, `bounds`, `is_convex`, `contains`, `nearest`, `insert`, `remove`,
  `move_vertex`, `clamp_convex`. Vertex attraction resizes a body with an outline as a whole, the outline kept;
  the solver never moves a vertex (SETL-4, SETL-12).
- ve_settle: `Pull::locked`: a pull with less than 0.25 points left is there and held (SETL-12).
- ve_settle: `Params::friction` (2): a tile that gravity presses onto another one's slanted edge stays where it
  sat down instead of sliding along it; 0 is the old behaviour (SETL-15).
- ve_settle: sleep: after 2 s in which nothing moved more than 0.02 points per step the world rests, even where
  pieces tremble by thousandths (SETL-15).
- ve_settle sandbox: "Add hexagon", "Add half hexagon" and "Add triangle" buttons, a *shapes* scene (a honeycomb
  row with triangles in its notches, a second row, two panels), and outline editing on the selected body: drag a
  vertex (kept convex), click or drag a "+" on an edge for a new one, double-click a vertex to take it out
  (`Scene::Shapes`, `Outline`, `Sandbox::add_shape`, `vertex_pos`, `plus_pos`) (SETL-13).
- ve_settle sandbox: "Clear scene" (empty arena, parameters kept), scene *tight* (the honeycomb seeded pressed
  together), a "friction" slider, and locked pulls drawn as filled squares, pulling ones as ring and arrow
  (SETL-12, SETL-13, SETL-15).

### Changed

- ve_settle: `World::max_overlap` and `max_gap_violation` measure bodies with an outline by their outline; corner
  snapping leaves them alone; `BodyDesc` has an `outline` field (SETL-4).
- ve_settle: with the defaults, panels now rest up to `attract_range` larger or smaller than their content wants
  where that lines them up; `attract_range` 0 gives the old sizes. Corner snapping (SETL-8) acts on the corners a
  body would have without that stretch (SETL-12).

## [0.17.0] - 2026-10-10

### Added

- ve_settle: one polygon solver: contacts go through convex polygons (`Poly`, `sat`, `Hit`); a body's shape is the
  pillow of its rectangle (`Body::shape`), its edges bulging with the pressure on them (`Params::bulge_rest`,
  `bulge_from`, `bulge_gain`, `bulge_max`, `bulge_speed`; `Body::bulge`, `jam`, `load`, `yielding`, `slide_pull`), so of the
  bodies pressed too hard in a row or column one slides out into the next row or column instead of all being
  crushed; a calm row is unchanged (SETL-9).
- ve_settle: grid pitch: touching bodies are guided to line up their edges at whole steps of `Params::grid_pitch`
  along each contact, a washboard pull whose depth is `Params::grid_stiffness` (0, off, by default) and which fades
  in as they slow down; `Body::grid_pull` (SETL-10).
- ve_settle sandbox: "Pillow" and "Grid" slider sections, "Collision shapes" and "Grid pitch" overlay layers, the
  slide push and the grid pull as force arrows (SETL-9, SETL-10).
- ve_settle sandbox: scenes: *full*, the new default, fills the width and runs past the bottom of the window (bottom
  wall open, the arena scrolls); *few* is the old five widgets (`Scene`, `Sandbox::with_scene`) (SETL-2).

### Changed

- ve_settle: `Contact` has a `normal` (pushes can be off the axis now) (SETL-9).

### Fixed

- ve_settle: a packed field of overfilled rows no longer rests squeezed: when the yielding body runs into the row
  ahead, that row and all beyond it shift on together; the field gives way from gravity's side outward; with the
  wall across from gravity open nothing is squeezed along gravity (`Params::free_axis`) (SETL-11).
- ve_settle sandbox: the full scene starts full: it is seeded once the window has a real size and topped up when
  the window grows (SETL-2).
- ve_settle: rigid bodies piled on one spot no longer part into a column that sticks out past the walls; they spill
  sideways (SETL-6).

## [0.16.0] - 2026-10-10

### Added

- ve_settle: new crate, a physics layout prototype with no dependencies: `World` of rectangular bodies (wanted,
  minimum and maximum size) with gravity toward a side, home springs, walls, contacts without overlap, squeeze
  with a tension coefficient, damping, rest and fixed deterministic steps; `Params` holds every knob (SETL-1).
- ve_settle: the `sandbox` example (`cargo run -p ve_settle --example sandbox`): widgets with growing and
  shrinking content, a slider on every parameter, debug overlay (bodies, forces, tension, home spots), drag,
  resize, add and remove, pause and single-step (SETL-2), with egui_kittest tests driving it (SETL-3). Its
  widgets are the size of real dash panels (sessions, usage, machine, grid: 250-450 wide, 120-400 tall).
- ve_settle: corner snapping: a corner near a corner of another body or of the walls is pulled onto it, so panels
  line up at their corners; `Params::snap_range` and `snap_stiffness`, `World::snaps()`, `Snap`,
  `Body::snap_pull`; a "Corner snaps" overlay layer and two sliders in the sandbox (SETL-8).

## [0.15.0] - 2026-10-10

### Added

- ve_theme: `Palette::status` (`Status` of `Ramp`s: error, warning, ok, info, neutral, each solid, soft, line,
  hover) and `Palette::cat` (five categorical hues), from the vhrd_brand status groups; `ve_theme::vhrd`, the brand
  palette as constants generated by `build.rs` from `ve_theme/brand/palette.json` (`just brand` refreshes the copy
  from the sibling vhrd_brand) (THM-11).
- ve_dash: `Theme::status`, `Theme::cat` and `Theme::highlight()` (fill and outline of a cross-reference
  highlight) (THM-11).
- ve_dash: `Status::Info` (the info blue) for something going on that is not a warning: working, landing, queued.

### Changed

- ve_theme: `good`, `warn`, `crit` are now the brand status solids: `crit` a crimson (dark `#ff6d87`, light
  `#a9043e`) instead of the brand red, `warn` an amber (dark `#e4a409`, light `#775403`) instead of the power
  orange, `good` the ok green (dark `#58cd78`, light `#046e30`). Brand colours in `Tokens::dark` / `light` come
  from the export, not from hex typed by hand; no other value changed. Snapshots updated (THM-11).
- `justfile` gets a `default` recipe (`@just --list`), so a bare `just` only lists the recipes instead of
  running `test`.

## [0.14.0] - 2026-10-09

### Added

- `ve_theme`: `hue` module (OKLab `delta_e`, `hue_deg`, `hue_gap`, `ALERT_HUES`, `is_alert_hue`) to test that
  categorical colours stay out of the red / orange range reserved for error and warning and are apart from each
  other (THM-10). AGENTS.md UI guide rule added.

### Changed

- `ve_theme`: the `task` identifier colour is gold (was coral / brick, which read as a warning) (THM-9).

## [0.13.0] - 2026-10-09

### Added

- `ve_theme`: palette tokens `slug` and `task` for identifier text, and the same on `ve_dash::Theme` (THM-9).
- `ve_dash`: `Sparkline::color_by` colours the line, fill and hover dot by value, smoothly along the line (DASH-18).

### Fixed

- `ve_dash`: the `Sparkline` hover readout is no longer clipped to the chart or cut at the window edge: above the
  point when it fits, else below, always inside the window (DASH-19).

### Changed

- `ve_dash`: steady widths (`steady_width`, `SteadyColumn`, `StatTile::steady`) compact: after 3 minutes without
  growth they glide down to what the content needed since, never while it is still changing (DASH-20).

## [0.12.0] - 2026-10-08

### Added

- `ve_dash`: `Panel`, the titled panel with an ⓘ info button and an auto / compact / wide size switch on its border
  line (`PanelSize`); `panel()` stays as the plain one (DASH-17).
- `ve_dash`: `reset_steady(ctx)` forgets the learned widths (DASH-12); `SteadyColumn::lit`, a non-clickable cell
  that lights up under the pointer, and a public `was_hovered` (DASH-15); `Sparkline::clock` shows the absolute
  time in the hover beside the age, the time axis is stronger and larger (DASH-16).
- `ve_dash`: `ActionChip`, a clickable chip with hover, pressed and active states and a tooltip (DASH-15);
  `Sparkline::every` draws a light time axis and adds the age to the hover (DASH-16); `age_label` (DASH-16).
- `ve_theme`: `brand_font` (bold Plex Sans) and the `TypeScale::brand` size token for wordmarks (THM-8).
- `ve_dash`: `SteadyColumn` aligns the first cell of list rows to the widest row seen, capped with an ellipsis and
  the full text on hover, `link` for a clickable name (DASH-14); `steady_of` gives the learned width of a measured
  piece (DASH-14); `info_icon`, a painted ⓘ for row details in a tooltip (DASH-14). The `dash_demo` shows them.
- `ve_theme`: `number_font` / `number_text` and the bundled IBM Plex Mono Bold: bold numbers with tabular digits
  (THM-7).

### Changed

- `ve_dash`: a steady width that grows asks egui for another pass at once (`request_discard`), so pieces laid
  out earlier in the frame take the new width in the same frame instead of lagging one frame (DASH-12, DASH-14).

## [0.11.0] - 2026-10-08

### Added

- New crate `ve_app`, the application shell ported from eframe_template to egui 0.36 / egui_tiles 0.17:
  `Shell::new(cc, cx, ShellOptions::new(name, build_info!()))` is a complete `eframe::App` with the VHRD theme
  and non-selectable labels on (WID-8).
  - Widgets in egui_tiles tabs and splits; *View → Open widget* and the ➕ of each tab bar list the registered
    `WidgetInfo`s by group path; layout saved and restored through eframe storage with a `layout_version`
    guard (WID-3).
  - Menus File / View / Windows / Help, status bar with build info, optional side panel; About, Settings and
    Debug windows; `ShellOptions` hooks for the side panel, app settings, default widgets and a widget filter
    (WID-8).
  - Quit asks first and names the widgets whose `is_closeable()` is false (WID-9).
  - `Repainter` to wake the UI from background work, `ve_app::prelude` for widget code, `shell_demo` example.
- `svt!` is kept as the way to write seed / visual / transient widgets (WID-5).

## [0.10.0] - 2026-10-08

### Added

- `ve_basics`: startup crash guard `StartupGuard` (PLT-4) — a start that died before its first frame moves the
  persisted `app.ron` aside and reports where.
- New crate `ve_template` and the `egui_app_skill/` agent skill (PLT-2, PLT-5): `ve_template new NAME` generates an
  app with ve_basics, ve_theme, app id + icon + `.desktop` + `just install`, `build.rs` + `--version` (Windows:
  console attached, PLT-6), the startup guard, egui_kittest tests with a wgpu snapshot, justfile and
  AGENTS / FEATURES / CHANGELOG skeletons; `ve_app.json` records the template version, commit and answers;
  `check-answers` and `compare` (3-way) drive upgrades and adoption. `SKILL.md` plus `references/` (UI guide,
  kittest, stack versions, upgrade flow). Supersedes the eframe_template repo. Template 0.8.0 is the
  first version: no upgrade notes yet.

## [0.9.1] - 2026-10-08

### Fixed

- `ve_dash` asked for `ve_theme` 0.8.0 after the 0.9.0 release, so nothing depending on it built.

## [0.9.0] - 2026-10-08

### Added

- New crate `ve_theme`, the VHRD design system: `ve_theme::setup(ctx)` installs the brand fonts and a dark and a
  light egui style that follow the system theme; `setup_with(ctx, dark, light)` takes custom tokens.
  - `Tokens` (THM-1): named color `Palette`, spacing scale, radii, stroke widths, shadows, type scale;
    `Tokens::apply(ctx, theme)` fills every widget state, windows, popups, tooltips, selection, links,
    separators and scroll bars.
  - `Tokens::dark()` / `Tokens::light()` from vhrd_brand (THM-2), text WCAG AA on every background; `contrast`
    helpers.
  - Type scale on egui's text styles plus named `title` and `caption` styles; IBM Plex fonts (THM-3).
  - `UiExt` helpers with built-in tooltips: `primary_button`, `danger_button`, `section_header`,
    `panel_title_bar`, `toolbar`, `muted_label`, `badge` with `Tone` (THM-4).
  - `gallery::Gallery` and the `gallery` example, dark and light side by side; image snapshots
    `gallery_dark.png` / `gallery_light.png` (THM-5).
- `ve_dash`: `Theme::from_tokens(&Tokens)` and `Theme::light()` (THM-4).

### Changed

- **Breaking:** `ve_dash`: the brand fonts moved to `ve_theme` (THM-3). `ve_dash::install_fonts`, `PLEX_SANS` and
  `PLEX_MONO` are deprecated forwarders for one version; use `ve_theme::setup` or `ve_theme::install_fonts`. The
  font files moved from `ve_dash/fonts/` to `ve_theme/fonts/`; ve_dash now depends on ve_theme.
- `ve_dash`: `Theme::dark()` is built from `ve_theme::Tokens::dark()` (same colors, `dash_panel.png` unchanged);
  `Theme::apply` picks light egui visuals for a light theme.

## [0.8.0] - 2026-10-08

### Added

- New crate `ve_basics`: build info (BAS-1) — `build_info!()`, `BuildInfo`, `build_info_label` with debug /
  release marker and a full tooltip; label selection (BAS-2) — `setup_labels`, `copyable_label`; hover
  cross-reference highlight (BAS-3) — `hover_link`.
- `ve_dash`: segmented percent bar `SegBar` with exactly 5 or 10 segments (DASH-13).
- `justfile` with `test`, `lint`, `install`, `deploy` (the last two say a library has nothing to do).
- AGENTS.md: UI guide rules — generous tooltips, highlight related items on hover.

## [0.7.0] - 2026-10-07

### Added

- `ve_dash`: steady widths (DASH-12) — `steady_width(ui, id_salt, add)` lays its contents out at least as wide
  as they have ever been (grows at once, never shrinks, kept in egui temp memory), and `StatTile::steady()`
  does the same for a tile, so live values changing length don't shove their neighbours around. The demo's
  live tiles use it.

## [0.6.0] - 2026-10-07

### Added

- `ve_dash`: load colors (DASH-11) — `load_color(theme, base, t)` keeps a series color up to half load, then
  turns warn at 3/4 and crit at full; `Sparkline::load(max)` colors each segment (line, fill, hover dot) that
  way by `value / max`, independent of the chart's range.

## [0.5.0] - 2026-10-06

### Added

- `ve_dash`: embedded brand fonts IBM Plex Sans / Plex Mono (DASH-9) — `install_fonts` makes them the primary
  proportional / monospace faces, egui's built-ins stay as fallback. Behind the `fonts` feature, on by
  default; the faces are OFL-licensed (`ve_dash/fonts/LICENSE.txt`). The image snapshot renders with them.

### Changed

- The `mesh_dash` example became `dash_demo`, synthetic data only (no live polling, `serde_json`
  dev-dependency dropped); the live mesh dashboard moved to its own private app. The image
  snapshot is now `tests/snapshots/dash_panel.png` (was `mesh_panel.png`).

## [0.4.0] - 2026-10-06

### Added

- `ve_dash`: `Decay` VU-style value smoother (DASH-10) — asymmetric exponential attack/release for indicators
  fed with jumpy per-frame data; the mesh_dash link-load meters use it so the bars glide instead of flickering.

## [0.3.0] - 2026-10-06

### Added

- `ve_dash`: egui_kittest UI tests (PLT-3) — AccessKit checks for the status-light label and the meter's
  percentage tooltip, garbage-value robustness for the sparkline, and a wgpu-rendered image snapshot of the
  full panel composition (`tests/snapshots/mesh_panel.png`, refresh with `UPDATE_SNAPSHOTS=1`).
- `ve_dash`: `Theme::red` brand-accent token (wordmark red, used sparingly).

### Changed

- **Breaking:** `ve_dash::Theme` is now the VHRD brand dark variant (vhrd_brand `web/palette.json`, DASH-1):
  bg / surface / line / text / status colors straight from the brand, series accents are the CAN-teal and
  analog-purple signal hues darkened into the dark-mode chart lightness band (CVD-checked; the pair needs the
  direct chart labels ve_dash always draws). The struct gained the `red` field, so exhaustive literals break.
- `mesh_dash` example renders through wgpu (`eframe::Renderer::Wgpu`) and repaints continuously, vsync-paced:
  60 fps chart scrolling (one sample per frame, decaying simulated RTT spikes) at ~16 % of one core in release;
  fps tile and brand-red wordmark in the header.

## [0.2.0] - 2026-10-06

### Added

- AGENTS.md, FEATURES.md and this changelog.
- `ve_dash`: btop-style dashboard building blocks — `Theme` with CVD-validated dark palette and `heat` gradient
  (DASH-1), `History` ring buffer (DASH-2), `Sparkline` with hover readout (DASH-3), segmented `Meter` (DASH-4),
  `StatusLight` (DASH-5), `StatTile` (DASH-6), titled `panel` (DASH-7). Demo: `examples/mesh_dash.rs`, a
  mesh node dashboard prototype, live against our internal tooling's status data.

### Changed

- egui / eframe 0.35 → 0.36 (PLT-1). No app depends on these crates yet, so nothing has to follow.
- **Breaking:** `ve_widget::Context` user state is `Box<dyn Any + Send + Sync>` (was `Box<dyn Any>`); it sits
  behind an `Arc` + tokio `RwLock` and is meant to cross threads.

## [0.1.0] - 2026-08-14

Not published. Reconstructed from git history.

### Added

- `ve_widget`: `Widget` trait, serializable with `typetag`, with `init`, `ui`, `logic`, `seed` / `set_seed`
  (WID-1); `WidgetInfo` registry through `inventory` (WID-2); shared `Context` (WID-4).
- `ve_macro`: `svt!` macro (WID-5).
