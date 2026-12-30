# ORD-155 — T159: M5 — Machine coverage: shells, adapters, provider table

status: queued → dispatch after M7.5 verified · milestone: M5 (v0.x) · refs: Annex D M5 row
(zsh/bash adapters, `pkg` brew/apt/nix, shells + endpoints, provider table; TUI lands with the
TUI family M5.5–M5.9 — R24 deferred); R13, R15, R16, R17, R22, R24, R26; SR-12 (shells by
default: fish, zsh, bash, sh; shell is a load-order domain); spec §7.3 (adapters), §7.5
(domains), §7.7 (provider table), §7.8 (resolution layers), §10 (shell config surfaces);
deliverable `tests/M5-EXIT.md`

## Goal
**Machine coverage**: zsh/bash/POSIX-sh shell adapters beside the fish adapter (parse, edit,
write), the `shell` domain as a load-order domain with endpoints, the provider table
(`providers.toml` → modern utilities routable, R26), `pkg.nix` as a first-class manager (profile
elements, R22), and `shell.default`/`pkg.default` correct on macOS and a Debian box. CPU-only,
no network, no model.

## Scope (allowed paths)
`crates/codex-formats/src/{zsh.rs, bash.rs}` + lib (adapters), `crates/codex-graph/src/shell.rs`
(load-order domain + endpoints) and a `provider` resolver (or `crates/codex-graph/src/provider.rs`),
`crates/codex-pkg` only where nix profile exposure needs a seam (`pkg.nix` profile elements),
`crates/codex-cli/src/{shell_cmd.rs, provider_cmd.rs, cli.rs, main.rs}` (if CLI verbs are added),
`crates/codex-cli/tests/*`, `README.md`, this order, `plans/NEXT-STEPS.md`, `tests/M5-EXIT.md`.
No `unsafe`; no `unwrap`/`expect` in library code; no literal secret-shaped strings; no network;
tests in temp `HOME`/`XDG_CONFIG_HOME`/`CODEX_CONFIG_HOME`; never edit the real shell rc files.

## What to build

### 1. Shell adapters (§7.3, SR-12 §1, R15–R16)
- `ZshAdapter` and `BashAdapter` in `codex-formats` beside `FishAdapter`: parse the rc files,
  byte-exact splice edits (add/remove/set a variable, alias, function, source line), preserving
  comments and formatting; the same `Adapter` trait contract (op/range/resolve/validate) as fish.
- Default shells: **fish, zsh, bash, sh (POSIX)**. `dash` is POSIX `sh` (read-only is fine);
  csh/ksh/tcsh out of the default set (SR-12 ruling 1).
- Files: zsh load order `~/.zshenv` → `/etc/zsh/zshenv` → `/etc/zsh/zprofile`/`~/.zprofile` →
  `/etc/zsh/zshrc`/`~/.zshrc` → `~/.zlogin`/`~/.zlogout` (per SR-12 load order); bash:
  `/etc/profile` → `~/.bash_profile` | `~/.bash_login` | `~/.profile` → `~/.bashrc` (when interactive).
- ENV config surfaces (SR-12): `/etc/environment`, `environment.d/*.conf`,
  `~/.config/environment.d/*.conf`, `/etc/paths`, `/etc/paths.d/*` as read/write surfaces
  through the existing gateway.

### 2. Shell domain as a load-order domain (§7.8, SR-12 §2, R15)
- `shell.<name>` cells: `shell.default` (login shell via `dscl`/`getent`), `shell.installed`
  (from `/etc/shells` + `$PATH`), `shell.<name>.config.*` etc.; `@layers` naming the precedence
  (which file won, which layers contribute) per §7.8.
- Shell endpoints: the interactive/login entry points the domain exposes for a tool call
  (login shell resolution, `SHELL`/`PATH` inheritance from the planes).
- Keep the existing fish adapter and `comp.fish` surfaces working (M2.5).

### 3. Provider table (§7.7, R26)
- `~/.config/codex/providers.toml` (`[ops.<op>] prefer/args/fallback` for list, view, find, du,
  df, ps, ports, diff, preview.md, history, jump, …): resolve each op to the first present
  preferred tool (else fallback chain, else native) with its args; expose as cells
  (`provider.<op>` / `provider.<op>@resolved`), and a CLI to inspect/set (`codex provider list`,
  `codex provider which <op>`).
- Modern utilities are **routable, not replaced**: standard verbs map to eza/bat/fd/rg/… when
  present; the table is data, never a hard dependency.

### 4. Nix first-class manager (R22) and pkg coverage (§13.5–§13.6, R22, R13)
- `pkg.nix` exposes profile elements (`nix profile list` JSON/text) and store paths; nix is a
  first-class manager beside brew/apt (the M8.0 catalogue already ingests nix meta).
- `pkg.default` correct on macOS (brew) and a Debian box (apt) — the Debian leg through the
  seed store in tests; `pkg.search` answers with a named source.
- `@tier` on every node (R13) holds for the new cells (tiers as the existing resolvers).

### 5. Deferred
- TUI viewport/inspector/ghost (R24, R17 UI parts) — TUI family (M5.5–M5.9) per D281.

## Acceptance (Annex D M5)
1. `shell.default` correct on this Mac and a Debian box (seed fixture in tests);
2. `pkg.default` correct on this Mac and a Debian box;
3. `pkg.search` answers with a named source;
4. zsh/bash adapters parse and splice-edit a fixture rc file byte-exactly (round-trip);
5. `shell.default@layers` names the load-order layers; `provider.<op>` resolves a preferred tool
   or its fallback;
6. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged, 966 at M7.5);
   `tests/M5-EXIT.md` (tables + smoke); `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK
