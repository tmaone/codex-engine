# Depth, gradients, tabs and the mouse — round 4 research

Read 2026-12-20; host probes on tmux 3.8a and iTerm2 (macOS 27.3). Unsettled items are
**UNVERIFIED**; verdicts V79–V95.

## 1. What the terminal gives you

**Faint (SGR 2).** `ESC[2m`; reset is `ESC[22m`, "Normal (neither bold nor faint)" — bold goes
too (xterm ctlseqs). Where implemented it dims **foreground only**: xterm; kitty since 0.10.0
(2018); Alacritty (`Flags::DIM`, fg × 0.66, dim palette for indexed colours); Ghostty
(`2 => .faint`, reset-bold clears faint); WezTerm (`Sgr::Intensity` → `Half`); iTerm2
(`dimmedTextColor:`); tmux 3.8a (probe: `capture-pane -e` re-emits `ESC[2m`; `dim` attribute,
`dim=percentage`). Terminal.app: **UNVERIFIED**, assume unsupported. So dim leaves selection and
diff fills loud, darkens toward black not the theme bg (wrong on light themes), vanishes where
unsupported, and kills bold on reset. SGR 2 cannot dim a workspace.

**Depth and alpha.** Truecolor iff `COLORTERM` is `truecolor`/`24bit`, else 256 if `TERM` contains
`256color`, else 16 (V66); 256 = 16 + 6×6×6 cube + 24 greys. No SGR code carries per-cell alpha —
translucency is a window setting, so TUI "transparency" is pre-blended colour. ratatui 0.29.0 and
0.30.2 (`ratatui-core` 0.1.2) expose `Modifier::DIM`; crossterm 0.29 has `Attribute::Dim`,
`NormalIntensity = 22`. Neither crate has a colour mix, blend or `Gradient`; `style::palette` is
static Material-2014/Tailwind tables only.

**Queries.** `OSC 4 ; n ; ? ST` and `OSC 10/11/12 ; ? ST` (fg/bg/cursor) reply `OSC 1x ;
rgb:rrrr/gggg/bbbb ST` (xterm ctlseqs); DECRQSS is xterm-only, in neither crate — skip. termbg 0.6.2
verifies the common emulators (Alacritty, kitty, iTerm2, tmux, xterm …). A pty matrix (joshka.net/qwertty) saw replies from alacritty, foot, kitty, wezterm, xterm
and **none from tmux** — the timeout is the contract. Replies arrive on stdin like keys: probe
before raw-mode handling, or filter OSC/CSI from the key stream.

## 2. How applications dim the background

| App | What it does | Source |
|---|---|---|
| Textual | `ModalScreen { background: $background 60% }` — "will dim the screen underneath"; `:ansi` → `background: transparent`; "terminals are not capable of true opacity", so Textual "blend[s] widgets with their background color" | `screen.py` |
| Neovim | `winblend` 0–100 ("0-30 typically most useful"); `winborder = "shadow"` — drop shadow "by blending with the background"; `NormalNC` | `options.txt` |
| fzf-lua | full-editor float, `winhl Normal:FzfLuaBackdrop`, `winblend = backdrop` (default 60); skipped if `Normal` has no bg | `win/backdrop.lua` |
| tmux 3.8a | floating panes; `-O` modal pane blocks interaction; `-C` closes on click outside; **no dim option** (probe) | tmux(1) |
| Helix, zellij, lazygit, htop, btop, fzf, k9s | no dim documented (**UNVERIFIED**); zellij dims only muted sessions; lazygit has `mouseEvents: true` | — |

Textual is the worked example: blend toward `$background` at 60 %, SGR 2 only in 16-colour mode.

## 3. Gradients

Nothing dithers for you; each cell is an exact RGB (computed here, sRGB interpolation, CIELAB):

| Ramp | Length | ΔE76 | Distinct | Longest flat run |
|---|---|---|---|---|
| `#181825`→`#1e1e2e` | 200 | 3.7 | 16 | 22 cells |
| `#2a2a3d`→`#1e1e2e` | 60 | 6.1 | 26 | 4 cells |
| `#313244`→`#1e1e2e` | 40 | 9.5 | 40 | 1 cell |

