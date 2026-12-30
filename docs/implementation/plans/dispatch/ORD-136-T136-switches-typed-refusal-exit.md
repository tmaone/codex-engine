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

Mode: **Principal Rust Architect / Principal AI Developer** (per `AGENTS.md`).

- (a) Goal as understood: derive the typed `@switches` table for the recorded top-30 binaries
  from the captured help/man corpus (no network/LLM/live `--help`), expose it on `bin.<name>`
  (`bin.<name>.switches.<key>`, `bin.<name>@switches`, `bin.<name>@help`), type-check named
  arguments in `codex-lang` before `Host::run_external` (`E_TYPE` for a wrong type, `E_VALIDATION`
  for an unknown long switch, no spawn), and close M2.5 with `tests/M2.5-EXIT.md`.
- (b) Out of scope: `zsh`/`bash` adapters (M5), positional switch typing, live `--help` probing,
  network/LLM derivation, and changes outside the allowed paths.

## RESULT

**Implemented (T136, M2.5 closing task).**

- **`crates/codex-graph/src/switches.rs`** (new; ~1,450 lines with unit tests) — the derivation,
  storage and lookup engine; exports `SwitchStore`, `SwitchesIndex`, `BinSwitchTable`,
  `SwitchRecord`, `SwitchValueType`, `TOP_30`, `SWITCH_SCHEMA_VERSION`, `MACOS_SNAPSHOT`,
  `parse_help_text`, `parse_man_text`, `infer_value_type`, `normalize_switch_name`,
  `switches_container_cell`, `switch_leaf_cell`.
- **`crates/codex-graph/seeds/rg.help.txt`** (new) — the authored `rg` recipe help text (§8.6 names
  `rg` as a recipe; the snapshot has no `rg` capture), parsed through the same help parser.
- **`crates/codex-graph/src/bin.rs`** — `BinResolver::with_switches` / `switch_table`; resolves
  `bin.<name>.switches`, `bin.<name>.switches.<key>` (key normalized: leading `--` stripped, `_`
  folded to `-`), children under `bin.<name>` / `bin.<name>.switches`, and facets `@switches`,
  `@switches_origin`, `@switches_conf`, `@help` on the binary cell; a non-top binary keeps the
  null-facet reason.
- **`crates/codex-graph/src/graph.rs`** — `Graph::switch_store()` and the store attached to the
  `BinResolver` mount in `with_host` (host snapshot: `PATH`, `HOME`, `CODEX_CACHE_DIR`,
  `CODEX_PROGRAMS_CORPUS`/`CODEX_CORPUS_DIR`/`CODEX_SWITCHES_CORPUS`, default
  `data/programs/macos-27.3-arm64-2026-12-23`).
- **`crates/codex-lang/src/{host.rs, eval.rs}`** — `SwitchType`/`SwitchSpec`/`SwitchTable` and the
  defaulted `Host::switch_table(&self, bin)` seam (no `codex-graph` dependency in `codex-lang`);
  named external arguments are evaluated, looked up in the table and validated before
  `Host::run_external`, then converted to argv.
- **`crates/codex-cli/src/{cli.rs, main.rs, index_cmd.rs, run.rs}`** — `codex switches derive
  [--limit 30] [--json]` and `codex switches list [--json]`; `CliHost::switch_table` maps the
  derived table across the `Host` boundary; README one command line added.
- **`tests/M2.5-EXIT.md`** (new) — Table A (criteria 1–4: six fish surfaces, `shell.default@layers`
  zsh+fish, typed refusal/no-spawn, fmt/clippy/tests/docs), Table B (R33, R35, R36, R37 with test
  names), temp-state smoke block and known limits.

**Top 30 and effective set on this host.**

```
TOP_30 = ls cat grep find sort sed awk tar ssh curl jq zsh bash chmod chown cp mv rm
         mkdir rmdir head tail wc cut diff ps kill env printf rg
```

- **Effective: 27** — `ls cat grep find sort sed tar ssh curl jq zsh bash chmod chown cp mv rm
  mkdir rmdir head tail wc cut diff ps env rg` (26 parsed from the snapshot + `rg` recipe).
- **Skipped: 3** — `awk`, `kill`, `printf` have no captured help/man directory/file in the
  snapshot (`not in corpus and no seed`); all 27 effective binaries are present on this host and
  in the corpus/seed.
- The effective list depends on the host `$PATH` (plus `/opt/homebrew/bin`, `/usr/local/bin`)
  and the corpus; CI without `data/` records `corpus_present:false`, `reason: "corpus not found
  at …: derivation skipped"`, and keeps only `rg`.

**Derivation table and fallbacks.**

| Input metavar / description | `value_type` |
|---|---|
| `PATH`, `FILE`, `FILE…`, `FILES`, `DIR`, `DIRECTORY`, `FILEPATH` | `Path` |
| `GLOB`, `PATTERN`, `PATTERNS` | `Glob` |
| `REGEX`, `RE` | `Regex` |
| `NUM`, `N`, `-N`, `COUNT`, `SIZE`, `K`, `M`, `BYTES`, `NUMBER`, `LINES`, `DEPTH` | `Int` |
| `a|b|c` where every alternative is a lowercase/digit/`_`/`-` literal (metavar or help token) | `Enum { values }` |
| `BOOL`/`BOOLEAN`, or no metavar / no value | `Bool` |
| anything else (lowercase names, `seconds`, `WHEN` without enum alternatives, …) | `Any` (never guessed) |

