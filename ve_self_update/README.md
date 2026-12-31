# ve_self_update

The background updater of a native app that installs itself (CHR-51), and the source of `ve_update::UpdateBar` for it.

- `SelfManaged::start` runs the updater on a thread of its own. The UI reads the last `View` and sends commands without waiting; no network, a slow link or a hanging server never delays the start or blocks a frame, and dropping the updater never waits for it.
- Checks `start_delay` after the start, then every `check_interval` (24 h), and when a person asks: one request for the channel's signed manifest and its signature, nothing else.
- The manifest passes `ve_release::manifest::check`; the serial per channel is kept in `ROOT/updates.json`, so a replayed older manifest is refused, across restarts too.
- A manifest may carry a few texts for the app: `Config::attached` gets those of each manifest a check accepted, also when there is no newer release, without another request.
- `Mode::Download` downloads and installs a newer release at once, `Mode::Notify` on a click, `Mode::Off` never. The download is held to the manifest's size and SHA-256, unpacked into a new release folder and switched to on trial; the bar then offers Restart. Nothing of a failed check or download changes what runs.
- A download that broke off or was stopped goes on where it was: it checks the kept bytes again and asks only for the rest. After a network error it tries again by itself, `retries_max` times.
- A person's switch takes effect at once, also during a download. One to an older release holds, across restarts: the updater downloads and offers newer releases, and installs one only after a switch or Follow updates.
- `Config::keys` is `None` in an app built without its release keys: it never checks, Check for updates says why, and the kept releases still switch.
- `detect` tells a managed install by the program's path; a development build or a distribution's package gets a bar with its version only.

HTTPS goes through rustls (ring, the Mozilla roots compiled in). Plain HTTP is accepted only to the own machine, for tests and local mirrors.
