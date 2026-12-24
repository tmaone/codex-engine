# 2-R31 — Confidence calibration: is the ordinal bucket enough, or does a numeric score beat it?

| Field | Value |
|---|---|
| **Status** | measured; deterministic only (no model run); answers protocol `23` §7.1 **Q9** and owns `23` §2.13 `confidence` |
| **Question** | Q9: is the ordinal `high \| medium \| low` enough, or should a numeric score be derived from source agreement? |
| **Basis** | `CENSUS-strings-macos.json` + `CENSUS-strings-linux.json` + `CONF-strings-macos-tokens.json` (2-R28 probe re-run with the per-binary token list), `CENSUS-completions.json`, `CENSUS-mandoc.json`, `CONSENSUS-*`, `DESC-score.json`, `DESC-gate.json` (2-R30), `EVAL150-2B-p2gate.jsonl` |
| **Artifacts** | `docs/2-research/data/program-surface/CONF-*.json`; `docs/3-implementation/dataset-harness/conf_scan_macos.py`, `conf_features.py`, `conf_fit.py`, `conf_consistency_desc.py` |
| **Feeds** | protocol `23` §2.13 (confidence record), §4.5 stage 4 (agreement), §7.1 Q9 (`2-R31` pointer at §1.2 of `2-11`) |

## 1. Verdict

**Neither the protocol's ordinal as written nor a raw source count survives measurement; a calibrated
numeric score does, but its margin over the best ordinal is modest and its weights do not transfer
between platforms.**

1. The obvious 3-bucket ordinal by source count (`n_sources` = docs + completions + mandoc OPTIONS,
   1 / 2 / ≥3) is **not monotone** on macOS: 33.3 % / 67.0 % / **7.5 %** observed hit rate. The ≥3
   bucket is the *worst* because macOS completions are GNU-variant documents (2-R28: 8 % binary
   match) — a third source that is half a different program's vocabulary is an anti-signal, not
   extra evidence. Brier 0.201 vs 0.219 for a constant.
2. A corrected ordinal (count only *doc* sources: man and help) is monotone and reaches Brier
   **0.172** on macOS. The fitted logistic score reaches **0.168**; the **evidence-profile lookup**
   (the smoothed observed rate of the exact source-membership vector) reaches **0.159**. The numeric
   representation therefore wins, but the honest size of the win is 0.172 → 0.159 (≈ 8 % relative),
   not the 0.201 → 0.159 (21 %) the naive count would suggest.
3. The score must be **per platform and per field class**: the macOS weights applied to the Linux
   sample score *worse than a constant* (Brier 0.270 vs 0.250).
4. For **description fields** the numeric support score does not separate anything yet: 2B `synth`
   support is median 0 on thin and normal docs (mean 3.7 % strict, 8.3 % loose) and the 0.8 gate
   keeps 10.9 % of sentences and 33/50 docs at 0 words (`DESC-gate`). The gate is binary in effect;
   a continuous confidence would be false precision.

**Recommendation: store both, with the score authoritative and the bucket derived** —
`confidence: {score, bucket, basis[], calibration}` (§5). The bucket stays the protocol's
`high | medium | low` enum, derived from score thresholds by the calibrated bands, never computed
by counting sources.

## 2. Unit, truth and limitations

**Unit.** `(family, program, long option name)`, long names only (`--[a-z][a-z0-9-]{2,}`): that is
the only shape the `strings` regex admits, so short options and mixed-case names cannot be
truth-tested and are excluded.

- macOS: 9,959 pairs from 1,562 programs (3,222 positive, **32.4 %** baseline hit rate).
- Linux: 1,115 pairs from the 2-R28 sample (ubuntu/fedora/alpine, 50 programs each; 558 positive,
  **50.0 %** baseline).

**Truth.** `token ∈ strings -a(<binary>)` of the shipped executable. This is presence in the
compiled artifact and is **recall-limited** (matcher only sees lowercase `--long` string literals;
`long_options` tables without dashes are invisible), so every hit rate here is a **lower bound** on
"the binary really implements this name". Two corrections to how the evidence has been quoted so
far:

