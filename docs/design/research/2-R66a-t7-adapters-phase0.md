# 2-R66a — External T7 adapter framework + phase-0 sources (protocol 28 §7)

| Field | Value |
|---|---|
| **Item** | Task 2-R66a — build the external T7 adapter framework (`adapters/`: manifest, staging, mapper, validator, licence ledger) and ingest the phase-0 sources (tldr-pages, Homebrew API, nix-json options, Ubuntu command-not-found) into the claim ledger; validate, prove idempotence, report |
| **Status** | **complete** — `adapters/` package (6 files, `adapters/run.py <source>`); **4 T7 sources**, **221,414 claims** ingested (**11.4 %** of the ledger, now **1,938,704 claims** on **191,609 subjects**); per-source validation **0 errors**, global ledger validation **0 errors** (211,990 anchor files, sha 211,990/211,990); re-run adds **0**; **634 conflicts recorded, not overwritten** (633 ubuntu ownership vs T1 cards, 1 Homebrew desc vs T4); 0 invented subjects (7,611 `proposed`, 51,318 new subjects: 27,566 knobs, 16,371 packages, 7,381 proposed programs) |
| **Basis** | protocol `28` §3 (T7 authority: alternate / seed / example only), §6 (admission: anchored, mapped never merged, licence ledger, no silent overwrite), §7 (ingestion contract), §8 (subject ids), §11 (open questions); 2-R63 `claims/` pattern; 2-R46 `LEVERAGE-ingest-plan.json` phase 0 |
| **Host** | macOS 27.3.1 arm64, network on (Homebrew API, codeload tldr, GitHub API); `limactl` used once to copy `commands.db` out of the existing `codex-ubuntu-26.04` VM (start → copy → stop) |
| **Artifacts** | `docs/2-research/data/program-surface/ADAPT-t7-{tldr,homebrew,nix,ubuntu-cnf}.json`, `ADAPT-t7-summary.json`, `ADAPT-t7-licences.json`; refreshed `docs/2-research/data/claims/CLAIMS-{stats,validation}.json`; raw cache `data/sources/<source_id>/2026-12-26/` (git-ignored) |
| **Code** | `adapters/common.py` (framework), `adapters/tldr_pages.py`, `adapters/homebrew.py`, `adapters/nix_options.py`, `adapters/ubuntu_cnf.py`, `adapters/run.py`, `adapters/README.md`; `claims/claimlib.py` (+3 predicates), `claims/README.md`, `data/.gitignore` (+`sources/`), `data/README.md` |

---

## 1. Verdict

**The T7 ingestion path exists and the four phase-0 sources are in the ledger: 221,414 claims, valid, idempotent, licence-ledgered.**

| source_id | claims | licence | mapped | unmapped |
|---|---|---|---|---|
| `tldr` | **59,454** (active 53,549 · proposed 5,905) | CC-BY-SA-4.0 (pages) + MIT (scripts) | **1,379 names → 5,407 (family, program) pairs** (1,422 pages, 24,071 examples, 24,071 intents, 11,312 summaries) | **5,905 names → `proposed`** `program:tldr:<name>` (one claim each) |
| `homebrew` | **64,421** (active 64,420 · conflict 1) | Homebrew API data, BSD-2-Clause; per-formula `has_licence` value | **16,771 packages** (8,802 formulas + 7,969 casks); 16,371 new subjects, 400 pre-existing (309 brew installed + 91 casks) | 0 (casks have no licence field: 0) |
| `nix` | **93,532** (all active) | MIT (nixpkgs / nix-darwin / home-manager; nix-json MIT) | **28,269 options → 27,566 `knob:nix:<option>`** (nixos 22,628 · home-manager 4,561 · nix-darwin 1,080) | 0 (`read_when`: field absent in the source, 0 claims) |
| `ubuntu-cnf` | **4,007** (active 1,668 · conflict 633 · proposed 1,706) | GPL-3.0 (data; rows are facts) | **1,854 commands** (2,301 rows) of the ubuntu snapshot | **1,476 commands proposed** (they are programs of other families); **46,805 commands (48,027 rows) in no family** → `_unmapped.jsonl`, no claim |
| **total** | **221,414** | 4 licence entries | **16,771 packages · 27,566 knobs · 5,407 program pairs · 1,854 commands** | 7,381 proposed subjects, 46,805 ubuntu commands listed |

