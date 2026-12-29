#!/usr/bin/env python3
"""Get one record or one spec section by id or address.

Usage: python3 tools/docs/get.py §35.3 | 35.3 | §35 | 36 | E | D141 | R7 | SR-09 [--path]
"""
import sys, json, re, argparse
from pathlib import Path
from common import ROOT, SPEC, SECTIONS, load_records

ap = argparse.ArgumentParser()
ap.add_argument('target')
ap.add_argument('--path', action='store_true')
a = ap.parse_args()
t = a.target.lstrip('§').strip()
m = re.match(r'^((?:R|D|Q|NFR))0+(\d+)$', t)
if m:
    t = m.group(1) + m.group(2)
m = re.match(r'^SR-?0*(\d+)$', t)
if m:
    t = 'SR-%02d' % int(m.group(1))

mf = json.loads((SPEC / 'manifest.json').read_text())
secs = mf['sections']

def show(path, text):
    if a.path:
        print(path)
    else:
        print(text.rstrip())

# record?
if re.match(r'^(R|D|Q|NFR)\d+$|^SR-?\d+$', t):
    tid = t.replace('SR-', 'SR-') if t.startswith('SR') else t
    for r in load_records():
        if r['id'] == tid or r['id'] == t:
            show(ROOT / r['_file'], (ROOT / r['_file']).read_text())
            sys.exit(0)
    print('no record', t, file=sys.stderr); sys.exit(2)

# exact section
for s in secs:
    if s['addr'] == t:
        show(SECTIONS / s['file'], (SECTIONS / s['file']).read_text()); sys.exit(0)

# chapter / annex group: all chunks whose addr == t or t.*
pref = t + '.'
grp = [s for s in secs if s['addr'] == t or s['addr'].startswith(pref)]
if grp:
    if a.path:
        for s in grp: print(SECTIONS / s['file'])
    else:
        print('\n'.join((SECTIONS / s['file']).read_text().rstrip() for s in grp))
    sys.exit(0)
print('not found:', t, file=sys.stderr); sys.exit(1)
