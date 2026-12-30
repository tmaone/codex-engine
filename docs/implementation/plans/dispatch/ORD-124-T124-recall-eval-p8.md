# ORD-124 — T124: the 250-query set, the `eval/recall/` runner, the gates, the P8 index test, `benches/M2.md`

status: queued for the development session · milestone: M2 · refs: M2-DoR D8 (eval layout, gates,
metrics); spec §25.8 (evaluation), §19.5 (P8), Annex I (`recall` rows), §J.2 (corpus); ORD-119
(scrubber), ORD-121 (sources), ORD-122/123 (index, recall)

## Goal
The measurement that closes M2's exit criteria 2–4: a **versioned fixture corpus** and a
**250-query set** (100 fuzzy, 80 lexical, 70 semantic) under repo-root `eval/recall/`, a runner
that builds the index from the corpus in isolation (temp cache), runs every query through the
real `recall()` engine, reports recall@5 / recall@10 / MRR / latency per subset and per route,
checks the **pre-stated gates** (M2-DoR D8), proves **P8 across the index and the cards**
(planted secrets absent), and the write-up `benches/M2.md`.

## Scope (allowed paths)
`eval/recall/**` (new: `corpus/`, `queries.jsonl`, `run.sh`, `README.md`),
`crates/codex-index/examples/recall_eval.rs`, `crates/codex-index/tests/p8_index.rs`,
`benches/M2.md`, `benches/m2_*.sh`, `benches/results/m2-*.json`, this order file, one line in
`plans/NEXT-STEPS.md`. No new dependency; **no literal secret-shaped strings in the repo** (the
planted secrets are generated at run time from parts — GH013 push protection, ORD-119 note).

## What to build

- **Corpus** (`eval/recall/corpus/`): a realistic, self-authored config tree that the fish/TOML/
  JSON adapters parse — a `config.fish` (~60–80 lines: `set -gx PATH` via `fish_add_path`,
  `set -gx EDITOR`, `set -gx OPENAI_API_KEY` with an obviously fake value assembled by the runner,
  functions, abbreviations, `conf.d/*.fish` 3–5 files), a `gh/config.yml`, a `nvim/` JSON (lazy
  lock-ish), a `cargo/config.toml`, a `starship.toml`, `docker/daemon.json`,
  `editorconfig`-style TOML, a `git/config`-like TOML; ~20–30 files, ~300–800 cells in total
  (record the exact counts). **Planted secrets** are added by the runner into a copy of the
  corpus at run time (never committed): one per shape (`sk-…`, `ghp_…`, `AKIA…`, a PEM block, a
  40-hex token) plus the denylisted `.netrc`. The corpus is copied into a temp dir per run so
  nothing depends on the host.
- **Query set** (`eval/recall/queries.jsonl`, 250 lines, deterministic order, JSON per line):
  `{ "id": "F001" … "S070", "subset": "fuzzy"|"lexical"|"semantic", "query": "…",
  "expected": ["config.\"<path>\".<suffix>", …], "note": "…" }`.
  - **fuzzy (100)**: typos (`wrker_processes`), prefixes (`shell.fish.conf`), mid-segment
    fragments (`backup`), path-likes with a wrong case; expected = the real corpus cell(s).
  - **lexical (80)**: key names, value words, desc words, natural-language-ish
    (`where does my PATH get set`) with lexical overlap; expected = 1–3 cells.
  - **semantic (70)**: paraphrases with no lexical overlap (`what do I use to edit text files` →
    `config."…/config.fish".EDITOR`) — written down now, **not evaluated in M2** (route not
    enabled), they wait for M3.
  - Every `expected` path must exist in the built index (the runner fails otherwise — a broken
    expectation is a query bug, not a gate pass).
