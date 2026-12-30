# ORD-136 — T136: `@switches` derivation for the top 30 binaries, typed call refusal before spawn, and `tests/M2.5-EXIT.md`

status: queued for the development session · milestone: M2.5 (closing task) · refs: M2.5-DoR
D4/D5/D6; spec §8.6 / §32.5 (argument model: typed switches — `long`, `short?`, `takes_value`,
`value_type`), §27.3 (switch typing), R33 ("Every callable exposes a typed switch schema
(`@switches` + `@help`): name, type, arity, default, help string. Arguments are type-checked at
call time … without the user or agent ever reading `--help`"), §7.5 `bin` row, M2.5-DoR §4 exit
criterion 3; ORD-133 (`layers`), ORD-134 (`comp`), ORD-135 (`ctx`)

## Goal
The top 30 binaries on this host get a derived, typed **switch table** (`@switches`, §27.3) from
the **captured** `--help`/man corpus (no network, no LLM, no GPU), exposed on `bin.<name>`, and
the evaluator's call path type-checks arguments against those switches **before** any spawn:
`bin.rg(..., glob = 42)` is refused with `E_TYPE` naming the switch and the expected type. Plus
`tests/M2.5-EXIT.md` closing the milestone on its three exit criteria.

## Scope (allowed paths)
`crates/codex-graph/**` (a `switches.rs`: derivation + storage + lookup; domain hook on `bin.*`),
`crates/codex-lang/**` (the call path type check only — arg validation before `Host::run_external`),
`crates/codex-cli/src/{cli.rs, main.rs, index_cmd.rs? }` (a derive verb if needed; record),
`crates/codex-graph/tests/switches.rs` (new), `crates/codex-lang/tests/*` (a cases file),
`crates/codex-cli/tests/*` (smoke), `tests/M2.5-EXIT.md` (new), `README.md` (one line if the
command surface changes), this order file, one line in `plans/NEXT-STEPS.md`. No `unsafe`; no
`unwrap`/`expect` in library code; no network.

## What to build

- **The corpus** (read-only; it is the captured data, not the live binary): the macOS snapshot
  `data/programs/macos-27.3-arm64-2026-12-23/` — `raw/help/<name>/` (captured `--help` outputs,
  1,459 programs) and `os/man/man*/<name>.*`; `programs.jsonl` gives per-program doc/help
  presence. `data/` is git-ignored: the derivation reads it when present and skips with a
  recorded reason when absent (CI without data must not fail — tests use small in-test fixtures
  that mimic the captured shape, plus an optional data-backed case gated on the directory).
- **The top 30 list**: a recorded constant of 30 common binaries (e.g. `git rg ls cat grep find
  sort sed awk tar ssh curl jq docker kubectl fish zsh bash python3 cargo rustc make node npm brew
  nix bat fd eza tmux` — adjust to what the host/corpus has), the *effective* set = the names
  of the list present on this host and in the corpus; `## RESULT` records the 30 and the effective
  count. `codex switches list` (or `codex get bin.rg.switches --json`) shows it.
- **Derivation** (`codex-graph::switches`): parse each captured help/man text for the usage /
  options section into option records: `long` (`--glob`), `short` (`-g`), `takes_value`
  (metavariable or `=VALUE`), `metavar` text, `value_type`, one-line help. `value_type` inferred
  from the metavar/description with a small recorded table: `PATH|FILE|FILE…|DIR|DIRECTORY` →
  `Path`; `GLOB|PATTERN|PATTERNS` → `Glob`; `REGEX|RE` → `Regex`; `NUM|N|-N|COUNT|SIZE|K|M|BYTES`
  → `Int`; `...` with `|` of literals → `Enum { values }` when all alternatives look literal;
  `BOOL`/no metavar → `Bool`; anything unclear → `Any` (never guessed); record the table and
  the fallbacks. Multiple forms of the same option merge (`-g, --glob=<GLOB>`); `[no-]` forms
  recorded as one record with `negatable` if present. Cache the derived table under the cache
  dir (blue-green file like the index meta: `switches.json` + schema version; derived on demand
  or by a verb `codex switches derive [--limit 30] [--json]` — record).
- **Cells / facet**: `bin.<name>.switches.<long>` → `{long, short?, takes_value, value_type,
  metavar?, help}`; `bin.<name>@switches` → the table summary; `bin.<name>@help` → the first
  line of the captured help (R33 names `@switches` + `@help`). No live `--help` invocation.
- **Typed call refusal** (the exit criterion): in `codex-lang`'s call path, when the callee is
  `bin.<name>(kwargs…)` and a derived switch table exists for `<name>`, check each named argument
  against the switch's `value_type` **before** `Host::run_external`:
  - `Path` accepts a `fs.*`/string path; a number/bool → `E_TYPE` naming the switch and the
    expected type; `Int` refuses a non-number; `Enum` refuses a value outside the set; `Glob` /
    `Regex` accept strings; `Bool` accepts bools (and the bare flag form); `Any` accepts anything;
  - an **unknown long switch** in the kwargs → `E_VALIDATION` naming binary and switch (record
    the code/message; the point: no silent `--nonsense` sent to a binary whose table is known);
  - a binary with no derived table: behaviour unchanged (no refusal — record);
  - `bin.rg(model = …, glob = 42)` → refused with `E_TYPE` and **no process spawned** (assert via
    a probe binary path that would create a marker file if run, or by a Host spy — record).
- **`tests/M2.5-EXIT.md`** (closing document, 90–120 lines like `tests/M4-EXIT.md`): Table A —
  Annex D M2.5 exit criteria: (1) `comp.fish` reports its six surfaces on this machine
  (name the surfaces, cite the T134 tests); (2) `shell.default@layers` names zsh and fish (T133
  tests); (3) `bin.rg(..., glob = …)` refuses a wrong type before spawn (T136 tests); plus
  fmt/clippy/test green, this file. Table B — R33, R35, R36, R37 with the test names. Smoke
  block (temp state only): `codex get 'shell.default@layers' --json`, `codex get comp.fish
  --json`, `codex switches derive --json`, `codex get bin.rg.switches --json`, the `bin.rg(glob =
  42)` script line showing `E_TYPE`, `codex get ctx.cwd`. Known limits: corpus absent → derivation
  skipped; `Any` is the honest fallback; switches from help text only (no live probe);
  `zsh`/`bash` adapters still M5; the top-30 list is a recorded constant, not a ranking.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (740 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; every evidence
name in `tests/M2.5-EXIT.md` resolves (grep before commit); `## ACK` / `## RESULT` (the list and
effective count, the derivation table and fallbacks, cache file/verb, refusal codes, the spawn
probe method); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `ec2abd6` (T135) — 740 tests green;
`codex-graph` has `layers`, `comp`, `ctx`; `codex-lang` has the call path; `data/programs/…` is
present on this host (git-ignored); CI runs ubuntu + macOS + docs without `data/`.

## ACK