- Help lines: GNU/BSD `-g, --glob=<GLOB>` / `-m, --max-count <NUM>` / `--[no-]hidden`; forms on
  one line merge (`short` + long, `negatable` on `--[no-]`), separate short-only records merge
  into a later long record with the same short; first line of the best captured help (or man
  `.Nd` / NAME fallback) is `@help`.
- Man pages: mdoc `.It Fl …` entries (short/long/`Ar` metavar, prose line as help); no roff
  parsing of other macros beyond the help line.
- `value_type` JSON is the Serde form: `"Bool"`, `"Int"`, `"Path"`, `"Glob"`, `"Regex"`,
  `"Any"`, or `{"Enum":{"values":[…]}}`; the error wording uses `Enum{a|b}`.

**Cache, verb and on-demand derivation.**

- Cache file: `<cache>/switches.json` where `<cache>` is `$CODEX_CACHE_DIR` (else
  `$XDG_CACHE_HOME/codex`, else `$HOME/.cache/codex`); root dir 0700, file 0600, atomic
  temp+rename, blue-green with `schema_version: 1`.
- Invalidation: schema version, top list, or corpus-root mismatch rebuilds; corrupt JSON
  rebuilds. A cache hit does not re-parse the corpus. Lookups derive on demand and write the
  cache; `codex switches derive` forces derivation (`--limit N` truncates the top list, default
  30) and `codex switches list` loads/derives and prints the summary; both accept `--json`.
- Absent corpus: derivation skips with a recorded `reason`; `rg` seed still effective; no command
  fails.

**Typed call refusal (codes, wording, conversion).**

- Wrong type → **`E_TYPE`** (`EvalErrorCode::Type` → wire `ErrorCode::Type`) wording
  `bin.\`rg\`: switch \`glob\` expects Glob, got Int` (switch display name without dashes,
  expected type label, actual `type_name()`), span attached; **no spawn**.
- Unknown long switch → **`E_VALIDATION`** wording `bin.\`rg\` has no switch \`nonsense\`
  (unknown long switch \`--nonsense\`)`, span attached; **no spawn**.
- Binary with no derived table: behaviour unchanged — named arguments are refused with the
  pre-T136 `E_TYPE: external commands do not accept named argument \`…\`` and no spawn;
  positional calls are unchanged.
- Valid conversion: positional args first, then named args in source order;
  `--glob=*.rs`, `--max-count=3`, `--color=auto`, `--output=out.txt`; bool `true` → `--hidden`
  (bare flag); `false` with `negatable` → `--no-hidden`; `false` non-negatable → omitted; `Any`
  accepts any value (`--mode=7`, `--mode=text`); `Path` accepts strings/cell paths, `Glob`
  accepts strings/glob opaque values, `Regex` accepts strings/`Regex`, `Enum` refuses a string
  outside the allowed values; `Int` accepts only integer values.
- Argument names normalize `_` to `-` (`max_count` → `--max-count`); the parser's identifiers do
  not accept literal `-` in kwarg names.

**Spawn probe method (no process spawned on refusal).**

- `crates/codex-lang/tests/switches.rs` uses a fake `Host` that records calls; every refusal test
  asserts `calls.is_empty()` and the valid test asserts one call and exact argv.
- `crates/codex-cli/tests/switches_cli.rs` uses a marker-writing fake `rg` in a temp `PATH`
  (`#!/bin/sh; printf 'ran %s\n' "$*"; touch "$MARKER"; exit 0`): `bin.rg(glob = 42)` exits 1
  with `E_TYPE` and `spawned.marker` does **not** exist; `bin.rg("x", glob = "*.rs")` succeeds
  and creates the marker with `--glob=*.rs` in the output; `bin.rg(nonsense = 1)` exits 1 with
  `E_VALIDATION` and no marker.

**Verification.**

- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  exit 0; `cargo test --workspace` → **757 passed, 0 failed** (740 prior + 17 new: 3 unit in
  `switches.rs`, 5 in `crates/codex-graph/tests/switches.rs`, 6 in
  `crates/codex-lang/tests/switches.rs`, 3 in `crates/codex-cli/tests/switches_cli.rs`).
- No `unsafe`; no `unwrap`/`expect` in library code; no literal secret-shaped strings.
- Docs: `python3 tools/docs/build.py` → `records 847 sections 507 edition …`; `check.py` exits 1
  only on the pre-existing `Q01` baseline (`unknown ids 1: Q01`); every evidence name in
  `tests/M2.5-EXIT.md` grepped in the tree before commit.
- Commit + push `main`: commit recorded; `git push origin main` is blocked by the unattended
  remote-write guard and is left for the user.
