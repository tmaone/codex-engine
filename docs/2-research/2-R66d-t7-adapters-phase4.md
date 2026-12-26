# 2-R66d — T7 phase 4 adapters: NL2Bash, navi cheats, cheat cheatsheets, UnixMan Corpus

| Field | Value |
|---|---|
| **Item** | Task 2-R66d — intent and example corpora as T7 claims: NL2Bash `data/bash` (MIT), cheat/cheatsheets (CC0-1.0), navi cheats / denisidoro/cheats (CC0-1.0), UnixMan Corpus (fetched, licence unstated); validate (0 errors, anchors, idempotent), record conflicts, licence-ledger entries, report |
| **Status** | **complete** — 4 new T7 sources, **256,354 claims** (nl2bash 205,030 · unixman 29,418 · cheat-sheets 17,816 · navi-cheats 4,090); ledger **2,258,876 → 2,515,230 claims** on **341,279 → 341,441 subjects**; T7 **797,940** (31.7 % of the ledger); per-source validation **0 errors**, all anchor files sha ok, **re-run adds 0** for all four; **0 conflicts** (descriptive predicates), **162 proposed** subjects; licence ledger +4 entries (17 sources); `ADAPT-t7-{nl2bash,cheat-sheets,navi-cheats,unixman}.json` written; global validation 0 errors |
| **Basis** | protocol `28` §3 (T7 alternate/seed/example), §6 (anchored, mapped never merged, licence ledger — §6.3 licence gates shipping, never evaluation), §7 (ingestion contract), §8 (subject ids `program:<family>:<name>`); 2-R66a (`adapters/` framework, tldr is the intent_example precedent), 2-R66b (`pre_exists` another-tier rule), 2-R66c (phase-3 report); 2-R46 `LEVERAGE-ingest-plan.json` phase 4, `LEVERAGE-candidates.json` |
| **Host** | macOS 27.3.1 arm64, network on (api.github.com, raw.githubusercontent.com, codeload.github.com, aclanthology.org) |
| **Artifacts** | `docs/2-research/data/program-surface/ADAPT-t7-{nl2bash,cheat-sheets,navi-cheats,unixman}.json`, refreshed `ADAPT-t7-{summary,licences}.json`, `data/sources/LICENCES.json`; refreshed `docs/2-research/data/claims/CLAIMS-{stats,validation}.json`; raw cache `data/sources/<sid>/2026-12-26/` (git-ignored, 5.3 MB) |
| **Code** | `adapters/intent_corpus.py` (shared mapper), `adapters/cheat_sheet_common.py` (shared cheatsheet parser/mapper), `adapters/nl2bash.py`, `adapters/cheat_sheets.py`, `adapters/navi_cheats.py`, `adapters/unixman_corpus.py`, `adapters/common.py` (+4 `LICENCES` entries), `adapters/run.py` (registers four, `TASKS` 2-R66d), `adapters/README.md`, `claims/README.md` |

---

## 1. Verdict

**The intent/example corpora are in the ledger: 256,354 claims from four external sources, on existing program subjects, valid, idempotent, licence-ledgered, 0 conflicts.** `intent_example` grows 6.3× (24,071 → 152,056) and `has_example` 4.7× (34,728 → 163,097); **5,509** program subjects now carry an intent example (was 5,407, tldr only) and **16,049** an example record.

