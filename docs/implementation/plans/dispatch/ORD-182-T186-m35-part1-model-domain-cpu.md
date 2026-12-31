# ORD-182 — T186: M3.5 (part 1) — the model domain, the CPU half (roster, profiles, bindings, tuner, the folder)

status: queued · milestone: M3.5 (tasks A–D, F-part, H) · refs: `M3.5-DoR.md` §3 A–D/F/H, §4 exit criteria 1–4/6/7; SR-16 (D258–D263, D265); §30.13–§30.16; §30.7 (the tuner rule table)

**Schedule note:** M3.5 is ordered here for its **CPU-only half** while `cards-full` finishes (the
extraction is GPU-bound, T145 is gated on it). The measured parts — the coding gate run (E), the
characterisation bench (G), the tuner `--measure` — stay for the second M3.5 order after the GPU is
free. The DoR's dependency (the embedder runtime + asset store, §30) is already in `codex-models`
(T142).

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine …`, `codex config …`,
`codex net …`, `codex daemon …`, `codex trust …`, and the new `codex models …` domain; surfaces
`i/e/s/j/m`). Old spellings survive only as hidden compatibility aliases and must not appear in
new text.

## Goal

Bring the `models` root domain into existence with its data, resolution and explanation — no model
is loaded and nothing is measured in this order:

1. **A — the roster data + resolver** (D258, D260): `models.adopted.<id>` from the seed catalogue
   (classes, variants, gates, host fit) and `models.enlisted.<id>` from the asset store; the
   `models` root (17th root, §30.13) in `codex-graph`; `codex models list [--json]` shows the
   adopted roster with class, variant, gate results and host fit.
2. **B — enlist profiles** (D261): `minimal | standard | full`; `codex models enlist <id>
   [--profile …]` / `unlist` (through the write gate with consent, state under the state root);
   `models.coverage` — which class functions are served, which are `none`, and what degrades.
3. **C — bindings** (D262): the five binding cells (`models.<class>.<function>.default`), the
   target parser (`id@variant` | `node.<alias>.models…` | `none`), resolution and
   `models.effective`; typed errors `E_MODEL_NOT_ENLISTED`, `E_MODEL_UNAVAILABLE`;
   `codex models bind|unbind|status`. `node.<alias>` targets resolve to a node path and are
   reported as not locally served (serving is M9.0/M3.5 part 2) — never an error.
4. **D — the tuner** (D263): `models.host.*` inputs (RAM, cores, GPU/unified memory, free disk),
   the §30.7 rule table, `models.tuning.<id>` (knobs incl. MoE placement + engram), `codex models
   tune` writes the derived profile with version + audit and supports overrides;
   `codex models why <id>` explains each knob (rule → value → reason). `--measure` is part 2 —
   this order computes the derived profile only.
5. **F-part / H — the folder and the exit scaffolding**: `models/` (`README.md`, `models.md`,
   `findings.md`, `benchmarks.md`) where the roster tables are generated from `codex models list
   --json` and every claim is dated/sourced (benchmarks/findings may be thin now and are completed
   in part 2); `tests/M3.5-EXIT.md` started with the rows this part can evidence.

## Scope (allowed paths)

`crates/codex-models/**` (roster, profiles, bindings, tuner — new or existing), `crates/codex-graph/**`
(the `models` root), `crates/codex-cli/src/{models_cmd.rs, …}`, `crates/codex-cli/tests/**`,
`models/**`, `seeds/**` (the roster data if it belongs there), `docs/implementation/plans/M3.5-A-D-RESULTS.md`,
record `D0329`, `tests/M3.5-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. `codex models list --json` lists the adopted roster (class, variant, gate results, host fit);
   `models.adopted.<id>` and `models.enlisted.<id>` resolve through the graph.
2. `codex models enlist <id> --profile standard` writes through the gate with consent and
   `codex models unlist` removes it; `models.coverage` reports the served class functions and
   what degrades when a binding is `none`.
3. `codex models bind language.parse.default <id>@<variant>` resolves; `models.effective` shows
   the resolution; binding to an unenlisted id is `E_MODEL_NOT_ENLISTED`, an unavailable variant is
   `E_MODEL_UNAVAILABLE`; a `node.<alias>.…` target resolves to a node path and reports "not
   served locally" without error; `models.language.parse.default = qwen3.5-4b@…` and
   `models.coding.default = node.titan.models.coding` resolve.
4. `codex models tune <id>` derives `models.tuning.<id>` (knobs incl. MoE placement + engram) from
   `models.host.*` and the §30.7 rule table, records version + audit; `codex models why <id>`
   explains each knob; an override is respected and recorded.
5. `models/README.md`, `models.md` present, the roster table matching `codex models list --json`;
   `tests/M3.5-EXIT.md` has the rows this part evidences (1–4, 6, 7), the measured rows marked
   pending part 2.
6. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green (prior suite unchanged); exit doc; record D0329; `## ACK` /
   `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-182 (T186) taken: `crates/codex-models/src/{domain.rs, lib.rs}` +
`crates/codex-models/data/roster.json`; `crates/codex-graph/src/{models.rs, lib.rs, graph.rs}` +
`Cargo.toml`; `crates/codex-cli/src/{models_cmd.rs, cli.rs, main.rs, help.rs}`;
`crates/codex-cli/tests/{m35_models.rs, cli_help.rs}`; `models/**`;
`plans/M3.5-A-D-RESULTS.md`; record D329; `tests/M3.5-EXIT.md`; NEXT-STEPS.

## RESULT

Delivered on `main`; `tests/M3.5-EXIT.md`; `docs/implementation/plans/M3.5-A-D-RESULTS.md`;
record D329; NEXT-STEPS entry added.

- **A** — roster `2026-12-31.1`: qwen3.5-2b, qwen3.5-4b, embeddinggemma-2, jina-code adopted;
  qwen4-35b-a3b candidate (pending gates); `models` mounted as a root (ModelsResolver) with
  `models.adopted.<id>`, `models.enlisted.<id>`, `models.host.*`, `models.tuning.<id>`;
  `codex models list [--json]`.
- **B** — profiles minimal|standard|full; `enlist <id> [--profile …] --yes` / `unlist` through
  the write grant with audit; `models.coverage` ok|degraded|off with what degrades.
- **C** — five binding cells, target parser, resolution function → class → local.default →
  default, `models.effective`, `E_MODEL_NOT_ENLISTED` / `E_MODEL_UNAVAILABLE`, node targets
  reported not served locally (coverage degraded, no error), `bind|unbind|status`.
- **D** — `models.host.*` (probe or CODEX_MODELS_HOST_* override), §30.7 knobs + MoE placement +
  engram, `codex models tune <id>` (state + version + audit, unchanged detection), `[models.tuning.
  <id>]` overrides (source user), `codex models why <id>` (rule → value → reason); `--measure`
  refused as part 2.
- **F/H** — `models/README.md`, `models.md` (generated roster table, checked by test),
  `findings.md`, `benchmarks.md`, `roster_table.py`; `tests/M3.5-EXIT.md` with the pending rows
  marked.
- Tests: `crates/codex-cli/tests/m35_models.rs` (5); `KNOWN_DOMAINS` 18; help registry + root
  page fixture updated for the `models` domain.
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` **1250 passed, 0 failed**.
- Carried: M3.5 part 2 (`eval/coding/`, `codex models bench`, `tune --measure`); node serving
  (M9.0); `E_MODEL_*` codes ride in the message until the proto ErrorCode enum grows them.