- the 64.1 % figure of 2-R28 is **token precision** (3,086 documented of 4,817 binary tokens), not
  a recall of documented names; the measured name-level hit rate is **32.4 %** of 9,959 documented
  long names;
- Linux truth is distorted by multicall binaries (busybox, uutils coreutils, gpg+gpgv merge): a
  token in the binary may belong to a sibling utility, so Linux "hits" overstate realisation.

**Features** per pair: `in_man`, `in_help` (OPT_RE over `programs/<p>/man|help`), `in_comp`
(zsh/fish/bash completion record, `census_completions` parsers), `in_mopt` (mandoc `-T tree`, tokens
in an `OPTIONS` section/subsection), `in_mall` (mandoc tree, any section), `parsed` (mandoc OPTIONS
item or completion record = structural; else regex-only), `has_desc`, `arity` (completion record),
`cons_k` (other families of the 9 whose docs list this name for the same program), `fam_n`
(families shipping a program of this name). `cons_class_k` is carried in the pair files but is null
on macOS (the BSD class is a singleton there) and too sparse to fit.

## 3. Reliability tables (macOS, truth = strings hit)

Baseline 32.4 % (n = 9,959). Δ is vs baseline.

| Feature bucket | n | hit rate | Δ (pp) |
|---|---:|---:|---:|
| `n_sources` = 1 | 7,814 | 33.3 % | +0.9 |
| `n_sources` = 2 | 766 | 67.0 % | +34.6 |
| `n_sources` ≥ 3 | 1,379 | **7.5 %** | −24.9 |
| `parsed` (structural) | 2,432 | 23.9 % | −8.5 |
| `regex` only | 7,527 | 35.1 % | +2.7 |
| `has_desc` = 1 | 1,812 | 17.4 % | −15.0 |
| `arity` known | 628 | 18.8 % | −13.6 |
| `cons_k` = 0 | 6,918 | 31.5 % | −0.9 |
| `cons_k` = 1 | 490 | 26.3 % | −6.1 |
| `cons_k` = 2–3 | 490 | 62.2 % | +29.9 |
| `cons_k` ≥ 4 | 2,061 | 29.5 % | −2.9 |
| `fam_n` = 1 | 5,825 | 33.1 % | +0.7 |
| `fam_n` = 2–4 | 1,266 | 38.9 % | +6.6 |
| `fam_n` = 5–8 | 1,640 | 38.0 % | +5.6 |
| `fam_n` = 9 | 1,228 | 14.7 % | −17.7 |

The single-source features are **not** additive evidence; the source *identity* dominates and two of
them point the wrong way on macOS (`comp` and `has_desc` come from the GNU-variant completion files).
The evidence-profile table is the honest form of this result (macOS, n ≥ 10 profiles):

| Source profile | n | hit rate |
|---|---:|---:|
| `man+help` | 383 | **97.1 %** |
| `help` | 5,192 | 34.1 % |
| `man` | 600 | 68.8 % |
| `comp` | 1,398 | **2.1 %** |
| `help+comp` | 377 | 69.0 % |
| `man+mandoc_opt` | 164 | 70.1 % |
| `man+help+mandoc_opt` | 78 | 87.2 % |
| `help+mandoc_opt` | 74 | 79.7 % |
| `mandoc_opt` only | 241 | 8.7 % |
| `man+comp` | 43 | 2.3 % |
| `none` (mandoc text only, not OPTIONS) | 1,352 | 6.4 % |

`man+help` is the only profile above 90 %; `comp`-only names on macOS are essentially noise, and
`help`-only names (the largest profile) sit at one third.

**Linux** (truth = strings sample, 1,115 pairs): `n_sources` 1 → 46.2 % (n = 1,035), 2 → 100 %
(n = 80, no ≥3 bucket); `help+comp` 79/79; `comp`-only 19.8 %; `cons_k` 1 → 13.5 % (n = 89).
The direction matches macOS for completions; the sample is too small for a weight set.

## 4. Score vs ordinal — cross-validated (5-fold, fold = md5(family|program|name) % 5)

Brier score, lower is better:

| Predictor | macOS (n = 9,959) | Linux (n = 1,115) |
|---|---:|---:|
| constant (base rate) | 0.2189 | 0.2500 |
| ordinal 3-bucket by `n_sources` (protocol as written) | 0.2011 | 0.2315 |
| ordinal 3-bucket by doc sources (`man`+`help` only) | 0.1723 | 0.2436 |
| logistic v1 (single `n_sources` count) | 0.1813 | 0.2186 |
| logistic v2 (source-identity terms) | 0.1677 | 0.2199 |
| **evidence-profile lookup** (smoothed empirical rate) | **0.1589** | 0.2264 |

Cross-platform transfer of the weight vector: macOS weights on Linux **0.2704** (worse than the
0.25 constant); Linux weights on macOS **0.2815**. Weights are platform-local.

Calibrated bands over the CV score (macOS, profile lookup; 5 display levels, 3-level enum):

| 5-level band | score range | n | observed | 3-level enum |
|---|---:|---:|---:|---|
| very-high | ≥ 0.90 | 383 | 97.1 % | high |
| high | 0.65–0.90 | 1,304 | 71.0 % | high |
| medium | 0.40–0.65 | 19 | 57.9 % | medium |
| low | 0.10–0.40 | 5,318 | 33.5 % | low |
| very-low | < 0.10 | 2,935 | 4.5 % | low |

The 3-level collapse is high (≥ 0.65) 77.0 % observed, medium (0.40–0.65) 57.9 %, low (< 0.40)
23.2 %. Band counts are lumpy because the profile lookup is discrete (16 profiles carry 99.4 % of
rows); the logistic v2 gives the smooth version of the same ordering and is the fallback.

## 5. Internal-consistency cross-check (no external truth)

`EVAL150-2B-p2gate.jsonl` (2B P2, post-gate) vs the deterministic doc-regex set of the same file
(rendered with `mandoc -T ascii` for man pages). n = 150 docs (50 man / 50 help / 50 sub).

| Kind | docs | mean precision | median recall | docs with precision 1.0 | docs with no deterministic name |
|---|---:|---:|---:|---:|---:|
| man | 50 | 0.59 | 0.63 | 25 % | 26 % |
| help | 50 | 0.95 | 0.97 | 66 % | 14 % |
| sub | 50 | 0.99 | 1.00 | 89 % | 22 % |
| all | 150 | 0.86 | 0.90 | 62 % | 21 % |

Two readings. (a) Where the deterministic source exists, a model list that passes the gate agrees
with it 95–99 % of the time on help/sub — the gate is doing what it claims, and the model adds no
new names there. (b) **21 % of the 150 docs have no deterministic option name at all**: those are
the only docs where the model is the sole source, and they must stay `low` regardless of model
confidence. The man figure (0.59) is partly a renderer mismatch (the eval text source is a custom
rendering, `mandoc -T ascii` is a second renderer) and is reported as a lower bound, not as a model
defect.

## 6. Description fields — support score distribution (2-R30 sample, n = 50)

Sentence-support: content tokens found in the doc; sentence supported at ≥ 0.8; `floor`/`expanded`
are verbatim extracts (support 1.0 by construction, no variance to calibrate).

| Doc bucket | n | synth strict median | synth strict mean | synth loose median | docs with ≥ 0.8 sentences |
|---|---:|---:|---:|---:|---:|
| thin | 11 | 0.0 % | 0.0 % | 0.0 % | 0 % |
| normal | 31 | 0.0 % | 3.2 % | 0.0 % | 23 % |
| long | 8 | 13.3 % | 10.7 % | 33.3 % | 75 % |
| all | 50 | 0.0 % | 3.7 % | 0.0 % | 26 % |

`DESC-gate`: at the 0.8 threshold 10.9 % of sentences are kept, 33/50 docs keep 0 words and 0 docs
reach 400 words; at 0.5, 45.7 % of sentences and 11 docs keep 0 words. So support does not separate
doc kinds — it fails almost everywhere and slightly less on long docs. **A numeric support score is
the right gate input but not a usable confidence field for `description_synth` today**: the
honest representation is the binary gate (`passed`) plus the ratio, with `pending` on failure.

