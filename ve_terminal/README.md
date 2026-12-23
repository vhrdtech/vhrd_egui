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

## Demo

`cargo run -p ve_demo -- --page terminal`.
