# 2-R17 — Documentation sources and the full help-form space (`R-PROG-3`)

| Field | Value |
|---|---|
| Item | `R-PROG-3` → `2-R17` |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row R-PROG-3, §4 protocol, §5 exit criteria |
| Feeds | spec §32.3 (documentation order and probe set), §32.4 `docs[]`, R-PROG-8 (dataset), R-PROG-9 (budget), R-PROG-10 (probing safety) |
| Date | 2026-12-23 |
| Status | complete (one published source unreadable: Spinellis MSR-2018 PDF) |
| Evidence grade | strong — every number below is either a host measurement with an artifact or a dated primary page; the one weak spot is published *coverage studies* (field thin) |
| Fan-out | providers: research-fused, brave, exa, parallel, keenable, tavily (firecrawl returned 0 on all 8 calls) + donsetch · queries: 8 · results: 936 · unique URLs: 612 · pages read: 11 |
| Host probes | 9 run: macOS 27.3.1 — 4 (help-forms × 20 programs, 120-program re-classification, docs-tree census, analysis); `ubuntu:26.04` container — 5 scripted runs. 1 blocked (Spinellis PDF) |

## 1. Verdict

The host's documentation is a **stack of seven sources with different reach, not one man page tree**:
on macOS 27.3.1 the four system directories hold 1,265 programs; 80.5 % have a man page by basename
(1,018), 90 % answer *some* help invocation (108/120 sampled), but only **31.7 % print help on
stdout** (38/120) — the rest print a `usage:` error on **stderr** (523 of 750 help-like events,
70 %), which is why the pilot's lenient rule counted 95 and a stdout-only rule counts 38. The
extended forms (`-help`, `-?`, `--usage`, `-H`, `help`, `h`, `?`, `usage`) add few *programs*
(4/120) but are the only forms that work for whole ecosystems (`go help`, `git help <sub>`,
`brew help <sub>`), and several of them **alias to something else** (`ls -h`, `du -h` list
directory/human sizes; `host help` issues a DNS lookup). Detection must therefore key on output
shape and stream, never on the flag or the exit code (`go --help` exits 2, `npm --help` exits 1
while printing full help on stdout). Of the secondary sources measured, only man pages, zsh
completions (1,310 files), `/usr/share/doc` (283 files, 198 of them HTML), Homebrew formula
descriptions (60/60 sampled) and the apropos index (16,108 entries) exist on macOS; info, help,
bash-completion and fish are absent and appear only on Linux. **Confidence: high** for the
measurements, moderate for generalisation beyond macOS (the Linux run is a minimal container).

## 2. The research question

### 2.1 As posed by the roadmap

