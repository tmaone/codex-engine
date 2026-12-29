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
