# ve_update

The update bar of a native egui app (CHR-9): "New version installed: 0.4.2 (a1b2c3d, 2 h ago) · Restart" when an installer put a newer release in place, and a menu of the kept releases with "Switch to this one".

A download shows its speed, the time left and Pause; the menu says what happens to the newest release. After a switch to an older one the bar offers the newest with Switch.

The app implements `Releases` over its installer and keeps a `Relaunch`:

```rust
// `launched`: ve_launch::Launched::from_env(), when a launcher started the app
let watcher = launched.as_ref().and_then(|l| Some(ve_update::Watcher { pid: l.watcher?, code: l.restart_code()? }));
let relaunch = watcher.map_or_else(ve_update::Relaunch::new, ve_update::Relaunch::watched);
let viewport = match ve_update::PlacementStore::runtime().take_restarted(watcher.map(|w| w.pid)) {
    Some(p) => p.apply(viewport),
    None => viewport,
};
// in the app's bar:
ve_update::UpdateBar::new(&releases, &relaunch).busy(busy_reason).show(ui);
// the person cancelled the close, in the app's save ask or the shell's quit dialog (`ShellOutput::quit_cancelled`):
relaunch.cancel();
// after ve_native::run_native returns, main returns:
relaunch.finish(&ve_update::PlacementStore::runtime())
```

`CrashNotice::take(&launched.install(PROGRAM), "App")` at the start reads the launcher's note of a crash in the last run, once; `UpdateBar::crash(notice.as_ref())` shows it first in the bar, and `CrashNotice::reopen(hook)` lets Reopen open the app's saved workspace.

Under a watching launcher the restart is an exit with the launcher's restart code, and the launcher starts the current release. Without one, on Unix the restart replaces the process, so its pid, parent and arguments stay.