> **Which documentation sources exist, in what form, and how complete is the coverage?** — the full
> help-form space and how to probe it: `--help`, `-h`, `-help`, `-?`, `--usage`, `-H`, `help`, `h`,
> `?`, `usage`, `help <subcommand>`, `--manual`; which forms each program honours and how to detect
> that a form produced help (output shape, exit code, "usage"/"options" vocabulary) rather than an
> error. All other documentation the host carries: man pages (all sections, paths, compressed vs
> plain, `mandoc` vs `man-db`, roff), GNU info/texinfo, `/usr/share/doc` and `/usr/share/help`
> trees, package metadata descriptions, completion specs, `whatis`/`apropos` databases, `--version`,
> language-tool docs, vendor doc trees under install prefixes; measured coverage on macOS and
> Linux; locale; rendering without overstrike.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q3.a` Which documentation sources exist on the two OS families, and in what form? | tree census on macOS + `ubuntu:26.04` container | §32.3 order and `docs[]` kinds; R-PROG-8 dataset shape |
| `Q3.b` Which help forms does each program honour, per ecosystem? | 14-form probe of 20 named programs; 10-form re-run of the 120-program sample | §32.3 item 6 probe set; R-PROG-6 recursion |
| `Q3.c` What rule decides "this form produced help"? | 4 candidate classifiers over the same 120 × 10 data | the harvest contract; R-PROG-10 safety |
| `Q3.d` How complete is the coverage, per source and overall? | measured ratios; published studies where they exist | §32.3 "coverage is reported, never assumed" |
| `Q3.e` What does reading a man page cost or need (`mandoc` vs `man-db`, compression, locale, overstrike)? | `man -w/-M/-S`, `mandoc -T*`, `col -b` on both hosts | §32.3 item 1 reading method (currently wrong about overstrike) |
| `Q3.f` What sits in the prefixes and metadata that man pages do not cover? | Homebrew surface census, `brew info --json`, `dpkg -L`, completion trees | R-PROG-2 (origin) and R-PROG-8 overlap accounting |

### 2.3 Scope

In scope: macOS 27.3.1 (arm64) and a minimal Ubuntu 26.04.1 container; the four standard binary
directories plus `/opt/homebrew`; documentation trees; help-form probing. Out of scope: Fedora/Arch/
Alpine (R-PROG-1/R-PROG-8), the semantic spec of arguments (R-PROG-5), subcommand recursion depth
(R-PROG-6), licence status of harvested text (R-PROG-8, though one source flags it — §7).

## 3. Background

### 3.1 What the specification commits to

`§32.3` fixes a seven-step collection order (static files first, the program's own help last) and a
probe set that is explicitly "**not only `--help` and `-h`**": `--help`, `-h`, `-help`, `-?`,
`--usage`, `-H`, `help`, `h`, `?`, `usage`, `help <subcommand>`, `--manual`/`-m`. It states "a
form counts as help only by its **result** (output shape and exit status): a usage *error* on
stderr with exit ≠ 0 is not help", and it prescribes reading man pages "**with `mandoc -T utf8` /
`-T tree` on macOS and `man-db` on Linux; never rendered through overstrike**". `§32.5` names the
structured source order (mdoc `.Fl/.Ar/.Op`, completion specs, argparse/clap/cobra metadata) before
prose and inference. `§11.4` already warns that man pages are irregular (OPTIONS in 57 of 300
pages) and that `mandoc -T` has no JSON. D149 makes "deterministic parse first" a standing
decision.

### 3.2 State of the field

- **GNU coding standards §4.8** — "All programs should support two standard options: `--version`
  and `--help`" (gnu.org, read 2026-12-23). The convention is a *recommendation*; it is not what
  BSD-derived tools do (they print `usage:` to stderr).
- **mdoc(7)** (man.openbsd.org, read 2026-12-23) documents the canonical section list and the
  macros (`.Fl` "Command-line flag or option", `.Op` "optional part of a command line", `.Sh`) that
  make mdoc the only machine-readable part of the man corpus.
- **`usage` (jdx)** — a declarative CLI-spec format ("Declare arguments and flags … handles
  `--help`") that treats help text, completions and validation as views of one spec
  (usage.jdx.dev, read 2026-12-23). Ecosystems increasingly emit documentation *as* spec.
- **Framework families** — clap (Rust), Go `flag` (measured: usage on stderr with exit 2), Python
  argparse (`-h`/`--help` defaults), picocli (Java), getopt_long/BSD getopt: the shapes differ, so
  a parser is per-family, not universal.
- **Established extractors** — h2o and its Rust rewrite d2o (help/man → options → completions or
  JSON; default is `--help`, `--use-man` opts into man pages, `--depth` default 4); ljh-sh/roff
  (man → JSON/Markdown, "BSD mdoc and traditional man"); callpact's scanner, a "**three-tier
  deterministic parser**" (tier 1: parse `--help` with format-specific parsers for Man, BSD Usage,
  GNU, Click, Cobra, Clap; tier 2: enrich with man page; all read 2026-12-23). All of them report
  the same residual: "some tools with non-standard help formats may not parse correctly" (h2o
  README).
- **explainshell** stores exactly this corpus: "tens of thousands of man pages extracted from
  Ubuntu and Arch Linux packages", compressed as "markdown produced by `mandoc -T markdown`", and
  warns that redistribution must respect each page's licence (README, read 2026-12-23).

## 4. Fan-out method and yield

| Provider | Calls | Results | Zero-result calls | Failures | Median latency |
|---|---|---|---|---|---|
| research (fused) | 8 | 160 | 0 | 0 | 3,029 ms |
| brave | 8 | 137 | 0 | 0 | 860 ms |
| exa | 8 | 160 | 0 | 0 | 675 ms |
| parallel | 8 | 160 | 0 | 0 | 766 ms |
| keenable | 8 | 80 | 0 | 0 | 659 ms |
| tavily | 8 | 160 | 0 | 0 | 354 ms |
| firecrawl | 8 | 0 | 8 | 8 (`empty stdout`) | 543 ms |
| donsetch (intent=code) | 8 | 79 | 0 | 0 | 18 ms |

64 calls, 936 results, **612 unique URLs**, 11 primary pages read. Firecrawl failed on every call
(recorded, not retried); keenable is capped at 10 results per query by configuration. Driver and
raw records: `data/program-surface/R-PROG-3-fanout.jsonl`, `-summary.json`,
`PROG-r3r4-fanout-driver.py`. Angles: A1 help-flag conventions · A2 GNU standards/getopt · A3
ecosystems (clap/Go/argparse/picocli/busybox) · A4 documentation trees · A5 completions as docs ·
A6 coverage studies · A7 usage-output detection conventions · A8 rendering/locale.

## 5. Findings

### 5.1 `Q3.a` — the source stack, measured

macOS 27.3.1, 2026-12-23, `PROG-r3-docsources.py` → `PROG-r3-docsources.json`:

| Source | macOS 27.3.1 | Ubuntu 26.04.1 container (after installing doc packages) |
|---|---|---|
| man pages | 2,985 files + 27 symlinks, **4 compressed**; sections (incl. symlinks) man1 1,180 · man4 49 · man5 197 · man6 1 · man7 46 · man8 853 · man9 27 · mann 659; **no man2, no man3, no locale subdirs** | 3,585 entries (1,899 files + 1,686 symlinks), **all `.gz`**; man1–man8; **17 locale dirs** (de, fr, ja, pl, ru, zh_CN, …) |
| `man` implementation | BSD `man` (mandoc renderer): `-w -M -S -P -m`, **no `-s`, no `--version`** | `man-db` 2.13.1 at `/usr/bin/man.REAL`; the base image diverts `/usr/bin/man` to a 320-byte stub |
| apropos | `man -k .` = **16,108** entries; no `/usr/share/man/whatis`, no `mandoc.db`; `mandoc -T lint` reports "outdated mandoc.db lacks X(1) entry" | `man -k .` = **3,232** after `mandb -c` |
| info | **absent** (`/usr/share/info` missing, `info` binary missing) | 10 files (8 `.gz`), `dir` index 10,286 bytes |
| `/usr/share/doc` | 283 files: 198 `.html`, 56 extensionless, 12 png, 7 pdf, 5 gif, 2 jpg, 2 css, 1 txt | 283–336 files in 111 dirs; 96 `changelog*`, 96 `copyright`; no `doc/HTML`, no `/usr/share/help` |
| completions | zsh 1,310 (`/usr/share/zsh`), brew zsh 53, brew 5; **no bash-completion, no fish** | bash-completion 1,221, zsh 1,431 |
| package metadata | brew 309 formulae installed; **60/60** sampled have `desc` (19–88 chars); 10/60 have `caveats` | 98 packages: 45 ship ≥1 man page, 7 info, 8 bash-completion |
| language docs | `perldoc` (Perl 5.34), `ri` (Ruby 2.6), `pydoc3`, `javadoc`, `rustdoc`, `go doc` | — |
| vendor/prefix trees | `/opt/homebrew/share/man` **13,441** files (man1 1,299; **man3 11,634**; man5 43; man7 428; man8 31; plus it/ru/sr/pl/hu/es); 3 Xcode SDK man paths; `/usr/local/share/man` 1 | — |

Two Linux measurement traps, measured, not inferred: (1) official Ubuntu images ship
`/etc/dpkg/dpkg.cfg.d/excludes`, so `manpages` installs **0 files** until it is removed; (2) the
minimized image **diverts `/usr/bin/man` to a stub** ("local diversion of /usr/bin/man to
/usr/bin/man.REAL") that prints "This system has been minimized…" — `man --version`, `man -w` and
`man -k` all silently return that stub text (the first `man -k . | wc -l` read **5**). Container
measurements must remove the diversion or call `/usr/bin/man.REAL`. Artifacts:
`PROG-r3-linux-ubuntu2604{,b,c,d,e,f}.sh` + `.txt`.

### 5.2 `Q3.b` — which forms each ecosystem honours

14 forms × 20 named programs, `PROG-r3-helpforms-programs.py` → `-programs.json` (stdout help =
>80 chars, usage vocabulary, on stdout; "error-shaped" = same test on stderr only):

| Program | stdout help on | also error-shaped on | subcommand form | note |
|---|---|---|---|---|
| git 2.54 | `--help`, `-h`, `help` | `-help -? --usage -H h ? usage -m --manual` | `git help commit` = `git commit --help` (39,006 B) | **`git commit -h` exits 129** (3,551 B) |
| brew 7.0.22 | `--help`, `-h`, `-?`, `--usage`, `help` | `-help -H h ? usage -m --manual` | `brew help install` = `brew install --help` (10,349 B) | `-help`/`h`/`usage` produce the *same text* on stderr with rc 1 — only stream+rc separate help from error |
| docker 29.10.2 | `--help`, `-h`, `help` | `-help -? --usage -H -m --manual` | `docker help ps` (1,316 B) | |
| cargo 1.100.1 | `--help`, `-h`, `-help`, `help` | `-? --usage -H h ? usage -m --manual` | `cargo help build` (20,314 B) vs `cargo build --help` (3,240 B) | `-h` and `--help` identical here (2,101 B) |
| npm 11.21.3 | `--help`, `-h`, `-help`, `-?`, `--usage`, `-H`, `help`, `usage`, `-m`, `--manual` | — | `npm help install` 48,916 B (man page) vs `npm install --help` 4,355 B | **`--help` exits 1 on the longest help**; `npm h` = "Unknown command" |
| go | `help` only | `--help -h -help -? --usage -H -m --manual --version` | **`go help build` works; `go build --help` exits 2** | usage-to-stderr-rc2 (Go `flag`) |
| python3 3.9 / ruby 2.6 / perl | `--help`, `-h`, `-help` (+ `-?` python) | `--usage -H usage -m --manual` | `perl help x` exits 2 | |
| curl 8.14 | `--help`, `-h` | `usage` | | |
| tar 3.5.3 (bsdtar) | `--help`, `-h`, **`h` (positional!)** | `-help -? --usage help ? usage --manual` | | `tar -H` = "Must specify one of -c…"; `tar -m`, `tar -?` are flags |
| rsync (openrsync) | `--help`, `-h`, **`-help`** | `-? --usage -H -m --manual` | | `-?` is rejected; `rsync help` treats "help" as a **file** and fails rc 23 |
| jq 1.7.1 | `--help`, `-h`, `-help` | `--usage -H usage -m --manual` | `jq help x` = 3,001 B | node: same three forms + `usage` on stderr |
| rustc 1.100.1 | `--help`, `-h` | — | `rustc help` = 48 B (**not** help) | |
| sed / awk / ls / du / host | **none** | usage text on stderr only | | `ls -h`, `ls -help`, `du -h`, `du -H` succeed and print **file/size listings**; `sed -H` exits 0 silently; `host help` sends a **DNS query** ("Host help not found: 3(NXDOMAIN)") |

The 120-program sample (`PROG-r3-helpform-classifier.py`, same seed/sample as the pilot, text kept):

| Rule | `--help` | `-h` | `-help` | `-?` | `--usage` | `-H` | `help` | `h` | `?` | `usage` | union |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Pilot lenient (len>80 & (vocab or rc=0)) | 88 | 81 | 84 | 84 | 82 | 74 | 11 | 11 | 7 | 8 | **95** |
| Any usage vocabulary, stdout or stderr, ≥40 chars | 101 | 91 | 96 | 100 | 102 | 86 | 37 | 36 | 37 | 64 | **108** |
| Same, **stdout only** | 34 | 29 | 26 | 19 | 18 | 19 | 11 | 11 | 10 | 13 | **38** |

### 5.3 `Q3.c` — the detection rule

Measured (`PROG-r3-helpform-analysis.py`): of 750 help-like (program, form) events in the sample,
**523 are stderr-only and 227 stdout** — 70 % of macOS help output is a `usage:` error on stderr.
166 events are "full help on stdout" (option-list shape), and the surviving classes are `other_work`
53 (a flag that did something: `ls -h`, `du -h`), `silent` 49, timeout 9. So:

1. **Stream and exit code do not identify help.** `go --help` → stderr, rc 2 (full help);
   `npm --help` → stdout, rc 1; `brew -help` → stderr, rc 1 with the same bytes as `brew --help`.
2. **Shape does.** Required: usage vocabulary (`usage|options|synopsis|flags|commands|arguments`),
   ≥2 lines beginning with `-` or `--`, and *not* a listing (reject outputs whose lines match
   `total N`, `-rwxr-xr-x`, or bare size columns). On the sample this rejects **536 lenient
   false positives** — including `ls -h`/`-help` (394/1,034 B of directory listing) and `du -h`.
3. **A usage error is still documentation, but must be labelled.** It carries the option list for
   BSD tools (`ssh-add`, `tar`, `sed`); record it as `docs.help_usage_error` with low weight, not
   as help.
4. **Positional and letter forms are dangerous.** `host help`, `host h`, `rsync help` execute real
   work (DNS query, file copy attempt); `-H` and `-m` are ordinary flags in many programs. Probe
   them only under the §11.4 sandbox, last, and only after a flag form failed.
5. **Subcommand help is rarely reachable by `--help`.** `go build --help` fails; `git commit -h`
   exits 129; the reliable forms are `<prog> help <sub>` (git, go, brew, docker, cargo, npm) and
   `<prog> <sub> --help` (brew, docker, cargo, npm, jq, rustc).

### 5.4 `Q3.d` — coverage

| Measure | macOS 27.3.1 | Ubuntu 26.04 container |
|---|---|---|
| programs (unique names, 4 dirs) | 1,265 | 543 |
| with man page by basename | **1,018 = 80.5 %** (sections man1–9 + mann; `mann` adds 1: `crc32`) | **155 = 28.5 %** (by `man -w`) |
| pilot's earlier figure | 957 = 75.7 % (method: `name.split('.')[0]`, sections `man*` only → loses dotted names) | — |
| any help invocation, 120 sample | 108 = 90 % (any-vocab) / 95 = 79.2 % (pilot rule) | not measured |
| help on stdout, 120 sample | 38 = 31.7 % | not measured |
| Homebrew surface | 886 bins; 330 have a man page under `/opt/homebrew/share/man` = **37.2 %** | — |
| reverse coverage | 2,987 unique man names vs 1,265 programs → **~1,700 pages with no program in the four dirs** (libraries man3, Tcl mann, ALIAS entries, man9 kernel) | 3,585 entries vs 543 programs |

The Linux 28.5 % is a **minimal-image artifact**, not a Linux property: the container has 98
packages, and Ubuntu 26.04's coreutils is `coreutils-from-uutils` (uutils 0.10.0) whose
`/bin/ls` has no man page in that set — `man -w ls|cp|tar|grep` = "No manual entry". Per *package*
the ratio is 45/98 ship ≥1 man page. A desktop Ubuntu/Fedora family count belongs in R-PROG-1/8.
Published coverage studies: the searches surfaced Spinellis's MSR-2018 "Unix man pages" corpus
paper and a mankier stats page, but the PDF and stats page were not readable
(`content.extract` error / bot page); **no citable published "% of programs documented" figure
found — treat as thin field and use the measurements above**.

### 5.5 `Q3.e` — reading a man page: paths, rendering, overstrike

- `man -w` resolves through a 12-entry manpath that includes three Xcode SDK/toolchain directories
  and `/opt/homebrew/share/man`; `man -w tar` → `/usr/share/man/man1/tar.1`, `man -w git` →
  `/opt/homebrew/share/man/man1/git.1`. `man -w 1 printf` resolves to the **Xcode SDK** page while
  `man -w printf` resolves to `/usr/share/man/man1/printf.1` — section-qualified lookup shadows the
  system page. `-M /usr/share/man`, `-S 1` and `MANPATH=` all work; `-s` does not exist (BSD man).
- **`mandoc -T utf8` on macOS 27 emits overstrike** (`N^HNA^HAM^HE^HE`), and for the pages tested it
  is byte-identical to `man -P cat` output — macOS `man` *is* a mandoc renderer and the shell's
  `-T utf8` is the terminal pager path. `mandoc -T ascii` also overstrikes. Clean alternatives
  measured: `man -P cat | col -b` (removes every `\x08`; e.g. zfgrep 18,618 → 14,187 B) and
  `mandoc -T markdown` (works: `# NAME` / `**tar** - manipulate tape archives`) and `-T html`
  (74,747 B for `tar.1`). **`mandoc -T json` does not exist on this host**: `BADARG: bad command
  line argument: -T json`. This corrects §32.3 item 1, which prescribes `mandoc -T utf8` *and*
  "never rendered through overstrike" in one sentence.
