# A window's cost to the other windows

Goal: a heavy or slow window never lowers the frame rate of another, and a window repaints only when it has something
new. This note measures what windows cost each other today, compares three designs and recommends one. Nothing of it
is built yet; the runner of PLT-24, which every design needs, is.

## Measured in a running app

A live timeline as the main window on a 144 Hz output, heavy timeline tiles popped out onto a 60 Hz output. Release
build, eframe 0.36.2 on wgpu, Radeon 890M, a headless sway, 5 s per run. Other work ran on the PC (load 6 to 24 on
24 threads), so times are upper values. The cases with 4 pop-outs ran three times and show the spread; the others ran
once. The headless outputs run a little fast: about 160 and 62 Hz.

`now` is `show_viewport_immediate`, what the callers use: every window is drawn inside the main window's frame.
`deferred` is `show_viewport_deferred`: each window is its own pass on the same thread.

| Case | Way | Main fps | Pop-out fps | Loop thread busy |
|---|---|---|---|---|
| no pop-out | - | 160 | - | 618 ms/s |
| 2 pop-outs | now | 117 | 117 | 903 ms/s |
| 2 pop-outs | deferred | 148 | 62 | 804 ms/s |
| 4 pop-outs | now | 74 to 93 | 74 to 93 | 910 to 918 ms/s |
| 4 pop-outs | deferred | 74 to 97 | 55 to 62 | 878 to 903 ms/s |
| 2 pop-outs with nothing new | now | 103 | 103 | 905 ms/s |
| 2 pop-outs with nothing new | deferred | 160 | 2 | 576 ms/s |
| 2 pop-outs, one takes 20 ms | now | 31 | 31 | 959 ms/s |
| 2 pop-outs, one takes 20 ms | deferred | 59 | 32 | 969 ms/s |

One frame of one window, in ms, over these runs without the slow tile:

| Stage | Main | Pop-out |
|---|---|---|
| UI | 2.7 to 3.6 | 0.7 to 2.0 |
| Tessellation | 0.13 to 0.22 | 0.08 to 0.24 |
| Upload, encode, submit and present | 0.3 to 0.7 | 0.3 to 0.6 |
| - of it submit | 0.06 to 0.17 | 0.08 to 0.16 |
| - of it present | 0.06 to 0.11 | 0.06 to 0.08 |

- Today a 60 Hz window is drawn at the main window's rate, and a still window is drawn with every main frame.
- The UI code is most of a frame: about 80 % in the main window, 60 to 80 % in a pop-out.
- With four live pop-outs the one thread is full either way, and the main window gains nothing from deferred windows.

## The three designs side by side

A prototype of each, same tiles and GPU device, drawn offscreen (no present), each window asked for at its rate:

| Design | 4 pop-outs: main / others | UI thread busy | One tile of 20 ms: main / slow / other |
|---|---|---|---|
| 1. A pass per window, one thread | 144 / 60 fps | 691 ms/s | 41 / 42 / 41 fps |
| 2. The same, a paint thread per window | 144 / 60 fps | 592 ms/s | 44 / 44 / 44 fps |
| 3. A thread and an egui `Context` per window | 144 / 60 fps | - | 144 / 49 / 60 fps |

Each ran once, at load 9 to 10. The prototype has no windows, input or shared egui memory and its UI frames are cheaper
than the app's, so one thread still carries 4 pop-outs here. Compare its rows with each other, not with the first table.

- Design 2 frees 14 % of the thread and does not help against a slow tile.
- Only design 3 keeps the others at their rate beside a slow tile. Its frames cost about the same: the threads
  do not hold each other up on the shared GPU queue.

## What design 3 takes

eframe owns one `Context`, one painter and one loop, so this is an integration of our own in `ve_native`, on winit,
`egui-winit` and `egui-wgpu`. The main thread keeps the event loop and all winit windows. Each window gets a thread with
its `Context`, its renderer and its surface; events go to it over a channel.

| Shared today through one `Context` | With a `Context` per window |
|---|---|
| Tile state (`Box<dyn Widget>`, not `Send`) | Tiles become `Send` and move to the thread of their window; what two windows show sits behind a lock or a snapshot |
| Dock and layout | One owner on the main thread; windows send it their picks |
| Drag of a tile between windows | egui's drag payload ends at the `Context`: the dock's owner keeps the drag, and windows get its pointer position |
| Theme, zoom, fonts | Sent to each window on a change; each has its own font atlas (memory per window) |
| Focus, shortcuts | The window with the focus gets the keys; app-wide shortcuts go to the main thread |
| Clipboard | One owner on the main thread; a paste is an event to the window |
| IME, cursor shape, window title | Asked for by the window's thread, done on the main thread |

Read in the sources, not tried on Windows or macOS:

| Platform | What winit 0.30 and wgpu 30 allow |
|---|---|
| Wayland, X11 | Windows are `Send` and `Sync`; paint and present from any thread |
| Windows | Windows and their messages stay on the loop's thread; many window calls are sent there; present from any thread |
| macOS | Windows and the creation of a surface only on the main thread. Every window call from another thread waits for it, so the main thread must never wait for a window's thread |

Browsers keep one window and one thread.

## Recommendation

1. Take design 1 first, for the windows of a `Dock`, the inspector and project windows: `ve_native::show_window` becomes
   deferred. It gives each window its own rate and stops still windows from repainting. Its closure must be
   `Fn + Send + Sync + 'static`, so tile state leaves the app's `&mut self`. Design 3 needs the same, so none of it is
   thrown away. It breaks the API of every app that shows windows.
2. Leave design 2 out: it adds threads and saves 14 %.
3. Then build design 3 behind the same `show_window`, as the goal asks for: of the three only it holds against a slow
   tile, and it spreads four live ones over several cores. Start on Linux; Windows and macOS stay on design
   1 until each is tested.

To decide:

- **Q1**: design 1 now, with the break of the API?
- **Q2**: design 3 after it, or only once a real tile is too slow? Until then a tile's `ui` has to stay short, with
  long work on a thread, as the UX guide and AGENTS.md ask already.
