# The modern CLI class — survey and provider defaults

Research for C15 ("understand this class of utils … find all the different kinds … validate they are
at this level … to incorporate in the initial design"). Five parallel passes over the clusters, one
synthesis, then a cross-check of every shortlisted repository against the GitHub API on 2026-12-20.

**Method.** Five surveys (file/navigation/search/disk; viewers/editors/diff/git/multiplexers;
structured data and config formats; system/hardware/process/network/benchmarking;
shell/prompt/history/env/dev-toolchains), each asked to discover beyond the named examples, read the
project pages, and score against the rubric below. Then 59 repositories were checked directly:
stars, licence and last push come from `api.github.com/repos/<owner>/<name>` on **2026-12-20**;
everything marked *(survey)* is a survey estimate and was not API-checked. Nothing here is taken
from the transcript's bibliography.

**What this annex is used for.** §9.7's provider table (D29), §10.6's switch-schema recipes (D30),
§9.9's component surfaces. Ratings: **core** = de-facto standard for the job, safe to depend on;
**solid** = meets the rubric, worth wrapping; **niche** = works, not a default.

---

## 1. The rubric

A tool is "class-level" if it meets most of: **active** (a release or commit in the last 12 months,
judged on the upstream repo, not a mirror); **adopted** (≥ ~1k stars, or in Debian/Homebrew/nixpkgs);
**one modern UX idea** carried through (sane defaults, TTY/colour awareness, structured output,
config-as-data, streaming, completions, cross-platform as a promise); **packaged**; **documented**;
**permissively licensed**; **multi-contributor**.

Two things the rubric deliberately excludes: novelty (several of the best are 2022-2024 and
finished) and *being the most-starred* (a 6k-star tool with a JSON contract is more useful to this
project than a 34k-star TUI that only draws).

## 2. What makes it a class

Six shared moves, from the five surveys' independent summaries:

1. **Keep the verb, fix the contract.** Every one is a drop-in for an old name (`ls`, `find`, `grep`,
   `du`, `df`, `cd`, `cat`, `diff`, `ps`, `top`, `mktemp`-class plumbing). The old flag archaeology is
   replaced by defaults that are right most of the time: recurse by default, respect `.gitignore`,
   human sizes, colour only on a TTY, `NO_COLOR` honoured.
2. **Performance is a UX feature.** Parallel traversal (`fd`, `rg`, `fclones`, `gdu`), async I/O
   (`yazi`), posting lists (`plocate`), incrementality (results stream while the scan runs).
3. **Machine-readable output is the second face.** `--json`/NDJSON, NUL-delimited records, ncdu's
   JSON export, `difft --display json`, `just --dump --format json`, `procs --json`, lsof's newer
   `-J`. This is the half that matters here: it is what lets a graph tool *wrap* instead of *scrape*.
4. **Config as data.** TOML/YAML/JSONC/KDL theme, keymap and preset files under XDG dirs
   (`btop.conf`, `bottom.toml`, `procs.toml`, `trippy.toml`, `pueue.yml`, `atuin`'s `~/.atuin`,
   `mise`'s four roots). The tool's own config is in the format it reads — which is precisely the
   config Codex Engine will be asked to address.
5. **Single static binary, completions, packaging.** Rust is the centre of gravity (17 of 25 in the
   system cluster), Go second; MIT/Apache dominate, copyleft is the exception (fish GPL-2,
   shellcheck GPL-3, glances LGPL-3, eza EUPL-1.2, fresh GPL-3).
6. **The terminal app is becoming a scripting target.** `gh --json`, `jj` templates that emit JSON,
   `hunk status --json`, `herdr`'s socket API, `tmux` control mode, `atuin`'s read-only MCP server.
   The newest entrants (2025–26: `hunk`, `herdr`, `fresh`, `tombi`, `xan`, `jujutsu`) are built
   around a *workflow*, not a command — and they keep the old keybindings as a compatibility promise.

The corollary that drove several design decisions below: **a large part of this class is
display-only.** `btop`, `bottom`, `gping`, `dua`, `eza`, `lsd`, `zoxide`, `television`, `fzf`,
`systemctl-tui`, `watchexec` emit no schema. Wrapping them means normalising their stdout contract or
not using them as data at all — and never rendering a TUI in a pipe.

## 3. Catalog (API-validated rows, 2026-12-20)

`──` = no machine-readable output. `JSON` = has a schema mode. Stars are rounded from the API.

### 3.1 Files, listing, search, disk

| Tool | Replaces | Stars | Licence | Last push | Out | Role for us |
|---|---|---|---|---|---|---|
| **fd** | find | 45.5k | Apache-2.0 | 2026-12-13 | paths | default find/enumeration provider (parallel, gitignore, `--print0`) |
| **ripgrep** | grep | 71.2k | Unlicense | 2026-11-24 | `--json` | default content-search provider |
| **ast-grep** | structural grep | 17.1k | MIT | 2026-12-19 | `--json` | structural/tree-sitter search when the query is syntax |
| **fzf** | interactive select | 85.0k | MIT | 2026-12-19 | ── | the TUI palette itself; also a user-facing provider |
| **zoxide** | cd | 41.2k | MIT | 2026-12-03 | scores | history-aware jump (a `ctx.history` source) |
| **eza** | ls | 24.3k | EUPL-1.2 | 2026-08-06 | ── | display provider for listings (not a data source) |
| **lsd** | ls | 16.4k | Apache-2.0 | 2026-12-19 | ── | display alternative |
| **yazi** | ranger | 44.2k | MIT | 2026-12-20 | ── | browse-and-preview host (TUI, never spawned in a pipe) |
| **broot** | tree+find | 13.3k | MIT | 2026-12-18 | ── | fuzzy tree navigator; HJSON verbs/previews as a pattern |
| **lf** | ranger | 9.6k | MIT | 2026-12-14 | partial | manager with a remote-command RPC (`-print-last-dir`) |
| **nnn** | mc | 22.2k | BSD-2 | 2026-12-12 | ── | tiny manager, env-var configured, plugin model |
| **dust** | du | 12.8k | Apache-2.0 | 2026-11-25 | `-j` | quick disk summary |
| **duf** | df | 15.4k | NOASSERTION | 2026-11-15 | `--json` | mount-table provider |
| **gdu** | du/ncdu | 6.3k | MIT | 2026-12-17 | ncdu JSON | disk-tree provider; round-trips ncdu's format |
| **television** | fzf | 6.5k | MIT | 2026-12-15 | ── | channels = a prior-art "surface list" abstraction |

### 3.2 Viewers, editors, diff, git, multiplexers

| Tool | Replaces | Stars | Licence | Last push | Out | Role for us |
|---|---|---|---|---|---|---|
| **bat** | cat | 61.9k | Apache-2.0 | 2026-12-19 | ── | default text/syntax preview provider (`--style=plain --paging=never`) |
| **delta** | diff/less | 33.1k | MIT | 2026-12-20 | ── | default diff renderer (pin `--no-git-config`) |
| **difftastic** | diff | 26.4k | MIT | 2026-12-03 | `--display json` | structural diff; the JSON is a data source |
| **lazygit** | git TUI | 84.6k | MIT | 2026-12-20 | ── | interactive git; only its one-shot verbs are wrappable |
| **gitui** | git TUI | 22.7k | MIT | 2026-10-06 | ── | Rust alternative to lazygit |
| **jujutsu (jj)** | git | 33.0k | Apache-2.0 | 2026-12-20 | templates→JSON | modern VCS; every command is a template evaluation |
| **gh** | GitHub CLI | 47.7k | MIT | 2026-12-18 | `--json` | the class convention: every list verb takes `--json` |
| **helix** | vim | 47.3k | MPL-2.0 | 2026-11-30 | ── | editor; tree-sitter + LSP, no plugins |
| **zellij** | tmux | 36.7k | MIT | 2026-12-18 | ── | multiplexer, KDL config, WASM plugins |
| **glow** | markdown pager | 28.5k | MIT | 2026-12-01 | ── | markdown renderer provider |
| **fresh** | nano/IDE | 9.8k | GPL-3.0 | 2026-12-20 | ── | zero-config editor (named by the user) |
| **hunk** | diff review | 10.1k | MIT | 2026-12-19 | `status --json` | 2026 newcomer: review-first diff with agent annotations |
| **herdr** | tmux for agents | 56.0k | Apache-2.0 | 2026-12-05 | socket API | 2026 multiplexer tracking which pane runs a working agent |
| **git-cliff** | changelog | 12.5k | Apache-2.0 | 2026-12-05 | partial | release history from conventional commits |
| **diffnav** | diff pager | 1.7k | MIT | 2026-12-04 | ── | delta + file sidebar |
| **micro** | nano | 30.1k *(survey)* | MIT | — | ── | small modeless editor; `microsoft/edit` (14.9k, validated) is the other nano replacement |

### 3.3 Structured data and config formats

| Tool | Formats | Stars | Licence | Last push | Out | Role for us |
|---|---|---|---|---|---|---|
| **jq** | json, jsonl | 36.6k | NOASSERTION | 2026-12-19 | JSON | the interchange expression language |
| **yq** (mikefarah) | yaml, json, xml, toml, csv, ini, hcl | 16.5k | MIT | 2026-12-19 | YAML/JSON | the only class-level multi-format reader **and** in-place editor (`-i`) |
| **dasel** | json, yaml, toml, xml, csv, ini, hcl, kdl | 8.2k | MIT | 2026-12-14 | any | uniform selector, converts between formats; rewrites the whole document |
| **fx** | json | 20.8k | MIT | 2026-12-06 | JSON | JSON viewer/processor (JS expressions) |
| **miller** | csv, tsv, json, jsonl | 10.1k | NOASSERTION | 2026-12-20 | all four | record processor that keeps header semantics |
| **qsv** | csv, tsv, jsonl | 3.9k | NOASSERTION | 2026-12-20 | csv/jsonl/parquet | xsv successor, Polars SQL |
| **xan** | csv, tsv, jsonl | 4.6k | Unlicense | 2026-12-18 | csv/ndjson | 2024-26 CSV toolkit |
| **taplo** | toml | 2.4k | MIT | 2026-07-28 | TOML | TOML formatter (comment-preserving), LSP |
| **tombi** | toml | 1.3k | MIT | 2026-12-19 | TOML | newer TOML formatter/linter/LSP, comment-aware |
| also | | | | | | `gojq` (Go, yaml), `jaq` (Rust, json/yaml/toml/xml), kislyuk `yq`/`tomlq`/`xq`, `gron`+`ungron`, `jnv` (jq TUI), `csvlens`, `sd`, `htmlq`, `xq`, `xmlstarlet` (only in-place XML editor, but reformats), `plutil` (macOS plist: the only tool editing xml+binary plists by keypath), `jc`, `dprint` |

**The format gap this survey found** — it confirms §9.3's write matrix and sharpens it:

| Format | class-standard reader | class-standard in-place editor | gap |
|---|---|---|---|
| JSON | jq | — | libraries only (`sjson`, `jsonc-parser`); in-place CLI editing of JSON is unsolved at class level |
| JSONL | jq | — | read-only everywhere |
| YAML | yq | `yq -i` (best-effort), `yamlpath` (137★) | **no comment-preserving YAML editor at class level** |
| TOML | taplo / tombi / yq | none (formatters preserve comments; edit = rewrite) | `toml_edit`/`tomlkit` are libraries — our `toml_edit` adapter is ahead of the CLI class |
| plist | plutil (macOS) | plutil `-replace/-insert/-remove` | Linux/Windows: read-only (libplist convert only) |
| XML | xq | xmlstarlet `ed -L` (reformats) | no CST-preserving editor |
| CSV | qsv/xan/miller | `qsv edit` (rewrites) | acceptable; CSV has no comments |

### 3.4 System: processes, hardware, network, benchmarks, jobs

| Tool | Replaces | Stars | Licence | Last push | Out | Role for us |
|---|---|---|---|---|---|---|
| **procs** | ps | 6.3k | MIT | 2026-12-15 | `--json` | process-list provider |
| **btop** | top | 35.8k | Apache-2.0 | 2026-12-16 | ── | display only |
| **bottom** | top | 14.4k | MIT | 2026-12-19 | ── | display only |
| **glances** | top/agent | 34.1k | NOASSERTION | 2026-12-17 | `--stdout-json` | widest programmatic surface; Python, heavy |
| **macmon** | powermetrics | 2.2k | MIT | 2026-12-19 | JSON pipe | Apple-Silicon power/thermals without sudo |
| **fastfetch** | neofetch | 25.7k | MIT | 2026-12-20 | `--format json` | static system-facts provider (cache it) |
| **trippy** | mtr | 8.3k | Apache-2.0 | 2026-12-18 | `--mode json` | path/latency provider |
| **hyperfine** | time | 29.5k | Apache-2.0 | 2026-11-01 | `--export-json` | benchmark provider (as a job) |
| **lsof** | lsof | 581 | NOASSERTION | 2026-12-16 | `-J`/`-j` | port↔pid ground truth |
| **pueue** | at/nohup | 6.5k | Apache-2.0 | 2026-11-18 | JSON | the queue behind `jobs.*` (a candidate) |
| **just** | make | 37.1k | CC0-1.0 | 2026-12-20 | `--dump-format json` | task interface; recipes as data |
| also | | | | | | `inxi` (deep hardware facts, slow, Codeberg), `dust`/`duf`/`gdu` (3.1), `bandwhich` (process→socket, needs root for others), `gping`, `xh`, `termshark` (stale 2022), `tokei`, `scc`, `systemctl-tui`, `pik`, `watchexec` |

### 3.5 Shell, prompt, history, environment, toolchains

| Tool | Replaces | Stars | Licence | Last push | Out | Role for us |
|---|---|---|---|---|---|---|
| **fish** | zsh/bash | 34.7k | NOASSERTION | 2026-12-19 | `functions -n`, `abbr --show`, `complete -C` | the shell the user names; state fully enumerable — our first `comp` exemplar |
| **nushell** | bash text pipes | 41.3k | MIT | 2026-12-19 | native records | prior art: typed shell, `scope commands` manifest |
| **starship** | prompt themes | 61.3k | ISC | 2026-12-20 | `explain` | a pure function of env+cwd: a `comp` with one TOML surface |
| **atuin** | Ctrl-R | 33.0k | MIT | 2026-12-19 | `search --style json`, SQLite | history provider; **ships a read-only MCP server** — closest prior art to this project |
| **mise** | asdf/nvm/pyenv | 37.2k | MIT | 2026-12-20 | `--json` | env/toolchain manager that splits config/data/cache/state into four roots |
| **uv** | pip/pyenv | 93.5k | Apache-2.0 | 2026-12-20 | `--format json` | Python toolchain; one component, many surfaces |
| **carapace-bin** | per-shell completions | 2.0k | MIT | 2026-12-18 | specs | ~1000 completion **and flag** specs — a switch-schema source (D30) |
| **inshellisense** | completions | 10.8k | MIT | 2026-12-15 | ── | IDE-style completion in any shell |
| **shellcheck** | lint | 40.5k | GPL-3.0 | 2026-12-09 | JSON | shell lint |
| also | | | | | | `zsh` (state spread over five rc files + `$ZDOTDIR`), `dash` (zero surface — the control case), `oils/ysh`, `elvish`, `mcfly`, `hishtory`, `asdf`, `direnv` (export json; holds secrets), `devbox`, `proto`, `tealdeer`, `navi`, `ouch`, `rmlint`, `trash-cli`, `just`, `watchexec`, `entr` |

## 4. The shell-state evidence behind §9.9 (host-probed)

The shell cluster was probed non-interactively on this machine (zsh 5.9, fish 4.x, dash, plus
starship/zoxide/atuin/fzf installed). What it shows is the point of `surface_kind`: the same
component's state is not one directory.

| Component | config | data / state | cache | other |
|---|---|---|---|---|
| fish | `~/.config/fish/config.fish`, `conf.d/` | `~/.local/share/fish` (history) | `~/.cache/fish` (generated completions, 4.0+) | functions/completions in config; universal vars in `fish_variables` |
| zsh | `$ZDOTDIR/.zshrc` + `.zshenv/.zprofile/.zlogin` | history file | — | functions via `fpath`, `$functions`, `alias -L` |
| atuin | `~/.atuin/config.toml` (one home since 18.x; legacy `~/.config/atuin` + `~/.local/share/atuin`) | SQLite in the same home | — | migrated to *one* directory — the consolidation pattern to copy |
| mise | `~/.config/mise/config.toml` + `conf.d` | `~/.local/share/mise` | `~/.cache/mise` | state in its own root; documents every override |
| starship | `~/.config/starship.toml` | — | — | stateless otherwise |
| direnv | `~/.config/direnv/direnv.toml`, `direnvrc` | allow-list DB | — | holds secrets: must be `@secret`-flagged |

This is why §9.9 tags each surface with a `surface_kind` (config, data, cache, state, history,
completions, functions, man, plist, env) rather than treating a component as a bundle of
directories.

## 5. What this changes in the specification

### 5.1 Provider defaults (D29) — replaces the placeholder list in §9.7

| Operation | Default provider | Fallback | Native emulation |
|---|---|---|---|
| `ops.find` | `fd` | `find` | no |
| `ops.search` (content) | `rg --json` | `grep` | no |
| `ops.search` (structural) | `ast-grep --json` | — | no |
| `ops.list` (display) | `eza` (or `lsd`) | `ls` | yes |
| `ops.list` (records) | none — our own `fs` resolver is the data source | — | **yes, this is native** |
| `ops.du` | `gdu -o -` (ncdu JSON) | `dust -j`, `ncdu -o -` | short walk only |
| `ops.df` | `duf --json` | `df` | via `statvfs` |
| `ops.ps` | `procs --json` | `ps` | via `sysinfo` |
| `ops.ports` | `lsof -J` | `ss` | partial |
| `ops.net` | native counters + `trippy --mode json` | `ping`/`traceroute` | ping only |
| `ops.preview.text` | `bat --style=plain --paging=never` | none | yes (syntax highlighting is optional) |
| `ops.preview.diff` | `delta --no-git-config` (render) / `difft --display json` (data) | `diff -u` | unified diff |
| `ops.preview.markdown` | `glow` | — | plain text |
| `ops.preview.image` | `chafa` (capability-probed) | — | no |
| `ops.history` | `atuin search --style json` | shell history files | our own `ctx.history` |
| `ops.complete` | `carapace` specs (build-time import) | per-shell completion files | our own path dictionary |
| `ops.jobs` | `pueue` (optional backing store) | our own cron (V24) | yes |
| `ops.facts` | `fastfetch --format json`, `macmon pipe` | native sysinfo | yes |
| `ops.jump` | `zoxide` | our own `ctx.history` | yes |

Changed from v0.1's list: `dua` dropped (no JSON contract, interactive-first); `dust` kept only as a
quick fallback; `zoxide` kept for jumps but its scores now also feed `ctx.history`; `delta`'s
invocation pinned against repo-local config; `atuin` and `carapace` added because they supply
history and flag schemas directly.

### 5.2 The output-contract rule (D29, §9.6/§10.6)

Every provider is classified by what it can emit, and the class decides how it is wrapped:

| Class | Examples | Wrapping |
|---|---|---|
| **schema-native** | `rg --json`, `procs --json`, `duf --json`, `lsof -J`, `difft --display json`, `just --dump --format json`, `gdu -o`, `trippy --mode json`, `hyperfine --export-json` | typed adapter over the schema; `@switches` from the tool's own flags |
| **partial** | `bandwhich -r`, `dust -j` (only summaries), `eza` (no JSON), `zoxide --list --score` | best-effort parser for display; never used for facts |
| **none (display-only)** | `btop`, `bottom`, `gping`, `dua`, `systemctl-tui`, `watchexec`, `pik`, `termshark` | never parsed; offered as a TUI verb or omitted |

And a rule for the preview pane learned from cluster B: **never spawn a TUI in a pipe** (lazygit,
yazi, broot, hunk, zellij, jjui need a controlling terminal and hang or corrupt a non-TTY capture);
and **pin flags on every preview** because the file being previewed can change the renderer
(`delta` reads `core.pager` and repo config, `yazi`/`hunk` read repo-local config) — `delta
--no-git-config`, `bat --style=plain`, explicit `--color`.

### 5.3 Switch-schema sources (D30, §10.6)

The derivation order in §10.6 gains a third source between recipes and `--help`: **carapace specs**
(~1000 commands' flags with types and descriptions, MIT, already the canonical completion source for
most shells). That raises coverage from "the 30 recipes" to "most commands the user has", without
guessing from `--help` output. Cost: import at build time, map carapace's type vocabulary onto ours
(`ExistingPath`, `Enum`, `List`).

### 5.4 Component surfaces (§9.9)

`surface_kind` added (see §4 above); `television`'s channel files (source command + previewer +
keybindings) adopted as the closest prior-art shape for a "surface list"; `atuin`'s single-home
migration recorded as the consolidation pattern; `mise`'s four roots as the counter-example that
proves surfaces are not directories.

### 5.5 Prior art that matters beyond providers

- **atuin ships a read-only MCP server** — the same bet this project makes, for history only.
- **jj / sapling expose everything as a template that can emit JSON** — the "every verb is data"
  convention, which is what our `@switches` + cards generalise.
- **pueue** is a working local task-queue daemon with JSON status/log — the shape for `jobs.*` if
  we ever back it with an external queue.
- **macOS has no systemd-tui and `launchctl` has no JSON** — a native launchd reader (plist parse +
  `launchctl list/print`) is required; the class has no answer to copy.
- **No cross-platform in-place plist editor, no comment-preserving YAML/JSON editor at class level**
  — our `plist`/`toml_edit`/CST adapters are ahead of the CLI class, which is a differentiator, not
  a gap to fill by wrapping.

## 6. Caveats

- Raw machine-readable output of the system/network cluster is kept at `data/class-catalog-system-cluster.json`
  (25 tools, the original survey JSON); the other four clusters exist only as prose in this file.

- Star counts and last-push dates are the GitHub API on 2026-12-20 for the 59 rows in §3; the
  "also" lines and everything marked *(survey)* are unverified estimates from the five passes.
- Licence values of `NOASSERTION` (duf, jq, miller, qsv, fish, glances, lsof) mean the API could not
  map the LICENSE file to SPDX — most are MIT/BSD/GPL variants with extra text. Check the file
  before embedding; wrapping is unaffected.
- `eza` is EUPL-1.2 (not MIT as the survey reported) and `delta` is MIT; both are fine to call,
  neither is fine to vendor code from without reading the licence.
- "Class-level" is a judgement, not a measurement; the rubric is in §1 so the judgement can be
  disputed.
