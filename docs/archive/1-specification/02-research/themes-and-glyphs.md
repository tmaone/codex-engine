# Themes and glyphs — round 5 research

Two asks: a ~25-theme default set picked for taste (soft, pastel, even colour distribution,
coherent, professional, minimal, Tron-like neon, futuristic) and Unicode glyphs used across the
TUI — timestamps, logs, repl, process panes. Probed 2026-12-21; raw data in `data/`.

## 1 · Method

69 palettes (bg, fg, ANSI 16) from `mbadolato/iTerm2-Color-Schemes` ghostty ports (MIT, 27.4k★) →
`data/theme-palettes.json`; comment hexes from each family's own repo (§6); WCAG 2.x contrast
computed → `data/theme-contrast.json`; licences and stars from the GitHub API. Glyph facts from UCD
`EastAsianWidth.txt`, `emoji/emoji-data.txt`, `UnicodeData.txt` (unicode.org/Public/UCD/latest/ucd)
and a CoreText glyph probe of 13
fonts (Menlo, Monaco, Courier New, Symbols Nerd Font Mono + 9 NFM faces) →
`data/glyph-inventory-probe.json`.

## 2 · Survey

**Contrast.** Only Solarized Light (4.13:1, #657b83 on #fdf6e3) and Cyberpunk Scarlet Protocol
(4.09) fail AA on body text; Tokyo Night Day is 4.52. Comments are the problem: 31 of 36 measured
pairs <4.5:1, 12 <3:1 — Nord 1.69, Everforest Light 2.08, Catppuccin Latte 2.30, One Dark 2.32,
Tokyo Night Storm 2.35, Oxocarbon 2.71, Rosé Pine Dawn 2.73, Tokyo Night Night 2.76, Solarized
Dark 2.79. Passing: Vesper 7.28, Flexoki Dark 5.19 (base-500), Solarized Light 4.99, Flexoki
Light 4.97, Synthwave '84 4.66 — the only neon comment that passes. `muted` must be derived.

**Coherence.** ANSI 1–6 mean chroma (lower = more even): Kanagawa Dragon 17, Nord 28, Everforest
31, Rosé Pine 33–36, Catppuccin 34; loudest: Synthwave 72, Neon 80, cyberpunk-icy 87, Dracula 59.

**Pastel shelf.** Catppuccin Latte, Rosé Pine Dawn, Gruvbox Light, Tokyo Night Day, Kanagawa
Lotus, Everforest Light, Flexoki Light, Ayu Light, Dawnfox/Dayfox, Nord Light, `seoul256-light`
(1.75k★, no licence field in the API). Soft dark: Catppuccin Mocha/Frappe/Macchiato, Rosé
Pine/Moon, Everforest, Kanagawa Dragon, Duskfox, Moonlight (MIT).

**Neon shelf.** Synthwave '84 (MIT, bg #262335), Synthwave Everything (#2a2139), `Neon` (#14161a,
fg #00fffc), `Cyberpunk` (#332a57), Cyberpunk Scarlet Protocol, Neon Purple/Arcade/Raincheck,
cyberpunk-icy, Tron. There is no canonical VS Code "Neon" — the marketplace returns 20+ unrelated
"Neon" themes; the only verifiable palette is the terminal scheme used here.

**Tron.** The commonly cited source is COLOURlovers 1406402 "Tron Legacy 2" (2011, CC-BY-NC-SA):
cyan #6FC3DF, orange **#DF740C** (not #DF8008), yellow #FFE64D, pane #E6FFFF, base #0C141F.
`JuanKman94/tron-contrib` (MIT, 11★) ports it: bg #0c141f, fg #6fc3df, cursor #ffe64d, ANSI 1/9
#f58c4b/#df740c, 3 #ffe64d, 6 #6fc3df, 14 #e6ffff — plus pure #00ff00/#ffff00, which is not soft.
Also ggsci `pal_tron` and daylerees' `TronLegacy.tmTheme` (#14191f).

**Licences.** Safe by default: Catppuccin, Gruvbox (README: MIT/X11), Nord, Solarized, Rosé Pine,
Kanagawa, Everforest, Ayu, Dracula, Nightfox, Flexoki, Vesper, Oxocarbon, Synthwave '84, Snazzy,
Night Owl, Gruvbox Material, Material, Sonokai, Edge, iTerm2-Color-Schemes collection (MIT);
Tokyo Night Apache-2.0. Out: Modus GPL-3.0, Zenburn GPL, City Lights CC BY-NC-ND, Monokai Pro
commercial (Sonokai is the MIT relative), the Tron palette itself CC-BY-NC-SA, Seoul256 has no
licence field in the API.

## 3 · Rubric and the recommended 25

Score = .30 Aesthetic fit + .25 Coherence + .20 Contrast headroom + .15 Distinctiveness + .10
Licence cleanliness, each 1–5 (coherence and contrast headroom read off the measured columns).
Palettes: `data/theme-palettes.json`, one entry per theme.

|#|theme|licence·mode·class|fg/bg|comment|score|
|---|---|---|---|---|---|
|1|`vesper`|MIT·dark·minimal|19.03|7.28|4.60|
|2|`kanagawa-wave`|MIT·dark·classic dark|11.26|3.33|4.60|
|3|`flexoki-light`|MIT·light·minimal|18.62|4.97|4.60|
|4|`flexoki-dark`|MIT·dark·minimal|11.98|5.19|4.60|
|5|`synthwave-84`|MIT·dark·neon|15.28|4.66|4.55|
|6|`rose-pine`|MIT·dark·pastel/soft|13.39|3.42|4.45|
|7|`everforest-dark`|MIT·dark·pastel/soft|8.62|3.21|4.45|
|8|`catppuccin-mocha`|MIT·dark·pastel/soft|11.34|3.36|4.45|
|9|`synthwave-everything`|MIT scheme·dark·neon|13.32|—|4.40|
|10|`gruvbox-dark`|MIT·dark·classic dark|10.75|4.02|4.35|
|11|`rose-pine-moon`|MIT·dark·pastel/soft|11.86|3.03|4.30|
|12|`rose-pine-dawn`|MIT·light·pastel/soft|6.66|2.73|4.25|
|13|`oxocarbon`|MIT·dark·minimal|16.43|2.71|4.20|
|14|`tron-legacy`|MIT port; palette CC-BY-NC-SA·dark·neon|9.29|5.85|4.10|
|15|`gruvbox-light`|MIT·light·light|10.22|3.24|4.00|
|16|`catppuccin-latte`|MIT·light·pastel/soft|7.06|2.30|4.00|
|17|`cyberpunk`|MIT scheme·dark·neon|10.36|—|3.85|
|18|`nord`|MIT·dark·classic dark|9.25|1.69|3.70|
|19|`kanagawa-lotus`|MIT·light·light|6.19|2.93|3.70|
|20|`neon`|MIT scheme·dark·neon|14.41|—|3.60|
|21|`tokyo-night-night`|Apache-2.0·dark·classic dark|10.59|2.76|3.55|
|22|`tokyo-night-day`|Apache-2.0·light·light|4.52|—|3.35|
|23|`everforest-light`|MIT·light·pastel/soft|4.66|2.08|3.35|
|24|`solarized-dark`|MIT·dark·classic dark|4.75|2.79|3.25|
|25|`one-dark`|MIT·dark·classic dark|7.22|2.32|3.10|

7 light, 18 dark; 5 neon; 7 pastel/soft. "—" = no comment hex published in the port.
`tron-legacy` uses tron-contrib's MIT values; its palette provenance is CC-BY-NC-SA, so the
attribution line must say so. **Bench (importer-only):** Catppuccin Macchiato/Frappe, Tokyo Night
Storm/Moon, Kanagawa Dragon, Gruvbox Material, Ayu (dark/mirage/light), Dracula, Nightfox's seven
variants, Snazzy, Night Owl, Monokai Classic, Material, Sonokai, Edge Light, Monokai Pro Light,
Seoulbones, Moonlight, Modus, Zenburn, City Lights.

## 4 · Unicode glyphs

EAW = East Asian Width (N narrow, A ambiguous); cov = fonts holding the glyph, of 13 (Menlo,
Monaco, Courier New, Symbols Nerd Font Mono + 9 NFM faces). 29 rows, ~55 symbols.

|sym|code|name|EAW|cov|use|
|---|---|---|---|---|---|
|`─│`|U+2500 U+2502|light horizontal / vertical|A|12/13|rules, pane edges|
|`┄╌`|U+2504 U+254C|light triple / double dash|A/N|10/13|provisional rule; drop target|
|`╭╮╯╰`|U+256D…2570|light arc corners|A|10/13|rounded corners (default)|
|`├└`|U+251C U+2514|light vert+right / up+right|A|12/13|tree branches|
|`▸▾`|U+25B8 U+25BE|black right / down small triangle|N|5/13|collapsed · expanded|
|`▲▼`|U+25B2 U+25BC|black up / down triangle|A|9/13|scroll indicators|
|`●○`|U+25CF U+25CB|black / white circle|A|9/13|focus · idle|
|`◆◇`|U+25C6 U+25C7|black / white diamond|A|8/13|managed · unmanaged|
|`◌`|U+25CC|dotted circle|N|7/13|stale · placeholder|
|`█▌▐`|U+2588 U+258C U+2590|full block; left / right half|A/N|11/13|fill; scrollbar thumb|
|`░`|U+2591|light shade|N|11/13|progress track|
|`▏▎▍…█`|U+258F…2588|left one-eighth … full block|A|10/13|8-step fill ramp|
|`▁▃▅▇`|U+2581…2587|lower one-eighth … seven-eighths|A|10/13|block sparkline (blocks only)|
|`▖▗▘▝`|U+2596…259D|quadrants|N|10/13|block-frame corners|
|`⠋⠙⠹…⠏`|U+280B…280F|braille dots (10 glyphs)|N|9/13|spinner|
|`⣀⣿`|U+28C0 U+28FF|braille dots-78 / dots-12345678|N|9/13|braille sparkline|
|`⠿`|U+283F|braille dots-123456|N|9/13|static busy · evaluating|
|`↑↓→←`|U+2191…2190|up, down, right, left arrows|A|9/13|ahead · behind · symlink · back|
|`⚠✓✕`|U+26A0 U+2713 U+2715|warning sign; check mark; x|N|3–6/13|warn · ok · error|
|`❯`|U+276F|heavy right angle quote|N|11/13|prompt chevron|
|`▪▫`|U+25AA U+25AB|small black / white square|N|8/13|list markers|
|`·•∙`|U+00B7 U+2022 U+2219|middle dot; bullet; bullet operator|A/N|9–12/13|separators|
|`—…‹›«»`|U+2014 U+2026 U+2039 U+203A U+00AB U+00BB|dashes, ellipsis, angle quotes|A/N|12/13|dash, truncation, quoting|
|`×−`|U+00D7 U+2212|multiplication; minus sign|A/N|12/13|arithmetic|
|`≤≥≠≈∞°±§†`|U+2264 U+2265 U+2260 U+2248 U+221E U+00B0 U+00B1 U+00A7 U+2020|math and marks|A|11/13|comparisons, units, notes|
|`²³¹⁰⁴–⁹⁺⁻`|U+00B2…U+207B|superscript digits and signs|A/N|6–11/13|exponents (⁺⁻ weak)|
|`₀₁₃`|U+2080 U+2081 U+2083|subscripts|A/N|8/13|indices|
|`⌫⏎⌘⌥`|U+232B U+23CE U+2318 U+2325|backspace, return, ⌘, ⌥|N|5–7/13|key hints|
|`◷`|U+25F7|circle upper-right quadrant|N|6/13|text-mode clock · timer|

**Width.** Almost everything a TUI draws is EAW `A` — box drawing, blocks, arrows, triangles,
dashes, `·`, `§`, `°`, `±`, `²`, superscripts, math. Under UAX #11 `A` is context-dependent:
narrow outside East Asian legacy contexts, wide inside; wcwidth defaults it to 1, but iTerm2 has
an "ambiguous characters are double-width" switch and some CJK locales flip it — that breaks every
border. Assume narrow, never enable it, let `:glyphs test` confirm.

**Coverage.** Menlo, Monaco and Courier New have **no braille** (U+2800–28FF); JetBrains Mono,
Fira Code, Caskaydia, Hack, DejaVu and the NFM builds do. Braille spinners and sparklines need
the shipped font or a fallback, and `:glyphs test` must probe U+280B. Current spec glyphs that
measure poorly: `▸▾` 5/13 (Monaco, Courier, Fira Code, Commit, Geist, 0xProto, Noto lack it),
`⚠` 3/13, `✓` 6/13, `✕` 4/13, `⚑` 2/13, `⋯` 5/13, `◈` 5/13. `① ②` and `Ⅰ Ⅱ Ⅲ` are 0–1/13 and
EAW `A`: don't use them. `⏴⏵`, `⧖⧗` and `⏱` are in none of the 13.

**Emoji and clock.** `Emoji_Presentation=Yes` = always emoji, two cells. The full set is 80 ranges
(exact list in `emoji-data.txt`); the 33 BMP ones are U+231A–231B, 23E9–23EC, 23F0, 23F3,
25FD–25FE, 2614–2615, 2648–2653, 267F, 2693, 26A1, 26AA–26AB, 26BD–26BE, 26C4–26C5, 26CE, 26D4,
26EA, 26F2–26F3, 26F5, 26FA, 26FD, 2705, 270A–270B, 2728, 274C, 274E, 2753–2755, 2757,
2795–2797, 27B0, 27BF, 2B1B–2B1C, 2B50, 2B55. The other 47 are supplementary-plane: most of the
pictograph blocks U+1F300–1FAFF, plus flags U+1F1E6–1F1FF, U+1F004, 1F0CF, 1F18E, 1F191–1F19A,
the enclosed-alphanumeric set inside 1F201–1F251 and the **clock faces U+1F550–1F567**. `⌛` U+231B (the evaluating glyph), `⏳`,
`⏰`, `⌚`, 🕐–🕧 are all in it: replace them. No non-emoji clock has good coverage — `⏱`, `⧗`
are emoji-or-absent, `◷` is text at 6/13. Use `⠿` / braille spinner. Second trap:
`Emoji=Yes, Emoji_Presentation=No` is text by default but becomes emoji (2 cells, colour) where the
font lacks it — `⚠` (missing in 10/13), `▪▫` U+25AA–25AB, `↔ ↕` U+2194–2199, `↩` U+21A9, `⚙`
U+2699. Prefer Emoji=No: `✓`, `✕`, `❯`, `◌`, all box and braille.

**Clusters.** UAX #29 treats a ZWJ sequence, flag, keycap (`1️⃣` = `1`+FE0F+20E3) or skin-tone
modifier as one cell; legacy terminals count codepoints (👨‍👩‍👧 = 6 cells vs 2). kitty always
clusters; Ghostty, WezTerm, foot, Contour implement mode 2027; xterm, Alacritty, tmux,
Terminal.app, iTerm2 do not (ucs-detect: 56% no support). VS16/VS15 are zero-width in legacy
terminals and change width under 2027. Policy: no ZWJ, no VS16, no keycaps, no flags, no
modifiers; every glyph is one N/A codepoint.

## 5 · Folded into §15.13 and §15.18.3

1. Default set = the 25 above (ids as written), 7 light / 5 neon / 7 pastel; `terminal` stays;
   the bench is importer-only.
2. Licences: MIT/Apache only; GPL (Modus, Zenburn), CC BY-NC-ND (City Lights), commercial
   (Monokai Pro) and the CC-BY-NC-SA Tron palette stay out of the shipped set or behind the note.
3. `muted` is derived, never copied: every shipped theme's published comment fails AA except
   Vesper, Flexoki, Solarized Light, Synthwave '84; `theme check` fails muted <4.5:1 on bg/panel.
4. Glyphs: Emoji=No, one codepoint, EAW-N preferred; `▸▾`→`› v`, `⚠`→`!`, `✓`→`+`, `✕`→`x` when
   absent; `①②`/`Ⅰ` banned; braille needs a coverage probe; `⌛`→`⠿`.

## 6 · Sources

`github.com/mbadolato/iTerm2-Color-Schemes` (LICENSE MIT) · `catppuccin/palette` `palette.json` ·
`folke/tokyonight.nvim` `colors/{night,day,storm,moon}.lua` · `morhetz/gruvbox` `colors/gruvbox.vim`
· `nordtheme/nord` `src/nord.css` · `rose-pine/neovim` `palette.lua` · `rebelot/kanagawa.nvim`
`colors.lua`, `themes.lua` · `sainnhe/everforest` `autoload/everforest.vim` · `EdenEast/nightfox.nvim`
`palette/*.lua` · `atom/one-dark-syntax` `styles/{colors,syntax-variables}.less` ·
`dracula/dracula-theme` README · `kepano/flexoki` README · `raunofreiberg/vesper` theme JSON ·
`robb0wen/synthwave-vscode` theme JSON · `ayu-theme/ayu-colors` · `protesilaos/modus-themes`
(GPL-3.0) · `jnurmine/Zenburn` (GPL) · `Yummygum/city-lights-syntax-vsc` (CC BY-NC-ND 4.0) ·
`JuanKman94/tron-contrib` Xresources (MIT) · `colourlovers.com/palette/1406402/Tron-Legacy-2`
(CC-BY-NC-SA) · `nanx.me/ggsci/reference/pal_tron.html` · `daylerees/colour-schemes`
`legacy/TronLegacy.tmTheme` · VS Code Marketplace "Neon" search · `w3.org/TR/WCAG22` ·
`unicode.org/reports/tr11` (UAX #11), `tr29`, `tr51`; UCD data files · `mitchellh.com/writing/
grapheme-clusters-in-terminals` · `vtdn.dev/docs/decset/mode2027-grapheme` ·
`ucs-detect.readthedocs.io/results.html` · CoreText probe (`data/glyph-inventory-probe.json`).
