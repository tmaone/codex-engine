#!/usr/bin/env python3
"""Round 4 — convergence: ONE symbol (rotated square + prompt › + subtle cursor) and the ring compositions (R4, R3 refined; R1 reference)."""
from pathlib import Path
import math

P = {
 'ink':'#0b0d10','panel':'#11151a','line':'#1f2730','frame':'#2b3745',
 'text':'#d8dee6','dim':'#8b97a5','teal':'#5fd3c4','mint':'#9ae6dc','lav':'#b3a6ff',
 'rose':'#f2a7c3','ok':'#7fd88f',
 'lite_ink':'#141a21','lite_teal':'#0e8f84','lite_lav':'#5a48c9','lite_frame':'#c2ccd8',
}

def cols(theme):
    if theme == 'dark':
        return P['teal'], P['lav'], P['frame']
    if theme == 'light':
        return P['lite_teal'], P['lite_lav'], P['lite_frame']
    if theme == 'mono-dark':
        return '#e9eef4', '#e9eef4', '#e9eef4'
    return '#141a21', '#141a21', '#141a21'

def symbol(cx, cy, r, teal, lav, s=1.0):
    """The consolidated symbol: diamond of radius r at (cx,cy), chevron inside, subtle cursor."""
    k = r / 21.0
    # chevron + cursor coordinates scaled from the r=21 design (diamond centre 32,32)
    def X(x): return cx + (x - 32) * k
    def Y(y): return cy + (y - 32) * k
    chev = f'<path d="M{X(27.5):.1f} {Y(23):.1f} L{X(36.5):.1f} {Y(32):.1f} L{X(27.5):.1f} {Y(41):.1f}" fill="none" stroke="{lav}" stroke-width="{3.4*k*s:.2f}" stroke-linecap="round" stroke-linejoin="round"/>'
    cw, ch = 2.6*k, 7*k
    cur = f'<rect x="{X(40):.1f}" y="{Y(28.5):.1f}" width="{cw:.2f}" height="{ch:.2f}" rx="{1.2*k:.2f}" fill="{lav}" opacity="0.55"/>'
    dia = f'<path d="M{cx:.1f} {cy-r:.1f} L{cx+r:.1f} {cy:.1f} L{cx:.1f} {cy+r:.1f} L{cx-r:.1f} {cy:.1f} Z" fill="none" stroke="{teal}" stroke-width="{3.0*k*s:.2f}" stroke-linejoin="round"/>'
    return dia + chev + cur

def mark(kind, size, theme='dark', stroke_scale=1.0):
    teal, lav, frame = cols(theme)
    s = stroke_scale
    if kind == 'S':  # the symbol
        g = symbol(32, 32, 21, teal, lav, s)
    elif kind in ('R4a', 'R4b'):  # open ring + boundary nodes + the symbol inside
        half = 42 if kind == 'R4a' else 34
        r = 26
        x = 32 + r * math.cos(math.radians(half))
        y1 = 32 - r * math.sin(math.radians(half))
        y2 = 32 + r * math.sin(math.radians(half))
        g = (f'<path d="M{x:.1f} {y1:.1f} A{r} {r} 0 1 0 {x:.1f} {y2:.1f}" fill="none" stroke="{frame}" stroke-width="{1.8*s}"/>'
             f'<circle cx="{x:.1f}" cy="{y1:.1f}" r="{2.6*s:.2f}" fill="{lav}"/>'
             f'<circle cx="{x:.1f}" cy="{y2:.1f}" r="{2.6*s:.2f}" fill="{lav}"/>'
             + symbol(32, 32, 15, teal, lav, s))
    elif kind in ('R3a', 'R3b'):  # hex mesh + the symbol inside
        r = 25
        pts = [(32 + r * math.cos(math.radians(a)), 32 - r * math.sin(math.radians(a)))
               for a in ([60, 120, 180, 240, 300] if kind == 'R3a' else [0, 60, 120, 180, 240, 300])]
        if kind == 'R3a':
            d = f'M{pts[0][0]:.1f} {pts[0][1]:.1f} H{pts[1][0]:.1f} L{pts[2][0]:.1f} {pts[2][1]:.1f} L{pts[3][0]:.1f} {pts[3][1]:.1f} H{pts[4][0]:.1f}'
        else:
            d = f'M{pts[0][0]:.1f} {pts[0][1]:.1f} ' + ' '.join(f'L{p[0]:.1f} {p[1]:.1f}' for p in pts[1:]) + ' Z'
        nodes = ''.join(f'<circle cx="{p[0]:.1f}" cy="{p[1]:.1f}" r="{2.4*s:.2f}" fill="{lav}"/>' for p in pts)
        g = (f'<path d="{d}" fill="none" stroke="{frame}" stroke-width="{1.7*s}" stroke-linejoin="round"/>'
             + nodes + symbol(32, 32, 14, teal, lav, s))
    elif kind == 'R1':  # reference: open orbit + chevron in the gap + centre dot
        g = (f'<path d="M48.7 12.1 A26 26 0 1 0 48.7 51.9" fill="none" stroke="{frame}" stroke-width="{1.8*s}"/>'
             f'<path d="M32 18 L46 32 L32 46 L18 32 Z" fill="none" stroke="{teal}" stroke-width="{3.0*s}" stroke-linejoin="round"/>'
             f'<path d="M48 24 L56 32 L48 40" fill="none" stroke="{lav}" stroke-width="{3.0*s}" stroke-linecap="round" stroke-linejoin="round"/>'
             f'<circle cx="32" cy="32" r="{3.2*s:.2f}" fill="{teal}"/>')
    else:  # R1s — reference with the symbol inside
        g = (f'<path d="M48.7 12.1 A26 26 0 1 0 48.7 51.9" fill="none" stroke="{frame}" stroke-width="{1.8*s}"/>'
             + symbol(32, 32, 15, teal, lav, s))
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 64 64">{g}</svg>'

