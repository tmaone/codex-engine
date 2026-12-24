#!/usr/bin/env python3
"""CENSUS 1b — does a macOS zsh completion describe THIS host's binary? (2-R28)

zsh's `functions/_*` files are upstream and use `_pick_variant gnu=... unix` to describe both
the GNU and the BSD build of a tool. This cross-check takes a seeded sample of macOS programs
that have completions, parses the completion names, and asks `strings -a <binary>` whether the
name is present in the shipped binary at all.

usage: census_completions_vs_strings.py [--n 40] [--seed 42]
"""
import os, sys, json, random, re, subprocess, collections

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import census_completions as cc

FAM = 'data/programs/macos-27.3-arm64-2026-12-23'
STR = re.compile(r'(?:^|[^A-Za-z0-9_-])(--[a-z][a-z0-9-]{2,})')


def main():
    n, seed = 40, 42
    out = 'docs/2-research/data/program-surface/CENSUS-completions-vs-strings.json'
    a = sys.argv
    for i, x in enumerate(a):
        if x == '--n':
            n = int(a[i + 1])
        elif x == '--seed':
            seed = int(a[i + 1])
    progs = sorted(d for d in os.listdir(os.path.join(FAM, 'programs'))
                   if os.path.isdir(os.path.join(FAM, 'programs', d, 'completions')))
    sample = random.Random(seed).sample(progs, min(n, len(progs)))
    tot = collections.Counter()
    rows = []
    for prog in sample:
        pdir = os.path.join(FAM, 'programs', prog)
        names = set()
        for r, _, fs in os.walk(os.path.join(pdir, 'completions')):
            for f in fs:
                for x in cc.parse_zsh(cc.read_text(os.path.join(r, f))):
                    names.add(x['name'])
        _, docs = cc.docs_opts(pdir)
        longs = {x for x in names if x.startswith('--')}
        extra = longs - docs
        meta = json.load(open(os.path.join(pdir, 'meta.json'), encoding='utf-8'))
        path = next((p for p in (meta.get('paths') or []) if os.path.isfile(p)), None)
        if not path:
            continue
        s = subprocess.run(['strings', '-a', path], capture_output=True).stdout.decode('utf-8', 'replace')
        toks = set(m.group(1) for line in s.splitlines() for m in STR.finditer(line))
        tot['programs'] += 1
        tot['long_names'] += len(longs)
        tot['long_names_in_binary'] += len(longs & toks)
        tot['extra_long'] += len(extra)
        tot['extra_long_in_binary'] += len(extra & toks)
        rows.append({'program': prog, 'path': path, 'long_names': len(longs),
                     'in_binary': len(longs & toks), 'extra_long': len(extra),
                     'extra_in_binary': len(extra & toks),
                     'extra_absent_sample': sorted(extra - toks)[:8]})
    doc = {'meta': {'family': FAM, 'n': tot['programs'], 'seed': seed,
                    'method': 'completion long names vs strings -a <binary> tokens'},
           'counts': dict(tot),
           'rates': {'long_names_in_binary_pct': round(100.0 * tot['long_names_in_binary'] / max(1, tot['long_names']), 1),
                     'extra_long_in_binary_pct': round(100.0 * tot['extra_long_in_binary'] / max(1, tot['extra_long']), 1)},
           'rows': rows}
    with open(out, 'w', encoding='utf-8') as f:
        json.dump(doc, f, indent=1)
    print('wrote', out, dict(tot), doc['rates'])


if __name__ == '__main__':
    main()
