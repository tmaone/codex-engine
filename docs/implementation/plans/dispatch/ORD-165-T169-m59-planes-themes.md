# ORD-165 — T169: M5.9 — Planes, env cells with chains, glyph grammar, 25 themes

status: queued · milestone: M5.9 (v0.6, TUI family — closes the family) · refs: Annex D M5.9 row;
R91–R104; spec §10 (configuration planes; §10.6 the plane view), §21.13 (glyph grammar + safety
bans), §21.18 (themes), §21.20 (location cursor); also absorbs M5's deferred **3-pane viewport**
(R24) and the dual traversal notation (SR-09 draft: graph dots, fs slashes — implement the
cursor's two notations as §21.20 defines them); follows ORD-164 (M5.5b); deliverable
`tests/M5.9-EXIT.md`

## Goal
**Planes, env cells, glyphs, themes**: the plane model + view (sidebar/tree/edit modal), **env
cells with chains** (`env.TMPDIR@chain`), write mechanisms with consent, per-binary env discovery
cards, the glyph grammar + safety bans, the **25-theme set** + derived muted, the M5 3-pane
viewport, and the location cursor with its two notations.

## Scope (allowed paths)
`crates/codex-tui/**`, `crates/codex-graph/**` (env-cell chains / `bin.<cmd>.env` if not already
there), `crates/codex-cli/src/{*.rs, tests/*}`, `README.md`, this order,
`plans/NEXT-STEPS.md`, `tests/M5.9-EXIT.md`. No `unsafe`; no `unwrap`/`expect` in library code;
no literal secret-shaped strings; temp state only; writes go through the M1 gate only.

## What to build (Annex D M5.9 row)
1. **Plane model + view**: planes (§10) in the sidebar/tree, an edit modal; the M5 3-pane
   viewport (R24); the location cursor with graph-dot and fs-slash notations (§21.20).
2. **Env cells with chains**: `env.<var>@chain` — the full precedence chain (the 4-row
   `env.TMPDIR@chain` incl. user-login vs user-shell), each layer named with its file/plane.
3. **Write mechanisms with consent** (§10.6): editing a program-plane value stages and saves
   through the write gate (confirm outside roots; refusal paths shown).
4. **Per-binary env discovery cards**: `bin.<cmd>.env` resolves with its tier; per-binary env
   facts from the discovery cards.
5. **Glyph grammar + safety bans** (§21.13): the grammar, the safety bans (no ambiguous-width /
   control glyphs; ASCII fallback), `:glyphs test` catches missing glyphs (Menlo braille).
6. **25 themes + derived muted** (§21.18): the 25-theme set generated from the token scheme;
   `theme check` passes for all 25 (contrast/WCAG); derived muted colour rule.

## Acceptance (Annex D M5.9)
1. `env.TMPDIR@chain` shows the 4-row chain incl. user-login vs user-shell;
2. editing a program-plane value stages and saves through the gate;
3. an agent's env is one sidebar row;
4. `bin.rg.env` resolves with its tier;
5. `:glyphs test` catches Menlo's missing braille;
6. `theme check` passes for all 25;
7. the 3-pane viewport and the location cursor (both notations) work;
8. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged); `tests/M5.9-EXIT.md`;
   `## ACK` / `## RESULT`; commit + push `main`; INDEX/Annex D note: TUI family complete.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK
