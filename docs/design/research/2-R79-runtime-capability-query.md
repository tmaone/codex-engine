# 2-R79 — Runtime capability query (protocol 34 at the runtime)

| Field | Value |
|---|---|
| **Item** | Task 2-R79 (single) — the **capability query interface**: a deterministic (no model) runtime over the protocol 34 capability layer — `resolve(id \| verb×object \| free text)`, lexical NL → capability id with abstain, `how <capability> [--family F]` (concrete invocation template from the op matrices, else subcommand + card options), `levels <capability>`, `list --landscape`, plus a 76-case intent eval |
| **Status** | **complete** — `probes/runtime/capability.py` indexes **195 capability records** (20 packages ops, 40 system = 10 service actions + 4 knob ops + 26 correspondence candidates, 53 programs classes, 39 development classes, 10 engine verbs, 82 curated-only records; **7,361 member records**, **25 id aliases**; index build 37 ms). Eval: **hit@1 87.5 % / hit@3 90.3 % / abstain 6.9 %** overall; authored NL 22/22 and program-shaped 25/25 at hit@1, **held-out paraphrases 64.0 % hit@1** (20 % abstain); controls 4/4 abstain; `how` top-implementation **86/91 = 94.5 %**; e2e 92.5 %; latency **median 1.5–2.0 ms, p90 1.9–3.5 ms** (no model, no VM, 5 JSON stores) |
| **Basis** | protocol `34` (§1 record, §3 levels, §4.2 derivation, §11–§12 built instances), `31` (curated 89: `curated_bridges.json`, `CAP-gaps.json` `status_by_capability`), `28` (claims/`cli.py`), `23` (cards v1.2 `subcommands[]`), `2-R73` (`CAPOP-managers.json`), `2-R75` (`CAPCENSUS-programs/system`), `2-R78` (`CAPCENSUS-dev/engine`), spec v3.7 §33/§34, `2-R41`/`2-R44` runtime numbers |
| **Artifacts** | **new:** `probes/runtime/capability.py`, `probes/runtime/capability_cases.py`, `probes/runtime/capability_eval.py`; `docs/2-research/data/program-surface/RUNTIME-capability-results.jsonl` (76 rows), `RUNTIME-capability-summary.json`; this report. **modified:** `probes/runtime/README.md`, `docs/3-implementation/34-capability-accounting-protocol.md` (§13) |
| **Ledger** | unchanged — the query reads the stores (no new claims; capability subjects already carry 13,249 claims in `capability-ops/2026-12-26` + `capability-census/2026-12-27{,b}` + `capabilities/2026-12-26`) |
| **Date** | 2026-12-27 |

---

## 1. Verdict

**1. The capability layer is queryable at the runtime, deterministically.** One module builds an
in-memory index from the five built stores plus the protocol 31 curated 89 and answers the four
questions the protocol's §2 promised, without a model: *which capability* (`resolve`/`intent`),
*how* (`how`), *at which level* (`levels`), *what exists* (`list`). 195 capability records —
`packages` 20, `system` 40, `programs` 53, `development` 39, `engine` 10, and 82 records that
carry the curated layer (40 shared with a census class, **42 curated-only**: the fine-grained
curated ids the census does not define; 20 curated ids alias into a census class) — with 7,361
member records (programs 5,095 · development 806 · packages 260 · curated 712 · system service 90
· system knob 164 · system candidates 234). Index build 37 ms; a query is 1.5–2 ms median.

