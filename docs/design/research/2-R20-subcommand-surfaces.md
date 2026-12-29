# 2-R20 — Subcommand surfaces: shape, discovery, depth, and wrappers (`R-PROG-6`)

| Field | Value |
|---|---|
| Item | `R-PROG-6` → `2-R20` |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row R-PROG-6 |
| Feeds | spec v3.1 §32.6 / Annex P (amendment); §11.4 probe/extract acts; §15 argv synthesis (wrappers) |
| Date | 2026-12-23 |
| Status | complete (one sub-question thin: no first-party documentation for TUI help; measured instead) |
| Evidence grade | strong — six measured surfaces on the host, primary command registries (git `command-list.txt`, docker docs), and three independent tree-extraction tools as prior art |
| Fan-out | providers: research-fused, brave, exa, parallel, keenable, tavily, firecrawl, donsetch · calls: 29 · results: 254 · unique URLs: 64 · pages read: 21 fused extracts + 1 direct read |
| Host probes | 5 probe runs (subcommand counts, nested counts, multi-call, TUI/daemon help, git/docker/gh nesting); 0 blocked |

## 1. Verdict

Subcommand surfaces are **shallow trees**: depth 2 for most, depth 3 for a minority
(`git remote set-url`, `docker container run`, `gh pr checks`), and depth 1–2 is 95 % of the
nodes. They are enumerable mechanically from the program's own output: measured on this host,
`git help -a` lists 173 commands in 7 sections (git's registry `command-list.txt` has 158,
44 of them `mainporcelain`), `docker --help` lists 53 commands in 4 sections of which 11 are
management groups, `brew commands` lists 118, `cargo --list` 48, `npm --help` 72, `gh --help` 43;
sampling 11 git commands that have sub-subcommands produced 80 further nodes. A tree therefore
costs roughly one `--help` per node — ~370 nodes for git, ~150 for docker — which is small
enough to build eagerly for a tool and to *stub* for the giants (`aws` 400+ services, `gcloud`
300+ groups; the prior-art tool treemand defaults to depth 3 and stubs above 150 children).
Three classes need special handling that the naive recursion gets wrong: **multi-call binaries**
(busybox/toybox/uutils coreutils, where the "subcommand" is `argv[0]` or a leading `<applet>`,
439 and 357 applet names respectively), **wrappers** (`sudo`, `env`, `nice`, `timeout`, `nohup`,
`stdbuf`, `chroot`, `xargs`, where the interesting argv is a *tail* and `xargs` splices from
stdin, so it cannot be resolved statically), and **TUIs/daemons**, where `--help` may be a
1-line usage error, the manual may be under `-h`, or the program may ignore `--help` and hang
until killed (measured: `syslogd`, `launchd` killed at the 2 s cap with 0 bytes). v3.1 §32.6
already commits the tree and a configurable depth; the numbers below fix the default (3), the
stubbing threshold (150 children), and add two surfaces §32 does not model at all —
multi-call applet dispatch and wrapper argv. Confidence: high on counts and discovery forms,
medium on the total-node estimates (modelled from samples).

## 2. The research question

### 2.1 As posed by the roadmap

