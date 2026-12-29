# 2-11 — Program-surface research: consolidated report (`R-PROG-1`…`R-PROG-10`)

**Date** 2026-12-23 · **Roadmap** `docs/3-implementation/21-codex-engine-program-surface-research.md` ·
**Folded into** spec v3.1 §32 (and §32.11), Annex P.5 · **Item reports** `2-R15`…`2-R24` ·
**Evidence** `docs/2-research/data/program-surface/`.

## 1. Verdict

1. **The surface is real, countable and deduplicable, but it is not one directory list.** macOS
   27.3.1: 1,266 names in `/bin /usr/bin /sbin /usr/sbin` collapse to **948 inodes** (318 hardlink
   aliases); `/usr/libexec` adds 398 → 1,661; Homebrew 886 (16 overlap) → **2,136** host union;
   Ubuntu 26.04 → 1,863 unique; Alpine 3.24 → ~236 objects / 304 BusyBox applets.
2. **Documentation is abundant but uneven, and the help-form space must be probed in full.**
   macOS: man coverage **80.5 %** by basename (Homebrew 37.2 %), 2,985 man files, 2,985 → 36.6 MB;
   any help form 95/120 (union of ten forms beats `--help ∪ -h`); ~70 % of macOS help is on
   **stderr** and real help exits 0, 1 and 2 — classify by shape and stream, not by exit code.
   Alpine has **no man pages**; a stock Ubuntu container has none until the docs are installed.
3. **Parse the tree, then the list item — not the OPTIONS heading.** OPTIONS appears on only
   13.6 % of 3,008 pages; `mandoc -T tree` gives the prologue and `.Fl/.Ar/.Op` semantics and
   recovers option names with no model (`ls` 42, `grep` 44, `tar` 33, `ssh` 27).
4. **The LLM is the second stage, not the parser.** Schema validity is free under a grammar; the
   semantics are not: 0.8B loses the leading dash on 79 % of option names and recalls 16.7 % of
   long options (2B: 35 %, 42.6 %); 0 invented at the 900-token cap. **Model floor: 2B for
   man-page option typing, 0.8B for summaries and short help.** JSON-schema `pattern` is not
   enforced by llama.cpp 1.2.0, and validation must use the whole document.
5. **A full macOS harvest is an overnight job, not a week.** 2,151 programs: ≈ **8–13 h at 0.8B**,
   14–22 h at 2B, ~52 h at 4B; deterministic-first residue cuts it to **3.9 h / 6.6 h**; decode
   dominates (26.1 / 46.0 / 105.9 ms/token); storage 3–5 MB.
6. **Licensing and safety both forbid the naive pipeline.** No blanket man-page licence (39.6 % of
   macOS pages carry no licence signal, 584 Apple notices): store facts + bounded quotes locally,
   `redistribute: false`, never ship Apple text. `--help` executes code (a probe marker was
   written; 10 files clobbered); 6.9 % of names are never-invoke; `sandbox-exec` is deprecated →
   the container is the real boundary; whole-text grounding fails, OPTIONS-section grounding after
   roff unescape rejects an injected flag.

## 2. Method and totals

Deep-research fan-out per item: 4–10 angles × (`web_search_plus(mode="research", count=20)` +
per-provider brave/exa/parallel/keenable/tavily/firecrawl + `donsetch_search`), primary pages read,
host probes on macOS 27.3.1 and in the Ubuntu 26.04 / Alpine 3.24 Lima guests.

| Item | Report | Calls | Results | Unique URLs | Errors |
|---|---|---|---|---|---|
| R-PROG-1 surface | `2-R15` | 80 | 1,293 | 703 | 6 |
| R-PROG-2 origin | `2-R16` | 80 | 1,187 | 730 | 10 |
| R-PROG-3 documentation | `2-R17` | 64 | 936 | 612 | 8 |
| R-PROG-4 parsing | `2-R18` | 64 | 960 | 597 | 8 |
| R-PROG-5 argument model | `2-R19` | 58 | 482 | 126 | 0 |
| R-PROG-6 subcommands | `2-R20` | 29 | 246 | 64 | 0 |
| R-PROG-7 LLM extraction | `2-R21` | 72 | 1,203 | 745 | 1 |
| R-PROG-8 dataset | `2-R22` | 72 | 1,189 | 748 | 4 |
| R-PROG-9 budget | `2-R23` | 72 | 1,084 | 618 | 6 |
| R-PROG-10 safety | `2-R24` | 72 | 1,089 | 691 | 8 |
| **Total** | | **663** | **9,669** | | **51** |

Firecrawl failed throughout (credits exhausted, HTTP 402/429): recorded as failed calls, never
substituted; seven providers effective. Provider failures are the 51 errors above.

## 3. Item verdicts

