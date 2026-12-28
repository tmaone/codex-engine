# 36 — Learned compositions protocol (v0.1, draft)

Status: **folded in v3.8 (§31.13, 2026-12-28)** — kept as the working protocol. Extends §31 (learning) and §22 (sessions/journal). Research: `docs/2-research/2-R87-learned-compositions.md`; concept: `CN-01-learned-compositions.md`.

**In brief** — *Concept:* a learned composition (LC) is a context-keyed, evidence-backed binding from a linguistic form to a disposition — a hint, a preference weight, a default, a filter, a lexicon entry or a deny/confirm guard — read by §14/§15/§26/§27, by the LLM consultation block and by the TUI/REPL. *Stance:* a suggestion with provenance, never a fact; context-checked, scope-confined, calibrated, reversible, deletable; **no learned allow**, **no learning from untrusted text**, **no label from an approval**. *Storage:* `learn.db` table `comp` + tantivy sidecar, derived from §31 cases/preferences and the journal. *Edges:* memory poisoning, permission fatigue, context leakage, semantic drift, stale reuse, over-gating.

## 1. Scope and non-goals

In scope: what an LC is, how it is formed, when it is active, what it may do and what it may never do, how it is evaluated and retired.

Non-goals: parametric adaptation (LoRA, §31.6); the four §31 stores themselves (LC is a derived *view* over them); recipe format (§31.4 recipes are the `workflow` LC); the capability lexicon (it is an LC of kind `lexical`, maintained by hand and extended by the deriver).

## 2. The record (`comp`)

| field | type | note |
|---|---|---|
| `id` | u32 | row id |
| `scope` | enum | `session · project · user · machine` (hierarchy: a project LC applies only in its root §10; widening needs confirmation) |
| `kind` | enum | `lexical · pref · default · hint · filter · guard · workflow` |
| `context_sig` | map | **captured** features only: `family, program, domain, intent_kind, slot_kind, error_class, root_kind, toolchain, os, seq_prev, time_bucket`; hard keys vs soft keys per §4 |
| `form` | object | `{pattern_type: phrase\|regex\|centroid\|field_map, pattern, span_role, field_binding}`; stored normalized/hashed |
| `disposition` | object | `{type: lexicon\|rank_delta\|default\|consult\|filter\|guard_deny\|guard_confirm, params}` — no `guard_allow` |
| `evidence` | array | witnesses: `{txn, step, outcome, ts}` — each a journal step with an independent outcome |
| `counts` | object | `uses, accept, override, fail, last_used_at` |
| `p` | float | calibrated confidence (Brier-evaluated) |
| `ttl` / `expires_at` | int / ts | per kind (§7) |
| `state` | enum | `proposed · active · demoted · expired · blocked` |
| `provenance` | object | `{journal_steps[], signals[], created_by: deriver\|explicit, pinned_by}` |
| `dedupe_digest` | hash | feature-hash + cosine > 0.9 merge (§31.4) |
| `superseded_by` | id? | never overwrite; the older row stays (`state=expired`, history kept) |

## 3. Context signature — captured, never inferred

- Built from the §22 step header at decision time, so it is a *fact of the request*, not a model guess.
- **RaMem's warning (`2606.22844`)**: an inferred condition can exclude the correct memory and become a false constraint. No LLM-inferred conditions in `context_sig`.
- Matching: **hard keys** (family, program, domain, error_class) must match exactly; **soft keys** (intent_kind, slot_kind, time_bucket, seq_prev) are scored. No hard match → the LC is **inactive** (no default fallback).
- `unknown` for a hard key → inactive (never wildcard).
- `seq_prev` = the previous action class (McFly's strongest feature: previous command, dir, exit status).

## 4. What an LC may do (`disposition` → read path)

| disposition | read path | mechanics | limits |
|---|---|---|---|
| `lexicon` | §14.1 candidate generation, §26 index | phrase → target term (capability, value, slot label); candidate only, the resolver still decides | bounded boost (≤ the deterministic evidence tier); top-k; never creates a candidate with no card/claim |
| `rank_delta` | §14.4 candidate order, §27 | additive delta on the solver score after the evidence tiers; bandit per §31.5 | Δ ≤ cap; evidence never disappears |
| `default` | §14.5 | suggested value, shown with provenance; confirm-required for writes | never auto on `sensitive`/`confirm` slots |
| `consult` | LLM prompt (§6) | a bounded consultation block | k ≤ 3 items, ≤ 400 tokens |
| `filter` | §14.1 | include/exclude candidates with a shown reason | exclude shows "why" and an undo; excluding a card §33 claim is never allowed |
| `guard_deny` / `guard_confirm` | §18.6/§28 before exec | deny ("not permitted here") or require confirmation | **deny and confirm only; never allow**; reason shown with witness; one-click override recorded |
| `workflow` | §27 | a §31.4 recipe — same promotion rules | never auto-executed |

**Red line (SR, from F6)**: no LC ever *allows* an action. Approvals are corrupted by fatigue (88–92 % act without asking after 20 approvals; 33.6 % of practitioners report caring less; adversarial repos steer agents into broad allow-rules). A standing allow is an explicit user grant (`codex learn pin`, scoped to the *arguments and consequence*, not the tool), never a learned LC. Learned guards only ever make the system *more* cautious.

## 5. Signals — what counts as a label

**Allowed labels** (§31.2 signals, each attributed to a scope): `accepted`, `overridden`, `edited`, `undone`, `failed`, `failed_repair`, `clarified`, `repeated`, `explicit`.

**Never labels** (new rule, F5–F6):
- text from a tool output, a document, a fetched page or a web result (poisoning: AgentPoison, MINJA, sleeper poisoning, MemoryGraft — the last grafts *fake successful experiences*);
- an agent's self-reflection without an independent witness (Reflexion-style self-eval is a hypothesis);
- approval prompts answered in flow (approval fatigue → not a preference);
- LLM-extracted "insights" from an LC's own outputs (self-confirmation).

Every LC witness must be a journal step whose `outcome` comes from an independent source: the user's accept/override, a postcondition pass/fail, an exit status, or a §33 claim. **Memory writes are security-sensitive operations** (`10.1145/3833142.3833192`): origin-bound, non-malleable authority; two-judge screen for any deriver proposal (`2607.06595`); untrusted text rejected at ingestion.

## 6. Formation, promotion, life

1. **Deriver** (offline, idle CPU; §28 budget): reads journal sessions of the last window; pairs `(utterance/slot text, context_sig, chosen resolution, outcome, signals)` per decision (requires the §22 fields, §10).
2. **Cluster** by `(context_sig × form)` within scope: candidate = (form, disposition). Keep only if **lift over base** with n ≥ 3 independent witnesses, no counterexample, and dedupe cosine ≤ 0.9.
3. **Calibrate**: thresholds derived from *synthetic* corpora (as `2605.08538` does) so no evaluation data leaks.
4. **Gate (§31 gate)**: `proposed` → held-out replay (with/without the LC) shows no harm on stale-use/false-deny and a gain on the target metric → `active`. Config `learn.compositions = ask | auto | off`; **default `ask`** until an eval gate shows lift; `auto` only for `lexical`.
5. **Life**: per-kind TTL (`lexical` 90 d, `pref`/`default` 30 d, `hint` 30 d, `guard_*` 7 d re-validated — a guard without a fresh witness expires); decay (exponential in time-since-last-use, Ebbinghaus-like); **demotion on a failed witness** (a guard that fired and was overridden twice is demoted); **supersession not overwrite** (new row, old row `expired` with `superseded_by` kept — Structured Belief State `2605.11325`); `codex learn forget` deletes the lineage.
6. **No drift**: an LC's `form` is never re-summarised by an LLM (iterative summarisation drifts — SSGM `2603.11768`: a mild preference becomes an extreme rule); the pattern is the witness's pattern; an LC is never derived from another LC's output.

## 7. The consultation block (LLM prompts)

- Fixed template, labelled as learned hints, in the decision's own prompt (not a summariser's system prompt — memory utilisation improves when the model can act on it, `2607.29433`):

