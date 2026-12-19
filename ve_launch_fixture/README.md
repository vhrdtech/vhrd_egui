# ve_launch_fixture

Test-only crate for `ve_launch`. Its one binary is a launcher when started plainly and a fake release when a
launcher started it (`Launched::from_env`). Each release folder holds a `mode` file that picks how the release
behaves:

| Mode | The release |
|---|---|
| `good` | marks itself good and exits 0 |
| `crash` | exits with code 3 |
| `fail-check` | fails its self-check: code 4, which the launcher lists as chosen |
| `panic` | writes a line to stderr and panics |
| `abort` | aborts, without a core dump |
| `killed` | kills itself (SIGKILL, `taskkill /F` on Windows) |
| `restart` | asks for a restart once, then exits 0 |
| `update` | makes the release named in `ROOT/next` current on trial and asks for a restart |
| `wait` | writes `ROOT/ready` and waits for a stop request (a signal, or WM_CLOSE to a window on Windows) |

`tests/it/` installs copies of the binary into scratch roots with ve_release and starts them as a person would:
good, crashing and missing releases, command-line starts, both install layouts, crash notes, restarts and stop
requests. The same tests run on Linux and on Windows (the `windows` CI job).

The crate holds unsafe code (the Windows window of `wait`, the abort without a core dump), allowed here as it never
ships.
