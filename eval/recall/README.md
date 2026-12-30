# Recall evaluation — M2 (T124, M2-DoR D8)

`eval/recall/` is the versioned measurement behind M2 exit criteria 2–4: the fixture corpus,
the 250-query set, the runner, the pre-stated gates, and the P8 check.

## Layout

| Path | What it is |
|---|---|
| `corpus/` | 30 self-authored config files (fish config + `conf.d`, TOML, JSON) → 796 indexable cells (8 classified secret by key shape at baseline; no planted secret is committed) |
| `queries.jsonl` | 250 lines: 100 `fuzzy`, 80 `lexical`, 70 `semantic`; deterministic order, one JSON object per line |
| `run.sh` | end-to-end runner (copies corpus to a temp dir, plants secrets at run time, builds the release example, evaluates, writes JSON) |
| `crates/codex-index/examples/recall_eval.rs` | the runner example (recall metrics, gates, 300k synthetic fuzzy bench, P8 sweep) |
| `crates/codex-index/tests/p8_index.rs` | P8 index/card test (2 tests) |
| `benches/M2.md` | the write-up with measured numbers and gate verdicts |

The corpus copies only into a fresh temp working directory per run, so every cell path is
relative (`config."corpus/…".…`) and machine-independent. `gh/config.yml` is intentionally
present but is not parsed by an M2 adapter; it is skipped by `ConfigFileSource` (29/30 files
parsed at baseline). The runner's `--plant-secrets` writes the five secret shapes
(`sk-…`, `ghp_…`, `AKIA…`, PEM block, 40-hex), an embedded secret, and `.netrc` /
`.docker/config.json` into the temp copy only; no literal secret-shaped string is committed.

## Query format

```json
{"id":"F001","subset":"fuzzy","query":"wrker_processes","expected":["config.\"corpus/config/fish/config.fish\".WORKER_PROCESSES"],"note":"typo"}
```

- `subset`: `fuzzy` (100), `lexical` (80), or `semantic` (70). IDs are `F001`–`F100`,
  `L001`–`L080`, `S001`–`S070`.
- `query`: a deterministic fixture query. Fuzzy queries cover deletion/omission typos
  (the nucleo subsequence matcher's domain; see `benches/M2.md`), path prefixes, wrong-case
  path-likes and mid-segment fragments. Lexical queries cover key names, value words, desc
  words and natural-language phrasing with lexical overlap. Semantic queries are paraphrases
  with little/no lexical overlap, written now and **not evaluated in M2** (semantic route is
  not enabled until M3).
- `expected`: one or more real cells from the built index (`config."corpus/<path>".<suffix>`
  in the temp copy). The runner validates every expected path before measuring; a missing
  path is a query bug and aborts the run.

## Gates (pre-stated, M2-DoR D8 — do not move)

| Gate | Threshold |
|---|---:|
| fuzzy (forced fuzzy) recall@10 | ≥ 0.95 |
| fuzzy (forced fuzzy) recall@5 | ≥ 0.85 |
| fuzzy (forced fuzzy) MRR | ≥ 0.65 |
| lexical (forced lexical) recall@10 | ≥ 0.90 |
| lexical (forced lexical) recall@5 | ≥ 0.80 |
| lexical (forced lexical) MRR | ≥ 0.60 |
| fuzzy latency @ 300k paths (p50 / p95) | ≤ 5 ms / ≤ 15 ms |
| lexical latency (p50 / p95) | ≤ 15 ms / ≤ 40 ms |
| P8 (index, dictionary, cards) | no planted secret anywhere |

Metrics per subset/route: `recall@5`, `recall@10`, `MRR` (first expected hit), mean
latency, p50/p95 wall-clock ms (`Instant`), zero-result count. Modes are forced fuzzy,
forced lexical, and auto; semantic is reported as "route not enabled (M3)".

## Run

From the repo root:

```sh
bash eval/recall/run.sh
```

It prints the metrics table and PASS/FAIL per gate, writes
`benches/results/m2-recall-eval.json`, and exits non-zero if any gate fails. The runner can
also be invoked directly from a temp work dir:

```sh
cargo run --release -p codex-index --example recall_eval -- \
  --corpus corpus --queries "$PWD/../eval/recall/queries.jsonl" \
  --plant-secrets --json /abs/path/benches/results/m2-recall-eval.json
```

`--skip-synthetic` skips the 300k dictionary bench; `--synthetic-paths N` and
`--synthetic-runs N` tune the synthetic bench (defaults 300 000 and 20).

## P8 test

`cargo test -p codex-index --test p8_index` checks: secret node flags/preview/value_text;
the dictionary holds paths only; stored documents contain no secret; every indexed field
(including `cell_path_exact` with the raw tokenizer) returns zero hits for the secret's own
k-mer tokens; a `@secret` key's name is searchable while its value is not; an embedded secret
is scrubbed to `<REDACTED:secret>` with no hit for the secret substring; and `.netrc` /
`.docker/config.json` are denylisted/sanitised through `ConfigFileSource`.

## Current M2 result

See `benches/M2.md` for the measured table and the raw JSON pointer. The M2 result is honest:
lexical recall/MRR, fuzzy recall@5 and fuzzy MRR, lexical latency and P8 pass; **fuzzy
recall@10 fails at 0.9000** (10 subsequence-miss typos in the 100-query set) and **both
300k fuzzy latency gates fail** (p50 17.59 ms, p95 23.53 ms at the current T120
`fuzzy_match` implementation). Both are recorded in `benches/M2.md` and ORD-124 `## RESULT`
without changing the query set or the thresholds; the fuzzy implementation paths are
outside T124's allowed paths.
