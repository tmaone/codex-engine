# RELEASE-PACKAGING-EXIT — ORD-185 (T189): the first tagged release candidate

Date: 2026-12-31 · Order: ORD-185 (T189) · Record: D332 ·
Results: `docs/implementation/plans/RELEASE-PACKAGING-RESULTS.md` ·
Version: `0.1.0-rc.1` · Host: macOS 27.3.1 arm64 (Apple M1), `rustc 1.101.0`, brew + ruby 2.6.10 +
shellcheck available, `actionlint` / `systemd-analyze` / `yamllint` not installed.

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | `codex --version` reports the chosen release-candidate version; `Cargo.toml` agrees; CHANGELOG has the entry | **PASS** | `./target/release/codex --version` → `codex 0.1.0-rc.1`; `grep -m1 '^version = "' Cargo.toml` → `version = "0.1.0-rc.1"` (the same line the release gate reads); every crate inherits it (`version.workspace = true`, `codex-secrets` moved from its own `0.1.0`); `crates/*/Cargo.toml` path-dep versions follow; `CHANGELOG.md` § `[0.1.0-rc.1] — 2026-12-31`. The existing CLI test `cli.rs` asserts `codex --version` == `codex {CARGO_PKG_VERSION}` and passes. |
| 2 | `packaging/homebrew/codex.rb` passes `ruby -c` and `brew audit --strict` (or the closest available check) and `test do` runs `codex --version`; the README Install section names the tap and the command | **PASS with the recorded limit** | `ruby -c packaging/homebrew/codex.rb` → `Syntax OK`; `brew style packaging/homebrew/codex.rb` clean (Homebrew's rubocop, incl. the `FormulaAudit` cops); `sh packaging/tests/audit_formula.sh` → 7/7 (`ruby -c`; version == Cargo.toml; two release urls + two 64-hex sha256 + desc + homepage + licence + `test do` running `--version`; `brew style`; `pin-sha256.sh` round trip replaces the placeholders with 64-hex digests and the file stays valid Ruby; `test do` simulated: `codex --version` reports `0.1.0-rc.1` == the pinned version). **Limit:** `brew audit --strict --formula packaging/homebrew/codex.rb` → `Error: Calling brew audit [path ...] is disabled. Use brew audit [name ...] instead.` — auditing by name needs the formula inside a tap (`tmaone/homebrew-codex`, the researcher's push) *and* a published `v0.1.0-rc.1` asset to fetch; both precede this order. The `sha256` lines are the all-zero placeholder until `packaging/homebrew/pin-sha256.sh <dist>` pins the release `.sha256` files (the formula deliberately cannot install before that). README § Install: `brew tap tmaone/codex` / `brew install codex` / `brew install tmaone/codex/codex`. |
| 3 | The Linux bundle contents are listed and `install.sh` installs from a local tarball in a temp prefix (tested); the systemd unit is present and syntactically valid | **PASS** (unit delivered by `install.sh`; `systemd-analyze` unavailable on macOS) | Bundle listed in § "The Linux bundle" below. `sh packaging/tests/install_local.sh` → 4/4: host target `aarch64-apple-darwin` installed into a temp prefix (`codex 0.1.0-rc.1`); Linux `x86_64-unknown-linux-gnu` through a fake `uname` — tarball verified, binary installed, unit placed at `$XDG_CONFIG_HOME/systemd/user/codex-daemon.service`, `systemctl --user enable --now codex-daemon.service` printed; unit read from the tarball when present; tampered digest → `sha256 mismatch`, nothing installed. Unit file: `packaging/linux/codex-daemon.service` — `[Unit]`/`[Service]`/`[Install]`, `ExecStart=%h/.local/bin/codex daemon run`, `Environment=CODEX_STATE_DIR=%h/.local/state/codex`, `Environment=CODEX_SOCKET=%t/codex/daemon.sock`, `WantedBy=default.target`; `audit_formula.sh` check 7 asserts the sections/keys and no CRLF; `systemd-analyze verify` is not installed on macOS (recorded, not skipped silently). |
| 4 | The release workflow validates (YAML load; no startup failure on the next push) and its steps are documented for the `v0.1.0-rc.1` tag; no tag is pushed | **PASS** | `ruby yaml_check.rb .github/workflows/release.yml` loads it: triggers `push.tags=[v*]` + `workflow_dispatch`; jobs `gates` (9 steps), `build` (6 steps, matrix of 4 targets), `release` (2 steps, `needs [gates, build]`, `if startsWith(github.ref, 'refs/tags/v')`). The file is unchanged by this order (out of scope) — the last change was `7ba44d0`. Tag-time path documented in § "What the `v0.1.0-rc.1` tag runs". No tag was created or pushed. |
| 5 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0332; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher)** | See § "Suite state". Record `D0332…md` present; `## ACK`/`## RESULT` filled in ORD-185. **Push:** this development session does not push (the session protocol reserves the push for the researcher, as in ORD-183/184); the order's acceptance line asks for `commit + push main` — flagged in the RESULT for the researcher to push. |

