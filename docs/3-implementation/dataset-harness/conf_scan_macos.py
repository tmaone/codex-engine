"""CONF step A — macOS strings token cache (re-run of census_strings_macos token extraction,
this time storing the per-program token list so per-name truth can be tabulated).

Reuses the exact regex and binary resolution of docs/3-implementation/dataset-harness/census_strings_macos.py
(2-R28). Writes CONF-strings-macos-tokens.json (small: the census found 4,817 (program, token) pairs).
"""
import os, sys, re, json, subprocess
from concurrent.futures import ProcessPoolExecutor

ROOT = '/Users/mds/codex-engine/'
FAMDIR = ROOT + 'data/programs/macos-27.3-arm64-2026-12-23'
OUT = ROOT + 'docs/2-research/data/program-surface/CONF-strings-macos-tokens.json'
STR_RE = re.compile(r'(?:^|[^A-Za-z0-9_-])(--[a-z][a-z0-9-]{2,})')


def one(prog):
    pdir = os.path.join(FAMDIR, 'programs', prog)
    try:
        meta = json.load(open(os.path.join(pdir, 'meta.json'), encoding='utf-8'))
    except Exception:
        return prog, None
    path = None
    for p in (meta.get('paths') or []):
        if os.path.isfile(p) and os.access(p, os.R_OK):
            path = p
            break
    if not path:
        return prog, None
    try:
        r = subprocess.run(['strings', '-a', path], capture_output=True, timeout=120)
    except Exception:
        return prog, None
    toks = set()
    for line in r.stdout.decode('utf-8', 'replace').splitlines():
        for m in STR_RE.finditer(line):
            toks.add(m.group(1))
    return prog, sorted(toks)


def main():
    progs = sorted(d for d in os.listdir(os.path.join(FAMDIR, 'programs'))
                   if os.path.isdir(os.path.join(FAMDIR, 'programs', d)))
    out = {}
    with ProcessPoolExecutor(max_workers=8) as ex:
        for i, (prog, toks) in enumerate(ex.map(one, progs, chunksize=8)):
            if toks is not None:
                out[prog] = toks
            if i % 200 == 0:
                print('scanned', i, '/', len(progs), flush=True)
    doc = {'meta': {'family': 'macos-27.3-arm64-2026-12-23', 'method': 'strings -a <bin> | regex (?:^|[^A-Za-z0-9_-])(--[a-z][a-z0-9-]{2,})',
                    'note': 'same probe as CENSUS-strings-macos.json (2-R28), storing the token list per binary',
                    'programs': len(out), 'pairs': sum(len(v) for v in out.values())},
           'tokens': out}
    json.dump(doc, open(OUT, 'w'), indent=0)
    print('wrote', OUT, doc['meta'])


if __name__ == '__main__':
    main()
