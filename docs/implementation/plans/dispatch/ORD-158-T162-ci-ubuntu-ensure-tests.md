# ORD-158 — T162: CI ubuntu leg — platform-aware ensure-chain acceptance tests

status: queued · milestone: fix (CI hygiene) · refs: ci runs since `6d0f459` (M6.5); tests
`crates/codex-cli/tests/{m65_cli.rs:208, m67_cli.rs:206, m75_cli.rs:127}`; no spec change

## Goal
Main is red on the GitHub **ubuntu-24.04** leg since M6.5 (last green `6eb2c4ae`; every run since
fails Test on ubuntu, macos-latest passes). Three acceptance tests hardcode the macOS ensure
chain (`brew` / `nix`):

- `m65_cli.rs` `missing_jq_becomes_an_ensure_step` — asserts `ensure.tool == "brew"`, argv
  `["install", "jq"]`, preview `["install", "-n", "jq"]` (L206–212)
- `m67_cli.rs` `ext_enable_data_installs_mlr_and_grounds_it_from_the_man_page` (L206)
- `m75_cli.rs` `first_sql_query_installs_the_dev_db_default_set` — asserts `manager == "nix"`,
  argv `["profile", "install", "nixpkgs#sqlite3"]` (L120–132)

Make them platform-aware without weakening what they prove: the ensure step is present, names
the manager chosen for the host, carries that manager's argv and preview, and is not
compensable.

## Scope (allowed paths)
`crates/codex-cli/tests/m65_cli.rs`, `m67_cli.rs`, `m75_cli.rs` (and any helper module they
share), plus a test-gated seam in `codex-intent` / `codex-toolchain` / `codex-dev` only if the
ensure manager choice cannot be made deterministic from the test's PATH. No production behaviour
change on macOS. No `unsafe`; no literal secret-shaped strings.

## What to do
1. Read the three tests and the ensure-chain manager selection (`codex-intent/src/capability.rs`
   or wherever the manager is chosen). On macOS with a `brew` stub on PATH it picks brew and
   with a `nix` stub picks nix; on ubuntu the manager list differs (apt/dnf/pacman/apk/nix) and
   no `brew` stub exists.
2. Make each test put stubs for **its platform's** candidate managers on PATH (macOS: brew + nix;
   Linux: nix + the apt/dnf/pacman/apk detection the code reads) and assert against the manager
   the code actually selects — deriving the expected argv from the manager name (brew: `install
   [-n] jq`; nix: `profile install nixpkgs#jq` + preview; apt: `install …` / `-s`). Keep the
   macOS expectations exactly as today (cfg or branch on `target_os`), and assert the same
   properties on Linux. If the manager detection reads a file or env, prefer injecting it over
   PATH probing.
3. If a test relies on a specific macOS-only path (e.g. `brew` present), make the fixture
   platform-neutral instead of skipping: the property is "a missing tool becomes an ensure step
   naming the host's manager", not "brew".
4. Grep the test tree for other unconditional `brew`/`nix` manager assertions introduced in
   M6.5/M6.7/M7.5/M5/M9.0 and fix the same class.

## Acceptance
1. On macOS (local): `cargo test --workspace --no-fail-fast` green; the three tests still assert
   the brew/nix expectations of today.
2. **CI ubuntu leg green** after push: `gh run list -L 1` conclusion `success` (or the ubuntu
   job's Test step passing). Report the run id in `## RESULT`.
3. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` clean.
4. No behaviour change on macOS (`git diff` touches tests, plus at most a test-gated seam).

Executor: **development** session (sequential, `main`). Deliverable: `## ACK` / `## RESULT` in
this order; commit + push `main`; keep it one small commit.

## ACK
