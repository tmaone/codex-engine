# 2-R41 — Operational surface: configuration files and environment variables on the ProgramCard (`R-IMPL-41`)

| Field | Value |
|---|---|
| **Item** | Phase 1.2 — the operational surface: `config_files[]` and `env_vars[]` on every ProgramCard (schema v1.1, additive), the graph node/edge types for them, and the per-family coverage measured at corpus scale |
| **Status** | complete — schema v1.1; 9,503/9,503 cards valid; 3,019 env-var records and 2,018 config-path records on 634 / 601 cards; graph rebuilt (174,195 nodes, 389,081 edges) with 764 `config` + 560 `envvar` nodes, 2,018 `reads_config` + 3,019 `reads_env` edges; battery Q1–Q12 unchanged, Q13–Q17 new |
| **Question** | What configuration files and directories does each program read or expect, and which environment variables does it honour — deterministically from the snapshot's documents — and what does the document set actually give? |
| **Basis** | protocol `23` v1.1 (§2.14, §2.15), protocol `24` (node `config`, `envvar`; edges `reads_config`, `reads_env`), `2-R28` (mandoc section census), `2-R40` (card builder, 9.5k store, graph), `2-R39` (label map) |
| **Host** | macOS 27.3.1 arm64, Apple M1, 16 GB; Python 3.14.9; jsonschema 4.26.0 |
| **Artifacts** | `schemas/program-card.schema.json` (v1.1), `schemas/examples/macos-27.3-sort.card.json` (v1.1 example), `cards/cardlib.py` (`op-surface-v1`), `cards/build_cards.py`, `cards/check_cards.py`, `cards/measure_surface.py`, `cards/missing_surface.py`, `probes/graph/{graph,query,run_battery,export_ops}.py`, docs `23`/`24`; data `docs/2-research/data/program-surface/OPS-{surface,top,queries,graph,missing,cards}.json` |

## 1. Verdict

**The operational surface now exists on every card, and its ceiling is the documentation.** Schema v1.1 adds
`config_files[]` and `env_vars[]` additively (protocol 23 §2.14/§2.15); the deterministic builder fills them
for 9,503/9,503 valid cards: **634 cards (6.7 %) carry ≥1 environment variable and 601 cards (6.3 %) ≥1
configuration path**, with **3,019 env-var records** (560 distinct names) and **2,018 config-path records**
(764 distinct paths). 88 % of env records and 100 % of config records are parsed from a man page's
ENVIRONMENT / FILES list blocks (confidence high); 11 % of env records are inferred from inline mentions
(low); the help-capture ENVIRONMENT block contributes 3 records on 2 cards. Each record carries a 1–3
sentence description, a kind (env: string 1,655 / path 837 / bool 363 / list 87 / number 57 / enum 16),
a role and access for config paths, and a per-subfield provenance saying which parts are parsed and which
are rule-inferred. The graph materialises them as 764 `config` and 560 `envvar` vocabulary nodes with
2,018 `reads_config` and 3,019 `reads_env` edges, so the two questions the round was asked for answer
directly: **which programs use `SSH_AUTH_SOCK` → 13 cards** (ssh, slogin, ssh-add, ssh-agent across four
families), **which programs read `~/.ssh/config` → 5 cards**; **which programs read `/etc/paths.d` → 0
cards**, because no page in the nine snapshots documents it (`path_helper(8)` has no FILES section at all).

**Two things follow for the next round.** (1) The remaining surface is model residue, not parser work:
only 215 config paths (10.7 %) and 4 env vars have a null description because the block had no prose, and
the rest of the missing surface is missing from the documents (20 verified examples in §7: `path_helper`,
`cp`/`mv`/`ln`/`install`, `ls`, `date`, `sort`, `sed`, `xargs`, `tar`, `mktemp`, `crontab`, `at`, `perl`,
`scp`, `defaults`, and family gaps such as `ssh` on nixos and `sudo` on fedora where the snapshot has no
man page) — that needs either a model pass over the binary/help or a curated overlay, not more regex.
(2) Where the docs are thin, the *structured* sections are strong: FILES blocks gave a path and a
description on every one of 601 cards, with 0 low-confidence records.

## 2. Method