**Three things the dataset now has that it had none of:** `has_example`/`intent_example` (57,454 claims; the ledger had 0 of each), typed system knobs (`knob:nix:*`: 27,566 subjects with type/default/description/example — the ledger had 0 knobs), and package metadata for the un-installed formula/cask universe (`has_version`, `has_licence`, `has_homepage`, `requires` on 16,771 packages).

**No silent overwrite:** in `ubuntu-cnf` 633 of the 2,301 matched rows disagree with the T1 `owned_by_package` owner (the host owner is one provider, cnf lists all providers) and in Homebrew 1 of 400 overlapping `pkg_desc` disagrees with T4 — those claims are written `status: conflict` with `conflict_with`; the T1/T4 claims are untouched. 2,067 equal values count as agreements and stay `active`.

**No invented subject:** active claims only on subjects that existed before the ingest (tldr, ubuntu-cnf: all 53,549 / 2,301 matched claims resolve to pre-existing program subjects) or under a declared new-subject prefix (`knob:nix:`, `package:brew:`, `package:brew-cask:`); the unmatched external names are `proposed` under their own prefixes (`program:tldr:`, `program:ubuntu:`), never merged.

No blockers. Phase 1 (carapace / Fig) plugs in as two more adapters without framework changes.

## 2. The framework (`adapters/`)

```
source → adapter (fetch + normalise + snapshot hash + licence)     common.stage_url / stage_local / ensure_extract
       → mapper   (records → candidate claims, entity resolution)  Adapter.emit + program/knob/package subject builders (§8)
       → validator(schema, anchor resolvable, licence, no invented subject)  common.validate_source
       → ledger   (data/claims/<source_id>/<release>.jsonl, append-only)     claimlib.Writer (idempotent on claim_id)
       → views    (rebuilt from the ledger — no adapter writes a view)
```

| Part | Where | What it does |
|---|---|---|
| licence ledger | `common.LICENCES` → `data/sources/LICENCES.json` = `ADAPT-t7-licences.json` | per source: dataset licence, `claim_licence` (the string on every claim), licence URL, redistribution note, text fields that ship text, attribution, release + snapshot sha, claims |
| staging | `data/sources/<sid>/<release>/` | raw file + `_manifest.json`: `source_id`, `tier`, `release`, `url`, `sha256` (snapshot digest), `fetched_at`, `licence`, `files[]` (name, url, path, sha256, bytes, origin), `subject_policy` |
| 2-R46 cache | `stage_url(cache_path=…)` | cache **reused when its sha256 equals a fresh fetch** (`cache-reuse`); API moved → the **fresh** file is staged (`refetched`, `cache_changed: true`, both shas in the manifest); download fails → `cache-fallback`. Re-run finds the staged file, no download |
| mapper | `Adapter.emit` | validates the subject id (§8 grammar) and predicate/vtype before writing; tracks existing vs new vs proposed subjects; `_mapping.json` records `existing_subjects`, new-subject counts by prefix, proposed list, unmapped samples |
| conflict rule | `common.CONFLICT_PREDICATES` | single-valued facts (`pkg_desc`, `pkg_caveats`, `has_version`, `has_licence`, `has_homepage`, `owned_by_package`, `shipped_by_package`, `has_type`, `has_default`): another tier's **different** active value → `status: conflict` + `qualifiers.conflict_with` / `conflict_tiers`; equal → agreement counter. Descriptive text (examples, summaries, descriptions) is an alternate by definition and is not flagged |
| validator | `common.validate_source` | §4 fields; predicate/vtype/method/status/confidence/tier domains; licence present **and equal to the source claim licence**; `claim_id` recomputed; anchor file exists + sha256 matches + line/end_line in file + **JSON pointer resolved by walking the file** + **SQLite pointer** (`table.column:rowid`) resolved by row lookup; licence distribution; subject policy → invented-subject errors |
| subject policy (per manifest) | `tldr`: active requires pre-existing; proposed `program:tldr:` · `homebrew`: active `package:brew:`, `package:brew-cask:` · `nix`: active `knob:nix:` · `ubuntu-cnf`: active requires pre-existing, proposed `program:ubuntu:` | keeps "mapped, never merged" checkable: an active claim on a subject that did not exist before the ingest is a validation error, not a warning |
| run | `adapters/run.py <source|all> [--ledger-docs]` | fetch/stage → ingest → validate → **second ingest (idempotence)** → `ADAPT-t7-<sid>.json`; then `ADAPT-t7-summary.json` (per-source + ledger totals), `ADAPT-t7-licences.json`, `data/sources/LICENCES.json`; `--ledger-docs` refreshes `CLAIMS-{stats,validation}.json` |

