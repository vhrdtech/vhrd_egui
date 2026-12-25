# ve_release_cli_fixture

Test-only crate for `ve-release sign` and `ve-release web-publish`. It builds four binaries:

- `fake-gh`: the `gh` subcommands `ve-release sign` runs, on a release host kept in the folder `FAKE_GH_DIR`:
  `releases/TAG/release.json` (`isDraft`, `isPrerelease`, `latest`) and `releases/TAG/assets/`. Every call is
  appended to `calls.log`. `gh attestation verify` fails for each file name listed in `bad-attestations`, and
  with `--source-digest` for a name that a line `NAME COMMIT` in `built-from` gives another commit. `gh release
  view` lists each asset's SHA-256 as its `digest`, `null` for a name in `no-digests`. `gh release download` writes a
  file in two halves. In between it waits until as many downloads have started as `together` says. Then it fails for a
  name in `bad-downloads`, and waits for the file `go` for a name in `held-downloads`. How many run at the same time
  is in `running.log`.
- `fake-keepassxc`: `keepassxc-cli attachment-export` on a text file: the password, the entry, the attachment's name,
  each on a line, then the key.
- `pass-bytes`: passes so many bytes and ends, for a line that breaks in the middle of a file.
- `sign-under-test`: the `ve-release` command itself, from the `ve_release_cli` library.

`tests/it/` makes throwaway encrypted minisign keys in scratch folders, writes drafts as the release workflow does,
and runs `sign-under-test --gh fake-gh` as a script does, the passphrase piped on stdin. `typed.rs`
runs it in a pty as the owner does: passwords, a wrong one, the answer to the question. Each signature is
checked with ve_release's own check, as the app checks it, and with stock `minisign -Vm` where it is on PATH. With
`MINISIGN_REQUIRED` set, as `.github/workflows/release-sign.yml` sets it, a missing minisign fails them. The
drift tests hold the fake to the real `gh` where that is on PATH: every flag `ve-release sign` passes is in `gh --help`,
and `gh` on a stand-in for GitHub behind a Unix socket lists digests, writes a download as it comes, and fails with half
a file left when the connection is cut. The kept downloads go to a scratch cache folder (`XDG_CACHE_HOME`).

`site.rs` makes a scratch site for `web.rs`: a folder behind the real sshd, `rrsync` and rsync, with throwaway keys and the
upload user's rules of a real server. ssh starts that sshd itself and talks to it through a pipe, so no port is
opened. The pipe can break in the middle of a file. Without `sshd`, `rrsync`, `rsync` or one of ssh's own programs these tests say
that they are skipped; with `SITE_REQUIRED` set, as `.github/workflows/release-sign.yml` sets it, they fail.
