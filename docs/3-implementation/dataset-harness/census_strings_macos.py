#!/usr/bin/env python3
"""CENSUS 4a — binary strings probe on the macOS host (2-R28).

For every in-scope program of the macOS snapshot: locate the binary on this host, extract
printable strings (`strings -a`), keep tokens matching the option shape
(?:^|[^A-Za-z0-9_-])(--[a-z][a-z0-9-]{2,}), dedupe, and compare with the option names the
docs regex (OPT_RE) finds in the program's man + help text.

Outputs per-program {tokens, documented, undocumented}; undocumented candidates are also
written with the strings line that contains them (for the manual 30-item review).

usage: census_strings_macos.py [--out json] [--limit N] [--seed 42] [--review 30]
"""
import os, sys, re, json, subprocess, collections, random, hashlib, gzip, bz2, lzma

FAMDIR = 'data/programs/macos-27.3-arm64-2026-12-23'
OPT_RE = re.compile(r'(?<![\w-])(--[A-Za-z0-9][-A-Za-z0-9_]*|-[A-Za-z])(?![\w-])')
STR_RE = re.compile(r'(?:^|[^A-Za-z0-9_-])(--[a-z][a-z0-9-]{2,})')
MACHO = {b'\xcf\xfa\xed\xfe', b'\xfe\xed\xfa\xcf', b'\xce\xfa\xed\xfe', b'\xfe\xed\xfa\xce',
         b'\xca\xfe\xba\xbe', b'\xbe\xba\xfe\xca'}
SHIM_MARKERS = ('xcrun', '/Library/Developer/CommandLineTools')


def read_text(p, cap=400000):
    try:
        raw = open(p, 'rb').read()
        if p.endswith('.gz'):
            raw = gzip.decompress(raw)
        elif p.endswith('.bz2'):
            raw = bz2.decompress(raw)
        elif p.endswith('.xz'):
            raw = lzma.decompress(raw)
    except Exception:
        return ''
    t = raw[:cap].decode('utf-8', 'replace')
    return re.sub(r'(.)\x08\1', r'\1', t)


def doc_opts(pdir):
    names = set()
    for sub in ('man', 'help'):
        base = os.path.join(pdir, sub)
        if not os.path.isdir(base):
            continue
        for r, _, fs in os.walk(base):
            for f in fs:
                t = read_text(os.path.join(r, f))
                if t:
                    names.update(m.group(1) for m in OPT_RE.finditer(t))
    return names


def is_macho(p):
    try:
        with open(p, 'rb') as f:
            return f.read(4) in MACHO
    except Exception:
        return False


def strings_out(p, timeout=60):
    try:
        r = subprocess.run(['strings', '-a', p], capture_output=True, timeout=timeout)
        return r.stdout.decode('utf-8', 'replace')
    except Exception:
        return None


def main():
    out = 'docs/2-research/data/program-surface/CENSUS-strings-macos.json'
    limit = 0
    seed = 42
    review_n = 30
    a = sys.argv
    for i, x in enumerate(a):
        if x == '--out':
            out = a[i + 1]
        elif x == '--limit':
            limit = int(a[i + 1])
        elif x == '--seed':
            seed = int(a[i + 1])
        elif x == '--review':
            review_n = int(a[i + 1])
    progs = sorted(d for d in os.listdir(os.path.join(FAMDIR, 'programs'))
                   if os.path.isdir(os.path.join(FAMDIR, 'programs', d)))
    if limit:
        progs = progs[:limit]
    fam_union = set()
    for prog in progs:
        fam_union |= doc_opts(os.path.join(FAMDIR, 'programs', prog))
    st = collections.Counter()
    st['family_doc_union'] = len(fam_union)
    st['programs_in_snapshot'] = len(progs)
    per = {}
    cands = []          # (program, token, is_doc)
    context = {}        # (program, token) -> first strings line
    missing = []
    all_tokens = set()
    all_doc_tokens = set()
    not_macho = []
    shim = []
    for prog in progs:
        pdir = os.path.join(FAMDIR, 'programs', prog)
        try:
            meta = json.load(open(os.path.join(pdir, 'meta.json'), encoding='utf-8'))
        except Exception:
            continue
        paths = meta.get('paths') or []
        path = None
        for p in paths:
            if os.path.isfile(p) and os.access(p, os.R_OK):
                path = p
                break
        if not path:
            missing.append(prog)
            continue
        kind = 'macho' if is_macho(path) else 'script'
        if kind == 'script':
            not_macho.append(prog)
        st['binaries'] += 1
        st['kind_' + kind] += 1
        s = strings_out(path)
        if s is None:
            st['strings_failed'] += 1
            continue
        st['binaries_probed'] += 1
        st['bytes_scanned'] += os.path.getsize(path)
        if any(mk in s for mk in SHIM_MARKERS) and os.path.getsize(path) < 300000:
            shim.append(prog)
        toks = set()
        for line in s.splitlines():
            for m in STR_RE.finditer(line):
                toks.add(m.group(1))
                key = (prog, m.group(1))
                if key not in context:
                    context[key] = line.strip()[:200]
        docs = doc_opts(pdir)
        doc_t = toks & docs
        undoc = toks - docs
        all_tokens |= toks
        all_doc_tokens |= (toks & docs)
        st['tokens'] += len(toks)
        st['documented'] += len(doc_t)
        st['undocumented'] += len(undoc)
        st['undocumented_family_doc_only'] += len([x for x in undoc if x in fam_union])
        st['undocumented_unknown_to_family'] += len([x for x in undoc if x not in fam_union])
        if kind == 'macho':
            st['macho_tokens'] += len(toks)
            st['macho_documented'] += len(doc_t)
            st['macho_undocumented'] += len(undoc)
        else:
            st['script_tokens'] += len(toks)
            st['script_documented'] += len(doc_t)
            st['script_undocumented'] += len(undoc)
        st['binaries_with_tokens'] += 1 if toks else 0
        st['binaries_with_undoc'] += 1 if undoc else 0
        if docs:
            st['binaries_with_docs'] += 1
            st['tokens_in_documented_binaries'] += len(toks)
            st['documented_in_documented_binaries'] += len(doc_t)
        per[prog] = {'path': path, 'kind': kind, 'size': os.path.getsize(path),
                     'tokens': len(toks), 'documented': len(doc_t), 'undocumented': len(undoc),
                     'doc_names': len(docs),
                     'undoc_sample': sorted(undoc)[:15]}
        for t in sorted(undoc):
            cands.append([prog, t])
    st['distinct_tokens'] = len(all_tokens)
    st['distinct_documented_tokens'] = len(all_doc_tokens)
    st['distinct_undocumented_tokens'] = len(all_tokens - all_doc_tokens)
    st['shim_like'] = len(shim)
    st['missing_binary'] = len(missing)
    st['not_macho'] = len(not_macho)
    # manual review sample: 30 random undocumented (program, token) pairs with strings context
    rng = random.Random(seed)
    cands_sorted = sorted(cands)
    sample = rng.sample(cands_sorted, min(review_n, len(cands_sorted)))
    review = [{'program': p, 'token': t, 'context': context.get((p, t), '')} for p, t in sample]
    doc = {
        'meta': {'host': 'macOS 27.3.1 arm64', 'family': FAMDIR,
                 'method': "strings -a <bin> | regex (?:^|[^A-Za-z0-9_-])(--[a-z][a-z0-9-]{2,})",
                 'docs': 'OPT_RE over programs/<p>/man + programs/<p>/help',
                 'shim_heuristic': 'strings contains xcrun or the CLT path and size < 300 kB'},
        'counts': dict(st),
        'per_program': per,
        'missing': missing[:40], 'not_macho': not_macho[:40], 'shim_like': sorted(shim)[:40],
        'undocumented_candidates': len(cands),
        'review_sample': review,
        'candidates_file': out.replace('.json', '-candidates.tsv'),
    }
    with open(out, 'w', encoding='utf-8') as f:
        json.dump(doc, f, indent=1)
    with open(doc['candidates_file'], 'w', encoding='utf-8') as f:
        for p, t in cands_sorted:
            f.write('%s\t%s\n' % (p, t))
    print('wrote', out, '| binaries', st['binaries_probed'], 'tokens', st['tokens'],
          'documented', st['documented'], 'undocumented', st['undocumented'],
          'ratio %.1f%%' % (100.0 * st['documented'] / max(1, st['tokens'])))
    for r in review:
        print('  REVIEW', r['program'], r['token'], '|', r['context'][:110])


if __name__ == '__main__':
    main()
