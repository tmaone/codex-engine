#!/usr/bin/env python3
"""Compare tar members: regular vs symlink/hardlink man pages, and resolution outcome."""
import os, sys, tarfile, json, collections

def scan(snap):
    raw = os.path.join(snap, 'raw', 'tar')
    out = {}
    for t in sorted(os.listdir(raw)):
        if not t.endswith('.tar'):
            continue
        reg = sym = hard = 0
        man_reg = man_sym = 0
        names = set()
        links = []
        with tarfile.open(os.path.join(raw, t)) as tf:
            for m in tf:
                if m.isfile():
                    reg += 1; names.add(m.name)
                    if '/man/' in m.name: man_reg += 1
                elif m.issym():
                    sym += 1; links.append((m.name, m.linkname, 'sym'))
                    if '/man/' in m.name: man_sym += 1
                elif m.islnk():
                    hard += 1; links.append((m.name, m.linkname, 'hard'))
                    if '/man/' in m.name: man_sym += 1
        linkmap = {n: l for n, l, k in links}
        resolved = unresolved = 0
        unres = collections.Counter()
        for n, l, k in links:
            tgt = os.path.normpath(os.path.join(os.path.dirname(n), l)) if k == 'sym' else l
            seen = 0
            while tgt not in names and seen < 8:
                nxt = linkmap.get(tgt)
                if not nxt:
                    break
                tgt = nxt; seen += 1
            if tgt in names: resolved += 1
            else:
                unresolved += 1
                unres[tgt.split('/')[1] if tgt.startswith('/') else tgt[:30]] += 1
        out[t] = {'regular': reg, 'symlink': sym, 'hardlink': hard,
                  'man_regular': man_reg, 'man_links': man_sym,
                  'links_resolved': resolved, 'links_unresolved': unresolved,
                  'unresolved_sample': unres.most_common(6)}
    return out

if __name__ == '__main__':
    for snap in sys.argv[1:]:
        print('==', os.path.basename(snap.rstrip('/')))
        print(json.dumps(scan(snap), indent=1))
