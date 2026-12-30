# ORD-164 — T168: M5.5b — Depth, pointer, fonts, themes

status: queued · milestone: M5.5b (v0.5, TUI family) · refs: Annex D M5.5b row; R76–R90; spec
§21.16 (depth: front/back, scrim), §21.17 (pointer — keyboard first), §21.18 (fonts and themes),
§21.19 (motion/transitions), §21.13 (glyph tiers); follows ORD-163 (M5.7); deliverable
`tests/M5.5b-EXIT.md`

## Goal
**Depth, pointer, fonts and themes**: the layer compositor with **scrim**; gradients; the view
strip; mouse reporting + hit list; **glyph tiers** + `:glyphs test`; the font set + `fonts
install`; six themes + `theme = terminal`.

## Scope (allowed paths)
`crates/codex-tui/**`, `crates/codex-cli/src/{*.rs, tests/*}`, `README.md`, this order,
`plans/NEXT-STEPS.md`, `tests/M5.5b-EXIT.md`. No `unsafe`; no `unwrap`/`expect` in library code;
no literal secret-shaped strings; never install fonts in tests (stub the font installer).

## What to build (Annex D M5.5b row)
1. **Layer compositor + scrim** (§21.16): floating panes above the grid; a scrim dims the grid
   but not the bars; depth ordering (front/back), raise/lower.
2. **Gradients** (§21.16/§21.19): the colour-degradation ramp per the spec (truecolor → 256 →
   16 → mono).
3. **View strip** (§21.16): the strip of views/tabs; every tab reachable by Alt+digit.
4. **Mouse reporting + hit list** (§21.17): enable/disable, hit list for panes/widgets, click
   raises a floating pane; keyboard parity everywhere (keyboard first).
5. **Glyph tiers + `:glyphs test`** (§21.13): tiers (unicode → ascii), `:glyphs test` switches
   tier and probes the terminal's glyph coverage.
6. **Fonts** (§21.18): the font set declaration; `fonts install` (offers, never silently
   installs; stub in tests).
7. **Six themes + `theme = terminal`** (§21.18): the six built-ins; `theme = terminal` derives
   from the surrounding terminal's palette (WCG/WCAG check passes — record the contrast test).

## Acceptance (Annex D M5.5b)
1. a modal visibly dims the grid but not the bars (render test);
2. foreground job dims the grid for > 100 ms (timing rule implemented + test);
3. click raises a floating job pane;
4. every tab reachable by Alt+digit;
5. `:glyphs test` switches tier;
6. `theme = terminal` matches an iTerm2/kitty session (palette derivation test);
7. WCAG check passes;
8. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged); `tests/M5.5b-EXIT.md`;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK
