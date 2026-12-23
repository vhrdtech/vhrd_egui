# ve_release_cli_fixture

Test-only crate for `ve-release sign`. It builds three binaries:

- `fake-gh`: the `gh` subcommands `ve-release sign` runs, on a release host kept in the folder `FAKE_GH_DIR`:
  `releases/TAG/release.json` (`isDraft`, `isPrerelease`, `latest`) and `releases/TAG/assets/`. Every call is
  appended to `calls.log`. `gh attestation verify` fails for each file name listed in `bad-attestations`.
- `fake-keepassxc`: `keepassxc-cli attachment-export` on a text file: the password, the entry, the attachment's name,
  each on a line, then the key.
- `sign-under-test`: the `ve-release` command itself, from the `ve_release_cli` library.

`tests/it/` makes throwaway encrypted minisign keys in scratch folders, writes drafts as the release workflow does,
and runs `sign-under-test --gh fake-gh` as a script does, the passphrase piped on stdin. `typed.rs`
runs it in a pty as the owner does: passwords, a wrong one, the answer to the question. Each signature is
checked with ve_release's own check, as the app checks it, and with stock `minisign -Vm` where it is on PATH. With `MINISIGN_REQUIRED` set, as `.github/workflows/release-sign.yml` sets it, a missing minisign fails them. A
drift test holds every flag `ve-release sign` passes to `gh` against the real `gh --help` where `gh` is on PATH.