"Existing subject" is defined as **a subject that already had a non-proposed claim from another
source**: after the first pass the proposed `program:ubuntu:*` / `program:tldr:*` subjects are in
the ledger, and counting them would let one adapter's *proposals* become another adapter's
*ground truth* (found as an order-dependence: tldr first mapped 2,300 extra names after ubuntu-cnf
had proposed them; the universe query now excludes `status='proposed'` and the two ledgers were
rebuilt before the final run). With the fix the four sources are order-independent and re-ingest
adds 0.

## 3. Sources: what each adds to which subjects

### 3.1 `tldr` — examples and intents on program subjects

*Source*: `tldr-pages/tldr` main tarball, pinned by commit `c7ce2b9…` (`codeload…/tar.gz/<sha>`),
7,787 pages over 11 platforms (common 4,855 · linux 2,138 · osx 377 · windows 306 · android 23 ·
dos 26 · cisco-ios 17 · freebsd 16 · sunos 11 · openbsd 10 · netbsd 8); extracted under
`data/sources/tldr/2026-12-26/pages/`. Commit sha → `api.github.com/…/commits/main` at fetch.

*Mapping*: 7,370 relevant pages (common/linux/osx) → 7,284 distinct names. A name that is a program
of ≥1 family maps to **`program:<family>:<name>` for every family that holds it**, taking the most
specific page the family's platform allows (osx for macos, linux for the 8 Linux families,
common otherwise): **1,379 names, 5,407 (family, program) pairs, 1,422 pages**; 33 pages skipped
(platform page for a name no family of that platform holds). Per pair: `has_summary` (the
`> ` description, meta lines such as *More information* excluded), and per example block
`has_example` (record: page, platform, index, intent, command, title, language) + `intent_example`
(the intent sentence, qualifier `command`). 24,071 examples → 4.45 per pair; 24,071 intents.

| family | pairs | | family | pairs |
|---|---|---|---|---|
| ubuntu | 802 | | opensuse | 620 |
| fedora | 797 | | debian | 574 |
| nixos | 639 | | gentoo | 537 |
| arch | 601 | | macos | 485 |
| alpine | 352 | | | |

*Unmapped*: **5,905 names** in no family snapshot → one `proposed` claim each on
`program:tldr:<name>` (`has_summary` = the page description; qualifiers `example_count`,
`first_example`, `candidate_match: []`, platform, page). 579 of them have a dash prefix that is a
program (`aa-audit`, `git-commit`-like) — subcommand candidates that cannot be merged because no
`program:<family>:<name>#<subcmd>` subject exists yet (§6.2).

*Small additions beyond the brief*: `has_summary` (alternate description, 11,312) because the page
description is the cheapest label tldr offers; `language: en` qualifier for the later translation
source (44 languages, phase 4).

### 3.2 `homebrew` — package metadata for the formula + cask universe