- `.so`-alias pages break: `man1/snquota.1` is a pointer to
  `../../../../System/Library/Filesystems/acfs.fs/Contents/man/man1/snquota.1`, and `mandoc -T utf8`
  renders 251 bytes of "See the file …". 239 of 3,008 pages (8 %) are such stubs; a harvester must
  resolve `.so` targets or record `docs: alias`.
- Locale: macOS ships no localised man directory; Ubuntu's `manpages` ships 17. `man -k`/`man` are
  fully localised on Linux (`LANG`), so harvest with `LC_ALL=C` and an explicit
  `MANWIDTH`-independent renderer.

### 5.6 `Q3.f` — what only the prefixes and metadata know

Homebrew's tree is the largest single documentation corpus on this host in *page count*
(13,441 files, 11,634 of them `man3`), but its program-level coverage is the weakest (37.2 %).
`/usr/share/doc` on macOS is 70 % HTML (198/283) with 7 PDFs — a tree that needs an HTML→text step
and is 11× smaller than the man tree. Completions are asymmetric by OS: 1,310 zsh functions on
macOS with no bash-completion at all, 1,221 bash-completion + 1,431 zsh on Ubuntu. Package
metadata is short by construction (brew `desc` 19–88 chars, median ≈48) and is a *summary* source
only.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | 14-form probe of 20 named programs | subprocess, pager+interactive disabled, 6 s cap | every ecosystem differs; go help-only; git -h on sub fails | **accept**: probe set must include `help` subcommand forms | `PROG-r3-helpforms-programs.json` |
| 2 | 10-form re-run of the 120 sample with text | same seed/sample as pilot | 108 any-vocab vs 95 pilot; 38 stdout-only; 536 lenient FPs; 70 % stderr | **accept**: shape rule, stream-tagged classes | `PROG-r3-helpform-classifier.json`, `-analysis.json` |
| 3 | Documentation tree census | `os.walk` on 10 trees, man index, brew JSON | numbers in §5.1 | **accept** | `PROG-r3-docsources.json` |
| 4 | Ubuntu 26.04 container census | `docker run --rm -i ubuntu:26.04 sh -s` ×5, read-only inside container | doc packages absent until excludes removed; `man` diverted to stub; 3,585 man entries, 3,232 apropos, 1,221 bash-completion | **accept with trap note** | `PROG-r3-linux-ubuntu2604*.txt` |
| 5 | `mandoc -T utf8` as overstrike-free path | byte comparison with `man -P cat`, `col -b`, `-T markdown/html/json` | `-T utf8` overstrikes; `-T json` absent; `-T markdown` clean | **reject §32.3 method as written** | `PROG-r4-manstructure.json` partD |
| 6 | Published coverage study | donsetch_fetch on Spinellis MSR-2018 PDF, mankier stats | PDF extract failed; stats page unreadable | **blocked → UNVERIFIED** | — |