## 7. Recommendation

### (a) Representation — numeric score, ordinal bucket derived, never counted

`confidence: {score, bucket, basis[], calibration}` where `score ∈ [0,1]` is a **calibrated
probability that the value is realised in the program itself** (for option names: present in the
shipped binary), and `bucket ∈ {high, medium, low}` is read from the score, not computed from
sources. The 5-level display band rides along for UI granularity.

**Score source (primary) — evidence-profile lookup.** Build the source-membership vector
`(in_man, in_help, in_comp, in_mopt)`; look up the per-platform smoothed rate
`(hits + 5·base) / (n + 5)` from `CONF-calibration.json` → `profile_table`. Covers 99.4 % of macOS
rows. For an unseen/rare profile (n < 30) fall back to the logistic.

**Fallback formula (macOS, weights from the full-fit, features capped then scaled):**

```
p = min(in_man + in_help, 2) / 2          # doc sources
score = sigmoid(
    -3.5499
  + 6.0569 * p
  - 2.2085 * in_comp                       # GNU-variant on macOS => negative
  - 0.2307 * in_mopt
  + 1.4597 * parsed                        # structural parse exists
  + 1.0031 * has_desc
  + 0.4771 * arity
  + 0.0784 * min(cons_k, 6) / 6
  + 0.1979 * min(fam_n, 9) / 9 )
```

Linux weights (n = 1,115, **provisional — do not ship**): intercept −5.9609, `docs_sources`
11.5034, `in_comp` 0.4499, `in_mopt` 2.6149, `parsed` 3.0647, `has_desc` 2.5472, `arity` 3.4225,
`cons_k` −2.8509, `fam_n` 3.2036. They are unstable (consensus and arity hang on single rows) and
only look usable because the Linux truth sample is 1,115 pairs from 3 families.

**Bucket thresholds** (from the calibrated bands, macOS): `high` ≥ 0.65, `medium` 0.40–0.65, `low`
< 0.40. Display bands: very-high ≥ 0.90, high 0.65–0.90, medium 0.40–0.65, low 0.10–0.40,
very-low < 0.10. The protocol enum keeps 3 values; the score is stored alongside so a future
re-band is a view change, not a re-derivation.

**Special cases.**
- `description_synth`: no numeric confidence — `gate.passed` + `sentence_support`; `pending` on fail.
- `description` (extractive floor): `high` (support 1.0 by construction), score 1.0 with
  `basis: ["span-backed"]`.
- model-only residue (no deterministic source, the 21 % of docs in §5): `low`, score from
  `in_comp`/`in_mopt` alone or the logistic floor — never `high` on model agreement alone.
- `undocumented_candidates[]`: not a card option (D167); if scored at all, it is `cons_k`-only and
  capped at `low`.

### (b) Where the score comes from at build time

Sources that must exist for the option-name score: the program's man pages (mdoc/man, rendered for
the tree parse), the help capture, the completion spec(s) with shell detected, and — for `cons_k` /
`fam_n` only — the other families' doc sets (already in the snapshot). Mandoc and the completion
parsers are the same versions used by the census (`census_mandoc.parse_tree`,
`census_completions.parse_zsh|parse_fish|parse_bash`); the calibration table is keyed by
`calibration: "conf-v1"` and per family. The score needs **no** model and no strings probe at build
time; the strings probe is the truth source used to *fit* the table.

### (c) Storage per field record

```json
"confidence": {
  "score": 0.94,
  "bucket": "high",
  "basis": ["man", "help", "mandoc_opt"],
  "calibration": "conf-v1",
  "profile": {"in_man": 1, "in_help": 1, "in_comp": 0, "in_mopt": 1,
              "parsed": 1, "has_desc": 0, "arity": 0, "cons_k": 2, "fam_n": 6}
}
```

`basis[]` lists the source ids that produced the value (the §2.13 `sources[].kind` vocabulary);
`profile` is the feature vector so the score is recomputable without re-parsing; `calibration`
names the table version. This is additive to `23` §2.13's `confidence` string: the old enum moves
to `confidence.bucket`, existing consumers read the same three values.