def favicon_svg(kind, size):
    return mark(kind, size, 'dark', stroke_scale=1.35)

def lockup(kind, size=30, theme='dark'):
    mk = mark(kind, size, theme)
    ink, dimc = ('#141a21', '#5c6875') if theme == 'light' else ('#e9eef4', '#8b97a5')
    return (f'<span class="lockup">{mk}<span class="wm" style="font-size:{int(size*0.72)}px;color:{ink}">'
            f'<span class="wm-k">codex</span><span class="wm-e" style="color:{dimc}">engine</span></span></span>')

CONCEPTS = [
 ('S', 'The symbol', 'the consolidated mark: the rotated square holding the prompt › with the subtle cursor block to its right',
  'encodes: rotated square (cell) · prompt › · cursor', '+ the one symbol everything else composes with; clean at every size', '− the graph and the wrap now live in the ring compositions, not in the symbol itself'),
 ('R4a', 'Open ring — boundary nodes (±42°)', 'the arc open at the right with a node at each end of the gap, the symbol inside',
  'encodes: symbol (cell + prompt) · open ring (system) · boundary nodes', '+ the ring opens where the prompt points; nodes mark the boundary', '− gap a touch wide at 16 px; check the node–cell spacing'),
 ('R4b', 'Open ring — boundary nodes (±34°)', 'the same with a narrower gap: the nodes sit closer, the opening tighter',
  'encodes: symbol · open ring · boundary nodes', '+ tighter, more deliberate opening; the nodes frame the cell better', '− the opening reads less as an exit'),
 ('R3a', 'Hex mesh — open east', 'the hexagon of five nodes and edges, open at the east, the symbol inside',
  'encodes: symbol · mesh ring (nodes + edges) · open boundary', '+ the most "network" of the set; angular and architectural', '− at 16 px the edges vanish; needs a cut with only the nodes'),
 ('R3b', 'Hex mesh — closed', 'the closed hexagon of six nodes, the east node sitting where the prompt points, the symbol inside',
  'encodes: symbol · closed mesh ring · node at the exit', '+ the prompt inside points at the boundary node — the cell reaching the network; complete and calm', '− closed boundary: the "exit" is implied by the node, not an opening'),
 ('R1', 'Open orbit — reference', 'round-3 R1 kept for comparison: arc, chevron in the gap, centre dot',
  'encodes: rotated square · chevron in the gap · centre dot · open ring', '+ the airiest of the ring family', '− the dot inside with the chevron outside splits the prompt from the cell'),
 ('R1s', 'Open orbit — with the symbol', 'R1 with the symbol inside instead of the dot, the gap left empty',
  'encodes: symbol · open ring', '+ comparable with R4: same symbol, same open ring, no boundary nodes', '− the gap is empty: nothing marks the boundary'),
]

def card(kind, name, what, enc, pros, watch):
    return f"""
<div class="card">
  <div class="ch"><span class="k">{kind}</span><span class="nm">{name}</span></div>
  <div class="row big">
    <div class="slot dark">{mark(kind, 112)}</div>
    <div class="slot dark s28">{mark(kind, 28)}</div>
    <div class="slot dark s16">{mark(kind, 16)}</div>
    <div class="slot light">{mark(kind, 64, 'light')}</div>
    <div class="slot light s28">{mark(kind, 28, 'light')}</div>
    <div class="slot light mono">{mark(kind, 28, 'mono-light')}</div>
  </div>
  <p class="what">{what}</p>
  <p class="enc">{enc}</p>
  <p class="note"><b>+</b> {pros}</p>
  <p class="note"><b>−</b> {watch}</p>
  <div class="row lock">{lockup(kind, 30)}</div>
</div>"""

