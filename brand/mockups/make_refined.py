#!/usr/bin/env python3
"""Round 2 — refined candidates for the codex-engine mark (A, B, C, D, G families)."""
from pathlib import Path

P = {
 'ink':'#0b0d10','panel':'#11151a','line':'#1f2730','frame':'#2b3745',
 'text':'#d8dee6','dim':'#8b97a5','teal':'#5fd3c4','mint':'#9ae6dc','amber':'#e8b16a',
 'lav':'#b3a6ff','rose':'#f2a7c3','ok':'#7fd88f',
 'lite_ink':'#141a21','lite_teal':'#0e8f84','lite_amber':'#a86b22','lite_frame':'#c2ccd8',
}

def mark(kind, size, theme='dark', stroke_scale=1.0):
    if theme == 'dark':
        teal, amber, frame = P['teal'], P['amber'], P['frame']
    elif theme == 'light':
        teal, amber, frame = P['lite_teal'], P['lite_amber'], P['lite_frame']
    elif theme == 'mono-dark':
        teal = amber = frame = '#e9eef4'
    else:
        teal = amber = frame = '#141a21'
    s = stroke_scale
    sw3, sw2, sw16 = 3.0*s, 2.0*s, 1.6*s
    FRAME = f'<rect x="4.5" y="4.5" width="55" height="55" rx="13" fill="none" stroke="{frame}" stroke-width="{sw16}"/>'

    if kind == 'A1':   # cell in the sys frame (round 1 baseline)
        g = f"""{FRAME}
<path d="M32 16 L48 32 L32 48 L16 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M32 16 V8.6 M48 32 H55.4 M32 48 V55.4 M16 32 H8.6" stroke="{frame}" stroke-width="{sw16}"/>
<circle cx="32" cy="7" r="2.3" fill="{amber}"/><circle cx="57" cy="32" r="2.3" fill="{amber}"/>
<circle cx="32" cy="57" r="2.3" fill="{amber}"/><circle cx="7" cy="32" r="2.3" fill="{amber}"/>
<circle cx="32" cy="32" r="3.4" fill="{teal}"/>"""
    elif kind == 'A2':  # + the prompt in the cell
        g = f"""{FRAME}
<path d="M32 16 L48 32 L32 48 L16 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M32 16 V8.6 M48 32 H55.4 M32 48 V55.4 M16 32 H8.6" stroke="{frame}" stroke-width="{sw16}"/>
<circle cx="32" cy="7" r="2.3" fill="{amber}"/><circle cx="57" cy="32" r="2.3" fill="{amber}"/>
<circle cx="32" cy="57" r="2.3" fill="{amber}"/><circle cx="7" cy="32" r="2.3" fill="{amber}"/>
<path d="M29.6 27.6 L34.6 32 L29.6 36.4" fill="none" stroke="{amber}" stroke-width="{2.6*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    elif kind in ('B1', 'B2'):  # pane diamond, clean split (T chords); B2 adds lit panes
        fills = ''
        if kind == 'B2':
            fills = (f'<path d="M11 32 L32 11 L38 17 L38 32 Z" fill="{teal}" fill-opacity="0.13"/>'
                     f'<path d="M11 32 L38 32 L38 47 L32 53 Z" fill="{teal}" fill-opacity="0.08"/>'
                     f'<path d="M38 17 L53 32 L38 47 Z" fill="{amber}" fill-opacity="0.16"/>')
        g = f"""{fills}
