#!/usr/bin/env python3
"""Generate brand/mockups/concepts.html — the codex-engine logo concept sheet."""
from pathlib import Path

P = {
 'ink':'#0b0d10','panel':'#11151a','line':'#1f2730','frame':'#2b3745',
 'text':'#d8dee6','dim':'#8b97a5','teal':'#5fd3c4','mint':'#9ae6dc','amber':'#e8b16a',
 'lav':'#b3a6ff','rose':'#f2a7c3','ok':'#7fd88f',
 'lite_bg':'#f3f5f8','lite_ink':'#141a21','lite_teal':'#0e8f84','lite_amber':'#a86b22','lite_frame':'#c2ccd8',
}

def mark(kind, size, theme='dark', stroke_scale=1.0):
    t = P
    if theme == 'dark':
        teal, amber, frame = t['teal'], t['amber'], t['frame']
    elif theme == 'light':
        teal, amber, frame = t['lite_teal'], t['lite_amber'], t['lite_frame']
    elif theme == 'mono-dark':
        teal = amber = frame = '#e9eef4'
    else:
        teal = amber = frame = '#141a21'
    s = stroke_scale
    sw3, sw2, sw16 = 3.0*s, 2.2*s, 1.6*s
    if kind == 'A':
        g = f"""<rect x="4.5" y="4.5" width="55" height="55" rx="13" fill="none" stroke="{frame}" stroke-width="{sw16}"/>
<path d="M32 16 L48 32 L32 48 L16 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M32 16 V8.6 M48 32 H55.4 M32 48 V55.4 M16 32 H8.6" stroke="{frame}" stroke-width="{sw16}"/>
<circle cx="32" cy="7" r="2.3" fill="{amber}"/><circle cx="57" cy="32" r="2.3" fill="{amber}"/>
<circle cx="32" cy="57" r="2.3" fill="{amber}"/><circle cx="7" cy="32" r="2.3" fill="{amber}"/>
<circle cx="32" cy="32" r="3.4" fill="{teal}"/>"""
    elif kind == 'B':
        g = f"""<path d="M32 11 L53 32 L32 53 L11 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M32 11 V53 M32 32 H53" stroke="{teal}" stroke-width="{sw2}" fill="none"/>
<path d="M24.5 26 L29.5 32 L24.5 38" fill="none" stroke="{amber}" stroke-width="{2.6*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    elif kind == 'C':
        g = f"""<path d="M32 11 L53 32 L32 53 L11 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M27.5 23 L36.5 32 L27.5 41" fill="none" stroke="{amber}" stroke-width="{3.4*s}" stroke-linecap="round" stroke-linejoin="round"/>
<rect x="40" y="28.5" width="2.6" height="7" rx="0.6" fill="{amber}" opacity="0.6"/>"""
    elif kind == 'D':
        g = f"""<circle cx="32" cy="32" r="26.5" fill="none" stroke="{frame}" stroke-width="{sw16}"/>