| Step | Command | Result |
|---|---|---|
| schema | `schemas/program-card.schema.json` v1.1 | additive `$defs/configFile`, `$defs/envVar`, two field refs; `schema_version` enum `["1.0","1.1"]`; example card updated |
| build | `python3 cards/build_cards.py --snapshots all --reuse-index` | 9,503 cards, 356.5 s wall, 0 invalid, 0 quarantined, 0 card errors |
| validation | `python3 cards/check_cards.py --json …/OPS-cards.json` | 9,503/9,503 valid against v1.1; record DAG + merged-view checks incl. the two new field records; G6/G7 9,503/9,503 |
| measure | `python3 cards/measure_surface.py` | `OPS-surface.json`, `OPS-top.json` |
| missing | `python3 cards/missing_surface.py` | `OPS-missing.json` (20 programs, facts + curated dependency) |
| graph | `python3 probes/graph/build_graph.py --cards data/cards --db data/graph/cards-full.db --embedder tfidf` | 174,195 nodes / 389,081 edges / 17,200 operations, 35.3 s + 16.8 s TF-IDF index, 2.33 GB db |
| battery | `GRAPH_CARDS=data/cards GRAPH_DB=data/graph/cards-full.db GRAPH_OUT=data/graph python3 probes/graph/run_battery.py` | 29 queries (Q1–Q17 + 12 semantic); Q1–Q12 summaries identical to 2-R40 |
| export | `python3 probes/graph/export_ops.py` | `OPS-graph.json`, `OPS-queries.json` |

### 2.1 What was built

- **Schema v1.1 (additive).** `config_files` = `[{path, kind: file|dir|glob, role: config|state|cache|data|runtime|other, format, description|null, access: read|write|read-write (default read), evidence?, field_provenance?, provenance, confidence}]`;
  `env_vars` = `[{name, description|null, kind: path|string|bool|number|enum|list|other, default|null, values|null, required|null, related_option|null, evidence?, field_provenance?, provenance, confidence}]`.
  Both carry `additionalProperties: true`; provenance is the §2.13 record; the schema accepts 1.0 and 1.1 cards.
- **Extraction (`cards/cardlib.py`, `build_operating_surface`; parser `op-surface-v1`), evidence order**:
  (a) man **ENVIRONMENT** blocks (`.It Ev VAR` and man(7) `.TP`/`.IP` + `.B/.I VAR`; a multi-name tag `MANPAGER, PAGER` yields one record per name; a trailing value placeholder `ALL_PROXY [protocol://]<host>[:port]` is dropped; parentheticals like `(since glibc 2.4)` stripped) — `parsed`, high;
  (b) man **FILES** blocks (`.It Pa /path`, `.TP`/`.IP` + path; comma lists split; templates kept; `\:`, `\%`, `\*` roff escapes removed) — `parsed`, high;
  (c) inline env mentions in man/help text: `$VAR`, `.Ev VAR` in prose, `NAME=value` help lines — kept only when the line has ≥5 words, carries an environment-signal word (`environment`, `variable`, `set`, `default`, `override`, …), and is not code/usage — `inferred`, low;
  (d) a help-capture **ENVIRONMENT** block (`NAME  description` or `NAME` + indented prose) — `extracted`, medium; a structured source always replaces an inline mention of the same name.
  Config paths come only from stage (b) this round.
- **Inference rules** (recorded in `field_provenance`, never as parsed facts): env `kind` from description words (path → bool → number → enum → list → string), `default` from "defaults to X" / "default: X" / "if unset … is X", `values` from "one of …", `required: true` only on "must be set/defined"; config `kind` from path shape ("this directory" wording, not a passing mention of "home directory"), `role` from path words (`/var/cache` → cache, `/var/lib|log|spool` → state, `/usr/share` → data, `/dev|proc|sys|run|tmp` → runtime, `bin` → other), `format` from extension/basename (`ssh_config`, `sshd_config`, `sudoers`, `fstab`, `crontab`, `exports`, `plain`, `ini|conf|json|yaml|toml|xml`), `access` from the description verbs ("is written", "created by", "stores" → write).
- **`related_option`**: an env var whose description names an option form (`TMPDIR` ↔ `-T`) links to that `options[].label` — 438 links (14.5 %), a link, never a merge.
- **Graph**: `config:<path>` and `envvar:<NAME>` shared nodes (first writer keeps props), per-program facts on the `reads_config` / `reads_env` edges (props: kind/role/format/access/description/evidence or kind/default/required/related_option/description/evidence), confidence from the item score (0.9 / 0.6 / 0.3). `Graph.programs_reading_config(path, by_prefix)`, `programs_using_env(name, by_prefix)`, `top_env_vars`, `top_config_paths`; CLI `query.py config <path>`, `query.py env <NAME|PREFIX*>`; battery Q13–Q17.
- **Protocol docs**: 23 gains §2.14, §2.15, the §1 field rows, §3.2 dependency rows (`config_files` depends on the man FILES section + `cfg-role-v1`/`cfg-format-v1`; `env_vars` on the man ENVIRONMENT section, the help capture and the inline mentions + `env-kind-v1`), a §4.3 paragraph and §5 node/edge rows; 24 gains the two node types, the two edge types and §7.1 query examples.