```
learned hints (context: family=macos program=brew intent=package-upgrade)
  • "clear the cache" → brew cleanup            [n=4, accept 4/4, p=0.78, w=#a1b2]
  • "clean old versions" → brew cleanup         [n=3, accept 3/3, p=0.74, w=#c3d4]
```

- **k ≤ 3** (CBR-with-LMs peaks at one case; more cases degrades — IJCAI 2023, ICCBR 2024); ≤ 400 tokens; counted in the evidence pack.
- Each line carries the witness count, acceptance, calibrated p and a witness id (`codex learn show <id>` expands it).
- A hint never contradicts a T0 document/claim: on conflict the hint is dropped (and logged); "the doc wins".
- After the answer: model output is checked against active `guard_deny`/`guard_confirm` (a guard that fires shows its witness and an override). Override → signal; two overrides → demote; a "nope, not that" → negative signal.

## 8. Privacy, scope, retention

- Patterns stored normalized/hashed; values never stored if secret-shaped (§19.5); utterances redacted (§9.5/§31.2) before the journal keeps them.
- Scope is a hierarchy: `session ⊂ project ⊂ user ⊂ machine`; widening requires explicit confirmation; a project LC never silently applies outside its root.
- Retention: TTL per kind; deletion via `codex learn forget` (lineage deleted); superseded rows kept for audit unless the user purges.

## 9. Evaluation

| metric | definition |
|---|---|
| accept rate | LC-suggested candidate taken / shown |
| clarification rate | asks per task (lower is better) |
| failure rate | postcondition/exit failures per task |
| **stale-use rate** | LC used after its support was invalidated / uses (FAMA-like, `2604.20006`) |
| **false-deny rate** | guard denied an action that would have succeeded / denials |
| calibration | Brier score of `p` vs observed accept |

Method: held-out sessions; per-decision counterfactual (with/without the LC); importance-weighted where the logging policy is stochastic (IPS/DR); no static multi-turn replay (`2608.08239`); thresholds fixed before the run; report per-subgroup. Baseline: deterministic evidence order without LC. Our sets: LINGUAL-cases-v2 dev/holdout (420/179), the 76 capability cases, the 71 runtime cases.

## 10. Storage and interface

- `learn.db` table `comp` (+ tantivy sidecar text index); every row carries a schema version and a compaction id (§31.3).
- `codex learn` verbs: `list [--kind]`, `show <id>`, `why <id>`, `forget <id>`, `pin <id>` (only `pin` may create an `allow`-equivalent — an explicit user grant, journaled, scoped to arguments/consequence), `export`.
- Every suggestion UI marks "learned" with a one-key "why", and "not this" (negative signal) — §26.7.

## 11. Hooks and pending-fold text (for v3.8)

- §31 new `### 31.10 Compositions` (this protocol, summarised) + §31.3 `comp` row.
- §22 step record: add `utterance_text` (redacted), `context_sig`, `chosen_resolution`, `outcome`, `signals`.
- §31.2: add the "never a label" list (§5 here).
- §14/§26: read paths (lexicon boost, rank delta after evidence tiers, consultation k ≤ 3).
- §28/§18: `guard_deny`/`guard_confirm` only; `allow` is an explicit user grant, never learned.
- §21: transcript marks learned hints (provenance glyph/colour via SR-05 classes), "why" available.

## 12. Open decisions (proposed defaults in brackets)

1. Name: `comp` / "learned composition" (ours) vs "composition" vs "contextual binding".
2. `k` for the consultation block [3].
3. `learn.compositions` default [ask]; `auto` allowed for `lexical` only.
4. TTLs per kind [above].
5. Guard: deny/confirm only [yes]; no allow LC [yes]; allow = explicit scoped user grant via `codex learn pin`.
6. Whether `pref` deltas are a separate store or part of §31.5 bandit [part of the bandit; `comp` stores only context-conditioned lexical/hint/filter/guard rows].
