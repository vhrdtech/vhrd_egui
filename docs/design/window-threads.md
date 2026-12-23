# A window's cost to the other windows

Goal: a heavy or slow window never lowers the frame rate of another, and a window repaints only when it has something
new. This note measures what windows cost each other in one frame, compares three designs and says which one is taken: design 3.
Its state is PLT-25 in FEATURES.md.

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

## Decision

Design 3, without design 1 as a step before. Of the three only it holds against a slow window, and it spreads live
windows over several cores. Design 2 adds threads and saves 14 %.

- `ve_native::run_windows` is the loop. On Wayland with wgpu each window has its thread; X11, Windows, macOS and the
  glow renderer keep eframe, which draws all windows in one frame. An app is written once for both.
- The main thread runs only winit's loop. It makes the windows and hands each its events.
- Tiles do not sit behind locks: a window owns its tiles, and a tile that moves is sent to the other window.
- All windows share one GPU device. Each has a renderer, so a font atlas, of its own.

## Measured on the new loop

`ve_native_fixture`: two windows of a few labels, on a headless sway at 60 Hz (it runs at about 62), Radeon 890M,
4 s per case, once each, other work running on the PC. OpenGL ran on Mesa's software renderer, so its CPU time is
mostly drawing. `threads` is `run_windows` on Wayland, `eframe` the same app with eframe drawing its windows.

| Case | Way | OpenGL: main / other | Vulkan: main / other |
|---|---|---|---|
| The other window takes 50 ms | threads | 62 / 15 fps | 61 / 15 fps |
| The other window takes 50 ms | eframe | 15 / 15 fps | 14 / 14 fps |

| Windows | Way | OpenGL: memory | Vulkan: memory | Vulkan: GPU memory | Vulkan: CPU, all threads |
|---|---|---|---|---|---|
| 1 | threads | 75 MiB | 30 MiB | 219 MiB | 50 ms/s |
| 5 | threads | 90 MiB | 42 MiB | 236 MiB | 312 ms/s |
| 1 | eframe | 79 MiB | 32 MiB | 219 MiB | 90 ms/s |
| 5 | eframe | 80 MiB | 32 MiB | 219 MiB | 382 ms/s |

Memory is what the process holds alone. A window with a thread costs about 3 MiB, and 4 MiB on the GPU. A window with
large fonts or its own GPU pipelines costs more: both exist once per window. `just hidden-windows` measures again.
