# ve_terminal

A terminal for egui. Bytes go in, the screen is painted in the theme's colours, and what the person types comes out as
bytes. It starts no program and opens no port: `ve_pty` runs a program, and a serial port or a remote shell feeds it the
same way.

- `SharedTerminal`: the grid with its scrollback. A reader thread feeds it, and the UI paints it without waiting.
- `Access`: what the program behind the bytes may do. `Access::PROGRAM` suits a program the person started,
  `Access::DEVICE` suits bytes from outside: no clipboard, no title, no status, no app links.
- `TerminalView`: the widget. It answers with the bytes to send, the new size and the reports of the program.
- `Links`: the app's names for its own links, such as `sw:12`, which are drawn as chips.

## Use

```rust
use ve_terminal::{Access, NoLinks, SharedTerminal, Size, TerminalView};

let terminal = SharedTerminal::new(Size::CONSOLE, Access::DEVICE);
let mut view = TerminalView::new("console"); // kept with the app's state
// from any thread:
terminal.feed(b"\x1b[32mready\x1b[0m\r\n");
// each frame:
let answer = view.show(ui, &terminal, &NoLinks);
port.send(&answer.bytes);
```

A web crate: no clock, and natively one short thread that finds and reads the system's font for wide characters.

## Symbols

The feature `symbols`, on by default, bundles the fonts for the symbols of prompts and file lists (Nerd Fonts), signs and
emoji. It adds 3.2 MB to a program, 2.1 MB compressed. `default-features = false` leaves them out, for a small web build;
those characters are then empty boxes, or icons of the app's own icon font.

The fonts and their licenses (MIT and OFL) are in `fonts/`.

## Keys

In an app with actions (`ve_basics::actions`) a focused terminal gets its keys first.

| Keys | Linux and Windows | macOS |
|---|---|---|
| Copy, paste, search | Ctrl+Shift+C, V, F | Cmd+C, V, F |
| The app's | every other Ctrl+Shift chord | every other Cmd chord |
| The program's | all the rest, also Escape, Tab, F1 to F12, Ctrl and Alt chords | the same |

- An action bound to Ctrl+O only is reached from the terminal with Ctrl+Shift+O, when nothing else has that chord. The
  shortcut beside the action still reads Ctrl+O.
- While a menu, the command palette or a dialog is open, the terminal gets no keys.
- `TerminalView::set_read_only(true)` after the program ended: every key is the app's again; copy, search and scrolling
  stay.

## Demo

`cargo run -p ve_demo -- --page terminal`.