Below ~4 ΔE a ramp is one just-noticeable difference in total — invisible, not subtle. Banding
needs a ramp both visible (ΔE ≥ 8) and long; 9.5 ΔE over 40 cells has none. In 256 colours the
first ramp collapses to grey indices 234/235; cube ramps have six levels per channel. Dithering is
the wrong repair: Floyd–Steinberg and Bayer run per cell, glyph-sized, so 2×2 reads as texture.
lipgloss v2.1.1 has `Blend1D`/`Blend2D` (CIELAB, no `Gradient` symbol); ratatui has no helper,
only the `colors_rgb` example.

Cost: 200×60 = 12,000 cells; a truecolor bg per cell (`ESC[48;2;r;g;bm`, 19 B) is **240 KB per full
repaint**, per-row 13 KB. `Buffer::diff` sends changed cells only, so a static gradient costs once
and again when covered; animated at 60 fps it would be 14 MB/s. A one-row bar gradient is ~4 KB.

## 4. Tab bars

tmux 3.8a appends a flag to the window name (`*` current, `-` last, `#` activity, `!` bell, `~`
silence, `M` marked, `Z` zoomed); default `window-status-current-style` is **`underscore`**; alert
names print reverse. Textual `Tabs`: inactive `$foreground 50%`, active `$foreground`; `:ansi`
inactive `text-style: dim`, active `not dim bold`; an animated, clickable `underline--bar` tinted
`$foreground 10%`. Helix: `ui.bufferline.active`, underlined by default (#7437). Neovim: `TabLineSel
bold`, `TabLineFill reverse`. zellij: filled ribbon plus attention glyph. Terminal tabs (WezTerm,
Ghostty, kitty) are unreachable except as window title (OSC 0/2); lazygit has none.

## 5. Mouse

xterm: 1000 normal (press and release, `CSI M Cb Cx Cy`), 1002 button-motion, 1003 any-motion, 1004
focus, 1005 UTF-8, **1006 SGR** (`CSI < Cb;Px;Py M` press, `m` release, 1-based), 1015 urxvt ("not
recommended"), 1016 pixels. X10 stops at 223 and its release does not name the button; 1006 fixes
both. Cb: low two bits 0/1/2 = MB1/2/3, 3 = release; +4 Shift, +8 Meta, +16 Ctrl; motion +32; wheel
64/65 up/down, 66/67 left/right, **no release**.

crossterm 0.29 `EnableMouseCapture` emits `?1000h ?1002h ?1003h ?1015h ?1006h` together — any-motion
included, so every pointer move is an event; write `?1000h?1002h?1006h` ourselves. It parses X10,
normal, rxvt and SGR, not 1016; columns/rows **0-based**; `MouseEventKind::{Down,Up,Drag,Moved,Scroll*}`.
ratatui-core 0.1.2 has `Rect::contains(Position)`. Precedents: tmux modal pane blocks interaction,
`-C` closes on outside click, `-M` drag-resizes; Textual fires Click after MouseDown/Up and focuses
the widget; Helix needs `mouse = true`.

## 6. Recommendations

**(a) Depth model.** Layers, top first: `bars` (never dimmed or covered, §15.2) › `notification`
(click-through) › `modal` › `popup` › `dock` › `grid`. Depth is tonal, not alpha — Material 3:
depth "can be shown as tonal surface colors or shadows", tokens "have no shadows or color", only "a
small amount of elevation levels" (m3.material.io/styles/elevation). Terminal shadows are blended cells only (Neovim's `winborder = "shadow"`); no surveyed
app uses `░▒▓`.

- **Scrim.** With an open `modal`, every grid cell (not the bars) gets fg and bg blended toward
  `theme.ui.bg` by **α = 0.55** (Textual: 0.60): `c' = round(c + (bg − c)·α)`, glyph unchanged.
  Catppuccin Mocha: text `#cdd6f4` → `#6d7187` (3.4:1), accent `#89b4fa` → `#4e628a` (2.7:1 — no
  longer a focus cue alone). `popup` α = 0.35; `dock`, `notification` none.
- **16-colour / `NO_COLOR`** (no arithmetic on the user's palette slots): a theme-declared dim set
  (`text`→`muted`, `border`→`bg`) plus reverse video on the modal frame. SGR 2 is never used for
  scrims, only for inline secondary text (ghost completion), never with bold.
- **Shadow** (`depth.edge`: off unless a theme asks): one blank cell on the modal's right column
  and bottom row, bg = `blend(scrim_bg, #000, 0.22)` (`#1e1e2e` → `#171724`), corner omitted —
  `modal` and `popup` only, never at rest. A band, not `░`.
- **Gradients** on chrome rows only: top bar, modal header, focus ring. Stops are theme tokens,
  left→right, `ΔE ≥ 8`, length ≤ 40 cells, no dithering; subtler is flat. Header `panel` → `bg`;
  bar `surface.raised` → `bar` over 40 columns; ring accent → accent·0.85 over ≤ 30 cells. None if
  `motion = none` or depth < 24-bit.

**(b) Foreground job.** The same scrim — α = 0.55 to match the modal recipe, or `depth.job_alpha`
0.35 for a lighter touch — over native panes only, while a job holds the prompt and a wait
outstrips 200 ms (so quick commands do not flash). Never dimmed: bars,
prompt/echo pane, the job's micro-pane or sheet, hosted programs. Not modal: `Ctrl+C` reaches the
job, `Ctrl+Shift+J` opens the sheet; clicks on dimmed panes are swallowed, wheel passes.

**(c) Mouse.** Enable `?1000h?1002h?1006h` when `mouse = "auto"` on a TTY; restore on exit and
after a hosted program disables its own reporting. A click fires on **release** if press and
release hit the same region; drag threshold 1 cell. Hit-test a `Vec<Hit{rect, layer, z, id}>` built
during render, ordered as the layers above, with `Rect::contains(Position)`; a click in the scrim
outside the modal rect is the backdrop action.

| Target | Click | Alt-click | Drag | Wheel |
|---|---|---|---|---|
| pane body (native) | focus pane | — | select text | scroll 3 lines |
| pane border | focus, arm resize | — | resize split on that axis, min 20×4 | — |
| popup item / outside | activate / close popup | — | — | scroll list |
| modal inner | focus field or row; never closes | — | move float by its header | scroll list |
| scrim (outside modal) | close if `dismiss_on_outside` (find, palette, jobs yes; confirm no) | — | — | scroll the modal |
| host pane, reporting on | forwarded to the program | forwarded | forwarded | forwarded |
| host pane, reporting off | focus only | — | select text | scroll scrollback |

Click raises: in `popup` and floating `dock` a click moves the region to the top of its layer
(tmux's "front"); `modal` holds one. Every row has a §15.3 key equivalent; `Esc` always closes.

**(d) Tab bar.** Three channels, colour never alone: **fill** (active `theme.ui.surface.raised`),
**weight** (active bold; inactive `text` blended 50 % toward bg, SGR 2 only in 16-colour), **glyph**
(`●` before the active label, `*` ASCII, none inactive). Layout `● 2 build   logs   metrics` with
the index visible for digit jumps; `NO_COLOR`: reverse + bold + `●`. Underline (tmux, Helix) is
rejected — it is the link cue here and the bar is one row. A switch repaints bar and top-bar
segment in one frame, no animation.

## Sources

xterm ctlseqs · kitty CHANGES · Alacritty `display/color.rs` · Ghostty `terminal/{sgr,style}.zig` ·
WezTerm `terminalstate/mod.rs` · iTerm2 strings · tmux 3.8a man, CHANGES, `options-table.c` +
probes · termbg README · joshka.net/qwertty · Textual `screen.py`, `_tabs.py` · Neovim
`options.txt`, `syntax.txt`, `colors/vim.lua` · fzf-lua `win/backdrop.lua` · zellij
`bars/src/tab_*` · lipgloss v2.1.1 `blending.go` · ratatui 0.30.2 / core 0.1.2 / crossterm 0.29.0 ·
Material 3 elevation · MDN z-index.
