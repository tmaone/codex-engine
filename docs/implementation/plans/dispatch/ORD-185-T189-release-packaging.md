# ORD-185 — T189: Release packaging — the Homebrew formula, the Linux bundle, the first tagged release candidate

status: queued · milestone: release (Ring 1–4 packaging) · refs: `benches/RELEASE.md`; `.github/workflows/release.yml` (valid again after `7ba44d0`); `install.sh`; §29 (implementation notes), Annex I (budgets)

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests. Old spellings survive only as hidden compatibility aliases and must not
appear in new text.

## Goal

Make the first tagged release possible and verify it end to end:

1. **Version.** Move the workspace from `0.0.1` to the first release-candidate version (`0.1.0-rc.1`
   or `0.1.0` — one version across `Cargo.toml`, `codex --version`, the site badge and README if
   they carry it), a `CHANGELOG.md` entry for it, and `docs/README.md` / README status lines.
2. **Homebrew formula.** `packaging/homebrew/codex.rb` (or the tap layout documented in
   `packaging/README.md`): installs the prebuilt macOS arm64 binary from the GitHub release
   tarball, `sha256` pinned by the release build, `test do` runs `codex --version`; the tap repo
   name and the `brew install` command documented in README (Install section).
3. **Linux bundle.** The release tarball carries the binary, a systemd user unit
   (`packaging/linux/codex-daemon.service`, the name from ORD-172), a `LICENSE`/`README`, and the
   `install.sh` installs it (verify sha256, place the binary, mention the unit). `install.sh` is
   reviewed for both OS legs (macOS arm64/x86_64, Linux x86_64/aarch64).
4. **The release workflow dry-run.** Validate `.github/workflows/release.yml` (YAML + actionlint
   or a manual read), and describe exactly what a `v0.1.0-rc.1` tag runs: the gates job
   (fmt/clippy/tests + the cold-start budget on both legs), the 4-target build, the draft release
   with checksums. The researcher pushes the tag — the order must not push a tag itself.
5. **Docs.** README Install section (Homebrew, `install.sh`, from-source), `docs/README.md`
   release pointer, `benches/RELEASE.md` updated with the release-candidate numbers if any change.

## Scope (allowed paths)

`packaging/**` (new), `install.sh`, `Cargo.toml` / `crates/*/Cargo.toml` (version only),
`CHANGELOG.md`, `README.md`, `docs/README.md`, `benches/RELEASE.md`,
`docs/implementation/plans/RELEASE-PACKAGING-RESULTS.md`, record `D0332`, `tests/RELEASE-PACKAGING-EXIT.md`,
`docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. `codex --version` reports the chosen release-candidate version; `Cargo.toml` agrees; CHANGELOG
   has the entry.
2. `packaging/homebrew/codex.rb` passes `ruby -c` and `brew audit --strict` (or the closest
   available check on this host) and its `test do` block runs `codex --version`; the README
   Install section names the tap and the command.
3. The Linux bundle contents are listed and `install.sh` installs from a local tarball in a temp
   prefix (tested); the systemd unit is present and syntactically valid (`systemd-analyze verify`
   if available, else a recorded check).
4. The release workflow validates (YAML load; no startup failure on the next push) and its
   steps are documented for the `v0.1.0-rc.1` tag; no tag is pushed by the order.
5. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0332; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-185 (T189) taken: one version `0.1.0-rc.1` across the workspace (CHANGELOG entry,
README/docs status), `packaging/homebrew/codex.rb` + `pin-sha256.sh` (tap `tmaone/homebrew-codex`),
`packaging/linux/codex-daemon.service` + the Linux leg of `install.sh`, `release.yml` validated and
documented (not edited — out of scope), README Install section, `benches/RELEASE.md` re-measured.
No tag is pushed.

## RESULT

RESULT — ORD-185 (T189) closed; release candidate **`0.1.0-rc.1`**; record D332; exit
`tests/RELEASE-PACKAGING-EXIT.md` (5/5 rows PASS, row 2 with the recorded `brew audit` limit);
results `docs/implementation/plans/RELEASE-PACKAGING-RESULTS.md`.

- **Version.** `0.1.0-rc.1` in `Cargo.toml` `[workspace.package]`, inherited by every crate (the
  `codex-secrets` crate had its own `0.1.0` — now `version.workspace = true`), path-dependency
  versions and `Cargo.lock` follow; `codex --version` → `codex 0.1.0-rc.1`; `CHANGELOG.md`
  `[0.1.0-rc.1] — 2026-12-31`; README badge/status line + Install section; `docs/README.md`
  Releases pointer. `site/` carries no version string and is out of scope (unchanged).
- **Homebrew.** `packaging/homebrew/codex.rb` (tap `tmaone/homebrew-codex`, `Formula/codex.rb`):
  prebuilt macOS arm64/Intel tarball URLs `codex-v#{version}-<target>.tar.gz`, `license any_of:
  ["MIT", "Apache-2.0"]`, `test do` asserts `codex --version`. `ruby -c` OK, `brew style` clean
  (with `# typed: strict` + frozen-string literal), `audit_formula.sh` 7/7 (structure, pin round
  trip, `test do` simulation, unit checks). `brew audit --strict --formula <path>` is disabled on
  this brew ("Use brew audit [name ...]"), which needs the tap + a published asset — recorded.
  Digests are the all-zero placeholder until `packaging/homebrew/pin-sha256.sh <dist>` pins the
  release `.sha256` files.
- **Linux bundle + `install.sh`.** Bundle = `codex-v0.1.0-rc.1-<target>/{codex,README.md,
  LICENSE-MIT,LICENSE-APACHE}` + the `.sha256` asset; the systemd **user** unit
  (`packaging/linux/codex-daemon.service`, ORD-172 name) is placed by `install.sh` (from the
  tarball if present, else from `packaging/linux/` at the tag) because `release.yml` is out of
  scope. `install.sh` reviewed for both legs: sha256 required (missing → refusal), install to
  `${CODEX_INSTALL_DIR:-$HOME/.local/bin}`, Linux unit + `systemctl --user` line, and
  `CODEX_RELEASE_BASE`/`CODEX_SOURCE_BASE`/`CODEX_TARGET`/`CODEX_NO_UNIT`. `install_local.sh` 4/4:
  host target, Linux x86_64 via fake `uname`, unit-from-tarball, tampered digest refused.
- **Release workflow.** Unchanged (out of scope); loads as YAML — `gates` (9 steps: fmt, clippy,
  tests, release build, `--version` == Cargo.toml, cold-start bench on ubuntu-24.04), `build`
  (4 targets, tarball + sha256), `release` (draft release, `needs [gates, build]`, tag-guarded).
  The `v0.1.0-rc.1` tag path is written out in the exit doc. No tag created or pushed.
- **Checks.** `shellcheck` clean on the four shell files; `cargo fmt --check`, `cargo clippy
  --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` (1263 passed,
  0 failed, 1 ignored), `python3 tools/docs/build.py` clean.
- **Not pushed.** Committed on `main`; the push is left to the researcher (development-session
  protocol), although this order's acceptance line says `commit + push main` — flagged here so the
  researcher can push and then tag `v0.1.0-rc.1`.