## 7. Observations

- **A probe is not read-only.** `mib2c-update` wrote `.mib2c-updaterc` (90 B: `UPDATE_OID=…`) into the
  working directory during the 120-program positional probe (artifact removed after inspection).
  Positional help forms must run in a scratch directory, per §11.4's sandbox.
- The **exit code carries no information about help**: rc 0, 1 and 2 all occur for genuine help
  (`brew --help` 0, `npm --help` 1, `go --help` 2), and rc 0 also occurs for silent no-ops
  (`sed -H`, `awk help`) and for listings (`ls -h`).
- `--manual`/`-m` is a **myth as a convention**: it appeared as "help" only where a program ignores
  unknown options and prints usage (`npm`, `python3`); for most it is a real flag (`tar -m`,
  `host -m` = MX record lookup). It stays in the probe set but last, sandboxed.
- Hybrid shapes exist: `tar h` (bare letter first) prints help; openrsync accepts `-help` but
  rejects `-?` — POSIX-getopt and GNU programs differ exactly where the extended set probes.
- The apropos database on macOS is **stale relative to the pages** (`mandoc -T lint`: "outdated
  mandoc.db lacks chflags(1) entry") while `man -k .` still returns 16,108 entries — `whatis` is an
  index of what existed at build time, not a coverage authority.
- Explainshell's licence note applies to us: the harvested corpus is mixed-licence text, and the
  option structure is the "thin layer" we would own (feeds R-PROG-8).

## 8. Suggestions

1. **S1 — Replace the probe set's invocation order** (effort: <1 h) — flag forms first
   (`--help`, `-h`, `-help`, `-?`, `--usage`), then `help <sub>` / `<sub> --help` for
   subcommand-bearing programs, then the positional/letter forms (`help`, `h`, `?`, `usage`)
   last, sandboxed; drop `-m`/`--manual` unless the program's own text mentions a manual. Implies:
   §32.3 item 6 rewrite.
2. **S2 — Adopt the shape classifier as the harvest contract** (days) — accept help only when the
   output has usage vocabulary + option lines and is not a listing; tag the stream and the class
   (`help`, `usage_error`, `none`); ignore exit code for classification. Implies: §32.3, new
   §32.3.1 detection rule; R-PROG-10.
3. **S3 — Fix the reading method for man pages** (effort: <1 h) — `man -P cat | col -b` or
   `mandoc -T markdown`/`-T html`; forbid `mandoc -T utf8` alone on macOS; resolve `.so` pages;
   `LC_ALL=C`. Implies: §32.3 item 1.
4. **S4 — Report coverage per source with its method** (effort: <1 h) — publish the count rule
   (which sections, which basename rule) next to the ratio; the 75.7 % vs 80.5 % gap is a method
   artifact. Implies: §32.3 closing paragraph; data/ figures.
5. **S5 — Treat container doc measurements as a separate probe class** (days) — strip
   `dpkg.cfg.d/excludes`, remove the `man` diversion or call `/usr/bin/man.REAL`, and record the
   minimal-image caveat. Implies: R-PROG-8 method; R-PROG-1 Linux counts.

## 9. Summary

- Seven-source stack, measured: man 2,985 (+27 links), zsh 1,310, `/usr/share/doc` 283 (70 % HTML),
  apropos 16,108, brew 309 formulae/886 bins, no info/help/bash-completion/fish on macOS; Ubuntu
  26.04 has info, bash-completion 1,221, compressed man 3,585, 17 locale dirs.
- Man coverage by basename: **80.5 %** system (1,018/1,265), **37.2 %** Homebrew, 28.5 % on a
  minimal Ubuntu container; ~1,700 man pages have no program in the four standard dirs.
- Help coverage: 108/120 (90 %) answer some form, 38/120 (31.7 %) on stdout, 95/120 (79.2 %) by the
  pilot's lenient rule; 70 % of help output on macOS is a stderr `usage:` error.
- Detection is a shape decision, not a flag or exit-code decision; 536 lenient false positives in
  the sample, including `ls -h`, `du -h`.
- Extended forms matter for ecosystems (`go help`, `git help <sub>`) and for 4 programs in 120;
  `-m/--manual` and positional letters are hazardous (`host help` → DNS query).
- `mandoc -T utf8` overstrikes on macOS 27; `-T markdown`/`-T html`/`col -b` are the clean paths;
  `-T json` does not exist; 239 pages are `.so` aliases.
- Two Linux probe traps: dpkg excludes and a diverted stub `man`.

## 10. Conclusion

The documentation space is enumerable and the probe set in §32.3 is the right one, but **the
decision rule must be reshaped to a stream-tagged shape test** and **the macOS reading path must
drop `mandoc -T utf8`**. Coverage on macOS is quotable at 80.5 % man / 90 % help-any / 31.7 %
help-on-stdout; Linux numbers require a non-minimal guest. Confidence: **high** on macOS
measurements (artifacts, reproducible scripts), **moderate** on generalisation; a desktop Ubuntu
and a Fedora/Alpine guest would settle it, and a readable copy of Spinellis's MSR-2018 paper would
add the only missing published comparison.

## 11. Sources

Primary (all read 2026-12-23 unless noted): GNU Coding Standards §4.8 Command-Line Interfaces
(gnu.org/prep/standards) · mdoc(7) man.openbsd.org/mdoc.7 · man-pages(7)
man7.org/linux/man-pages/man7/man-pages.7.html · usage spec usage.jdx.dev · mandoc(1)
manpages.debian.org/trixie/mandoc/mandoc.1.en.html (snippet; `-T tree` format "subject to change")
· explainshell README github.com/idank/explainshell · help2man docs
help2man.readthedocs.io/en/stable · h2o README github.com/yamaton/h2o · d2o README
github.com/MuntasirSZN/d2o · roff README github.com/ljh-sh/roff · callpact scanner
docs.rs/callpact/latest/callpact/scanner · clinspector docs phil65.github.io/clinspector.
Secondary: StackOverflow usage-on-stdout-or-stderr threads (convention discussion, not evidence).
Measured artifacts: `data/program-surface/PROG-r3-*.{json,txt,py,sh}`. Unreadable: Spinellis
MSR-2018 `unix-man.pdf` (`content.extract` error), mankier.com/stats → **UNVERIFIED**.

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §32.3 item 6 | rewrite the probe set order: flag forms → `help <sub>`/`<sub> --help` → positional/letter forms sandboxed; drop `-m`/`--manual` to "only if documented" |
| spec §32.3 (new) | add the detection contract: shape test, stream tag, class (`help`/`usage_error`/`none`), exit code not used |
| spec §32.3 item 1 | replace `mandoc -T utf8` with `man -P cat | col -b` or `mandoc -T markdown`/`-T html`; add `.so` alias handling and `LC_ALL=C` |
| spec §32.3 closing | state the count rule with the ratio (80.5 % macOS system, 37.2 % Homebrew, 28.5 % minimal container) |
| roadmap R-PROG-8 | carry the Ubuntu container probe traps (dpkg excludes, diverted stub `man`) into the Linux harvest method |