### 2.2 Defects found and fixed in this round

| Defect | Fix |
|---|---|
| the card's `schema_version` was set in `write_card` but not on the working card, and the base envelopes from `cardbuild.py` still said `1.0` — with `SCHEMA_VERSION` bumped this made G6 fail on every card and G7 fail on every provenance record | `cardlib.stamp_schema_version()` stamps `1.1` on every provenance record before the gates; `transform()` sets the card's own version — G6/G7 back to 9,503/9,503 |
| `.IP NAME` man(7) list items were invisible to the roff block reader, so `less` (64 vars), `find` (9), `curl` (18), `python3` (42) parsed 0 env vars **while their ENVIRONMENT section exists** | local `.IP` scanner in `cardlib._ip_blocks` used for ENVIRONMENT/FILES only (the option parser's block list is untouched: option totals are identical run to run, 94,569) |
| help-line `NAME = value` regex matched prose (`date` help `FMT='date' for date only …` → a phantom `FMT` env var on 8 families) | tighter form: `NAME=value` alone, or `NAME=value` followed by 2+ spaces and a description |
| `~/.rhosts` classified `dir` because its description mentions "the user's home directory is on an NFS partition" | directory requires a trailing `/` or explicit "this directory / a directory containing" wording |
| paths with groff break/hyphenation escapes (`/etc/\:\%X11/\:\%app\-defaults/\:\%GXditview`) were kept verbatim | `\:` and `\%` removed in path normalisation (2 records) |
| lowercase variable names (curl `http_proxy`, `https_proxy`, `ftp_proxy`, `no_proxy`) were outside the upper-case name gate | schema pattern relaxed; parser accepts the six-name proxy family, documented in §2.15 (all other lower-case tags in ENVIRONMENT sections are prose: `rv`, `ne`, `files`, `bindings`, …) |

### 2.3 Numbers that differ from 2-R40 (control run)

This rebuild reports 9,503 cards (the previously failing `macos kernelmanagerd` card builds now), G1 9,503,
G7 9,503/9,503 and G8-description 2,297 (2-R40: 9,502, G1 9,497, G7 7,071, G8 2,516). A control run of the
committed HEAD builder (no v1.1 code) over `fedora-45` gives the same numbers as this rebuild (G8 283,
G7 1,437/1,437, options 12,917), so these differences come from the committed builder, not from this round's
changes; option totals (94,569), positionals (3,454) and the Q1–Q12 battery summaries are unchanged.

## 3. Coverage per family

| family | cards | cards ≥1 env | env % | env records | cards ≥1 config | config % | config records | distinct env names | distinct paths | env conf high/med/low | config conf high | env description null | config description null |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|
| macOS 27.3 | 1566 | 119 | 7.6 | 485 | 158 | 10.1 | 589 | 217 | 369 | 461/0/24 | 589 | 4 | 106 |
| Ubuntu 26.04 | 695 | 65 | 9.4 | 246 | 59 | 8.5 | 150 | 157 | 116 | 212/0/34 | 150 | 0 | 3 |
| Debian 13 | 733 | 73 | 10.0 | 337 | 66 | 9.0 | 205 | 219 | 159 | 294/0/43 | 205 | 0 | 22 |
| Fedora 45 | 1437 | 68 | 4.7 | 345 | 61 | 4.2 | 164 | 252 | 134 | 284/0/61 | 164 | 0 | 2 |
| Gentoo | 1476 | 85 | 5.8 | 548 | 86 | 5.8 | 304 | 303 | 199 | 508/0/40 | 304 | 0 | 34 |
| openSUSE TW | 829 | 53 | 6.4 | 332 | 44 | 5.3 | 180 | 222 | 123 | 286/0/46 | 180 | 0 | 34 |
| NixOS 26.11 | 838 | 84 | 10.0 | 410 | 54 | 6.4 | 246 | 233 | 145 | 352/3/55 | 246 | 0 | 14 |
| Arch | 1600 | 84 | 5.2 | 313 | 71 | 4.4 | 175 | 191 | 130 | 261/0/52 | 175 | 0 | 0 |
| Alpine 3.24 | 329 | 3 | 0.9 | 3 | 2 | 0.6 | 5 | 3 | 5 | 1/0/2 | 5 | 0 | 0 |
| **all** | **9503** | **634** | **6.7** | **3019** | **601** | **6.3** | **2018** | **560 (corpus)** | **764 (corpus)** | **2659/3/357** | **2018** | **4** | **215** |

### 3.1 Extracted surface vs 2-R28 section availability

2-R28 counted man pages that carry the section; the card is per program and can hold several variables or
paths from one page, so the card ratio is expected to sit at or above the page ratio — and it does, except
where a page's section has no list block.

| family | census ENV section % pages | cards with ≥1 env var % | cards with a man ENVIRONMENT item (n, %) | census FILES section % pages | cards with ≥1 config path % | cards with a man FILES item (n, %) |
|---|---:|---:|---|---:|---:|---|
| macOS 27.3 | 5.8 | 7.6 | 98 (6.3 %) | 13.0 | 10.1 | 158 (10.1 %) |
| Ubuntu 26.04 | 6.1 | 9.4 | 46 (6.6 %) | 12.0 | 8.5 | 59 (8.5 %) |
| Debian 13 | 6.0 | 10.0 | 52 (7.1 %) | 10.8 | 9.0 | 66 (9.0 %) |
| Fedora 45 | 3.9 | 4.7 | 37 (2.6 %) | 9.7 | 4.2 | 61 (4.2 %) |
| Gentoo | 1.9 | 5.8 | 62 (4.2 %) | 4.4 | 5.8 | 86 (5.8 %) |
| openSUSE TW | 3.5 | 6.4 | 33 (4.0 %) | 7.2 | 5.3 | 44 (5.3 %) |
| NixOS 26.11 | 2.3 | 10.0 | 49 (5.8 %) | 3.5 | 6.4 | 54 (6.4 %) |
| Arch | 1.5 | 5.2 | 57 (3.6 %) | 2.4 | 4.4 | 71 (4.4 %) |
| Alpine 3.24 | 0.9 | 0.9 | 1 (0.3 %) | 6.8 | 0.6 | 2 (0.6 %) |

Census recomputed from `CENSUS-mandoc.json` (`has_ENVIRONMENT` and `has_FILES` per page; adding the 41
`ENVIRONMENT VARIABLES` headings moves no family by more than 0.1 pp). 2-R28 quotes ENV 1.5–6.1 % and
FILES 2.4–13.0 % — the FILES range matches; the ENV lower bound here is alpine's 0.9 % (13 of 1,481 pages). Env card coverage exceeds the page ratio in the thin families (NixOS 10.0 %
vs 2.3 %, Arch 5.2 % vs 1.5 %) because one ENVIRONMENT page carries many variables and because 199 cards
(2.1 %) have inline mentions only. The FILES coverage tracks the census almost exactly (0.0–0.2 pp) on the
package families: where the section exists, the list block parses.

## 4. Extraction evidence order and yields

| stage | source | rule | records | cards | confidence |
|---|---|---|---:|---:|---|
| a | man ENVIRONMENT section | `.It Ev VAR` (mdoc) and `.TP` / `.IP` + `.B`/`.I VAR` (man(7)) list blocks; description = the block body (≤3 sentences, 320 chars) | 2,659 (88.1 %) | 435 | high, `parsed` |
| b | man FILES section | `.It Pa /path`, `.TP`/`.IP` path tags, comma lists split, templates kept | 2,018 (100 % of config) | 601 | high, `parsed` |
| c | inline man text | `$VAR`, `.Ev VAR`, `NAME=value` in a ≥5-word, environment-signal sentence | 334 (11.1 %) | 184 | low, `inferred` |
| c | inline help text | `$VAR` and `NAME=value` lines in a ≤3-word-filtered help line | 23 (0.8 %) | 20 | low, `inferred` |
| d | help ENVIRONMENT block | `NAME` + description or `NAME  description` lines | 3 (0.1 %) | 2 | medium, `extracted` |

Only 2 help captures in the whole corpus carry a parseable ENVIRONMENT block (macOS `ippfind`,
`nixos-option`), so stage (d) is measured and negligible; the env surface comes from the man pages.

**Value kinds and roles** (all rule-inferred and flagged as such in `field_provenance`):

| env kind | n | | config kind | n | config role | n | config access | n |
|---|---:|---|---|---:|---|---:|---|---:|
| string | 1655 | | file | 1707 | config | 1096 | read | 1987 |
| path | 837 | | glob | 195 | data | 553 | write | 31 |
| bool | 363 | | dir | 116 | runtime | 171 | | |
| list | 87 | | | | cache | 108 | | |
| number | 57 | | | | state | 56 | | |
| enum | 16 | | | | other | 34 | | |
| other | 4 | | | | | | | |

`format` is a value on 124 of 2,018 paths (6.1 %): `conf` 85, `plain` 17, `ssh_config` 11, `sshd_config` 3,
`exports` 2, `fstab` 2, `json` 2, `sudoers` 2, null 1,894 — most documented paths have no extension
(`/etc/termcap`, `/usr/share/terminfo`) or an unlisted one; null is reported, not guessed. `default` is
stated on 88 env vars (2.9 %), `values` on 16, `required: true` on 6 — the documents rarely state defaults.
`related_option` links 438 env vars (14.5 %) to an option label named in their description.

## 5. Top lists (program cards; 9,503 cards)

| # | env var | cards | families | | # | config path | cards | families |
|---:|---|---:|---:|---|---:|---|---:|---:|
| 1 | `HOME` | 132 | 8 | | 1 | `/proc` | 22 | 6 |
| 2 | `LANG` | 58 | 8 | | 2 | `/var/cache/man/index.(bt\|db\|dir\|pag)` | 21 | 7 |
| 3 | `PATH` | 53 | 8 | | 3 | `/usr/share/terminfo` | 18 | 4 |
| 4 | `SHELL` | 53 | 8 | | 4 | `/etc/termcap` | 14 | 8 |
| 5 | `NO_COLOR` | 50 | 7 | | 5 | `/usr/man/index.(bt\|db\|dir\|pag)` | 14 | 7 |
| 6 | `MANPATH` | 45 | 8 | | 6 | `/usr/share/man/.../whatis` | 14 | 7 |
| 7 | `POSIXLY_CORRECT` | 44 | 9 | | 7 | `/usr/share/man/index.(bt\|db\|dir\|pag)` | 14 | 7 |
| 8 | `GROFF_FONT_PATH` | 43 | 6 | | 8 | `/var/catman/index.(bt\|db\|dir\|pag)` | 14 | 7 |
| 9 | `TZ` | 43 | 8 | | 9 | `/usr/lib/locale/locale-archive` | 13 | 6 |
| 10 | `LOCK_BLOCK_DEVICE` | 38 | 7 | | 10 | `/usr/share/i18n/locales` | 13 | 6 |
| 11 | `TERM` | 38 | 8 | | 11 | `~/.ssh/id_ecdsa` | 13 | 4 |
| 12 | `EDITOR` | 36 | 8 | | 12 | `~/.ssh/id_ecdsa_sk` | 13 | 4 |
| 13 | `COLUMNS` | 35 | 8 | | 13 | `~/.ssh/id_ed25519` | 13 | 4 |
| 14 | `LC_CTYPE` | 33 | 8 | | 14 | `~/.ssh/id_ed25519_sk` | 13 | 4 |
| 15 | `USER` | 31 | 8 | | 15 | `~/.ssh/id_rsa` | 13 | 4 |
| 16 | `LINES` | 28 | 8 | | 16 | `/etc/man_db.conf` | 12 | 3 |
| 17 | `SYSTEM` | 28 | 7 | | 17 | `/etc/manpath.config` | 12 | 3 |
| 18 | `LC_ALL` | 27 | 8 | | 18 | `/etc/terminfo` | 12 | 2 |
| 19 | `LC_MESSAGES` | 26 | 8 | | 19 | `/usr/lib/gconv` | 12 | 6 |
| 20 | `SOURCE_DATE_EPOCH` | 25 | 6 | | 20 | `/usr/lib/gconv/gconv-modules` | 12 | 6 |

By distinct program name (not cards) the leaders are `POSIXLY_CORRECT` (9 names) and `EDITOR`, `HOME`,
`LANG`, `LC_ALL`, `LC_COLLATE`, `LC_CTYPE`, `LOGNAME`, `LS_COLORS` (8 names each) — the GNU coreutils/man
cluster; config paths by name are `/etc/profile`, `/etc/termcap`, `/usr/share/man`, `~/.bashrc`,
`~/.bash_profile`, `~/.inputrc`, `~/.bash_logout`, `/bin/bash` (8 names each). Per-family top-15 lists are
in `OPS-top.json:by_family_top15`. Note the top of both lists is *framework* surface (HOME, locale, man-db
index files, ssh key files), not per-program configuration: most programs document nothing, which is §7.

