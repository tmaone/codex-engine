# 20-R12 — Card/grounding corpus: auto-build rate and failure taxonomy (`R-IMPL-12`)

| Field | Value |
|---|---|
| Item | `R-IMPL-12` → `20-R12` |
| Roadmap § | `docs/20-implementation/20-codex-engine-implementation-research.md` §6 row `R-IMPL-12`, §5 round `20-15` |
| Feeds | round `20-15` (scope of the seed corpus; `--help`/man/completion probe exit criteria) |
| Date | 2026-12-22 |
| Status | complete |
| Evidence grade | moderate–strong: own host census (n=1,988 executables, n=40 seeded sample, n=23 baseline probe) plus one published accuracy audit (mandible) and one peer-reviewed LLM extraction study (Caruca); absolute field accuracy is not independently verifiable (§10) |
| Fan-out | providers used: research(fused exa+tavily), brave, exa, parallel, keenable, tavily, donsetch, firecrawl(1 call, quality failure) · queries: 9 · results: 712 · unique URLs: 179 (recorded) · pages read: 13 |
| Host probes | 6 run, 0 blocked (`data/R12-census.json`, `data/R12-census.py`) |

## 1. Verdict

On this macOS 27.3.1 host, of 1,988 distinct executables on the system and Homebrew prefixes, a seeded
random sample of 40 shows **77.5 % (31/40; Wilson 95 % CI 62–88 %) carrying option data in at least one
deterministic source, 47.5 % (19/40; 33–62 %) with a structured `--help` table, and 32.5 % (13/40;
20–48 %) with two independent option sources — the precondition for corroborating a card to a 95 %
field-accuracy bar**. The curated baseline behaves oppositely: all 23 tools of the §7.7/§11.1 seed
installed here have two sources (man 22/23, completion 21/23, structured help 14/23), measured
cross-source arity agreement is 95.6 % (285/298 shared flags; 92.7–97.4 %) and option-description
coverage is 98.1 % from `--help` and 94.5 % from man. The decision this settles is the scope of 20-15:
**ship the seed (≈50 cards) and treat auto-build as an on-demand extension, not a corpus sweep**; the
exit-criterion tools force this, because `brew --help` and `git --help` contain *no* option table and
`systemctl` does not exist on macOS. Confidence: high on source availability and layouts (measured),
moderate on the 33 % corroboration rate (n=40, wide CI), low on absolute field accuracy (no gold
corpus exists; §5.4, §10).

## 2. The research question

### 2.1 As posed by the roadmap

