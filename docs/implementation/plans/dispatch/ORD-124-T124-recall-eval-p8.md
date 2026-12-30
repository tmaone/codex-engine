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
