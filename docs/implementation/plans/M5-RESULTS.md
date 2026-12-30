# M5 — Machine coverage: sign-off (2026-12-30)

**Status:** closed · **Order:** ORD-155 (T159) · **Tests:** 980 passing · **Exit:** `tests/M5-EXIT.md`
**Decisions:** D293

## What landed

| Piece | Where | Note |
|---|---|---|
| Shell rc engine + zsh/bash adapters | `crates/codex-formats/src/{bash.rs, zsh.rs}` | statement parse with byte ranges (comment/blank/assignment/export/alias/function/source/other), plan_set/plan_alias/plan_remove, resolve_range, validate; zsh load order (SR-12); default shells fish/zsh/bash/sh |
| Shell domain | `crates/codex-graph/src/shell.rs` | `shell.installed`, `shell.endpoints`, `shell.config.{zsh,bash}`, load-order `@layers` |
| Provider table | `crates/codex-graph/src/provider.rs` + `providers.toml` (11 ops) | builtin table + user file, prefer → fallback → native, `provider.<op>` sub-cells (`.tool`/`.argv`/`.tried`, `status` carries the layer) |
| pkg coverage | `crates/codex-pkg` | `pkg.default` at root, `pkg.search.<term>` (hits name their catalogue source + sources list), `pkg.nix.profile` from `nix profile list --json` |
| Tests | `codex-formats/tests/shell.rs` (6), `codex-graph/tests/m5_shell.rs` (3, injected Debian+macOS hosts), `codex-cli/tests/m5_cli.rs` (5), `layers.rs` pinned children updated | acceptance rows |

## Annex D criteria

1. `shell.default` correct on this Mac and a Debian box (injected host) — PASS
2. `pkg.default` correct on this Mac and on Debian (seed + `CODEX_DEFAULT_MANAGER=apt`) — PASS
3. `pkg.search` answers with a named source — PASS
4. zsh/bash adapters parse and splice-edit a fixture rc file byte-exactly — PASS
5. `shell.default@layers` and `provider.<op>` resolve — PASS
6. TUI viewport (R24, R17 UI parts) deferred to the TUI family (D281)

## Carried (recorded in the order RESULT)

- zsh/bash adapters are standalone contract types (parse/plan/resolve/validate), not
  `codex_formats::Adapter` impls — wiring into the shared write path (Document/Cst is
  `pub(crate)` in document.rs) is carried.
- `dash` is POSIX sh (bash adapter); csh/ksh/tcsh listed with `adapter: none`.
- ENV config surfaces reported, not written (no new gateway op).
- Debian shell leg: injected Host in a graph test; Debian pkg leg via `CODEX_DEFAULT_MANAGER`.
- `pkg.default`/`pkg.search.<term>`/`pkg.nix.profile` are resolve-only; `pkg.nix.profile` shells
  out to `nix`.
- Provider resolution is a PATH probe; malformed user file ignored; no `@resolved` facet.

## Next

M9.0 in three orders: ORD-156 (T160) part A — network foundation; then B (dispatch, model
serving, shares) and C (mounts, home attach, federation, full acceptance).
