# 2-R29 — Cross-family option consensus: is it a confidence signal? (hook `C-consensus`, step C)

| Field | Value |
|---|---|
| Item | extraction-pipeline deep dive, step C (`2-R29`, hook `C-consensus`); sits under protocol `22` (dataset), `23` §4.5, §6, §7 Q9–Q10, NFR81 (sequential) |
| Feeds | `23` §4.5 (source conflicts), §6 (pending hook `C-consensus`), §7 Q9 (confidence scale), Q10 (canonical cross-family card) |
| Prior | `2-R28` (source-yield census: completions, mandoc sections, strings probe), `2-R26`/`2-R27` (150-doc eval, 2B), `23` (program-card protocol) |
| Date | 2026-12-24 |
| Status | complete — deterministic measurement across all 9 snapshots (9,503 program records, 1,014 shared names, 5,362 program-dir extractions); no LLM, no network |
| Artifacts | `CONSENSUS-surface.json`, `CONSENSUS-agreement.json`, `CONSENSUS-implementations.json`, `CONSENSUS-predictive.json` under `docs/2-research/data/program-surface/`; scripts `consensus_lib.py`, `consensus_measure.py` under `docs/3-implementation/dataset-harness/` |

## 1. Verdict

**Cross-family consensus exists, is large, and is a *family-implementation* signal, not a truth signal.** 4,516 program names occur across the 9 snapshots; **1,014** are in ≥3 families (shared) and **530** in ≥5 (core), 108 in all 9. Over the shared names the docs source yields **12,075 (program, long-option) pairs**; 59.4 % are unanimous among the families that document the program, 26.1 % miss exactly one, and 7.8 % are family-unique. But the agreement is almost entirely **within an implementation family**: pooled Jaccard is **0.87–0.98** between the seven GNU/Linux families, **0.23–0.50** between macOS and any Linux family, and **0.10–0.14** between alpine (busybox) and everyone. **209 of 1,014 shared names (20.6 %; 195 of 530 core, 36.8 %) are provably different implementations under one name** (GNU / BSD / busybox / uutils / mawk / gawk), and that is a lower bound — 65 % of (program, family) pairs carry no vendor evidence. **The predictive test fails.** For an option documented in ≥2 other families but absent from macOS's own docs, the option is actually in the macOS binary **2.2 %** of the time (52/2,333; 1.0 % at ≥5 families), against **75.6 %** for names macOS itself documents (1,136/1,502, same strings probe). On the Linux strings sample it is **5.9 %** (1/17, non-multicall binaries) against 57.6–59.6 % documented-only; completions confirm **11–24 %** on Linux at ≥2 families against a 62–88 % documented baseline. **Recommendation: consensus may be recorded as a same-implementation support *annotation* (scale in §8.1), must not be used as an adoption rule (no), and the canonical cross-family card must not be a 9-family majority — it has to be per implementation class, because a majority of the 9 is always the GNU/Linux view** (1,398 options unanimous in the GNU families and absent on macOS; 281 version-drift disagreements inside GNU; 438 macOS family-unique names).

## 2. Method

Deterministic only; nothing executed from the harvested corpus, no LLM, no network. Scripts:

| Script | What it does |
|---|---|
| `consensus_lib.py` | for every (family, program) of the programs whose name is in ≥3 families (5,362 dirs): option-name sets from (a) `OPT_RE` over decompressed man + help text (reused from `census_completions.docs_opts`, roff-unescaped form; only `man1/man1p/man5/man7/man8`, Tcl `mann`/`man3` pages excluded), (b) the completions parser (`census_completions.parse_zsh/fish/bash`), (c) `mandoc -T tree` tokens inside OPTIONS sections *and* option-named subsections (`census_mandoc.parse_tree` walk extended to `Ss`); vendor evidence (`meta.json` owner/real_path/doc_dir + man/help text markers); cache `consensus_extract.json` |
| `consensus_measure.py` | reads the cache, writes the four `CONSENSUS-*.json` files and the tables in this report |

Definitions fixed before the numbers:

- **shared** = name present in ≥3 of the 9 `programs.jsonl` (1,014); **core** = ≥5 (530); **universal** = all 9 (108).
- **Long options only** for agreement. Short options are reported once for contrast (§4.5) and are not usable as support (single-letter collisions).
- **k** = number of families whose source set contains the option; **n** = number of families where the program is present *and* that source has data (for docs: any man/help text). Families without docs (alpine has none for most busybox applets) are excluded from n rather than counted as "absent". k is therefore *conditional on the documented families*, and the report uses **deficit d = n − k** (0 = unanimous) as the primary agreement measure, because absolute k is confounded by n (for a name in all 9 families, n is usually 7 — see §3.2).
- **Implementation class** from evidence only: `busybox` (real_path/owner/text), `uutils` (rust-coreutils doc_dir), `mawk`/`gawk` (real_path), `bsd` (`com.apple.*` owner or BSD man text), `gnu` (GNU text markers); else `unknown` (never guessed).
- **Truth sources** (from `2-R28`, not re-run): macOS `strings -a` probe (`CENSUS-strings-macos-candidates.tsv` = tokens present in the shipped binary and *not* in the program's raw docs; 90 % true on the 30-item manual review), Linux strings sample (50 programs/family, ubuntu/fedora/alpine, stock image of the same tag), and completions (weak oracle: distro-shipped, **GNU-variant on macOS**, 8 % binary match).

## 3. Shared surface

### 3.1 Counts

| | names | note |
|---|---|---|
| distinct names, 9 snapshots | 4,516 | 9,503 program records |
| in exactly 1 family | 2,863 | 63 % — no cross-family view possible |
| in exactly 2 | 639 | |
| **in ≥3 (shared)** | **1,014** | measured set |
| **in ≥5 (core)** | **530** | |
| in all 9 | 108 | |

Names per family within the shared set: arch 844, gentoo 815, fedora 758, opensuse 647, nixos 643, debian 614, ubuntu 504, **macOS 294**, **alpine 243**. macOS and alpine are the outliers — the shared surface is mostly the Linux package set.

Shared names per family pair (`CONSENSUS-surface.json:pair_shared_names`):

| | macos | ubuntu | debian | fedora | opensuse | arch | gentoo | nixos | alpine |
|---|---|---|---|---|---|---|---|---|---|
| macos-27.3 | – | 196 | 255 | 220 | 187 | 201 | 259 | 262 | 154 |
| ubuntu-26.04 | 196 | – | 475 | 368 | 356 | 437 | 399 | 408 | 190 |
| debian-13 | 255 | 475 | – | 418 | 404 | 508 | 520 | 500 | 204 |
| fedora-45 | 220 | 368 | 418 | – | 548 | 661 | 593 | 471 | 202 |
| opensuse-tumbleweed | 187 | 356 | 404 | 548 | – | 605 | 549 | 415 | 180 |
| arch | 201 | 437 | 508 | 661 | 605 | – | 713 | 527 | 197 |
| gentoo | 259 | 399 | 520 | 593 | 549 | 713 | – | 525 | 213 |
| nixos-system-26.11 | 262 | 408 | 500 | 471 | 415 | 527 | 525 | – | 209 |
| alpine-3.24 | 154 | 190 | 204 | 202 | 180 | 197 | 213 | 209 | – |

### 3.2 Documentation coverage of the shared names

Families with at least one man/help doc for the name (shared set, 1,014 names):

| n doc families | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|---|---|
| names | **188** | 13 | 21 | 127 | 176 | 99 | 135 | 112 | 121 | 22 |

**188 of 1,014 shared names (18.5 %) have no documentation in any family** — no consensus is computable for them; 390 names have docs in ≥6 families. And even a name present in all 9 is usually documented by 7 (alpine's busybox applets ship no per-applet man/help), which is why the "universal" k-histogram peaks at k=7 (1,120 of 1,522 pairs) and absolute k must not be read across names.

## 4. Option agreement (docs source; completions / mandoc / union for contrast)

### 4.1 Agreement distribution — source (a), docs regex over decompressed man + help

12,075 (program, option) pairs over 1,014 shared names, k over documented families:

| deficit d = n − k | 0 (unanimous) | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|---|
| pairs | **7,168** | 3,077 | 881 | 226 | 203 | 133 | 74 | 251 | 12 |
| share | **59.4 %** | 25.5 % | 7.3 % | 1.9 % | 1.7 % | 1.1 % | 0.6 % | 2.1 % | 0.1 % |

| threshold | pairs | share of 12,075 |
|---|---|---|
| k = 1 (family-unique) | **939** | 7.8 % |
| k ≥ 2 | 11,136 | 92.2 % |
| k ≥ 3 | 10,487 | 86.8 % |
| k ≥ 5 | 6,329 | 52.4 % |
| k ≥ 8 | 184 | 1.5 % |
| k = 9 | 5 | 0.04 % |

Ratio buckets (k/n, n≥2): unanimous 7,168 (59.4 %); 0.75 ≤ k/n < 1 3,147 (26.1 %); 0.5–0.75 776 (6.4 %); < 0.5 with k≥2 **95** (0.8 %) — genuinely "contested"; k=1 with n≥2 889 (7.4 %). Restricted to well-documented names (n≥5): 7,799 pairs, **49.1 % unanimous**. The k≥2/k≥3 thresholds are almost vacuous (92 % / 87 % of all pairs pass) — a useful threshold has to be on the *ratio* and on the implementation class, not on k.

Contrast sources (`CONSENSUS-agreement.json:sources`):

| source | pairs | k=1 | unanimous | ≥2 | ≥3 | ≥5 |
|---|---|---|---|---|---|---|
| docs (a) | 12,075 | 939 (7.8 %) | 7,168 (59.4 %) | 11,136 | 10,487 | 6,329 |
| union a∪b∪c | 12,562 | 1,159 (9.2 %) | 8,230 (65.5 %) | 11,403 | 10,793 | 6,688 |
| completions (b) | 4,115 | 1,431 (34.8 %) | 2,243 (54.5 %) | 2,684 | 2,363 | 1,790 |
| mandoc OPTIONS (c) | 444 | 280 (63.1 %) | 158 (35.6 %) | 164 | 138 | 28 |

- **Completions deepen the count but poison the agreement**: 1,431 of 4,115 completion pairs are k=1 and 1,400 of those are macOS — zsh's GNU-variant functions (§6.3). Union raises unanimous from 59 % to 66 % mostly by adding one family's own completion names.
- **Mandoc OPTIONS sections are not worth a consensus source**: 444 pairs (3.7 % of docs), 63 % of them k=1; only 13.7 % of macOS pages and 28 % of ubuntu pages have an OPTIONS section (`2-R28` §4). Its `Fl`-anywhere variant adds nothing the docs regex does not already hold on macOS. Drop (c).
- **Short options are not support**: 9,162 pairs, k=1 1,190 (13 %), pooled Jaccard 0.847 (vs 0.95–0.98 within GNU for long options); `-c`, `-l`, `-n` mean different things in different programs/implementations.

### 4.2 Jaccard per family pair (pooled over shared names, docs source)

| | macos | ubuntu | debian | fedora | opensuse | arch | gentoo | nixos | alpine |
|---|---|---|---|---|---|---|---|---|---|
| macos-27.3 | – | 0.227 | 0.401 | 0.332 | 0.384 | 0.482 | 0.491 | 0.502 | 0.127 |
| ubuntu-26.04 | 0.227 | – | 0.952 | 0.923 | 0.961 | 0.957 | 0.927 | 0.945 | 0.113 |
| debian-13 | 0.401 | 0.952 | – | 0.922 | 0.943 | 0.953 | 0.960 | 0.929 | 0.105 |
| fedora-45 | 0.332 | 0.923 | 0.922 | – | 0.912 | 0.940 | 0.873 | 0.913 | 0.114 |
| opensuse-tw | 0.384 | 0.961 | 0.943 | 0.912 | – | 0.972 | 0.922 | 0.964 | 0.143 |
| arch | 0.482 | 0.957 | 0.953 | 0.940 | 0.972 | – | 0.949 | 0.985 | 0.144 |
| gentoo | 0.491 | 0.927 | 0.960 | 0.873 | 0.922 | 0.949 | – | 0.941 | 0.107 |
| nixos-26.11 | 0.502 | 0.945 | 0.929 | 0.913 | 0.964 | 0.985 | 0.941 | – | 0.099 |
| alpine-3.24 | 0.127 | 0.113 | 0.105 | 0.114 | 0.143 | 0.144 | 0.107 | 0.099 | – |

Union source: macOS–Linux rises to 0.55–0.66 and macOS–alpine falls to 0.05 (the macOS completion file is a GNU document). **The Linux block (the 7 non-alpine families) is one implementation family; macOS and alpine are two more.** Divergence grows with universality: macOS|arch pooled is 0.48 over all shared names, 0.46 over core, **0.19 over the 108 universal names**.

### 4.3 Family-unique options (k=1)

939 pairs; by family: **macOS 438**, fedora 216, nixos 119, gentoo 55, ubuntu 47, opensuse 28, arch 21, debian 13, alpine 2. Examples (`family_unique_examples`): macOS `df --libxo`, `du --libxo` (libxo output format, Apple/FreeBSD only), `awk --usage`, `base64 --break`; fedora `df --direct`, `fsck --clear-mbr`, `bash --rpm-requires`, `sed --binary`; ubuntu `ls --long`, `printf --quoting` (uutils synonyms), `du --verbose`; nixos `unxz --best/--fast/--filters2` (xz-specific); gentoo `kill --queue`, `kill --list`; alpine `getopt --bb`. Some uniques are regex residue, not options: `ipcs --ra-------` (a tbl row), `less --qui` (a truncated `--quit`), `getopt --bb`; treat k=1 as "no support" rather than as evidence of a real option.

### 4.4 Contested options — top 30 (`contested_top`, ranked by balance min(k, n−k), then n, then k)

932 pairs are contested (k≥2 and n−k≥2). Top of the list (n = documented families; the rest is in the JSON):

| # | program | option | k/n | in |
|---|---|---|---|---|
| 1 | getopt | `--unknown` | 5/9 | fedora, opensuse, arch, gentoo, nixos |
| 2 | nologin | `--command` | 5/9 | ubuntu, debian, fedora, opensuse, arch |
| 3 | nologin | `--help` | 5/9 | ubuntu, debian, fedora, opensuse, arch |
| 4 | nologin | `--usage` | 5/9 | ubuntu, debian, fedora, opensuse, arch |
| 5 | nologin | `--version` | 5/9 | ubuntu, debian, fedora, opensuse, arch |
| 6 | wc | `--debug` | 5/9 | fedora, opensuse, arch, gentoo, nixos |
| 7 | env | `--env0-from` | 4/8 | opensuse, arch, gentoo, nixos |
| 8 | gzexe | `--usage` | 4/8 | macOS, ubuntu, debian, fedora |
| 9 | kill | `--timeout` | 4/8 | fedora, opensuse, arch, nixos |
| 10 | kill | `--verbose` | 4/8 | fedora, opensuse, arch, nixos |
| 11 | kill | `--version` | 4/8 | fedora, opensuse, arch, nixos |
| 12 | pgrep | `--env` | 4/8 | opensuse, arch, gentoo, nixos |
| 13 | pgrep | `--pid` | 4/8 | opensuse, arch, gentoo, nixos |
| 14 | pgrep | `--quiet` | 4/8 | opensuse, arch, gentoo, nixos |
| 15 | pgrep | `--shell-quote` | 4/8 | opensuse, arch, gentoo, nixos |
| 16 | ps | `--delimiter` | 4/8 | opensuse, arch, gentoo, nixos |
| 17 | top | `--apply-defaults` | 4/8 | opensuse, arch, gentoo, nixos |
| 18 | uname | `--all-labeled` | 4/8 | opensuse, arch, gentoo, nixos |
| 19 | uptime | `--pretty` | 4/8 | ubuntu, debian, arch, gentoo |
| 20 | uptime | `--since` | 4/8 | ubuntu, debian, arch, gentoo |
| 21 | zless | `--autosave` | 4/8 | fedora, arch, gentoo, nixos |
| 22 | zless | `--emouse` | 4/8 | fedora, arch, gentoo, nixos |
| 23 | zless | `--end-prompt` | 4/8 | fedora, arch, gentoo, nixos |
| 24 | zless | `--form-feed` | 4/8 | fedora, arch, gentoo, nixos |
| 25 | zless | `--hilite-target` | 4/8 | fedora, arch, gentoo, nixos |
| 26 | zless | `--no-edit-warn` | 4/8 | fedora, arch, gentoo, nixos |
| 27 | zless | `--no-paste` | 4/8 | fedora, arch, gentoo, nixos |
| 28 | zless | `--past-eof` | 4/8 | fedora, arch, gentoo, nixos |
| 29 | realpath | `--canonicalize` | 6/9 | ubuntu, fedora, opensuse, arch, gentoo, nixos |
| 30 | stat | `--cached` | 6/9 | debian, fedora, opensuse, arch, gentoo, nixos |

Read: most "contested" entries are **version drift inside one implementation family** (procps-ng `kill --timeout`, `--verbose`, `pgrep --env/--shell-quote`, `ps --delimiter`, `top --apply-defaults`, `uname --all-labeled`, `uptime --since` are newer procps-ng; coreutils `wc --debug`; util-linux `getopt --unknown`; bash `--rpm-requires`) or **documentation thinness** (`chmod` on debian/opensuse lists 0–1 long options; `nologin` documented by 5 of 9). It is *not* mostly implementation split; the split is one category down (§5).

### 4.5 The screenshot table for a card reader: family differences by category

`contested_classified` splits all 4,857 non-unanimous pairs (n≥2), class-gated (a category requires the class evidence, so `curl`/`gzip` with unknown classes never count as "BSD-only"):

| category | pairs | examples |
|---|---|---|
| **GNU-unanimous, absent on macOS** (implementation split: macOS class = bsd) | **1,398** | `basename --multiple/--suffix/--zero`, `df --all/--block-size/--inodes/--output` (7/9), `ls --hyperlink/--time-style/--zero/--quoting-style/--hide` (7/9), `tar --xattrs/--zstd/--exclude-vcs` (7/8), `sed --sandbox/--debug/--in-place` (7/8), `cp --reflink/--parents` (7/8), `wc --total` (7/9) |
| **version drift within GNU** (0 < k_gnu < n_gnu, n_gnu ≥ 2) | **281** | `realpath --canonicalize`, `stat --cached`, `wc --debug`, `bash --pretty-print`, `cut --no-partial/--whitespace-delimited`, `env --env0-from`, `fold --characters`, `md5sum --binary` |
| **BSD-only, absent on GNU** (class-gated) | **0** | none survives the gate: a BSD option in ≥2 families does not occur here; macOS's own options are family-unique (438, §4.3) rather than contested |
| family-unique (k=1) | 889 | see §4.3 |
| other partial (k≥2, n−k≥1, none of the above — incl. names with unknown classes) | 2,289 | `--help`/`--usage` presence noise, `getopt --longoptions` (7/9), `zless`→`less` shared man page, doc thinness (`chmod`) |

Named lookups (`examples_lookup`, k/n over documented families; "binary" = `strings` probe TSV):

| option | GNU families | macOS | verdict |
|---|---|---|---|
| `ls --color` | 7 | present | shared (GNU+BSD both print it); *not* in the strings TSV because it is documented |
| `ls --hyperlink` / `--time-style` / `--zero` / `--hide` / `--quoting-style` | 7 | absent | GNU-only; strings probe agrees (none in the binary) |
| `ls --group-directories-first` | 7 | absent | GNU-only **but present in alpine busybox** (8/9) |
| `ls --full-time` | 7 | absent | GNU-only, also busybox (8/9) |
| `ls --long` | 0 (ubuntu/uutils only) | absent | family-unique to ubuntu: uutils synonym |
| `grep --color`, `--binary-files`, `--include` | 7 | present | shared (BSD grep speaks GNU long options) |
| `grep --perl-regexp` | 7 | absent docs, not in binary | GNU-only |
| `grep --devices` | 7 | absent docs, **in binary** | consensus hit (BSD grep has it) |
| `sed --in-place`, `--debug`, `--sandbox`, `--null-data` | 7 | absent docs, not in binary | GNU-only; macOS sed prints no long options in its docs |
| `awk --version` | gawk 5 | absent docs, **in binary** | consensus hit (BSD awk has `--version`); `--csv`, `--bignum`: absent in both |
| `tar --xattrs` | 7 | absent docs, **in binary** | consensus hit (bsdtar supports it) |
| `tar --zstd` | 7 | absent docs, not in binary | GNU-only (bsdtar has no zstd in this build) |
| `cp --reflink`, `--parents`; `ps --forest`; `date --rfc-3339`; `du --apparent-size`; `sort --debug` | 7 | absent docs, not in binary | GNU-only |
| `sort --parallel`, `--version-sort` | 7 | present | shared |
| `df --libxo`, `du --libxo` | 0 | present | macOS-only |
| `rsync --whole-file`, `--no-detach` | 4 of 5 | absent docs, **in binary** | consensus hit on a same-upstream program (openrsync) |
| `chmod --changes/--recursive/--verbose` | 4 of 6 gnu-doc | absent | doc thinness on debian/opensuse (GNU chmod does have them) |

## 5. Different implementations under one name

Class evidence over the 5,362 (program, family) records:

| family | bsd | gnu | uutils | busybox | gawk | mawk | unknown |
|---|---|---|---|---|---|---|---|
| macos-27.3 | 233 | 18 | – | – | – | – | 43 |
| ubuntu-26.04 | 4 | 99 | **100** | – | – | 1 | 300 |
| debian-13 | 11 | 194 | – | – | – | 1 | 408 |
| fedora-45 | 4 | 175 | – | – | 3 | – | 576 |
| opensuse-tumbleweed | 9 | 156 | – | – | 3 | – | 479 |
| arch | 2 | 198 | – | – | 3 | – | 641 |
| gentoo | 10 | 209 | – | – | 3 | – | 593 |
| nixos-26.11 | 5 | 169 | – | – | 2 | – | 467 |
| alpine-3.24 | – | – | – | **234** | – | – | 9 |

**209 names have ≥2 evidenced classes (20.6 % of 1,014; 195 of 530 core = 36.8 %)**, on 65 % unknown labels — a lower bound. Label-free cross-check: of the 506 shared names whose docs exist in ≥2 families, **79 (15.6 %) have a pair with pooled Jaccard < 0.5** and 64 (12.6 %) < 0.3; 168 (33 %) < 0.9.

Split types: bsd+busybox+gnu+uutils 72 · bsd+busybox 45 · bsd+busybox+gnu 24 · busybox+gnu 22 · bsd+gnu 17 · gnu+uutils 12 · bsd+gnu+uutils 10 · busybox+gnu+uutils 6 · bsd+busybox+gawk+mawk 1. Examples (`CONSENSUS-implementations.json`):

- **`ls`** — macOS bsd (3 long names documented), ubuntu uutils (46), 6 Linux gnu (45), alpine busybox (3). Jaccard: gnu↔gnu 0.98, macOS↔debian 0.07, alpine↔debian 0.07.
- **`awk`** — macOS bsd, ubuntu/debian **mawk**, fedora/opensuse/arch/gentoo/nixos **gawk**, alpine busybox. Five implementations; gawk-only options (`--csv`, `--bignum`, `--sandbox`, `--version`) k=5/8, mawk none.
- **`tar`** — macOS bsdtar (`alias_of: bsdtar`), 6 Linux GNU tar, alpine busybox. GNU tar documents 167 long options bsdtar does not (Jaccard 0.03–0.1).
- `sed`, `grep`, `find`, `cp`, `mv`, `rm`, `sort`, `date`, `df`, `du`, `ps`, `head`, `echo`, `tr`, `wc`, `chmod`, `diff`, `sh`, `bash` — same four-way split.
- **uutils** (Rust coreutils) ships as 100 of ubuntu 26.04's names (`ls --long`, `printf --quoting`, `du --verbose` are uutils-only synonyms).
- **multicall/alias**: 478 shared names (1,266 pairs) resolve to another executable — busybox 234, `coreutils` 106, `xtables-legacy-multi` 32, xz 32, xzgrep 32, kmod 30, systemctl 24. Any per-binary truth probe on these is contaminated (`2-R28` §6.2).
- Label-free divergence (min pairwise Jaccard): `ed`, `getopt`, `hostname`, `ipcs`, `visudo`, `w` at 0.0; `zmore`, `zless`, `nc`, `more` at 0.01–0.03.

Agreement is predicted by class, not by distance or version: pooled Jaccard **same-class 0.965** (2,524 pairs; GNU-only 0.968) vs **cross-class 0.567** (861 pairs).

## 6. Predictive value: does consensus predict truth in family X?

The question: option documented in ≥k *other* families but **not** in X's docs — how often is it actually in X? (Candidates are restricted to the strings-probe token shape `--[a-z][a-z0-9-]{2,}`; "absent from X docs" uses both the raw and roff-unescaped doc sets.)

### 6.1 macOS — truth = `strings -a` probe (`CENSUS-strings-macos-candidates.tsv`)

| k other families | candidates | in macOS binary | rate |
|---|---|---|---|
| ≥1 | 2,460 | 53 | 2.15 % |
| **≥2** | **2,333** | **52** | **2.23 %** |
| ≥3 | 2,180 | 44 | 2.02 % |
| ≥5 | 1,740 | 18 | 1.03 % |

**Baseline, documented-only**: names in macOS's own docs that the same probe finds in the binary: **1,136 / 1,502 = 75.6 %** (roff-unescaped denominator 1,772 → 64.1 %). Consensus-adopted is **~2 % against 64–76 % documented-only** — a 30× gap that does not close with k (it narrows, 1.03 % at k≥5). The 52 hits (`hits_sample`) are real but come from programs where macOS ships the *same upstream*: rsync 15 (openrsync), curl 11 (newer curl than the macOS man), tar 10 (bsdtar), patch 3, curl-config 2, xmllint 2, and one each for awk, bashbug, diff (`--color`), diff3, egrep/fgrep/grep (`--devices`), gzip (`--ascii`), xml2-config. Everything BSD-native is a miss: `ls --hide` (7/9 families, not in binary), `--zero`, `--time-style`, `--hyperlink`, `--quoting-style`, `tar --zstd`, `cp --reflink`, `ps --forest`, `sed --sandbox`, `awk --csv`, `sort --debug` — all absent from the macOS binary.

Limits of this truth source: `strings` regex misses mixed-case names, short options and tables stored without dashes; **absence from the TSV does not prove absence** (recall < 1, so 2 % is an upper bound on precision); positive entries are 90 % true (30-item review: 3 false modes — foreign-tool strings, embedded blobs, regex cut at uppercase); the probe ran on the live macOS 27.3.1 host, not on snapshot sha256; 297 of 1,562 probed paths are scripts, and 7 are xcrun shims. It cannot test *how many* options the binary supports beyond string presence.

### 6.2 Linux — truth = 50-program stock-image strings sample and completions

| family (strings sample) | candidates k≥2 | in binary | rate | docs baseline |
|---|---|---|---|---|
| ubuntu 26.04, non-multicall | 11 | 1 | 9.1 % | 59.6 % (133/223) |
| fedora 45, non-multicall | 6 | 0 | 0 % | 57.6 % (273/474) |
| ubuntu+fedora non-multicall pooled | **17** | **1** | **5.9 %** | ~58 % |
| alpine (all busybox multicall) | 330 | 56 | 17.0 % | (2 doc names only) |
| fedora multicall binaries | 6 | 1 | 16.7 % | – |

Completions as weak oracle — candidates documented in ≥k other families, absent from X docs, checked against X's own completion file (programs that have one; 8 families; alpine ships no completions):

| X | k≥2 candidates | in X's completions | rate | baseline doc→completions | X's completion-only names supported by ≥2 others |
|---|---|---|---|---|---|
| ubuntu | 102 | 12 | 11.8 % | 62.0 % | 9.0 % |
| debian | 130 | 14 | 10.8 % | 70.2 % | 5.9 % |
| fedora | 370 | 44 | 11.9 % | 86.4 % | 17.3 % |
| opensuse | 29 | 4 | 13.8 % | 88.2 % | 2.8 % |
| arch | 35 | 6 | 17.1 % | 85.1 % | 2.4 % |
| gentoo | 33 | 8 | 24.2 % | 86.2 % | 5.0 % |
| nixos | 13 | 10 | 76.9 % (n=13) | 87.1 % | 4.2 % |
| **macOS** | 1,374 | 1,071 | **78.0 %** | 66.3 % | **85.5 %** |

The macOS row is the trap in one line: macOS's completion file agrees with "consensus" 78–80 % of the time and with the shipped binary 2 % of the time — it is a GNU document, not a macOS oracle (`2-R28`: 34/424 completion names, 8.0 %, occur in the shipped binary). For Linux the completion file is a partial oracle only (it lists names for several variants and omits many): 11–24 % at k≥2, not better than chance at k≥3 in most families, against 62–88 % documented baseline; and only 2.4–17.3 % of completion-only names have consensus support at all.

**Same-implementation pool** (others restricted to the same class, GNU/uutils grouped): the sample collapses — completions: ubuntu 2/21 (9.5 %), debian 0/18, nixos 0/2, fedora/opensuse/arch/gentoo/alpine no same-class pool with completion data; strings: ubuntu 1/2, fedora 0/1. It is not measurable with the truth sources available, but nothing suggests the precision improves; the class-correct test needs a per-family binary oracle (execute `--help` on the snapshot's own binaries or probe the family's ELF/strings), which this step does not have.

### 6.3 Limits of the predictive test (all truth sources)

- **One-sided truth**: strings is a recall-limited lower bound on "in X"; completions list names for multiple variants; neither executes the binary. Non-hits may be false negatives, so every rate here is an *upper bound* on adoption precision.
- **Candidate pool composition**: for macOS the others are 7 GNU families → the candidate pool is a GNU option list (that is the point), but for Linux the pool includes macOS-only names (`--libxo`, `--usage`) that corrupt k; the same-class pool removes that and is too small.
- **Docs completeness differs by packaging** (debian/opensuse `chmod` 1/0 long options; debian man pages defer to info). "Absent from X's docs" partly measures packaging, not the program — which is exactly why consensus looks attractive and why it must not be trusted to fill the gap blindly.
- 188 of 1,014 shared names have no docs anywhere; 525 have docs in ≤4 families (349 in ≤3, 188 in none); `--help`/`--usage`/`--version` dominate the unanimous tail (`2-R28` source-yield caveats carry over).

## 7. Observations

1. The nine snapshots are **three implementations plus a long tail**: 7 GNU/Linux families (Jaccard 0.87–0.98; ubuntu 26.04 is uutils for its 100 coreutils names), macOS 27.3 (BSD userland, its own set), alpine (busybox). The within-macOS|Linux agreement is lower than any within-GNU pair by a factor of ~2; alpine is lower still.
2. Consensus statistics are only interpretable **conditional on n** (documented families) and on class: 92 % of pairs pass k≥3, 59 % are unanimous, but only 49 % are unanimous among names with n≥5 — and the "universal" names are the most divergent (macOS|arch 0.19).
3. **k=1 is the useful boundary**: 7.8 % of pairs are family-unique, 34.8 % in completions, 63 % in mandoc. Any rule that counts k=1 as support would be wrong for at least one in thirteen docs names and one in three completion names — and family-unique names are where the genuine BSD-only (`--libxo`) and uutils-only (`--long`) options live, i.e. exactly what a canonical card must keep per family.
4. **The best-confirmed consensus hit is a same-upstream one**: `tar --xattrs` (7/8 GNU families, absent macOS docs, present in bsdtar); the worst failures are all BSD-vs-GNU (`ls --hide` 7/9, absent binary).
5. **Different implementation under one name is the rule, not the exception**, wherever macOS meets a Linux family: 209/1,014 evidenced, 79/506 divergent by docs alone, 100 ubuntu names are uutils, 234 alpine names are busybox, and 478 names resolve to another executable.

## 8. Recommendation (for hook `C-consensus`, `23` §6; Q9, Q10)

### 8.1 (i) Consensus as a confidence signal — usable, but only as same-class support

- **Record** per option in the card provenance: `support_same_class = k_s / n_s`, `support_other_class = k_o / n_o`, `classes_known`, where n_s/n_o are families with the same / other implementation class that document the program. Do not collapse the 9 families into one k.
- **Scale** (ordinal, additive to the doc source, never a substitute):

| level | rule | measured basis |
|---|---|---|
| `high` | k_s ≥ 3 and k_s/n_s ≥ 0.9, n_s ≥ 3 | same-class Jaccard 0.965–0.968; 49 % of n≥5 pairs unanimous; but see caveat |
| `medium` | (k_s ≥ 2 and k_s/n_s ≥ 0.75) or (k ≥ 5 and k/n = 1 over mixed classes) | 59 % unanimous over documented families |
| `low` | k_s = 1 only, or k=1, or no same-class family exists | 7.8 % of pairs are k=1; family-unique are real differences |
| `contested` | k ≥ 2 and k/n < 0.5 (95 pairs, 0.8 %) | flag, never auto-resolve; matches §4.4/§4.5 |
- **Caveat that limits the signal's value**: for an option already documented in the card's own family, consensus measures agreement of *documentation*, not truth; the only place it was testable as a predictor (names X's docs omit) it fails (§6). So the signal is worth recording for conflict triage and for graph queries ("which families support this name?"), not for promoting a record from medium to high on its own. Keep source confidence on the documentation evidence (`G1` in `23` §4.6).
- **No same-class family** (macOS: only bsd family; alpine: only busybox family) → consensus contributes **nothing** to that card; use only within-family sources. This is a direct consequence of §5/§6.
- **Mandoc source (c)**: do not include in consensus; it adds 3.7 % of pairs and 63 % of them are unique.

### 8.2 (ii) Consensus as an ADOPTION rule — **no**

Measured precision of "documented in ≥k other families, absent from X's docs → present in X": **2.2 %** macOS (52/2,333 at k≥2; 1.0 % at k≥5), **5.9 %** Linux strings non-multicall (1/17), **11–24 %** Linux completions at k≥2 (n=29–370), against **57.6–75.6 %** for names X itself documents. Adoption would import **1,398 GNU-unanimous options into macOS's BSD card** (and none of them is in the shipped binary, §6.1), and at k≥2 it would add `ls --hide`, `--zero`, `--time-style`, `--hyperlink`, `cp --reflink`, `tar --zstd`, `sed --sandbox`, `ps --forest` to macOS — every one absent from the shipped binary in the strings probe; the reverse direction is not even representable (macOS's 438 unique options have k=1). **Rule: consensus never adds an option to a card.** Exception to revisit only with a doc-quality signal and a within-class oracle: a program whose docs in X are demonstrably thin (e.g. `chmod` on debian 1 / opensuse 0 long options vs 7 elsewhere) may carry consensus names as `undocumented_candidates` at `confidence: low`, with the exact rule from `2-R28` §6.3 (family-unknown gated), not as card options (D167).

### 8.3 (iii) Canonical cross-family card — **not by majority; per implementation class**

- A 9-family majority is a GNU/Linux majority by construction (7 GNU-class families vs 1 BSD and 1 busybox): it would erase macOS's 438 family-unique names (all `--libxo`, `--usage`, BSD aliases) and accept the **1,398** GNU-unanimous options as canonical for every family. The 108 "universal" names are the most divergent (macOS|arch 0.19) — exactly where a majority looks most convincing and is most wrong.
- **Derive canonical cards per (program name, implementation class)**: `ls` → {gnu, bsd, busybox, uutils}; `awk` → {gawk, mawk, bsd, busybox}; `tar` → {gnu, bsdtar, busybox}. Majority voting *inside* a class is safe (Jaccard 0.965, version drift 281 pairs, e.g. `wc --debug` / `kill --timeout` are legitimately version-specific and stay a disagreement, not a canonical option, unless ≥2 families and the class has ≥3 members). Where a name has only one class (most Linux-only utilities) the per-family cards are already the canonical card; where a name has ≥2 classes, the classes are different programs sharing a name — link them by name, never merge fields across classes. Keep the per-snapshot card authoritative for its family (`23` Q10: option 1, per-snapshot cards + separate cross-family view; the majority proposal is rejected).
- A "union view" across classes may be emitted as a clearly-labelled `cross_family: union` overlay; it must never assert a field as truth (that is the 2 % precision path).

### 8.4 (iv) How many programs are "different implementations under one name"

- **209 of 1,014 shared names (20.6 %)** have ≥2 evidenced classes; **195 of 530 core (36.8 %)**. Lower bound: 65 % of (program, family) pairs carry no vendor marker.
- Label-free: **79 of 506** names with ≥2 documented families (15.6 %) have a family pair with Jaccard < 0.5, 64 (12.6 %) < 0.3.
- Drivers: alpine busybox (234 pairs), ubuntu uutils (100 names), macOS BSD vs GNU (the 1,398/438 split — GNU-unanimous options absent on macOS vs macOS-unique names), mawk/gawk for `awk`. Full partitions in `CONSENSUS-implementations.json:split_names`; iconic set in `examples`.

## 9. Limits

- **Classification is heuristic** (65 % unknown) → split count is a lower bound; a stricter classifier (package metadata, `dpkg -S`/apk provenance) would raise it.
- **Docs source** is the `OPT_RE` regex over man + help (no `sub/`), roff-unescaped, Tcl/library man pages excluded; residual noise (`ipcs --ra-------`, `less --qui`, `getopt --bb`) inflates family-unique slightly.
- **Truth sources are the 2-R28 probes**, not re-measured here: macOS strings on the live host (not snapshot sha), Linux 50/family from stock images (fidelity 490/695 ubuntu, 334/1,437 fedora, 313/329 alpine), no per-family execution of `--help`.
- **No oracle for could-be-adopted names inside the same implementation** (the honest unresolved case: debian `chmod` thin docs) — deferred with a gate, not decided.
- n small for Linux strings (17 candidates) and for same-class completions (2–21).

## 10. Files

- `docs/2-research/data/program-surface/CONSENSUS-surface.json` — per-family counts, presence histogram, threshold counts, pair matrices, shared/core name lists.
- `…/CONSENSUS-agreement.json` — k/deficit/ratio histograms per source (docs, union, completions, mandoc), Jaccard matrices, family-unique counts + examples, contested top 40, classified categories, per-program split table, named lookups, docs-coverage.
- `…/CONSENSUS-implementations.json` — class by family, split names with partitions, within-vs-across Jaccard, multicall targets, examples.
- `…/CONSENSUS-predictive.json` — macOS strings table + hits, baselines, completions table, Linux strings table, same-class pools.
- `docs/3-implementation/dataset-harness/consensus_lib.py`, `consensus_measure.py` — extraction (reuses `census_completions` / `census_mandoc` / `build_eval_set` regex) and measurement; deterministic, cache in scratch.

## 11. Proposed change list

| Target | Change |
|---|---|
| `23` §6 (`C-consensus`) | Close the hook with this report: consensus recorded as `support_same_class` / `support_other_class` annotation only; scale §8.1; **no adoption rule**; mandoc source dropped from consensus |
| `23` §4.5 | Consensus findings never merge fields across implementation classes; keep per-family card authoritative |
| `23` §7 Q9 | Answer: ordinal `high|medium|low|contested` on same-class support as §8.1, not a numeric score, never a substitute for `G1` doc evidence |
| `23` §7 Q10 | Answer: per-snapshot card stays; canonical cross-family card per (name, implementation class), majority only inside a class; no 9-family majority |
| spec §32.3 / Annex (consensus source) | If consensus is carried into the model: only same-class support, k≥2, k/n ≥ 0.75; never as a source for a field value |
| D167 (`undocumented_candidates`) | Unchanged: consensus may not widen it at this precision (2 %); revisit only behind a doc-quality gate + same-class oracle |
| dataset | Record the implementation class (package/derived) per (program, family) as a snapshot field so the next round needs no text-marker heuristic |
