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

ORD-165 (T169) acknowledged — development session, sequential, `main`.

## RESULT
T169 landed; `tests/M5.9-EXIT.md`; record **D0303**; **TUI family complete** (M5.5, M5.5b, M5.7,
M5.9).

- `codex-graph`: `planes.rs` (`Plane`, `PlaneEntry`, `ChainState { Inherited, Added, Amended,
  Unset }`, `ChainRow { …, mark, is_superseded, line }`, `PlaneSet { add, chain, effective_value,
  effective_map, inherited_from, plane_var_count }` — the §10.2 chain with the `system` base row,
  `user-login` and `user-shell` as separate rows, lower-setter superseded → `←`); `env_card.rs`
  (`Tier` documented › verified › observed › inferred, `EnvVarDoc`, `EnvCard::add` merge,
  `CardStore { seed (12 binaries), load_dir, lines, cell }`, cell builders for `bin.<cmd>.env`
  and `bin.<cmd>.env.<VAR>`).
- `codex-tui`: `planview.rs` (`PlanView`: sidebar planes + definitions, grouped tree, state marks
  and `← from`, secrets masked, chain block, edit modal with `before`/`after`, `Enter` stages,
  `Ctrl+S` saves through `save_staged` → `codex_write::plan_write`/`commit_request` on
  `root.env.<VAR>`, refusal shown + `Ctrl+Y` consent, read-only planes refuse); `viewport.rs`
  (3-pane rects: sidebar 26 cols, list, detail; collapse below 80 cols); `grammar.rs` (§21.13.2
  table with unicode/blocks/ascii, ~48 safety-ban ranges, `audit`, `one_codepoint`,
  `MissingGlyph` + `PROBE_SAMPLES` + `missing_from_widths`); `glyph_tier.rs`
  (`GlyphTest::record_width(s)`, `missing`, `braille_missing`, `missing_lines`); `glyphs.rs` state
  marks aligned to §21.13.2 (`✓ ! ✕ ● ◇`, `state_evaluating ⠿/@`); `themes_data.rs` regenerated —
  23 bench palettes + `tron-legacy` (fetched fan palette, CC BY-NC-SA credited) + the two
  hand-tuned themes; `theme.rs` `CURATED_IDS` = the §21.18.3 list of 25, `all()` = 27;
  `cursor.rs` (§21.20 location cursor: graph-dot `▦` / fs-slash `▸` notations, prefixes, tree
  block, `parse_notation`, `resolve_location`, `is_graph_address`); `render.rs` (planes view body,
  glyph-test missing lines); `app.rs` (`handle_plan_key`, `save_plan_edits`, `set_plan`).
- `codex-cli`: `env_cmd.rs` (`codex env [EXPR] [--chain] [--plane] [--planes] [--fixture] [--cards]
  [--ascii]`; `codex env set NAME=VALUE --file --root [--plane] [--yes] [--dry-run]
  [--allow-outside]`; `codex get env.X@chain` / `env.X@<plane>` routed before the facet parser);
  `cli.rs`/`main.rs` wiring; `tui_cmd.rs` `--planes FILE [--cards DIR]`.
- Tests: `crates/codex-tui/tests/m59.rs` (7), `crates/codex-cli/tests/m59.rs` (4); workspace
  **1106 passed, 0 failed** (1095 + 11); fmt + clippy `-D warnings` clean; the m57 state-mark
  assertions updated to the §21.13.2 table and the m55b curated-count assertions to 25/27.
- Deviations: `@chain`/`@doc`/`@values` are not in the codex-proto facet vocabulary (out of this
  order's scope) — the chain notation is served by `codex env` and the `codex get env.X@chain`
  route instead; cards are a curated seed + JSON dir (no `man`/`--help`/runtime probing); card
  doc/values ride in `@desc`; the plane view and its edit modal are drawn inside the view body;
  unset through the gate is not wired; the location cursor is library + tests (not yet in the
  prompt/bars); `user-login`/`daemon` rows come from fixtures, not live capture.
- Carried: proto facets `@chain`/`@doc`/`@values`; the card discovery pipeline; unset via the
  gate; live plane capture; `agent:<id>` env files from disk; cursor wiring into the prompt/bars;
  click-driven pane focus in the planes view; push blocked by the approval guard (owner pushes
  `main`).
