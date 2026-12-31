# docs/assets — the codex-engine brand assets

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="lockup.svg">
    <img src="lockup-light.svg" alt="codex engine" width="280">
  </picture>
</p>

The mark is **the symbol**: a rotated square — the cell — holding the prompt `›` with a subtle
cursor block to its right. It is the graph cell you type into: the rotated square is the pane /
cell of the graph, the chevron is the terminal prompt, the cursor is the wait for input. It was
chosen from three rounds of concepts (`brand/mockups/` holds the exploration; round 4 converged on
the symbol alone).

Palette — pastel neon on ink:

| role | colour | hex |
|---|---|---|
| the cell (diamond) | teal | `#5fd3c4` |
| the prompt, the cursor (and nodes where a composition has them) | lavender | `#b3a6ff` |
| background | ink | `#0b0d10` |
| panel | — | `#11151a` |
| text | — | `#e9eef4` |
| dim text | — | `#8b97a5` |
| light-background variants | teal · lavender · ink | `#0e8f84` · `#5a48c9` · `#141a21` |

Amber `#e8b16a` is retired from the brand (it read as other products' palettes); the CLI help's
accent is the one place still on amber — carried for a later pass.

## Files

| file | what | use |
|---|---|---|
| `symbol.svg` | the symbol, colour, for **dark** backgrounds | docs, dark headers, slides |
| `symbol-light.svg` | the symbol, colour, for **light** backgrounds | light pages, print |
| `symbol-mono-dark.svg` · `symbol-mono-light.svg` | single-colour symbol | stamps, watermarks, one-colour contexts |
| `lockup.svg` · `lockup-light.svg` | symbol + `codex engine` wordmark (300×64) | README header, site brand, title slides |
| `favicon.svg` | the symbol on a rounded ink tile (64 grid) | browsers (`rel="icon"`, SVG) |
| `favicon.ico` | 16 + 32 + 48 px tile | legacy browsers, GitHub |
| `favicon-16.png` · `favicon-32.png` · `favicon-48.png` | tile at 16/32/48 | raster favicon fallbacks |
| `apple-touch-icon.png` | 180 px full-bleed ink tile | iOS home screen |
| `icon-192.png` · `icon-512.png` | PWA / app icons | manifests |
| `og.png` · `og.svg` | the 1200×630 link-preview card | Open Graph / Twitter cards |
| `make_assets.py` | regenerates every file above and copies the site set into `site/` | — |

The site (`site/`) carries copies of `favicon.svg`, `favicon.ico`, `apple-touch-icon.png`,
`og.png`, `symbol.svg` because GitHub Pages deploys `site/` alone; `make_assets.py` writes them.

## The OG card

<img src="og.png" alt="the codex-engine link-preview card: the symbol, the wordmark, the tagline" width="480">

`og.png` (1200×630) is the link-preview card — the site's `og:image` and `twitter:image`
(live at <https://tmaone.github.io/codex-engine/og.png>), so every link to the site or the repo
in a chat, issue or social post shows the symbol and the tagline. It is not displayed on the
page itself; this is the preview.

## Usage rules

- **Clear space**: keep at least 25 % of the mark's width free on every side (≈ 11 units in the
  64 grid). Nothing enters the diamond.
- **Minimum sizes**: favicon 16 px; the symbol alone 24 px; the horizontal lockup 120 px wide.
- **Colour**: the diamond is teal, the prompt and cursor lavender, on ink or transparent. The
  light variants are for light backgrounds; the mono variants for single-colour reproduction.
- **Don't**: recolour outside the palette (no amber, no red/green), add glows, gradients or
  shadows to the symbol, rotate or mirror it, re-space the chevron or the cursor, thicken the
  diamond outline, or place the colour symbol on a busy photo (use the mono variant on a solid
  plate instead).
- **Favicon**: always the ink tile (`favicon.svg` / `.ico`), never the bare symbol on a
  transparent background — the tile holds on both light and dark tab bars.

## Regenerating

```bash
python3 docs/assets/make_assets.py     # needs rsvg-convert (librsvg) for the PNG renders
```

Edit `make_assets.py` for any geometry or colour change, run it, and commit both the script and
the outputs (plus the `site/` copies it writes).

## Where the assets are wired

- `README.md` — the lockup (theme-switched with `<picture>`) and the Brand section.
- `site/index.html` — favicon links, `og:` / `twitter:` meta, `theme-color`, the brand mark in the
  header (inline SVG), the OG card.
- `site/style.css` — `--accent: #5fd3c4`, `--accent-2: #b3a6ff`, `--wip: #b3a6ff`.
- `docs/README.md` — the assets row in the areas table.
- Exploration only: `brand/mockups/` (concept sheets, rounds 1–4).
