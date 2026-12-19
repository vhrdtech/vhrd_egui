# ve_launch_fixture

Test-only crate for `ve_launch`. Its one binary is a launcher when started plainly and a fake release when a
launcher started it (`Launched::from_env`). Each release folder holds a `mode` file that picks how the release
behaves: `good` marks itself good, `crash` exits with code 3, `fail-check` fails its self-check.

`tests/it/` installs copies of the binary into scratch roots with ve_release and starts them as a person would:
good, crashing and missing releases, command-line starts, both install layouts. The same tests run on Linux and on
Windows (the `windows` CI job).