*Source*: `https://formulae.brew.sh/api/formula.json` (32.9 MB) + `cask.json` (20.0 MB). **The API
moved since 2-R46** (cache 2026-12-25: 8,803 formulas / 7,967 casks; fresh 2026-12-26: 8,802 /
7,969) → staged the fresh files, `cache_changed: true`, both shas in the manifest.

*Claims* on `package:brew:<name>` (8,802) and `package:brew-cask:<token>` (7,969):
`pkg_desc` 16,771 · `has_homepage` 16,771 · `has_version` 16,771 (formula `versions.stable`, cask
`version`) · `has_licence` 8,802 (formula `license`, SPDX; the cask API has no licence field) ·
`pkg_caveats` 750 (545 formulas + 205 casks) · `requires` 4,556 (4,484 formulas with `dependencies`
→ `package:brew:<dep>`; 72 casks with `depends_on.formula/cask`; `depends_on.macos/arch/linux`
requirements stay in the source, not ingested). Anchors: JSON pointer `/<i>/<field>` into the
staged file.

*Mapping*: 400 subjects pre-existed as the host's installed brew packages (`package:brew:*` 309,
`package:brew-cask:*` 91) — the 16,371 others are new package subjects of a manager already in the
ledger (`package:brew:*` marks the formula universe; the T4 `has_field` record of the installed
packages already carries `homepage`/`license` inside the record, the new dedicated predicates make
them queryable).

### 3.3 `nix` — typed system knobs from the three option sets

*Source*: anotherhadi/nix-json release `latest` (published 2025-04-04, archived) — `nixos.json`
22,628 options, `home-manager.json` 4,561, `darwin.json` 1,080 (under `packages`), all three
reused from the 2-R46 cache (sha identical to a fresh fetch). *Caveat recorded in the manifest*:
nix-json is a snapshot; the refresh route is `nixosOptionsDoc` on a pinned nixpkgs (2-R46 E05).

*Claims* on `knob:nix:<option>` (27,566 distinct names; 644 names occur in >1 module, 703
duplicate option records): `has_type` 28,265 · `has_description` 28,262 · `has_default` 26,348
(`literalExpression`/`literalMD` text, rendered) · `has_example` 10,657. Qualifiers `module`
(nixos | home-manager | nix-darwin), `declared_in`, `read_only`, `field`.

| module | options | type | default | description | example | irregular names |
|---|---|---|---|---|---|---|
| nixos | 22,628 | 22,628 | 20,988 | 22,622 | 7,869 | 5 |
| home-manager | 4,561 | 4,561 | 4,334 | 4,560 | 2,533 | 3 |
| nix-darwin | 1,080 | 1,076 | 1,026 | 1,080 | 255 | 5 |

`read_when` is **not** in the nix-json record (keys: type, default, description, example,
declarations, loc, readOnly) → 0 claims, reported. Irregular names (no dot: `lib`, `fileSystems`,
`swapDevices`, `containers`, `specialisation`, `uninstall`, darwin `Adaptive/Background/Interactive/Standard`)
are emitted with `irregular_name: true`.

**Scope divergence kept, not merged:** 189 knob names have a different default or type in two
modules (e.g. `programs.bash.enable`, `nix.package`, `environment.shellAliases`); all claims stay
`active`, each carries `qualifiers.diverges_from`, and the list is in the JSON. They are different
modules' facts about the same option path, not a contradiction of a corpus claim.

### 3.4 `ubuntu-cnf` — command→package ownership from Ubuntu 26.04

*Source*: `commands.db` (3.5 MB SQLite) copied from `/var/lib/command-not-found/commands.db` in
the `codex-ubuntu-26.04` VM (the database `cnf-update-db` builds from the resolute CnF indices;
`commands.db.metadata` lists them) + its metadata. 52,036 command→package rows, 50,136 distinct
commands, 16,108 packages; 0 orphan rows, **2 rows with an empty command string** (ignored).

