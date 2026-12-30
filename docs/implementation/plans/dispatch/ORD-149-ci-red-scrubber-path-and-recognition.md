# ORD-149 — CI remediation, round 2: the secret scrubber eats macOS runner temp paths (13 macOS tests), Dockerfile recognition on Linux (UTI leg), the Linux socket-path test — and no more guessing about the rest

status: queued — **runs after ORD-143 (T148) and before ORD-144 (T149)** · milestone: remediation
(counts to the M8.0 test baseline) · refs: CI run 52793806148 (commit `9431e6d`, includes the
ORD-148 recall fix `8c307aa`) with `--no-fail-fast`, 2026-12-30; spec §19.5 (the single secret
scrubber: value-shape patterns), §13.3 (recognition: magic → UTI → extension; known-gap rules
`Dockerfile`, `.db-wal`, Parquet), §18.3 (socket path: Linux `$XDG_RUNTIME_DIR/codex/daemon.sock`,
sun_path limit fallback); ORD-148 (recall filter before the limit — verified locally, not the
cause of the remaining failures); OPEN-ITEMS "Flake watch (planted_secret_is_not_searchable_or_stored)"
— **this order explains it**

## What the run shows (evidence, 2026-12-30, commit `8c307aa` + docs)

**macOS-latest — 13 failing tests, all recall / index / redaction** (`m4_exit.rs:312` still
`E_GRANT_DENIED … no recall result for path is inside the agent roots`; `recall_cli.rs` ×2;
`mcp_cli.rs` `stdio_recall_round_trip_uses_temp_cache_dir`; `codex-index` `recall.rs` ×4 and
`index.rs` `planted_secret_is_not_searchable_or_stored` + `planted_secret_is_absent_from_every_card_field`;
`codex-mcp` `server.rs` ×2 and the new `recall_grant.rs:131` "in-root recall must not be
starved by outside cards"). The failure text shows card paths like
`config."/<REDACTED:secret>-index-t123-fixture-6665-…/worker.json".worker_processes`.

**Root cause (verified):** `codex-redact`'s long-base64 shape, `\b[A-Za-z0-9+/]{32,}={0,2}`
with `accept_long_base64` (≥32 chars, digit + letter), accepts `/` — so a **path run becomes a
secret**. On the GitHub macOS runner `$TMPDIR` is `/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/`:
the run `var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/` is ≥ 32 chars with digits and letters
and no `_` → redacted → every fixture cell path through that temp dir is corrupted, so
`cell_path_allowed` cannot parse it, recall loses the card, and the redaction tests see the
wrong text. On the dev Mac the same TMPDIR contains `_` (`…/35fpsmnj09s92bfn_1rpjn1h0000gn/T/`),
which breaks the run below 32 chars → the local suite is green (808). Python-`re` check of the
exact pattern on both paths confirms it: match on the runner path, no match on the dev path.
This is also the long-standing "flake watch" (`planted_secret_is_not_searchable_or_stored`) —
not a flake.

**ubuntu-24.04 — 2 failing tests:**
- `type_cli.rs:112` (`type_path_recognition_seam_covers_magic_disagreement_and_gaps`): a
  `Dockerfile` containing `FROM scratch` is recognised as `text/plain` instead of
  `text/x-dockerfile` (`by: filename`). `recognition.rs` skips a *magic* answer of `text/plain`
  when a filename rule exists (`generic_text`), but **not** the OS/UTI leg: on Ubuntu
  `xdg-mime`/`gio` answers `text/plain` for that file and the OS leg returns it before the
  filename rule.
- `service_cli.rs:226` (`unit_launchd_is_a_well_formed_plist_with_required_keys`): the
  non-macOS assertion `socket.ends_with("/codex/daemon.sock")` fails because the test's env has
  no `XDG_RUNTIME_DIR`, so the documented fallback puts the socket at
  `<temp state>/state/run/daemon.sock` (seen in the log). The code is right; the test assumes
  the run-dir branch.

## Fixes (class, not instance)

1. **`codex-redact::patterns` — a path run is not a secret.** Tighten `accept_long_base64`:
   reject a candidate that contains `/` unless it also contains `+` or `=` (path segments never
   do; a padded or `+`-bearing base64 blob still matches). The hex pattern (`[0-9a-fA-F]{32,}`)
   has no `/` and is untouched. Keep the scrubber's single-pass, linear behaviour. Tests:
   the exact runner path `/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/` and a full
   `/private/var/folders/td/…/agents/hermes.toml` are **not** redacted; a 40-char base64 secret
   without `/` is still redacted; one with `=` padding or `+` still is; the existing planted
   secret tests stay green. Record the tradeoff (an unpadded base64 blob *with* `/` and no `+`
   is not flagged — accepted; `/` is overwhelmingly a path) in `## RESULT` and as a D at the
   M8.0 sign-off.
2. **`codex-ground::recognition` — generic text never beats a filename rule, on any leg.** Use
   one helper (`is_generic(mime) = text/plain or application/octet-stream`) in the magic leg
   **and** the OS/UTI leg (and any disagreement bookkeeping) so that with a filename rule
   present the generic answers fall through to the filename rule; real content magic still
   wins over it. Test with a fixture probe whose `magic`/`uti` answer `text/plain` for a
   `Dockerfile` (the Linux shape) → `text/x-dockerfile`, `by: filename`.
3. **`service_cli.rs` — exercise the documented rule and the fallback explicitly.** Set
   `XDG_RUNTIME_DIR` to a temp dir in the fixture (so the Linux assertion is
   `$XDG_RUNTIME_DIR/codex/daemon.sock`), and add a second case with it unset asserting the
   recorded fallback path ends in `/daemon.sock` (not the `/codex/daemon.sock` suffix).

After 1 the 13 macOS failures should all recover (they share the redaction cause: verify by
running `cargo test -p codex-index -p codex-mcp -p codex-cli -- --` locally with `TMPDIR` forced
to a runner-shaped directory, e.g. `TMPDIR=/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/`
(can be created under /tmp as an emulated path? if not creatable, a `TMPDIR` whose tail has no
`_` works: set `TMPDIR=$(mktemp -d /tmp/codexci-XXXXXXXX)` — plain `mktemp` dirs have no
underscore and length ≥ 32 after the leading `/private/tmp/`? record what you used) — **this is
the reproduction the order requires**: a failing local reproduction before the fix, green
after).

## Scope (allowed paths)
`crates/codex-redact/src/{patterns.rs, scrubber.rs}` + its tests, `crates/codex-ground/src/recognition.rs`
+ its tests, `crates/codex-cli/tests/{type_cli.rs, service_cli.rs}` (+ any recall test fixture
only if the redaction fix demands it), this order file, `plans/OPEN-ITEMS.md` (close the flake-watch
line with the explanation), one line in `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect`
in library code; no weakening of the scrubber's secret coverage.

## Acceptance
The reproduction with a runner-shaped `TMPDIR` fails before and passes after (paste both);
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test
--workspace --no-fail-fast` green locally; pushed; the CI run on `main` **green on ubuntu-24.04, macos-latest and docs** (run id in `## RESULT`); `## ACK` / `## RESULT`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `9431e6d` (+ T148 commits); the failing CI
run is 52793806148.

## ACK

Accepted at `c7c9a90` (ORD-149 dispatched after T148). Scope held to
`crates/codex-redact/src/{patterns.rs,scrubber.rs}` + its tests,
`crates/codex-ground/src/recognition.rs` + its tests,
`crates/codex-cli/tests/{type_cli.rs,service_cli.rs}`, this order file,
`plans/OPEN-ITEMS.md` (close the flake-watch with the explanation), one line in
`plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code; no weakening of
the scrubber's secret coverage. I will reproduce the runner-shaped `TMPDIR` failure before
editing and paste both outputs in `## RESULT`.

## RESULT

### Reproduction (runner-shaped TMPDIR, before and after)

Command used both times:

```text
RUNNER_TMP=/private/tmp/varfolders609dj45d7gl546wl1mn7dsbh0000gnT
mkdir -p "$RUNNER_TMP"
TMPDIR="$RUNNER_TMP" cargo test -p codex-index -p codex-mcp -p codex-cli --no-fail-fast
```

**Before the fix** (`exit=101`, 263 passed / **13 failed** / 42 suites):

```text
card_for_path_is_exact_and_caps_preview_at_80
collapse_more_route_overrides_and_no_results_note
five_hits_under_one_file_collapse_to_one_card_with_more_4
m4_exit_session_resolve_recall_mutate_denials_resources_and_audit
name_ish_merges_lexical_and_fuzzy_without_duplicates
planted_secret_is_absent_from_every_card_field
planted_secret_is_not_searchable_or_stored
recall_json_and_table_surfaces_work_after_rebuild
recall_mode_lexical_excludes_fuzzy_only_typo_hit
recall_returns_in_root_card_after_more_than_limit_outside_cards_rank_above_it
recall_scope_filters_boundary_aware_and_empty_is_not_error
stdio_recall_round_trip_uses_temp_cache_dir
typo_is_found_by_fuzzy_and_route_override_separates_stages
```

**After the fix** (`exit=0`, **276 passed / 0 failed** / 42 suites):

```text
passed=276 failed=0 suites=42
```

The reproduction uses `/private/tmp/varfolders…` because the exact `/var/folders/…` runner
directory is not creatable on this host; its path run is ≥32 base64-alphabet characters with
digits and letters and no `_`, and it hit the same redaction bug (the test names are the
same 13 as the CI run).

### Changes

- **`codex-redact::patterns`** — `accept_long_base64` now rejects a candidate containing `/`
  unless it also contains `+` or `=` padding. `/` path runs are preserved; a 40-char
  no-slash base64 secret, a `=`-padded one and a `+`-bearing one are still scrubbed; the
  hex pattern is untouched; the scrubber remains single-pass/linear. `p8.rs` adds:
  `runner_temp_paths_are_paths_not_base64_secrets` (exact runner `TMPDIR` and full
  `/private/var/folders/…/agents/hermes.toml`) and
  `long_base64_gate_keeps_real_blobs_and_rejects_slash_path_runs` (including the accepted
  slash-only unpadded tradeoff). No `unwrap`/`expect` in library code.
- **`codex-ground::recognition`** — helpers `is_generic` (`text/plain` or
  `application/octet-stream`) and `generic_yields_to_filename` are used on the magic leg,
  the UTI leg, and the Linux OS-MIME leg: with a filename rule present, generic answers fall
  through to the filename rule; real seed content magic still wins first. `recognition.rs`
  tests add the Linux shape (`magic=text/plain`, `os_mime=text/plain` → Dockerfile by
  `filename`), the UTI shape (`public.plain-text` → `text/plain` → filename rule), and
  proof that real PNG magic still beats the Dockerfile rule, plus generic text magic without
  a filename rule.
- **`service_cli.rs`** — the fixture now sets `XDG_RUNTIME_DIR` to a temp runtime directory;
  on non-macOS the assertion is exact `$XDG_RUNTIME_DIR/codex/daemon.sock`. Added
  `unit_socket_falls_back_when_xdg_runtime_dir_is_unset` (non-macOS) asserting the
  documented fallback ends in `/daemon.sock` and not `/codex/daemon.sock`.
- **Docs**: `plans/OPEN-ITEMS.md` flake-watch line closed with the scrubber-path root cause
  and the tradeoff (to be recorded as a D at M8.0 sign-off); `NEXT-STEPS.md` line added;
  this `## RESULT`.

### Verification

- `cargo fmt --all -- --check` clean.
- `cargo clippy --workspace --all-targets -- -D warnings` clean.
- `cargo test --workspace --no-fail-fast`: **833 passed, 0 failed** (89 suites; 829 prior
  + 4 new redaction/recognition tests; the Linux-only service fallback test runs on CI).
- Runner-shaped `TMPDIR` reproduction: **13 failures before → 0 after** (above).
- macOS host cannot exercise the Linux `xdg-mime`/`gio` or Linux socket branches locally;
  the recognition fixture covers the Linux probe shape and the service test carries the
  Linux-only assertion for CI.
- **Push/CI**: local commit created on `main`; `git push origin main` is blocked by the
  unattended remote-write guard in this environment (T147/T148 remain unpushed too), so no
  pushed CI run id is available yet. After push, verify the CI run is green on
  `ubuntu-24.04`, `macos-latest` and `docs` and record its run id here.
