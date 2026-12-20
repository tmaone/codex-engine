# Fonts and themes — round 4 research

Two questions from review round 4: which icon font tier can be shipped and how (C39), and which
theme set a program can choose on a user's behalf without guessing (C40). Figures were pulled from
the GitHub API on 2026-12-20; licence claims from each project's own files.

## 1. Nerd Fonts

**Release state.** v3.5.1 (2026-08-21) is current; v3.5.0 added cell-exact braille and fixed the
SymbolsOnly two-cell width; v3.0.0 (2023) renamed variants to `NF` (two-cell icons), `NFM`
(mono-cell, exactly one cell) and `NFP` (proportional) and dropped legacy MDI codepoints. The repo
has ~65.5k stars and describes "3,600+ icons, 50+ patched fonts".

**What it patches — 13 sets**, each under its own licence: Codicons (CC BY 4.0), Devicons (MIT),
Font Awesome 6.5.1 (CC BY 4.0), Font Awesome Extension (MIT), Material Design Icons (Apache 2.0),
Octicons (MIT), Font Logos, Powerline and Powerline Extra (MIT), Pomicons (OFL), Seti-UI (MIT), IEC
Power Symbols (MIT), Weather Icons (OFL), extraglyphs (MIT). The two CC BY 4.0 sets require
attribution — a credits screen must name them.

**Symbols Only.** `NerdFontsSymbolsOnly.zip` is 3.06 MB (`.tar.xz` 2.36 MB);
`SymbolsNerdFontMono-Regular.ttf` is 2,610,012 bytes. Its README states its purpose: "as fallback
or together with fontconfig — so that you do not need to individually patch all the fonts". It is
the third most downloaded asset (~160k xz / ~54k zip). Licences: OFL 1.1 for the fonts, MIT for the
patcher and scripts.