<path d="M32 11 L53 32 L32 53 L11 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M38 17 V47 M11 32 H38" fill="none" stroke="{teal}" stroke-width="{sw2}" stroke-linecap="round"/>
<path d="M23 21 L27.5 25.5 L23 30" fill="none" stroke="{amber}" stroke-width="{2.6*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    elif kind == 'C1':  # prompt diamond (round 1 baseline)
        g = f"""<path d="M32 11 L53 32 L32 53 L11 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M27.5 23 L36.5 32 L27.5 41" fill="none" stroke="{amber}" stroke-width="{3.4*s}" stroke-linecap="round" stroke-linejoin="round"/>
<rect x="40" y="28.5" width="2.6" height="7" rx="0.6" fill="{amber}" opacity="0.6"/>"""
    elif kind == 'C2':  # prompt cell inside the sys frame
        g = f"""{FRAME}
<path d="M32 15 L49 32 L32 49 L15 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M28 25 L35 32 L28 39" fill="none" stroke="{amber}" stroke-width="{3.0*s}" stroke-linecap="round" stroke-linejoin="round"/>
<rect x="38" y="29" width="2.3" height="6.5" rx="0.6" fill="{amber}" opacity="0.6"/>"""
    elif kind == 'D1':  # sys ring (round 1 baseline)
        g = f"""<circle cx="32" cy="32" r="26.5" fill="none" stroke="{frame}" stroke-width="{sw16}"/>
<path d="M32 17 L47 32 L32 47 L17 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M32 17 V6 M47 32 H58 M32 47 V58 M17 32 H6" stroke="{frame}" stroke-width="{sw16}"/>
<circle cx="32" cy="5.5" r="2.3" fill="{amber}"/><circle cx="58.5" cy="32" r="2.3" fill="{amber}"/>
<circle cx="32" cy="58.5" r="2.3" fill="{amber}"/><circle cx="5.5" cy="32" r="2.3" fill="{amber}"/>
<circle cx="32" cy="32" r="3.2" fill="{teal}"/>"""
    elif kind == 'D2':  # ring + prompt in the cell
        g = f"""<circle cx="32" cy="32" r="26.5" fill="none" stroke="{frame}" stroke-width="{sw16}"/>
<path d="M32 17 L47 32 L32 47 L17 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M32 17 V6 M47 32 H58 M32 47 V58 M17 32 H6" stroke="{frame}" stroke-width="{sw16}"/>
<circle cx="32" cy="5.5" r="2.3" fill="{amber}"/><circle cx="58.5" cy="32" r="2.3" fill="{amber}"/>
<circle cx="32" cy="58.5" r="2.3" fill="{amber}"/><circle cx="5.5" cy="32" r="2.3" fill="{amber}"/>
<path d="M29.4 27.4 L34.4 32 L29.4 36.6" fill="none" stroke="{amber}" stroke-width="{2.6*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    elif kind == 'D3':  # the ring as a graph cycle: four arcs between four nodes
        g = f"""<path d="M32 5.5 A26.5 26.5 0 0 1 58.5 32" fill="none" stroke="{frame}" stroke-width="{1.8*s}"/>
<path d="M58.5 32 A26.5 26.5 0 0 1 32 58.5" fill="none" stroke="{frame}" stroke-width="{1.8*s}"/>
<path d="M32 58.5 A26.5 26.5 0 0 1 5.5 32" fill="none" stroke="{frame}" stroke-width="{1.8*s}"/>
<path d="M5.5 32 A26.5 26.5 0 0 1 32 5.5" fill="none" stroke="{frame}" stroke-width="{1.8*s}"/>
<path d="M32 17 L47 32 L32 47 L17 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<circle cx="32" cy="5.5" r="2.8" fill="{amber}"/><circle cx="58.5" cy="32" r="2.8" fill="{amber}"/>
<circle cx="32" cy="58.5" r="2.8" fill="{amber}"/><circle cx="5.5" cy="32" r="2.8" fill="{amber}"/>
<path d="M29.4 27.4 L34.4 32 L29.4 36.6" fill="none" stroke="{amber}" stroke-width="{2.6*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    elif kind == 'G1':  # embrace (round 1 baseline)
        g = f"""<path d="M26 15 L43 32 L26 49 L9 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M41 16.5 L57 32 L41 47.5" fill="none" stroke="{amber}" stroke-width="{3.2*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    elif kind == 'G2':  # embrace + nodes on the arm tips and the cell's left vertex
        g = f"""<path d="M32 13 L51 32 L32 51 L13 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M46 17 L60 32 L46 47" fill="none" stroke="{amber}" stroke-width="{3.2*s}" stroke-linecap="round" stroke-linejoin="round"/>
<circle cx="46" cy="17" r="2.5" fill="{amber}"/><circle cx="46" cy="47" r="2.5" fill="{amber}"/>
<circle cx="13" cy="32" r="2.5" fill="{amber}"/>"""
    elif kind == 'G3':  # node -> edge -> cell -> edge -> arrowhead (graph flowing through the cell to execution)
        g = f"""<circle cx="7" cy="32" r="2.7" fill="{amber}"/>
