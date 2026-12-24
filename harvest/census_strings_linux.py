#!/usr/bin/env python3
"""CENSUS 4b — binary strings probe on a Linux sample (2-R28).

For ubuntu / fedora / alpine: sample 50 programs per family (seed 42) from the snapshot,
resolve each with `command -v <name>` inside a throwaway container of the same image family,
extract printable strings (`grep -aoE '[ -~]{4,}'`, the equivalent of `strings -a` when
binutils is absent from the image), keep tokens matching
(^|[^A-Za-z0-9_-])(--[a-z][a-z0-9-]{2,}), and compare with the option names the docs regex
finds in that family's man + help text.

usage: census_strings_linux.py [--out json] [--n 50] [--seed 42]
"""
import os, sys, re, json, random, subprocess, collections, gzip, bz2, lzma

ROOT = 'data/programs'
FAMS = {'ubuntu': 'ubuntu-26.04', 'fedora': 'fedora-45', 'alpine': 'alpine-3.24'}
IMAGES = {'ubuntu': 'ubuntu:26.04', 'fedora': 'fedora:45', 'alpine': 'alpine:3.24'}
OPT_RE = re.compile(r'(?<![\w-])(--[A-Za-z0-9][-A-Za-z0-9_]*|-[A-Za-z])(?![\w-])')
STR_RE = re.compile(r'(?:^|[^A-Za-z0-9_-])(--[a-z][a-z0-9-]{2,})')

INNER = r'''
for n in $NAMES; do
  p=$(command -v "$n" 2>/dev/null)
  if [ -z "$p" ]; then printf '%s\tMISSING\t\n' "$n"; continue; fi
  printf '%s\tFOUND\t%s\n' "$n" "$p"
  grep -aoE '[ -~]{4,}' "$p" 2>/dev/null | grep -oE '(^|[^A-Za-z0-9_-])--[a-z][a-z0-9-]{2,}' | \
    sed 's/^[^A-Za-z0-9_-]//' | sort -u | while IFS= read -r t; do printf '%s\t%s\n' "$n" "$t"; done
done
'''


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


def main():
    out = 'docs/2-research/data/program-surface/CENSUS-strings-linux.json'
    n = 50
    seed = 42
    a = sys.argv
    for i, x in enumerate(a):
        if x == '--out':
            out = a[i + 1]
        elif x == '--n':
            n = int(a[i + 1])
        elif x == '--seed':
            seed = int(a[i + 1])
    rng = random.Random(seed)
    result = {}
    for short, prefix in FAMS.items():
        famdir = None
        for d in sorted(os.listdir(ROOT)):
            if d.startswith(prefix + '-arm64'):
                famdir = os.path.join(ROOT, d)
        progs = sorted(d for d in os.listdir(os.path.join(famdir, 'programs'))
                       if os.path.isdir(os.path.join(famdir, 'programs', d)) and not d.startswith('.'))
        # fidelity pre-pass: which snapshot names exist in a stock image of this tag?
        ls = subprocess.run(['docker', 'run', '--rm', IMAGES[short], 'sh', '-c',
                             'ls /bin /sbin /usr/bin /usr/sbin /usr/libexec 2>/dev/null'],
                            capture_output=True, timeout=300).stdout.decode('utf-8', 'replace')
        present = set(ls.split())
        resolvable = [p for p in progs if p in present]
        fidelity = {'snapshot_programs': len(progs), 'in_stock_image': len(resolvable),
                    'sample_drawn_from': 'snapshot names present in the stock image'}
        sample = rng.sample(resolvable, min(n, len(resolvable)))
        names_arg = ' '.join("'%s'" % s for s in sample)
        script = 'NAMES="%s"\n%s' % (' '.join(sample), INNER)
        p = subprocess.run(['docker', 'run', '--rm', IMAGES[short], 'sh', '-c', script],
                           capture_output=True, text=True if False else False, timeout=900)
        linesout = p.stdout.decode('utf-8', 'replace').splitlines()
        toks = collections.defaultdict(set)
        found = {}
        missing = []
        for line in linesout:
            parts = line.split('\t')
            if len(parts) < 2:
                continue
            if parts[1] == 'MISSING':
                missing.append(parts[0])
            elif parts[1] == 'FOUND':
                found[parts[0]] = parts[2] if len(parts) > 2 else ''
            else:
                toks[parts[0]].add(parts[1])
        # family-wide option vocabulary (all programs' man+help) — separates a true unknown
        # from an option that belongs to a sibling tool merged into the same binary
        fam_union = set()
        for name in progs:
            fam_union |= doc_opts(os.path.join(famdir, 'programs', name))
        st = collections.Counter()
        st['family_doc_union'] = len(fam_union)
        st['sampled'] = len(sample)
        st['found'] = len(found)
        st['missing'] = len(missing)
        st['progs_with_tokens'] = len(toks)
        per = {}
        all_tok = set()
        all_doc = set()
        for name in sample:
            t = toks.get(name, set())
            docs = doc_opts(os.path.join(famdir, 'programs', name))
            dt = t & docs
            un = t - docs
            st['tokens'] += len(t)
            st['tok_family_doc_only'] += len([x for x in un if x in fam_union])
            st['tok_unknown_family'] += len([x for x in un if x not in fam_union])
            st['documented'] += len(dt)
            st['undocumented'] += len(un)
            all_tok |= t
            all_doc |= dt
            if docs:
                st['progs_with_docs'] += 1
                st['tok_with_docs'] += len(t)
                st['doc_with_docs'] += len(dt)
                st['undoc_with_docs'] += len(un)
            per[name] = {'found': name in found, 'path': found.get(name, ''),
                         'tokens': len(t), 'documented': len(dt), 'undocumented': len(un),
                         'doc_names': len(docs), 'undoc_sample': sorted(un)[:20],
                         'tokens_all': sorted(t), 'undoc_family_doc': sorted(x for x in un if x in fam_union),
                         'undoc_unknown': sorted(x for x in un if x not in fam_union)}
        st['distinct_tokens'] = len(all_tok)
        st['distinct_documented_tokens'] = len(all_doc)
        st['distinct_undocumented_tokens'] = len(all_tok - all_doc)
        result[short] = {
            'image': IMAGES[short], 'family_dir': os.path.basename(famdir),
            'counts': dict(st), 'per_program': per, 'missing': missing, 'fidelity': fidelity,
            'sample': sample,
            'container_os_release': p.stderr.decode('utf-8', 'replace')[-200:] if p.returncode else '',
            'docker_rc': p.returncode,
        }
        print(short, dict(st))
    with open(out, 'w', encoding='utf-8') as f:
        json.dump(result, f, indent=1)
    print('wrote', out)


if __name__ == '__main__':
    main()
