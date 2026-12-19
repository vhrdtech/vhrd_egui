# ve_launch

The launcher of an installed native app, and the install's state it reads. Plain `std`, no dependencies: the launcher starts every time the app does.

- `install`: the install's root, its `state.toml` (current, good and trial release, the releases that failed their trial) and each release's `release.toml`, read and changed under a lock by an atomic rename.
- `trial`: a new release runs on trial until it marks itself good. After 2 starts without that, a failed self-check or a missing program, the next start runs the last good release, and the reason waits in `state.toml` until the app shows it.

ve_release writes the release folders and re-exports these types, so the launcher and the updater share one reader and writer of the files.