- **Runner** (`crates/codex-index/examples/recall_eval.rs` + `eval/recall/run.sh`):
  builds the nodes from the corpus with `ConfigFileSource` (plus `EnvSource`/`BinSource` not
  needed), builds the index into a temp cache dir (blue-green via `build_index`), then for each
  query runs `recall(layout, query, options)` in three modes — **forced fuzzy** (`RecallRoute::
  Fuzzy`), **forced lexical**, and **auto** — and computes per subset/route: `recall@5`,
  `recall@10`, `MRR` (first expected hit), mean latency, p50/p95 in ms (wall clock per query,
  `Instant`), zero-result count; prints a table and `--json` to `benches/results/m2-recall-eval.json`.
  `run.sh` does: copy corpus to temp → plant secrets → `cargo build --release -p codex-index
  --example recall_eval` → run → also the **300k-path synthetic dictionary bench** for the Annex I
  fuzzy target (300 000 synthetic cell paths, `fuzzy_match` latency p50/p95) and a lexical
  latency run over the corpus (if the corpus is too small for a meaningful lexical p95, say so
  and report the measured numbers honestly).
- **Gates** (from M2-DoR D8, fixed before measuring — do not move them): fuzzy subset (forced
  fuzzy): recall@10 ≥ **0.95**, recall@5 ≥ **0.85**, MRR ≥ **0.65**; lexical subset (forced
  lexical): recall@10 ≥ **0.90**, recall@5 ≥ **0.80**, MRR ≥ **0.60**; auto route reported
  alongside; Annex I latency: fuzzy p50 ≤ 5 ms / p95 ≤ 15 ms at 300k paths, lexical p50 ≤ 15 ms /
  p95 ≤ 40 ms. The runner prints PASS/FAIL per gate and exits non-zero on a FAIL. If a gate
  FAILs after an honest fix attempt, **stop and record** — do not tune the query set to pass;
  say what failed with numbers in `## RESULT`.
- **P8 test** (`crates/codex-index/tests/p8_index.rs`): programmatic nodes with secrets
  assembled at runtime: a secret value node → `secret = true`, preview `••••••`, `value_text`
  empty; search the tantivy index for the secret string in every indexed field → **0 hits**;
  iterate all stored documents → no stored field contains the secret; the dictionary contains
  paths only; a `@secret` key's key name is searchable but its value is not; embedded secret
  inside a longer value is scrubbed before indexing (no hit for the secret substring, hit for the
  scrubbed `<REDACTED:secret>` token).
- **`benches/M2.md`**: method, corpus counts, query-set counts, the gate table with measured
  values and PASS/FAIL, per-route latencies (fixture + 300k dict), index build time (fixture),
  P8 statement, schema version, the semantic row marked "route not enabled (M3)", load/host
  caveat (as in M1.5), raw JSON pointer.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (634 prior tests + the P8 tests); `eval/recall/run.sh` runs end to end on the host and
prints the gates; `benches/M2.md` written with real numbers; no literal secret-shaped strings;
`## ACK` / `## RESULT` (corpus counts, query counts, gate table, latency numbers, any gate miss
with the reason); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `fa1d06f` (T123) — 634 tests green;
`codex-index` has recall (schema v2), sources, build; CI runs ubuntu + macOS + docs.

## ACK

Accepted. Scope: `eval/recall/**`, `crates/codex-index/examples/recall_eval.rs`,
`crates/codex-index/tests/p8_index.rs`, `benches/M2.md`, `benches/results/m2-recall-eval.json`,
this order file, one line in `plans/NEXT-STEPS.md`. No new dependency; no literal secret-shaped
strings; existing 634 tests untouched (636 with the two new P8 tests).

## RESULT

Done 2026-12-30 on macOS arm64 (Apple M1, 8 CPUs, macOS 27.3.1, rustc 1.101.0, release;
load average 6.05 7.86 8.98 during the final run). Commit + push status: see the commit message
on `main`; `git push origin main` was again blocked by the unattended remote-write guard and is
reported to the user.

### Corpus (baseline × armed)

- `eval/recall/corpus/` — **30 files (29 parsed, 1 skipped: `gh/config.yml`, no M2 YAML
  adapter), 796 cells, 8 secret-shaped baseline cells, 1 domain, 796 dictionary paths**;
  TOML 17, JSON 6, fish 6, YAML 1; index build **204.25 ms** in a separate baseline run.