<path d="M32 17 L47 32 L32 47 L17 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M32 17 V6 M47 32 H58 M32 47 V58 M17 32 H6" stroke="{frame}" stroke-width="{sw16}"/>
<circle cx="32" cy="5.5" r="2.3" fill="{amber}"/><circle cx="58.5" cy="32" r="2.3" fill="{amber}"/>
<circle cx="32" cy="58.5" r="2.3" fill="{amber}"/><circle cx="5.5" cy="32" r="2.3" fill="{amber}"/>
<circle cx="32" cy="32" r="3.2" fill="{teal}"/>"""
    elif kind == 'E':
        g = f"""<path d="M32 11 L53 32 L32 53 L11 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M25.5 25.5 L38.5 38.5 M38.5 25.5 L25.5 38.5" stroke="{amber}" stroke-width="{3.2*s}" stroke-linecap="round"/>"""
    elif kind == 'F':
        g = f"""<path d="M27 14 L45 32 L27 50 L9 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M49 24 L60 32 L49 40 Z" fill="{amber}" stroke="{amber}" stroke-width="{1.2*s}" stroke-linejoin="round"/>"""
    elif kind == 'G':
        g = f"""<path d="M26 15 L43 32 L26 49 L9 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M41 16.5 L57 32 L41 47.5" fill="none" stroke="{amber}" stroke-width="{3.2*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    elif kind == 'H':
        g = f"""<path d="M20 11 L58 32 L20 53 Z" fill="none" stroke="{amber}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M31 22 L41 32 L31 42 L21 32 Z" fill="none" stroke="{teal}" stroke-width="{2.6*s}" stroke-linejoin="round"/>"""
    elif kind == 'I':
        g = f"""<path d="M27 14 L45 32 L27 50 L9 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M50 22 L60 32 L50 42" fill="none" stroke="{amber}" stroke-width="{3.4*s}" stroke-linecap="round" stroke-linejoin="round"/>"""
    elif kind == 'J':  # fused: the triangle's base touches the diamond's right vertex
        g = f"""<path d="M26 14 L44 32 L26 50 L8 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M44 23 L60 32 L44 41 Z" fill="{amber}" stroke="{amber}" stroke-width="{1.2*s}" stroke-linejoin="round"/>"""
    else:  # K — the arrow emerges from the cell (overlapping its right corner)
        g = f"""<path d="M26 14 L44 32 L26 50 L8 32 Z" fill="none" stroke="{teal}" stroke-width="{sw3}" stroke-linejoin="round"/>
<path d="M38 24 L57 32 L38 40 Z" fill="{amber}" stroke="{amber}" stroke-width="{1.2*s}" stroke-linejoin="round"/>"""
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 64 64">{g}</svg>'

def favicon_svg(kind, size):
    return mark(kind, size, 'dark', stroke_scale=1.35)

def wordmark(size=22, ink='#d8dee6', dimc='#8b97a5'):
    return f'<span class="wm" style="font-size:{size}px;color:{ink}"><span class="wm-k">codex</span><span class="wm-e" style="color:{dimc}">engine</span></span>'

def lockup(kind, size=30, theme='dark'):
    mk = mark(kind, size, theme)
    if theme == 'light':
        ink, dimc = '#141a21', '#5c6875'
    else:
        ink, dimc = '#e9eef4', '#8b97a5'
    return f'<span class="lockup">{mk}{wordmark(int(size*0.72), ink, dimc)}</span>'

def o_lockup(kind, size=30, theme='dark'):
    ink = '#141a21' if theme == 'light' else '#e9eef4'
    dimc = '#5c6875' if theme == 'light' else '#8b97a5'
    dia = mark(kind, size*0.92, theme)
    return (f'<span class="lockup" style="font-family:var(--mono);font-size:{int(size*0.78)}px;color:{ink};letter-spacing:.02em">'
            f'<span class="wm-k">c</span>{dia}<span class="wm-k">dex</span>'
            f'<span class="wm-e" style="color:{dimc};margin-left:.5em">engine</span></span>')

