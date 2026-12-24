# 2-R28 — Source-yield census: what each documentation source contributes per card field

| Field | Value |
|---|---|
| Item | extraction-pipeline deep dive, step A (`2-R28`); sits under spec §32.3 (source order), §32.4 (`ProgramSpec`), Annex R D167 (binary strings), NFR81 (sequential) |
| Feeds | spec §32.3/§32.4 field provenance, §32.5 (arity/kind), the extraction pipeline's source order and the `undocumented_candidates` gate |
| Prior | `2-R17` (sources and help forms), `2-R18` (man-page parsing, 13.6 % OPTIONS pilot), `2-R19` (argument model), `2-R26`/`2-R27` (150-doc eval, 2B) |
| Date | 2026-12-24 |
| Status | complete — deterministic census of all 9 snapshots (44,791 man pages, 1,583 completion files, 9,506 program records), plus host binary probes (macOS full + 50/bin Linux sample) |
| Host | macOS 27.3.1 arm64, `/usr/bin/mandoc`, `strings` (cctools); containers `ubuntu:26.04`, `fedora:45`, `alpine:3.24` (pulled 2026-12-24) |
| Artifacts | `CENSUS-completions.json`, `CENSUS-completions-vs-strings.json`, `CENSUS-mandoc.json`, `CENSUS-whatis.json`, `CENSUS-strings-macos.json` (+ `-candidates.tsv`), `CENSUS-strings-review.json`, `CENSUS-strings-linux.json` under `docs/2-research/data/program-surface/`; scripts `census_*.py` under `docs/3-implementation/dataset-harness/` |

## 1. Verdict

**The option names are three-quarters in the docs, the descriptions are not.** Over 1,422 completion-bearing programs in 8 families, completions yield **23,613 option names** (17,830 long, 5,783 short), of which **74.8 %** (17,671) are also found by the docs regex — and the remaining **5,942 names (+17 % on top of the 34,289 doc names)** are concentrated in bash/fish option tables that no man page and no help capture lists. Completions are the only deterministic source of **option descriptions** (8,550 of 23,613 names, 36 %) and the only broad deterministic source of **arity** (5,125 names, 22 %); on macOS they are also a *GNU* document, not this host's: only 34 of 424 sampled completion long names (8.0 %) occur as strings in the shipped binary, and 4 of 369 "extra" names (1.1 %). **The man corpus is not where the OPTIONS heading says it is.** Across all 44,791 pages in 9 families (`mandoc -T tree`, 0 parse failures) **13.7 % of macOS pages carry an OPTIONS section — the 13.6 % pilot (2-R18) is confirmed and slightly corrected upward** (414/3,013; 14.7 % counting option-named subsections) — but the pages hold **117,794 distinct option-like tokens, of which only 39,850 (34 %) sit in an OPTIONS section**; on macOS 63 % of tokens are inline in DESCRIPTION (`Fl` macros), and 942 of the 1,237 token-bearing pages have no OPTIONS section at all. Parsing the tree (Sh/Fl) rather than the heading is therefore mandatory, and the same finding holds on 8 of 9 families (share of tokens outside OPTIONS: 23–36 %, alpine 62 %). **The synopsis floor is near-universal but shallow:** a one-line synopsis is reachable for ≥ 97 % of programs in every family except gentoo (62 %), nixos (86 %) and alpine (87 %) — but 4 of 9 families get it only from a package Summary (fedora/openSUSE/arch: 100 %), gentoo and nixos have no package description at all, and whatis exists as an index in 5 families of which only macOS ships a dump (3,074 entries). **The binary strings probe is real but noisy, and must be gated:** 1,562 macOS binaries+scripts probed → 4,817 (program, token) pairs, **64.1 % documented**; of the 1,731 undocumented candidates a 30-item manual review finds **27 true options, 3 false (90 % true)**, with the three false modes named (foreign-tool invocation in a script, embedded HTML/dictionary blob, regex truncation at an upper-case letter). On Linux the same probe is dominated by multicall binaries (coreutils-rs on Ubuntu, busybox on Alpine, gpg+gpgv on Fedora): only **11 % (ubuntu), 45 % (fedora), 5 % (alpine)** of tokens are in the program's own docs; dropping everything that is documented for *some* program in the family collapses 1,900 → 161 (ubuntu) candidates. **Recommendation:** completions enter the field pipeline as a first-class *name+description* source with per-shell confidence and macOS flagged GNU-variant; man options must be read from the tree (Sh + Fl + text), never the OPTIONS heading alone; `undocumented_candidates` stays a tagged, low-confidence by-product of the strings probe restricted to family-unknown tokens (≈ 0.4 distinct names per documented name on macOS, ~10 % false) and never becomes a card option (D167). Confidence: high on the counts (deterministic, all pages/files), moderate on the Linux strings sample (50 binaries/family, stock-image fidelity 490/695, 334/1,437, 313/329).

## 2. Method

Deterministic only — no LLM, no network at measurement time, no completion code executed. Scripts:

| Script | What it does |
|---|---|
| `census_completions.py` | walks `programs/*/completions/**`, classifies shell by content then directory (`functions`/`site-functions` = zsh, `vendor_completions.d` = fish, `completions` = bash), parses zsh `_arguments` specs (incl. `{a,b}` brace forms and `'\''` escapes), fish `complete -l/-s/-d/-r`, bash quoted option word-lists + `[ARG]=` arrays + `case` arms; compares to `OPT_RE` over `programs/<p>/man/**` + `help/*.{out,err}` (decompressed) |
| `census_completions_vs_strings.py` | 40-program macOS sample: completion long names vs `strings` tokens of the shipped binary |
| `census_mandoc.py` | `mandoc -T tree` on every page in every `os/man` (decompress `.gz/.bz2/.xz`), 8 workers; splits on top-level `Sh`/`SH` blocks, counts `Fl` macro nodes and `OPT_RE` text tokens per section |
| `census_whatis.py` | whatis index presence/entries, package description availability, and one-line synopsis reachability (whatis, man NAME, help line, package Summary) |
| `census_strings_macos.py` | `strings -a` on every in-scope macOS path; `(?:^|[^A-Za-z0-9_-])(--[a-z][a-z0-9-]{2,})`; compare to docs `OPT_RE`; split by Mach-O vs script; family-wide doc union |
| `census_strings_linux.py` | 50 programs/family (seed 42) for ubuntu/fedora/alpine, resolved with `command -v` in a throwaway container of the same image tag, `grep -aoE '[ -~]{4,}'` (= `strings -a`; binutils absent from two images), same regex and comparison |

Rules fixed before the numbers: "documented" always means `OPT_RE` over that program's man + help text, decompressed (`build_eval_set.py` regex, unchanged); two variants are reported because roff writes `\-\-force`, which the raw regex cannot see — the *normalised* variant unescapes `\-` first (net effect small: 34,005 → 34,289 doc names, largest on gentoo 3,882 → 4,128). Arity definitions: zsh `=`/`+`/`-` on the name or a `:` message part; fish `-r`/`-x`; bash trailing `=`, `[ARG]`-named array, or `case` arm with a completion action.

## 3. Completions as an option source

| Family | files (bash/fish/zsh) | progs | names (long/short) | with desc | with arity | docs names | overlap | extra (long) | desc-only |
|---|---|---|---|---|---|---|---|---|---|
| macOS 27.3 | 201 (0/0/201) | 199 | 4,576 (1,911/2,665) | 4,440 | 1,596 | 3,103 | 1,639 | 2,937 (1,472) | 2,848 |
| ubuntu 26.04 | 179 (178/1/0) | 170 | 1,913 (1,540/373) | 0 | 268 | 4,527 | 1,541 | 372 (286) | 0 |
| debian 13 | 237 (231/3/3) | 219 | 2,374 (1,916/458) | 44 | 304 | 5,223 | 1,839 | 535 (393) | 18 |
| fedora 45 | 225 (189/0/36) | 192 | 3,373 (2,754/619) | 840 | 594 | 4,896 | 2,962 | 411 (281) | 225 |
| openSUSE TW | 152 (134/0/18) | 136 | 1,958 (1,721/237) | 466 | 358 | 3,168 | 1,775 | 183 (147) | 51 |
| arch | 219 (180/1/38) | 183 | 3,449 (2,926/523) | 1,281 | 789 | 4,811 | 2,941 | 508 (383) | 244 |
| gentoo | 165 (149/4/12) | 151 | 2,714 (2,247/467) | 640 | 219 | 4,128 | 2,385 | 329 (238) | 144 |
| nixos 26.11 | 205 (169/3/33) | 172 | 3,256 (2,815/441) | 839 | 997 | 4,433 | 2,589 | 667 (560) | 115 |
| alpine 3.24 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| **total** | **1,583** | **1,422** | **23,613 (17,830/5,783)** | **8,550** | **5,125** | **34,289** | **17,671** | **5,942 (3,760)** | **3,645** |

