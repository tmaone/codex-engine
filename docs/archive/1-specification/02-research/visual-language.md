# Visual language — round 3 research

What round 3 asked to look at: borders, glyphs, colour-free symbols, prompt echo, and the Plan 9
reference. Sources were read on 2026-12-20. Unconfirmed items are marked **UNVERIFIED**.

## 1. Plan 9 and rio

- **The frame is the whole chrome.** rio windows have a thin uniform border, a scrollbar, and text —
  "windows have a border but they have neither a title bar nor icons" (Pike's rio paper, secondary).
  Operations live on the mouse-3 menu (New/Resize/Move/Delete/Hide), not on buttons.
- **Focus is a lightness change, not a decoration.** The current window "is indicated with a dark
  border and text"; hold mode shows blue text and border; the OCaml rio keeps borders and
  backgrounds unchanged and differs only in text darkness.
- **What reads as a title bar is acme's tag bar** — a flat text band at the top of each column,
  carrying the filename and commands, with the layout box black when dirty. rio's own label is just
  `/dev/label`'s "pid command" string. So the "filled title bar" in our screenshot is an acme
  inheritance, not a rio one.
- **The histogram window is `stats(8)`**: "a rolling graph of various statistics … updated once per
  second", right-button menu, options battery, load, mem, swap, ether, and `-z` temperature on
  9front; several machines appear in adjacent columns. (No standalone `cputemp` found — UNVERIFIED.)
- **Why it is cited**: flat surfaces, one uniform border weight, brightness for focus, no shadows
  or gradients, monospace content. That is the whole aesthetic.

## 2. Border systems

| System | Variants | Notes |
|---|---|---|
| ratatui `BorderType` | `Plain`, `Rounded`, `Double`, `Thick`, `LightDoubleDashed`, `HeavyDoubleDashed`, `LightTripleDashed`, `HeavyTripleDashed`, `LightQuadrupleDashed`, `HeavyQuadrupleDashed`, `QuadrantInside`, `QuadrantOutside` | **no single-dash dashed**; the dashed variants are Unicode's multi-dash lines (U+2504, U+2508, U+254C); `Block` adds titles, padding, `inner()` and `merge_borders` |
| Textual | `ascii, blank, dashed, double, heavy, hidden, hkey, inner, outer, panel, round, solid, tall, thick, vkey, wide` | `blank`/`hidden` are spaces that take a background; focus = border swap (`wide $accent`) |
| lipgloss (Charm) | `Normal`, `Rounded`, `Block`, `OuterHalfBlock`, `InnerHalfBlock`, `Thick`, `Double`, `Hidden`, `Markdown`, `ASCII` | Named presets, colour profile downsampling |
| tui-widgets / tui-realm | ratatui `Block`; tui-realm models per-side border structs | no new border vocabulary |

Dashed reads as "provisional / ghost": usable for drop targets and previews, never for a primary
frame (its glyphs are wider than a single cell anyway).

## 3. Glyphs

- **Blocks U+2580–259F**: eight lower blocks `▁▂▃▄▅▆▇█` give an 8-level ramp; halves `▀▄▌▐`; quadrants
  `▖▗▘▝…`; shades `░▒▓`.
- **Braille U+2800–28FF**: 256 patterns of an 8-dot cell = **2 × 4 dots per character**, so 2 samples
  per cell horizontally and 4 levels vertically. btop calls braille "highest resolution but might
  not be included in all fonts" and offers `graph_symbol = braille | block | tty`.
- **ratatui's `Sparkline` is bar-based** (one `▁▂…` per cell), not braille — a braille sparkline is
  our own widget; ratatui's `Marker::Braille` exists for charts. `Marker::HalfBlock` is 2×1,
  `Marker::Octant` 2×4.
- **Powerline separators U+E0B0–E0B3 are Private Use Area** and need patched fonts: excluded by a
  no-Nerd-Font policy. Use `│`, `›`, `▸` or a space.
- Icon policies degrade in exactly the way we want: eza `--icons=always|auto|never` (default `auto`,
  only on a TTY); lsd needs a patched font for icons and documents `--icon never`; lazygit's
  `nerdFontsVersion: ""` is the default (no icons).

## 4. Prompt echo and command decoration outside a TUI

- **OSC 133** (FinalTerm): `A` prompt start, `B` prompt end, `C` pre-execution (may carry the
  command line), `D[;exitcode]` finished. kitty writes A/C/D and skips B; fish ≥ 4.0 emits marks.
- iTerm2 draws a margin triangle, red on failure; VS Code draws a gutter decoration with exit code
  and duration plus a scrollbar marker; Warp groups command+output into a block and lists exit
  code, directory and time in history; Ghostty uses marks for jump-to-prompt and output selection.
- **Transient prompt** (p10k): the prompt is trimmed when a command is accepted — dense scrollback,
  rich only for the line being typed. Our echo is that idea applied after the fact.
- **A full-screen TUI needs no shell integration**: it owns the command, cwd, pid, start time,
  duration and exit code already. Render a header at column 0, indent the output.

Recommended echo shape:

```
14:32:07  ~/src/codex-engine  pid 4182  $ cargo test            ✓ 0  1.42s
  running 12 tests
  test result: ok. 12 passed
```

## 5. Focus without hue

WCAG 2.1 SC 1.4.1: colour must not be the only visual means; a lightness difference giving ≥ 3:1
counts, and inversion passes. Use two channels: frame weight (Plain → Double), a title marker
(`▸` or `●`), bold/underline/reverse title, then hue. `NO_COLOR` disables colour only — bold,
underline and italic stay valid, so every state must survive with colour off. Precedents: rio
(lightness), Textual (`wide` border), reverse-video selection.

## 6. Style guides and theme models

Charm: declarative styles with named border presets and automatic colour-profile downsampling.
Textual: themes are semantic variables, declared light or dark, with generated shades.
ratatui: `Block` + `BorderType` + `Stylize` is the whole chrome vocabulary.
btop / lazygit: flat config tokens — btop names graph symbols and corner rounding; lazygit
separates colours, `nerdFontsVersion`, and derives selection backgrounds from the terminal colour.

## 7. Border tokens (as adopted in §15.13)

| Token | Chars | When |
|---|---|---|
| Widget (primary) | `┌─┐ │ └─┘` | default frame |
| Widget (secondary) | spaces, no glyph (bg optional) | nested sections, bars |
| Focused | `╔═╗ ║ ╚═╝` + title marker `▸` | exactly one focus target |
| Modal | `┏━┓ ┃ ┗━┛` | blocking confirm / editor |
| Popup / question | `╭─╮ │ ╰─╯` | menus, pickers, prompts |
| Notification | `▛▀▜ ▌ ▐ ▙▄▟` (quadrant outside) | transient toast, top-right |
| Bar edges | none; `─` rule or `▀`/`▄` | header/footer separators |
| Preview / drop target | `┄` / `╌` | provisional only |

## 8. Glyph table (as adopted)

| Meaning | Glyph | ASCII |
|---|---|---|
| dirs / files | `12 dirs · 48 files` | `12d 48f` |
| git clean / modified | `✓` / `●` | `ok` / `*` |
| ahead / behind | `↑2 ↓1` | `+2 -1` |
| running / idle | `▶` / `·` | `>` / `.` |
| spinner | `⠋⠙⠹⠸⠼⠴⠦⠧` | `\|/-\` |
| warning / error | `!` / `✕` | `!` / `x` |
| tree expand / collapse | `▸` / `▾` | `+` / `-` |
| scroll | `▲ ▼` + `▐` | `^ v #` |
| progress | `███▋░░░░ 38%` | `[###-----] 38%` |
| sparkline | `▁▂▃▄▅▆▇█` | `_.-=+*#@` |

## 9. Principles

1. Borders are structure, not ornament — one weight per role, uniform on all four sides, no shadows
   or gradients.
2. State lives in form first — weight, glyph, reverse, underline; hue is a bonus.
3. One glyph, one meaning, always with a fallback — the glyph is optional; the ASCII form is the
   contract.
4. Flat and honest — no powerline, no Nerd Font, no icon that needs a patched font.
5. Dense by default, rich only at the edge — metadata is one header line, like a transient prompt.

## Sources

rio paper (Pike, secondary) · rio(1) 9front · acme(1) 9front · stats(8) 9front · plan9port stats(1) ·
ratatui `BorderType`, `Block`, `Marker` docs.rs · Textual border styles · lipgloss `borders.go` ·
tui-widgets · tui-realm (secondary) · Unicode Box Drawing / Block Elements / Braille Patterns ·
btop README (`graph_symbol`) · eza man (`--icons`) · lsd README · lazygit Config · VS Code shell
integration · kitty shell integration · iTerm2 shell integration · Warp blocks · Ghostty
shell-integration · p10k · WCAG 2.1 SC 1.4.1 · no-color.org.
