# ve_release

Releases of a native app: what its own updater trusts and installs. No egui: a command line tool or a test uses it as the app does.

- `manifest` (CHR-47): the signed release manifest of a channel (`stable`, `beta`) and its check. The app embeds two minisign public keys: the release key and an offline backup. An app may embed a third key for a `nightly` channel, which counts for that channel alone; the backup key counts on every channel, the release key never on nightly. A nightly dated more than two days ahead is refused. A manifest signed by a key of the channel asked for passes when it is for this app and its channel, its serial is no lower than seen before, and its payload fits the app's limit. `PayloadCheck` then holds a download to the manifest's size and SHA-256.
- `unpack` (CHR-48): a release archive (tar.gz, zip) into an empty folder. Only regular files and folders below it: no absolute paths, `..`, links, devices or case clashes; caps on the entry count, total bytes, path length and depth.
- `layout` (CHR-48): the kept release folders, each written once, and `state.toml`, which names the current, good and trial release; add from an archive, a folder or a local build, switch, and prune to `keep_releases`.
- `trial` (CHR-48): a new release runs on trial until it marks itself good; after 2 starts without that, or a failed self-check, the next start runs the last good release and the reason is shown once.
- `install` (CHR-48, Linux): the launcher in `~/.local/bin`, the desktop entry with an absolute `Exec=`, the icon; for a downloaded release or a local build (`just install`). `uninstall` removes them and the releases, and keeps settings and data.