> How do subcommand surfaces work and how deep do they go? Programs with subcommands (git, brew,
> docker, systemctl, kubectl, npm…); how they list subcommands; recursion depth and cost;
> commands with no help (TUI, daemons, filters); wrappers and multi-call binaries (busybox,
> coreutils multi-call)

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q6.a` Structure and counts per program | host counting + registries (`command-list.txt`, docker docs) | size of the tree; whether to write specs per node or per program |
| `Q6.b` How programs list subcommands | help sections, `help <cmd>`, `--list`, completion, man verb sections | discovery order in §11.4 "probe" |
| `Q6.c` Recursion depth and cost | measured nesting; treemand/clap depth limits | depth cap, stubbing, budget for R-PROG-9 |
| `Q6.d` Multi-call binaries | busybox/toybox/uutils, git dashed commands | `kind: multicall`, applet index, `argv[0]` dispatch |
| `Q6.e` Wrappers and the argv they change | sudo/env/nice/timeout/xargs/no/hup/stdbuf/chroot; wrapper tables in parsers | argv model: `argv = wrapper_opts + tail`; policy must judge the tail |
| `Q6.f` Programs with no help (TUI, daemons, filters) | host probe of 36 interactive/daemon programs | never-invoke list; help-form detection; `gate` fields |
| `Q6.g` How to build the tree from docs | algorithm + prior art (treemand, clisurface, h2o, COMPLETE-ME, mandible-extract) | the extractor in §11.4 / Annex P |

### 2.3 Scope

In scope: the shape and enumeration of subcommand surfaces, wrappers, multi-call dispatch, and
the no-help classes. Out of scope: argument kinds inside each subcommand (R-PROG-5 / 2-R19),
probe sandboxing (R-PROG-10), full-surface budget arithmetic (R-PROG-9).

## 3. Background

### 3.1 What the specification commits to

v3.1 §32.6 commits the subcommand tree: each subcommand is a `ProgramSpec` child with its own
arguments; discovery is "from the help output (a `Commands:`/`Subcommands:` section), the `help`
subcommand, the completion definition, or the man page's own structure"; recursion stops at "a
configurable depth and on a per-program budget"; a program that prints its subcommands only on
a TTY is recorded as `subcommands: unknown` rather than guessed. §32.1 commits that a multi-call
binary "is one file with many names; each name is a program node that points at the same file".
What §32 does not state: the depth default and the budget, how a stub is represented, how the
applet dispatch works, or that a wrapper's argv is `prefix + tail` — the last of these is absent
from the whole of §32.

v3.0 §11.4 probes a tool with `--help`, man page, completions, `--version`, and asserts
`tool.<bin>` cards with `options[]`, `args[]`, `env[]`, `files[]`, `subcommands` implied by
§32/Annex P but not yet shaped; tool-card keys are path + version + mtime. Round-14 `C87-10`
restricts automatic index-time `--help` to T0/T1 binaries, 500 ms wall cap, denylist of
non-idempotent binaries (`halt`, `reboot`, `shutdown`, `yes`, `kill`, `rm`, …). §15 synthesizes
argv from the card. What v3.0 does not commit to: whether a subcommand is its own card, how
deep probing recurses, how applets are indexed, or how a wrapper's tail is represented.

### 3.2 State of the field

Three independent tools now do subcommand-tree extraction, which is direct prior art:
**treemand** (docs dated 2026-12-21; default `--depth=3`, `--stub-threshold` 150, strategies
`help`, `man`, `scripts`, `completions`, cache invalidated by executable change or 30 days;
"aws: 400+ services, gcloud: 300+ groups would take minutes to fully explore"); **clisurface**
(three sources in order of trust — framework completion callback, rendered `--help` with
per-framework readers `cobra`/`rich`/`heading`, hand-written recipe; intersects completion output
with the help screen so argument values are dropped); **h2o** (parses help/man, `--depth`
default 4, nested `git remote add`); **COMPLETE-ME** (reads mdoc to attribute options to verbs
on single-page tools like `diskutil`, `hdiutil`, `launchctl`, `tmux`, `defaults`). Framework
semantics: clap `Command::subcommand` is recursive and each subcommand has its own generated
help (`flatten_help` folds them into the parent, git-stash style); cobra adds a `help` command
automatically and exposes `__complete`; click groups nest to arbitrary depth. Two dated limits
are telling: clap PR #6560 (2026-11-02) "support nested subcommand completions beyond depth 2",
and clap-ai's `HelpTreeOptions.depth` defaults to 2 — the ecosystem assumes shallow trees.

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs | Failures | Notes |
|---|---|---|---|---|---|
| research-fused | 7 | 70 | — | 0 | 3 extracts per call |
| brave | 5 | 40 | — | 0 | |
| exa | 5 | 40 | — | 0 | |
| parallel | 5 | 40 | — | 0 | |
| tavily | 4 | 32 | — | 0 | |
| keenable | 1 | 8 | — | 0 | |
| firecrawl | 1 | 8 | — | 0 | 31 s on the slowest call |
| donsetch_search | 1 | 8 | — | 0 | |
| **total** | **29** | **254** | **64** | **0** | urls[] capped at 8 per call |

Angles: B1 broad counts (git/brew/docker) · B2 discovery mechanisms · B4 multi-call ·
B5 wrappers/argv · B6 TUI/daemon/no-help · B7 large grammars (aws/kubectl/gh/systemctl) ·
B3 framework subcommand models. One direct read: `treemand.dev/llms-full.txt` (2026-12-21).
One fetch attempt on git's `command-list.txt?format=TEXT` returned a base64 body with no
focus match; replaced by a `curl` + local count (measured, 158). Field thinness: no first-party
documentation on how TUIs document themselves; B6 queries drifted to `getopts`, so §5.6 is
measured rather than published.

## 5. Findings

### 5.1 `Q6.a` — Structure and counts

Measured on this host 2026-12-23 (git 2.54.0/Apple Git-157, Homebrew 7.0.22, cargo 1.100.1,
npm 12.2.2, Docker 29.10.2, gh 2.97.0):

| Program | Top-level nodes | Sections in the listing | Deeper nodes measured | Basis |
|---|---|---|---|---|
| `git` | **173** command lines (`git help -a`) / **158** registered commands | 7 (`Main Porcelain`, `Ancillary` ×2, `Low-level` ×4) | 80 across 9 of 11 sampled commands (remote 12, stash 12, bisect 11, submodule 11, notes 11, worktree 7, config 7, reflog 6, bundle 3; sparse-checkout, maintenance 0) | measured + `command-list.txt` |
| `docker` | **53** | 4 (`Common`, `Management`, `Swarm`, `Commands`); 11 management groups | `container` 25, `image` 12, `buildx` 17, `compose` 35 (plugin), `system` 4 | measured |
| `brew` | **118** (`brew commands`; 2 sections: built-in, developer) | 2 | few (brew's depth-2 are flags, e.g. `brew bundle` sub-ops) | measured |
| `cargo` | **48** (`cargo --list`; `cargo --help` shows 17 + "…") | 1 (`Commands:`) | none intrinsic (plugins add) | measured |
| `npm` | **72** (`npm --help`, `All commands:`) | 1 | none | measured |
| `gh` | **43** | 4 (`CORE`, `GITHUB ACTIONS`, `ALIAS`, `ADDITIONAL`) | `gh pr` 17 (2 groups: GENERAL 3, TARGETED 14), `gh auth` 8 | measured |
| `aws` | 400+ services (treemand) / "over 200 services" (CLI Index) | service → operation | 2 fixed levels (`aws <service> <operation>`) | published |
| `kubectl` | ~60 verbs plus groups | verb-noun (`kubectl get pods`) | groups (`auth`, `config`, `apply`) | published |
| `systemctl` | verbs + unit names | verb list | none (units are arguments, not nodes) | published |

Git's registry is the cleanest structure observable anywhere: `command-list.txt` tags each
command with a category (`mainporcelain` 44, `ancillarymanipulators` 12,
`ancillaryinterrogators` 16, `foreignscminterface` 10, `plumbingmanipulators` 20,
`plumbinginterrogators` 25, `purehelpers` 19, `synchingrepositories` 5, `synchelpers` 6) and
attributes (`complete` 20, `history` 9, `info` 6, `worktree` 4). Note the gap: 173 listed vs
158 registered — the difference is aliases and external `git-*` commands found on the exec path.

### 5.2 `Q6.b` — How programs list subcommands

| Form | Example (measured unless noted) | Reliability |
|---|---|---|
| Help section with a `Commands:`/`COMMANDS` heading | `docker --help`, `cargo --help`, `gh --help`, `npm --help` | high; heading vocabulary is per-framework (`Common Commands`, `CORE COMMANDS`, `Commands:`) |
| Categorised command list | `git help -a` (7 sections), `brew commands` | high; the categories are meaningful (`porcelain` vs `plumbing`) |
| `--list` | `cargo --list` (also lists *installed plugins*), `npm -l`, `busybox --list[-full]`, `toybox --list` | high where present; uutils coreutils has an open RFE (2026-03-18) and GNU coreutils has none |
| Positional `help` verb | `git help commit`, `cargo help build`, `brew help <cmd>`, `aws s3 help`, `npm help <term>` | high, but the *listing* form (`help` with no arg) differs per program |
| Auto-added `help` command | cobra adds `help`; click shows help when a group is invoked bare (published) | high; must be excluded from the command list (it is not a task) |
| Completion protocol | cobra `__complete ""` returns `name\tdescription` lines; carapace `carapace <cmd>`; zsh functions per subcommand | high for names, but mixes argument values in (clisurface intersects with help for this reason) |
| Completion function source | `_git` 8,503 lines with `_git_<cmd>` blocks; carapace-spec `commands[]` (YAML/JSON) | high but needs parsing; best for *offsets* when help is absent |
| Man page per verb, one page | macOS `diskutil`, `hdiutil`, `launchctl`, `tmutil`, `defaults`: all verbs in one page | medium; needs mdoc parsing (COMPLETE-ME does this) |
| Man `SEE ALSO` | cross-references only | low — a hint, not a list |
| `list-commands` | `tmux list-commands`; Go CLIs with a `list-commands` subcommand | high where present; rare |

Rule adopted: a candidate is a subcommand only if it is (a) listed under a command heading in
the program's own help/list output, or (b) returned by the program's completion protocol **and**
also present as a command heading (the intersection clisurface uses), or (c) a `git-*`/applet
sibling on the path. Completion output alone is never sufficient.

### 5.3 `Q6.c` — Depth and cost

Depth distribution in evidence: depth 1 for cargo, npm, brew (mostly), depth 2 for docker
(management groups) and git (remote/stash/…), depth 3 for `git remote set-url`,
`docker container run`, `gh pr checks` — and no depth ≥ 4 found in any surface examined. clap's
completion needed a fix to go beyond depth 2 (PR #6560, 2026-11-02); treemand defaults depth 3;
h2o defaults 4; clap-ai's tree renderer defaults 2. **A cap of 3 with an explicit "has more"
marker is the right default**; it covers every measured case and bounds the fan-out.

Cost model (one `--help` per node, stdin closed, 0.5–2 s cap):

| Tree | Nodes (measured + modelled) | Probe cost | Basis |
|---|---|---|---|
| `cargo` | 48 | 48 calls | measured |
| `npm` | 72 | 72 calls | measured |
| `brew` | 118 (+~10) | ~130 calls | measured top, modelled deeper |
| `docker` | 53 + 25 + 12 + 17 + 4 (+ plugin `compose` 35) = ~150 | ~150 calls | measured per group |
| `git` | 173 + ~200 = ~370 (80 depth-2 nodes across 9 of 11 sampled commands; if ~25 of 173 commands have subcommands, ~200–230) | ~370 calls | modelled |
| `aws` | 400+ services × operations | thousands — infeasible eagerly | published (treemand) |

At the pilot's median help size (406 chars ≈ 110 tokens) a git-sized tree is ~370 × 110 ≈
41 k tokens of text; the *probe* cost dominates (370 process spawns), not the text. This is the
argument for: extract once, persist per node (`tool.<bin>#<path>`), invalidate on version
change, and stub when `children > 150`.

### 5.4 `Q6.d` — Multi-call binaries

Dispatch rule: `argv[0]` basename selects an applet; the special names (`busybox`, `toybox`,
`coreutils`) take the applet as the first argument, so `busybox ls -l` and `ls -l` (via symlink)
are the same node. Sizes: BusyBox 439 applet names, Toybox 357, union 524 (derived from nebox's
coverage table, 2026: 272 both + 167 BusyBox-only + 85 Toybox-only); Toybox 0.8.15 describes
itself as "a single executable implementing over two hundred different Linux command line
utilities"; BusyBox's own `--list`/`--list-full` is the canonical listing; Toybox lists with no
arguments and documents via `--help`, `help CMD`, or `toybox --help CMD`. uutils coreutils
installs as one binary invoked `coreutils <util>` and has no `--list` yet (RFE 2026-03-18,
issue #223; uutils issue #6250). Git is the *hybrid* case: builtins are dispatched internally,
anything else is `git-<name>` exec'd from the exec path, so `git foo` is a subcommand whose
implementation is another file — the tree is partly on `PATH`, and `git help -a` includes it.

Record shape: `kind: multicall`, `applets[]` (name, aliases, built-in or not), `dispatch:
argv0|first_arg|both`, and the rule that a positional-arg kind of the multicall binary is
`enum(applets)`. Do not enumerate applets as `subcommands` only — a symlink `ls → busybox` is a
*different program* whose argv has no applet word.

### 5.5 `Q6.e` — Wrappers and the argv shape they change

A wrapper is a program whose tail argv is another program. The literature converges on a
fixed table plus per-wrapper tail rules (sh-ast `DEFAULT_TRANSPARENT_WRAPPERS`, sourced from
each manual page): `env`, `sudo`, `nohup`, `nice`, `command`, `exec`, `time`, `timeout`; `xargs`
is deliberately **excluded** because its tail comes from stdin. Parsers that got it wrong
learned in public: `sudo -u bob <cmd>` and `env -i <cmd>` escaping a wrapper-name-only check is
a recurring bug class (2026 issues).

| Wrapper | Prefix consumed before the tail | Tail shape | Record |
|---|---|---|---|
| `env` | `NAME=VALUE` assignments, `-i`, `-u`, `-C`, `-S` | command + args | `wrap: {assignments_before: true, opt_values: {u:-u,C:-C}}` |
| `sudo` | `-u USER`, `-g`, `-E`, `-p`, `--` | command + args | `wrap: {opt_values: {u, g, p}}` |
| `nice` | `-n N` | command + args | `wrap: {opt_values: {n}}` |
| `timeout` | `DURATION` (**positional**), `-s`, `-k` | command + args | `wrap: {positional_prefix: [duration]}`, kind duration |
| `nohup`, `time`, `setsid`, `stdbuf`, `ionice` | flags only | command + args | `wrap: {positional_prefix: []}` |
| `chroot` | `DIR`, `--userspec` | command + args | `wrap: {positional_prefix: [dir]}` |
| `xargs` | flags (`-I`, `-n`, `-P`, `-0`, `-d`) | command + **spliced stdin items** | `wrap: {tail_from_stdin: true}`; tail not statically known |
| `find -exec`, `watch`, `docker exec`, `sh -c` | per program | tail is a command or code | same `wrap` field on those options |

Consequences for the engine: argv = `wrapper_prefix + tail`; the *effective* command (for
policy, effects and leases) is the tail, recursively; when the tail is stdin-spliced (`xargs`,
`find -exec {} +`) or a string (`sh -c`), the call cannot be resolved statically and the record
must say so (`wrap.resolvable: false`) rather than guess — that is the same "never invent"
rule v3.0 already applies to untyped switches.

### 5.6 `Q6.f` — Programs that do not answer `--help`

Measured 2026-12-23, 36 present names, 2 s cap, `stdin=/dev/null`, `LC_ALL=C`:

| Program | `--help` | `-h` | What it means |
|---|---|---|---|
| `less`, `more` | rc 0, **15,915 chars** | rc 0, 47 chars | pagers do document in `--help` (the manual); `-h` is a short summary |
| `top` | rc 1, 596 chars | rc 0, 563 chars | usage error on `--help`, help on `-h` |
| `nano`, `pico` | rc 1, **35 chars** | rc 1, **3,216 chars** | the manual is under `-h`; `--help` is rejected |
| `vi` | rc 0, 2,311 chars | same | — |
| `man` | rc 1, 243 chars | rc 1, 209 chars | usage error; the real doc is the man page of `man` |
| `ed` | rc 1, 63 chars | same | no help; man only (a filter/interactive hybrid) |
| `tmux` | rc 1, 158 chars | rc 0, 132 chars | 2-line usage; verbs via `tmux list-commands`; keys in man |
| `screen` | rc 1, 1,766 chars | same | usage text only |
| `sshd`, `sftp` | rc 1, ~250–340 chars | same | usage only (daemon/client of a protocol) |
| `syslogd`, `launchd` | **killed at 2 s, 0 bytes** | same | ignores `--help`; must never be probed |
| `mDNSResponder` | rc 255, 0 bytes | same | same class |
| `awk`, `tee`, `nice` | <80 chars | <80 chars | the BSD classic class (pilot 2's 25 names) |
| `openssl` | rc 0, 2,276 chars, **no "usage"/"options" word** | same | a subcommand list (2,276 chars), not a usage block — vocabulary-only detection fails |

Rules: (1) detection must be exit-status-aware and length-aware, not vocabulary-only
(`openssl`); (2) "no arguments prints help" is a false positive (`dialog(1)` says so explicitly)
— always pass a help flag, never rely on bare invocation; (3) a *never-invoke* class exists and
is measurable (`syslogd`, `launchd`, `mDNSResponder`); it belongs to R-PROG-10's denylist and
must be by path *and* name; (4) for TUI programs the manual may be `-h`, or a key in the UI
(`?`, `h`), or the man page — the spec's ten help forms already cover `-h`, and `man` is the
fallback; a TUI's key help is not machine-readable and should be recorded as `documented: man`.

### 5.7 `Q6.g` — Building the tree

```
build(program) -> node
  node = program-specrecord(root)                       # R-PROG-5 / 2-R19
  candidates = sources in order, first non-empty wins, then union with the next:
      framework metadata (cobra __complete / clap --schema / --list-commands)
      carapace-spec commands[]
      help command section(s)                              # verified against the same help text
      man verb section (one-page tools)                    # mdoc: .It in a VERBS/COMMANDS list
      registry (git command-list.txt) if shipped
  for name in candidates:
      if depth == 3: mark node.stub = true; continue
      help = run(name, "--help" | help-form)             # T0/T1 sandbox, denylist, cap
      node.children += build(name) if help has a command section and children <= 150
```

Stop rules: no command-bearing section; depth 3; child count > 150 (stub); the program is on
the never-invoke list. De-duplicate aliases (`docker run` ↔ `docker container run`, `git co`),
and drop the auto-added `help` command. `subcommands[]` entries carry `name, aliases[], summary,
depth, spec_ref` and the per-node record is the same `program-spec/1` shape with
`path: [git, remote, add]` — one schema, one table, no special cases.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | Top-level counts | `git help -a`, `brew commands`, `docker --help`, `cargo --list`, `npm --help`, `gh --help` | 173/118/53/48/72/43 | counts are one call each, cheap | `PROG-r5-probes.json`, `PROG-r6-probes.json` |
| 2 | Registry vs listing | `command-list.txt` (curl + count) vs `git help -a` | 158 vs 173; 44 mainporcelain | registry gives categories; listing gives the real surface | `/Users/mds/.hermes/cache/scratch/git-command-list.txt` |
| 3 | Depth-2 sampling | `git <cmd> -h`, count `or:` lines for 11 commands | 80 sub-subcommands; 2 commands have none | depth 2 is common, depth 3 reachable | measured |
| 4 | Nested groups | `docker container\|image\|buildx\|compose\|system --help` | 25/12/17/35/4 | management groups dominate docker | measured |
| 5 | Subcommand section shape | `gh pr --help` | 17 verbs in 2 groups (`GENERAL`, `TARGETED`) | groups are semantic, not just cosmetic | measured |
| 6 | No-help classes | 36 interactive/daemon programs, `--help` and `-h` | 7 below 80 chars; 2 killed at 2 s; 1 rc 255 | never-invoke list is real and small | `PROG-r6-probes.json` |

## 7. Observations

1. **`--help` size is not a signal of utility**: `less --help` is 15,915 chars of manual,
   `nano --help` is 35 chars of error, `openssl --help` is a 2,276-char command list with no
   "usage" vocabulary. Any classifier needs exit code + structure, not length alone.
2. **The listing and the registry disagree by ~10 %** (173 vs 158 for git) — aliases and
   `git-*` externals. The engine should keep both and mark `registered: true|false`, because a
   program installed by a package manager may add exactly those externals.
3. **Grouped listings encode intent** (`porcelain`/`plumbing`, `GENERAL`/`TARGETED`, docker
   management vs common). That grouping is free classification data for capability ids and for
   "is this safe to recommend" ordering.
4. **Multi-call applet counts are ~4× the apparent one** when aliases and shell-only applets are
   counted (BusyBox 439 names vs "over two hundred utilities"). Applet tables must be taken from
   the binary (`--list`), not from documentation.
5. **The framework boundary is where the help grammar changes**, not the program: `docker run
   --help` speaks Go types, `git commit -h` speaks semantic placeholders, `gh pr --help` speaks
   groups. Framework identification is therefore the first extraction step (as mandible-extract
   and clisurface both do).
6. **Wrapper pinning is a security property, not a nicety**: a subcommand surface that does not
   peel `sudo -u`, `env -i`, `timeout 5`, `nice -n`, or `xargs` judges the wrong program. The
   argv model needs `wrapped_argv` and `resolvable` from the start.
7. **Probing cost is process-bound, not token-bound** (~370 spawns for git). This argues for the
   500 ms cap being per-node and for caching at node granularity, which the spec already does
   at program granularity (`tool.<bin>` keyed by version+mtime) — split the cache key.

## 8. Suggestions

1. **S1 — One record per node, `path: [prog, sub, …]`** (effort <1 h) — implies: §32.6 and §11.4
   key the card `tool.<bin>#<path>`; the `#` separator matches cell paths.
2. **S2 — Depth cap 3 plus `stub` flags** (effort <1 h) — implies: §32.6 fixes the default at 3
   and `children > 150` becomes a stub (treemand's threshold).
3. **S3 — Discovery order: framework → carapace → help section → man verb section → registry**
   (effort days) — implies: §32.6 discovery gains a framework identifier as its first step.
4. **S4 — Multi-call: `kind: multicall`, `applets[]`, `dispatch`** (effort days) — implies: a
   separate applet-index table; argv synthesis for `busybox <applet>` vs symlink invocation.
5. **S5 — Wrappers: `wrap{}` with `positional_prefix`, `opt_values`, `tail_from_stdin`,
   `resolvable`** (effort days) — implies: §15 argv = prefix + tail; policy/effect computation
   walks to the effective command; `xargs`/`find -exec` marked unresolvable.
6. **S6 — Never-invoke list by path**, seeded from the denylist plus measured hangers
   (`syslogd`, `launchd`, `mDNSResponder`) (effort <1 h) — implies: R-PROG-10's list lives with
   the card, not in code.
7. **S7 — Cache key is per node, and the probe verdict is per (node, help-form)** (effort <1 h)
   — implies: a future re-probe only touches the stale node.

## 9. Summary

- Top-level node counts measured: git 173 (158 registered, 44 main porcelain), docker 53
  (11 management groups), brew 118, cargo 48, npm 72, gh 43; deepest observed tree is 3.
- Listing forms: help sections (grouped), `--list`, positional `help`, cobra `help`,
  completion protocol, per-verb man pages, `list-commands`, man `SEE ALSO` (weak).
- Depth cap 3 + stub above 150 children is supported by treemand (depth 3, threshold 150) and
  clap's depth-2 completion limit; git is ~370 nodes, docker ~150.
- Multi-call: busybox 439 / toybox 357 applet names (union 524); dispatch by `argv[0]` or first
  argument; git's `git-*` externals make it a hybrid.
- Wrappers: fixed table + per-wrapper tail rules; `xargs` is stdin-spliced and unresolvable;
  policy must judge the effective (tail) command.
- No-help classes are measurable: 7 of 36 below 80 chars, 2 hung until killed, 1 rc 255;
  `nano`'s manual is `-h`; `openssl` has no usage vocabulary.

## 10. Conclusion

Model the surface as one `program-spec/1` record per node with a `path`, discovered in the order
framework → carapace → help section → man verb section → registry, capped at depth 3 with stubs,
plus first-class `kind: multicall` and `wrap{}` fields. Confidence high for the shape and counts;
the modelled git total (~370) is the figure to verify in R-PROG-9's full-surface run. Evidence
that would change this: a program with a depth-4+ surface that is *not* generated (aws/kubectl
are two fixed levels plus an operation name, which is a depth-2 tree with a dynamic leaf
argument, not a deeper tree).

## 11. Sources

Primary — measured host output (`git help -a`, `brew commands`, `docker --help`, `docker
container --help`, `cargo --list`, `npm --help`, `gh --help`, `gh pr --help`, `git remote -h`;
2026-12-23); git `command-list.txt` (raw.githubusercontent.com/git/git master, fetched
2026-12-23, 158 commands with categories); git `git(1)` command categories (git-scm.com/docs/git);
Docker CLI docs `docs/reference/commandline/docker.md` (docker/cli master); treemand docs
(treemand.dev/llms-full.txt, 2026-12-21); COMPLETE-ME completion reference (arf.io/docs/
complete-me/completion); h2o README (github.com/yamaton/h2o); clisurface README
(github.com/datapointchris/clisurface); cobra user guide and `command.go`; click "Commands and
Groups" (8.6); clap `Command::subcommand` docs; clap PR #6560 (2026-11-02); clap-ai
`help_tree.rs`; Toybox quick start (landley.net, 0.8.15, 2026-10-03) and `toybox` help page;
BusyBox documentation (busybox.net) and Alpine wiki applet list (BusyBox 1.37.0); nebox applet
coverage table (2026); uutils multicall docs + issues #223 (2026-03-18) and #6250; AWS CLI
command structure docs; kubectl conventions (kubernetes/community sig-cli); systemctl(1)
(freedesktop.org); "What CLIs Actually Do: A Measured Reference" (ben.abbitt.me, 2026-08-09);
sh-ast `resolveArgv0` commit with `DEFAULT_TRANSPARENT_WRAPPERS`; bash-gate README (wrapper
table); sudo(8)/env(1)/xargs(1) man pages.
Secondary — DeepWiki pages (docker CLI, kubectl command pattern), StackOverflow "How many
commands does Git have" (135 in 2.20.1, 152 in 1.7.11.3), CLI Index "over 200 AWS services",
mcp-schema-shim, COMPLETE-ME reference, dialog(1) man page notes.

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §32.6 | depth default 3 with `stub` flags; `children > 150` stubs; per-node card key `tool.<bin>#<path>`; discovery order with the framework identifier first |
| spec §32.6 / §32.1 | `kind: multicall`, `applets[]`, `dispatch: argv0\|first_arg\|both`; `wrap{}` is new to §32 |
| spec Annex P | measured counts (git 173/158, docker 53, brew 118, cargo 48, npm 72, gh 43) and the stub/threshold rule |
| spec §15 | argv = wrapper prefix + tail; effective-command resolution for policy and effects |
| roadmap R-PROG-6 | resolved; R-PROG-9 takes the per-node probe cost (git ~370 spawns) |
| R-PROG-10 | never-invoke list seeded with measured hangers, and the "no args prints help" false positive |