def build():
    sw = ''.join(f'<div class="sw"><i style="background:{P[k]}"></i><span>{k}</span><code>{P[k]}</code></div>'
                 for k in ['ink','panel','line','text','dim','teal','mint','lav','rose'])
    sym = card(*CONCEPTS[0])
    rings = ''.join(card(*c) for c in CONCEPTS[1:])
    fav = ''
    for c in CONCEPTS:
        kind = c[0]
        fav += (f'<div class="fav"><div class="fb">{favicon_svg(kind, 16)}</div><div class="fb">{favicon_svg(kind, 32)}</div>'
                f'<div class="fb lb">{mark(kind, 16, "light", 1.35)}</div><div class="fb lb">{mark(kind, 32, "light", 1.35)}</div>'
                f'<span class="fk">{kind}</span></div>')
    apps = ''.join(f'<div class="appicon">{mark(c[0], 96)}</div>' for c in CONCEPTS)
    return f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>codex-engine — round 4: convergence (the symbol + the ring)</title>
<style>
:root {{
  --ink:#0b0d10; --panel:#11151a; --line:#1f2730; --frame:#2b3745; --text:#d8dee6; --dim:#8b97a5;
  --teal:#5fd3c4; --mint:#9ae6dc; --lav:#b3a6ff; --rose:#f2a7c3; --ok:#7fd88f;
  --mono: ui-monospace, "SF Mono", SFMono-Regular, Menlo, Consolas, "Liberation Mono", monospace;
  --sans: -apple-system, BlinkMacSystemFont, "Segoe UI", Inter, Roboto, Helvetica, Arial, sans-serif;
}}
* {{ box-sizing: border-box; }}
body {{ margin:0; background:var(--ink); color:var(--text); font:15px/1.6 var(--sans); -webkit-font-smoothing:antialiased; }}
.wrap {{ max-width: 1180px; margin: 0 auto; padding: 36px 28px 72px; }}
h1 {{ font: 600 26px/1.2 var(--mono); margin: 0 0 6px; color:#e9eef4; letter-spacing:-.01em; }}
.sub {{ color: var(--dim); margin: 0 0 26px; max-width: 920px; }}
h2 {{ font: 600 12.5px/1 var(--mono); letter-spacing:.09em; text-transform: uppercase; color: var(--dim); margin: 38px 0 14px; }}
code {{ font-family: var(--mono); font-size: .92em; }}
.grid {{ display:grid; grid-template-columns: repeat(auto-fill, minmax(340px, 1fr)); gap: 16px; }}
.grid.one {{ grid-template-columns: 1fr; }}
.card {{ background: var(--panel); border:1px solid var(--line); border-radius: 12px; padding: 16px 16px 14px; }}
.ch {{ display:flex; align-items:center; gap:10px; margin-bottom: 10px; }}
.k {{ font: 700 12px/1 var(--mono); color:#06110f; background: var(--teal); border-radius: 5px; padding: 5px 7px; }}
.nm {{ font: 600 15px/1.2 var(--mono); color:#e9eef4; }}
.row {{ display:flex; align-items:flex-end; gap:10px; flex-wrap: wrap; }}
.slot {{ display:flex; align-items:center; justify-content:center; border-radius: 10px; }}
.slot.dark {{ background: #0b0d10; border:1px solid var(--line); padding: 8px; }}
.slot.light {{ background: #f3f5f8; border:1px solid #dde3ea; padding: 8px; }}
.slot.s16 {{ width: 40px; height: 40px; padding: 4px; }}
.slot.s28 {{ width: 48px; height: 48px; padding: 6px; }}
.slot.big {{ padding: 12px; }}
.what {{ margin: 12px 0 4px; color: var(--text); }}
.enc {{ margin: 0 0 8px; font: 12px/1.4 var(--mono); color: var(--teal); }}
.note {{ margin: 2px 0; color: var(--dim); font-size: 13.5px; }}
.note b {{ color: var(--ok); font-family: var(--mono); }}
.lock {{ margin-top: 12px; padding-top: 12px; border-top: 1px dashed var(--line); }}
.lockup {{ display:inline-flex; align-items:center; gap: 10px; }}
.wm {{ font-family: var(--mono); letter-spacing: .02em; font-weight: 400; }}
.wm-k {{ font-weight: 700; }}
.wm-e {{ font-weight: 400; margin-left: .45em; }}
.pal {{ display:flex; flex-wrap: wrap; gap: 10px; }}
.sw {{ display:flex; align-items:center; gap:8px; background: var(--panel); border:1px solid var(--line); border-radius: 8px; padding: 6px 10px; }}
.sw i {{ width: 16px; height: 16px; border-radius: 4px; display:inline-block; border:1px solid rgba(255,255,255,.12); }}
.sw span {{ font: 600 12px/1 var(--mono); color:#e9eef4; }}
.sw code {{ color: var(--dim); }}
.favs {{ display:flex; gap: 18px; flex-wrap: wrap; }}
.fav {{ display:flex; align-items:center; gap: 8px; }}
.fb {{ width: 40px; height: 40px; display:flex; align-items:center; justify-content:center; border-radius: 8px; background:#0b0d10; border:1px solid var(--line); }}
.fb.lb {{ background:#f3f5f8; border-color:#dde3ea; }}
.fk {{ font: 700 12px/1 var(--mono); color: var(--dim); }}
.apps {{ display:flex; gap: 18px; flex-wrap: wrap; }}
.appicon {{ width: 128px; height: 128px; border-radius: 28px; background: linear-gradient(160deg, #121821 0%, #0b0d10 70%); border:1px solid #1c2530; display:flex; align-items:center; justify-content:center; box-shadow: 0 12px 30px rgba(0,0,0,.45), inset 0 1px 0 rgba(255,255,255,.04); }}
.og {{ width: 100%; max-width: 620px; aspect-ratio: 1200/630; background: radial-gradient(120% 90% at 18% 12%, #16212b 0%, #0b0d10 62%); border:1px solid var(--line); border-radius: 12px; display:flex; flex-direction:column; justify-content:center; padding: 40px 44px; gap: 10px; }}
.og .m {{ display:flex; align-items:center; gap: 16px; }}
.og .t {{ font: 600 34px/1.1 var(--mono); color:#e9eef4; letter-spacing:-.01em; }}
.og .d {{ font: 14px/1.5 var(--mono); color: var(--dim); max-width: 520px; }}
.og .e {{ font: 12px/1 var(--mono); color: var(--teal); letter-spacing: .08em; text-transform: uppercase; }}
details {{ margin-top: 18px; background: var(--panel); border:1px solid var(--line); border-radius: 10px; padding: 12px 16px; }}
summary {{ cursor: pointer; font: 600 13px/1.4 var(--mono); color: #e9eef4; }}
details p, details li {{ color: var(--dim); font-size: 13.5px; }}
</style></head>
<body><div class="wrap">
<h1>codex-engine — round 4: the symbol and the ring</h1>
<p class="sub">Converged. <b>One symbol</b>: the rotated square holding the prompt › with the subtle cursor block to its right (the C drawing, kept as the base). <b>The ring</b> now composes that symbol: R4 (open ring, a node at each end of the gap) and R3 (hex mesh of nodes and edges) refined in two variants each; R1 kept for comparison (as drawn, and with the symbol inside). Amber retired; accent lavender #b3a6ff on teal #5fd3c4, ink #0b0d10.</p>

<h2>the symbol</h2>
<div class="grid one">{sym}</div>

<h2>ring compositions</h2>
<div class="grid">{rings}</div>

<h2>favicon cuts — 16 px / 32 px (dark · light)</h2>
<div class="favs">{fav}</div>

<h2>app icon treatment (128 px, rounded ink tile)</h2>
<div class="apps">{apps}</div>

<h2>OG card (1200×630) — the symbol</h2>
<div class="og">
  <div class="e">pre-alpha · Rust · macOS &amp; Linux</div>
  <div class="m">{mark('S', 76)}<div class="t">codex engine</div></div>
  <div class="d">One typed, addressable graph of a machine's live configuration — read, change, and act through one address space.</div>
</div>

<details><summary>the details (proportions used in this sheet)</summary>
<ul>
<li>symbol: diamond radius 21 in a 64 grid, outline 3.0; chevron 27.5→36.5 (x) / 23→41 (y), stroke 3.4, round caps; cursor 2.6 × 7 at x 40, opacity 0.55, rounded 1.2.</li>
<li>ring R4: radius 26, stroke 1.8, frame gray; gap ±42° (R4a) or ±34° (R4b); boundary nodes r 2.6 lavender; inner symbol scaled to radius 15.</li>
<li>ring R3: hexagon radius 25, edges 1.7, nodes r 2.4 lavender; open east (5 nodes) or closed (6 nodes); inner symbol radius 14.</li>
<li>colours: teal #5fd3c4 = the cell; lavender #b3a6ff = the prompt, cursor, nodes; frame #2b3745 = the ring; light variant teal #0e8f84 / lavender #5a48c9 / frame #c2ccd8.</li>
</ul>
</details>
</div></body></html>"""

if __name__ == '__main__':
    out = Path(__file__).resolve().parent / 'round4.html'
    out.write_text(build())
    print('wrote', out, out.stat().st_size, 'bytes')
