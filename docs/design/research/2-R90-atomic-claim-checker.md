# 2-R90 — Atomic-claim support checking (G-L8): local checker, thresholds, gate design (CR-004)

| Field | Value |
|---|---|
| Item | `CR-004` — atomic-claim support check (2-R72 P2, candidate gate check G-L8) |
| Sprint | B · round `2-R90` |
| Reads | 2-R72 P2/P9, protocol 26 (lingual), protocol 28 (knowledge root), Q110, §25.8 calibration |
| Writes | this report; closes CR-004 as a definition (the measurement is the next CPU task) |
| Date | 2026-12-28 |
| GPU | none; no local measurement yet (see §5) |
| Evidence grade | strong (published benchmarks, three independent summaries); moderate on our thresholds until measured |

## 1. Verdict

- **Checker**: use **MiniCheck** (Tang, Laban, Durrett, EMNLP 2024, `arXiv:2404.10774`) — a small
  sentence-level support model scoring `(evidence, claim) → p ∈ [0,1]`. Two model sizes matter:
  **MiniCheck-Flan-T5-Large (770M)** (best under 1B: 74.7 balanced accuracy on LLM-AggreFact vs
  GPT-4 75.3 and Claude-3-Opus 74.1, beating AlignScore 70.4 by 4.3 pp, at ~400× lower cost) and
  **MiniCheck-DeBERTa-v3-Large / RoBERTa-Large (435M encoder)** for throughput. A 7B variant
  (Bespoke-MiniCheck-7B) exists but is outside our budget.
- **Use it sentence-level** (the model is trained for sentence claims; for a multi-sentence claim
  split first). Feed the claim with a small evidence window (1–3 sentences), max-pool over windows
  if several apply — the NLI literature shows chunk-level scoring degrades badly (mDeBERTa 71 % on a
  whole 300-token chunk vs 91 % on two-sentence windows).
- **Gate**: a **dual-threshold selective rule** chosen on a labelled calibration set at a recorded
  risk level: `p ≥ τ_hi` → supported (accepted); `p < τ_lo` → unsupported (rejected); in between →
  **uncertain** (kept aside, not counted as accepted). The thresholds are data in the gate's record.