*Mapping*: predicate `owned_by_package` with the **T1 cards' value shape**
`{"family":"ubuntu","owner":<pkg>}` (qualifiers: command, `package: package:dpkg:<pkg>`, version,
component, priority, db) so the conflict check compares like with like:

| branch | rows | commands | claims |
|---|---|---|---|
| command is a ubuntu program (pre-existing `program:ubuntu:<cmd>`) | 2,301 | 1,854 | 1,668 active + **633 conflict** (T1 owner differs) |
| command is a program of another family, not ubuntu | 1,706 | 1,476 | 1,706 `proposed` (`candidate_match`: the families) |
| command in no family snapshot | 48,027 | 46,805 | none → `data/sources/ubuntu-cnf/2026-12-26/_unmapped.jsonl` |

365 `package:dpkg:*` subjects are referenced by the matched claims (259 of the 16,108 db packages
exist in the ledger already).

## 4. Conflicts recorded (not overwritten)

| source | predicate | conflict | agreement | what it is |
|---|---|---|---|---|
| `ubuntu-cnf` | `owned_by_package` | **633** | 1,668 | T1 owner = the package actually installed on the host; cnf = every package that ships the command. `vi`, `ex`, `view` → cnf `vim-tiny`, T1 `vim`; `editor` → cnf `vim` *and* `vim-tiny`, T1 `nano`; `perldoc` → `perl-doc` vs `perl`; `python3.14` → `python3.14` vs `python3.14-minimal`; `ping` → `inetutils-ping` vs `iputils-ping` |
| `homebrew` | `pkg_desc` | **1** | 399 | `package:brew:clojure`: T4 `brew info` "The Clojure Programming Language" vs Homebrew API "Dynamic, general-purpose programming language" |
| `nix` | — | 0 | — | knobs are new subjects; 189 cross-module divergences are module-scoped alternates (qualifier `diverges_from`) |
| `tldr` | — | 0 | — | examples/summaries are alternates by definition |

Each conflict claim has `status: conflict`, `qualifiers.conflict_with` (the other claim ids),
`conflict_tiers`, `conflict_sources`; the samples are in the per-source JSON. Reading: in ubuntu the
"conflict" is usually *alternative provider*, not an error — T7 lists the superset, T1 the one that
holds on the snapshot; the view resolver (T1 > T7 for state) picks T1.

## 5. Validation, idempotence, ledger

| source | claims | schema err | claim_id recompute | anchor files (sha ok) | lines | pointers resolved | invented subjects | idempotence (2nd pass added) |
|---|---|---|---|---|---|---|---|---|
| tldr | 59,454 | 0 | 59,454/59,454 | 7,327 (7,327) | 7,327 | 59,454 labels on text pages (line anchor authoritative) | 0 | 0 |
| homebrew | 64,421 | 0 | 64,421/64,421 | 2 (2) | — | 64,421/64,421 | 0 | 0 |
| nix | 93,532 | 0 | 93,532/93,532 | 3 (3) | — | 93,532/93,532 | 0 | 0 |
| ubuntu-cnf | 4,007 | 0 | 4,007/4,007 | 1 (1) | — | 4,007/4,007 (rows) | 0 | 0 |

Global ledger (`claims/cli.py validate`, after ingest): **1,938,704 claims** in 13 files,
**0 schema errors**, claim_id recomputed 1,938,704, **211,990 anchor files exist and sha match**
(0 missing, 0 bad), 7,354 line anchors good, 0 option orphans, 0 bad subject classes, licence
missing 0. `claims/run_all.py` parity is unchanged (the T7 adapters write no existing source and
no store record); T7 added new subjects only.

Ledger deltas: claims **1,717,290 → 1,938,704** (+221,414); subjects **140,291 → 191,609**
(+51,318 = 27,566 knobs + 16,371 packages + 7,381 proposed programs); status: active
1,685,901 → 1,899,070 (+213,169), conflict 0 → **634** (new status in the ledger), proposed
31,389 → 39,000 (+7,611); tiers now T1 1,674,504 · T2 4,736 · T3 18,987 · T4 10,992 · T5 8,071 ·
**T7 221,414**; ledger files +192 MB (tldr 53.1 MB, homebrew 51.5 MB, nix 83.6 MB, ubuntu-cnf
3.7 MB), SQLite index +175 MB.

