#!/usr/bin/env python3
"""Replicate docs/parse.py cfg_index and match ubuntu man4/man5 pages (before/after symlink fix)."""
import json, os, collections, tarfile

CARDS = 'data/cards'
cfg = {}
for snap in os.listdir(CARDS):
    d = os.path.join(CARDS, snap)
    if not os.path.isdir(d) or snap.startswith('_'):
        continue
    for n in os.listdir(d):
        cj = os.path.join(d, n, 'card.json')
        if not os.path.isfile(cj):
            continue
        c = json.load(open(cj))
        for cf in ((c.get('config_files') or {}).get('value') or []):
            p = cf.get('path')
            if p:
                b = os.path.basename(p.rstrip('/'))
                if b:
                    cfg.setdefault(b, [])
                    if p not in cfg[b]:
                        cfg[b].append(p)

man = 'data/programs/ubuntu-26.04-arm64-2026-12-23/os/man'
hits = []
for sec in sorted(os.listdir(man)):
    if not sec.startswith('man') or sec not in ('man4', 'man5'):
        continue
    for f in sorted(os.listdir(os.path.join(man, sec))):
        name = f.split('.')[0]
        # page_meta logic: name.sec(.gz)
        base = f
        for suf in ('.gz', '.bz2', '.xz', '.zst', '.lzma'):
            if base.endswith(suf):
                base = base[:-len(suf)]
        base = base.rsplit('.', 1)[0]
        if base in cfg:
            hits.append((sec, base, len(cfg[base])))
print('matches (man4/man5):', len(hits), 'paths', sum(h[2] for h in hits))
for h in hits:
    print('  ', h)
# how many 4/5 pages total
tot = sum(len(os.listdir(os.path.join(man, s))) for s in ('man4', 'man5') if os.path.isdir(os.path.join(man, s)))
print('total man4/man5 pages', tot, 'cfg bases', len(cfg))
# bases that look like a man page but no page present
missing = [b for b in cfg if b not in {h[1] for h in hits}]
print('cfg bases with no matching page:', len(missing))
print(sorted(missing)[:40])
