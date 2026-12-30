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

T162 (ORD-158) acknowledged — development session, sequential on `main`; persona: Principal Rust
Architect (test hygiene only).

- **Goal**: make the three M6.5/M6.7/M7.5 acceptance tests that name the macOS ensure chain pass on
  the ubuntu-24.04 CI leg without weakening what they prove.
- **In scope**: `crates/codex-cli/tests/{m65_cli,m67_cli,m75_cli}.rs`, this order. No production
  behaviour change; no test-gated seam needed (the leaks were in the fixtures' PATHs and one
  host-derived assertion).
- **Out of scope**: any manager-selection change in `codex-intent` / `codex-toolchain` / `codex-dev`.

## RESULT

Cause: all three failures were the fixtures leaking the host's tools or host userland, not the
ensure chain — `ubuntu-24.04` is usrmerge (`/bin` → `/usr/bin`) and the GitHub runner image ships
`jq` and `sqlite3`, and its userland baseline is `gnu`.

- **`m65_cli.rs` `missing_jq_becomes_an_ensure_step`** — the fixture PATH was `extra_bin:/bin`; on
  ubuntu `/bin/jq` exists, so `jq` was *present* (`state = present`) and no ensure step was built.
  The PATH is now hermetic (`extra_bin` only, `brew` stub present), so `jq`/`mlr` are really absent
  and the registry's `first_present(["brew","nix","apt-get"])` picks the stub → `ensure.tool ==
  "brew"`, argv `["install","jq"]`, preview `["install","-n","jq"]`, `compensable == false`: the
  macOS expectations are unchanged and the same assertions hold on Linux.
- **`m67_cli.rs` `ext_enable_data_installs_mlr_and_grounds_it_from_the_man_page`** — asserted
  `card["baseline"] == "bsd"`; the card records `host_baseline()` (`bsd` on macOS/FreeBSD, `gnu`
  on Linux, `busybox` on musl). Now `assert_eq!(card["baseline"], codex_toolchain::host_baseline())`
  — `"bsd"` on macOS exactly as before, `"gnu"` on the ubuntu leg.
- **`m75_cli.rs` `first_sql_query_installs_the_dev_db_default_set`** — the PATH was
  `{bin}:/bin`; on ubuntu `/bin/sqlite3` exists, so `present_before` was `true` and the test failed
  at line 127 before it looked at the manager. Added `Fixture::hermetic()` (fixture bin dir only),
  used it for the before/after/first-query/second-query runs of this test, and made the nix stub's
  `chmod` absolute (`/bin/chmod`) since `chmod` is no longer on the fixture PATH. With `sqlite3`
  genuinely absent the test still proves `manager == "nix"`, argv
  `["profile","install","nixpkgs#sqlite3"]`, `present_before == false`, `present_after == true`,
  the optional set never installed, `result == "1"`, and the second query not re-ensuring.
- **Same-class grep** — the test tree has no other literal `bsd`/`gnu` baseline assertion, and the
  remaining `brew`/`nix` expectations in `m67`/`m75` are driven by stubs on the fixture PATH
  (`nix_stub`, `toolchain use darwin-arm64-brew+nix`) that passed on ubuntu already; `m5_cli` pkg
  tests use the `CODEX_DEFAULT_MANAGER` seam. Nothing else changed.

### Verification (macOS, local)

- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` → exit 0, **999 passed, 0 failed** (the three
  tests pass with the brew/nix expectations of today).
- `git diff` touches only the three test files plus this order.
- CI ubuntu leg: the push is requested with this commit; the run id / ubuntu Test step result is
  recorded here once the run completes (the local approval guard blocks `git push` from this
  session, so the push is left for the owner or their dispatcher, as with the previous orders).

### CI verification (researcher, 2026-12-30)

Pushed `5087b3d`; GitHub run **52852634877** → `success` — jobs: rust · macos-latest ✓,
rust · ubuntu-24.04 ✓ (Test ✓, Build ✓), docs ✓. Local `cargo test --workspace --no-fail-fast`:
999 passed / 0 failed; fmt clean.
