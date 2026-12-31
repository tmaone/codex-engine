# Release packaging — results (T189 / ORD-185)

**Status:** closed · **Order:** ORD-185 (T189) · **Record:** D332 · **Exit:**
`tests/RELEASE-PACKAGING-EXIT.md` · **Version:** `0.1.0-rc.1`

## What landed

| Piece | Where | Note |
|---|---|---|
| Version `0.1.0-rc.1` | `Cargo.toml`, `crates/*/Cargo.toml`, `Cargo.lock` | `[workspace.package] version`; every crate inherits it; **`codex-secrets` was on its own `0.1.0`** — a second version string, moved to `version.workspace = true`; path-dependency versions follow; `codex --version` → `codex 0.1.0-rc.1` |
| Changelog entry | `CHANGELOG.md` | `## [0.1.0-rc.1] — 2026-12-31 — first release candidate (T189, ORD-185)` at the top (newest-first), Added/Changed |
| Homebrew formula | `packaging/homebrew/codex.rb` | tap `tmaone/homebrew-codex` (`Formula/codex.rb`), prebuilt macOS arm64 + Intel tarballs, `license any_of: ["MIT", "Apache-2.0"]`, `test do` → `codex --version`; `# typed: strict` + `# frozen_string_literal: true` (Homebrew's rubocop requires both) |
| Digest pinning | `packaging/homebrew/pin-sha256.sh` | reads the release `.sha256` assets, validates 64-hex, rewrites `on_arm` / `on_intel`; the formula ships the all-zero placeholder until pinned |
| Linux unit | `packaging/linux/codex-daemon.service` | systemd **user** unit, the ORD-172 name; `ExecStart=%h/.local/bin/codex daemon run`, `CODEX_STATE_DIR`, `CODEX_SOCKET=%t/codex/daemon.sock`, `WantedBy=default.target` — the same shape `codex daemon unit --print --manager systemd` renders |
| `install.sh` | repo root | both legs (macOS arm64/x86_64, Linux x86_64/aarch64); missing `.sha256` is a refusal; installs to `${CODEX_INSTALL_DIR:-$HOME/.local/bin}`; on Linux places the unit in `${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/` and prints the `systemctl --user` line; `CODEX_RELEASE_BASE` / `CODEX_SOURCE_BASE` / `CODEX_TARGET` / `CODEX_NO_UNIT` |
| Packaging tests | `packaging/tests/install_local.sh`, `packaging/tests/audit_formula.sh` | 4 install legs (host, Linux via fake `uname`, unit-from-tarball, tampered digest) and 7 formula/unit checks |
| Packaging guide | `packaging/README.md` | assets, tap, unit, checklist, how to run the checks |
| README | `README.md` | Install section (Homebrew, `install.sh`, source), status badge `0.1.0-rc.1`, status line; the empty Quick start heading removed |
| Docs pointer | `docs/README.md` | a Releases section pointing at `packaging/`, `RELEASING.md`, `CHANGELOG.md` |
| Cold start | `benches/RELEASE.md` | re-measured on the release-candidate binary: `codex get env.PATH` **51.3 ms** median (was 58.7), `--version` 12.0 ms, budget PASS |

## Decisions taken in this pass

- **`0.1.0-rc.1` rather than `0.1.0`.** The tree is pre-alpha with the M9 network just closed and
  M3.5 part 2 (GPU model work) still open; an RC lets the tag and the Homebrew tap be exercised
  without claiming the release is final. One string everywhere: `Cargo.toml`, `codex --version`,
  formula `version`, README badge/status, `docs/README.md`, the CHANGELOG heading.
- **The formula never ships an unpinned digest.** Because no `v0.1.0-rc.1` asset exists yet, the
  two `sha256` lines are 64 zeros with `# pinned by pin-sha256.sh` beside them (brew's
  `FormulaAudit/Checksum` requires a 64-hex lowercase digest, so a prose placeholder fails
  `brew style`): a zero digest can never match a tarball, so the formula cannot install by
  accident before the pin step. `pin-sha256.sh` is the one step that turns the draft release's
  `.sha256` files into the formula.
- **`install.sh` gets a local/mirror base.** `CODEX_RELEASE_BASE` (and `CODEX_SOURCE_BASE` for the
  unit) make installs work from a `file://` directory or a mirror, and are what make the end-to-end
  test possible without a published release or network. `CODEX_TARGET` allows installing another
  target's tarball; `CODEX_NO_UNIT=1` skips the unit on Linux.
- **The unit is placed by `install.sh`, not carried in the tarball.** `release.yml` is outside the
  order's scope, so its `Package` step was not touched; `install.sh` looks for the unit inside the
  tarball first (so a later workflow change is picked up with no script change) and falls back to
  `packaging/linux/` at the tag.
- **The release workflow is validated, not edited.** YAML loads (3 jobs, 9/6/2 steps, 4 targets),
  and the tag-time path is documented step by step in the exit doc. No tag was created.
- **Verification by script, not by hand.** `shellcheck` is clean on all four shell files; the two
  packaging scripts are the record for acceptance rows 2 and 3; `brew style` passes (rubocop +
  `FormulaAudit` cops).

## Carried

- **`brew audit --strict` by name** needs the formula inside the tap with a published release
  (`brew audit [path ...]` is disabled on this brew version). Until the researcher creates
  `tmaone/homebrew-codex` and publishes `v0.1.0-rc.1`: `brew style` + `audit_formula.sh`.
- **The formula's digests are placeholders** until `pin-sha256.sh <dist>` runs on the release's
  artifacts.
- **The tarball lacks the systemd unit** (release.yml out of scope); `install.sh` fetches it. A
  one-line `cp packaging/linux/codex-daemon.service` in the `Package` step would fold it in.
- **`site/`** is out of scope and carries no version string (only the `pre-alpha` eyebrow); nothing
  was changed there.
- **Linux numbers** (cold start under CI, the two Linux tarballs) come from the tag's runners.
- **Push:** committed on `main`; not pushed (the development-session protocol leaves the push to the
  researcher), though the order text says `commit + push main` — see the ORD-185 RESULT.
- **`RELEASING.md`** (out of scope) does not yet mention `packaging/homebrew/pin-sha256.sh` or the
  tap push; `packaging/README.md` carries the checklist in the meantime.
- **Flaky PTY test (pre-existing):** `tui_wiring_a::pty_tui_session_is_listed_while_running_and_sigkill_leaves_a_readable_prefix`
  failed once under full-suite load (typed line not yet in the journal when the child is killed),
  then passed 3/3 in isolation; it belongs to the TUI wiring suite, not to packaging.

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1263 passed / 0 failed**, `codex --version` →
`0.1.0-rc.1`, `packaging/homebrew/codex.rb` + `packaging/linux/codex-daemon.service` + the
packaging tests present, exit doc rows 1–5 PASS (no tag pushed). Commit `c857ea2`. Closed; next is
ORD-186 (M3.5 part 2a — the eval harnesses).
