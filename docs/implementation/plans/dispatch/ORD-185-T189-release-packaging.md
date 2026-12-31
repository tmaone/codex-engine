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

## RESULT
