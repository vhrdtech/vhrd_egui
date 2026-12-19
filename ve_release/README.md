# ve_release

Releases of a native app: what its own updater trusts and installs. No egui: a command line tool or a test uses it as the app does.

- `manifest` (CHR-47): the signed release manifest of a channel (`stable`, `beta`) and its check. The app embeds two minisign public keys: the release key and an offline backup. A manifest signed by either passes when it is for this app and its channel, its serial is no lower than seen before, and its payload fits the app's limit. `PayloadCheck` then holds a download to the manifest's size and SHA-256.
- `unpack` (CHR-48): a release archive (tar.gz, zip) into an empty folder. Only regular files and folders below it: no absolute paths, `..`, links, devices or case clashes; caps on the entry count, total bytes, path length and depth.