- **Not** an LLM-as-judge call: no token, no network, local, repeatable. The 770M model is ~400×
  cheaper than GPT-4 per claim (0.24 USD vs 107 USD on 13K claims in the paper's accounting).
- **Blocker for the measurement**: the host has no `torch`/`transformers` in the system Python
  (3.14); MiniCheck needs a 3.12 venv with torch or an ONNX export. This is a CPU task, queued next.

## 2. Question

2-R72 P2: accepted corpus rows need a check that the claim is actually supported by the evidence
span, locally and cheaply (G-L8). Which model, which threshold, how the gate is wired.

## 3. Findings

**F1 — MiniCheck is the right family.** *Caveat:* protocol 26 records a 2-R72 reading of 65–69 % balanced
accuracy for sub-1B checkers; the MiniCheck paper reports 74.7 for FT5-Large on LLM-AggreFact.
The difference is benchmark subset and thresholding — our own calibration set settles it.

 EMNLP 2024; four variants (RoBERTa-L 0.4B, DeBERTa-v3-L
0.4B, Flan-T5-L 770M, Bespoke-7B); sentence-level `MiniCheck(document, sentence) → [0,1]`;
trained on 21K ANLI + 14K GPT-4 synthetic error instances designed so the model learns to check
each fact and recognise synthesis across sentences; no separate claim decomposition needed at
sentence level. LLM-AggreFact = 11 datasets, balanced accuracy; MiniCheck-FT5 74.7 vs GPT-4 75.3,
Claude-3-Opus 74.1, AlignScore 70.4.

**F2 — Decomposition + contrastive NLI is the 2026 state.** HallDetect (`2608.05823`) pairs
LLM atomic claim extraction with a **DeBERTa-v3-Large (435M) contrastive multi-scale NLI**; one
confident contradiction flags the response; each claim is paired with the source span that best
supports or contradicts it; a fixed, non-autoregressive NLI model is "stable and audit-friendly".
PARCEL (`2610.10971`, ICAIL 2026) labels claims Supported/Refuted/Not-Found (NLI taxonomy) and
shows whole-document evaluation dilutes localized errors. SummaC (TACL 2022) shows sentence
aggregation turns sentence-level NLI into document consistency. RefChecker (`2405.14486`) uses
claim-triplets. **Take**: score at the sentence/atom level against a small window; aggregate by
max; keep a ternary outcome (supported / contradicted / not covered) if the model supports it.

**F3 — Windowing matters more than model size.** NLI models trained on 1–3 sentences fail on long
chunks (mDeBERTa 71 % whole-chunk vs 91 % two-sentence windows, verified by the author). Feed a
window of one to three sentences around the anchor, never the whole page.

**F4 — Selective prediction, calibrated thresholds at a recorded risk level.** The abstention
literature (Know Your Limits, TACL 2026; risk–coverage curves; selective evaluation ICLR 2025)
and a production precedent (`ClickHouse/loom` PR #7800: local grounding checker first, thresholds
chosen at a recorded risk level, abstain below, "a claim no tier decided is undecided") both say:
pick the threshold to hit a target **precision among accepted claims**, report the coverage, and
record the risk level the threshold was chosen for. We already calibrate retrieval the same way
(§25.8 Platt/isotonic, 4 × 40 zero-flip sets).

**F5 — Cost.** 770M FT5 at 13K claims: 0.24 USD vs GPT-4's 107 USD (~400×). On CPU (8 cores, M1)
a 770M seq2seq model is the question — measure; the 435M encoder is the safe CPU choice.

## 4. Gate design (G-L8)

1. **Input**: a candidate accepted claim (subject, predicate, value) and its anchor window (the
   evidence sentences, 1–3, from the source text).
2. **Score**: `MiniCheck(window, claim_sentence)` → p. If the claim has several sentences, split and
   take the minimum; if several windows, take the max per sentence.
3. **Rule** (thresholds stored in the gate record `gate:g-l8`):
   `p ≥ τ_hi` → supported; `p < τ_lo` → unsupported; otherwise **uncertain**.
4. **Outcomes**: supported enters the accepted corpus; unsupported is rejected (with the receipt);
   uncertain is **quarantined** (`provisional`, never counted accepted) and may be re-asked once with
   a bigger window or left for review.
5. **Threshold selection**: a labelled calibration set (see §5), choose τ at a recorded risk level,
   e.g. "precision among accepted ≥ 97 % at maximum coverage", report coverage and error counts;
   re-validate on a frozen holdout (zero-flip sets).
6. **Placement**: after the deterministic name validation and the closed-world gate, before a row is
   counted accepted; not on retrieval (the retrieval score is §25.8's job).
7. **Model runtime**: ONNX export, `ort` (already in DEPENDENCIES) or a small Python side service for
   the pilot; the model digest recorded in the run manifest.

## 5. Measurement plan (CPU, next)

- Environment: Python 3.12 venv (`uv`), `transformers` + `torch`, model
  `lytang/MiniCheck-Flan-T5-Large` (and `MiniCheck-DeBERTa-v3-Large`), ~1–1.5 GB download.
- Set: 300–500 `(window, claim, label)` rows: 150 from the lingual holdout with known support,
  150 mutated (negation, wrong number, wrong subject, entity swap), plus 100 from LLM-AggreFact
  dev (public) — labelled.
- Metrics: precision/recall/coverage at τ, p50/p95 CPU latency per claim, memory; grid over τ.
- Output: `probes/ledger/gate_gl8_calibration.json` + the chosen τ and the risk level.

## 6. Sources

Tang, Laban, Durrett — MiniCheck, EMNLP 2024 (`arXiv:2404.10774`, ACL Anthology 2024.emnlp-main.499);
LLM-AggreFact (11 datasets; leaderboard Dec 2026); HallDetect (`arXiv:2608.05823`);
PARCEL (`arXiv:2610.10971`); SummaC (TACL 2022); RefChecker (`arXiv:2405.14486`);
WiCE (EMNLP 2023); Know Your Limits: abstention survey (TACL 2025/2026);
Trust-or-Escalate / Selective Evaluation (ICLR 2025); ClickHouse/loom PR #7800 (recorded-risk
thresholds); MiniCheck GitHub/HF cards (model variants and the sentence-level note).

## 7. Proposed changes

- protocol 26: G-L8 check defined (this design); the gate record carries the model digest + τ + risk level.
- CROSS CR-004: **answered 2-R90** (definition); the measurement is a CPU task, not a GPU one.