<path d="M9.7 32 H13 M47 32 H50.5" stroke="{frame}" stroke-width="{1.8*s}"/>
<path d="M30 15 L47 32 L30 49 L13 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M50.5 24 L62 32 L50.5 40 Z" fill="{amber}" stroke="{amber}" stroke-width="{1.2*s}" stroke-linejoin="round"/>"""
    elif kind == 'G4':  # halo embrace: the chevron hovers outside the diamond's right half
        g = f"""<path d="M32 14 L50 32 L32 50 L14 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M32 10.5 L61 32 L32 53.5" fill="none" stroke="{amber}" stroke-width="{3.2*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    else:  # G5 — the embrace inside the sys frame
        g = f"""{FRAME}
<path d="M26 17 L41 32 L26 47 L11 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M38 18.5 L52 32 L38 45.5" fill="none" stroke="{amber}" stroke-width="{3.0*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 64 64">{g}</svg>'

def favicon_svg(kind, size):
    return mark(kind, size, 'dark', stroke_scale=1.35)

def lockup(kind, size=30, theme='dark'):
    mk = mark(kind, size, theme)
    ink, dimc = ('#141a21', '#5c6875') if theme == 'light' else ('#e9eef4', '#8b97a5')
    return (f'<span class="lockup">{mk}<span class="wm" style="font-size:{int(size*0.72)}px;color:{ink}">'
            f'<span class="wm-k">codex</span><span class="wm-e" style="color:{dimc}">engine</span></span></span>')

CONCEPTS = [
 ('A1', 'Cell in the sys frame', 'round-1 baseline kept for reference — cell + 4 satellites + frame',
  'encodes: graph · rotated square · systemic wrap (the frame)', '+ liked in round 1', '− no prompt: the execution arrow is absent'),
 ('A2', 'Cell + prompt in the frame', 'A1 with the centre node replaced by the prompt › — the frame wraps a cell that executes',
  'encodes: graph (4 satellites) · rotated square · sys frame · prompt ›', '+ everything A had, plus the execution reading in the middle of the cell', '− the centre gets busy at 16 px; the chevron and the satellites compete'),
 ('B1', 'Pane diamond (clean split)', 'the workspace redrawn: a vertical chord and a horizontal chord form a T (two stacked panes left, one tall pane right), the prompt › in the viewport',
  'encodes: workspace 3-pane · rotated square · prompt', '+ the split is now a clean T — calm, architectural, readable at 32 px', '− at 16 px the chords are two hairlines; the caret vanishes first'),
 ('B2', 'Pane diamond, lit panes', 'B1 with the three panes faintly filled (viewport teal, jobs teal dim, inspector amber) — the panes read as areas, not only lines',
  'encodes: workspace 3-pane · rotated square · prompt · pane roles by colour', '+ the fills make the 3-pane layout unmistakable at 64 px; the amber inspector gives it a lit "neon panel" feel', '− four colours in one small mark; the mono cut loses the role distinction (fills must go)'),
 ('C1', 'Prompt diamond', 'round-1 baseline kept for reference — the rotated square holding › and the cursor block',
  'encodes: rotated square · prompt › · the input cell', '+ the cleanest minimal mark; excellent at 16 px', '− no graph, no wrap — the least information of the set'),
 ('C2', 'Prompt cell in the frame', 'C1 inside the hairline sys frame — the prompt cell wrapped by the machine',
  'encodes: rotated square · prompt › · cursor · systemic wrap', '+ adds the wrap to C without clutter; two shapes (frame + cell) read at 16 px', '− still no graph nodes'),
 ('D1', 'Sys ring', 'round-1 baseline kept for reference — ring, diamond, four satellites, centre node',
  'encodes: graph · rotated square · systemic wrap (ring)', '+ liked in round 1; calm and balanced', '− the generic orbit reading; no prompt'),
 ('D2', 'Sys ring + prompt', 'D1 with the centre node replaced by the prompt ›',
  'encodes: graph · rotated square · ring wrap · prompt', '+ the ring version of A2: complete set of ideas', '− same centre density as A2'),
 ('D3', 'Ring as graph cycle', 'the ring broken into four arcs between four nodes — a graph cycle wrapping the cell — with the prompt › inside',
  'encodes: graph cycle (nodes + edges) · rotated square · wrap · prompt', '+ the graph is now explicit (nodes and edges form the wrap); the most "graph" of the ring family', '− four nodes + arcs + cell + prompt = the busiest of all; needs a simplified favicon cut'),
 ('G1', 'Embrace', 'round-1 baseline kept for reference — diamond + chevron hugging its right corner',
  'encodes: rotated square · prompt chevron · wrapping', '+ the owner\'s own idea: graph cell + > execution', '− feels like something is missing: no nodes, no frame; the embrace is a single thin chevron'),
 ('G2', 'Embrace + nodes', 'the embrace with nodes at the chevron\'s two arm tips and at the cell\'s left vertex — the graph sits on the arrow that wraps the cell',
  'encodes: graph nodes · rotated square · embrace chevron (wrap + execution)', '+ gives the embrace the graph it was missing; the chevron now has a reason (nodes at its ends)', '− three dots + chevron + diamond: check 16 px (the arm-tip dots sit on the stroke ends)'),
 ('G3', 'Node → cell → arrow', 'a node, an edge into the cell, an edge out to a solid arrowhead — the graph flows through the cell to execution',
  'encodes: graph node + edge · rotated square · execution arrowhead', '+ the clearest "graph + >execution" narrative of the set — a left-to-right story, and the solid arrowhead reads strongly at 16 px', '− the chevron-embrace shape of G1 is replaced by a straight arrowhead: less "wrap"'),
 ('G4', 'Halo embrace', 'the chevron arms start above and below the cell and converge to the right of it — a › that hovers around the diamond\'s right half',
  'encodes: rotated square · embrace chevron (wrap) · execution', '+ the embrace is now visibly holding the cell (a gap all around, no touching)', '− still no nodes; the hover gap reads slightly like a separate shape at 16 px'),
 ('G5', 'Embrace in the frame', 'G1 inside the hairline sys frame — the two liked things (A\'s wrap, G\'s embrace) in one mark',
  'encodes: rotated square · embrace chevron · systemic wrap (frame)', '+ the frame gives the mark a badge silhouette and the app icon a home', '− no graph nodes; the frame competes with the chevron for the outer edge'),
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
                 for k in ['ink','panel','line','text','dim','teal','mint','amber','lav','rose'])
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
<title>codex-engine — refined logo candidates (round 2)</title>
<style>
:root {{
  --ink:#0b0d10; --panel:#11151a; --line:#1f2730; --frame:#2b3745; --text:#d8dee6; --dim:#8b97a5;
  --teal:#5fd3c4; --mint:#9ae6dc; --amber:#e8b16a; --lav:#b3a6ff; --rose:#f2a7c3; --ok:#7fd88f;
  --mono: ui-monospace, "SF Mono", SFMono-Regular, Menlo, Consolas, "Liberation Mono", monospace;
  --sans: -apple-system, BlinkMacSystemFont, "Segoe UI", Inter, Roboto, Helvetica, Arial, sans-serif;
}}
* {{ box-sizing: border-box; }}
body {{ margin:0; background:var(--ink); color:var(--text); font:15px/1.6 var(--sans); -webkit-font-smoothing:antialiased; }}
.wrap {{ max-width: 1180px; margin: 0 auto; padding: 36px 28px 72px; }}
h1 {{ font: 600 26px/1.2 var(--mono); margin: 0 0 6px; color:#e9eef4; letter-spacing:-.01em; }}
.sub {{ color: var(--dim); margin: 0 0 26px; max-width: 900px; }}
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
</style></head>
<body><div class="wrap">
<h1>codex-engine — refined candidates (round 2)</h1>
<p class="sub">Kept from round 1: <b>A</b> (cell in the sys frame), <b>B</b>'s idea (the workspace panes, redrawn), <b>C</b> (prompt diamond), <b>D</b> (sys ring) and <b>G</b> (the embrace — the owner's own intention: graph + &gt; execution). Dropped: E, F, H, I, J, K. Each survivor now carries a little more information: the prompt › added where the mark was silent (A2, C2, D2, D3), the graph nodes added to the embrace (G2, G3), the pane split redrawn as a clean T and lit (B1, B2), the ring turned into a graph cycle (D3). The round-1 baselines (A1, C1, D1, G1) sit beside their refinements for comparison.</p>

<h2>palette</h2>
<div class="pal">{sw}</div>

<h2>refined candidates</h2>
<div class="grid">{cards}</div>

<h2>favicon cuts — 16 px / 32 px (dark · light)</h2>
<div class="favs">{fav}</div>

<h2>app icon treatment (128 px, rounded ink tile)</h2>
<div class="apps">{apps}</div>
</div></body></html>"""

if __name__ == '__main__':
    out = Path(__file__).resolve().parent / 'refined.html'
    out.write_text(build())
    print('wrote', out, out.stat().st_size, 'bytes')
