# ve_release

Releases of a native app: what its own updater trusts and installs. No egui: a command line tool or a test uses it as the app does.

- `manifest` (CHR-47): the signed release manifest of a channel (`stable`, `beta`) and its check. The app embeds two minisign public keys, the release key and an offline backup; a manifest signed by either is accepted for the app's channel, with a serial no lower than seen before and a payload no larger than allowed. `PayloadCheck` then holds a download to the manifest's size and SHA-256.