### (d) What would falsify the formula / trigger re-calibration

- **New family or new source kind**: the profile table is per platform; a new family's rates must
  be fitted before it can carry a score, and an *unfitted* family scores only via a documented
  default (its doc-source ordinal: 1 → low, 2 → medium) with `calibration: "uncalibrated"`.
- **Drift**: if a fresh snapshot's observed hit rate for any profile with n ≥ 30 moves more than
  5 pp from the table, or if the profile-lookup Brier is no longer below the corrected 3-bucket
  ordinal by ≥ 0.005 on a held-out sample, the table is stale → refit before writing scores.
- **The numeric score earns nothing if** the corrected doc-source ordinal comes within 0.005 Brier
  of the profile lookup (today: 0.1723 vs 0.1589, gap 0.0134), or if a downstream consumer only
  ever reads `bucket` and the calibrated bands are not better than the 3-bucket by ≥ 5 pp in
  separation. In that case drop to the ordinal and keep `basis[]` only.
- **A parser change** (`census_completions` shell parsers, mandoc tree rules) invalidates the
  `in_comp`/`in_mopt` columns → bump `calibration` to `conf-v2` rather than editing v1.

## 8. Confidence and what would change it

- **High** on the macOS measurements: 9,959 pairs, binary-level truth, deterministic features, 5-fold
  CV. High on the two corrections to the quoted evidence (32.4 % name hit rate vs 64.1 % token
  precision; source count non-monotone).
- **Moderate** on the recommendation strength: the numeric win over the *corrected* ordinal is
  ≈ 0.013 Brier. It is a real ordering gain but not a precision gain; if the owner only wants a
  filter, the corrected ordinal plus `basis[]` would be defensible.
- **Low** on anything Linux: 1,115 pairs, multicall truth, no ≥3 bucket, non-transferable weights.
  Needs a larger strings sample (or per-binary capability) before a Linux weight set exists.
- **What would change it**: a bigger truth set that raises the baseline (e.g. per-binary getopt
  parsing instead of `strings`), a Linux truth that separates multicall utilities, or a completion
  source that is verified against the host's own binary (macOS completions being the only
  anti-signal today).

## 9. Files

| File | Content |
|---|---|
| `data/program-surface/CONF-strings-macos-tokens.json` | per-binary `strings` long tokens (1,562 programs, 4,817 pairs; matches `CENSUS-strings-macos.json` counts exactly) |
| `data/program-surface/CONF-pairs-macos.json` / `CONF-pairs-linux.json` | unit table with features + truth (9,959 / 1,115 rows) |
| `data/program-surface/CONF-calibration.json` | reliability tables, profile tables, Brier comparisons, weights, bands, transfer test |
| `data/program-surface/CONF-consistency.json` | EVAL-150 model-vs-deterministic agreement |
| `data/program-surface/CONF-desc-score.json` | description support distributions per doc bucket + gate thresholds |
| `dataset-harness/conf_scan_macos.py` | strings cache (same regex as `census_strings_macos.py`) |
| `dataset-harness/conf_features.py` | feature table builder (`macos` / `linux`) |
| `dataset-harness/conf_fit.py` | calibration statistics and fits |
| `dataset-harness/conf_consistency_desc.py` | steps 3 and 4 |

## 10. Proposed change list (for the next protocol/edits)

1. `23` §2.13: `confidence` becomes the object of §7(c) above; `bucket` keeps the existing enum.
2. `23` §4.5 rule 1: "≥2 sources agree → high" is **false on macOS** — replace with the calibrated
   score; explicitly demote `comp`-only on macOS (`comp` is a GNU-variant document, 2 % match).
3. `23` §7 Q9 → answered by this report; cite `2-R31` in `2-11` §19 and `verification-log` (`IR-V`
   row: source count 3-bucket non-monotone 33 %/67 %/7.5 %; profile lookup Brier 0.159 vs 0.201).
4. `23` §2.4/§6: `description_synth` confidence is `gate.passed` + `sentence_support`, not a score.
5. Add a `confidence.calibration` field so a re-fit is a version bump, not a schema change.