Read: names = distinct option names per family; overlap = names the docs regex also finds (74.8 % overall); extra = names completions contribute that the docs regex misses (5,942, i.e. +17.3 % on the 34,289 doc names; 5,543 of them in the 1,365 programs that have docs text at all); desc-only = names that carry a completion description *and* are absent from the docs regex.

- **Per shell.** zsh carries the descriptions (macOS 4,440 of 4,576 names; arch 1,281 of 3,449 across bash+zsh) and the arity (`--host=[…]:…`); fish ships in only 4 families and only as vendor files (arch 336 records, gentoo 364, nixos 73, debian 16): names+descriptions, arity thin because `-r` is on a minority of lines; bash carries names only, as option word-lists: no descriptions at all (ubuntu 0, fedora 0 in bash), arity from `[ARG]=`/`case` arms only, and its parse is lexical, so it also picks up subcommand option lists (`apt` 78 names, `systemctl` 73–75, `udevadm` 96).
- **Bash yield grew 3.6× once the shell classifier stopped mistaking `complete -F` for fish** (529 → 1,913 names on ubuntu): the first pass sent 166 of ubuntu's 179 bash files to the fish parser, which returned nothing for them.
- **Quality of the extraction.** zsh `_arguments` specs parse cleanly (8,318 names; 2,366 option-like tokens in the same files remain unparsed — they sit in `_describe` tables, `$exargs` variables and branch conditions, not in specs). Fish descriptions lose shell quoting but not text. Bash cannot express descriptions at all.
- **Five parsed records** (verbatim from the JSON):

| shell | program | name | desc | arity | spec (truncated) |
|---|---|---|---|---|---|
| zsh | `arp` (macOS) | `--device` | select an interface | 1 | `(-i --device)--device=[select an interface]:interface:_net_interfaces` |
| zsh | `at` (macOS) | `-c` | cat specified jobs to stdout | 1 | `-c[cat specified jobs to stdout]:*:job number:->jobs` |
| zsh (brace form) | `systemctl` (arch) | `--host` | Operate on remote host | 1 | `(-H --host)--host=[Operate on remote host]:userathost:_sd_hosts_or_user_at_host` |
| fish | `curl` (arch) | `--write-out` | Output FORMAT after completion | 0 | `complete --command curl --short-option 'w' --long-option 'write-out' --description 'Output FORMAT after completion'` |
| bash | `apt` (ubuntu) | `--download-only` | — | 0 | quoted word-list `-d --download-only\n -y --assume-yes …` |

- **The macOS caveat is quantitative.** macOS zsh functions are upstream zsh, written with `_pick_variant gnu=… unix` to cover both builds. On a 40-program sample (`CENSUS-completions-vs-strings.json`): of 424 completion long names, **34 (8.0 %) exist as strings in the shipped binary**; of 369 names the docs regex missed, **4 (1.1 %)**. Spot check: `/bin/ls` supports `--color` (and the string is in the binary) but not `--hide`, while `_ls` lists both. So macOS extra names (1,472 long, 2,937 total) are mostly GNU-variant names; on Linux the same test is not available without a per-binary oracle, but the bash/fish tables there are shipped by the distro for its own package and the overlap (75 %) is consistent with that.
- **What completions add that docs do not:** large option tables of programs whose man page is short or whose help capture failed — `rsync` +114 long (macOS), `gem` +96, `nvme` +318 (nixos), `git` +225, `emerge` +102, `pacman` +104, `apt` +64 — i.e. mostly subcommand-populated options of multi-command tools, exactly the surface §32.6 says completions are read for.

## 4. Mandoc section inventory (all 44,791 pages, 9 families; no sampling)

| Family | pages | parse fail | no NAME | OPTIONS % | +opt subsections % | SYNOPSIS % | OPERANDS | FILES % | ENVIRON % | EXIT STAT % | SEE ALSO % | tokens OPTIONS | tokens DESCRIPTION | median OPTS/page |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| macOS 27.3 | 3,013 | 0 | 242 | **13.7** | 14.7 | 70.7 | 4 | 13.0 | 5.8 | 6.4 | 58.5 | 3,682 | 6,389 | 9 |
| ubuntu 26.04 | 2,109 | 0 | 858 | 28.4 | 29.0 | 47.2 | 1 | 12.0 | 6.1 | 5.5 | 48.6 | 4,385 | 1,369 | 6 |
| debian 13 | 2,517 | 0 | 883 | 26.5 | 27.2 | 48.4 | 1 | 10.8 | 6.0 | 6.3 | 57.6 | 4,306 | 1,743 | 6 |
| fedora 45 | 3,240 | 0 | 683 | 21.2 | 21.9 | 66.6 | 0 | 9.7 | 3.9 | 5.9 | 75.5 | 5,075 | 1,531 | 7 |
| openSUSE TW | 3,145 | 0 | 855 | 12.8 | 13.0 | 60.0 | 1 | 7.2 | 3.5 | 3.8 | 70.1 | 2,628 | 787 | 6 |
| arch | 13,495 | 0 | 4,481 | 7.9 | 8.2 | 62.2 | 176 | 2.4 | 1.5 | 2.9 | 58.1 | 6,544 | 2,422 | 6 |
| gentoo | 7,800 | 0 | 2,938 | 8.8 | 9.1 | 54.6 | 1 | 4.4 | 1.9 | 2.0 | 56.8 | 5,139 | 2,927 | 8 |
| nixos 26.11 | 7,991 | 0 | 3,456 | 12.3 | 12.6 | 51.3 | 1 | 3.5 | 2.3 | 2.8 | 50.4 | 8,025 | 2,352 | 6 |
| alpine 3.24 | 1,481 | 0 | 0 | 1.1 | 1.4 | 82.7 | 0 | 6.8 | 0.9 | 0.4 | 98.4 | 66 | 107 | 4 |

