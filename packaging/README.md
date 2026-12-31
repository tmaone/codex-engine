# packaging — release packaging (ORD-185, T189)

What a release carries, and where each piece is defined.

```
packaging/
  homebrew/codex.rb            the Homebrew formula (tap layout: tmaone/homebrew-codex → Formula/codex.rb)
  homebrew/pin-sha256.sh       pins the formula's macOS digests from the release build's .sha256 files
  linux/codex-daemon.service   the systemd **user** unit (name from ORD-172: codex-daemon.service)
  tests/install_local.sh       install.sh end to end from local tarballs, both OS legs, plus a tamper case
  tests/audit_formula.sh       the formula checks available without a published release
```

## The release assets (`.github/workflows/release.yml`, tag `v*`)

Each target builds `codex` with `cargo build --release --locked -p codex-cli --target <target>` and
packs the tarball **`codex-<tag>-<target>.tar.gz`** (tag `v0.1.0-rc.1` → e.g.
`codex-v0.1.0-rc.1-aarch64-apple-darwin.tar.gz`). Inside:

| entry | note |
|---|---|
| `codex-<tag>-<target>/codex` | the binary |
| `codex-<tag>-<target>/README.md` | the repository README at the tag |
| `codex-<tag>-<target>/LICENSE-MIT`, `LICENSE-APACHE` | both licence files (SPDX `MIT OR Apache-2.0`) |

Beside each tarball the workflow attaches **`codex-<tag>-<target>.tar.gz.sha256`**
(`<digest>  <file>`). Targets: `aarch64-apple-darwin`, `x86_64-apple-darwin` (both `macos-latest`),
`x86_64-unknown-linux-gnu` (`ubuntu-24.04`), `aarch64-unknown-linux-gnu` (`ubuntu-24.04-arm`).

A draft GitHub Release collects the four tarballs and their digests; the release is published by
hand after the notes are edited (`RELEASING.md`).

### The Linux unit

`packaging/linux/codex-daemon.service` is the systemd user unit — the same `[Unit]`/`[Service]`/
`[Install]` shape `codex daemon unit --print --manager systemd` renders (`ExecStart=%h/.local/bin/codex
daemon run`, `CODEX_STATE_DIR=%h/.local/state/codex`, `CODEX_SOCKET=%t/codex/daemon.sock`,
`WantedBy=default.target`). `install.sh` places it at
`${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/codex-daemon.service` and prints
`systemctl --user daemon-reload && systemctl --user enable --now codex-daemon.service`.

The unit is **not** inside the tarball today: `.github/workflows/release.yml` is outside ORD-185's
writable scope, so the `Package` step copies only the binary, README and licences. `install.sh`
takes the unit from the tarball when a future workflow change adds it there, and otherwise from
`packaging/linux/codex-daemon.service` at the same tag
(`https://raw.githubusercontent.com/tmaone/codex-engine/<tag>/packaging/linux/`), so both paths work
now and later. Installing with no network for the unit is possible with `CODEX_NO_UNIT=1`.

## Homebrew

Tap repository: **`tmaone/homebrew-codex`** — this file copied to `Formula/codex.rb` there.

```sh
brew tap tmaone/codex
brew install codex
# or, without tapping:
brew install tmaone/codex/codex
```

The formula installs the prebuilt tarball (arm64 or Intel) that the release built; it never builds
from source. `version "0.1.0-rc.1"` and both `sha256` digests are pinned from the release artifacts:

```sh
# after the release workflow has produced the draft release's assets in ./dist
sh packaging/homebrew/pin-sha256.sh dist
cp packaging/homebrew/codex.rb ../homebrew-codex/Formula/codex.rb
```

`pin-sha256.sh` reads the `.sha256` files, validates them as 64-hex digests and rewrites the
`on_arm` / `on_intel` blocks. Until the `v0.1.0-rc.1` tag exists the two digests are the literal
`PENDING_RELEASE_ASSET_*` placeholders — the formula cannot `brew install` before they are pinned,
which is deliberate (it never installs an unpinned binary).

## Checklist for a release

1. `version` bumped (root `Cargo.toml`, inherited by every crate) and `CHANGELOG.md` updated.
2. Tag pushed → the `release` workflow runs `gates` (fmt, clippy, tests, `--version` against
   `Cargo.toml`, the Annex I cold-start budget), the 4-target `build`, and the draft release.
3. `packaging/homebrew/pin-sha256.sh dist` pins the formula; copy the formula into the tap.
4. `sh packaging/tests/install_local.sh` and `sh packaging/tests/audit_formula.sh` pass.

## Tests on this host

```sh
ruby -c packaging/homebrew/codex.rb
sh packaging/homebrew/pin-sha256.sh dist            # against a staged dist/
sh packaging/tests/audit_formula.sh                 # ruby -c + formula structure + test-do simulation
sh packaging/tests/install_local.sh                 # install.sh, macOS leg + Linux leg (fake uname) + tamper
```
