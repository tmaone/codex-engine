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

ORD-164 (T168) acknowledged — development session, sequential, `main`.

## RESULT
T168 landed; `tests/M5.5b-EXIT.md`; record **D0302**.

- `codex-tui`: `depth.rs` (six layers, scrim alphas modal 0.55 / popup-dock 0.35, `Float`, `Depth`
  with raise/lower, `layout_layer` stable by creation order, `Gradient` {from,to,dir,max≤40} with
  ΔE<8 flat and truecolor→256→flat, `scrim_colors`, `dim_role`, job scrim 100 ms at
  `depth.job_alpha` 0.35), `views.rs` (`ViewId` work/sessions/jobs/metrics/planes, `ViewStrip`,
  Alt+digit, next/prev, tab spans), `mouse.rs` (`?1000h ?1002h ?1006h` only, SGR decode, hit
  list, click-on-release, drag ≠ click), `glyph_tier.rs` (`GlyphTier` nerd→unicode→ascii, cascade,
  nouns, `:glyphs test` table + `ESC[c ESC[6n` width probe, `GlyphTest`), `fonts.rs` (14 bundled +
  Iosevka on demand + Symbols Nerd Font Mono, candidates with licences, five terminals with
  marker blocks, `install_plan` consent-required, `StubInstaller`), `palette.rs` +
  `themes_data.rs` (blend/clamp/ΔE, OSC 10/11/4 parsing, `theme_from_palette`,
  `theme_from_terminal`), theme.rs (six curated ids, `Themes::all`, `is_passthrough`), render.rs
  (scrim pass, strip styling, floats, glyphs-test modal, hit building), app.rs (`run_command`
  `:glyphs …` / `:theme` / `:view` / `:work`, `handle_mouse`, `dispatch_click`, `job_started` /
  `job_finished` / `job_scrim_active`, `tick`), keys.rs (`ViewDigit`, `ViewNext`, `ViewPrev`).
- `codex-cli`: `theme_cmd.rs` (`theme list|check`), `fonts_cmd.rs` (`fonts list|install
  [--yes] [--stub-root]`), `tui_cmd.rs` (`--view`, `--glyph-tier`, `--glyphs-test`, `--theme-lint`
  over `Themes::all`), `cli.rs`/`main.rs` wiring.
- Finder fix: the sessions section matches by substring terms over the card haystack (a fuzzy
  match across a random session id made the M5.7 fish test flaky).
- Tests: `crates/codex-tui/tests/m55b.rs` (10), `crates/codex-cli/tests/m55b.rs` (3); workspace
  **1095 passed, 0 failed** (1082 + 13); fmt + clippy `-D warnings` clean.
- Deviations: six curated themes (order) rather than the spec's 25 (R91) — catppuccin-mocha,
  gruvbox-dark, nord, tokyo-night-night, rose-pine, solarized-dark from the theme bench,
  tron-legacy has no bench palette; nerd nouns use the Font Awesome block (build-time NF table
  carried); no font payload ships (`fonts install` offers, `--yes` without payload exits 1,
  `--stub-root` is the stub installer for tests); `Ctrl+Tab` stays pane cycling so views cycle on
  `Ctrl+Shift+Tab`; wheel scroll and modal-inner click focus are no-ops; gradients modelled and
  tested, only the top-bar token wired into rendering.
- Carried: 19 further curated themes, real font copying/verification/`fonts uninstall`, NF table
  generation, gradient chrome wiring, wheel scrolling, modal-inner focus, confirmation dialogs;
  push blocked by the approval guard (owner pushes `main`).
