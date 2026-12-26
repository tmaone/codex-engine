# 2-R66b — T7 phase-1 adapters: completion specs as option metadata (carapace-bin, withfig/autocomplete)

| Field | Value |
|---|---|
| **Item** | Task 2-R66b — add the phase-1 T7 adapters (`carapace`, `fig`, shared `completion_specs`): fetch pinned release, normalise to records (program, flag, description, value completions, arity/forms), map onto existing program subjects and option subjects, emit claims (`has_description`, `has_value_domain`, `has_option` for spec-only flags, `deviates_from` arity conflicts, `proposed` names), write the spec-vs-T1 mismatch report, validate, prove idempotence, report |
| **Status** | **complete** — 2 adapters + 1 shared module (`adapters/`); **62,429 claims** (carapace 42,268 · fig 20,161); ledger **1,938,704 → 2,001,133 claims** on **222,928 subjects**; **573 names / 3,048 (family, program) pairs** mapped; **9,275 spec-only `has_option` records**, **1,965 `has_value_domain`**, **3,103 arity conflicts** (`deviates_from`, status `conflict`), **1,355 proposed** names; mismatch report `ADAPT-t7-completion-mismatch.json`; per-source validation **0 errors** (anchors 1,380 + 675 files, sha ok), global validation **0 errors** (2,001,133 claims, 214,045 anchor files, 0 option orphans), re-run adds **0**; licences MIT |
| **Basis** | protocol `28` §3 (T7 alternate/seed/example), §6 (anchored, mapped never merged, licence ledger, no silent overwrite), §7 (ingestion contract), §8 (subject ids: `option:<family>:<program>:<label>`); 2-R66a (`adapters/` framework, `validate_source`, licence ledger); 2-R46 `LEVERAGE-ingest-plan.json` phase 1 (carapace 1,404 names / 517 of ours; fig 1,434 names / 179 of ours; mismatch channel `missing_record`) |
| **Host** | macOS 27.3.1 arm64, network on (GitHub API for the pinned commit, codeload tarballs) |
| **Artifacts** | `docs/2-research/data/program-surface/ADAPT-t7-{carapace,fig}.json`, `ADAPT-t7-completion-mismatch.json`, refreshed `ADAPT-t7-{summary,licences}.json`; refreshed `docs/2-research/data/claims/CLAIMS-{stats,validation}.json`; raw cache `data/sources/{carapace,fig}/2026-12-26/` (git-ignored) |
| **Code** | `adapters/completion_specs.py` (shared mapper + mismatch report + selective tarball extract), `adapters/carapace.py`, `adapters/fig.py`, `adapters/common.py` (+2 `LICENCES` entries, `pre_exists` now excludes the adapter's own tier), `adapters/run.py` (registers both, writes the mismatch report), `adapters/README.md`, `claims/README.md` |

---

## 1. Verdict

**The comparison channel from 2-R46 now exists: 56,324 completion-spec flags across 3,048 (family, program) pairs were compared with the T1 option set; 47,049 matched a T1 option by form, 9,275 are spec-only, 3,103 disagree on flag-vs-value arity. Every description, value domain and spec-only flag is in the ledger as a T7 alternate; nothing was overwritten.**

| source | claims | licence | mapped | unmapped |
|---|---|---|---|---|
| `carapace` | **42,268** (active 39,575 · conflict 1,848 · proposed 845) | MIT | **1,403** completer names → **533 names / 2,045 pairs** (32,149 `has_description`, 6,139 `has_option` spec-only, 1,287 `has_value_domain`, 1,848 `deviates_from`) | **845 names** → `proposed` `program:carapace:<name>` |
| `fig` | **20,161** (active 18,396 · conflict 1,255 · proposed 510) | MIT (archived 2025-05-05) | **703** parsed specs (of 721 root specs) → **193 names / 1,003 pairs** (14,582 `has_description`, 3,136 `has_option`, 678 `has_value_domain`, 1,255 `deviates_from`) | **510 names** → `proposed` `program:fig:<name>` |
| **total** | **62,429** | 2 MIT entries | **573 of our 7,089 program names** (union; 153 shared) on 9 families, **3,048 pairs** | 1,355 proposed subjects |

Against the 2-R46 estimate: carapace **1,403** names (est. 1,404), **533** of ours (est. 517); fig **703** parsed root specs (est. 1,434 counting every `.ts`, incl. 763 subcommand fragments that are not programs), **193** of ours (est. 179); union **573** (est. 543). The yield is developer/CLI tools, as the plan predicted, not the system surface.

**What the ledger gains that it had none of before:** option *descriptions from a second and third source* (46,731 claims on 34,612 `option:` subjects; T1 keeps authority), static *value domains* (`has_value_domain`, 1,965 — the ledger had 0), *spec-only option records* on existing program subjects (`has_option` with `t1_missing`, 9,275 — the `missing_record` candidates), and a *recorded arity disagreement* channel (`deviates_from` with status `conflict`, 3,103).

No blockers.

## 2. Sources

Both are tarballs of the commit at fetch time (`api.github.com/…/commits/master`), sha256 in the manifest; the extraction is selective (`completion_specs.extract_selected`, marked `.extracted` with the tarball sha, idempotent), so only the files that anchors point at are kept:

| source | commit (pinned) | tarball | extracted | staged size |
|---|---|---|---|---|
| `carapace` | `939caa11374568f3d9ad20ee215699d20cd7bc44` (carapace-sh/carapace-bin master, 2026-12-25) | 27.7 MB (`a1fd6380efcd…`) | **1,567** `completers/<platform>/<name>_completer/cmd/root.go` | 36 MB |
| `fig` | `aef52acff84c45edde61ae610cc2c964802b9a38` (withfig/autocomplete master, 2025-05-05; repo archived) | 8.2 MB (`44f11c63d150…`) | **1,484** `src/**/*.ts` | 111 MB |

### 2.1 `carapace` — generated cobra completers

`completers/<platform>/<name>_completer/cmd/root.go`: `Use` / `Short` + one line per flag and a static action map:

```go
rootCmd.Flags().StringP("after-context", "A", "", "print NUM lines of trailing context")
rootCmd.PersistentFlags().BoolS("an", "an", false, "disable archive_name field")   // single-dash long
rootCmd.Flag("color").NoOptDefVal = " "                                           // value optional
carapace.Gen(rootCmd).FlagCompletion(carapace.ActionMap{
    "color": carapace.ActionValues("always", "auto", "never").StyleF(style.ForKeyword),
    "file":  carapace.ActionFiles(),                                              // not a static domain
})
```

* parsed: ctor (`Bool`/`Count` → `nullary`, `String`/`StringSlice`/`Int`/… → `one`; suffix `P` = long+short, `S` = single-dash long, none = long), description (last string literal), `NoOptDefVal` → `optional`, `ActionValues` / `ActionValuesDescribed` → static values, `ActionFiles`/`ActionDirectories`/other → `value_kind` only (`files`, `directories`, `dynamic`). Anchors: the flag line.
* platform: `common | linux | darwin | unix | bash | fish | zsh | elvish | cmd | bsd | android | windows`. Per family the spec is chosen by `macos → darwin > common > unix`, the 8 Linux families → `linux > common > unix`; 1,403 names (114 in >1 platform dir), **2,045 pairs**. 25 names held by a family exist only on a non-applicable platform (217 more family–name pairs skipped); 47 mapped specs have zero flags (root with subcommands only) → no flag claims.
* `completers_with_errors` 0 (1,567 files parsed).

### 2.2 `fig` — TypeScript spec literals

`src/*.ts` (715) and `src/@scope/*.ts` (6) are program specs (`const completionSpec: Fig.Spec = { name, description, options: [...], subcommands: [...] }`; 690 name the variable `completionSpec`, 23 use another name: `completion`, `spec`, …). 763 files under `src/aws/` (418), `src/az/` (230), `src/gcloud/` (68), … are multi-file **subcommand fragments** of their parent spec — not programs, skipped. 18 of the 721 root specs are alias modules that re-export another spec (`export { default } from "./broot"`, `export default completionSpec`, `export default { ...completionSpec, name: "https" }`) → **703 specs parsed, 0 parse failures**.

* parser: small lenient JS-literal reader (`JSParser`) for object / array / string / number / boolean; arrows, calls and identifiers become opaque `Raw` values and are skipped (the files are not JSON, `git.ts` is 445 KB with generators before the spec). Anchors: the line of each option object.
* flags: `name` string or array → forms (long first), `description`; `args` (object or list): `isOptional` → `optional`, otherwise present → `one`, absent → `nullary`; static `suggestions` (strings or `{name}`) → values; `template`/`generators` → `value_kind` (`filepaths`, `folders`, `dynamic`).
* `subcommands`: 6,465 across 351 specs — **counted only** (phase 1 is program level; a subcommand option needs `program:<family>:<name>#<subcmd>`, phase 2). 6 scoped specs (`@fig/publish-spec`, `@capgo/cli`, …).

## 3. Mapping and claims (all T7 alternate, never an overwrite)

Normalised record (one shape for both sources): program name, summary, flags `{forms, description, arity, values, value_kind, anchor}`. Mapper (`completion_specs.ingest_specs`): a spec name is mapped to `program:<family>:<name>` for **every family that holds the name** (the tldr rule; carapace narrows by platform first), and each flag is matched to the T1 `has_option` record of that program **by form** (any form; long form first):

| situation | claim | n |
|---|---|---|
| flag matches a T1 option (its `label` names the subject `option:<family>:<program>:<label>`) | `has_description` — text, qualifiers `t1_claim`, `form`, `field`, `alternate: true`, spec/platform | 46,731 (32,149 + 14,582) |
| same, spec has static value completions | `has_value_domain` — record `{spec, command, flag, kind: "static", values: [...]}`, on the option subject | 1,965 (1,287 + 678) |
| T1 says `nullary` and spec `one`, or the reverse | `deviates_from` — record `{claim, subject, predicate, field: "arity", t1, t7, form, spec}`, **status `conflict`**, `conflict_with` = the T1 claim id | 3,103 (1,848 + 1,255) |
| flag absent from T1 (spec-only) | `has_option` on the program subject, T1-shaped record `{id, forms[{form, style, attachment}], label, setting, arity, description, spec, value_domain?}`, qualifiers `t1_missing: true`, `label_source: "spec"` | 9,275 (6,139 + 3,136) |
| T1 option only in `optional` vs `one`/`nullary` | none — counted in the mismatch report (`arity_optional_differ`) | 972 |
| T1 option no spec flag names | none — mismatch report `t1_only` | 97,153 forms |
| spec name held by no family | `proposed` `program:<sid>:<name>` `has_summary` (+`candidate_match: []`, `flag_count`, `sample_flags`) | 1,355 |

* **Option subjects.** The 6,161 `option:*` subjects T5 labelled were the only ones that existed; an option with a T1 record but no T5 label had no subject. The adapter creates `option:<family>:<program>:<label>` (label from the T1 record, §8 identity) under the declared prefix `active_prefixes: ["option:"]` — **26,861 new option subjects from carapace, 3,103 from fig** (36,125 option subjects now). Every one is witnessed by a T1 `has_option` label; global validation reports **0 option orphans**.
* **Agreement.** Of 47,049 matched flags 11,406 (24.2 %) carry a description that is identical to the T1 description after normalisation (carapace 26.7 %, fig 18.8 %); 34,151 differ — an alternate by definition (protocol 28 §3), not a conflict. Example `option:ubuntu:ls:long`: T1 "Display detailed information.", carapace "use a long listing format", fig "(The lowercase letter ``ell''.) List in long format…".
* **Value domains.** `option:macos:actool:output-format` → `["binary1", "human-readable-text", "xml1"]`; `--platform` → `["ios", "macos", "tvos", "watchos"]`; fig adds the same for e.g. `grep --color` (`never, always, auto`). Non-static completions (files/folders/generators) are recorded only as `qualifiers.value_kind` on the description claim.
* **Spec-only flags** are T7 `has_option` records on the program subject next to the T1 ones; a view that consumes `has_option` should prefer T1 for the same form or filter `qualifiers.t1_missing` (open question 2). Example `program:alpine:tree` → `-A`, `-C`, … 67 spec-only flags (`tree` has 2 T1 options, 69 spec flags).
* **Ambiguous forms** 754: a spec flag whose long and short form match two different T1 options — the long form wins, counted.

## 4. Conflicts (recorded, not overwritten)

| source | predicate | conflict | agreement (same text) | what it is |
|---|---|---|---|---|
| `carapace` | `deviates_from` (arity) | **1,848** | desc_same 8,660 | T1 (man/help) and spec disagree whether a flag takes a value. Most frequent: `wget` (fedora 65), `curl` (37 on 5 families), `less`, `tar` |
| `fig` | `deviates_from` (arity) | **1,255** | desc_same 2,746 | same comparison against the macOS-authored Fig spec; 176 on macos, 1,079 on the Linux families |
| both | `has_description` | 0 | — | descriptions are alternates (protocol 28 §3) |
| both | `has_value_domain` | 0 | — | the ledger had no `has_value_domain` claims before this ingest |

Examples: `option:debian:apt:target-release` T1 `nullary`, carapace `one` — apt's own man page says `--target-release` takes a release, so the spec corrects a T1 parse; `option:alpine:acpid:short-l` T1 `one`, carapace `nullary` (`-l` is `--log-events`, a flag, in the carapace variant). Both directions occur: the conflict is a **disagreement candidate** for the T1 parser, not an error in either claim. `deviates_from` (core relation predicate, unused until now) carries the T1 claim id in `qualifiers.conflict_with` / `conflict_tiers: ["T1"]` / `conflict_sources`; the T1 claim is untouched.

**Caveat — fig is macOS-authored and carries no platform field.** The name→family rule puts a Fig spec on every family holding the name (862 of 1,003 pairs are on non-macos families): `option:alpine:arch:short-d` takes fig's macOS `arch -d envname` description while Linux `arch` has no `-d` (recorded as a T1-vs-spec arity conflict and a spec-only record). T1 keeps authority; a family-scoped Fig claim would need a platform the source does not have (open question 1). Carapace avoids this by platform directory.

## 5. The mismatch report (`ADAPT-t7-completion-mismatch.json`)

Per source: totals, `by_family`, one row per `(family, program)` pair (`t1_options, spec_flags, matched, spec_only, t1_only, arity_conflict, arity_optional_differ, desc_differ`), samples of `spec_only`, `t1_only`, `arity_conflict`. Full per-pair form lists: `<source>/<release>/_mismatch.json` (git-ignored).

| | carapace | fig | total |
|---|---|---|---|
| pairs (family, program) | 2,045 | 1,003 | **3,048** |
| T1 options on those programs | 75,109 | 62,453 | 137,562 |
| spec flags | 38,548 | 17,776 | **56,324** |
| matched a T1 option by form | 32,409 | 14,640 | **47,049** |
| spec-only (`missing_record` candidates) | 6,139 | 3,136 | **9,275** |
| T1 options no spec names | 51,255 | 45,898 | **97,153** |
| arity conflict (flag ↔ value) | 1,848 | 1,255 | **3,103** |
| arity optional difference | 667 | 305 | 972 |
| description identical / different | 8,660 / 22,747 | 2,746 / 11,404 | 11,406 / 34,151 |
| pairs with 0 matched flags | 177 | 68 | 245 |
| pairs where the spec covers every T1 option (`t1_only` 0) | 262 | 95 | 357 |

| family | pairs (c+f) | matched | spec_only | t1_only | arity conflict |
|---|---|---|---|---|---|
| alpine | 268 | 1,925 | 2,789 | 2,150 | 141 |
| arch | 330 | 6,022 | 420 | 14,357 | 319 |
| debian | 321 | 5,718 | 481 | 10,423 | 328 |
| fedora | 344 | 6,003 | 640 | 14,450 | 387 |
| gentoo | 319 | 5,566 | 446 | 10,838 | 307 |
| macos | 476 | 5,106 | 1,738 | 5,731 | 537 |
| nixos | 344 | 6,134 | 837 | 16,566 | 429 |
| opensuse | 315 | 4,599 | 1,461 | 8,179 | 284 |
| ubuntu | 331 | 5,976 | 463 | 14,459 | 371 |

Reading: **the spec sets are a subset** — 97,153 T1 forms have no spec flag (T1 cards cover much more: `apt` 168 options on ubuntu vs 2 Fig flags). Where a spec does cover a program it is rich on the *developer* surface: `nix` (nixos) 160 spec-only flags, `wget` (alpine 123 carapace / 107 fig), `rsync` (macos 105 / 95), `curl` 280 flags carapace. `opensuse` shows the largest spec-only share because several T1 cards there have no options at all (`dir`, `vdir`, `tree`). Top arity-conflict programs: `curl`, `wget`, `less`.

## 6. Validation, idempotence, ledger

| source | claims | schema err | claim_id recompute | anchor files (sha ok) | pointers | invented subjects | idempotence (2nd pass added) |
|---|---|---|---|---|---|---|---|
| carapace | 42,268 | 0 | 42,268/42,268 | 1,380 (1,380) | line anchors on `.go` (authoritative) | 0 | 0 |
| fig | 20,161 | 0 | 20,161/20,161 | 675 (675) | line anchors on `.ts` | 0 | 0 |

Global ledger (`claims/run_all.py` validation, `claims/cli.py validate`): **2,001,133 claims** in 15 files, **0 schema errors**, claim_id recomputed 2,001,133, **214,045 anchor files exist and sha match** (0 missing, 0 bad), **0 option orphans** (57,994 option claims), bad subject classes 0, licence missing 0, T7 283,843 in 6 sources. Parity unchanged (adapters write no existing source; each parity check reads only its own source's ledger file).

Ledger deltas: claims **1,938,704 → 2,001,133** (+62,429); subjects **191,609 → 222,928** (+31,319 = **29,964 option subjects** + 1,355 proposed programs); option subjects 6,161 → **36,125**; status active 1,899,070 → 1,957,041 (+57,971), conflict 634 → **3,737** (+3,103), proposed 39,000 → **40,355** (+1,355); T7 221,414 → **283,843** (14.2 % of the ledger); ledger files +61 MB (carapace 42.1, fig 19.2); SQLite index 1.3 GB (unchanged order).

No new predicate was registered: `has_option`, `has_description`, `has_value_domain`, `deviates_from` are core protocol 28 §4.1 predicates — this is their first T7 use (`deviates_from` first use in the ledger at all) and their shapes are documented in `claims/README.md` and `adapters/README.md`.

Order independence: `Adapter.pre_exists` now counts only subjects with a non-proposed claim from **another tier**, so one T7 adapter's claims cannot make another T7 adapter's subject "pre-existing": carapace reports existing 5,344 / new 26,861 and fig existing 3,138 / new 11,834 in either run order (the two adapters share 11,312 option subjects, so "new" counts are per-adapter, not disjoint; the distinct new subjects are 29,964).

## 7. Reproduce

```bash
python3 adapters/run.py carapace                      # fetch (27.7 MB tarball) → ingest → validate → idempotence (~15 s; ~8 s after)
python3 adapters/run.py fig                            # fetch (8.2 MB) + JS parse → ingest → validate → idempotence (~15 s)
python3 adapters/run.py carapace --ledger-docs        # + CLAIMS-{stats,validation}.json (~2 min full validation)
python3 claims/cli.py query --subject option:ubuntu:ls:long
python3 claims/cli.py query --source carapace --predicate has_value_domain --limit 3
python3 claims/cli.py query --source fig --predicate deviates_from --limit 3
python3 claims/cli.py query --subject program:alpine:tree --predicate has_option --source carapace
```

Staged state: `data/sources/{carapace,fig}/2026-12-26/{_manifest.json,_mapping.json,_mismatch.json,completers|src,…}` (git-ignored; tarball + selectively extracted files only, no `.git` checkout).

## 8. Open questions

1. **Fig has no platform field.** Its specs are macOS-authored (`arch -d envname`); mapping them onto the 8 Linux families as alternates is safe (T1 wins) but noisy: 1,079 of the 1,255 Fig arity conflicts are on Linux families. A `platform` qualifier (from the spec's own `parserDirectives`/`args.template`, or `macos` by default for Fig) would let a view filter them; the adapter currently records only `spec`/`program`.
2. **T7 `has_option` records for spec-only flags** sit on the same program subject as T1 `has_option`. A consumer must filter `qualifiers.t1_missing` or prefer the T1 claim per form; alternatively a dedicated predicate (`has_option_candidate`?) would make the distinction structural — protocol decision.
3. **Option-subject materialisation.** 29,964 `option:<family>:<program>:<label>` subjects exist only because this adapter wrote `has_description`/`has_value_domain`; the cards migration (`migrate_cards.py`) leaves options without a T5 label without a subject. Either `migrate_cards` should write the option subjects from the T1 records (then the T7 adapter only addresses existing subjects), or §8 should state that an option subject is created by the first claim that addresses it (current behaviour: declared `option:` prefix, witnessed label).
4. **Arity conflict channel.** `deviates_from` with status `conflict` is the first use of that relation; protocol 28 §6.4 expressions are `conflict(group)` on a fact predicate. If a `has_option` arity conflict should be a claim *about the T1 option record*, the alternative is a `conflict` qualifier on a re-issued T7 record of the same option — rejected here because it would duplicate the option in any `has_option` grouping.
5. **Subcommand trees are not ingested.** Fig counts 6,465 subcommands (351 specs), carapace has one root.go per completer with `cmd/*.go` subcommands not extracted. Phase 2: `program:<family>:<name>#<subcmd>` option subjects, and child option sets — the same mapper would take a `subcommand` field.
6. **Fig is archived (2025-05-05)**; the commit is fixed and re-ingest is a no-op. Carapace is active — a later release is a new release date, not an overwrite (same as Homebrew).
7. **18 Fig alias specs are skipped** (`export { default } from "./broot"`, `export default { ...completionSpec, name: "https" }`); resolving re-exports would need a TS module graph. 703 of 721 root specs parsed is the phase-1 coverage.
8. **`has_value_domain` value shape** is a record `{spec, command, flag, kind, values}` (a list vtype was also allowed); a view that wants bare values reads `.values`. Two specs disagreeing on a domain are alternates, not conflicts — `has_value_domain` is deliberately not in `CONFLICT_PREDICATES`.
9. **No views rebuilt**: the T7 descriptions/value domains/spec-only records are not yet read by a card or knob builder (same as 2-R66a §8); the first consumer should be a card option enrichment that lists T7 alternates next to the T1 description and flags `t1_missing` options as candidates.