| Id | Verdict in one line |
|---|---|
| R-PROG-1 | Four measured parts, not a directory list: sealed system dirs (948 inodes), `/usr/libexec`, cryptexes/dyld cache, prefixes (Homebrew 886); arm64e native (978/1,268 multi-arch, 831 carry x86_64). |
| R-PROG-2 | macOS system files are **not** receipted (0/1,269): origin is signature identity + path + Cellar; Ubuntu `dpkg -S` 0 unowned after realpath; Alpine `apk --who-owns` resolves symlink targets; install dates are the weakest field. |
| R-PROG-3 | A seven-source documentation stack; the help-form space is right but the detection rule is shape+stream; man coverage 80.5 % (Homebrew 37.2 %); Ubuntu container needs docs installed. |
| R-PROG-4 | Parse the tree then the list item; OPTIONS on 13.6 % of pages; `Sh`≠`SH`; 239 `.so` stubs; `man -P cat` = `mandoc -T utf8` with overstrike → `col -b` / `-T markdown` / `-T html`. |
| R-PROG-5 | Arity is three axes (arity × multiple × action) plus `0..1`; kind is a closed vocabulary; syntax is structural, kind is lexical (~75 % recoverable from the best help, 0 % from cobra); record gains `invocation{}` and per-source tiers. |
| R-PROG-6 | Trees are shallow (≤ 3): git 173, brew 118, npm 72, docker 53, cargo 48, gh 43; multicall (busybox 439, toybox 357) and wrappers change argv. |
| R-PROG-7 | LLM second stage; 0 malformed JSON under grammar; 0.8B loses dashes (79 %) and long-option recall 16.7 % → 2B 42.6 %; parse first, validate against the full document, closed-world. |
| R-PROG-8 | Datasets: macOS 2,985 files/36.6 MB; Ubuntu 1,094/9.40 MB; Debian 828/6.98 MB; Fedora 3,134/9.52 MB; Alpine 1,481/7.71 MB → **≈ 84 MB ≈ 21 M tokens**; stock containers have 0 man pages; no blanket licence. |
| R-PROG-9 | 8–13 h at 0.8B, 14–22 h at 2B, ~52 h at 4B → 3.9 / 6.6 h with deterministic-first; decode dominates; hashing 2,985 man files 0.76 s; storage 3–5 MB. |
| R-PROG-10 | Static-first; probe contract (absolute path, no shell, allow-listed env, 500 ms, killpg, scratch cwd); 8/80 hung past 500 ms, 0 cwd writes; 6.9 % never-invoke; `LESSOPEN`/`man -P` execute; structural grounding beats substring grounding. |

## 4. Cross-item synthesis: the pipeline, with the numbers it now carries

1. **Enumerate** (R-PROG-1): standard dirs + `/usr/libexec` + prefixes; dedupe by inode (1,266 →
   948); classify Mach-O/ELF/script/shim; record symlink chain.
2. **Attribute** (R-PROG-2): receipts/databases where they exist; on macOS they do not — signature
   identifier, path, Cellar; confidence per origin field; install date often unknowable.
3. **Collect documentation** (R-PROG-3): man → info → `/usr/share/doc` → completions → package
   metadata → `whatis` → language docs → **help forms last** (they execute the program); probe the
   ten help forms, classify by shape and stream.
4. **Parse** (R-PROG-4): `mandoc -T tree`; slice by section; mdoc `.Fl/.Ar/.Op` → option names and
   arity; usage line → positional order; completion specs → options and subcommands.
5. **Extract** (R-PROG-7): local LLM on the residue (summary, uses, argument kinds, effects);
   bounded grammar; closed-world validation against the **whole** document; names it returns must
   occur in the source; values never from the model; 2B for option typing, 0.8B for summaries.
6. **Consolidate** (R-PROG-5, R-PROG-6): `ProgramSpec` with `invocation{}`, `args[]` (arity,
   multiple, action, kind, acceptance, default, effect), `subcommands[]` (depth ≤ 3, stub above
   150 children), per-field source tier (seed → framework → carapace → completion → man → help →
   model) so a model never outranks metadata.
7. **Refresh** (R-PROG-9): re-harvest on version or doc-hash change; 0.76 s to hash the man tree.

## 5. Datasets, licensing, budget

| Family | Man files | Size | Name coverage | Note |
|---|---|---|---|---|
| macOS 27 arm64 | 2,985 | 36.6 MB | 80.5 % system / 37.2 % brew | uncompressed; 584 Apple notices |
| Ubuntu 26.04 | 1,094 (after install) | 9.40 MB | 493 names | stock container: 0 |
| Debian 13.8 | 828 | 6.98 MB | 337 names | `Files: * GPL-2+` |
| Fedora 45 | 3,134 (after `man-pages man-db`) | 9.52 MB | 379 names | `dnf tsflags=nodocs` |
| Alpine 3.24 | 1,481 | 7.71 MB | 3 % | busybox applets |

Total ≈ **84 MB text ≈ 21 M tokens** (modelled from measured sizes); help text is ~0.2 % of the
corpus. Licensing: no blanket licence — per-page; store extracted facts and bounded quotes on the
host, `redistribute: false`, never ship Apple text; precedents: tldr (CC-BY-4.0), explainshell
(cleared page by page), HF "Manpages from MacOS" (an MIT label, not a grant).

## 6. What remains open

- Fedora and Arch Linux `/usr/bin` counts, rpm/pacman coverage and install-date fields: no guest
  ran them (Arch arm64 image has no matching manifest); documented only.
- A multi-hour end-to-end harvest, `-np 4` throughput, energy: not run (a 16-doc pilot is the
  measured evidence; the budget is modelled from it and from P7).
- A published man-page coverage study (Spinellis MSR-2018 PDF unreadable; mankier page down).
- Apple SLA wording (PDF extraction failed) — the licensing position rests on the notices measured
  on the host.
- `bwrap`/seccomp on Linux not executed (documented from `bwrap(1)`).

## 7. Files

Reports `2-R15`…`2-R24`; fan-out `data/program-surface/R-PROG-<n>-fanout.jsonl` (+ summaries);
probes `PROG-r1-*`, `PROG-r3-*`, `PROG-r4-*`, `PROG-r5-*`, `PROG-r6-*`, `PROG-r7-*`, `R-PROG-8-*`,
`R-PROG-10-*`; pilot `PROG-pilot-macos27.md`; the spec's §32.11 table.
