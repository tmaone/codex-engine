#!/usr/bin/env python3
"""Print snapshot stats: programs, man files, docs_by_section, per-family."""
import json, os, sys, re, collections

def snap_stats(snap):
    d = json.load(open(os.path.join(snap, '_snapshot.json')))
    manroot = os.path.join(snap, 'os', 'man')
    secs = collections.Counter()
    n = 0
    if os.path.isdir(manroot):
        for sec in sorted(os.listdir(manroot)):
            p = os.path.join(manroot, sec)
            if not os.path.isdir(p):
                continue
            files = [f for f in os.listdir(p) if os.path.isfile(os.path.join(p, f))]
            secs[sec] = len(files)
            n += len(files)
    return {
        'snap': os.path.basename(snap.rstrip('/')),
        'programs_total': d.get('programs_total'),
        'man_files_records': d.get('man_files'),
        'with_man': d.get('with_man'),
        'os_man_files': n,
        'sections': dict(sorted(secs.items())),
    }

if __name__ == '__main__':
    roots = sys.argv[1:] or ['data/programs']
    out = []
    for r in roots:
        for name in sorted(os.listdir(r)):
            p = os.path.join(r, name)
            if os.path.isdir(p) and os.path.exists(os.path.join(p, '_snapshot.json')):
                out.append(snap_stats(p))
    print(json.dumps(out, indent=1))