## The Linux bundle

What the release workflow packs into `codex-v0.1.0-rc.1-<target>.tar.gz` today
(`.github/workflows/release.yml`, `Package` step — untouched by this order):

| entry | source |
|---|---|
| `codex-v0.1.0-rc.1-<target>/codex` | `target/<target>/release/codex` (`cargo build --release --locked -p codex-cli`) |
| `codex-v0.1.0-rc.1-<target>/README.md` | repo `README.md` at the tag |
| `codex-v0.1.0-rc.1-<target>/LICENSE-MIT` | repo `LICENSE-MIT` |
| `codex-v0.1.0-rc.1-<target>/LICENSE-APACHE` | repo `LICENSE-APACHE` |
| `codex-v0.1.0-rc.1-<target>.tar.gz.sha256` | beside the tarball (asset, not inside) |
| `codex-daemon.service` | **not in the tarball** — `release.yml` is out of scope; `install.sh` installs `packaging/linux/codex-daemon.service` from the tag (or from the tarball if a later order adds it there) |

Targets: `x86_64-unknown-linux-gnu` (`ubuntu-24.04`), `aarch64-unknown-linux-gnu`
(`ubuntu-24.04-arm`), `aarch64-apple-darwin`, `x86_64-apple-darwin` (`macos-latest`).

## What the `v0.1.0-rc.1` tag runs

1. **`gates`** (`ubuntu-24.04`): checkout → Rust 1.101.0 (rustfmt, clippy) → cache → `cargo fmt
   --all -- --check` → `cargo clippy --workspace --all-targets -- -D warnings` → `cargo test
   --workspace --no-fail-fast` → `cargo build --release --locked -p codex-cli` → `codex --version`
   must equal the `Cargo.toml` version (`0.1.0-rc.1`) → `python3 benches/startup_bench.py --bin
   target/release/codex --runs 20 --label linux-x86_64-ci` (Annex I ≤ 80 ms; the Linux leg of the
   cold-start budget).
2. **`build`** (4 jobs, `fail-fast: false`): `cargo build --release --locked -p codex-cli --target
   <target>`, then `Package` (tarball + `.sha256` as listed above) and `upload-artifact` per target.
3. **`release`** (`needs [gates, build]`, tags only): downloads all artifacts merged into `dist/`,
   then `softprops/action-gh-release@v3` with `draft: true`, `generate_release_notes: true`,
   `files: dist/*` → a **draft** GitHub Release carrying the 4 tarballs + 4 digests.
4. After the draft exists: `sh packaging/homebrew/pin-sha256.sh <dist>` pins the two macOS digests
   into `packaging/homebrew/codex.rb`, the formula is copied to `tmaone/homebrew-codex`
   (`Formula/codex.rb`), the notes are edited, the release is published, then
   `brew audit --strict --formula codex` in that tap.

`workflow_dispatch` runs `build` + `release`'s artifact steps only (the `release` job is guarded by
`startsWith(github.ref, 'refs/tags/v')`), leaving artifacts on the run with no release.

## Suite state

- `cargo test --workspace --no-fail-fast`: **1263 passed, 0 failed, 1 ignored** (the M9 bench),
  unchanged by this order (version-only manifest edits, docs and packaging files add no tests).
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `python3 tools/docs/build.py` clean (only the pre-existing `Q01` note in `check.py`).
- `shellcheck -s sh install.sh packaging/tests/install_local.sh packaging/tests/audit_formula.sh
  packaging/homebrew/pin-sha256.sh` → no findings.
- `benches/RELEASE.md` re-measured on the release binary: `codex get env.PATH` median **51.3 ms**
  (Annex I ≤ 80 ms, PASS), `--version` 12.0 ms.
- **One pre-existing flake seen under full-suite load (not caused by this order):**
  `tui_wiring_a::pty_tui_session_is_listed_while_running_and_sigkill_leaves_a_readable_prefix` —
  the PTY child is SIGKILLed before its typed line reaches the journal, so `records` is `[]`; the
  test passes 3/3 in isolation (`cargo test -p codex-cli --test tui_wiring_a`) and the full suite
  was re-run to confirm green (see the results doc, Carried).