| source | claims | licence | mapped | unmapped / not emitted |
|---|---|---|---|---|
| `nl2bash` | **205,030** (active 204,990 · proposed 40) | MIT (`data/bash/LICENSE`); the repo's GPL-3.0 code tree is not touched | **11,904 of 12,607** NL↔command pairs (94.4 %), 173 names → **102,495** (pair, family) claims on **1,237** program subjects, 102,535 `has_example` | 703 pairs → `_unmapped.jsonl`: 40 unmapped program names → `proposed`, 24 placeholder, 14 shell builtin, 14 not proposable, 11 file-like, 1 unparsed |
| `cheat-sheets` | **17,816** (active 17,708 · proposed 108) | **CC0-1.0** (README + `.github/LICENSE.txt`; the 2-R46 plan said MIT) | **1,433 of 3,511** entries (40.8 %) on **1,207** program subjects (275 sheets, 270 produced claims) | 2,078 entries → `_unmapped.jsonl` (570 names); 108 unmapped **sheet** names → `proposed`; 222 entries have no comment (`has_example` only) |
| `navi-cheats` | **4,090** (active 4,076 · proposed 14) | CC0-1.0 (denisidoro/cheats `LICENSE`) | **347 of 611** entries (56.8 %) on **382** program subjects (33 `.cheat` files, 32 produced claims) | 264 entries → `_unmapped.jsonl` (26 names); 14 unmapped sheet names → `proposed` |
| `unixman` | **29,418** (all active) | **no licence stated** (repository has no LICENSE; paper states none) | **2,951 of 11,484** pairs (25.7 %), 185 names → **14,709** (pair, family) claims on **668** program subjects | 8,533 pairs → `_unmapped.jsonl` (381 names); **no proposals** (commands are tokenised) |
| **total** | **256,354** | 4 entries | 3,494 program subjects (1,237 + 1,207 + 382 + 668, subject sets overlap) | 162 proposed subjects |

**What the ledger gains:** an English intent corpus per program that is 6× larger than tldr's — NL2Bash's 12,607 expert-written NL↔command pairs (tldr has 24,071 examples over 5,407 pairs, NL2Bash adds 11,904 pairs × families), 3,511 cheat entries (cheat) and 611 navi entries with argument placeholders `<…>`, and 11,484 man-page-mined pairs (UnixMan). **1,897** program subjects now carry intent examples from **≥ 2** independent corpora (2 corpora: 950 · 3: 541 · 4: 284 · 5: 122) — the first cross-corpus intent material the ledger has.

**No silent overwrite, no invented subject:** `active` claims only on program subjects from the pre-ingest universe (7,089 names; order-independent via `pre_exists`); unmapped names are `proposed` under the source's own namespace and never merged. **0 conflicts** because `intent_example` / `has_example` are descriptive alternates by definition (not in `CONFLICT_PREDICATES`, exactly as tldr recorded 0 in 2-R66a §4).

**Corrections to the 2-R46 plan found while ingesting:** (1) **cheat/cheatsheets is CC0-1.0, not MIT** — the record is the actual licence; (2) **UnixMan's release carries tokenised commands** (typed skeletons, not the original command strings) and **has no licence statement**; it is ingested with `command_form: tokenized` on every record and `licence_status: unstated`, per protocol 28 §6.3 (evaluate now, shipping decision separately); (3) tldr translations were **not** ingested (English scope, as instructed).

## 2. Sources

| source | files (staged, sha256 in the manifest) | bytes | records |
|---|---|---|---|
| `nl2bash` | TellinaTool/nl2bash @ `d6b9f5bdff45…` (master head 2026-04-18): `data/bash/all.nl` (1,032,340 B, sha `1db0c529…`), `data/bash/all.cm` (575,091 B, sha `3a72eace…`), `data/bash/LICENSE` (MIT, 1,075 B) | 1.6 MB | 12,607 line-aligned pairs |
| `cheat-sheets` | cheat/cheatsheets master tarball @ `36bdb99dcfad…` (head 2022-12-17, repo unchanged since): 275 sheets at the root + `.github/LICENSE.txt` (CC0 1.0, 7,048 B) extracted under `sheets/` | 99 KB gz | 275 sheets, 8,867 lines, 3,511 entries |
| `navi-cheats` | denisidoro/cheats master tarball @ `1339965e9615…` (head 2023-04-27): 33 `*.cheat` under topic dirs (`code/git.cheat`, `pkg_mgr/*.cheat`, `os/osx.cheat`, …) + `LICENSE` (CC0 1.0) | 19 KB gz | 33 sheets, 2,104 lines, 611 entries |
| `unixman` | yakazimir/Code-Datasets @ `c2233baf0d2a…` (head 2018-09-20), `data/unixman/`: `unixman.e` (191,416 B, sha `7cb89fb9…`, 11,484 descriptions), `unixman.f` (120,706 B, sha `e95a321e…`, 11,484 tokenised commands), `data_info.txt` (199 B); **no LICENSE file** | 312 KB | 11,484 pairs |

