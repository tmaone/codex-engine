#!/usr/bin/env python3
"""Round 3 — kept marks (C, C2, G1, G5) with the lavender accent; the sys ring re-explored (R1-R5)."""
from pathlib import Path

P = {
 'ink':'#0b0d10','panel':'#11151a','line':'#1f2730','frame':'#2b3745',
 'text':'#d8dee6','dim':'#8b97a5','teal':'#5fd3c4','mint':'#9ae6dc','lav':'#b3a6ff',
 'rose':'#f2a7c3','ok':'#7fd88f',
 'lite_ink':'#141a21','lite_teal':'#0e8f84','lite_lav':'#5a48c9','lite_frame':'#c2ccd8',
}

def mark(kind, size, theme='dark', stroke_scale=1.0):
    if theme == 'dark':
        teal, lav, frame = P['teal'], P['lav'], P['frame']
    elif theme == 'light':
        teal, lav, frame = P['lite_teal'], P['lite_lav'], P['lite_frame']
    elif theme == 'mono-dark':
        teal = lav = frame = '#e9eef4'
    else:
        teal = lav = frame = '#141a21'
    s = stroke_scale
    sw3, sw16 = 3.0*s, 1.6*s
    FRAME = f'<rect x="4.5" y="4.5" width="55" height="55" rx="13" fill="none" stroke="{frame}" stroke-width="{sw16}"/>'
    DIA = lambda r, c=teal: (f'<path d="M32 {32-r} L{32+r} 32 L32 {32+r} L{32-r} 32 Z" fill="none" stroke="{c}" '
                             f'stroke-width="{sw3}" stroke-linejoin="round"/>')

    if kind == 'C':      # prompt diamond, lavender accent
        g = f"""{DIA(21)}
<path d="M27.5 23 L36.5 32 L27.5 41" fill="none" stroke="{lav}" stroke-width="{3.4*s}" stroke-linecap="round" stroke-linejoin="round"/>
<rect x="40" y="28.5" width="2.6" height="7" rx="0.6" fill="{lav}" opacity="0.62"/>"""
    elif kind == 'C2':   # prompt cell in the frame (favicon / small)
        g = f"""{FRAME}
{DIA(17)}
<path d="M28 25 L35 32 L28 39" fill="none" stroke="{lav}" stroke-width="{3.0*s}" stroke-linecap="round" stroke-linejoin="round"/>
<rect x="38" y="29" width="2.3" height="6.5" rx="0.6" fill="{lav}" opacity="0.62"/>"""
    elif kind == 'G1':   # the embrace
        g = f"""<path d="M26 15 L43 32 L26 49 L9 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M41 16.5 L57 32 L41 47.5" fill="none" stroke="{lav}" stroke-width="{3.2*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    elif kind == 'G5':   # embrace in the frame (favicon variant)
        g = f"""{FRAME}