> **Card/grounding corpus**: how many toolcards can be auto-built at 95 % field accuracy from
> man/help/completions; failure taxonomy | scope of 20-15 and the seed

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q12.a` What fraction of installed binaries has a man page, a `--help` answer, a completion file? | census of the executable pool + seeded sample | whether auto-build is a corpus sweep or on-demand |
| `Q12.b` Which `--help` shapes yield a parseable option table? | format classifier over `--help` output | the `--help` grammar parser's rule set (20-15 deliverable) |
| `Q12.c` What option-item layouts do man pages use, and does `mandoc` parse them? | `mandoc -T tree` structural read on 24 pages | whether the man parser needs `libmandoc` FFI or `-T tree` scraping |
| `Q12.d` What is achievable field accuracy, and how is it corroborated? | cross-source flag/arity agreement (help × fish completion × man) | whether "95 % field accuracy" needs two sources or a fixture |
| `Q12.e` What are the failure classes and their counts? | hand classification of the 40 | the seed list and the fixture corpus |
| `Q12.f` Is index-time `--help` probing safe within the C87-10 envelope? | sandbox/timeout/denylist probe as specified | 500 ms cap, kill semantics, denylist size |

### 2.3 Scope

In scope: `--help`, man pages, completion files on disk, and their option tables on macOS 27.3.1
(T0 `/usr`, T1 `/opt/homebrew`). Out of scope: T2 user-writable `$PATH` binaries (never auto-executed,
§11.4), subcommand recursion cost (measured only as a flag), Linux/Alpine measurements (R-IMPL-11),
embedding/BM25 quality of the resulting cards (20-16).

## 3. Background

### 3.1 What the specification commits to

§11.4 fixes the pipeline: *discover → acquire → probe → extract → assert → annotate*, "deterministic
first", with per-field provenance (`documented`, `verified`, `observed`, `inferred`); the man page
supplies prose/synopsis/env/files/exit codes, the flags come from `--help` and completions, and
"clap/cobra can emit completion scripts … preferred when present". §11.4 (C87-10) and R222 limit
index-time `--help`/`--version` to T0/T1 binaries inside an empty-env, no-network, read-only sandbox
with `stdin=/dev/null`, a 500 ms wall cap, `RLIMIT_AS`/`RLIMIT_NPROC`, and a denylist (`halt`,
`reboot`, `shutdown`, `yes`, `kill`, `rm`, …); Shell completion files are parsed statically, *AST only,
never sourced*. §11.5 makes grounding grow "only what is asked for". §27.5 requires each option's
arity and `[=`-joined syntax from the card, and §8.6 (C87-29) adds `EffectSignature` per option
schema — i.e. **arity and effect are load-bearing fields, not decoration**. The 20-15 exit names
`brew`/`rg`/`git`/`systemctl` as the fixture corpus.

### 3.2 State of the field

| Source (date) | What it gives | Basis |
|---|---|---|
| mandible (AS-FOSS, Rust; README + `docs/accuracy.md`, 2026) | hand-audited accuracy of a rules-based help parser: **61 % of 44 unseen tools fully correct at 0.9.0** (CI 47–74 %), up from 19 % at 0.1.7, goal 90 %; queue of 2,299 PATH tools (Aug 2026), Wilson intervals, per-layout "new vs known" failure tagging | read 2026-12-22 |
| Caruca (arXiv 2510.14279, 2025-10-16) | LLM parse of docs into invocation syntax: 116/120 commands perfect, **99.7 % field correctness** on flags/options/args, then executes each candidate command under syscall interposition to confirm | read abs + alphaXiv 2026-12-22 |
| UAPI.18 CLI-Introspection (draft v0.0, page modified 2026-12-14) | JSON schema for "a machine-readable equivalent of what programs commonly output" for `--help`: `mediaType application/vnd.uapi-group.cli-introspection`, recursive `command{id,names,versions,abstract,arguments[],isDeprecated,…}` | read 2026-12-22 |
| click-extra "Machine-readable help" (published 2026-12-19) | argues `--help` "is the worst possible source"; emits `--help-format json` with `names/spec/metavar/choices/required/optional_value`; warns `choices` must be a field because metavars are lossy (`--table-format FORMAT` for 50 values) | read 2026-12-22 |
| CLI Spec v0.2 (frozen 2026-08-13), cmdhelp v0.1, agent-first CLI (search-snippet only) | competing "machine-readable help" conventions; all additive to `--help`, none adopted | snippets |
| explainshell (idank; DeepWiki 2026-10-27) | roff-parse **or** LLM returning line ranges, text sliced from source; LLM eval corpus + `summary.json` | read via search + DeepWiki |
| h2o (yamaton), d2o (Rust), flycomp, tabgen, comptab, nu `generate completions --source all`, termhint, carapace-spec-man | second-generation help→schema extractors: bracketed-usage mining for BSD tools (comptab), `--source all` merging of carapace/fish/zsh/man/help (nushell), macOS `mandoc` + cache (termhint) | snippets; h2o README read |
| mandible-extract (docs.rs, 2026) | Rust tiers: A mustachio/cobra/clap grammar, B `winnow` flag-spec grammar with **confidence degradation** (framework identified → 0.5 cap → 0.0 "verbatim, never fabricate"), C completion scripts parsed through `brush-parser`, bash spellings-only | read 2026-12-22 |
| CarpetFuzz (USENIX Sec 2023), DASE thesis (Waterloo 2019), Raconteur (NDSS 2025), CLIFuzzer (FSE 2022) | man-page option/constraint extraction for fuzzing and explainers; regex/roff parsing "effective and accurate" on man pages | search snippets — UNVERIFIED detail |

Convergent state of the field: nobody assumes `--help` alone; every serious system merges man +
completion + (optionally) an LLM whose output is validated against source spans; and the only
published accuracy audit of a mature rules-based parser sits at **61 %, not 95 %**, for the strict
"every flag right" criterion.

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs (recorded) | Failures | Median latency |
|---|---|---|---|---|---|
| research (fused) | 6 | 120 | 36 | 0 | 4,296 ms |
| brave | 6 | 120 | 35 | 0 | 689 ms |
| exa | 6 | 120 | 35 | 0 | 515 ms |
| parallel | 6 | 120 | 33 | 0 | 594 ms |
| keenable | 6 | 60 | 35 | 0 | 432 ms |
| tavily | 6 | 120 | 36 | 0 | 184 ms |
| firecrawl | 1 | 20 | 3 | 1 (quality) | 316 ms |
| donsetch (code/paper) | 3 | 32 | 17 | 0 | — |

Angles (one query each, plus two donsetch query variants): `A1` prior art for automatic option
extraction; `A2` man-page parsing accuracy; `A3` static completion parsing; `A4` LLM help→schema;
`A5` failure taxonomy; `A6` security of executing `--help` on untrusted binaries. 40 calls, 712
results, 179 recorded unique URLs (URLs in the jsonl are capped at 6 per call — a recording limit,
not a yield limit), 13 pages read. Fallbacks taken: firecrawl answered on A1 with 19/20 off-topic
links (semantic drift on "carapace") and was dropped for A2–A6 as a provider quality failure — not
retried, per protocol §2.5; the `arxiv.org/html/2510.14279` copy 404s and the abs/alphaXiv copies
were used instead. Field thinness: **no published benchmark measures field-level accuracy of man-page
extraction**; mandible's hand audit is the nearest, and man-page-parser accuracy figures are
UNVERIFIED (search snippets only) — a genuine thin field, not a tool failure.

## 5. Findings

### 5.1 `Q12.a` — what the host actually contains

Pool: 2,146 executable names in `/opt/homebrew/{bin,sbin}`, `/usr/{bin,sbin}`, `/bin`, `/sbin` →
**1,988 after realpath dedupe** (T0 1,204, T1 784); 41 (2.1 %) match the probe denylist. Seeded sample
(n=40, seed 20261222): 0 denylisted, so the sample is representative of the *probeable* pool.

| Availability | Sample (n=40) | 95 % CI | Baseline (n=23) |
|---|---|---|---|
| man page found (`man -w`) | 24 (60.0 %) | 45–74 % | 22 (95.7 %) |
| man parses into named sections | 24/24 (100 %) | — | 22/22 |
| structured `--help` option table | 19 (47.5 %) | 33–62 % | 14 (60.9 %) |
| any option source (help ∪ man ∪ completion) | 31 (77.5 %) | 62–88 % | 23 (100 %) |
| two independent option sources | 13 (32.5 %) | 20–48 % | 23 (100 %) |
| all three sources | 0 (0 %) | 0–8.8 % | 12 (52 %) |
| any completion file on disk | 7 (17.5 %) | 9–32 % | 21 (91.3 %) |

*Basis: measured, `data/R12-census.json`.* Completion files are fish 4, zsh 7, bash 4 in the sample
(`/opt/homebrew/share/{fish/vendor_completions.d,zsh/site-functions}`, `/opt/homebrew/etc/bash_completion.d`);
one man page in four is mdoc (10) and the rest man(7) (14) — a different mix from the round-7 annex's
page-based sample (130 mdoc / 139 man(7)), because binaries and pages weight the long tail differently.

### 5.2 `Q12.b` — what `--help` yields, by shape

Sample formats (mutually exclusive): GNU/argparse-style table 15, subcommand-list 4, usage-only 14,
no usable output 4, environment error text 2, timeout 1. Total option entries 537 across 19 tools,
**527 with a description (98.1 %), 10 bare** (`pod2html` 7, `lychee` 2, `p11tool` 1); median options
per table 20, max 98 (`cc` = clang, 142 KB of help).

Three shapes need a rule of their own, and all three occur in the exit-criterion set:

- **usage-only** (14/40; and `git`, `ssh`, `grep`, `sed`, `find`, `ls` in the baseline): the flags exist
  only inside the bracketed synopsis (`usage: git [-v | --version] [-C <path>] …`). comptab (2026)
  and my classifier both mine this block; without it 6 of these 14 tools have no option names at all.
- **subcommand-list** (4/40; `gh`, `docker`, `just`, `zoxide` in the baseline): top-level `--help`
  gives commands, not their flags. `gh --help` yields 2 options (the help/version pair) while its
  `CORE COMMANDS` table has 12 rows; `docker.1` documents no flags in a tag-list (see 5.3). Recursion
  (`<cmd> <sub> --help`) is mandatory and multiplies probes.
- **no option table by design**: `brew --help` is a seven-line usage summary ("Example usage: …")
  and `git --help` is a command list; both cards must come from man (`brew.1`: 761 option items;
  `git.1`: 25) plus completions.

### 5.3 `Q12.c` — man-page layouts: six, not two

`mandoc -T tree` parses 24/24 sample pages, but `mandoc -T markdown` **fails on every man(7) page on
this Darwin build** (`BADARG: -Tmarkdown unsupported for man(7) input`, exit 5): 10/10 mdoc pages
render, 0/14 man(7) pages render. That extends annex V146: the failure is markup-specific, not a GNU
vs BSD difference. A structural `-T tree` read is therefore the portable path (or `libmandoc` FFI).

Option items are carried in six macro layouts (items found / tools):

| Layout | Where flag + description live | Sample | Baseline |
|---|---|---|---|
| `It Fl` (mdoc) | `It` head macro + body | 61 items | 252 (`tar`, `ls`, `ssh`, `grep`, `sed`, `find`) |
| `TP` (man-pages) | bold flag text in head, prose in body | 192 | 1,258 (`rg`, `fzf`, `brew`, `eza`, `dust`, `just`) |
| `IP` (curl, clap_mangen) | flag text in `IP` head | 48 | 269 (`curl` 259, `bat` 10) |
| `HP` + sibling `IP` (clap_mangen) | flag in `HP` head, prose in the *next* `IP` | 0 detected as HP | — (absorbed in `IP` count) |
| bare text + `RS` (asciidoc) | flag line then `RS` block | 1 | 36 (`git` 25, `fd`, `fzf`, `curl`) |
| `PP` (asciidoc, no head/body) | flag text inside `PP` body | not counted | `docker` → 0 items |

Sample: 305 items across 17 tools, 305 with description. Baseline: 1,829 items across 20 tools, 1,728
with description (94.5 %). Pages with **zero** option items: sample 7 (`hash`, `lpc`, `mesg`,
`pod2html`, `priclass.d`, `rwbypid.d`, `system-override` — genuinely no option list, or a script);
baseline 2 (`awk`: options are prose in DESCRIPTION; `docker`: `PP` blocks). `man`-only flag tables
therefore cover 8 of the 14 usage-only sample tools, and 7 of the 8 "no structured help" baseline
tools (`grep` 51, `ssh` 53, `ls` 46, `sed` 11, `find` 10, `brew` 761, `trash` 3) — man is the
fallback that makes `git`/`brew`/`grep`/`ls` cards possible at all.

### 5.4 `Q12.d` — achievable field accuracy, and what "95 %" can mean

Measured on the baseline (23 tools) with the union of three sources as the reference set (1,324 long
flags): help alone covers 560 (42.3 %), man 1,165 (88.0 %), fish completion 381 (28.8 %); help∪man
1,250 (**94.4 %**), man∪fish 1,278 (**96.5 %**), help∪fish 643 (48.6 %). 681 flags (51 %) appear only
in the man page (`git` 23, `brew` 380, `curl` 247), 46 only in help, 74 only in fish completions.

The most error-prone field is arity (`takes_value`): on 298 shared long flags across 11 tools,
`--help` and the fish `-r/-x` marker disagree on **13 → 95.6 % agreement (CI 92.7–97.4)**; `rg` alone
contributes 4 (`--before-context`, `--colors`, `--type`, `--type-add`). Descriptions: 98.1 % of help
entries, 94.5 % of man items. Two parse hazards measured: a trailing period leaks into flag names
(`--binary.` in `rg` help, footnote style) and rg's negated family (`--no-*`, 41 of the 74 fish-only
flags) is documented only by a prose sentence ("many options can be turned on and off … not listed
explicitly") — **negation families are derived flags, not listed flags**.

Modeled reading of "95 % field accuracy" (inputs labelled: the figures above, n=40 and n=23):

1. *Corpus-level field accuracy*: help+man already gives 94.4 % of option names and 95.6 % arity;
   adding completions or a fixture moves name coverage to ≥96.5 %. So a **merged-source card clears a
   95 % bar only with completions or a fixture**, not with help+man alone (94.4 % is a ceiling set by
   fish-only flags).
2. *Verifiability*: a field is only provably ≥95 % if a second source corroborates it — 13/40 (32.5 %)
   of the raw pool, 23/23 of the baseline.
3. *Per-tool "everything right"* (mandible's bar): a published audit of a tuned parser reports 61 %
   (27/44) on unseen PATH tools after two years of layout work — 95 % per tool is a fixture-corpus
   property, not an auto-build property.

### 5.5 `Q12.e` — failure taxonomy with counts (sample n=40, hand-classified)

| # | Failure class | Count | Tools (examples) | Recoverable by |
|---|---|---|---|---|
| F1 | no usable `--help` (disabled, root-gated, env error, timeout) | 7 (17.5 %) | `lpc`, `mib2c`, `postsuper`, `pp5.34`, `hash`, `kubectl.lima`, `xcdebug` | man (3 of 7 have items), nothing (4) |
| F2 | usage-only synopsis, flags unnamed in prose | 14 (35.0 %) | `comm`, `ippfind`, `whatis`, `time`, `mesg`, `qemu-system-tricore`, … | man (8), nothing (6) |
| F3 | subcommands only at top level (recursion needed) | 4 (10.0 %) | `atuin`, `carapace`, `cf`, `chezmoi` (+ `gh`, `docker`, `just`, `zoxide`) | `<cmd> <sub> --help` |
| F4 | layout gap in the help parser (flags at column 0: `qemu --help`) | 1 | `qemu-system-tricore` (30 KB of help, 0 parsed) | indent-tolerant grammar |
| F5 | man layout family not covered (of 6) | 3 pages | `docker` (`PP`), `awk` (no OPTIONS section), `hash` (script) | layout addition / no source |
| F6 | hidden or derived flags absent from help | 74 flags / 16 tools | `rg` `--no-*` (41), `bat` 13, `fd` 10, `zoxide` 10 | completions, usage specs |
| F7 | flag ambiguity: aliases, negation, aliases on subcommands (not counted here; defined by prior art) | — | `-x`/`--long`, `--no-` forms, `Web Search` alias rows | carapace/usage specs; §8.6 |
| F8 | platform divergence: T0 BSD tools usage-only (11/23 T0 tools), GNU completions on BSD tools | 11 | `comm`, `ls`, `sed`, `find`, `ssh-keyscan` | per-toolchain cards (`§11.1`) |
| F9 | no completion file (sample 33/40) | 33 (82.5 %) | most of the tail | man / help |
| F10 | probe hazards: always-timeout (2/40) + cold-start flaky (3 tools in earlier runs), denylisted 41/1,988 | 2 (5 %) | `postsuper` (needs root), `xcdebug`; `cf`, `chezmoi`, `enum_options` on first run | killpg + retry-once policy |
| F11 | duplicate/variant binaries inflating the card count | 6 of 40 | 4 × `curl_chrome*`/`curl_safari*` (one driver), 2 × munin `.d` plugins | dedupe by (help hash, man, version) |

*Basis: measured, `R12-census.json` (`fmt`, `man.layouts`, `crosscheck_*`) + hand classification.*
Counts do not sum to 40 because tools carry several classes; F1–F3 partition the sample exactly
(7 + 14 + 4 + 15 structured = 40).

### 5.6 `Q12.f` — probe safety inside the C87-10 envelope

The envelope was implemented literally and held: `sandbox-exec` with `(allow default)(deny network*)`
gave `curl` a resolver failure (rc 6) while `rg --help` worked; minimal env (`PATH=/usr/bin:/bin`,
`HOME=/nonexistent`, `LC_ALL=C`, `TERM=dumb`), `stdin=/dev/null`, empty cwd, 500 ms wall, process-group
kill on expiry. Measured: 2/40 tools never answer within 500 ms (`postsuper` prints a root-only fatal
line then blocks; `xcdebug` is silent); 3 more (`cf`, `chezmoi`, `enum_options`) timed out only on
cold-cache first runs and answered in 0.5–5 s after — 4 repetitions (160 invocations) gave 0 flaky,
p50 17 ms, p90 38 ms, max 199 ms. Precedents: `sandbox-exec` + RLIMIT + `sandbox-exec` trace is what
safer-exec does on macOS, with the documented limit that **Seatbelt filters egress by port, not by
host** (THREAT-MODEL.md, read 2026-12-22); gtfo-probe (0.1.0) shows why flags matter: `git log
--output=FILE`, `sort --compress-program=PROG`, `find -exec` turn "read-only" approvals into writers;
and the `memo note --help` incident (blog, 2026-11-05) shows a `--help` call that **wrote** to the
user's log — so "help is side-effect free" is an assumption, not a fact. T2 binaries were never
executed by design; their cards come from man/completions/seeds only.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| P1 | Pool census | `os.scandir` × 6 dirs, `realpath` dedupe | 2,146 names → 1,988 unique; 41 denylisted | usable corpus frame | `R12-census.json.pool` |
| P2 | Man probe | `man -w` (4 s cap) → `mandoc -T tree`/`-T markdown` | 24/40 found, 24/24 parse; markdown fails on 14/14 man(7) | `-T tree` is the path; drop markdown | `…sample[].man` |
| P3 | Help probe | sandbox-exec no-net, 500 ms, empty env/cwd | 19/40 option tables; 537 entries, 98.1 % described | works; grammar needs 3 extra rules | `R12-census-help/*.txt` |
| P4 | Completion probe | file lookup in 4 fish / 3 zsh / 4 bash dirs | 7/40 sample, 21/23 baseline | completion-first on the baseline, rare on the tail | `…completions` |
| P5 | Cross-source accuracy | set comparison help × man × fish; arity agreement | 95.6 % arity agreement; coverage table 5.4 | corroboration gate = 33 % of raw pool | `crosscheck_*` |
| P6 | Stability re-run | 4 × 40 probes, same envelope | 2 always-timeout, 0 flaky; p90 38 ms | 500 ms cap is ~13× p90; keep retry-once off at index time | `R12-census.json.repeat` |

## 7. Observations

- **The seed is not installed.** Only 10 of the 17 §11.1 baseline tools exist on this host (`yq`,
  `sd`, `delta`, `btm`, `procs`, `hyperfine`, `tealdeer` absent); a fixture corpus built here must
  either `ensure` them or carry recorded bytes.
- **`systemctl` is absent on macOS.** The 20-15 exit criterion names it; the fixture must come from a
  Linux probe (docker/nix) or recorded `systemctl --help` + `systemctl(1)` bytes.
- **`--help` is being deprecated as an interface**: UAPI.18 (draft, 2026-12-14), click-extra
  `--help-format json` (2026-12-19) and cmdhelp (2026) all standardise a JSON surface; if any land,
  tier-1 extraction for new tools becomes a JSON read. Measured: of the 62 captured `--help` texts,
  two mention a machine-readable convention (`carapace --schema` = "json schema for spec files";
  `dust -o, --output-format <FORMAT>`) and neither is an introspection schema.
- **Completions are richer than help for negated flags** (74 fish-only flags), and fish is the only
  completion format that carries arity explicitly (`-r`/`-x`) — this is what makes the arity
  cross-check possible at all; zsh carries it in `_arguments` spec strings (needs a grammar), bash
  mostly computes at runtime (spellings only, as mandible-extract concludes).
- **The tail dominates the count**: 4 curl-impersonate drivers, 2 munin `.d` plugins, 1 Perl packager
  stub and 2 CUPS tools make 9 of 40; a card per binary would over-count the corpus by ~10–15 %.
- **The published tuned state of the art is 61 %, not 95 %** (mandible, 2026, per-tool "all flags
  right"), which is the strongest argument for the fixture corpus rather than a corpus sweep.

## 8. Suggestions

1. **S1 — Ship a 50-card seed, not a sweep** (days). Freeze the seed list: 17 baseline-layer tools +
   16 system-layer + 4 package-layer (`brew`, `apt`, `nix`, `systemctl`) + `git` + 11 capability
   providers (§11.3) = ≈50 cards across four toolchain ids; generate the rest on demand (§11.5).
   Implies: 20-15 deliverable list narrowed; `codex-ground` exit = seed cards pass fixtures.
2. **S2 — Make man the primary flag source for usage-only and subcommand-shaped tools** (days).
   `--help` yields a table for only 61 % of the baseline; man yields items for 87 %. Implies: §11.4
   "the flags come from `--help` and completions" reworded to "man OPTIONS items, `--help` tables and
   completions, merged".
3. **S3 — Parse man through `-T tree` / `libmandoc`, never `-T markdown`** (days). Markdown is
   refused for man(7) on Darwin; six macro layouts must be handled (`It`, `TP`, `IP`, `HP+IP`,
   text+`RS`, `PP`). Implies: §11.4 probe narrative; new fixture cases per layout.
4. **S4 — Adopt a two-source corroboration rule as the "documented" gate for option sets and arity**
   (days). Single-source cards stay `documented` with `confidence: single`, are never the sole basis
   for a destructive argv (§11.4 already says this for `inferred`; extend to single-source arity).
   Implies: §11.4 provenance table; §27.5 arity trust.
5. **S5 — Keep the 500 ms cap, add killpg and a one-shot retry on a cold cache; keep the denylist at
   ≥41 names** (hours). 2/40 tools never return; 3/40 need warm-up. Implies: §11.4 sandbox clause
   (kill semantics, retry policy); denylist shipped as data.
6. **S6 — Dedupe cards by `(help hash, man path+mtime, version)` and collapse `--no-*` families into
   one option with `negatable: true`** (days). 6/40 sample entries are variants; 74 fish-only flags
   are negations. Implies: toolcard schema field `negatable`; card identity rule.
7. **S7 — Record a fixture corpus for `brew`, `rg`, `git`, `systemctl` (and `awk`, `docker`)** (days).
   Two of the four have no `--help` option table; `systemctl` is absent on macOS. Implies: 20-15 exit
   criterion restated in terms of fixture bytes; R-IMPL-11 supplies the Linux side.

## 9. Summary

- 1,988 unique executables on this host; 41 denylisted; sample of 40 seeded and reproducible.
- Availability: man 60 %, structured `--help` 47.5 %, completions 17.5 % in the raw pool; 95.7 % /
  60.9 % / 91.3 % on the curated baseline.
- Any option source: 77.5 % (CI 62–88 %) raw, 100 % baseline. Two sources (corroborable at a 95 % bar):
  32.5 % (CI 20–48 %) raw, 100 % baseline → ≈646 of 1,988 auto-buildable with evidence.
- Measured field agreement: arity 95.6 % (285/298; CI 92.7–97.4); descriptions 98.1 % help, 94.5 % man;
  option-name coverage help∪man 94.4 % of the three-source union, man∪fish 96.5 %.
- Six man layouts; `mandoc -T markdown` refused on man(7); `-T tree` parses 24/24.
- Failure taxonomy: 11 classes; the dominant ones are usage-only help (35 %) and absent help (17.5 %).
- `brew --help`/`git --help` carry no option table; `systemctl` is absent on macOS — the seed and the
  fixture corpus are the real deliverable of 20-15.

## 10. Conclusion

Position: build the grounding layer **fixture-first, auto-build second**. At a 95 % field-accuracy bar
the host's raw corpus yields a third of tools with corroborating evidence (13/40) and three quarters
with one source; the curated seed yields all 23 with two or three. Confidence: high on counts, layouts
and the single-source/two-source split (all measured here); moderate on the 32.5 % figure (n=40,
CI 20–48 %); low on absolute field accuracy, because no gold-standard card corpus exists — mandible's
61 % is the only published audit of comparable strictness and it measures a tuned parser, not a
merged one. What would change the position: (a) a machine-readable surface (UAPI.18 or
`--help-format json`) shipping in installed tools would lift the single-source ceiling without
fixtures; (b) a ≥95 % three-source union measurement on a hand-audited 100-tool corpus (mandible's
method applied to a merged pipeline) would let the bar be claimed per field; (c) a Linux sample would
test whether the 11/15 "BSD tools are usage-only" finding transfers.

## 11. Sources

Primary (spec, source code, docs, papers, audits; accessed 2026-12-22 unless noted):
mandible `docs/accuracy.md` and README (AS-FOSS, 2026 — 61 %, 2,299-tool queue, Wilson method);
UAPI.18 CLI-Introspection draft v0.0 (modified 2026-12-14); Caruca, arXiv 2510.14279 (2025-10-16,
99.7 % syntax accuracy); click-extra "Machine-readable help" (2026-12-19); CLI Spec v0.2 (frozen
2026-08-13); explainshell README + DeepWiki LLM-extraction/eval pages (2026-10-27); h2o (yamaton)
README; d2o (MuntasirSZN); comptab README; mandible-extract `help_text/mod.rs` and
`completion_script/mod.rs` (docs.rs); callpact scanner `completion.rs`; carapace-bin spec/scrape and
spec API; nushell `generate completions`; `man mandoc`, `man-pages(7)`; gtfo-probe README (0.1.0);
safer-exec THREAT-MODEL.md; blog.cani.ne.jp "How Do You Ask a CLI for Help?" (2026-11-05).
Host measurements: `data/R12-census.json`, generator/classifier `data/R12-census.py`.

Secondary / snippet-only (UNVERIFIED detail): CarpetFuzz (USENIX Sec 2023), DASE thesis (Waterloo
2019), Raconteur (NDSS 2025), CLIFuzzer (FSE 2022), arXiv 2611.29546; mandible-extract/CLInspector/
clisurface/livery `toolhelp` implementations; Stack Overflow and GitHub issue threads on
mutually-exclusive groups and hidden flags; firecrawl's A1 link set (discarded).

## 12. Proposed change list

| Target | Change |
|---|---|
| roadmap §5 `20-15` exit | state the fixture corpus as `brew`, `rg`, `git`, `systemctl` + `awk`/`docker` layout cases; note `systemctl` needs a Linux-recorded fixture |
| roadmap §5 `20-15` deliverables | add "seed corpus of ≈50 cards (list in 20-R12 §8 S1)"; add "negation families" to the toolcard schema |
| spec §11.4 | flags come from man OPTIONS items + `--help` tables + completions, merged; single-source cards carry `confidence: single`; man parsed via `-T tree`/`libmandoc`, not `-T markdown` |
| spec §11.4 sandbox clause | add process-group kill, retry-once-on-cold-cache, denylist as data (≥41 names), 500 ms justified by p90 38 ms |
| spec §8.6 / §27.5 | `negatable: true` and a two-source rule for arity before an argv is synthesised |
| register | new V-rows: man(7) `-T markdown` BADARG on Darwin mandoc (14/14); six man option layouts; `--help` option table on 19/40 host binaries; `brew`/`git` `--help` carry no option table; two-source corroboration on 13/40; arity cross-source agreement 95.6 % |
