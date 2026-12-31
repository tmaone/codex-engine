<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/lockup.svg">
    <img src="docs/assets/lockup-light.svg" alt="codex engine" width="320">
  </picture>
</p>

[![ci](https://github.com/tmaone/codex-engine/actions/workflows/ci.yml/badge.svg)](https://github.com/tmaone/codex-engine/actions/workflows/ci.yml)
[![site](https://img.shields.io/badge/site-tmaone.github.io%2Fcodex--engine-5fd3c4)](https://tmaone.github.io/codex-engine/)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#licence)
[![rust](https://img.shields.io/badge/rust-1.101%2B-orange.svg)](https://www.rust-lang.org)
[![status](https://img.shields.io/badge/status-0.1.0--rc.1-b3a6ff)](#status)

# Codex Engine

A local, per-machine runtime that turns a machine's live configuration surface — environment
variables, `$PATH` binaries, configuration files of every common format, installed shells, package
manager state, scheduled routines — into **one lazily materialised, typed, addressable graph**, and
serves that graph from a single state to two clients: an interactive terminal front end (TUI/REPL)
and an MCP server for AI agents.

The bet: an agent that needs to change a shell path should **resolve** a named cell, **recall** a
ranked set of annotated candidates when the name is unknown, and **mutate** a specific block of a
real file with a validated, reversible write — instead of searching, grepping, reading, guessing and
writing back on every prompt, on every machine. Rust, single daemon per machine, small surface.

## Status

**Release candidate `0.1.0-rc.1`** — pre-alpha behaviour, first tagged release. The specification
is the consolidated **v3.14** edition — v3.13 folded with SR-11 … SR-16
(`docs/implementation/spec/edition.md`, 37 chapters, 507 section chunks, 886 records).

| Milestone | What | State |
|---|---|---|
| M0 — Addressable core | `codex get`, `codex tree`; graph resolvers; cold-start budget met on macOS and Linux | **closed** |
| M1 — Write path | `codex set` / `codex rollback`; gate, committer, snapshots, history; INV1–INV6, INV10; NFR3 met | **closed** |
| M1.5 — Language core | `codex-lang` parser + evaluator, functions as nodes (`fn.user.*`), `codex run` L0–L1 | **in progress** |
| M2 … M6 | discovery (`recall`), agent surface (MCP), machine coverage, routines | planned |

`codex-engine` is a working name: it is free on crates.io, `codex` is not (Q5).

## Status — release candidate (T189, ORD-185)

- **Version `0.1.0-rc.1`** across the workspace (`Cargo.toml` `[workspace.package] version`,
  inherited by every crate; `codex --version` prints `codex 0.1.0-rc.1`).
- **Install** — Homebrew tap, `install.sh`, or source; see [Install](#install).
- **Packaging** — `packaging/` (Homebrew formula, the systemd user unit, `install.sh` tests);
  the `release` workflow on a `v*` tag runs the gates, builds 4 targets, and opens a draft release
  with tarballs and `.sha256` digests. `packaging/README.md` is the operator's guide and
  `RELEASING.md` the checklist.

## Install

macOS arm64/x86_64, Linux x86_64/aarch64. The first tagged release is the
`v0.1.0-rc.1` candidate; the release workflow publishes the tarballs and digests.

**Homebrew (macOS)** — tap `tmaone/homebrew-codex`:

```sh
brew tap tmaone/codex
brew install codex
# or without tapping:
brew install tmaone/codex/codex
```

**`install.sh` (macOS and Linux)** — downloads the tarball for your target, verifies its sha256,
installs `codex` to `${CODEX_INSTALL_DIR:-$HOME/.local/bin}`, and on Linux places the systemd
**user** unit `codex-daemon.service` in `~/.config/systemd/user/`:

```sh
sh install.sh v0.1.0-rc.1        # or: sh install.sh (latest)
systemctl --user daemon-reload && systemctl --user enable --now codex-daemon.service   # Linux
```

`CODEX_RELEASE_BASE=file:///path/to/dist` installs from a local directory (offline/mirror) and
`CODEX_NO_UNIT=1` skips the unit. Details: `packaging/README.md`.

**From source** — Rust 1.101+, macOS or Linux:

```sh
git clone https://github.com/tmaone/codex-engine
cd codex-engine
cargo build --release -p codex-cli
./target/release/codex --help
```

## CLI structure (T175, ORD-171)

Every root entry is a **domain** or a **surface**. Run `codex help` for the root page, `codex help
<domain>` for one domain in full and `codex help all` for every command (hidden tooling included).
The help speaks the domain paths:

| entry | what it is |
|---|---|
| `codex i` / `tui [loc]` | the terminal workspace: panes, bars, find |
| `codex e` / `eval [expr]` | evaluate an expression; no argument opens the REPL (the default for bare `codex`) |
| `codex s` / `script <file> [args…]` | run a `.codex` script — or `codex path/to/file[.codex]` directly |
| `codex j` / `session <verb>` | the journal of what you did |
| `codex m` / `mcp` | the stdio MCP bridge for agents |
| `codex graph …` | the addressable machine graph: `get tree plan type fn context index recall set rollback cd pushd popd import` (+ hidden `seed switches embed`) |
| `codex act …` | a sentence into a checked plan and its execution: `plan slot list run verify report undo contract` |
| `codex machine …` | the host and its tools: `packages tools devenv containers providers` (the graph addresses stay `pkg.*` `toolchain.*` `dev.*` `container.*` `provider.*`) |
| `codex config …` | the configuration palette: `get set list defaults edit reset schema env theme fonts` |
| `codex net …` | the network: identity, peering, grants, shares, mounts |
| `codex daemon …` | the background runtime: `install uninstall status run` (+ advanced verbs, `job`, `cron`) |
| `codex trust …` | who may act, and what happened: `secret agents audit elevated` |

The older flat spellings (`codex get …`, `codex pkg …`, `codex secret …`, `codex service …`,
`codex job …`, `codex run …`) still work as undocumented aliases and are what the historical
sections below use.

## What works today (M0 + M1)

```bash
# read the graph
codex get env.PATH --json
codex tree fs.~ --depth 2

# write through the gate: plan (dry-run), then commit with snapshots + epoch history
codex set 'shell.fish.config.paths' += '"/opt/homebrew/bin"' --dry-run
codex set 'shell.fish.config.paths' += '"/opt/homebrew/bin"'
codex rollback 'shell.fish.config.paths'

# revert a whole file three-way around third-party edits
codex rollback --file ~/.config/fish/config.fish@<snapshot-hash>
```

Addresses are `config."<file>"<.path>` (fish, TOML, JSON) or the `shell.fish.*` views
(`shell.fish.config.<path>`, `shell.fish.confd.<name>.<path>`, `shell.fish.functions.<name>`).
Errors are `CODE: message` on stderr (spec §17.3), exit 1.

## Discovery commands (M2)

M2 adds the lexical + fuzzy discovery surface (see [`benches/M2.md`](benches/M2.md) and
[`tests/M2-EXIT.md`](tests/M2-EXIT.md)):

```bash
codex index rebuild [--json]        # build the index under $CODEX_CACHE_DIR/index
codex index status [--json]         # show the index metadata
codex recall <query> [--json] [--limit N] [--route auto|fuzzy|lexical]
codex switches derive|list [--json]  # derive/list @switches tables (M2.5)
```

`recall` prints §25.1 cards (or the table); `--route semantic` is not enabled in M2 and
returns `E_VALIDATION` (semantic/vector retrieval is M3).

## Agent surface (M4)

M4 adds the stdio MCP bridge as a subcommand of the same `codex` binary — no second binary:

```bash
codex agents init hermes       # creates ~/.config/codex/agents/hermes.toml + hermes.token
codex agents list --json       # ids, roots, write, confirm; never the token
codex mcp [--read-only] [--agent hermes]
```

Edit the generated `hermes.toml` for the grant (§19.2): `roots = ["~/.config/fish"]`,
`write = true`, `exec = { allow = ["git"], max_output = "1MB", timeout_ms = 10000 }`,
`network = false`, `confirm = "outside_roots"` (`never | outside_roots | always`). Every request
carries the token in `_meta` as `codex/agent_token`; `clientInfo.name` is never identity. The
bridge speaks MCP 2026-07-28 (no handshake/session) and exposes seven tools — `resolve`, `children`,
`recall`, `mutate`, `exec`, `status`, `jobs` — plus `codex://node/<percent-encoded path>[@facet]`
resources and `subscriptions/listen`. `--read-only` or `write = false` removes `mutate` and `exec`
from `tools/list`. Every graph/fs call is written to the hash-chained `state/audit.jsonl`
(`codex audit [--since|--path|--json|--verify]`); writes are block-level, comment-preserving and
reversible, with a one-shot `confirm_token` when the policy requires confirmation. See
[`tests/M4-EXIT.md`](tests/M4-EXIT.md) for the end-to-end harness and smoke block.

## Service attachment (M7.0)

`codex service` maps one verb set to launchd (macOS) or `systemctl --user` (Linux), with OpenRC
print-only in M7.0. Every verb accepts `--print` (show the exact plan, execute nothing), `--json`,
`--system` (refused with `E_GRANT_DENIED` until M6 elevation), and `--manager`; `install` writes
the shipped unit 0600 and loads it (`CODEX_SERVICE_LIVE=1` gates live manager commands):

```bash
codex service unit --print --manager launchd|systemd|openrc
codex service install|load|start|status|stop|unload|uninstall|restart [--print] [--json]
codex service status --json      # installed, loaded, running, pid, unit, manager
```

The unit runs `<codex> daemon run`; `codex service upgrade` performs the T139 drain/handoff/verify
handoff (below).

## Daemon (M7.0, T138)

`codex daemon run` is the supervised foreground loop (`CODEX_STATE_DIR` / `--state-dir`, socket
from `CODEX_SOCKET` / `--socket` else the §18.3 rule): single-instance lock
`<state>/daemon.lock`, atomic `<state>/daemon.json`, `<state>/logs/daemon.log`, a line-delimited
Unix socket (`{"op":"ping"}`, `{"op":"status"}`, unknown → `E_NOT_FOUND`, malformed → `E_PARSE`),
and `signal-hook` SIGTERM/SIGINT (graceful, exit 0 — parks under launchd) / SIGHUP (reload
`config.toml`, bump `reloads`). `CODEX_SERVICE_LIVE=1` gates T137 manager commands, not the
daemon's own socket/state.

```bash
codex daemon run [--socket PATH] [--state-dir PATH]
codex service status --json   # manager fields + live/pid/uptime_s/version/socket/workers/queue_depth/last_restart/reloads/segment
codex daemon segment --json [--cols N] [--motion full|minimal|reduced] [--state JSON]
```

The segment renderer is pure (`segment.rs`): §21.7.2 seven priorities with exact glyphs/texts,
width collapse at <100 cols and drop to the glyph at <70, and §21.19 full/minimal/reduced motion.
Motion timing is a closed token table in `codex_proto::motion` (§21.19: `instant 0`, `fast 80`,
`quick 120`, `base 200`, `slow 300`, `hold 600`, `tick 100` ms; percent 4 Hz / wait 1 Hz derived
cadences; ease-out everywhere): `full` uses all, `minimal` keeps only `tick` (spinner), and
`reduced` disables animation (`motion_active = false`, durations 0).

## Type universe (M8.0, T147)

`codex type <ext|mime|path> [--json]`, `codex get 'type."x.ts"'` / `type.mime."<mime>"` / `type."<path>"`, and `seed@version|@built|@refreshed` expose the compiled `codex-ground` seed (`seed/types.json`, built from `seed/sources` by `harvest/seed/build_types.py`; `--check` is in CI).

## Package catalogues (M8.0, T148–T151)

`codex-pkg` ingests Homebrew (formula + cask v2 JSON), Nix meta, Debian `Packages`, Arch sync-db `desc` and Alpine `APKINDEX` into the normalised `pkg.<mgr>.catalog.<name>` record (`version`, `summary`, description/homepage/licence/deps/main_program/deprecated/popularity/categories/tags). Compact deterministic samples live under `seed/pkg/sources/` (provenance + `SEED.sha256`; `harvest/seed/build_pkg_seed.py --check` runs in CI) and are embedded for a fresh clone; `codex pkg refresh [--manager <mgr>] [--json]` reads host indexes (Homebrew is a manager command only inside refresh) atomically into `<cache>/pkg/<mgr>.json`; queries (`codex pkg catalog|count`, `pkg.<mgr>.catalog@count`, `pkg.<mgr>@refreshed`) read the store only — no network, no process spawn. A manager not present is reported with a reason; Nix refresh waits for T150's meta cache. Popularity is a sourced/dated field normalised within its manager ecosystem (`ln(1+value)/ln(1+max)`, Homebrew `analytics.install.90d` only when present); `codex pkg candidates <capability> [--manager <mgr>] [--limit N] [--json]` and `codex get 'capability.<cat>@candidates'` rank candidates with transparent weights (fit 0.45, popularity 0.20, maintenance 0.15, licence 0.10, size 0.10; missing weights redistributed) and evidence-based pros/cons; `codex pkg classify <text>|--record <mgr>:<name>` classifies against `crates/codex-pkg/vocabulary/capabilities.json` with evidence kept. The Nix meta sweep (`codex pkg sweep`) runs `nix search` on a single platform, writes `<cache>/nix/meta.json` ({schema_version, nixpkgs_rev, platform, generated_at, records[]} with `attr, pname, version, description` — meta fields missing from nix search), updates `@last_run`, and completes in <30s warm on this host (2.8s for 114k records); `codex pkg options` parses nixpkgs option JSON into `pkg.nix.option.*` records; `codex pkg counter-offer <name> [--manager <mgr>]` surfaces Nix attrs when a package exists in both a manager and Nix (declining leaves everything working). Offline text search (`codex pkg search "<text>" [--manager <mgr>] [--limit N] [--json]`) searches the store over name/summary/description/categories/tags with TF-based fit scoring, reuses the ranker, and names the source manager in every hit; `pkg.default` resolves to the host's default manager (brew on macOS, apt on Debian/Ubuntu, arch on Arch, alpine on Alpine, nix on NixOS).

## Codex network: dispatch, model serving, shares (M9.0-B, T161)

- `codex dispatch <peer> <script>` evaluates a script on the remote node (`get`/`set`/`append`/`run`/
  `bundle`, read-only `overlay.<key>`, `run` argv-allowlisted by `host.exec` roots); `codex dispatch
  local` forwards `node.<alias>.*` writes through the remote gate.
- Bundles (`codex net bundle put --to … --run`) reach a remote, are stored there and run their entry
  with `sh` inside the bundle directory.
- Model serving: `MODEL_CAPS/INFER/EMBED/RERANK`, `models.serve` grant (classes, ctx_max,
  allow_remote_context), `codex net model caps|infer`; a socket binding
  `models.<slot>.default = node.<alias>.models.<slot>` answers over the network with audit both sides.
  The stub is deterministic and weights never travel.
- `codex net share …`: shares as graph objects (mode `sync|upstream|downstream|read`, visibility
  `private|shared-with|common`), 128 KiB BLAKE3 block lists with a BLAKE3 root, per-share key
  (confidential = non-common; keyed-BLAKE3 keystream + tag), conflict copies
  `<path>.conflict-<node>-<epoch>`, tombstones, mirrors, `stash` to a blob-only node, `join/push/pull`.

## Codex network: foundation (M9.0-A, T160)

- Ed25519 node keys, base32 node ids and `name:founder` network ids; the roster is a signed,
  CID-addressed event log (a CRDT) — `add`/`remove`/`roles`/policy/peer — replicated by
  anti-entropy (`net sync`), with remove-beats-add and fresh-invite/fresh-key re-add rules.
- Pairing by short code (`codex net invite` → `xxxx-xxxx-xxxx`, `codex net join <code> --peer`),
  a loopback daemon (`codex net serve`), `net alias|unmount|remotes`.
- DRISL deterministic CBOR + codex CID, the DRISL-framed op protocol (HELLO, CAPS, ATTACH, GET,
  SET, TREE, STAT, ROSTER_GET/PUT, JOIN; parts B/C ops answer `E_NOT_IMPLEMENTED`).
- `node.<alias>.caps` and `node.<alias>.config.<path>` over the remote gate; signed capability
  catalog (`codex net caps`); per-node grants `net/peers/<node>.toml` (default deny, roots, user,
  confirm, expiry); hash-chained audit on both sides carrying the roster epoch.

## Shells, provider table and package managers (M5, T159)

- Shell rc adapters for zsh and bash (`codex-formats::bash`/`zsh`): parse a fixture into statements
  with byte ranges, byte-exact splices (set a variable, set an alias, remove a statement), W1/W3
  validation, load orders (`~/.zshenv` → … → `~/.zlogin`; `/etc/profile` → `~/.bash_profile` →
  `~/.bashrc`) and the ENV surfaces.
- `shell.installed`, `shell.endpoints`, `shell.config.{zsh,bash}`; `shell.default@layers` names the
  load-order layers with shadowed flags.
- The provider table (`~/.config/codex/providers.toml`, 11 ops): `provider.<op>` resolves the first
  present preferred tool (eza, bat, fd, dust, duf, procs, lsof, delta, glow, atuin, zoxide) or its
  fallback; `codex provider list` / `codex provider which <op>`.
- `pkg.default` (brew on macOS, apt on Debian), `pkg.search.<term>` with the catalogue source on
  every hit, and `pkg.nix.profile` exposing nix profile elements.

## Dev domain and containers (M7.5, T158)

- `dev` is a root domain: subdomains (`dev.lang.<id>`, `dev.build`, `dev.db`, `dev.web`,
  `dev.data`, `dev.docs`, `dev.shell`, `dev.edit`, `dev.files.<type>`, `dev.lsp`, `dev.pkg`) with
  TOML toolsets (default + optional), the OS dev baseline, tiers, coverage, PEP 668, LSP licences
  and the user-vs-agent edit views.
- `dev.files.<type>` is a structure view over the `fs` node (`codex get 'dev.files.md."README.md".headings'`);
  `dev.db` installs its whole default set on the first SQL query; `container` is its own root
  domain (`container.docker.ps`) whose mutations go through the write gate.

## Toolchains and grounding (M6.7, T157)

- Named layers (system, package, baseline, TOML extension families) with the canonical id grammar
  `platform[-arch][-distro]-pkgset[-ext[...]]`; `toolchain.<id>` cells carry `@layers`, `@pkg`,
  `@tools`, `@capabilities`, `@ext`, `@lock`.
- `codex toolchain use <id>` / `show` / `ext enable|disable|list` / `lock` / `gc` / `ground` /
  `cards`: enabling `ext[data]` runs the ensure chain (nix/brew), grounds each tool from its man
  page into a `tool.<bin>` card whose every field has provenance, confidence and the source span
  it was sliced from; `gc` removes exactly what this program installed.

## Intent compiler (M6.5, T156)

- `codex intent plan|run|verify|report|undo|list` compile a sentence to a grounded plan: the nouns
  are enumerated (count, bytes, sample, provenance), every verb resolves to a capability whose
  licence is a column, a missing tool (`jq`) becomes an `ensure` step, the dry-run names every
  enumerated item set, the plan executes through the M8.5 contract executor, postconditions verify
  against the authority (`Photos.sqlite` count), and undo is the reverse DAG.
- MCP: `intent.plan` `intent.run` `intent.verify` `intent.report` returning bounded evidence (≤ 20
  items per call).

## Contract and top-down resolution (M8.5, T155)

`codex-contract` carries the execution contract (§16): envelope, typed node kinds, result chain,
and lease arbitration (priority classes, write-set leases with TTL). `codex-slots` is the slot
resolver (§14): typed slots, deny sets, ranked candidates with a `2/5` counter, never a silent
pick. `codex-net` is the `net` root domain (§14.7): interfaces, routes, DNS, listeners (partial
unprivileged), conns, proxy, firewall, neighbours. CLI: `codex contract run|check|dry-run|status`,
`codex slot resolve path data --index …`, `codex plan "…"`, `codex get net.port.listen`.

## Sessions (M7.0, T140)

`codex daemon` journals sessions as `<state>/journal/session-<id>.jsonl` (0600, fsync per record;
records `{seq, ts, kind, text?}` with `seq` 1.. monotonic across restarts read from the file).
Socket ops: `session.open` (reopen an existing id at its last seq), `session.append`
(`step|output|note` → next seq), `session.resume` (replays records with `seq > since`, gap
`N-S`, `E_VALIDATION` if `since` is beyond the last seq), and `session.list`
(`[{id, seq, last_ts}]`). `codex daemon sessions [--json]` and
`codex daemon journal <id> [--since N] [--json]` read the journal directly from disk and work
with the daemon down; clients keep `since` and resume after a daemon restart with no lost or
duplicated records.

## Upgrade handoff (M7.0, T139)

`codex service upgrade [--to BIN] [--drain-timeout S] [--json] [--print]` hands a live daemon to a
new binary without losing a running job's output: prepare checks the target executable and
`codex daemon check`; drain rejects new `work` with `E_RETRY`/`retry_after_s: 1` while reads keep
answering and waits for the job to finish or checkpoints it at the drain budget; handoff writes
`<state>/handoff.json` and spawns `<to> daemon run --adopt` directly in M7.0 (the packaged manager
supervisor path is separate); verify waits ≤10 s for socket status and ≤5 s for `daemon check`
health (schema epoch not lower), then commits generation n+1 and removes `handoff.json`. A failing
new binary rolls back to the previous binary, resumes the same journal from the checkpoint
(`{"checkpoint":true,"seq":S}`, resuming at S+1), records `rolled_back: true` in
`upgrade.json`/`daemon.json`, and exits non-zero with `E_UPGRADE_ROLLED_BACK`. The minimal
`work`/journal seam in `daemon_cmd.rs` is explicit scaffolding until M6 owns the real job ledger.

```bash
codex service upgrade [--to PATH] [--drain-timeout 60] [--json] [--print]
codex daemon check               # one-shot JSON: version, schema_epoch/epoch, state_dir
```

## Crates

| Crate | What it is |
|---|---|
| [`codex-proto`](crates/codex-proto) | values, cells, facets, epochs, the §17.3 error catalogue |
| [`codex-graph`](crates/codex-graph) | resolvers and domains: `env`, `fs`, `bin`, `config`, `shell`, `pkg`, … |
| [`codex-formats`](crates/codex-formats) | the §7.3 `Adapter` contract and the JSON, TOML and fish adapters |
| [`codex-write`](crates/codex-write) | the write gate (§24.2), committer (§24.5), history and rollback (§24.6) |
| [`codex-lang`](crates/codex-lang) | the language front end: lexer, parser, AST with spans, canonical writer |
| [`codex-pkg`](crates/codex-pkg) | package catalogues: brew/nix/debian/arch/alpine ingests, cache store, refresh job (§13.5) |
| [`codex-cli`](crates/codex-cli) | the `codex` binary (`get`, `tree`, `set`, `rollback`, `pkg`, …) |

## Repository layout

| Path | What it is |
|---|---|
| `docs/implementation/` | the **normative** source: spec (`spec/edition.md` + `spec/sections/`), records (`records/{req,dec,q,nfr,sr}`), protocols `20`–`39`, plans, dispatch orders, index |
| `docs/design/` | generated for humans: six area tours, annexes, `research/` (95 reports `2-R1…2-R95`) |
| `docs/archive/` | frozen pre-reorg tree: older spec editions (v0.1 … v3.7.1) — provenance only |
| `crates/` | the Cargo workspace (M0 onward) |
| `benches/` | measurement harnesses and results (M0 cold start, M1 write path) |
| `harvest/` `eval/` `schemas/` | dataset harness, model measurement harness, data contracts |
| `models/` | the model domain in practice — **start at [models/models.md](models/models.md)**: roster, fit, usage, findings, benchmarks (SR-16) |
| `site/` | the GitHub Pages landing page (deployed by `.github/workflows/pages.yml`) |
| `tools/` | doc tooling (`tools/docs/{search,get,check,build,build_design}.py`) |
| `data/` | harvested data and cards — **git-ignored** |

## Documentation

| Document | What it is |
|---|---|
| **[Site](https://tmaone.github.io/codex-engine/)** | the one-page overview |
| **[docs/implementation/index/INDEX.md](docs/implementation/index/INDEX.md)** | the one-screen index: chapters, section chunks, record counts; start every doc query here |
| **[docs/implementation/spec/edition.md](docs/implementation/spec/edition.md)** | the specification, consolidated edition of **v3.14** (v3.13 + SR-11 … SR-16) — 37 chapters and annexes |
| [docs/implementation/plans/NEXT-STEPS.md](docs/implementation/plans/NEXT-STEPS.md) | the ordered plan and current state |
| [docs/implementation/plans/SCORECARD.md](docs/implementation/plans/SCORECARD.md) | the guide to measuring done: the idea, the seven measures, the rings, the carried ledger, what "done" means |
| [docs/implementation/plans/DEPENDENCIES.md](docs/implementation/plans/DEPENDENCIES.md) · [OPEN-ITEMS.md](docs/implementation/plans/OPEN-ITEMS.md) | library picks and open items |
| [docs/design/research/INDEX.md](docs/design/research/INDEX.md) | 95 research reports `2-R1…2-R95` |
| [CHANGELOG.md](CHANGELOG.md) · [CONTRIBUTING.md](CONTRIBUTING.md) · [RELEASING.md](RELEASING.md) | milestone log, conventions, how releases work |

```bash
python3 tools/docs/search.py "<terms>"      # ranked hits over records + spec chunks
python3 tools/docs/get.py §7.2              # a section (or §7, R42, D141, SR-12)
python3 tools/docs/get.py R1                # a requirement record
python3 tools/docs/check.py                 # coverage: undefined ids, duplicates
```

## Brand

The mark is **the symbol**: a rotated square (the cell) holding the prompt `›` with a subtle
cursor block to its right — the graph cell you type into. Palette: teal `#5fd3c4` (the cell),
lavender `#b3a6ff` (the prompt, the cursor, the nodes), ink `#0b0d10`. Every asset lives in
**[docs/assets/](docs/assets/)** with the usage rules in
[docs/assets/README.md](docs/assets/README.md): `symbol.svg` (dark/light/mono), `lockup.svg`
(horizontal lockup), `favicon.svg` / `favicon.ico` / `favicon-16|32|48.png`,
`apple-touch-icon.png`, `icon-192|512.png`, `og.png` (1200×630) — regenerate them all with
`python3 docs/assets/make_assets.py`.

## How the specification is written

Provenance marks in the text — **(binding Tn)** asserted by the owner in turn *n* of the source
conversation, **(adopted)** proposed and not objected to, **(spec)** added during synthesis — still
apply. The truth for a rule is its record (status) plus the section text; the latest edition
supersedes older ones, and nothing is lost (`docs/archive/` keeps every prior edition).

Review comments are most useful **against an ID** (`R6: this should also cover env -u`,
`D21: reject, one process only`, `Q16: close at L1`). See [CONTRIBUTING.md](CONTRIBUTING.md).

## Roadmap

Milestones are proposals; the exit criterion is the gate, not the week (spec §18, Annex D).

| M | Name | One line |
|---|---|---|
| M0 | Addressable core | `codex get env.PATH --json`, `codex tree fs.~ --depth 2` on macOS and Linux, cold, ≤ 80 ms |
| M1 | Write path | block-anchored, validated, atomic, reversible edits with snapshots, `@prev`, rollback |
| M1.5 | Language core | `codex-lang` parser/evaluator; functions as nodes; `fn.user.*`; L0–L1 |
| M2 | Discovery (lexical + fuzzy) | tantivy index + path dictionary, `recall`, redaction |
| M2.5 | Layers, components, context, switches | `@layers`, `comp.*`, `ctx.*`, `@switches` for the top 30 binaries |
| M3 | Semantic tier | lazy embedder, 1-bit sidecar, hybrid RRF, blue-green rebuild |
| M4 | Agent surface | `rmcp` stdio bridge, grants, audit, confirm tokens |
| M5 | Machine coverage | zsh/bash adapters, brew/apt/nix, shells, TUI 3-pane |
| M6 | Routines and polish | jobs as nodes, cron, reranker flag, seed, `codex-elevated` |

The remaining milestones (M5.5, M5.5b, M5.7, M5.9, M6.5, M6.7, M7.0, M7.5, M8.0, M8.5) are in
spec Annex D; [CHANGELOG.md](CHANGELOG.md) records what closed and when.

## Contributing and commits

Conventions — commit format, how a specification iteration is made, what never changes in place —
are in [CONTRIBUTING.md](CONTRIBUTING.md). Changes to the design are versioned **files**, not edits
to a released one; the latest edition supersedes, and prior editions live in `docs/archive/`.

CI (`.github/workflows/ci.yml`) runs `fmt`, `clippy -D warnings`, `test` and `build` on
**ubuntu-24.04 and macOS**, plus a docs job that rebuilds the generated views and fails when they
are not committed as built.

## Licence

Dual-licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT licence ([LICENSE-MIT](LICENSE-MIT))

at your option. Contributions are accepted under the same terms.

---

*This repository contains documentation and harness code. It names third-party tools and cites
their licences in the course of research; no third-party code is included.*

## Config palette and secrets vault (ORD-150, T154)

- `codex config get|set|list|defaults|edit|reset|schema` — a section palette over the config
  stack: `agents, daemon, elevated, experimental, jobs, mcp, models, network, pkg, ui`; each value
  is typed, carries its default, and shows its source (owning file, `CODEX_<SECTION>_<KEY>` env, or
  default); defaults are omitted unless `--all`; `--json` documents are schema-tagged.
- `codex secret init|set|get|list|rm|recover|rotate-password|unlock|forget|export|import` — the
  `~/.codex/.secrets` vault (dir 0700, file 0600): Argon2id (m=64 MiB, t=3, p=4) → HKDF-SHA256 →
  AES-256-GCM DEK wraps (password, BIP39 12-word recovery, auto-unlock key in the OS credential
  store), entries sealed with XChaCha20-Poly1305. The codex daemon unlocks at start (store → tty →
  `CODEX_SECRET_PASSWORD` → locked), holds the DEK for its lifetime, serves `vault.get` over its
  socket (`--via-daemon`), and zeroizes on stop. `codex_secrets::keychain::{get,set,delete}` is the
  one credential-store helper (macOS `dev.codex.engine.*` items). `tests/CONFIG-SECRETS-EXIT.md`.

## Keychain node keys, roster verbs, workspace sets, mounts (M9.0-C, T163)

- Node keys live in the OS credential store (service `dev.codex.engine.net.<node>`, pointer item
  per state dir) via `codex_secrets::keychain`; the 0600 file `net/node.key` is a fallback with a
  warning (`CODEX_NET_KEYSTORE=file` pins it); `codex net status --json` reports `keystore`.
- `codex net remove <node>` (signed remove; the daemon refuses non-members immediately),
  `codex net reauth <node>` (fresh invite; the node rejoins with `codex net join … --fresh-key`),
  `codex net leave`.
- Workspace sets: `codex net share create <name> --path $HOME --kind workspace --home-path <rel>
  … --require-replicas N` (never public; ≥1 path; ≥1 replica); `codex home attach <set> --from
  <alias> [--path <rel>]` restores the paths under `$HOME`, verifies every file's BLAKE3 root
  against the manifest, and records `home/attach-<set>.json`.
- `codex mount <alias>[:<prefix>] [<mountpoint>] [--plan]` / `codex mount --list` / `codex unmount`
  — mount plan per platform (macOS FSKit primary, FUSE-T fallback, Linux fuse3); with no driver
  the command explains itself and the address layer (`node.<alias>.*`) still works.
  `tests/M9.0-C-EXIT.md` (iroh transport carried).

- **iroh transport (M9.0-C row 1, T163b)**: `codex net serve --transport iroh [--no-relay]` binds an
  iroh 1.7.0 endpoint keyed by the node key (endpoint id = node id) and writes the ticket
  (`iroh:{node, endpoint}`) to `--port-file`; `codex net join <code> --peer iroh:…` dials it;
  `codex net status --json` reports `transport` + `ticket`. `CODEX_IROH_LOCAL=1` or `--no-relay`
  selects local-only mode (no relay, no discovery, loopback addresses) for tests and offline
  networks. The loopback transport is unchanged.

## Federation, the M9.0 acceptance battery, adversarial sweep (M9.0-D, T164)

- `codex net peer add <network-id> <node-id> --grant <capability>… [--ask <capability>…]` signs a
  peering record (roster event, CID-addressed): `--grant` exposes capabilities of this network to
  that network, `--ask` names the capabilities this network may ask of it. `net peer list`,
  `net peer revoke <network-id>`; `net peer bind --alias --node --addr` is the plain alias binding.
- Every foreign request is refused unless the peering exposes the capability (`E_GRANT_DENIED`)
  and is audited on both sides with the peering record id and the roster epoch.
- `codex net serve --transport libp2p` runs the libp2p federation path (TCP + Noise + yamux,
  `/codex/1`, ticket `libp2p:/ip4/127.0.0.1/tcp/<port>/p2p/<peer id>`); direct loopback peering
  only — relay, DCUtR, AutoNAT and rendezvous are carried.
- `tests/M9.0-EXIT.md`: the Annex D M9.0 acceptance battery, the adversarial/fuzz sweep and what
  is carried. Record D298.

## Nix hosts (SR-13, T165)

- `config."<file>.nix".<path>` reads `.nix` sources through the read-only `tree-sitter-nix` 0.3.0
  reader (`codex-formats::NixAdapter`, `writable: false`): `services.nginx.enable`,
  `programs.git.userName`, nested attribute paths, lists; a write into a `.nix` file is refused
  (`E_UNSUPPORTED_FORMAT`, never modified).
- `codex get sys.nix.family` (plus `sys.nix.{nixos,nix_darwin,home_manager,package_manager,
  evidence,profile_bins}`) reports the Nix host family: `nixos`, `nix-darwin`, `home-manager`,
  `package-manager` or `none`; `bin` also scans the nix profile bin directories.
- `codex pkg options --module <file.nix> --ingest` parses `options.<path> = lib.mkOption { … }`
  modules into `pkg.nix.option.<path>.{type,default,example,source,description}` (the §13.8 parse
  step, no nixpkgs options.json needed). `tests/SR13-EXIT.md`; record D299.

## Terminal workspace (M5.5, T166)

`codex tui` opens the workspace (§21): a pane tree with splits/zoom/tabs and a `codex`/`tmux`/
`zellij` key map, host panes relayed through `portable-pty` and rendered by a `vt100` emulator
(handover when the emulator cannot represent the output), data-driven micro-panes with five
built-in triggers (`ports.new_listener`, `proc.exit`, `search.progress`, `git.state`,
`diff.pending`), the two bars from the segment registry, the find modal (executables, configs,
paths & files, sessions; nucleo ranking; dot narrowing; inline edits committed through the write
gate), the prompt with ghost text and a popup where Enter never accepts the ghost, the jobs
sheet, and themes with an AA contrast lint.

Headless modes for tests and CI: `codex tui --triggers`, `--keys`, `--theme-lint`,
`--snapshot 120x30 [--theme NAME] [--preset NAME] [--widgets cpu,mem,disk] [--ascii]`.

## Session journal and metrics (M5.7, T167)

`codex session` drives the journal (§22): `new` (one file per session under the session root —
`--root`, `$CODEX_SESSION_DIR`, `$CODEX_STATE_DIR/sessions`, else `~/.local/state/codex/sessions`),
`append <id> <kind> [text]`, `close`, `list`, `find <query>`, `show <id> [--card|--json|--ascii]`,
`check <id>`, `reindex`, `preamble [--cwd] [--verb]`, `export <id> <out>`. Each file starts with a
fixed 8 KiB card slot (header, outline, entities, counts, summary, footer reference) rewritten in
place, followed by append-only JSONL records with a BLAKE3 `prev_hash` chain and a close footer
`{end, records, digest}`; a missing footer or a torn last line still reads as a prefix. The card
is replayed alone for a 200-step session.

The TUI side: glyph and border tokens (§21.13, `glyphs.rs` — Unicode and ASCII tiers, border
families and the token table), `@hist` rings (`hist.rs`: 120 samples of a `u8` percent, braille
sparkline, block fallback, hairline gauge) and three metric widgets (`metrics.rs`: cpu, mem,
disk io — sampled only while a widget is open: cpu/mem at 1 Hz, disk io at 5 s; measured ~1 µs per
cpu sample, ~1.1 ms/s for the full set), the find modal's fourth section (sessions) and the
session echo view (`session.rs`), plus the ASCII profile folding every screen (`--ascii`).

## Depth, pointer, fonts and themes (M5.5b, T168)

The layer compositor (§21.16): six layers (`bars` › `notify` › `modal` › `popup` › `dock` ›
`grid`) with a tonal scrim blended toward the theme background (`modal` α 0.55, `popup`/`dock`
α 0.35) applied cell-by-cell by the render pass — the two bars are never covered or dimmed.
Floating panes (`dock`) are z-ordered; a click raises one within its layer. A foreground job
holding the prompt dims the grid at `depth.job_alpha` (default 0.35) after a 100 ms wait, never
the bars, the prompt/echo pane, hosted panes or the job's own float. Surface gradients
(`gradient.rs` in `depth.rs`) take `{from, to, dir, max}` chrome tokens, render flat when ΔE < 8,
and degrade truecolor → 256 → flat at 16 colours.

The view strip (`views.rs`): `work`, `sessions`, `jobs`, `metrics`, `planes` on the top bar's left
cluster, the active tab marked by fill, bold and a glyph; `Alt+1…9`, `Ctrl+Shift+Tab` /
`Ctrl+Shift+BackTab`, `:work` / `:view <name>`, or a click switch.

The pointer (`mouse.rs`): reporting exactly `?1000h ?1002h ?1006h` (never `?1003h`), SGR
decoding, a hit list built during render (`Hit { rect, layer, z, id }`), click-on-release in the
same region (a drag after one cell is not a click), a click on the scrim outside a modal is its
backdrop action, and every action has a key equivalent.

Glyph tiers (`glyph_tier.rs`): `nerd` → `unicode` → `ascii`; `:glyphs test` renders the table,
switches the tier, asks "do you see icons or boxes?" and runs the `ESC[c ESC[6n` width probe
(150 ms) — the answer is final (`i` / `a` / `Esc` cancel). Fonts (`fonts.rs`): 15 families + the
Symbols Nerd Font Mono face with licences and candidates; `codex fonts install` offers, and
copies nothing without `--yes`.

Themes: the six curated built-ins (`catppuccin-mocha`, `gruvbox-dark`, `nord`,
`tokyo-night-night`, `rose-pine`, `solarized-dark`, palettes from the theme bench, roles derived
and clamped to WCAG AA), `terminal` (derived from the terminal's OSC 10/11/4 palette, clamped the
same way), `mono`; `codex theme list|check`, and `:theme <name>` live.

Headless flags: `codex tui --snapshot WxH [--view NAME] [--glyph-tier nerd|unicode|ascii]

## Convergence A: shell/env adapters, intent builtins, runners, leases (T170)

**Shell rc adapters** (`codex-formats/src/shell_adapter.rs`): `ZshAdapter` and `BashAdapter`
implement the §7.3 `Adapter` trait (parse → plan → resolve → splice → validate W1/W3), with anchor
kinds `shell_statement`, `shell_statement_remove`, `shell_append_line`; the shared write path is
`codex_formats::plan_adapter_write` → `commit_adapter_write` (root containment, `--allow-outside-state`
consent, CAS on the base hash, atomic rename preserving mode). `codex set shell.zsh.config.PATH`
(or `shell.config.zsh.…`), `shell.bash.config.PATH` and `config."~/.zshrc".PATH` write through it;
`codex set … --dry-run` renders the adapter, anchor and hashes.

**ENV configuration surfaces** (`EnvAdapter`): `/etc/environment` and `environment.d/*.conf`
(`NAME=VALUE`, `#` comments, double-quoted escapes), anchors `env_value`, `env_append_line`,
`env_line`; writes are refused (`E_UNSAFE_PATH`) unless the caller consents with
`--allow-outside-state`.

**`codex-lang` intent builtins** (`codex-lang/src/{host.rs, stdlib.rs}`, `codex-cli/src/run.rs`):
`intent.plan(s)` → the plan cell (JSON map: `id`, `state`, `plan`, …), `intent.verify(id)`, and
`intent.run(id)` behind the host's write grant (`--dry-run` is read-only and refuses it).

**Intent facets** (`codex-proto` `Facet::{Text, Actors, Goal, Objects, Constraints, Success,
Plan, State, Report, Confidence}`; `codex-intent/src/cell.rs`): `intent."<id>"@goal` resolves
through the facet; the value-field path `intent."<id>".goal` is unchanged.

**On-demand runners** (§15.4, `codex-intent/src/capability.rs`, `plan.rs`): the ensure chain is
`present → on-demand → package-manager → cannot` and is recorded on `Capability.chain`. When the
tool is absent and a runner is on PATH (`nix run`, `uvx`, `npx`, in that order) the install spec is
the runner (`nix run nixpkgs#<pkg> -c`, `uvx <pkg>`, `npx --yes <pkg>`) and the plan's ensure step
reads `ensure \`rsync\` on demand via nix run (rsync)`.

**Intent leases** (§28.2, `codex-intent/src/lease.rs`): `plan_lease_keys` compiles the write set
(`write:<destination>`, plus `dst`/`out`/`dir` args) into an arbiter lease with a TTL
(`LEASE_TTL_SECS = 120`) and a monotonic fencing token. `intent.run` acquires the lease before
executing and releases it after; a colliding intent fails with `E_BUSY` naming the holder, and the
record keeps `blocked_by` and `lease`.

## Planes, env chains, glyph grammar, 25 themes (M5.9, T169)

**Planes** (`codex-graph/src/planes.rs`): a `PlaneSet` models the ordered planes of §10.1 —
`system`, `user-login`, `user-shell`, `program`, `daemon`, `agent:<id>` | `shell`, `universal`,
`session` — and `chain(var)` folds them into the chain rows of §10.2 (`● inherited`, `+ added`,
`~ amended`, `✕ unset`; `←` when a higher plane replaces the value). The `user-login` launchd dict
and `user-shell` are separate rows. `codex env env.TMPDIR@chain` (also `codex get env.TMPDIR@chain`,
`codex env TMPDIR --chain --plane user-login`, `--fixture FILE`) prints the chain; `codex env`
prints the effective map with secrets masked.

**Plane view** (`codex-tui/src/planview.rs`, `viewport.rs`): the three-pane viewport (sidebar of
planes and definitions, grouped variable tree, detail); groups per §10.6 (path & temp, identity,
locale, XDG, SSH/agent, proxy/network, package managers, toolchains, editor & pager, terminal,
secrets, other); each variable row carries its mark, state and `← from <plane>`; an agent plane is
one sidebar row; `bin:<cmd>` rows under `definitions` show the discovery card. `Enter` opens the
edit modal (`before` / `after` columns), `Enter` stages the edit, `Ctrl+S` commits through the M1
write gate (`plan_write` → `commit_request`); a target outside the root is refused with the gate's
error and `Ctrl+Y` records consent. `d` opens the chain (`env.X@chain`), `Space` folds a group.

**Discovery cards** (`codex-graph/src/env_card.rs`): 12 curated binaries (rg, git, ssh, cargo, brew,
fish, less, tmux, man, curl, codex, edit) with doc, type, default, tier and sources; four tiers
`documented › verified › observed › inferred`, merged by best tier and unioned sources; JSON cards
load from a directory (`--cards DIR`, `bin.<cmd>.env[.VAR]` cells with `@desc`/`@type`/`@source`/
`@tier`/`@secret`). `codex env bin.rg.env` and `codex env bin.rg.env.RIPGREP_CONFIG_PATH` print the
card and an entry with its tier.

**Glyph grammar** (`codex-tui/src/grammar.rs`): the single meaning table (§21.13.2) with `unicode` /
`blocks` / `ascii` columns, the safety bans (§21.13.1: emoji presentation, ZWJ/VS16, keycaps, PUA,
enclosed alphanumerics, roman numerals, text-default-to-emoji), `audit()` (every tier clean, every
glyph one codepoint), and `:glyphs test` recording CPR widths — a sample that advances two cells is
missing and names its fallback (Menlo's missing braille → `blocks`). State marks follow §21.13.2:
`✓ ! ✕ ● ◇`.

**Themes**: the 25 curated ids of §21.18.3 (R91, D59) — vesper, kanagawa-wave, flexoki-light,
flexoki-dark, synthwave-84, rose-pine, everforest-dark, catppuccin-mocha, synthwave-everything,
gruvbox-dark, rose-pine-moon, rose-pine-dawn, oxocarbon, tron-legacy, gruvbox-light,
catppuccin-latte, cyberpunk, nord, kanagawa-lotus, neon, tokyo-night-night, tokyo-night-day,
everforest-light, solarized-dark, one-dark — palettes from the theme bench (`tron-legacy` from the
fetched fan palette, CC BY-NC-SA credited), roles derived and WCAG-clamped with a derived muted;
`codex theme check` passes for all 25.

**Location cursor** (`codex-tui/src/cursor.rs`): two notations (§21.20; SR-09) — graph dots
(`sys.devices`, `▦`) and fs slashes (`~/codex-engine`, `▸`) — with the prompt prefix (`▸ ~/x ❯`,
`▦ sys.devices ❯`, `▦ sys.devices · ▸ ~/x ❯`, ASCII `f`/`g`), the REPL tree block, `parse_notation`,
`resolve_location`, `is_graph_address`.

```
codex env [EXPR] [--chain] [--plane P] [--planes] [--fixture FILE] [--cards DIR] [--ascii]
codex env set NAME=VALUE --file config.toml --root DIR [--plane program] [--yes] [--allow-outside] [--dry-run]
codex tui --planes FILE [--cards DIR]   # opens on the planes view
```

[--glyphs-test] [--theme NAME] [--ascii] [--widgets cpu,mem,disk]`.

## Convergence B: ensure managers, man macros, licences, content-hash cache, dev ensure plans, Nix installer, verb jobs (T171)

- **Ensure chain per manager** — `codex_intent::manager_install(manager, package)` renders the install
  argv, dry-run preview and uninstall argv for `brew` (`install -n`), `nix` (`nix-env --dry-run -iA
  nixpkgs.<pkg>`), `apt`/`apt-get` (`install -s`), `dnf` (`install --assumeno`) and `pacman` (`-S --print`);
  the ensure step uses it and keeps the spec argv for an unmodelled manager. Manager detection probes
  `brew`, `nix`, `apt-get`, `dnf`, `pacman`. The ephemeral `nix run` offer is `InstallSpec::is_ephemeral()`
  and its plan step records "never cached as installed" (R29).
- **Man `.TP`/`.IP` options** — grounding reads option paragraphs from the man macros (tag line after its
  font macro, description lines up to the next macro), deduped with the `--help` scan.
- **Extension licences** — every family TOML carries `licence` (`mixed`) and a `[licences]` table;
  `Family::licence_of(tool)` returns `unknown` explicitly when not recorded.
- **Content-hash cache key** — `CardStore::is_fresh_by_hash`; a fixture probe reuses the card only when
  the probe's `content_hash` and path match, so a changed help/man file re-grounds with the same mtime.
- **First-start system probe** — `codex_toolchain::probe_system` (PATH only); the daemon records a
  `system-probe` job run once per state root (marker `first-start-probe.json`) and audits it.
- **dev ensure plans** — `codex get dev.<subdomain>.ensure` is a dry-run plan naming the manager and the
  argv for each missing default tool of the subdomain; `codex get dev.baseline` is the OS baseline plan
  (report only, elevation stated). Container `limits` are `reported` when `<runtime> info --format
  '{{json .}}'` answers with `NCPU`/`MemTotal`, else `partial`.
- **Nix installer / `writes[]`** — `codex get pkg.nix.installer` reports `nix_present`, the
  `/nix/receipt.json` receipt and the offer (receipted `nix-installer` first, scripted curl path named,
  gated); option records carry `writes[]` (`NixWrite { kind, target, value }`) from `options.json`.
- **Verb-sequence jobs** — `jobs.toml` entries may carry `verbs = ["…"]` instead of a shell `command`:
  `codex job run <name>` evaluates the sequence through the codex-lang resolver `codex run` uses, records
  the run, and audits it.

## Models (T142): `codex-models`, the embedder contract, `OrtEmbedder` on bge-small-en-v1.5 (CPU only)

- `codex_models::ModelRuntime`: `embed(batch) -> Vec<Vec<f32>>` (L2-normalised), `contract()`,
  `contract_hash()`, `state()` (`loaded`, `last_used_unix`, `loads`, `unloads`, `idle_unloads`),
  `tick(now)` (idle unload after 300 s), `unload()`, `degradation()`, `available()`.
- `EmbedderContract` (data): `{model_id, file_sha256, dims 384, pooling "cls", normalise true,
  max_length 256 (≤ 512 hard max), truncation "tail", batch 32, query_prefix "", doc_prefix "",
  quant "int8"}`; `canonical_json()` → `contract_hash()` = blake3 hex; any field change mints a new
  namespace. Padded length = multiple of 8 (fixed padding class), clamped to `max_length`.
- `OrtEmbedder`: `ort = "=2.0.0-rc.15"` exact, CPU execution provider, `intra_op` threads from
  `OrtConfig` (default 4), no custom ops, BERT WordPiece tokenizer from `tokenizer.json`, CLS
  pooling; lazy load on first embed; missing model / sha256 mismatch / missing tokenizer → recorded
  degradation (`semantic off`, `embed` → `Err(Unavailable)`), never a startup error.
- Model dir: `CODEX_MODEL_DIR` → `<config_home>/models` → `~/.cache/codex/models`, model at
  `<root>/bge-small-en-v1.5/{model.onnx,tokenizer.json}` (a root holding `model.onnx` directly is
  accepted); `file_sha256` verified when present.
- `TinyEmbedder`: deterministic blake3 hash vectors (its own `tiny-hash-384` contract) for hermetic
  tests.
- Probe: `codex embed [--json] [--tiny] <text>…` (contract hash, dims, state, elapsed ms, norm and
  head per vector; a degraded embed prints `degraded: semantic off — <reason>` and exits 0).

## Status — release hardening (T173, ORD-169)

- **Milestones delivered**: M0 · M1 · M1.5 · M2 · M2.5 · M3 T142 (`codex-models`: CPU-only
  `OrtEmbedder` on bge-small-en-v1.5, contract hash `d4e556f5…`, lazy load, 5-minute idle unload)
  · M4 · M5 (M5.5 · M5.7 · M5.9: TUI workspace, journal, planes, 25 themes) · M6 (M6.5 · M6.7)
  · M7 / M7.5 (providers, dev) · M8.0 / M8.5 (network, pkg/nix) · M9.0 · Convergence A and B.
  **1,152 workspace tests**; records up to D306.
- **Cold start (Annex I ≤ 80 ms for `codex get`)**: **58.7 ms median** `codex get env.PATH` on
  macOS arm64 (was 292 ms — the eager `NetResolver` snapshot spawned `ifconfig`/`netstat`/`scutil`
  on every CLI start; it is lazy now); `--version` / `--help` 9 ms. Numbers and method:
  `benches/RELEASE.md`; the bench is `benches/startup_bench.py`; `CODEX_STARTUP_TIMING=1` prints
  a per-resolver breakdown on stderr. Linux is measured by the `gates` job in
  `.github/workflows/release.yml` (ubuntu-24.04 runner).
- **Release build + packaging**: `cargo build --release -p codex-cli`; the `release` workflow on
  tag `v*` (gates → 4 targets → tarballs + sha256 → draft GitHub Release); `install.sh` downloads,
  verifies the sha256 and installs to `~/.local/bin`; `codex --version` reads the version from
  `Cargo.toml`.
- **Fuzzers**: `crates/codex-fuzz` — seeded, bounded (1,500 cases), time-capped (5 s) targets that
  run in `cargo test` for DRISL decode, op-protocol message decode + framed stream, shell rc
  parse (POSIX/zsh/bash/fish), config adapters (json/toml/nix) and path parse; every payload
  returns a value or a typed error — no panic found.
- **Docs site**: `site/index.html` status table and the surface list (graph/write gate, language,
  intent, toolchain, dev, packages, network, TUI, models, routines).
- **Side-sprint S1 (darwin capture)**: the `brew` owner branch added to
  `harvest/vm/in_vm_provision_langs.sh`; `harvest/vm/provision_langs_darwin.sh` ran the normalized
  list on this macOS host (Homebrew/CLT): 53 present / 35 absent in
  `data/vm/langprov/darwin/out/meta/dev_langs.tsv` (git-ignored).