**What a terminal lets an application do.** No terminal lets a running program inject a font.
What can be done: bundle faces, offer an install into `~/Library/Fonts` (macOS, no sudo) or
`~/.local/share/fonts` + `fc-cache -f` (Linux), write a marker block into kitty/ghostty/wezterm/
foot/alacritty config (with backup and `--undo`), or an iTerm2 Dynamic Profile. Some terminals
need none of it: kitty ships a built-in Nerd fallback and `symbol_map`; WezTerm's default fallback
includes Nerd Font Symbols (`font_with_fallback`); Ghostty ≥1.2.0 ships JetBrains Mono + Symbols
Nerd Font and takes repeated `font-family` as a fallback list; foot falls back through fontconfig.
iTerm2 has no PUA auto-fallback (set Non-ASCII Font to Symbols Nerd Font Mono, or enable "Use
built-in Powerline glyphs"); Alacritty has no symbol map; Terminal.app relies on CoreText →
LastResort and needs a patched font selected.

**Width.** `NFM` is one cell; `NF` icons are "usually around 1.5 normal letters wide" (two-cell
advance); PUA glyphs are East-Asian *ambiguous width*, and terminals differ (iTerm2 has an
"Ambiguous characters are double-width" switch). Rule: **use NFM only**; never depend on two-cell
icons.

**Detection.** No terminal API reports what was rasterised — tofu and a blank cell look alike. The
practical cascade (`has-nerd-font`): `NERD_FONT` env → known bundled terminal (Ghostty, WezTerm,
kitty) → parse the terminal's config → font-name pattern, with a confidence. A CPR probe
(`ESC[6n`, fenced by DA1, 100–200 ms timeout) measures whether a glyph advances one or two cells.
Local coverage can be checked with CoreText `CTFontGetGlyphsForCharacters` or `fc-list :charset`.

## 2. Font shortlist

Sizes are the NFM Regular TTF measured from the repository tree (34 fonts cluster at 2.36–2.93 MB;
Budget 2.6 MB each). Stars are the upstream repo; NF download figures are the latest release asset.

| Font | Licence | Embed | Stars | NF release | Size |
|---|---|---|---|---|---|
| JetBrains Mono | OFL 1.1 | yes | 13.3k | ✓ | 2.57 MB |
| Fira Code | OFL 1.1 | yes | 82.2k | ✓ | 2.76 MB |
| Cascadia Code | OFL 1.1 | yes | 28.0k | ✓ | 2.93 MB |
| Hack | MIT | yes | 17.4k | ✓ | 2.78 MB |
| Source Code Pro | OFL 1.1 | yes | 20.5k | ✓ | 2.50 MB |
| IBM Plex Mono | OFL 1.1 | yes | 11.9k | ✓ | 2.46 MB |
| Commit Mono | MIT | yes | 2.2k | ✓ | ~2.5 MB |
| Monaspace (Argon) | OFL 1.1 | yes | 20.0k | ✓ | ~2.6 MB |
| Geist Mono | OFL 1.1 | yes | 3.8k | ✓ | ~2.6 MB |
| Maple Mono NF | OFL 1.1 | yes | 30.4k | own NF build | ~2 MB |
| Victor Mono | OFL 1.1 | yes | 3.8k | ✓ | 2.53 MB |
| Fantasque Sans Mono | OFL 1.1 | yes | 7.5k | ✓ | 2.62 MB |
| Inconsolata | OFL 1.1 | yes | 1.6k | ✓ | 2.40 MB |
| DejaVu Sans Mono | Bitstream Vera | yes | ~1.0k | ✓ | 2.81 MB |
| Noto Sans Mono | OFL 1.1 | yes | 2.5k | ✓ | 2.72 MB |
| Iosevka (optional) | OFL 1.1 | yes | 23.6k | ✓ | **14.4 MB** |
| Ubuntu Mono, Martian Mono, DM Mono, Red Hat Mono (optional) | UFL 1.0 / OFL | yes | small | ✓/✗ | ~2.5 MB |
| Monoid | unclear (no licence file) | ? | 8.0k | ✓ | 2.50 MB |
| Berkeley Mono | commercial | no | — | ✗ | — |
| SF Mono, Menlo | Apple licence | **no** | — | ✗ | — |

**Sizes that matter.** Symbols Nerd Font Mono once = 2.6 MB; the 15 shortlisted *unpatched* fonts
(Regular + Bold) ≈ **11–12 MB**. Shipping 15 patched NFM families × 3 styles would be 90–110 MB —
not shipped; patched families are installed on demand.

## 3. Themes

| Theme | Licence | Modes | Stars (proxy) | Ports / reach | ANSI 16 |
|---|---|---|---|---|---|
| Catppuccin | MIT | Mocha/Frappe/Macchiato + Latte | 20.0k org; 7.7k nvim | 342 in `ports.yml`, 362 org repos | yes |
| Tokyo Night | Apache-2.0 | Night/Storm/Moon + Day | 8.4k + 2.5k VS Code | terminal extras | yes |
| Dracula | MIT | dark | 23.6k; 524 org repos | alacritty/iterm/win-term ports | yes |
| Gruvbox | MIT | dark + light | 15.9k | classic | yes |
| Nord | MIT | dark | 6.9k + 2.6k vim | 37 org repos | yes |
| One Dark | MIT | dark | 1.8k (OneDark-Pro) | large VS Code base | yes |
| Rosé Pine | MIT | main/moon + Dawn | 1.6k + 3.1k nvim | 165 org repos | yes |
| Solarized | MIT | dark + light | 16.0k | oldest, wide | yes |
| Kanagawa | MIT | Wave/Dragon + Lotus | 6.5k | many | yes |
| Everforest | MIT | dark + light | 4.3k | many | yes |
| Ayu | MIT | dark/mirage + light | 0.9k | many | yes |
| base16 / tinted | MIT | any | — | 638 scheme YAMLs, 81 org repos | yes by design |
| Material, Monokai, Nightfox | MIT | dark (+light) | 0.6k / 1.5k / 4.1k | — | yes |

**Coverage evidence.** No large unbiased survey exists. The closest is an r/neovim survey
(Aug 2023, n≈90, self-selected, omitted Catppuccin, Nord and One Dark): Tokyo Night 22%,
Kanagawa 10%, Gruvbox 5%, Nightfox 5%; fonts JetBrains Mono 35%, Fira Code 15%, Hack 8%,
Source Code Pro 4%. **"60–70% covered by six themes" is a planning assumption, not a measured
fact.**

**Recommended default set (6):** Catppuccin (Mocha + Latte), Tokyo Night (Night + Day),
Gruvbox (dark + light), One Dark, Nord, Solarized (dark + light) — all MIT/Apache, all define the 16
ANSI colours, spanning pastel / blue / warm / neutral / high-contrast. Every other family is one
`fetch` away.

**Auto-derive from the terminal.** In raw mode send `OSC 10;?`, `OSC 11;?` and `OSC 4;0..15;?` in
one write, fence with DA1, 150 ms timeout (Terminal.app never replies; tmux answers OSC 4 and 11
itself since 3.3 / 2.6). Parse into roles (error = 1, success = 2, warn = 3, info = 4/6, accent =
most saturated, muted = fg blended 40% toward bg). If no reply: read kitty.conf / ghostty config /
alacritty.toml / wezterm lua / foot.ini, then `AppleInterfaceStyle` + `COLORFGBG`, then choose the
nearest curated theme by background/foreground.

**Contrast.** Clamp to WCAG 2.2 AA (1.4.3: 4.5:1 body, 3:1 large; 1.4.11: 3:1 UI). Measured
failures among popular *comment* colours: Nord 1.69:1, Tokyo Night 2.76, Solarized base01 2.79,
Dracula 3.03, Catppuccin overlay0 3.36 — never used for required text. State is never hue alone
(1.4.1); red-green CVD affects ~1 in 12 men, ~1 in 200 women.

## 4. Recommendations folded into §15.18

1. **Tiers:** `nerd` (icons from Symbols Nerd Font Mono + a primary face) → `unicode` (default,
   box/block/braille) → `ascii` (floor). The NFM font is the only icon source; never `NF` (2-cell).
2. **Ship:** Symbols Nerd Font Mono + 15 unpatched faces (Regular/Bold/Italic where they exist)
   ≈ 11–12 MB uncompressed, compressed in the binary; install on request into the user font dir;
   write a config marker block only with consent; `--undo` removes both.
3. **Detect:** env + terminal hint + config parse + `:glyphs test` (CPR width probe and a visual
   confirmation screen); no terminal API exists, so the user's own answer is final.
4. **Themes:** the six-family default set; `theme = terminal` derived by OSC queries; importers
   for the remaining families; user TOML themes always win.
5. **Contrast:** clamp to WCAG AA at import and at derivation; `theme check` reports failures.

## Sources

github.com/ryanoasis/nerd-fonts (README, releases v3.0.0/v3.5.0/v3.5.1, LICENSE,
patched-fonts/NerdFontsSymbolsOnly) · kitty FAQ (symbol_map) · wezterm.org/config/fonts ·
ghostty.org/docs/config (1.2.0 notes) · iterm2.com profile text docs · foot(5) · alacritty.org ·
vtdn.dev/docs/osc/osc4, /osc11 · terminfo.dev/osc · github.com/sargunv/has-nerd-font ·
developer.apple.com/forums/thread/127350 · w3.org/TR/WCAG22 · nei.nih.gov ·
catppuccin/catppuccin `resources/ports.yml` · dracula · folke/tokyonight.nvim ·
tinted-theming/schemes · reddit.com/r/neovim/comments/15coip2 (survey, Aug 2023).
