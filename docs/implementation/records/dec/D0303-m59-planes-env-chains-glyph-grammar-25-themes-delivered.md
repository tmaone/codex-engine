---
id: "D303"
type: "dec"
title: "M5.9 planes, env cells with chains, glyph grammar, 25 themes delivered: PlaneSet chain (● inherited / + added / ~ amended / ← superseded / ✕ unset; user-login and user-shell separate rows), discovery cards with four tiers, plane view (3-pane viewport, grouped tree, edit modal staged and saved through the write gate), glyph grammar + safety bans + missing-glyph probe (Menlo braille → blocks fallback), 25 curated themes (bench palettes + tron-legacy fan palette) with derived muted, location cursor in graph-dot and fs-slash notations"
status: "agreed"
defined_in: "M5.9"
reason: "ORD-165 (T169) delivered; tests/M5.9-EXIT.md"
refs: ["10.1", "10.2", "10.5", "10.6", "21.13", "21.18", "21.20"]
---

ORD-165 delivered 2026-12-31; `tests/M5.9-EXIT.md`; TUI family complete (M5.5, M5.5b, M5.7,
M5.9).

- **Planes** (`codex-graph/src/planes.rs`): `Plane { System, UserLogin, UserShell, Program, Daemon,
  Shell, Universal, Session }` with names, read-only flags and write hints; `PlaneEntry { plane,
  name, value, source }`; `PlaneSet { planes, entries, add, ensure_plane, chain, effective_value,
  effective_map, inherited_from, plane_var_count }`; `ChainRow { plane, value, state, source,
  effective, mark, mark_ascii, is_superseded, line }`; `ChainState { Inherited, Added, Amended,
  Unset }`. `chain()` keeps the §10.2 semantics: the `system` base row reads `● inherited` with its
  source and does not count as an entry below; the first real entry above it is `+ added`; an entry
  equal to the value below is inherited; a higher setter makes lower setters `←` superseded; an
  unset row is `✕`. `user-login` and `user-shell` are separate rows.
- **Discovery cards** (`codex-graph/src/env_card.rs`): `Tier` (Inferred < Observed < Verified <
  Documented), `EnvVarDoc { name, doc, default, ty, values, secret, tier, sources }`, `EnvCard`
  with `add` merge (higher tier keeps its doc, sources union, max tier), `CardStore { seed(),
  insert, get, load_dir, lines, cell }`; seed = rg, git, ssh, cargo, brew, fish, less, tmux, man,
  curl, codex, edit; cells `bin.<cmd>.env` (directory) and `bin.<cmd>.env.<VAR>` (env, doc in
  `@desc`, `@type`, `@source discovery:<tier>`, `@tier` 0/1/2, `@secret`).
- **Plane view** (`codex-tui/src/planview.rs`): `PlaneRow`, `RowKind { Env, Bin }`, `VarRow`,
  `TreeItem { Group, Var }`, `PlaneEdit`, `StagedPlaneEdit`, `PlanAction { None, Stage, Save,
  Cancel, Message }`, `PlanFocus`; `PlanView { set, cards, rows, selected, focus, cursor, folded,
  chain_open, edit, staged, message, ascii, root, config_path }` with `reload`, `var_rows`,
  `tree_items`, `sidebar_lines`, `main_lines`, `chain_block`, `edit_lines`, `view_lines`, `open_edit`,
  `handle_key`; `save_staged(root, staged, allow_outside, who)` commits through `codex-write`
  (`plan_write` → `commit_request`), `cell = root.env.<VAR>`; groups per §10.6; secrets masked
  (R103, `is_secret_name`, `MASK`); read-only planes (system, user-login, daemon) refuse the edit
  modal with a message; `bin:` rows open the discovery card.
- **Viewport** (`codex-tui/src/viewport.rs`): `Viewport { sidebar, list, detail }`, `rects(area)`
  (sidebar 26 cols, gap 1, detail ≈ 42 % of the rest, collapse below 80 columns to the list alone),
  `THREE_PANE_MIN_WIDTH = 80`.
- **Glyph grammar** (`codex-tui/src/grammar.rs`): `GRAMMAR` (37 rows of §21.13.2 with unicode /
  blocks / ascii), `glyph_for`, `BANS` (~48 ranges of §21.13.1), `is_banned`, `ban_reason`,
  `violations`, `one_codepoint`, `audit(tier)`, `table_lines`, `MissingGlyph`, `PROBE_SAMPLES`,
  `missing_from_widths`, `missing_line`. `glyphs.rs` state marks aligned to §21.13.2 (`✓ ! ✕ ● ◇`,
  ASCII `+ ! x > o`, `state_evaluating` `⠿/@`). `GlyphTest` gains `missing`, `record_width`,
  `record_widths`, `braille_missing`, `missing_lines` — a sample advancing two cells is missing and
  names its fallback (`braille` → `blocks`; Menlo). The glyphs-test modal draws the missing lines.
- **25 themes**: `themes_data.rs` regenerated with 23 bench palettes + `tron-legacy` (fetched fan
  palette, CC BY-NC-SA credited; bg `#0c141f`) — the two hand-tuned themes stay; `Themes::CURATED_IDS`
  is the §21.18.3 list of 25 in table order; `Themes::all()` = 25 + `terminal` + `mono` = 27; every
  theme is lint-clean with a derived muted (never the raw fg). `codex theme check` → 25 × `AA ok`.
- **Location cursor** (`codex-tui/src/cursor.rs`): `Notation { Graph, Fs }`, `LocationCursor {
  graph, fs }` with `prefix`, `tree_block`, `loc_segment`, `notation`, `has_both`;
  `abbreviate_home`, `parse_notation`, `is_graph_address`, `resolve_location`, `normalize`,
  `notation_text`.
- **CLI**: `codex env [EXPR] [--chain] [--plane P] [--planes] [--fixture FILE] [--cards DIR]
  [--ascii]` (chain, `@plane` row, effective map with masked secrets, `bin.<cmd>.env[.VAR]`,
  planes listing); `codex env set NAME=VALUE --file F --root R [--plane] [--yes] [--dry-run]
  [--allow-outside]` through the write gate; `codex get env.X@chain` / `env.X@<plane>` routed to
  the chain (the proto facet set has no `@chain`, out of this order's scope); `codex tui --planes
  FILE [--cards DIR]`; the planes view draws in `render.rs` (`draw_view_body`), the app routes
  plain keys and `Ctrl+S`/`Ctrl+Y` to it (`App::handle_plan_key`, `save_plan_edits`), and the
  program plane's entries update to the committed values.
- **Tests**: `crates/codex-tui/tests/m59.rs` (7), `crates/codex-cli/tests/m59.rs` (4); suite
  numbers in the EXIT doc.
- **Carried**: `@chain`/`@doc`/`@values` are not in the `codex-proto` facet vocabulary (served
  through `codex env` and `codex get env.X@chain` until proto adds them); no live host probing for
  cards (seed + JSON dir; `man`/`--help`/runtime observation is carried); card doc/values ride in
  `@desc`; unset through the gate (`Op::SetRemove` for object keys) is not wired; the location
  cursor is modelled and tested but not yet wired into the prompt or bars; `user-login`/`daemon`
  rows come from fixtures (no live plane capture); `agent:<id>` env files are not read from disk.