- **The pilot is confirmed.** 414/3,013 = 13.7 % (2-R18: 13.6 % of 3,008, same corpus plus 5 pages) — counting option-named subsections (`OPTIONS (ACTIONS)` etc.) raises it to 14.7 %. `OPERANDS` is essentially absent everywhere (4 pages on macOS, 176 on arch — arch's arch-specific mdoc); `FILES` 2–13 %, `ENVIRONMENT` 1–6 %, `EXIT STATUS` 0.4–6.4 %, `SEE ALSO` 48–98 % (alpine 98 % because its corpus is mostly non-program pages).
- **Parse failures: none.** All 44,791 pages exit 0 under `mandoc -T tree` on the host; the 242 macOS pages without a NAME are `.so` stubs (R18 counted 239), not failures. Stubs cost a wasted read: a harvester should detect the 251-byte "See the file …" body first.
- **Tokens in OPTIONS vs inline in DESCRIPTION.** 117,794 distinct option-like tokens over the corpus (13,305 pages carry at least one; 39,850 of them in OPTIONS sections, 19,627 in DESCRIPTION, the rest in COMMANDS/SYNOPSIS/other). Share outside OPTIONS: macOS 63 %, alpine 62 %, gentoo 36 %, debian 29 %, arch 27 %, ubuntu 24 %, fedora/openSUSE/nixos 23 %. Pages with tokens but **no** OPTIONS section: macOS 942 of 1,237 (76 %), arch 2,336 of 3,135, gentoo 1,473 of 1,988, ubuntu 934 of 1,424, fedora 387 of 923 — i.e. on every family the majority of option-bearing pages would be lost to a heading-only parser. Inline apex: macOS `openrsync.1` (153 `Fl` tokens in DESCRIPTION), `log.1` 104, `networksetup.8` 94; elsewhere GNU man(7) pages (`gnuls`, `ls`, `pkgconf`, `dhcpcd`, `sudo`, `ssh`).
- **Encoding split.** mdoc pages carry flags as `Fl` macro nodes (macOS 1,258 tokens in OPTIONS and 5,043 in DESCRIPTION are `Fl` names), man(7) GNU pages carry them as literal text (`ubuntu` OPTIONS: 4,357 text vs 28 `Fl`). A parser must union both; the `Fl` node omits the dashes, so the `-`/`--` distinction must be rebuilt from length/context (`Fl` + `Ar` adjacency for arity is available and is R19's work).

## 5. Whatis / synopsis floor

| Family | programs | whatis index | entries | package desc (n / source) | whatis hit | pkg hit | man NAME | help prose | help any | ≥1 source | none |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macOS 27.3 | 1,566 | `os/man-index/whatis` 177 kB + `raw/meta/whatis_lookup.txt` | 3,074 (2,602 lines) | 0 (no pkg db) | 1,096 | 0 | 1,036 | 427 | 456 | 1,311 (84 %) | 255 |
| ubuntu 26.04 | 695 | `index.db` 270 kB | not queryable | 195 / `descriptions.tsv` | 0 | 690 | 270 | 489 | 498 | 693 (99.7 %) | 2 |
| debian 13 | 733 | `index.db` 283 kB | not queryable | 257 / `descriptions.tsv` | 0 | 732 | 335 | 474 | 495 | 732 (99.9 %) | 1 |
| fedora 45 | 1,437 | — | — | 378 / `descriptions.tsv` | 0 | 1,437 | 370 | 614 | 642 | 1,437 (100 %) | 0 |
| openSUSE TW | 829 | `index.db` 561 kB | not queryable | 187 / `descriptions.tsv` | 0 | 829 | 138 | 412 | 419 | 829 (100 %) | 0 |
| arch | 1,600 | — | — | 145 / `pkg-info.txt` | 0 | 1,600 | 375 | 667 | 681 | 1,600 (100 %) | 0 |
| gentoo | 1,476 | — | — | 0 | 0 | 0 | 451 | 743 | 769 | 918 (62 %) | 558 |
| nixos 26.11 | 838 | `index.db` 1.1 MB | not queryable | 0 | 0 | 0 | 397 | 586 | 615 | 723 (86 %) | 115 |
| alpine 3.24 | 329 | — | — | 0 (`descriptions.tsv` holds 18 bare package names) | 0 | 0 | 33 | 274 | 275 | 286 (87 %) | 43 |

- **whatis.** `os/man-index/index.db` exists for debian, ubuntu, openSUSE, nixos (man-db Berkeley DB) and macOS ships the queryable dump. The Linux `index.db` is **not usable off-host**: it is tied to its original manpath (a `man-db` `whatis -M /mnt/man ls` in an `ubuntu:26.04` container that had the index mounted answered `ls: nothing appropriate`) — rebuilding it is cheap from the NAME sections, of which there are 1,251 (ubuntu) … 9,014 (arch) in `os/man` (column "no NAME" above is the shortfall). macOS's dump has 3,074 name entries for 3,013 pages (multi-name lines are split).
- **Package descriptions.** Present for 6 families (ubuntu 195 packages cover 690/695 programs; debian 257 → 732/733; fedora 378 → 1,437/1,437; openSUSE 187 → 829/829; arch 145 → 1,600/1,600; alpine 18 names with **no** summary text). **Absent**: gentoo (only `cat/pkg-version` lists), nixos (name lists only; no attrs descriptions captured), macOS (no user package manager). Owner matching needs normalisation: fedora/openSUSE `owner` is `name version vendor`, gentoo `cat/pkg-ver:`, alpine an executable path (`/bin/busybox`), nixos `store-name`.
- **First help line.** The strict `name - sentence` shape is rare (macOS 29, arch 14, fedora 28) — help output is mostly `Usage:` lines without the word "usage". A deterministic prose rule (≥ 25 chars, ≥ 5 words, no `[`/`<`/`=`/`usage`/`error`/`unrecognized`, starts capitalised) reaches 427 (macOS) … 743 (gentoo); this is the weakest of the three channels and is the one that fails on gentoo/nixos/alpine (no package Summary to back it up).
- **Net:** the one-line synopsis is a *solved* field for ubuntu, debian, fedora, openSUSE, arch (package Summary covers ≥ 99 %); gentoo, nixos and alpine need help/man NAME and leave 12–38 % of programs with no deterministic synopsis at all — for those the LLM path is the only one, and for alpine 43 programs have no doc form whatsoever.

## 6. Binary strings probe

### 6.1 macOS host (all in-scope programs)

| | Mach-O | scripts | total |
|---|---|---|---|
| programs in snapshot | 1,265 | 297 | 1,562 (+4 missing paths: cupsd, sudo, visudo, security_authtrampoline) |
| probed with `strings -a` | 1,265 | 297 | 1,562 (1.48 GB read) |
| programs yielding ≥ 1 token | — | — | 442 (356 Mach-O) |
| (program, token) pairs | 3,796 | 1,021 | **4,817** |
| documented (in that program's man+help) | 2,377 (62.6 %) | 709 (69.4 %) | **3,086 (64.1 %)** |
| undocumented candidates | 1,419 (37.4 %) | 312 | **1,731 (35.9 %)** |
| distinct tokens | — | — | 2,326 → 1,627 documented (70.0 %), 699 undocumented |
| documented for *another* program in the family | — | — | 874 |
| unknown to the whole family vocabulary | — | — | 857 (17.8 % of pairs) |
| binaries with ≥ 1 candidate | — | — | 289 of 1,562 (18.5 %) |

Shim heuristic flagged only 7 (`xcrun`, `xcode-select` + 5 others); CLT shims are otherwise not in the four directories of this snapshot, so the "exclude shims" rule removes almost nothing at this layer.

**Manual review of 30 random candidates** (`CENSUS-strings-review.json`, seed 42, full list with context in the JSON):

| # | program | token | context | verdict |
|---|---|---|---|---|
| 0 | sqlite3 | `--no-rowids` | `--no-rowids   Do not attempt to recover rowid values` | true (option of the embedded shell sub-command) |
| 1 | curl | `--tls-earlydata` | lone string | true (option table) |
| 2 | asr | `--retestsize` | `[--retestsize <size>]` | true (usage string) |
| 3 | tkpp | `--perlfile` | `'--perlfile' => {` | true (Perl option hash) |
| 4 | jlink | `--failfast` | `[-F/--failfast] Fail when filters…` | true |
| 5 | javaws | `--exec` | `[ --exec <command> ...]` | true |
| 6 | init_data_protection | `--wait` | `--wait <file>   Pause for kernel driver…` | true |
| 7 | errinfo | `--sdk` | ``$sdk_path = `xcrun --sdk macosx …` `` | **false** (foreign tool invocation in a script) |
| 8 | tkpp | `--lib` | `'--lib' => { -comment => …}` | true |
| 9 | cupsctl | `--no-remote-any` | lone string | true (option table) |
| 10 | swcutil | `--predicate` | lone string | true |
| 11 | tkpp | `--output` | `'--output' => {` | true |
| 12 | seputil | `--get` | `--get <obj>   Read obj and write to stdout` | true |
| 13 | cc_fips_test | `--verbose` | lone string | true |
| 14 | skywalkctl | `--numeric` | `-n, --numeric   don't resolve service names` | true |
| 15 | net-snmp-cert | `--cfgdir` | `-C, --cfgdir <dir> -- configuration dir` | true |
| 16 | assetutil | `--female` | HTML/dictionary blob `…id="as highintense--><!--fema…` | **false** (embedded resource junk) |
| 17 | assetutil | `--compare-thinning` | `--compare-thinning  -T (thinning parameters)…` | true |
| 18 | configureLocalKDC | `--source` | `elsif ($ARGV[$i] eq '--source')` | true (script option) |
| 19 | init_data_protection | `--size` | `--size <size>  Size of object…` | true |
| 20 | java | `--arch` | `[-a/--arch <architecture>]` | true |
| 21 | rapportd | `--system` | lone string | true (option table) |
| 22 | slapconfig | `--serial` | lone string | true |
| 23 | asr | `--splitoffset` | `The argument to --splitoffset must be a multiple of 512` | true (validated option) |
| 24 | seputil | `--set-provisional` | `--set-provisional <value>` | true |
| 25 | init_data_protection | `--create` | `--create <obj>  Create an object in SEP…` | true |
| 26 | tar | `--nopreserve` | `--nopreserveHFSCompression` | **false** (regex truncated at the upper-case `H`; the real option is `--nopreserveHFSCompression`) |
| 27 | sqlite3 | `--screenwidth` | `minimum --screenwidth is 2` | true (shell sub-command option) |
| 28 | sysdiagnosed | `--sysd` | lone string | true |
| 29 | ncurses5.4-config | `--terminfo` | `--terminfo)` | true |

**27 true / 3 false (90 % true).** Of the 27, 25 are options of the program's own CLI and 2 are options of an embedded shell sub-command (`sqlite3` dot commands). The three false modes are systematic and cheap to filter: a token that only appears inside a line naming another tool (`xcrun`), inside a long non-ASCII-less blob (line length and punctuation), or followed by an upper-case letter in the original string (the regex stops at `[a-z0-9-]` — a `--name[A-Z]` occurrence is a truncation, not an option).

### 6.2 Linux sample (50 binaries per family, stock image of the same tag)

| | ubuntu 26.04 | fedora 45 | alpine 3.24 |
|---|---|---|---|
| snapshot programs present in the stock image | 490 / 695 | 334 / 1,437 | 313 / 329 |
| sampled / resolved | 50 / 50 | 50 / 49 | 50 / 50 |
| programs with ≥ 1 token | 43 | 37 | 47 |
| (program, token) pairs | 2,140 | 572 | 799 |
| in the program's own docs | 240 (11.2 %) | 259 (45.3 %) | 43 (5.4 %) |
| documented for another program in the family | 1,739 (81.3 %) | 152 (26.6 %) | 192 (24.0 %) |
| unknown to the family vocabulary | 161 (7.5 %) | 161 (28.1 %) | 564 (70.6 %) |
| distinct tokens (doc/undoc) | 253 (147/106) | 416 (170/246) | 17 (1/16) |

- **The Linux probe measures the linker, not the tool.** Ubuntu's coreutils are a Rust **multicall** binary: `/usr/bin/rmdir` contains 118 option strings, 116 of them other coreutils' options — hence 11 % precision against the program's own docs and 81 % "documented for a sibling". Alpine is busybox: 47 of 50 binaries are the same file, 17 distinct tokens in the whole sample repeat 43×. Fedora's `gpg2` is gpg+gpgv merged (98 candidates for gpg2, most of gpgv's).
- **Family-vocabulary gate.** Removing tokens that some program in the family documents drops candidates from 1,900 → 161 (ubuntu), 313 → 161 (fedora), 756 → 564 (alpine). What remains on alpine (564) is busybox options that alpine's own man pages (1.1 % OPTIONS coverage, 33 NAME hits in 329 programs) never list — genuinely undocumented but also mostly *not options of this applet*.
- **The Linux probe should not be the gate for `undocumented_candidates`** unless the binary is known single-purpose. It needs the same manual review as macOS before being trusted, and on ubuntu/fedora the gate (2) above is doing almost all of the work.

### 6.3 Recommendation (D167)

1. **Yes to `undocumented_candidates`, at low confidence, as a cross-check only.** Construct it as: tokens from `strings -a` matching `--[a-z][a-z0-9-]{2,}` (and a separate short-option table only if a per-program getopt string can be isolated — not attempted here, it was not cheap) **minus** the family-wide doc vocabulary, **minus** tokens whose strings line names another tool, **minus** tokens truncated by an upper-case letter, **minus** long blob lines. On macOS that leaves **857 pairs / 289 programs**, a candidate yield of **0.55 pairs per probed binary** (1.0 pair per affected binary) and **0.56 candidates per documented option** (1,731 / 3,086 before gates; 699 distinct names vs 1,627 documented distinct = 0.43 ratio); expect **~10 % non-options** and a further share that belong to merged/embedded tools (§6.1).
2. **Never as a card option** (D167 stands): a candidate that appears in a man page, a help capture or a completion spec is promoted by that document, not by the probe. The probe's only product is a `undocumented_candidates[]` list with `confidence: low` and the count of hits.
3. **On Linux, do not run it per multicall binary**: run it once per multicall *file* (busybox, coreutils-rs multicall, gpg2) and attribute the tokens to the file, not to the applet name; that removes the 81 % sibling noise at the root instead of filtering it after the fact.
4. **Report the ratio, not the count**: candidates (after gates) / (distinct documented options) is 0.43 on macOS; use it as the pipeline's expected-volume multiplier for the candidate stream (macOS 1,566 programs → ~700 candidate names total; the whole corpus would be ~2,000–3,000 after gates, worth one review pass, not a per-card cost).

## 7. Limits

- **Completions**: bash parsing is lexical (word-lists, `[ARG]` arrays, case arms) — it cannot see arity that bash-completion encodes as a function call; zsh specs outside `_arguments` (`_describe`, `_values`, `$exargs` expansions) are not parsed (2,366 tokens across the corpus); fish `-a` argument lists are not interpreted. macOS zsh functions describe the **GNU** variant (8.0 % of long names found in the shipped binary; 1.1 % of the extras) — macOS completion yield must be marked `variant: gnu` or validated against the binary before it becomes a name.
- **Mandoc**: section detection is by top-level `Sh`/`SH` only; `Ss`/`SS` subsections do not open a new bucket (their text counts in the parent), option-named subsections are counted separately (`options_as_subsection_only`). `Fl` names are counted without dashes, so the `-x`/`--long` split is inferred from length. Text tokens come from the whitespace-joined text nodes of the tree, so an option split across two nodes (`\-\-` + `force`) can be missed; the count is a floor.
- **whatis**: Linux `index.db` unreadable off-host; NAME-section counts stand in. macOS `whatis_lookup.txt` is the harvest's own dump.
- **Synopsis**: the "help prose" rule is heuristic (a stale first line, e.g. a version banner, can win); "help any" includes lines that are not descriptions and is reported only as a ceiling.
- **Strings probe**: runs on the live host (`macOS 27.3.1`), not on the snapshot's `sha256` — binaries may have been updated since the harvest (snapshot shas are recorded for macOS, so drift can be checked). Linux sample is 50/family from a stock image that carries only 490/695 (ubuntu), 334/1,437 (fedora), 313/329 (alpine) of the snapshot's names. `grep -aoE '[ -~]{4,}'` was used as `strings -a` for ubuntu/fedora (binutils absent from those images); alpine was spot-checked with the real `strings`. `strings` misses tables that store option names without the leading dashes (e.g. getopt `long_options` entries compare after stripping), so both precision and recall are lower bounds.
- **No LLM runs** were started (NFR81); nothing here measures what an extractor would *infer* from these sources — that is 2-R26/2-R27's dataset.

## 8. Yield per card field (what the pipeline should read for which field)

| `ProgramSpec` field | Best deterministic source (measured yield) | Second | Completeness note |
|---|---|---|---|
| `options[].name` / `form` | man tree: `Fl` + text tokens, **117,794 tokens, 13,301/44,791 pages**; mandoc-needed, heading-free | completions **23,613 names** (+5,942 not in docs); help regex | heading-only parse loses 63 % (macOS) of tokens — tree parse is the rule |
| `options[].arity` | completions **5,125 names (22 %)** — zsh `=+`/`:`, fish `-r`, bash `[ARG]` | man `Fl` + `Ar` adjacency (§32.5; not re-measured here) | bash carries no descriptions |
| `options[].effect` / description | completions **8,550 names (36 %)**; macOS 4,440/4,576 | man OPTIONS list items (prose, LLM) | only deterministic description source |
| `summary.one_line` | package Summary: fedora/openSUSE/arch 100 %, ubuntu/debian 99 %; macOS whatis 1,096/1,566 (70 %) | whatis NAME (macOS), man NAME (33–67 %), help prose (27–55 %) | gentoo/nixos/alpine have no package Summary: 12–38 % of programs uncovered |
| `uses.config_files[]`, `env[]`, `files[]` | man sections: FILES 2–13 %, ENVIRONMENT 1–6 % | package/ whatis: none | these sections are genuinely rare; not a strings job |
| `examples[]` | man EXAMPLES / help usage lines (not measured here) | — | — |
| `subcommands[]` | completion specs (bash/fish/zsh tables: `apt` 78 names, `systemctl` 75, `udevadm` 96) | help `Commands:` blocks (§32.6) | the main reason completions earn their place |
| `args[].provenance` | `parsed` for man tree / completions / package; `reported` for help; `extracted` otherwise | — | — |
| `undocumented_candidates[]` | strings probe, family-gated: 857 pairs / 289 macOS programs, **90 % true options**, 0.43 names per documented name | Linux: family-gate first (multicall) | `confidence: low`, never a card option |

## 9. Proposed change list

| Target | Change |
|---|---|
| spec §32.3 item 1 | "man pages: read the tree, not the OPTIONS heading" — 13.7 % OPTIONS on macOS; put the measured per-family table here (OPTIONS 1.1–28.4 %, tokens outside OPTIONS 23–63 %) |
| spec §32.3 item 3 | completions: name+description+arity source; state per-shell capability (zsh desc+arity, fish desc, bash names only) and the macOS GNU-variant caveat (8.0 % / 1.1 % binary agreement) |
| spec §32.4/§32.5 | `options[].description` and `options[].arity` provenance: completions are their only deterministic filled source (36 % / 22 % of completion names) |
| spec §32.4 `summary` | deterministic floor: package Summary ≥ 99 % in 5 families, absent in gentoo/nixos/alpine (12–38 % uncovered) |
| Annex R D167 | add the measured gates: family-vocabulary subtraction (ubuntu 1,900 → 161), foreign-tool line filter, upper-case truncation filter, no multicall per-applet probing; candidate ratio 0.43 names per documented name; false rate ~10 % on macOS |
| §32.7 step 4 | package description availability is 6/9 families (alpine has names only; gentoo, nixos, macOS none) — the harvest should not assume it |
