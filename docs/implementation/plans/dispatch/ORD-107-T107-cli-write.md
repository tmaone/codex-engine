# ORD-107 — T107: the CLI write verbs — `codex set` / `codex rollback` over the gate + committer

status: queued for the development session · milestone: M1 · refs: M1-DoR D8 + T107; spec §24.1
(`set` = / += / -=, `rollback path`), §24.6 (`rollback --file path@hash`), §9.4 (one re-plan),
§7.5 (`config."<file>".<path>`; `shell.fish.config.*` is a view over config.fish), §17.3 error
surface (T4's `CODE: message` on stderr, exit 1, stdout empty)

## Goal
The user-facing write path: `codex set` and `codex rollback` wired through `plan_write` →
`commit_plan` (and `rollback_cell` / `rollback_file`), with `--dry-run`, `--json`, the one-re-plan
rule, the address forms, and golden outputs. After this task a real fish `PATH` edit works from
the shell.

## Scope (allowed paths)
`crates/codex-cli/**`, `crates/codex-write/**` (only if an API gap needs a small public change —
list it in RESULT), root `Cargo.toml` / `Cargo.lock`, this order file, one line in
`plans/NEXT-STEPS.md`. `codex-formats` / `codex-proto` read-only. No new dependency expected.

## What to build (M1-DoR D8)

- **Address forms** (`codex-cli`'s resolver; one module, rustdoc'd, unit-tested):
  - **`config."<file>"<.path>`** — the primary form (§7.5): `<file>` double-quoted, `~` expanded
    (`$HOME`), path inside the document = the rest (`config."~/.config/fish/config.fish".PATH`,
    `config."~/…/config.toml".daemon.workers`); the adapter comes from the extension.
  - **Shell views** (aliases over the expanded config files; XDG-aware: `$XDG_CONFIG_HOME/fish`,
    else `~/.config/fish`): `shell.fish.config.<path>` → `config.fish`, with `paths` accepted as
    the alias of `PATH` (the §24.1 example `shell.fish.config.paths`); `shell.fish.confd.<name>.<path>`
    → `conf.d/<name>.fish`; `shell.fish.functions.<name>` → `functions/<name>.fish` (cell = the
    function block named `<name>` — the adapter's `function NAME` cell). A `config."<file>"`
    address and the equivalent shell view must produce the same `WritePlan` file/patch.
  - `root` for the gate's containment check: for a shell view the fish config dir; for
    `config."<file>"` the canonical parent directory of the file. Existing §24.8 precedence
    applies (nix-store/cfprefsd/brew/etc conditions are refused as T104 built them).
  - a missing file → `E_NOT_FOUND`; an address that is not one of these forms → `E_PARSE` with a
    hint showing the two forms.
- **`codex set <addr> (=|+=|-=) <value> [--dry-run] [--json] [--break-link]`**:
  - value parsed with `codex-proto`'s literal/expression parser (`"str"`, numbers, booleans,
    `[...]` lists, `{...}` maps — the M0 grammar); a bare word is a parse error unless quoted
    (pick the rule from the existing parser: `parse_expr` accepts quoted strings; document it in
    `--help`);
  - flow: resolve address → `plan_write` (gate; `PlanOptions { root, break_link, .. }`) →
    `--dry-run` prints `render_plan` (or `WritePlan::to_json()`) and exits 0, **nothing written**
    → else `commit_plan`; **one re-plan on `E_CONFLICT`** (§9.4 default for `mutate`): re-run
    `plan_write` against the current bytes and retry the commit once; a second conflict, an
    `E_ANCHOR_GONE`, or a re-plan whose value already equals → the documented outcome
    (`unchanged` when the re-plan yields no change);
  - `--break-link` sets `PlanOptions.break_link`.
- **`codex rollback <addr> [-n N] [--dry-run] [--json]`** — `rollback_cell` (default `-n 1`);
  `--dry-run` shows what would be re-applied without committing (plan the `Op::Set` of the old
  value through the gate and render it; no commit).
- **`codex rollback --file <file>@<hash> [--dry-run] [--json]`** — `rollback_file`; `--dry-run`
  runs the merge and prints a short report (merged/conflict + bytes changed) without committing.
- **Outputs**:
  - **text** (stdout) goldens:
    - `committed: <addr> on <file> (epoch N, <old16> -> <new16>)` (+ `warnings:` lines as
      `  warning: <Warning>`),
    - `unchanged: <addr> on <file> — nothing to write` (INV1 / no-op / nothing-to-revert),
    - `rollback: <addr> restored to <value-summary> (epoch N, <old16> -> <new16>)` /
      `nothing to revert: <file>`,
    - `--dry-run` = `render_plan` output exactly as T104 renders (plus `dry-run (rollback):` header
      for the rollback variant if it differs — pick and pin);
  - **`--json`** (stdout, sorted keys, pretty 2-space + newline):
    `{cell, epoch, file, new_hash, old_hash, op, status: "committed"|"unchanged"|"dry-run",
    warnings: [{kind, message}]}` for set/rollback-cell; for `rollback --file --json` add
    `file_restore: true` or a `merged_bytes` count (choose and pin); dry-run `--json` reuses T104's
    `WritePlan::to_json()` shape;
  - **errors**: §17.3 `CODE: message` on stderr with the T4 hint line style, stdout empty, exit 1;
    `--help` for `set`/`rollback` states: "rollback re-applies the previous value; it does not undo
    side effects (a package install, a command run)".
- **Exit codes**: 0 for committed/unchanged/dry-run; 1 for errors; (clap usage errors stay 2).
- **State root**: the real `StateDir` default (T105) — tests set `CODEX_STATE_DIR` and a temp
  `HOME`/`XDG_CONFIG_HOME`; nothing in tests may touch the user's real config or state.
- **Tests** (`crates/codex-cli/tests/write.rs`, assert_cmd-style via `std::process::Command` on the
  built binary + `env!("CARGO_BIN_EXE_codex")`):
  - `config."<tmp>/config.fish".PATH` golden config: `set = '[...]'` then `+=` then `-=` with
    goldens (stdout + file bytes: every comment preserved), `--json` golden, `--dry-run` golden
    and no write (mtime), mtime changed on commit;
  - `shell.fish.config.paths += "/opt/homebrew/bin"` with temp `XDG_CONFIG_HOME` → edits the temp
    `fish/config.fish`; `shell.fish.confd.<name>.<cell>` → `conf.d/<name>.fish`;
    `shell.fish.functions.<name>` → the function block; `config."<file>"` and the view give the
    same patch (assert);
  - toml (`config."<tmp>/config.toml".daemon.workers = 8`) and json (`config."<tmp>/app.json".a.b = [1, 2]`)
    commits with comment/byte preservation and `--json` goldens;
  - **concurrent re-plan**: external edit between (hook via a second process? simplest: start from
    a stale plan is impossible through the CLI — instead test the re-plan path by an external
    edit that races: not deterministic; test the rule at the `codex-write` level if not provable
    here, and the plain `E_CONFLICT` path via a doctored state? Say what you tested);
  - `rollback <addr>` after a `set` → prior value back (bytes golden), `-n 2`; rollback of nothing
    → error `E_NOT_FOUND` exit 1; `rollback --file <file>@<old hash>` with a third-party edit →
    third-party hunk kept; `rollback --file` conflict → `E_CONFLICT` with the hunk on stderr,
    exit 1, file untouched; `--dry-run` for both rollbacks prints and writes nothing;
  - error surface: `E_PARSE` (bad address, bad value), `E_UNSUPPORTED_FORMAT` (a `.env` address),
    `E_MANAGED` (a `/nix/store`-shaped path — pure refusal path, no real file), `E_NOT_FOUND`
    (missing file/cell), `E_CONFLICT` — each `CODE: message` on stderr, stdout empty, exit 1;
  - `--help` text contains the "does not undo side effects" sentence.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (350 prior tests unchanged); no new `unsafe`; `python3 tools/docs/check.py` no new findings;
append `## ACK` / `## RESULT` (decisions: address grammar + `paths` alias, value input rule,
re-plan implementation, text/JSON shapes, dry-run rollback rendering, root choice); commit + push
`main` (the researcher pushes if refused unattended).

Executor: the **development** session, working sequentially in the main checkout on branch `main`;
persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`.
Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped; repo
`main` at `03fdaa8` (T106) — 350 tests green; `codex-write` exposes `plan_write`, `commit_plan`,
`rollback_cell`, `rollback_file`, `history`, `prev`, `StateDir`, `render_plan`, `FileMeta`.

## ACK

Mode: **Principal Rust Architect** (Principal AI Developer for the CLI surface). ACK delivered 2026-12-29 by the development session; `## RESULT` below covers the decisions the order names.

- In scope: `crates/codex-cli/**`, small public additions to `crates/codex-write` (listed below),
  root `Cargo.toml` / `Cargo.lock`, this order file, one line in `plans/NEXT-STEPS.md`.
- Out of scope and untouched: `codex-formats`, `codex-proto`.
- No new dependency (blake3 already a dev-dependency of `codex-cli`). No new `unsafe`.

## RESULT

Mode: **Principal Rust Architect**. New: `crates/codex-cli/src/addr.rs` (address resolver, 5
unit tests), `src/literal.rs` (the §7.2 value-literal parser, 2 unit tests), `src/write.rs` (the
`set` / `rollback` verbs, output shapes, the one re-plan rule, 1 unit test), `tests/write.rs`
(15 integration tests on the built binary, each with a temp HOME/XDG/CODEX_STATE_DIR),
`tests/fixtures/config.fish`. `cli.rs` gains `Set` and `Rollback`; `main.rs` dispatches them.
`codex-write` additions (the API gaps): `rollback_cell_intent` (`RollbackIntent { file, plan,
value, epoch }`, `rollback_cell` uses it), `rollback_file_preview` (`RollbackPreview::Merged {
file, disk_bytes, merged_bytes, base_hash, result_hash, merged }` | `NothingToRevert`),
`Refusals` nix helpers exposed `pub(crate)`, and `plan_write` now refuses a `/nix/store`-shaped
*requested* path (E_MANAGED) **before** canonicalize, so a non-existent `/nix/store/...` target
is the refusal rather than E_NOT_FOUND. **373 tests green** (350 prior unchanged + 15 + 8 new
CLI unit tests); fmt/clippy clean; docs only `Q01`.

### Decisions (as requested)

1. **Address grammar + `paths` alias** — resolved via `codex_proto::parse_path`, then by root:
   - `config."<file>"<.path>`: segment 0 is the file (a quoted key; `~/…` and `$HOME/…` expand
     against `$HOME`; other relative or `~user` paths are `E_PARSE`), the remaining segments are
     the in-file cell (`root.<rest>`). Root = the file's parent directory.
   - `shell.fish.config.<path>` → `$XDG_CONFIG_HOME/fish/config.fish` (else
     `~/.config/fish/config.fish`), cell `root.<path>`; the first segment `paths` is rewritten to
     `PATH` (the §24.1 example). `shell.fish.confd.<name>.<path>` → `conf.d/<name>.fish` (cell =
     rest; `<name>` must be a plain file name). `shell.fish.functions.<name>` → the single
     segment `root.<name>` on `functions/<name>.fish` (the fish adapter's function-block cell).
     Root = the fish config directory for all views.
   - Every other root/view/shape is `E_PARSE` with the hint "addresses:
     `config.\"<file>\".<path>` … or a shell view: `shell.fish.config.<path>`,
     `shell.fish.confd.<name>.<path>`, `shell.fish.functions.<name>`". A `config."<file>"` address
     and its equivalent view produce the identical `WritePlan` (asserted byte-identical
     `--dry-run --json`).
2. **Value input rule** — §7.2 literals: double-quoted strings (escapes `\" \\ \/ \n \t \r \b \f
   \uXXXX`), integers/floats (optional sign, exponent), `true`/`false`/`null`, `[...]` lists,
   `{key: value}` maps (quoted or identifier keys, trailing commas allowed), nested to 64 levels.
   A bare word is `E_PARSE` ("`word` is a bare word, not a value: quote a string (`\"word\"`)"),
   trailing input is `E_PARSE`; the `--help` long text states "a bare word must be quoted".
   `codex-proto` exposes `Literal` but no public standalone literal parse entry point, so
   `literal.rs` mirrors the grammar and emits `DataValue` directly (recorded as the gap).
3. **Re-plan implementation** — `codex set`: `plan_write` → dry-run or `commit_plan`; on
   `E_CONFLICT` whose message does **not** start with `overwritten_by_other`, the loop re-reads
   and re-plans once and retries the commit; a second conflict is surfaced. `overwritten_by_other`
   (the post-rename verify failure) is never re-planned. A re-plan whose plan changes no bytes
   yields `CommitOutcome::Unchanged` → the `unchanged` output. `E_ANCHOR_GONE` from the re-plan
   surfaces as the error. Rule unit-tested in `write.rs::tests::replan_rule`; the CLI integration
   tests cover the `E_CONFLICT` surfaces (`rollback --file` hunk conflict), a deterministic
   external-edit race between two CLI processes cannot be forced, so the CAS-conflict retry path
   is covered where it lives (`codex-write` commit tests + the rule test).
4. **Text shapes** (pinned by tests) — set committed: `committed: <addr> on <file> (epoch N,
   <old16> -> <new16>)` then `  warning: <Warning>` per plan warning (and metadata warnings);
   no-op: `unchanged: <addr> on <file> — nothing to write`. Cell rollback committed:
   `rollback: <addr> restored to <value> (epoch N, <old16> -> <new16>)` where `<value>` is the
   string itself for a string and compact JSON otherwise; unchanged:
   `unchanged: <addr> on <file> — nothing to write`. File rollback committed: `rollback: <file>
   restored (epoch N, …)`; nothing to revert: `nothing to revert: <file>`. Dry-run (set): exactly
   T104's `render_plan` output (header shows the in-file cell, e.g. `dry-run: set root.PATH on
   …/config.fish (fish)`). Dry-run (rollback cell): first line `dry-run (rollback): <addr>`,
   then the same `render_plan` output.
5. **JSON shapes** (sorted keys, 2-space pretty, trailing newline) — set / rollback cell:
   `{cell, epoch, file, new_hash, old_hash, op, status, warnings}` with `status` `committed` |
   `unchanged` | `dry-run`; `cell` is the address string as given; on `unchanged` `epoch` and
   both hashes are `null`; `warnings` is `[{kind, message}]` (`multi-writer` / `no-op` /
   `warning` for plan warnings, `metadata` for metadata-copy warnings). Dry-run `--json` of set
   and of a cell rollback reuses T104's `WritePlan::to_json()`. `rollback --file --json` adds
   `file_restore: true` and `cell: null` to the same shape (committed/unchanged); its dry-run is
   `{base_hash, file, file_restore: true, merged_bytes, old_bytes, result_hash, status:
   "dry-run"}`. Dry-run text of `--file`: `dry-run (rollback --file): <file>` + `  merged: <old>
   -> <new> bytes (<old16> -> <new16>)` + `  nothing written (dry-run)`.
6. **Dry-run rollback rendering** — as above; nothing written, state untouched for `set --dry-run`
   (the state dir is not even created; mtime pinned to a past stamp in tests). `rollback --dry-run`
   needs the state (history) but only plans/previews.
7. **Root choice** — shell view: the fish config directory; `config."<file>"`: the file's parent
   directory. The §24.8 table still applies (`E_MANAGED` for a `/nix/store`-shaped target without
   touching the disk, `E_UNSUPPORTED_FORMAT` for `.env`, …).
8. **Side-effect sentence** — in the long help of both `set` and `rollback`: "rollback re-applies
   the previous value; it does not undo side effects (a package install, a command run)" (tests
   collapse clap's wrapping before matching).
9. **Exit codes** — 0 committed/unchanged/dry-run; 1 errors (`CODE: message` + `  hint:` lines on
   stderr, stdout empty); clap usage errors 2.
10. **Agent/ts** — `CODEX_AGENT` env or `codex-cli`; `ts` = wall-clock ms.

### Tests (15 integration + 8 unit)
Fish `=`/`+=`/`-=` text goldens (epochs 1–3, hashes, warning line, every non-PATH line
byte-identical); `--json` committed golden; `--dry-run` golden with past mtime, no state dir,
then commit advancing mtime; unchanged (INV1) json + text; shell view vs `config."<file>"`
byte-identical dry-run JSON and temp-XDG edits; `conf.d` and function-block views (function block
value = the read-back block source without the trailing newline, W2); toml and json commits with
comment/byte preservation and a type error; rollback cell `-n 2`, default `-n 1` json, steps past
history → `E_NOT_FOUND`; rollback of nothing → `E_NOT_FOUND`; rollback dry-run golden (text +
json plan), mtime unchanged, real rollback after; `rollback --file` third-party hunk kept, second
run `nothing to revert` (text + json), dry-run text/json goldens, `--json` committed, conflict
(stderr markers both sides, exit 1, file untouched), ambiguous 16-hex boundary prefix →
`E_AMBIGUOUS` + candidates; error surface (`E_PARSE` bad address/value/op/`--file` spec, missing
address, `E_UNSUPPORTED_FORMAT` `.env`, `E_MANAGED` `/nix/store` shape, `E_NOT_FOUND` missing
file and missing cell, `E_VALIDATION` type strict, clap exit 2, stdout empty); `--help` sentence
for both verbs.
