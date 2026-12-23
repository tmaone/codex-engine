#!/usr/bin/env python3
"""Build the 60-doc stratified evaluation set from the program-surface dataset.

usage: build_eval_set.py <out.jsonl> [--seed 42] [--n 20]
Kinds: man (1 man page per family-ish), help (program help capture), sub (subcommand help capture).
Each record: id, kind, family, program, path (repo-relative), bytes, sha256, tokens_est,
regex_options (count of distinct option-like tokens), sample_of_options (first 15).
"""
import os, sys, json, hashlib, random, re, glob

ROOT = 'data/programs'
OPT_RE = re.compile(r'(?<![\w-])(--[A-Za-z0-9][-A-Za-z0-9_]*|-[A-Za-z])(?![\w-])')

def read_text(p, cap=200000):
    """Read a doc as text: decompress .gz/.bz2/.xz/.zst when needed, strip roff overstrike."""
    raw = open(p, 'rb').read(cap)
    if p.endswith('.gz'):
        import gzip
        raw = gzip.decompress(open(p, 'rb').read())[:cap]
    elif p.endswith('.bz2'):
        import bz2
        raw = bz2.decompress(open(p, 'rb').read())[:cap]
    elif p.endswith('.xz'):
        import lzma
        raw = lzma.decompress(open(p, 'rb').read())[:cap]
    txt = raw.decode('utf-8', 'replace')
    # roff overstrike: 'x\bx' -> 'x'
    txt = re.sub(r'(.)\x08\1', r'\1', txt)
    return txt

def opts(txt):
    return sorted(set(m.group(1) for m in OPT_RE.finditer(txt)))

def main():
    out = sys.argv[1]
    seed = 42
    n = 20
    if '--seed' in sys.argv:
        seed = int(sys.argv[sys.argv.index('--seed') + 1])
    if '--n' in sys.argv:
        n = int(sys.argv[sys.argv.index('--n') + 1])
    rng = random.Random(seed)
    fams = sorted(d for d in os.listdir(ROOT) if os.path.isdir(os.path.join(ROOT, d)) and not d.startswith('_'))

    pools = {'man': [], 'help': [], 'sub': []}
    for fam in fams:
        fd = os.path.join(ROOT, fam)
        # man pages
        for p in glob.glob(os.path.join(fd, 'programs', '*', 'man', '**', '*'), recursive=True):
            if not os.path.isfile(p):
                continue
            sz = os.path.getsize(p)
            if 2000 <= sz <= 60000:
                pools['man'].append((fam, os.path.basename(os.path.dirname(os.path.dirname(os.path.dirname(p)))), p))
        # help captures (help-like only)
        for p in glob.glob(os.path.join(fd, 'programs', '*', 'help', '*.out')) + glob.glob(os.path.join(fd, 'programs', '*', 'help', '*.err')):
            if not os.path.isfile(p):
                continue
            sz = os.path.getsize(p)
            if sz < 400 or sz > 60000:
                continue
            t = read_text(p, 4000) or ''
            if not re.search(r'usage|options|flags|commands', t, re.I):
                continue
            pools['help'].append((fam, p.split(os.sep)[-3], p))
        # subcommand captures (depth 1 only: sub/<sub>/<f>.out)
        for p in glob.glob(os.path.join(fd, 'programs', '*', 'sub', '*', '*.out')):
            if not os.path.isfile(p):
                continue
            sz = os.path.getsize(p)
            if sz < 300 or sz > 60000:
                continue
            t = read_text(p, 4000) or ''
            if not re.search(r'usage|options|flags', t, re.I):
                continue
            pools['sub'].append((fam, p.split(os.sep)[-4] + ' ' + p.split(os.sep)[-2], p))

    # dedupe by content hash, then stratify: round-robin across families
    recs = []
    for kind, pool in pools.items():
        seen = set()
        byfam = {}
        for fam, prog, p in pool:
            h = hashlib.sha256(open(p, 'rb').read()).hexdigest()[:16]
            if h in seen:
                continue
            seen.add(h)
            byfam.setdefault(fam, []).append((prog, p, h))
        for fam in byfam:
            rng.shuffle(byfam[fam])
        chosen = []
        fi = 0
        famlist = sorted(byfam, key=lambda f: -len(byfam[f]))
        while len(chosen) < n and any(byfam[f] for f in famlist):
            f = famlist[fi % len(famlist)]
            fi += 1
            if byfam[f]:
                chosen.append((f,) + byfam[f].pop())
        for i, (fam, prog, p, h) in enumerate(chosen):
            txt = read_text(p) or ''
            o = opts(txt)
            recs.append({
                'id': f'{kind}-{i:02d}', 'kind': kind, 'family': fam, 'program': prog,
                'path': os.path.relpath(p, '.'), 'bytes': os.path.getsize(p),
                'sha256_16': h, 'tokens_est': max(1, len(txt) // 4),
                'n_options_regex': len(o), 'options_regex_sample': o[:15],
            })
    with open(out, 'w', encoding='utf-8') as f:
        for r in recs:
            f.write(json.dumps(r, ensure_ascii=False) + '\n')
    from collections import Counter
    print('wrote', out, len(recs), 'docs'); print(Counter((r['kind']) for r in recs)); print(Counter(r['family'] for r in recs))

if __name__ == '__main__':
    main()