New predicates registered as `ext` in `claimlib.PREDICATES` (existing rows 0 before):
`has_version` (text), `has_licence` (text), `has_homepage` (text) — `requires` covers
`depends_on`; documented in `claims/README.md`.

## 6. Reproduce

```bash
python3 adapters/run.py all --ledger-docs     # 4 sources, validate, idempotence, ADAPT-*, CLAIMS-{stats,validation}.json (~2.5 min)
python3 adapters/run.py tldr                  # one source (~15 s first run with fetch/extract, 3 s after)
python3 claims/cli.py query --source tldr --predicate has_example --subject program:ubuntu:ls --limit 2
python3 claims/cli.py query --source nix --subject knob:nix:services.nginx.enable
python3 claims/cli.py query --source ubuntu-cnf --status conflict --predicate owned_by_package --limit 5
```

Staged state: `data/sources/{tldr,homebrew,nix,ubuntu-cnf}/2026-12-26/{_manifest.json,_mapping.json,…}`
(git-ignored). `ubuntu-cnf` re-fetch needs the `codex-ubuntu-26.04` VM (`limactl start` + copy, done
by `fetch()` when `commands.db` is missing).

## 7. Open questions

1. **T7 text verbatim vs pointer (§11).** The ledger stores the text (example commands, intents,
   page summaries, caveats, nix descriptions) as the claim value next to the anchor. Under
   CC-BY-SA-4.0 (tldr) shipping that text needs attribution + share-alike; the licence ledger names
   the text fields and the attribution per source. A pointer-only mode (`value: ref`, text read
   from the cache at view time) is a per-source switch in the adapter, not built.
2. **`proposed` subject lifecycle.** 5,905 `program:tldr:*` + 1,476 `program:ubuntu:*` are proposed
   with `candidate_match`. When does a proposed name become a real subject — a curated allow-list, a
   second family match, or a program snapshot that includes it? Until then they are excluded from
   every "existing subject" computation.
3. **Subcommand pages.** tldr `git-commit`-style pages (579 dash-prefixed names whose prefix is a
   program) cannot be merged because the ledger has no `program:<family>:<name>#<subcmd>` subject
   (0 today). When subcommand subjects land, a second tldr pass maps them.
4. **nix-json is an archived snapshot** (2025-04-04). The adapter pins the release and records the
   archive note; a refresh needs `nixosOptionsDoc` output (JSON schema differs: `_type` objects,
   `loc`) — a `nix_json` vs `nix_optionsdoc` fetch variant.
5. **Cross-module nix options** (644 shared names, 189 differing type/default): one `knob:nix:<x>`
   per protocol §8 with `module` in the qualifiers. If a knob view should be per module, the
   subject needs a module segment (`knob:nix:<module>:<option>`) — a protocol decision.
6. **Homebrew API is a moving source**: the release date is the fetch date and the manifest records
   both the 2-R46 cache sha and the new sha. Re-ingest on a later date is a new release
   (release = date), not an overwrite.
7. **ubuntu-cnf coverage**: 46,805 commands (48,027 rows) belong to no family snapshot — real
   Ubuntu universe binaries. They are only listed (`_unmapped.jsonl`); a Ubuntu universe snapshot
   (phase 3 Contents) or a family snapshot extension would turn them into subjects. The 633
   ownership conflicts are mostly *alternative providers*; a `provider_set` view over the T7 rows
   would express "shipped by any of" better than `conflict`.
8. **`views` not rebuilt**: no card/graph/doc builder reads T7 claims yet (T7 is alternate/seed; the
   consumers — lingual examples, `has_example` on cards, system knob view — are later tasks).