**2. Resolution works; the authored set is perfect and the held-out set is honest.** 76 cases:
22 authored NL phrases (the owner's examples plus close variants), 25 program-shaped queries
(`apt-get install nginx`, `systemctl restart nginx`, `tar -xzf …`, `grep -rn …`, `sysctl -w …`),
**25 paraphrases written after the lexicon was frozen** (vocabulary the cue table does not
contain) and 4 abstain controls.

| kind | n | hit@1 | hit@3 | abstain |
|---|---|---|---|---|
| NL (authored) | 22 | **100.0 %** | 100.0 % | 0 % |
| program-shaped | 25 | **100.0 %** | 100.0 % | 0 % |
| paraphrase (held-out) | 25 | **64.0 %** | 72.0 % | 20 % |
| controls (must abstain) | 4 | — | — | **4/4 abstain** |
| **all answerable** | **72** | **87.5 %** | **90.3 %** | **6.9 %** |

`how`: 86/91 top-implementation checks match the expected op-matrix cell / canonical member
(ubuntu 46/49, macos 17/19, every other family 100 %); end-to-end (capability hit **and** `how`
right) 49/53 = 92.5 %. The authored 100 % is not a generalisation claim: the cue table is written
from the same census definitions the cases were phrased from. The held-out number (64 % hit@1,
20 % abstain) is the honest measure of the structural scorer alone (verb synonym + object noun +
idf-weighted definition overlap).

**3. Abstention holds.** Threshold 1.7: four out-of-scope controls abstain
(`do something useful with the files in this directory`, `make the system faster`, `fix it`,
`handle the thing I asked about earlier` — best scores 1.17 / 1.38 / 0.00 / 1.00). Five held-out
paraphrases also abstain rather than guess (score 0.36–1.52), and one (`rsync -av …`) abstains
outside the eval because the census has no `rsync` class — the correct answer for an unknown
capability is silence, not a substitute.

**4. `how` produces the concrete invocation.** From the op matrix: `apt-get install --yes <pkg>`
(the cell's `non_interactive` flag inserted before the first placeholder), dry-run variant
`apt-get install --simulate <pkg>`, privilege, key options, level, status; 10 manager families for
`install-package` (ubuntu/debian `apt-get`, fedora `dnf5`, opensuse `zypper`, arch `pacman`, nixos
`nix-env`, gentoo `emerge`, alpine `apk`, macos `brew`). From the system matrix: `systemctl restart
<unit>` / `launchctl unload <plist> && launchctl load -w <plist>` / `rc-service <svc> restart`;
knob ops return every applicable knob family for the host (ubuntu `knob-persist`: `sysctl.d`
present, `sysctl -p` partial, `options …` modprobe, `CONFIG_<SYM>=y` kconfig). For programs and
development the top implementation is the curated canonical member when the capability has one
else the most-shared census member, with the member's subcommand token and up to 5 card options
(schema v1.2 `subcommands[]` when the token matches a captured sub-command, else top-level
options ranked by label overlap); the engine landscape answers with `implemented_in` + evidence.
195 ids × 10 families = 1,950 `how` calls, 0 errors.

**5. The query exposes gaps it cannot paper over** (§5): the paraphrase/lexicon gap, a noisy
programs census for `print-file` (no `cat` member; top member `df`), the curated 89's 8-family
baseline (alpine is absent → canonical nominated as a gap), a curated-layer question on macOS
`sha256sum` vs `shasum`, and duplicate capability ids for one intent across layers.

---

## 2. Interface

```
python3 probes/runtime/capability.py resolve <id | "verb object" | "free text"> [--family F] [--json]
python3 probes/runtime/capability.py intent "<NL text>" [--top N] [--json]
python3 probes/runtime/capability.py how <capability | NL text> [--family F] [--json]
python3 probes/runtime/capability.py levels <capability | NL text> [--json]
python3 probes/runtime/capability.py list --landscape packages|system|programs|development|engine|curated
python3 probes/runtime/capability.py eval [--write]
```

`resolve` returns the capability id, `verb × object`, `domain`, `landscapes`, the definition, the
level per family + `level_census`, `preconditions`, `effects`, `config_surface`, `equivalents`
(full / partial / no_equivalent + delta), `members` per family (ranked, capped at 25 with counts),
the op-matrix `details` (cells with form, token, kind, status, confirm, key options,
non-interactive, dry-run, privilege, config, evidence) and `evidence` (store file refs + claim
source ids). `capability:<id>` resolves directly; ids the protocol 31 layer defined and the census
subsumed alias to the census class and are reported in `requested`/`aliases`.

## 3. Index composition

| landscape | store | records | members | notes |
|---|---|---|---|---|
| packages | `CAPOP-managers.json` | 20 ops | 260 (20 cells × hosts) | 10 managers; family → high-level manager (apt, dnf, zypper, pacman, emerge, nix-env, apk, brew); level = highest level among the family's manager cells; preconditions/effects/config union across cells |
| system | `CAPCENSUS-system.json` | 10 service actions + 4 knob ops + 26 candidates | 90 + 164 + 234 | service cell status → L1/L0 (derived, stated); knob cells carry the census level; candidates carry design status (no level claimed) |
| programs | `CAPCENSUS-programs.json` | 53 classes | 5,095 | `by_family` levels L1/L2, L0 negatives with reason |
| development | `CAPCENSUS-dev.json` | 39 classes | 806 | joins the programs class where the id is shared (2 classes) |
| engine | `CAPCENSUS-engine.json` | 10 verbs | 0 (profiles) | levels per profile slim/standard/max, `spec-tier-design` |
| curated | `curated_bridges.json` + `CAP-gaps.json` | 89 ids → 82 records (20 aliased into census classes) | 712 (89 × 8 families) | per-family member + status + equivalence; levels derived (as_shipped/by_equivalent → L1, gap/no_equivalent → L0), basis stated |

175 of 195 records carry levels; the 20 without are system correspondence candidates whose level
is not claimed by the census. Aliases: 25 (20 curated-subsumed ids, 1 self, 4 `alias_of` from the
correspondence candidates — `kernel-module-list → kernel-module-control`, `network-interface →
net-interface-config`, `system-knob → knob-get`, `user-list → list-users`).

## 4. Resolution method (deterministic, no model)

1. **Id** — `capability:<verb>-<object>` (exact, then alias, then case-folded).
2. **verb × object** — exact id, else the record whose `verb`/`object` (or object synonym) matches
   uniquely.
3. **Free text** — score every record, sum of:
   - verb: the record's verb is in the query's canonical-verb set (85 verbs, curated surface
     forms) or its stem is a query token → **+1.0**;
   - object: the record's object is in the query's canonical-object set (44 objects) or its stem
     is a query token → **+0.8**;
   - definition overlap: idf-weighted share of query tokens present in the record's document
     (definition + id tokens + curated names) → **up to +1.2**;
   - cue phrases: 832 curated phrases over 157 capabilities (from the census definitions and the
     curated names; a phrase of ≥2 tokens +1.6, a single token +0.4, a dotted path +0.8), capped
     at 2.4;
   - program: a program/tool known to the index (2,041 names from census members, package
     managers/helpers, system tools, curated canonicals) that is a member of the record and is the
     **first word** of the query → +1.4 (+0.4 if the query also carries a member token/subcommand),
     token match only +0.9, elsewhere +0.3. The first-word rule is what stops `head -n 5 file`
     from awarding `file` to `print-file` or `awk '{print $1}' file` from awarding `file`.
   - **abstain** when the best score < **1.7**.
4. The curated caps are hint-aware: a query that names `sha256` selects the `hash-sha256` member
   (`sha256sum`) of the `hash-file` umbrella; `md5` selects `hash-md5`. Knob cells are ranked by
   knob family named in the query, then status, then level, then canonical order.

## 5. Failures, residue and the gaps the query exposes

**Residue (next lexical pass):** `capability:change-mode`, `compare-text`, `disk-free-space`,
`memory-usage`, `mount-list`, `regex-search-text`, `service-reload`, `socket-list`, `tail-lines`
— one held-out paraphrase each. The failures are vocabulary, not structure: `differences`
(compare), `space is left` (disk-free-space), `listening on port` (socket-list), `executable`
(change-mode), `how much memory is free` (memory-usage), `web server` (service-reload), `end of a
log file` (tail-lines), `mount-list` loses to `mount-filesystem` (2.43 vs 2.63 — the "list" verb
is not in the curated `mount-list` record, which has no verb), `find the word` (regex) loses to
`find-files`. Also two near-threshold abstains (`service-reload` 1.52, `memory-usage` 0.68).
These are the residue list for the next lexicon/cue pass; the scorer itself is one function
(`_scores`) and the cue table is data (`CUES`), so the pass is additive.

**Gaps in the stores that the query surfaces (not query bugs):**

| gap | evidence | what it needs |
|---|---|---|
| `print-file` has no `cat` member | the top implementation the census yields for ubuntu and macOS is `df` (9-family tie among df, dmesg, hexdump, more, objdump, od, size, uniq) | the programs census maps `cat`'s synopsis elsewhere; a class-level canonical or a member prune |
| curated 89 is an 8-family baseline | no alpine in `status_by_capability`; `how capability:create-archive --family alpine` nominates the canonical `tar` with status `gap` | an alpine column in the curated layer, or accept the nomination |
| curated says `sha256sum` on macOS | `curated_bridges`/`CAP-gaps` member `sha256sum` for `hash-sha256` on macOS; the census knows `shasum` (6 families) | a curated-layer correction (protocol 31) |
| duplicate ids for one intent | `socket-list` (system candidate) vs `net-socket-list` (curated, aliased); `disk-free-space` is both a curated id and a system candidate; `manage-package` umbrella vs the 20 package ops; 25 aliases recorded | a global dedupe rule: system candidates should carry `alias_of` where a capability id already exists |
| system candidates have no forms | `how capability:schedule-list` / `capability:mount-list` has tools by init group but no concrete form (candidate `design: partial`) | candidate → cell derivation (protocol 34 §4) or curated-only templates |
| `knob-*` verb/object differ per landscape | programs class `knob-get` is `get × config`; the system op is `get × knob`; the record keeps the first landscape's pair and the scorer uses both object synonyms | a vocabulary merge in the census (`config` vs `knob`) |
| development `how` is census-ranked | `run-tests --family ubuntu` tops at `ctest build-and-test` (the option-action member), not a named canonical | dev has no curated canonical for the 33 new classes; the ranking rule is stated, not a claim |

## 6. Verification

- Determinism: two `eval --write` runs give the identical summary except latency/build seconds;
  index build 36–37 ms; `resolve` median 1.5–2.0 ms, p90 1.9–3.5 ms, max 4.7 ms.
- Sanity sweep: all 195 ids `record()`, `levels()`, `how()` for 9 families + engine — 1,950 calls,
  0 exceptions; alias resolution checked (`hash-md5 → hash-file`, `archive-tar → create-archive`,
  `net-socket-list → socket-list`, `system-update → upgrade-all-packages`).
- CLI: `resolve install package` (verb×object), `resolve capability:hash-md5` (alias),
  `how "restart a service" --family ubuntu` (NL → how), `levels capability:compile-source`
  (9 families + census), `list --landscape {packages,system,programs,development,engine}`.
- No model, no VM, no SQLite: 5 JSON stores read in 37 ms; the ledger's capability claims were not
  modified.

## 7. Files

- **New:** `probes/runtime/capability.py` (query interface + lexicon + `eval` entry);
  `probes/runtime/capability_cases.py` (76 cases); `probes/runtime/capability_eval.py` (scoring);
  `docs/2-research/data/program-surface/RUNTIME-capability-results.jsonl`,
  `RUNTIME-capability-summary.json`; `docs/2-research/2-R79-runtime-capability-query.md`.
- **Modified:** `probes/runtime/README.md` (files table + commands);
  `docs/3-implementation/34-capability-accounting-protocol.md` (§13 built instance).

## 8. What next

1. Lexicon pass on the 9 residue capabilities (§5) and the 5 near-threshold abstains — add
   verb surfaces (`differences`, `executable`, `left`), object nouns (`memory`, `web server`) and
   the missing `mount-list` verb; re-measure on a fresh paraphrase set (do not re-use Q01–Q25).
2. Programs census member prune for `print-file` (and the other 890-member classes) + a
   class-level `canonical` field, so `how` does not depend on a family-count tie.
3. Alias table for the system candidates vs curated ids (one intent, one id); extend the curated
   baseline to alpine.
4. Bind the query to routines (protocol 29 §8): `capability has_routine` → the routine steps' per
   family binding table is the `how` of the routine; `resolve` → `route-task` (the planned engine
   verb) is the next consumer.

---

**Addendum (2-R80)** — §5's residue and store gaps are addressed in the query layer and a
paraphrase lexicon is derived from the T7 `intent_example` claims: residue 9 → 6, held-out
paraphrases 64.0 % → 76.0 % hit@1 (72 → 88 hit@3, 20 → 12 % abstain), all answerable 87.5 % →
91.7 % hit@1, `how` 86/91 → 90/91, e2e 92.5 → 98.1 %. Report:
`docs/2-research/2-R80-capability-lexicon.md`; lexicon `probes/runtime/capability_lexicon.json`
(builder `capability_lexicon.py`).
