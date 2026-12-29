#!/usr/bin/env python3
"""Search the implementation docs: records (title/body) and spec sections (title/text).

Usage: python3 tools/docs/search.py "prompt synthesis budget" [--limit N] [--type dec|req|q|nfr|sr|section]
"""
import sys, json, re, argparse
from pathlib import Path
from common import ROOT, IMPL, SECTIONS, load_records

ap = argparse.ArgumentParser()
ap.add_argument('terms', nargs='+')
ap.add_argument('--limit', type=int, default=12)
ap.add_argument('--type', default=None)
a = ap.parse_args()
q = ' '.join(a.terms).lower()
terms = [t for t in re.findall(r'[a-z0-9_§.-]+', q) if t]

hits = []
for r in load_records():
    if a.type and a.type != r.get('type'):
        continue
    hay_t = (r.get('title', '') + ' ' + r['id']).lower()
    hay_b = r['_body'].lower()
    sc = sum(6 for t in terms if t in hay_t) + sum(min(3, hay_b.count(t)) for t in terms)
    if sc:
        hits.append((sc, 'record', r['id'], r.get('title', ''), r.get('status', ''), r['_file'], ''))
mf = json.loads((IMPL / 'spec' / 'manifest.json').read_text())
for s in mf['sections']:
    if a.type and a.type != 'section':
        continue
    text = (SECTIONS / s['file']).read_text()
    low = text.lower()
    sc = sum(5 for t in terms if t in s['title'].lower()) + sum(min(4, low.count(t)) for t in terms)
    if sc:
        hits.append((sc, 'section', '§' + s['addr'], s['title'], '', str((SECTIONS / s['file']).relative_to(ROOT)), ''))
hits.sort(key=lambda x: -x[0])
for sc, kind, ident, title, status, file, _ in hits[:a.limit]:
    print(f"{sc:3}  {kind:7} {ident:8} {status:10} {title[:70]:70} {file}")