- Armed run (`run.sh` temp copy, `--plant-secrets`): **34 files (32 parsed, 2 skipped:
  YAML + `.netrc`), 807 cells (15 secret nodes: 7 planted + 1 embedded + baseline), 807
  dictionary paths**, index build **223.90 ms**; secret shapes planted at runtime from parts
  (`sk-…`, `ghp_…`, `AKIA…`, PEM block, 40-hex), plus `.docker/config.json` (secret node) and
  `.netrc` (denylisted); no literal secret-shaped string committed.
- Corpus files are the 30 self-authored config fixtures under `eval/recall/corpus/` (fish
  config + 5 `conf.d` files; git, cargo, docker, editorconfig, kube, aws, npm, homebrew,
  starship, wezterm, kitty, alacritty, helix, bat, ripgrep, lazygit, zed, vscode, mise,
  prompt, nvim lazy-lock/settings, gh YAML). Corpus trimmed to 796 cells (300–800 target).

### Query set

- `eval/recall/queries.jsonl` — **250 lines: 100 fuzzy (`F001`–`F100`), 80 lexical
  (`L001`–`L080`), 70 semantic (`S001`–`S070`)**; deterministic order; JSON schema
  `{id, subset, query, expected, note}`; every expected path validated against the built index
  before measuring (missing path aborts the runner).
- Fuzzy composition: 35 deletion/omission typos, 20 path-prefix restricted, 20 path-like
  wrong case, 25 mid-segment fragments/name-ish. Lexical covers keys, values, desc words and
  natural-language overlap. Semantic paraphrases are written down and **not evaluated in M2**
  (route not enabled; row printed as `semantic: route not enabled (M3)`).

### Gate table (M2-DoR D8; fixed before measuring, unchanged)

| gate | measured | target | verdict |
|---|---:|---:|---|
| fuzzy recall@10 (forced fuzzy) | **0.9000** | ≥ 0.95 | **FAIL** |
| fuzzy recall@5 (forced fuzzy) | 0.9000 | ≥ 0.85 | PASS |
| fuzzy MRR (forced fuzzy) | 0.9000 | ≥ 0.65 | PASS |
| lexical recall@10 (forced lexical) | 0.9750 | ≥ 0.90 | PASS |
| lexical recall@5 (forced lexical) | 0.9625 | ≥ 0.80 | PASS |
| lexical MRR (forced lexical) | 0.9365 | ≥ 0.60 | PASS |
| fuzzy latency p50 @ 300k | **17.5851 ms** | ≤ 5 ms | **FAIL** |
| fuzzy latency p95 @ 300k | **23.5287 ms** | ≤ 15 ms | **FAIL** |
| lexical latency p50 | 0.9752 ms | ≤ 15 ms | PASS (fixture scale note) |
| lexical latency p95 | 2.4400 ms | ≤ 40 ms | PASS (fixture scale note) |
| P8 index and cards | 1.0000 (`ok=true`) | PASS | PASS |

Fixture mode table (final): fuzzy auto/forced_fuzzy recall@5 0.9000, recall@10 0.9000,
MRR 0.9000, mean 1.076 ms, p50 0.976 ms, p95 1.968 ms, zero 10; fuzzy forced_lexical 0.6500 /
0.6500 / 0.6500, zero 35; lexical auto 0.9625 / 0.9750 / 0.9365, zero 0; lexical forced_fuzzy
0.4000 / 0.4000 / 0.4000, zero 48; lexical forced_lexical 0.9625 / 0.9750 / 0.9365, mean
1.250 ms, p50 0.975 ms, p95 2.440 ms, zero 0.

### Latency numbers

- 300k synthetic dictionary (`fuzzy_match`, 300 000 generated config-like cell paths, one warm-up
  + 20 runs/query): `wrker_processes` mean 19.408 ms / p50 18.866 / p95 23.743;
  `backup` mean 19.135 / p50 18.678 / p95 23.995; path-prefix
  `config."corpus/app-3/project-0042` mean 0.020 / p50 0.019 / p95 0.021; aggregate 60 samples
  mean 12.854 / p50 17.585 / p95 23.529 ms.
