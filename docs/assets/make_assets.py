#!/usr/bin/env python3
"""Build the codex-engine brand assets in docs/assets/ (and the site/ copies).

The mark — "the symbol": the rotated square (the cell) holding the prompt › with the
subtle cursor block to its right. Palette: teal #5fd3c4 (the cell), lavender #b3a6ff
(the prompt, the cursor), ink #0b0d10. Light variants: #0e8f84, #5a48c9, #141a21.

Usage:  python3 docs/assets/make_assets.py
Requires rsvg-convert (librsvg) for the PNG renders; the SVGs and the .ico are pure Python.
"""
from __future__ import annotations

import shutil
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SITE = ROOT / "site"

TEAL, LAV, INK = "#5fd3c4", "#b3a6ff", "#0b0d10"
L_TEAL, L_LAV, L_INK = "#0e8f84", "#5a48c9", "#141a21"
TEXT, DIM = "#e9eef4", "#8b97a5"
L_TEXT, L_DIM = "#141a21", "#5c6875"
MONO = "ui-monospace, 'SF Mono', SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace"


def symbol(teal: str = TEAL, lav: str = LAV, stroke: float = 1.0, mono: str | None = None) -> str:
    """The symbol paths in the 64-grid (diamond r=21, chevron, cursor)."""
    t = mono or teal
    l = mono or lav
    return (
        f'<path d="M32 11 L53 32 L32 53 L11 32 Z" fill="none" stroke="{t}" '
        f'stroke-width="{3.0 * stroke:.2f}" stroke-linejoin="round"/>\n'
        f'<path d="M27.5 23 L36.5 32 L27.5 41" fill="none" stroke="{l}" '
        f'stroke-width="{3.4 * stroke:.2f}" stroke-linecap="round" stroke-linejoin="round"/>\n'
        f'<rect x="40" y="28.5" width="2.6" height="7" rx="1.2" fill="{l}" opacity="0.55"/>'
    )


def svg(body: str, w: int = 64, h: int = 64, label: str = "codex engine") -> str:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" '
        f'role="img" aria-label="{label}">\n{body}\n</svg>\n'
    )


def tile(stroke: float = 1.15) -> str:
    """The ink rounded tile with the symbol — the favicon / app icon."""
    return (
        f'<rect width="64" height="64" rx="14" fill="{INK}"/>\n'
        f'<g transform="translate(32 32) scale(1.12) translate(-32 -32)">\n'
        f"{symbol(stroke=stroke)}\n</g>"
    )


def lockup(light: bool = False) -> str:
    teal, lav = (L_TEAL, L_LAV) if light else (TEAL, LAV)
    text, dim = (L_TEXT, L_DIM) if light else (TEXT, DIM)
    return (
        f'<g>{symbol(teal, lav)}</g>\n'
        f'<text x="76" y="41" font-family="{MONO}" font-size="30" fill="{text}" letter-spacing="0.5">'
        f'<tspan font-weight="700">codex</tspan><tspan dx="10" fill="{dim}">engine</tspan></text>'
    )


def og_card() -> str:
    return (
        '<defs>\n'
        '  <radialGradient id="bg" cx="18%" cy="12%" r="120%">\n'
        '    <stop offset="0" stop-color="#16212b"/><stop offset="0.62" stop-color="#0b0d10"/>\n'
        '  </radialGradient>\n'
        '</defs>\n'
        '<rect width="1200" height="630" fill="url(#bg)"/>\n'
        '<g transform="translate(84 84) scale(2.2)">\n' + symbol() + '\n</g>\n'
        f'<text x="84" y="330" font-family="{MONO}" font-size="76" font-weight="700" fill="{TEXT}" '
        'letter-spacing="-1">codex engine</text>\n'
        f'<text x="84" y="392" font-family="{MONO}" font-size="25" fill="{DIM}">'
        "One typed, addressable graph of a machine's live configuration.</text>\n"
        f'<text x="84" y="566" font-family="{MONO}" font-size="20" fill="{TEAL}" letter-spacing="2">'
        'PRE-ALPHA · RUST · MACOS &amp; LINUX</text>\n'
        f'<text x="1116" y="566" text-anchor="end" font-family="{MONO}" font-size="20" fill="{DIM}">'
        'github.com/tmaone/codex-engine</text>'
    )


def write_ico(path: Path, pngs: list[tuple[int, bytes]]) -> None:
    header = struct.pack("<HHH", 0, 1, len(pngs))
    entries = b""
    blob = b""
    offset = 6 + 16 * len(pngs)
    for size, data in pngs:
        w = size if size < 256 else 0
        entries += struct.pack("<BBBBHHII", w, w, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
        blob += data
    path.write_bytes(header + entries + blob)


def rsvg(svg_text: str, out: Path, w: int, h: int) -> None:
    tmp = out.with_suffix(".tmp.svg")
    tmp.write_text(svg_text)
    subprocess.run(["rsvg-convert", "-w", str(w), "-h", str(h), str(tmp), "-o", str(out)], check=True)
    tmp.unlink()


def main() -> int:
    HERE.mkdir(parents=True, exist_ok=True)

    # --- the symbol (SVG) ---
    (HERE / "symbol.svg").write_text(svg(symbol()))
    (HERE / "symbol-light.svg").write_text(svg(symbol(L_TEAL, L_LAV)))
    (HERE / "symbol-mono-dark.svg").write_text(svg(symbol(mono=TEXT)))
    (HERE / "symbol-mono-light.svg").write_text(svg(symbol(mono=L_INK)))

    # --- the lockups ---
    (HERE / "lockup.svg").write_text(svg(lockup(False), 300, 64, "codex engine"))
    (HERE / "lockup-light.svg").write_text(svg(lockup(True), 300, 64, "codex engine"))

    # --- the favicon / app tile ---
    fav = svg(tile(1.15), 64, 64, "codex engine")
    (HERE / "favicon.svg").write_text(fav)
    fav16 = svg(tile(1.5), 64, 64, "codex engine")
    fav48 = svg(tile(1.0), 64, 64, "codex engine")
    (HERE / "favicon-16.png").unlink(missing_ok=True)
    rsvg(fav16, HERE / "favicon-16.png", 16, 16)
    rsvg(fav, HERE / "favicon-32.png", 32, 32)
    rsvg(fav48, HERE / "favicon-48.png", 48, 48)
    pngs = [(s, (HERE / f"favicon-{s}.png").read_bytes()) for s in (16, 32, 48)]
    write_ico(HERE / "favicon.ico", pngs)

    # --- touch / PWA icons ---
    touch = svg(f'<rect width="180" height="180" fill="{INK}"/>\n'
                f'<g transform="translate(90 90) scale(2.4) translate(-32 -32)">\n{symbol()}\n</g>',
                180, 180)
    rsvg(touch, HERE / "apple-touch-icon.png", 180, 180)
    for s in (192, 512):
        rsvg(fav, HERE / f"icon-{s}.png", s, s)

    # --- the OG card ---
    og = svg(og_card(), 1200, 630, "codex engine")
    (HERE / "og.svg").write_text(og)
    rsvg(og, HERE / "og.png", 1200, 630)

    # --- the site copies (Pages deploys site/ only) ---
    for name in ("favicon.svg", "favicon.ico", "apple-touch-icon.png", "og.png", "symbol.svg"):
        shutil.copy2(HERE / name, SITE / name)

    print("assets written to", HERE)
    for p in sorted(HERE.iterdir()):
        if p.name != "make_assets.py":
            print(f"  {p.name:24s} {p.stat().st_size:>7d} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
