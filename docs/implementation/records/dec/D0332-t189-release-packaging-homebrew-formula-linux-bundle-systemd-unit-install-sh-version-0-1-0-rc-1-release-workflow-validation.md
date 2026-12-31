---
id: "D332"
type: "dec"
title: "T189 (ORD-185) release packaging: workspace version 0.1.0-rc.1 (codex --version agrees, codex-secrets moved to version.workspace), CHANGELOG entry; packaging/homebrew/codex.rb (tap tmaone/homebrew-codex, prebuilt macOS arm64/Intel tarball, sha256 pinned from the release build by pin-sha256.sh, test do -> codex --version, brew style clean); packaging/linux/codex-daemon.service (systemd user unit, the ORD-172 name) placed by install.sh; install.sh reviewed for both OS legs, sha256 verified, CODEX_RELEASE_BASE/CODEX_SOURCE_BASE/CODEX_TARGET/CODEX_NO_UNIT, Linux unit placement; packaging/tests/{install_local,audit_formula}.sh; release.yml validated and documented for v0.1.0-rc.1; benches/RELEASE.md cold start re-measured (51.3 ms median)"
status: "agreed"
defined_in: "29.1 binaries and crates; 18.3 installation: default locations; Annex I budgets"
reason: "ORD-185 (T189) delivered; tests/RELEASE-PACKAGING-EXIT.md; release.yml unchanged (out of scope)"
refs: ["18.3", "29.1", "29.2", "Annex I"]
---

ORD-185 delivered; `tests/RELEASE-PACKAGING-EXIT.md` is the acceptance record and
`docs/implementation/plans/RELEASE-PACKAGING-RESULTS.md` the account.

- **Version `0.1.0-rc.1`.** Root `Cargo.toml` `[workspace.package] version`; every crate inherits
  it (`version.workspace = true`), including `codex-secrets`, which carried its own `0.1.0` — a
  second version string in the tree contradicting "one version"; it now inherits too. Path
  dependency versions follow, `Cargo.lock` re-resolves, `codex --version` prints
  `codex 0.1.0-rc.1`, and the release workflow's gate (`grep -m1 '^version = "' Cargo.toml`)
  reads the same string.
- **Homebrew** — `packaging/homebrew/codex.rb`, tap `tmaone/homebrew-codex` (`Formula/codex.rb`).
  Installs the prebuilt tarball `codex-v<version>-<target>.tar.gz` from the release (arm64 and
  Intel), `license any_of: ["MIT", "Apache-2.0"]`, `test do` asserts `codex --version`. Both
  `sha256` lines are the all-zero placeholder until the tag exists; `packaging/homebrew/pin-sha256.sh
  <dist>` reads the release `.sha256` files and rewrites them (validating 64-hex). A placeholder
  digest means the formula cannot install an unpinned binary.
- **Linux unit** — `packaging/linux/codex-daemon.service` is the systemd **user** unit the ORD-172
  naming and `codex daemon unit --print --manager systemd` define: `ExecStart=%h/.local/bin/codex
  daemon run`, `CODEX_STATE_DIR=%h/.local/state/codex`, `CODEX_SOCKET=%t/codex/daemon.sock`,
  `WantedBy=default.target`. It is **not** in the release tarball: `.github/workflows/release.yml`
  is outside ORD-185's writable scope, so its `Package` step copies only the binary, `README.md`
  and the two licences. `install.sh` takes the unit from the tarball when a future workflow change
  puts it there, else fetches it from `packaging/linux/` at the same tag.
- **install.sh** — POSIX sh, both legs (macOS arm64/x86_64, Linux x86_64/aarch64), digest
  verification required (a missing `.sha256` is a refusal, not a warning), install to
  `${CODEX_INSTALL_DIR:-$HOME/.local/bin}`, Linux unit placement + the `systemctl --user` line.
  New env overrides for offline/mirror installs and tests: `CODEX_RELEASE_BASE`,
  `CODEX_SOURCE_BASE`, `CODEX_TARGET`, `CODEX_NO_UNIT`.
- **Tests** — `packaging/tests/install_local.sh` drives `install.sh` from locally staged
  release-shaped tarballs over `file://` bases: host target; Linux x86_64 through a fake `uname`
  (target, unit fetch, enable line); unit-from-tarball; a tampered digest refused with nothing
  installed. `packaging/tests/audit_formula.sh`: `ruby -c`, `brew style`, the offline part of
  `brew audit --strict`, a `pin-sha256.sh` round trip, the `test do` assertion against the built
  binary, and the unit's structure (no `systemd-analyze` on macOS).
- **The release workflow** is validated, not changed: YAML loads (3 jobs: `gates`, `build`,
  `release`), 4 targets, `gates` = fmt + clippy + tests + `--version` against `Cargo.toml` +
  Annex I cold-start bench on `ubuntu-24.04`; the tag-time path is documented in the results doc.
  No tag is pushed from this order.
- **Docs** — README Install section (Homebrew, `install.sh`, source), status badge/line,
  `docs/README.md` Releases pointer, `CHANGELOG.md` `0.1.0-rc.1`, `packaging/README.md`,
  `benches/RELEASE.md` re-measured (cold start 51.3 ms median, `--version` 12.0 ms).
- **Carried:** (1) `brew audit --strict` cannot run on a standalone formula on this host (`brew
  audit [path ...]` is disabled; auditing by name needs the formula inside a tap with a published
  release) — `brew style` + the structural checks stand in until the tap exists; (2) the formula's
  digests stay placeholders until the release build runs (`pin-sha256.sh`); (3) the tarball does
  not carry the systemd unit (release.yml out of scope) — install.sh fetches it; (4) `site/` is
  out of scope and carries no version string, only the "pre-alpha" eyebrow; (5) Linux release
  assets and the Linux cold-start number come from the CI runners on the tag.