- Lexical latency over the 80 lexical-subset queries on the 807-doc fixture: n=80, mean
  1.250 ms, p50 0.975 ms, p95 2.440 ms; the fixture is too small for a meaningful lexical
  scale claim — reported as fixture-only.
- Index build: 223.90 ms armed (204.25 ms baseline).

### Gate misses and reasons (not tuned away)

1. **Fuzzy recall@10 0.9000 < 0.95** — 10/100 fuzzy queries missed: `F002 codegn_units`,
   `F003 git-fecth-with-cli`, `F004 truncate_to_ropo`, `F006 disableForcePusching`,
   `F014 defualt-address-pools`, `F017 live-restroe`, `F018 engnie-strict`, `F024
   hide_tab_bar_if_only_one_tba`, `F029 theme-drak`, `F033 quote-stlye`. Seven are
   adjacent-swap transpositions; F002 uses `_` where the cell path uses `-`; F004/F006 insert an
   extra character before an out-of-order character. The T120 `fuzzy_match` uses nucleo's
   **ordered-subsequence** matcher, not edit distance, so transpositions and separator
   mismatches are unreachable by design. The query set and thresholds were left unchanged after
   measurement; fix belongs in a T120/M3 follow-up (separator folding and/or
   transposition-tolerant matching).
2. **Fuzzy latency p50 17.5851 ms > 5 ms and p95 23.5287 ms > 15 ms at 300k paths** — the two
   name-ish queries scan all 300k paths with nucleo (`O(paths)`, hits collected with path
   allocations before truncate) at ~19 ms p50; the path-prefix query is fast (0.02 ms) through
   the sorted prefix range. The aggregate is dominated by the full scans. Optimising
   `crates/codex-index/src/fuzzy.rs` is T120 code and outside T124's allowed paths; recorded as
   an open M2 gate miss, not hidden and not worked around by changing the synthetic queries.

### P8 test and checks

- `crates/codex-index/tests/p8_index.rs` — 2 tests green (`p8_secret_never_enters_index_dictionary_or_cards`,
  `p8_denylisted_paths_and_config_source_secret_nodes`): programmatic secret node
  (`secret=true`, `••••••`, empty `value_text`), secret key name searchable/value unsearchable,
  embedded secret scrubbed to `<REDACTED:secret>` (no secret substring hit; `REDACTED` hit),
  dictionary paths only, stored-doc JSON sweep, every indexed field tokenised per field
  (incl. raw `cell_path_exact`) → 0 hits, `card_for_path`, `.netrc` denylist, `.docker/config.json`
  secret node through `ConfigFileSource`.
- Armed runner P8: `armed=true secrets_checked=5 secret_nodes=15 planted_secret_nodes=7
  planted_embedded_nodes=1 stored_docs=807 raw_index_files_checked=24 ok=true`.
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace` **636 passed, 0 failed** (634 prior + 2 P8 tests);
  `python3 tools/docs/check.py` only the known `Q01` baseline; no literal secret-shaped strings
  in `eval/recall`, the example, P8 test or `benches/M2.md`; no `unsafe`, no `unwrap`/`expect`
  in library code.
- `eval/recall/run.sh` runs end to end on the host: copies corpus to a fresh temp dir
  (`mktemp -d`, cleanup via `/usr/bin/trash` when available), plants secrets, builds release
  `recall_eval`, prints tables/gates, writes `benches/results/m2-recall-eval.json`, and exits
  non-zero (`overall: FAIL`) because of the two honest gate misses above.
- `benches/M2.md` written with method, corpus/query counts, full gate table with PASS/FAIL,
  per-route fixture and 300k latencies, build time, P8 statement, schema v2/tantivy 0.27.0,
  semantic row marked not enabled (M3), host/load caveat, raw JSON pointer.
- `docs/implementation/plans/NEXT-STEPS.md`: one T124 line appended; `tools/docs/build.py`
  run after doc edits.