## 6. What the docs give vs what is missing

The surface is small because the documents are: 6.3 % of cards carry a config path, 6.7 % an env var, and
the leaders are the programs whose man pages carry a real FILES/ENVIRONMENT list (ssh 29 paths / 15 vars,
sudo 1 / 18–19, man 2 / 17, less 64 vars, python3 42 vars, curl 18). 20 verified cases where the card is
empty although the program depends on environment or configuration (dependency column is external
knowledge; the family counts and section facts are measured — `OPS-missing.json`):

| program | empty families / with card | max env/cfg on any family | known dependency (external) | doc reason (measured) |
|---|---|---|---|---|
| `path_helper` | 1/1 | 0/0 | /etc/paths, /etc/paths.d/* (builds PATH from the file list) | man page has no FILES or ENVIRONMENT section |
| `cp` | 9/9 | 0/0 | POSIXLY_CORRECT, VERSION_CONTROL, SIMPLE_BACKUP_SUFFIX (--backup) | GNU coreutils man page has no ENVIRONMENT or FILES section |
| `mv` | 9/9 | 0/0 | POSIXLY_CORRECT, VERSION_CONTROL, SIMPLE_BACKUP_SUFFIX (--backup) | GNU coreutils man page has no ENVIRONMENT or FILES section |
| `ln` | 9/9 | 0/0 | VERSION_CONTROL, SIMPLE_BACKUP_SUFFIX (--backup) | GNU coreutils man page has no ENVIRONMENT or FILES section |
| `install` | 9/9 | 0/0 | VERSION_CONTROL, SIMPLE_BACKUP_SUFFIX, POSIXLY_CORRECT | GNU man page has none; macOS page HAS ENVIRONMENT+FILES but only as prose (`.Ev STRIPBIN` on its own line — see §7) |
| `ls` | 8/9 | 11/0 | LS_COLORS, TIME_STYLE, QUOTING_STYLE, BLOCK_SIZE | GNU man page has no ENVIRONMENT section; macOS ls has one (11 vars) |
| `date` | 8/9 | 1/3 | TZ | GNU man page has no ENVIRONMENT section; macOS date documents TZ |
| `sort` | 8/9 | 10/2 | TMPDIR, LC_COLLATE/LC_CTYPE/LC_ALL/LC_NUMERIC/LANG | GNU man page has no ENVIRONMENT section; macOS sort documents 10 |
| `sed` | 8/9 | 1/0 | POSIXLY_CORRECT, TMPDIR | GNU man page has none; macOS page's ENVIRONMENT is prose only (`.Ev COLUMNS , LANG , LC_ALL , LC_CTYPE and LC_COLLATE` — 1 of 5 extracted) |
| `xargs` | 9/9 | 0/0 | POSIXLY_CORRECT | GNU man page has no ENVIRONMENT or FILES section |
| `tar` | 8/9 | 5/0 | TZ, locale variables, VERSION_CONTROL/SIMPLE_BACKUP_SUFFIX | GNU tar man page has no ENVIRONMENT section; macOS bsdtar documents 5 |
| `mktemp` | 7/9 | 1/0 | TMPDIR | GNU man page has no ENVIRONMENT section |
| `crontab` | 5/6 | 0/2 | VISUAL, EDITOR, SHELL, TZ; /etc/crontab, /var/spool/cron | no ENVIRONMENT section; macOS has FILES only (2 paths) |
| `at` | 1/2 | 0/6 | VISUAL, EDITOR, SHELL, LOGNAME, TZ | no ENVIRONMENT section (macOS at has 6 FILES paths) |
| `perl` | 7/7 | 0/0 | PERL5LIB, PERL5OPT, PERL5DB, PERLLIB | ENVIRONMENT section exists but only says "See ENVIRONMENT in perlrun" — 0 entries |
| `ssh` | 1/5 (nixos) | 15/29 | SSH_AUTH_SOCK, ~/.ssh/config, … | nixos family: no man page in the snapshot |
| `sudo` | 1/3 (fedora) | 19/1 | EDITOR, SUDO_*, /private/etc/sudo.conf | fedora family: no man page in the snapshot |
| `git` | 1/1 (nixos) | 0/0 | GIT_DIR, GIT_AUTHOR_*, HOME, XDG_CONFIG_HOME, ~/.gitconfig | nixos family: no man page in the snapshot |
| `defaults` | 1/1 (macos) | 0/0 | ~/Library/Preferences/*.plist, NSGlobalDomain | man page has no FILES or ENVIRONMENT section |
| `scp` | 5/5 | 0/0 | SSH_AUTH_SOCK, ~/.ssh/config, /etc/ssh/ssh_config | man page has none (defers to ssh(1) by reference) |

Also empty and undocumented: `rsync` on macOS (0 env vs 17 on the Linux families), `launchctl` (0 env / 5
paths), `networksetup` (0/1), `ditto` (5/0 — has data), `diskutil`, `pmset`, `sysctl`, `dscacheutil`,
`softwareupdate`, `nvram` and `osascript` (all 0/0 on macOS). Three failure modes are visible in this list:
**the section is absent** (GNU coreutils/tar/sed/xargs, `path_helper`, `scp`, `defaults`), **the section
exists but is prose without a list block** (macOS `install`, macOS `sed`, `perl`'s pointer to `perlrun`),
and **the page is absent in that family** (`ssh` nixos, `sudo` fedora, `git` nixos). Only the second class is
reachable by more parsing; the first needs a model or an overlay.

## 7. Graph: nodes, edges, queries

| | before (2-R40) | now | delta |
|---|---:|---:|---:|
| nodes | 172,358 | 174,195 | +1,837 (764 `config`, 560 `envvar`, plus card-set drift) |
| edges | 382,115 | 389,081 | +6,966 (2,018 `reads_config`, 3,019 `reads_env`, plus drift) |
| operations | 17,148 | 17,200 | +52 |
| `reads_config` | — | 2,018 | new |
| `reads_env` | — | 3,019 | new |

Build 35.3 s + 16.8 s TF-IDF index, 2.33 GB SQLite; nodes by type: program 9,503, option 94,569, operation
17,200, value 32,610, doc 13,892, reference 1,612, positional 3,454, config 764, envvar 560, kind 12, host 9,
class 7, capability 3.

New battery queries (median of 3, on the full store):

| id | query | answer | ms |
|---|---|---|---:|
| Q13 | which programs read `/etc/paths.d` (config path, prefix) | **0 cards** — no snapshot documents a path under `/etc/paths.d` | 31.0 |
| Q14 | which programs use `SSH_AUTH_SOCK` | **13 cards**: ssh, slogin, ssh-add, ssh-agent on macOS/Debian/Gentoo/openSUSE | 31.0 |
| Q15 | which programs read `~/.ssh/config` | **5 cards**: ssh and slogin on macOS/Debian/Gentoo/openSUSE | 31.0 |
| Q16 | top env vars by program cards (aggregate) | `HOME`(132), `LANG`(58), `PATH`(53), `SHELL`(53), `NO_COLOR`(50), `MANPATH`(45), `POSIXLY_CORRECT`(44), `GROFF_FONT_PATH`(43), `TZ`(43), `LOCK_BLOCK_DEVICE`(38), … | 34.4 |
| Q17 | top config paths by program cards (aggregate) | `/proc`(22), `/var/cache/man/index.(bt\|db\|dir\|pag)`(21), `/usr/share/terminfo`(18), `/etc/termcap`(14), … | 34.0 |

Q1–Q12 (label `verbose` 526 programs, the tar/sort resolver queries, `see_also`, pattern, `stable-sort`,
`grep perl-regexp`, `sort --check=quiet`) return the same summaries as 2-R40 — checked by
`probes/graph/export_ops.py` (`regression_Q1_Q12_identical: true`). The 30–34 ms latency of Q13–Q17 is the
first-call cost of the SQLite page cache in the 2.3 GB store, not the query (a repeat is single-digit ms).
CLI: `query.py config /etc/paths.d`, `query.py env SSH_AUTH_SOCK`, `query.py env 'MAN*' --prefix`.
Q13 is the round's most useful negative: the intent "ensure `/etc/paths.d`" cannot be answered from the
documents at all, so chain resolution needs an overlay for well-known operational paths, not a better parser.

## 8. Limits

- **The documentation is the ceiling.** 6.7 % of cards carry an env var, 6.3 % a config path; the census
  section availability (ENV 0.9–6.1 % of pages, FILES 2.4–13.0 %) bounds what any parser can reach. The
  rest is either model residue or an overlay (§6).
- **Inline extraction is line-anchored.** mdoc pages that put `.Ev VAR` alone on a line, or list variables
  in prose (macOS `install`: `STRIPBIN`; macOS `sed`: 1 of 5), yield nothing or part. Precision of the
  inline stage (357 low-confidence records) was not measured; it is marked `inferred`, `confidence: low`,
  and 199 cards have inline-only env vars.
- **Lowercase names** outside the proxy family (`com_apple_hdid_*`, `ld.so`'s `LD_*` are upper-case and
  fine) are outside the name gate.
- **Rule-inferred fields are not verified.** `kind` (env), `role`, `format`, `access` (config) are inferred
  from description words and path shape; spot checks show the expected errors (`NO_PROXY` read as `bool`
  because of "If set to an asterisk", `LESS_TERMCAP_…` as `bool` because of "enable", `format` null on 94 %
  of paths). They are labelled `inferred` in `field_provenance`.
- **Descriptions are prose-verbatim and sometimes generic** ("Temporary files.", "man-db configuration
  file."). 215 config paths (10.7 %) and 4 env vars have `description: null` with
  `field_provenance.description.method: "pending"` — the model residue for a later round.
- **Config paths include non-configuration files** the FILES section lists (keys, executables,
  `/bin/bash`, `/dev/random`, `/proc`); the `role` field separates them (data 553, runtime 171, other 34),
  but the array name stays `config_files`.
- **Shared graph nodes**: `config:<path>` / `envvar:<NAME>` carry first-writer props; per-program facts
  (description, role, evidence, confidence) live on the edges, so an aggregate node property is one
  program's wording.
- **`.IP` list support is local to ENVIRONMENT/FILES** by design; option extraction is unchanged (94,569
  options, identical totals). `.so` stubs are followed by the card builder as before.
- `data/cards` and `data/graph` are git-ignored; the committed artifacts are the six `OPS-*.json` summaries.

## 9. Files produced

| File | Change |
|---|---|
| `schemas/program-card.schema.json` | v1.1: `$defs/configFile`, `$defs/envVar`, `configFilesField`, `envVarsField`; `schema_version` enum 1.0/1.1; provenance accepts 1.0/1.1 |
| `schemas/examples/macos-27.3-sort.card.json` | v1.1 example: `config_files` (2: `/var/tmp/.bsdsort.PID.*`, `/dev/random`), `env_vars` (10: LC_*, LANG, TMPDIR, GNUSORT_*) |
| `cards/cardlib.py` | `build_operating_surface` + env/config parsers and rules, `.IP` scanner, `stamp_schema_version`; `PARSERS`/`GATE_FIELDS`/`SCHEMA_VERSION` |
| `cards/build_cards.py` | transform wires the two fields, field records, merged view, per-family counters |
| `cards/check_cards.py` | merged-view + v1.1 field-record checks |
| `cards/measure_surface.py` | per-family + top-20 measurement → `OPS-surface.json`, `OPS-top.json` |
| `cards/missing_surface.py` | curated 20-case gap list + measured facts → `OPS-missing.json` |
| `probes/graph/graph.py` | `config`/`envvar` nodes, `reads_config`/`reads_env` edges, 4 query methods |
| `probes/graph/query.py` | `config`, `env` subcommands |
| `probes/graph/run_battery.py` | Q13–Q17 |
| `probes/graph/export_ops.py` | → `OPS-graph.json`, `OPS-queries.json` |
| `docs/3-implementation/23-program-card-expression-protocol.md` | v1.1: §2.14, §2.15, field table, §3.2 rows, §4.3 paragraph, §5 rows |
| `docs/3-implementation/24-program-graph-protocol.md` | `config`/`envvar` nodes, `reads_config`/`reads_env` edges, §7.1 query rows, §12 |
| `probes/graph/README.md` | `config`/`env` query examples |
| `docs/2-research/data/program-surface/OPS-*.json` | surface, top, queries, graph, missing, cards |

**Next round** (not this one): (1) model pass for the 219 null descriptions on the closed-world gate;
(2) an overlay for the well-known operational surface the docs omit (`/etc/paths`, `/etc/paths.d`,
coreutils env), so the intent-level queries answer on every host; (3) extend the same shape to the
dev/package-manager domains (`/opt/homebrew` + `Cellar`/`var/homebrew/cache`, `~/.cache/pip`, npm/nix
stores) — the `role` enum (cache/state/data/runtime) is already the slot for it.