CONCEPTS = [
 ('A', 'Cell in the sys frame', 'the cell (rotated square) as a graph node — four satellites on the enclosing system frame, edges to the centre',
  'encodes: graph · rotated square · systemic wrap',
  'strongest "graph + machine" reading; the frame gives the app-icon silhouette for free',
  'at 16 px the four satellites and connectors collapse — needs a simplified favicon cut'),
 ('B', 'Pane diamond', 'the rotated square split as the workspace: one big pane (viewport) and two stacked (inspector, jobs), prompt caret in the viewport',
  'encodes: workspace · rotated square · prompt · the 3-pane layout',
  'unique, tells the product\'s own story; still recognisable at 32 px',
  'busiest of the set; at 16 px drop the split to one chord or use the caret only'),
 ('C', 'Prompt diamond', 'the rotated square holding the TUI prompt token › and its cursor block — the cell you type into',
  'encodes: rotated square · terminal prompt · the input cell',
  'simplest, most legible at every size (16 px fine); two strokes + two shapes; scales to mono and to any colour',
  'does not itself show the graph or the wrap — those live in the lockup and the app icon frame'),
 ('D', 'Sys ring', 'a ring (the machine, the system) around the diamond with four nodes on it — the graph orbit',
  'encodes: graph · rotated square · systemic wrap (circular)',
  'the ring reads as "system boundary" cleanly; balanced, calm, less busy than A',
  'a ring is the generic "network/orbit" cliché; less specific to codex than the frame of A'),
 ('E', 'x monogram', 'the rotated square with the x of codex crossed inside — c◇dex',
  'encodes: rotated square · the codex name',
  'good as the "o" of the wordmark: c◆dex; very legible',
  'the x is a letter, not the system: reads like a generic terminal/close glyph alone'),
 ('F', 'Cell and arrow  ◇▸', 'the rotated square with a solid right-pointing triangle beside it — the cell, then the prompt',
  'encodes: rotated square · terminal prompt (▸) · the graph going right (the wrap as a push out of the cell)',
  'the most immediate terminal reading of the set; asymmetric silhouette no other dev tool uses; reads at 16 px as ◆▸',
  'the triangle is separate from the cell: the "wrap" is implied by adjacency, not drawn'),
 ('G', 'Embrace  ◇›', 'the diamond and a chevron that hugs its right corner — the arrow embracing the cell',
  'encodes: rotated square · prompt chevron · wrapping (the arrow closes around the cell)',
  'the most "designed" of the arrow pair; the chevron reads as both › and a bracket around the cell',
  'the mouth must clear the diamond vertex at 16 px — check the gap (kept at 2 units here)'),
 ('H', 'Triangle wraps the cell  ▷◇', 'an outline triangle pointing right with the diamond nested inside its base',
  'encodes: rotated square · terminal arrow containing the graph · the wrap literally encloses',
  'the strongest "system wraps the graph" reading; a distinct badge shape',
  'risks the play-button / media cliché; at 16 px the inner diamond gets small'),
 ('I', 'Cell and chevron  ◇›', 'the diamond with a lighter outline chevron to its right (the prompt token ›, same weight as the TUI glyph)',
  'encodes: rotated square · terminal prompt › · the cell read then entered',
  'lightest, airiest version; matches the TUI prompt token exactly; two strokes, very clean',
  'the chevron is open (not a triangle): less weight, less presence at small sizes than F'),
 ('J', 'Cell into arrow (fused)  ◇▸', 'the triangle\'s base meets the diamond\'s right vertex — the cell and the arrow share one point, one silhouette',
  'encodes: rotated square · terminal prompt ▸ · the graph leaving the cell (the wrap as a continuation)',
  'one connected silhouette — the most logo-like of the arrow set; reads at 16 px; the point-touch is a deliberate joint',
  'at very small sizes the touch can look like a gap or a blob — needs a favicon cut that overlaps by 1 unit'),
 ('K', 'Arrow from the cell (overlap)  ◇▸', 'the triangle emerges from inside the diamond\'s right corner, covering it — the cell opens into the prompt',
  'encodes: rotated square · terminal prompt ▸ · the cell becoming the arrow (wrapping the graph forward)',
  'the strongest "flow" reading; the overlap hides the joint entirely; very compact',
  'the amber triangle over the teal outline is two colours in one small area — check the mono cut (the outline disappears behind the fill)'),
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

def appicon(kind):
    return f'<div class="appicon">{mark(kind, 96)}</div>'

def build():
    sw = ''.join(f'<div class="sw"><i style="background:{P[k]}"></i><span>{k}</span><code>{P[k]}</code></div>'
                 for k in ['ink','panel','line','text','dim','teal','mint','amber','lav','rose'])
    cards_a = ''.join(card(*c) for c in CONCEPTS[:5])
    cards_f = ''.join(card(*c) for c in CONCEPTS[5:])
    fav = ''
    for kind in [c[0] for c in CONCEPTS]:
        fav += (f'<div class="fav"><div class="fb">{favicon_svg(kind, 16)}</div><div class="fb">{favicon_svg(kind, 32)}</div>'
                f'<div class="fb lb">{mark(kind, 16, "light", 1.35)}</div><div class="fb lb">{mark(kind, 32, "light", 1.35)}</div>'
                f'<span class="fk">{kind}</span></div>')
    apps = ''.join(appicon(c[0]) for c in CONCEPTS)
    return f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>codex-engine — logo concepts</title>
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
.sub {{ color: var(--dim); margin: 0 0 26px; max-width: 860px; }}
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
table {{ width:100%; border-collapse: collapse; font-size: 13.5px; }}
td, th {{ text-align:left; padding: 7px 10px; border-bottom: 1px solid var(--line); vertical-align: top; }}
th {{ font: 600 11.5px/1 var(--mono); letter-spacing:.07em; text-transform: uppercase; color: var(--dim); }}
td code {{ color:#cfe9e4; }}
</style></head>
<body><div class="wrap">
<h1>codex-engine — logo concepts</h1>
<p class="sub">Marks built from the same ideas — the <b>rotated square</b> (the cell, the pane, the prompt cell), the <b>graph</b> (nodes and edges), the <b>system wrap</b> (the enclosing frame, ring or arrow), and the <b>right-pointing arrow</b> (the prompt ▸ / ›, and the wrap that carries the graph to the right). Palette: the site's teal <code>#5fd3c4</code> and amber <code>#e8b16a</code> as the neon accents on ink <code>#0b0d10</code>, with pastel companions mint/lavender/rose for secondary use. Pick a letter; the lockup, favicon, app icon and OG card follow from it.</p>

<h2>palette</h2>
<div class="pal">{sw}</div>

<h2>concepts — the cell, the graph, the wrap</h2>
<div class="grid">{cards_a}</div>

<h2>concepts — with the right arrow (prompt ▸ and the wrap)</h2>
<div class="grid">{cards_f}</div>

<h2>favicon cuts — 16 px / 32 px (dark · light)</h2>
<div class="favs">{fav}</div>

<h2>app icon treatment (128 px, rounded ink tile)</h2>
<div class="apps">{apps}</div>

<h2>wordmark as the o — c◆dex engine (shown with F)</h2>
<div class="lock">{o_lockup('F', 34)}</div>

<h2>OG card (1200×630) — shown with F</h2>
<div class="og">
  <div class="e">pre-alpha · Rust · macOS &amp; Linux</div>
  <div class="m">{mark('F', 76)}<div class="t">codex engine</div></div>
  <div class="d">One typed, addressable graph of a machine's live configuration — read, change, and act through one address space.</div>
</div>

<h2>what ships once a letter is picked</h2>
<table>
<tr><th>asset</th><th>path</th><th>use</th></tr>
<tr><td>mark, dark</td><td><code>brand/svg/mark.svg</code></td><td>README, docs, site header</td></tr>
<tr><td>mark, light</td><td><code>brand/svg/mark-light.svg</code></td><td>light pages, prints</td></tr>
<tr><td>mark, mono</td><td><code>brand/svg/mark-mono.svg</code></td><td>single-colour contexts, stamps</td></tr>
<tr><td>lockups</td><td><code>brand/svg/lockup-h.svg</code>, <code>lockup-v.svg</code></td><td>README header, site brand, slides</td></tr>
<tr><td>favicons</td><td><code>brand/favicon.svg</code>, <code>favicon-16.png</code>, <code>favicon-32.png</code>, <code>favicon.ico</code></td><td>site <code>&lt;link rel="icon"&gt;</code>, GitHub</td></tr>
<tr><td>app / touch icon</td><td><code>brand/apple-touch-icon.png</code> (180)</td><td>iOS pinning, social</td></tr>
<tr><td>OG card</td><td><code>brand/og.png</code> (1200×630)</td><td>link previews</td></tr>
<tr><td>usage sheet</td><td><code>brand/README.md</code></td><td>clear space, min size, colour, do/don't</td></tr>
</table>
</div></body></html>"""

if __name__ == '__main__':
    out = Path(__file__).resolve().parent / 'concepts.html'
    out.write_text(build())
    print('wrote', out, out.stat().st_size, 'bytes')