<path d="M26 17 L41 32 L26 47 L11 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M38 18.5 L52 32 L38 45.5" fill="none" stroke="{lav}" stroke-width="{3.0*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    elif kind == 'R1':   # open orbit, gap at the prompt, chevron in the gap, centre dot
        g = f"""<path d="M48.7 12.1 A26 26 0 1 0 48.7 51.9" fill="none" stroke="{frame}" stroke-width="{1.8*s}"/>
{DIA(14)}
<path d="M48 24 L56 32 L48 40" fill="none" stroke="{lav}" stroke-width="{3.0*s}" stroke-linecap="round" stroke-linejoin="round"/>
<circle cx="32" cy="32" r="3.2" fill="{teal}"/>"""
    elif kind == 'R2':   # node ring — eight nodes on a circle, no line
        nodes = ''
        import math
        for k in range(8):
            a = math.radians(45*k)
            nodes += f'<circle cx="{32+25*math.cos(a):.1f}" cy="{32-25*math.sin(a):.1f}" r="2.4" fill="{lav}"/>'
        g = f"""{nodes}
{DIA(14)}
<circle cx="32" cy="32" r="3.2" fill="{teal}"/>"""
    elif kind == 'R3':   # hex mesh ring — five nodes, edges, open at the east for the chevron
        g = f"""<path d="M44.5 10.4 H19.5 L7 32 L19.5 53.6 H44.5" fill="none" stroke="{frame}" stroke-width="{1.8*s}" stroke-linejoin="round"/>
<circle cx="44.5" cy="10.4" r="2.6" fill="{lav}"/><circle cx="19.5" cy="10.4" r="2.6" fill="{lav}"/>
<circle cx="7" cy="32" r="2.6" fill="{lav}"/><circle cx="19.5" cy="53.6" r="2.6" fill="{lav}"/>
<circle cx="44.5" cy="53.6" r="2.6" fill="{lav}"/>
{DIA(14)}
<path d="M50 26 L57 32 L50 38" fill="none" stroke="{lav}" stroke-width="{3.0*s}" stroke-linecap="round" stroke-linejoin="round"/>
<circle cx="32" cy="32" r="3.2" fill="{teal}"/>"""
    elif kind == 'R4':   # ring open at the right with two nodes at the gap ends + chevron
        g = f"""<path d="M51.3 14.6 A26 26 0 1 0 51.3 49.4" fill="none" stroke="{frame}" stroke-width="{1.8*s}"/>
<circle cx="51.3" cy="14.6" r="2.6" fill="{lav}"/><circle cx="51.3" cy="49.4" r="2.6" fill="{lav}"/>
{DIA(14)}
<path d="M49 25 L56 32 L49 39" fill="none" stroke="{lav}" stroke-width="{3.0*s}" stroke-linecap="round" stroke-linejoin="round"/>
<circle cx="32" cy="32" r="3.2" fill="{teal}"/>"""
    else:                # R5 — the clean ring: thin circle, four nodes on it, no connectors
        g = f"""<circle cx="32" cy="32" r="26" fill="none" stroke="{frame}" stroke-width="{1.8*s}"/>
<circle cx="32" cy="6" r="2.6" fill="{lav}"/><circle cx="58" cy="32" r="2.6" fill="{lav}"/>
<circle cx="32" cy="58" r="2.6" fill="{lav}"/><circle cx="6" cy="32" r="2.6" fill="{lav}"/>
{DIA(14)}
<circle cx="32" cy="32" r="3.2" fill="{teal}"/>"""
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 64 64">{g}</svg>'

def favicon_svg(kind, size):
    return mark(kind, size, 'dark', stroke_scale=1.35)

def lockup(kind, size=30, theme='dark'):
    mk = mark(kind, size, theme)
    ink, dimc = ('#141a21', '#5c6875') if theme == 'light' else ('#e9eef4', '#8b97a5')
    return (f'<span class="lockup">{mk}<span class="wm" style="font-size:{int(size*0.72)}px;color:{ink}">'
            f'<span class="wm-k">codex</span><span class="wm-e" style="color:{dimc}">engine</span></span></span>')

