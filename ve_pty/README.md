# ve_pty

Runs a program in a pseudoterminal (PTY) on a thread of its own. The program behaves as in any terminal: it draws, asks
for the size and takes keys.

- `Start`: the program, its arguments, variables, folder and size.
- `Sink`: gets the output on the PTY's thread, and answers what the program asked its terminal.
- `Pty`: sends bytes, changes the size and ends the program. Nothing in it waits, so it is safe on the UI thread.
- Dropping a `Pty` ends the program.

It knows nothing of egui or of escape codes; `ve_terminal` draws what comes out. The two meet in the app: the sink feeds
a `SharedTerminal`, and the app sends the view's bytes with `Pty::send`.

Linux, macOS and Windows; not a web crate.

## Demo

`cargo run -p ve_demo -- --page terminal`, then Shell.