**UnixMan provenance.** Richardson & Kuhn, *UnixMan Corpus: A Resource for Language Learning in the Unix Domain*, LREC 2014 (https://aclanthology.org/L14-1635/). The paper states no licence and the publishing repository (`yakazimir/Code-Datasets`, "Original data for the text to code experiments of Richardson and Kuhn") has no LICENSE file; the corpus is mined from Unix/Linux/macOS man pages (mixed per-page licences). Recorded as `licence_status: unstated` in the licence ledger; no licence text is invented.

**NL2Bash provenance.** `data/bash` is the dataset split (README: "12k one-line Linux shell commands used in practice and their natural language descriptions provided by experts"); its own `LICENSE` is MIT ("Copyright (c) 2020 NL2Bash dataset") while the repository root is GPL-3.0 → only `data/bash` is staged and cited, the code tree is never read (plan flag: "take data/bash only").

## 3. Anchors (all line + per-file sha256, no derived index needed)

These corpora are plain text, so every claim is anchored on the line that holds its string:

| source | claim | anchor |
|---|---|---|
| `nl2bash` | `intent_example` | `all.nl` line *i* (pointer label `pair[i].nl`) |
| `nl2bash` | `has_example` | `all.cm` line *i* (pointer label `pair[i].cm`); both line numbers in the qualifiers (`nl_line`, `cm_line`) |
| `cheat-sheets` | `intent_example` | `sheets/<name>` lines of the comment block (`line`…`end_line`) |
| `cheat-sheets` | `has_example` | `sheets/<name>` command line (`line`…`end_line` for `\` continuations) |
| `navi-cheats` | same, file `sheets/<topic>/<name>.cheat` (33 `.cheat` files) | same |
| `unixman` | `intent_example` | `unixman.e` line *i* |
| `unixman` | `has_example` | `unixman.f` line *i* (`e_line`, `f_line` in the qualifiers) |

`validate_source` counts the text-file pointer as a label (pointer_unchecked) and the line + sha as the resolvable anchor: nl2bash 2 files / 205,030 labels, cheat-sheets 270 files, navi-cheats 32 files, unixman 2 files — all sha ok, 0 lines beyond EOF.

## 4. Mapping per source

### 4.1 What is claimed, on which subject

All four use the tldr shape (2-R66a §3.1): per (example, family) **two** claims —

* `intent_example` (text): the English description. nl2bash: the NL line, with the platform marker `(GNU specific)` etc. stripped into `qualifiers.platform_note` (45 pairs) and the rest verbatim (typos included, e.g. "Calculte"); cheat/navi: the `#` comment block (multi-line comments joined with a space); unixman: the `unixman.e` line verbatim (lower-cased, detokenised).
* `has_example` (record): `{corpus, index|sheet, intent, command, language: "en", …}` — nl2bash adds `program`, `platform_note`; cheat/navi use `sheet`, `index` (cheat adds `# or:` → `qualifiers.comment_marker: "or"`; sheet tags in `qualifiers.sheet_tags`); unixman adds `command_form: "tokenized"`.

Subject = `program:<family>:<name>` for **every family whose snapshot holds the invoked program** (pre-ingest universe; 2.14 families per name on average for this name set, 8.7 for NL2Bash's common utilities). No `intent:<class>` subject: the ledger's only `intent_example` usage (tldr) is on program subjects, and no `intent:` subject exists in the ledger (subject-class census: 0).

**How the invoked program is found** (`intent_corpus.leading_program`): the first command word of the command line — leading subshell markers, `VAR=` assignments and flags skipped; wrapper words (`sudo`, `env`, `nohup`, `xargs`, `time`, `nice`, `command`, `exec`, `strace`, `watch`, `eval`, `setsid`, `ionice`, `fakeroot`, `pkexec`, `chroot`, `su`, `run0`, shell keywords) are skipped **only when they are not themselves a program of the family snapshots**, so `su`/`time` stay the subject where the ledger holds them. Not a shell parser: the leading compound command is used (`top -b | sed …` → `top`), pipeline stages are not.

### 4.2 `nl2bash` — 12,607 NL↔command pairs, 94.4 % mapped

| | n |
|---|---|
| pairs | 12,607 |
| mapped pairs (leading program held by ≥ 1 family) | **11,904** · 173 distinct names |
| `intent_example` 102,495 + `has_example` 102,535 (of which 40 on proposed subjects) | **205,030** |
| unmapped pairs | 703 · 103 names |
| platform markers | `(GNU specific)` 28 · `(Linux specific)` 7 · `(Linux-specific)` 5 · `(GNU specific: top)` 1 · `(Mac OSX specific)` 3 · `(BSD specific)` 1 |

* Family distribution of the mapped pairs: fedora 11,779 · macos 11,606 · nixos 11,395 · ubuntu 11,352 · gentoo 11,308 · debian 11,307 · arch 11,297 · alpine 11,269 · opensuse 11,182.
* Platform rule (tldr's `common`/`linux`/`osx` rule): a `(GNU …)`/`(Linux …)` marker restricts the claim to the 8 Linux families, a `(Mac OSX …)`/`(BSD …)` marker to `macos`, no marker → every family holding the name. 45 pairs are restricted.
* Unmapped 703: 40 names → `proposed` `program:nl2bash:<name>` (one `has_example` record of the first pair, `candidate_match: []`, qualifiers `pair_count`, `first_command`, `first_intent`); 24 placeholder (`foo`, `my_program`, `any_command_…`), 14 shell builtins (`set`, `shopt`, `history`, `export`, …), 14 not proposable (uppercase/`$`/punctuation), 11 file-like (`script.sh`, `file.txt`, `itemlist.json`), 1 unparsed. 40 proposals include real tools absent from the snapshots (`chromium`, `cowsay`, `inotifywait`, `matlab`, `mongo`, `mpv`, `mvn`, `mysqldump`, `node`, `octave`, `pg_dump`, `php`, `sshpass`, `vagrant`, `xhost`, …) and a few leftovers (`xxx`, `en1`, `series.bc`, `any_command_what_produces_relative_path_names`) — see §8.2.

### 4.3 `cheat-sheets` — 275 sheets, 3,511 entries, 40.8 % mapped

Parser (`cheat_sheet_common.parse_sheet`): optional YAML front matter (`tags:`, `syntax:`), `# comment` blocks (multi-line joined), the command lines that follow, `# or:` lines (16) re-use the previous comment as the intent (`comment_marker: "or"`), trailing-`\` continuations joined, blank lines close a block. **Indentation is not a continuation**: the sheets use indentation for prose too (the `7z` and `r2` sheets are manual dumps) — 796 indented lines follow a non-backslash line, so only `\` continues.

* 275 root files (`.github/` and `vim-plugins/` skipped, counted), 8,867 lines, 3,511 entries → **1,433 mapped** (1,207 program subjects), 2,078 unmapped (570 names), 222 entries without a comment (`has_example` only).
* Subject rule: the command word's families; if the command word is not a program of any family **and the command word is lowercase** (a command, not a prose capital), the **sheet's own name** stands in — a sheet is the unit of curation. `by: command-word | sheet-stem` in the qualifiers.
* Unmapped 2,078 entries: 259 unmapped program names, 256 not proposable (prose capitals, punctuation), 30 unparsed, 18 builtin, 4 file-like, 3 placeholder → `_unmapped.jsonl`.
* Proposals: **108 unmapped sheet names** → `program:cheat-sheets:<sheet>` (`has_example` record of the first unmapped entry, `candidate_match: []`, `unmapped_entries`). Sheet-level, not command-level: `r2`'s `af+`, kitty's `ctrl+shift+t`, vim's `add`/`call` are subcommands / key bindings of the sheet's program, not candidate programs. The names read as real tools: docker, kubectl, nmap, conda, ffmpeg, gh, go, hg, bat, fzf, poetry, pyenv, salt, slurm, terraform, vagrant, zfs, … plus topic sheets (`ansi`, `lib`, `readline`, `stdout`, `sport`).
* 96 sheets carry front-matter tags (kept in `qualifiers.sheet_tags`).

### 4.4 `navi-cheats` — 33 sheets, 611 entries, 56.8 % mapped

navi syntax: `% tags` header lines (51, header tags of a file kept; `$ var: cmd` definitions (74) ignored — they are navigation variables, not commands). `os/osx.cheat` is macOS-only: its entries are restricted to the macos family (a sheet-level platform rule like nl2bash's markers).

* 33 `.cheat` files, 2,104 lines, 611 entries, all with a comment → **347 mapped** (382 program subjects), 264 unmapped (26 names), **14 proposed** sheet names (android, cf, docker, eopkg, firebase, flatpak, fly, httpie, javascript, k3d, kubernetes, mysql, rsfetch, shell).
* 32 files produced claims (1 sheet has no mapped entry); `%` tags on all 33.

### 4.5 `unixman` — 11,484 pairs, 25.7 % mapped, commands tokenised

`unixman.e` line *i* ↔ `unixman.f` line *i*. The `.f` side is the corpus's typed skeleton: `snmpnetstat -v options -c options -cp protocol agent`, `paste - - -`, `reindexdb dbname test`; clause-initial verbs of SQL/API command types (`alter`, `create`, `drop`, `name`, `filename`) are leading "words" that are not programs.

* 11,484 pairs → **2,951 mapped** (185 names; 668 subjects; macos 2,784 · fedora 1,783 · gentoo 1,498 · nixos 1,495 · debian 1,485 · ubuntu 1,482 · arch 1,447 · opensuse 1,417 · alpine 1,318).
* 8,533 pairs unmapped (381 names: 359 unmapped program, 10 placeholder, 7 builtin, 4 not proposable, 1 file-like, 1 unparsed) → `_unmapped.jsonl`. **No proposals**: the leading word of a tokenised skeleton is often a command type, not a candidate program (`alter`, `name`, `drop` would be proposed en masse).
* Every record carries `command_form: "tokenized"` (value + qualifier); the original command strings are not in this release (`rank_list_orig.txt` is a per-slot ranking list, not aligned with the descriptions).
* `confidence` 0.75 (one step below the other three corpora's 0.8) for the tokenised commands.

## 5. Conflicts

| source | predicate | conflict | agreement | why |
|---|---|---|---|---|
| `nl2bash`, `cheat-sheets`, `navi-cheats`, `unixman` | `intent_example`, `has_example` | **0** | — | descriptive alternates by definition (protocol 28 §3 `example`; not in `CONFLICT_PREDICATES`), exactly like tldr's 0 in 2-R66a §4 — a second English sentence for the same program is not a disagreement |

There is nothing to overwrite: the four sources write only `program:` subjects and only the two text predicates. Where the ledger already held an `intent_example` for a subject (tldr), the new claims sit next to it as alternates (e.g. `program:ubuntu:tar` now has tldr's intents + 7 cheat-sheets entries + nl2bash pairs). 1,897 subjects carry intents from ≥ 2 corpora.

## 6. Validation, idempotence, ledger

| source | claims | schema err | claim_id recompute | anchor files (sha ok) | line anchors | pointers | invented subjects | idempotence (2nd pass added) |
|---|---|---|---|---|---|---|---|---|
| nl2bash | 205,030 | 0 | 205,030/205,030 | 2 (2) | 2 files, 0 bad | 205,030 labels on text files | 0 | 0 |
| cheat-sheets | 17,816 | 0 | 17,816/17,816 | 270 (270) | 270 files, 0 bad | 17,816 labels | 0 | 0 |
| navi-cheats | 4,090 | 0 | 4,090/4,090 | 32 (32) | 32 files, 0 bad | 4,090 labels | 0 | 0 |
| unixman | 29,418 | 0 | 29,418/29,418 | 2 (2) | 2 files, 0 bad | 29,418 labels | 0 | 0 |

Global ledger (`claims/cli.py validate`, `CLAIMS-validation.json`): **2,515,230 claims validated** (26 files), **0 schema errors**, claim_id recomputed 2,515,230, **214,360 anchor files sha ok** (0 missing, 0 bad), 9,717 line-anchored files 0 bad, 0 option orphans, 0 bad subject classes, licence missing 0. T7 = **797,940** claims in 17 sources; summary checks `all_validations_ok: true`, `all_idempotent: true`.

Ledger deltas: claims **2,258,876 → 2,515,230** (+256,354); subjects **341,279 → 341,441** (+162 = the proposed program subjects); status active 2,209,041 → 2,465,233 (+256,192), conflict 4,458 (unchanged), proposed 45,377 → **45,539** (+162); T7 541,586 → **797,940** (24.0 % → 31.7 %); by subject class `program` 27,369 → 27,531; `intent_example` 24,071 → **152,056**, `has_example` 34,728 → **163,097**; ledger files 4.68 → **4.92 GB** (+240 MB: nl2bash 193.1, unixman 26.6, cheat-sheets 16.4, navi-cheats 4.0); SQLite 1.56 → 1.72 GB. No new predicate, no claimlib change.

Licence ledger (`data/sources/LICENCES.json` = `ADAPT-t7-licences.json`, 17 sources): + `nl2bash` (MIT, data/bash only), `cheat-sheets` (CC0-1.0, plan's MIT corrected), `navi-cheats` (CC0-1.0), `unixman` (**no licence stated**, `licence_status: unstated`, redistribution note: do not bundle until the authors confirm). Every claim carries its source's `claim_licence` string (validator-enforced).

## 7. Reproduce

```bash
python3 adapters/run.py navi-cheats          # tarball 19 KB → 4,090 claims, ~2 s
python3 adapters/run.py cheat-sheets         # tarball 99 KB → 17,816 claims, ~3 s
python3 adapters/run.py unixman              # 3 raw files → 29,418 claims, ~4 s
python3 adapters/run.py nl2bash              # all.nl + all.cm 1.6 MB → 205,030 claims, ~25 s
python3 adapters/run.py navi-cheats --ledger-docs   # + CLAIMS-{stats,validation}.json (~2 min full validation)
python3 claims/cli.py query --subject program:ubuntu:tar --predicate intent_example --source cheat-sheets --limit 3
python3 claims/cli.py query --subject program:macos:git --predicate has_example --source navi-cheats --limit 2
python3 claims/cli.py query --subject program:fedora:top --predicate intent_example --source nl2bash --limit 2
python3 claims/cli.py query --source nl2bash --status proposed --limit 5
```

Each run stages into `data/sources/<sid>/2026-12-26/` (`all.*`, `sheets/`, `_manifest.json`, `_mapping.json`, `_unmapped.jsonl`; git-ignored), fetches the commit via the GitHub API when no manifest exists (pinned fallback constants in the adapters). Re-run: 0 added.

### 7.2 Traps met (fixed in the adapters)

1. **cheat/cheatsheets is CC0-1.0, not MIT.** `.github/LICENSE.txt` is CC0 1.0 Universal and the README says so; the 2-R46 plan listed MIT. The licence entry records CC0-1.0 and the disagreement.
2. **UnixMan has no licence and its commands are tokenised.** Repository has no LICENSE file (checked tree: 1,960 paths, no licence), paper states none → `licence_status: unstated` per protocol 28 §6.3; `unixman.f` is a typed skeleton (`command_form: tokenized`), the original strings are not in the release.
3. **Cheatsheet indentation is not continuation.** 796 indented lines follow a non-backslash line (7z/r2 manual dumps, prose); continuing on indentation merged dozens of lines into one "command". Continuation is `\` only.
4. **A capitalised first word is prose, not a command.** Without the lowercase rule the sheet-stem fallback turned `7z`'s "A file archiver with highest compression ratio" into a command of `program:*:7z`.
5. **`# or:` alternatives (cheat, 16)** must inherit the previous comment as intent; parsed as their own comment they would give the intent "or:".
6. **A sheet is the unit of curation.** Proposing each unrecognised command word produced r2 subcommands (`af+`, `aeim`, `cdq`) and kitty key bindings (`ctrl+shift+t`, 40 of them) as candidate programs; proposals are now sheet-level (108 cheat sheets, 14 navi sheets).
7. **navi `% tags` and `$ var: cmd` lines** (51 / 74) are not commands; `os/osx.cheat` entries are macOS-only (restricted to macos, otherwise `cp -RX` would land on 8 families).
8. **NL2Bash platform markers are annotations, not text** (`(GNU specific)` etc., 45 pairs): stripped into `platform_note`, used to restrict the families.
9. **NL2Bash repository is GPL-3.0 while `data/bash` is MIT**: only `data/bash` is staged and read; the manifest records the scope.

## 8. Open questions

1. **UnixMan licence is unstated.** Ingested under protocol 28 §6.3 ("licence gates shipping, never evaluation"); the text fields must not be bundled until the authors confirm a licence. A pointer-only mode (`value: ref`) would be the safe alternative (as in 2-R66a §7.1).
2. **UnixMan commands are skeletons.** `has_example.command` is tokenised (`snmpnetstat -v options -c options -cp protocol agent`). Detokenising with a synopsis-driven grammar or re-mining the same man pages (phase 2 man corpus) would give real command strings; until then the `intent_example` text is the usable half of those pairs.
3. **Proposal quality.** 40 nl2bash names (3 clearly template leftovers: `xxx`, `en1`, `series.bc`), 108 cheat sheet names (topic sheets `ansi`, `lib`, `readline`, `sport`), 14 navi sheet names (`shell`, `javascript` topics). Two names are proposed under two namespaces (`docker`, `mysql` in both cheat-sheets and navi-cheats). A curated allow-list or a merge-proposals step is the same open question as 2-R66a §7.2.
4. **Per-family duplication.** Like tldr, every example is emitted once per family holding the name — nl2bash's 11,904 pairs become 102,495 `intent_example` + 102,535 `has_example` claims (80 % of this phase). It is the ledger's model (`program:ubuntu:top` ≠ `program:fedora:top`), but a view must dedupe by `qualifiers.index` / `(corpus, index)`; if the ledger prefers one claim per example, a `ct`-like scope qualifier instead of the family loop is the protocol decision.
5. **No per-family platform gating beyond markers.** nl2bash unmarked pairs go to `macos` too (11,606 of 11,904 mapped pairs include macos), although the corpus is Linux shell usage; the markers are the only platform evidence in the source.
6. **Cheat sheet prose sheets.** `7z` and `r2` are manual dumps, not cheatsheets — their lines pass the parser as entries and a fraction lands as `has_example` on the program when the leading word is the program (`7z a -t7z …` fine, `-t7z 7z archive` odd). A sheet-level `is_prose` heuristic (share of lines starting with `-` or containing `:` patterns) could exclude them.
7. **tldr translations not ingested** (44 languages, 35,897 pages): out of scope while the lingual protocol is English-only; the tldr adapter already tags `language: en`, so a translation adapter can map the same `program:<family>:<name>` subjects.
8. **Views not rebuilt.** No builder reads `intent_example`/`has_example` yet; the consumers are the lingual produce (NL→command examples per program, a-priori eval prompts) and the card's example block. Suggested first query: `intent_example` per `program:<family>:<name>` grouped by `source_id`, deduped on `(corpus, index)`.