CONCEPTS = [
 ('C', 'Prompt diamond — the logo', 'kept. the rotated square holding › and the cursor block; the accent is now lavender instead of amber',
  'encodes: rotated square · terminal prompt › · cursor · the input cell',
  'the primary logo; legible at every size; lavender keeps it pastel and away from the amber/plex association', 'no graph, no wrap — those live in the favicon variants and the ring'),
 ('C2', 'Prompt cell in the frame — favicon', 'kept as the favicon-oriented counterpart: C inside the hairline sys frame',
  'encodes: rotated square · prompt › · cursor · systemic wrap (frame)', 'two shapes read at 16 px; the frame gives the favicon a tile', 'still no graph nodes'),
 ('G1', 'Embrace — the logo (alt)', 'kept: the diamond + the chevron hugging its right corner, lavender',
  'encodes: rotated square · prompt chevron › · wrapping · graph + > execution', 'the owner\'s intention; reads as "the cell, then the execution"', 'no nodes, no frame'),
 ('G5', 'Embrace in the frame — favicon', 'kept as the favicon variant of G1: the embrace inside the hairline frame',
  'encodes: rotated square · embrace chevron · systemic wrap (frame)', 'the badge silhouette; lavender chevron inside the frame', 'no nodes'),
 ('R1', 'Ring — open orbit', 'the ring opens at the right where the prompt goes: a 260° arc around the cell, the chevron in the gap, the centre dot as the cell\'s node',
  'encodes: rotated square · centre dot (node) · system ring (open) · prompt ›', 'the ring is a boundary, not a cage — it opens toward the execution; the centre dot returns from A1', 'the gap makes the ring read as a "C" at first glance'),
 ('R2', 'Ring — node ring', 'the ring is made of eight nodes (no line): the network wraps the cell; centre dot inside',
  'encodes: rotated square · centre dot · network of nodes (ring) · systemic wrap', 'network + nodes literally form the ring — nothing else to misread', 'dots alone can read as a "loading" spinner at 16 px'),
 ('R3', 'Ring — hex mesh', 'a hexagon of five nodes and edges, open at the east for the chevron: a mesh ring around the cell',
  'encodes: rotated square · centre dot · mesh (nodes + edges) · prompt › · systemic wrap', 'the most "graph network" of the set; the hexagon is a distinct silhouette', 'the busiest: five nodes + four edges + cell + chevron + dot — needs a simplified favicon cut'),
 ('R4', 'Ring — open with nodes at the gap', 'the ring open at the right with a node at each end of the gap, the chevron between them, the centre dot',
  'encodes: rotated square · centre dot · ring · nodes at the boundary · prompt ›', 'the nodes mark the boundary where the execution leaves the system', 'close to D1 in layout — check it does not repeat the look you rejected'),
 ('R5', 'Ring — the clean ring', 'the thin circle with four nodes on it (no connectors, no satellites), the diamond inside, the centre dot',
  'encodes: rotated square · centre dot · ring · nodes on the boundary', 'the calmest ring: D1 with the connectors and clutter removed', 'still a closed ring: the prompt is absent'),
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
    cards = ''.join(card(*c) for c in CONCEPTS)
    fav = ''
    for c in CONCEPTS:
        kind = c[0]
        fav += (f'<div class="fav"><div class="fb">{favicon_svg(kind, 16)}</div><div class="fb">{favicon_svg(kind, 32)}</div>'
                f'<div class="fb lb">{mark(kind, 16, "light", 1.35)}</div><div class="fb lb">{mark(kind, 32, "light", 1.35)}</div>'
                f'<span class="fk">{kind}</span></div>')
    apps = ''.join(f'<div class="appicon">{mark(c[0], 96)}</div>' for c in CONCEPTS)
    return f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>codex-engine — round 3: kept marks + the ring re-explored</title>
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
</style></head>
<body><div class="wrap">
<h1>codex-engine — round 3: the kept marks, lavender, the ring re-explored</h1>
<p class="sub">Kept: <b>C</b> (prompt diamond — the logo), <b>C2</b> (its favicon counterpart), <b>G1</b> (the embrace — the logo, alt), <b>G5</b> (its favicon variant). The accent is now <b>lavender #b3a6ff</b> (amber retired). The sys ring keeps its concept — a ring that implies the system, the network, its nodes — and is redrawn five ways (R1–R5); the centre dot from A1 returns in the ring family as the cell's node.</p>

<h2>palette — teal + lavender (amber retired)</h2>
<div class="pal">{sw}</div>

<h2>kept marks</h2>
<div class="grid">{cards[:0]}</div>
<div class="grid">{''.join(card(*c) for c in CONCEPTS[:4])}</div>

<h2>the sys ring, re-explored</h2>
<div class="grid">{''.join(card(*c) for c in CONCEPTS[4:])}</div>

<h2>favicon cuts — 16 px / 32 px (dark · light)</h2>
<div class="favs">{fav}</div>

<h2>app icon treatment (128 px, rounded ink tile)</h2>
<div class="apps">{apps}</div>

<h2>OG card (1200×630) — shown with C</h2>
<div class="og">
  <div class="e">pre-alpha · Rust · macOS &amp; Linux</div>
  <div class="m">{mark('C', 76)}<div class="t">codex engine</div></div>
  <div class="d">One typed, addressable graph of a machine's live configuration — read, change, and act through one address space.</div>
</div>
</div></body></html>"""

if __name__ == '__main__':
    out = Path(__file__).resolve().parent / 'round3.html'
    out.write_text(build())
    print('wrote', out, out.stat().st_size, 'bytes')
