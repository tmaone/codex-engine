---
id: "D302"
type: "dec"
title: "M5.5b depth, pointer, fonts, themes delivered: layer compositor with scrim (bars never dimmed; job scrim after 100 ms), gradients ({from,to,dir,max}, ΔE<8 flat, truecolor→256→flat), view strip with Alt+1…9, mouse reporting ?1000h?1002h?1006h + SGR + hit list + click-on-release, glyph tiers nerd→unicode→ascii with :glyphs test, font set + fonts install (offer, --yes only, stub installer), six curated themes + theme = terminal from OSC 10/11/4 with WCAG clamp"
status: "agreed"
defined_in: "M5.5b"
reason: "ORD-164 (T168) delivered; tests/M5.5b-EXIT.md"
refs: ["21.13", "21.16", "21.17", "21.18", "21.19", "21.8"]
---

ORD-164 delivered 2026-12-31; `tests/M5.5b-EXIT.md`.

- **Depth** (`codex-tui/src/depth.rs`): six layers `bars` › `notify` › `modal` › `popup` › `dock` ›
  `grid`; scrim alphas modal 0.55, popup/dock 0.35, never for bars/notify/grid; the render pass
  blends every cell of the grid toward the theme bg by the top open layer's α (truecolor/256; in
  16 colours/mono the theme dim set: text→muted, border→bg). Floats (`Float { id, title, layer, z,
  body, rect }`) live in `Depth`; `raise`/`lower` change z only — positions come from creation
  order, so raising never moves a float. Foreground job scrim: `job_started(now)`,
  `job_scrim_active(now)` = wait ≥ 100 ms, alpha `depth.job_alpha` default 0.35, excluding the
  prompt/echo pane and hosted panes; bars never dimmed; a click on the dimmed grid is swallowed;
  `job_finished()` restores at once.
- **Gradients**: `Gradient { from, to, dir, max ≤ 40 }`; flat when ΔE (CIE76) < 8; computed only
  for truecolor (RGB interpolation) and 256 (quantised index); 16/Mono → the `from` token;
  `Gradient::bar(theme)` from panel → bg.
- **Views** (`views.rs`): `ViewId { Work, Sessions, Jobs, Metrics, Planes }` with printed digits
  1–5; `ViewStrip` with `select_digit`, `next_view`/`prev_view`, `tabs(profile)`,
  `strip_text(profile)` (`● 1 work   2 sessions …`, `*` in ASCII) and `tab_spans` for hit-testing.
  The top bar's left cluster draws the strip with fill (Selection bg) + bold + glyph on the active
  tab, inactive labels at text blended 50 % toward bg; the bars segments follow the strip.
  Switching: `Alt+1…9`, `Ctrl+Shift+Tab` / `Ctrl+Shift+BackTab` (Ctrl+Tab stays pane cycling from
  M5.5), `:view <name>` / `:work`, a click on the label. Each non-work view draws its own body
  (`App.view_bodies`).
- **Pointer** (`mouse.rs`): `MOUSE_ENABLE = ?1000h ?1002h ?1006h` (never `?1003h`), matching
  disable, `MouseMode { Auto (TTY only), On, Off }`, SGR decoder (press/release/drag/wheel,
  button bits), `HitList { rect, layer, z, id }` searched top layer first then highest z,
  `ClickTracker` (click on release in the same region; a drag after one cell is not a click).
  `App::handle_mouse`: press/drag/release → click dispatch: `float:` raises, `pane:` focuses,
  `view:` switches, a click outside an open modal is the backdrop action (find pops a dot or
  closes, the jobs sheet closes, the glyph test cancels, a confirmation never dismisses — none is
  modelled yet), a click on the dimmed grid is swallowed during the job scrim.
- **Glyph tiers** (`glyph_tier.rs`): `GlyphTier { Nerd, Unicode (default), Ascii }`, cascade
  (explicit → `NERD_FONT` / kitty/wezterm/ghostty → unicode), `:glyphs test` (proposes the next
  tier, switches to it, draws the meaning table + "do you see icons or boxes?", `i`/`a`/`Esc`,
  the answer is final), `:glyphs nerd|unicode|ascii`, the width probe `ESC[c ESC[6n` with CPR
  parsing and `probe_width` (1 vs 2 cells), Nerd noun glyphs from the Font Awesome block (folder
  f07b, file f15b, git f1d3, warning f071, session f1da) — ramps and braille stay as they are.
- **Fonts** (`fonts.rs`): 14 bundled families (OFL/MIT) + Iosevka offered on demand = 15, plus
  `Symbols Nerd Font Mono`; candidates SF Mono/Menlo (Apple), Berkeley Mono (commercial), Monoid
  (unknown); `TerminalKind { Kitty, Ghostty, WezTerm, Foot, Iterm2 }` with config path and marker
  block; `install_plan(...)` (macOS `~/Library/Fonts`, Linux `~/.local/share/fonts` + fc-cache),
  `InstallPlan.consent_required = true`, `StubInstaller` (writes only under its root; refuses
  without consent). `codex fonts list|install [--family] [--terminal] [--yes] [--stub-root]` —
  without `--yes` it only offers; with `--yes` and no payload bundled it exits 1 and writes
  nothing; `--stub-root` runs the stub installer (tests).
- **Themes**: six curated built-ins: `catppuccin-mocha`, `gruvbox-dark` (hand-tuned from M5.5),
  `nord`, `tokyo-night-night`, `rose-pine`, `solarized-dark` — the last four generated from the
  theme bench (`docs/archive/1-specification/02-research/data/theme-palettes.json`, committed as
  `themes_data.rs`) with roles derived (`palette::theme_from_palette`): text = fg, panel = bg
  moved 6 % toward fg, accent = ANSI 4, ok = 2, warn = 3, err = 1, info = 6, border = 8 (3:1),
  selection = 8, cursor = text, muted = text blended 30 % toward bg then clamped; every body role
  clamped to 4.5:1 against both bg and panel; borders clamped to 3:1. `theme = terminal`:
  `palette::parse_osc_replies` parses OSC 10/11/4 replies (`rgb:rrrr/gggg/bbbb`, `rgb:rr/rr/rr`,
  `#rrggbb`), `to_palette` completes a palette, `theme_from_terminal` derives roles the same way
  (name `terminal`, real colours; `Themes::terminal()` stays the passthrough theme). `mono`
  unchanged. `Theme::builtin` covers all eight; `is_passthrough()` = mono or underived terminal;
  `:theme <name>` switches live; `codex theme list|check`.
- **CLI**: `codex tui --view NAME --glyph-tier nerd|unicode|ascii --glyphs-test`; `--theme-lint`
  now lints `Themes::all()`.
- **Finder**: the sessions section matches by whitespace terms as substrings over the card
  haystack (a fuzzy subsequence match across a random session id made the M5.7 test flaky).
- **Tests**: `crates/codex-tui/tests/m55b.rs` (10), `crates/codex-cli/tests/m55b.rs` (3); suite
  numbers in the EXIT doc.
- **Carried**: the spec's 25-theme curated set (R91/D0059) is six in this slice (the order says
  six; `tron-legacy` has no bench palette); Nerd codepoints are the Font Awesome block (not
  generated from the NF table at build time); no font payload ships (offer + stub only); gradients
  are modelled and tested but only the top-bar token is wired into rendering; wheel scrolling is
  a no-op; modal-inner click focus is not wired; `Ctrl+Tab` remains pane cycling.
