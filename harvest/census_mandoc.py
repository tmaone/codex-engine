#!/usr/bin/env python3
"""CENSUS 2 — mandoc section inventory (2-R28).

For every man page in data/programs/<family>/os/man (decompress .gz/.bz2/.xz), run
`mandoc -T tree` and record: which Sh sections exist, how many option-like tokens sit in
OPTIONS vs inline in DESCRIPTION, and whether the page parses at all.

Option-like tokens come from two places, because mdoc encodes a flag as a macro rather than
as text: (a) the text regex OPT_RE over the rendered text nodes, (b) `Fl` macro nodes (the
tree holds the name without its dashes). Both are reported separately and combined.

usage: census_mandoc.py [--out json] [--workers 8] [--sample N] [--seed 42] [--family fam]
Deterministic; no network.
"""
import os, sys, re, json, gzip, bz2, lzma, random, subprocess, collections, time
from concurrent.futures import ProcessPoolExecutor

ROOT = 'data/programs'
FAMS = ['macos-27.3', 'ubuntu-26.04', 'debian-13', 'fedora-45', 'opensuse-tumbleweed',
        'arch', 'gentoo', 'nixos-system-26.11', 'alpine-3.24']
OPT_RE = re.compile(r'(?<![\w-])(--[A-Za-z0-9][-A-Za-z0-9_]*|-[A-Za-z])(?![\w-])')
SECTIONS = ['NAME', 'SYNOPSIS', 'DESCRIPTION', 'OPTIONS', 'OPERANDS', 'ARGUMENTS', 'FILES',
            'ENVIRONMENT', 'EXIT STATUS', 'SEE ALSO', 'EXAMPLES', 'DIAGNOSTICS']
INTEREST = ['SYNOPSIS', 'OPTIONS', 'OPERANDS', 'FILES', 'ENVIRONMENT', 'EXIT STATUS', 'SEE ALSO']


def decompress(path):
    with open(path, 'rb') as f:
        raw = f.read()
    if path.endswith('.gz'):
        return gzip.decompress(raw)
    if path.endswith('.bz2'):
        return bz2.decompress(raw)
    if path.endswith('.xz'):
        return lzma.decompress(raw)
    return raw


def parse_tree(out):
    """Return (sections, fl_by_section, n_sec, subsections). mdoc uses Sh, man(7) uses SH."""
    title = None
    cur = None
    in_head = False
    ss_head = False
    texts = collections.defaultdict(list)
    fl = collections.defaultdict(set)
    subs = []
    fl_indent = None
    n_sec = 0
    for line in out.splitlines():
        if line.startswith(('Sh (block)', 'SH (block)')):
            cur = '(preamble)'
            title = None
            in_head = True
            ss_head = False
            n_sec += 1
            fl_indent = None
            continue
        if cur is None:
            continue
        stripped = line.lstrip()
        indent = len(line) - len(stripped)
        if stripped.startswith(('Ss (block)', 'SS (block)')):
            ss_head = True
            in_head = False
            fl_indent = None
            continue
        if in_head:
            if stripped.startswith(('Sh (head)', 'SH (head)')):
                continue
            if ' (text)' in line:
                payload = line.split(' (text)', 1)[0].strip()
                title = payload if title is None else title + ' ' + payload
                cur = title.upper().strip()
                continue
            if stripped.startswith(('Sh (body)', 'SH (body)', 'Sh (block)', 'SH (block)')):
                in_head = False
                continue
            in_head = False
            continue
        if ss_head:
            if ' (text)' in line:
                subs.append(line.split(' (text)', 1)[0].strip().upper())
                ss_head = False
                continue
            if stripped.startswith(('Ss (body)', 'SS (body)')):
                ss_head = False
                continue
            if not stripped.startswith(('Ss', 'SS')):
                ss_head = False
            continue
        if 'Fl (elem)' in stripped or 'Fl (block)' in stripped:
            fl_indent = indent
            continue
        if ' (text)' in line:
            payload = line.split(' (text)', 1)[0].strip()
            if fl_indent is not None and indent > fl_indent:
                tok = payload.strip().strip('.,;:()')
                if tok and not tok.startswith('\\'):
                    fl[cur].add(tok)
                fl_indent = None
            texts[cur].append(payload)
    return {k: ' '.join(v) for k, v in texts.items()}, dict(fl), n_sec, subs


def fmt_of_opt(tok, is_fl):
    """Normalise an Fl name to --long / -x shape using length."""
    if not is_fl:
        return tok
    return ('--' + tok) if (len(tok) > 1 and tok[0].isalnum()) else ('-' + tok)


def one(args):
    path, rel = args
    try:
        data = decompress(path)
    except Exception as e:
        return {'rel': rel, 'err': 'decompress: %s' % e}
    try:
        p = subprocess.run(['mandoc', '-T', 'tree'], input=data, capture_output=True, timeout=60)
    except Exception as e:
        return {'rel': rel, 'err': 'exec: %s' % e}
    if p.returncode != 0 or not p.stdout.strip():
        return {'rel': rel, 'err': 'rc=%d %s' % (p.returncode, p.stderr.decode('utf-8', 'replace').strip().splitlines()[:1])}
    txt = p.stdout.decode('utf-8', 'replace')
    secs, fl, nsec, subs = parse_tree(txt)
    res = {'rel': rel, 'sections': sorted(secs.keys()), 'n_sec': nsec,
           'opt_subsec': [x for x in subs if 'OPTION' in x or 'FLAGS' in x],
           'has_opt_heading': any(x == 'OPTIONS' for x in subs) or any(k.startswith('OPTIONS') for k in secs if k != 'OPTIONS') or any(x.startswith('OPTION') for x in subs),
           'n_opt_sec': 0, 'n_desc_sec': 0, 'fl_opt': 0, 'fl_desc': 0}
    if 'NAME' in secs:
        name_txt = secs['NAME'].strip()
        res['whatis_line'] = name_txt[:200]
    for s in INTEREST:
        res['has_' + s.replace(' ', '_')] = s in secs
    res['has_DESCRIPTION'] = 'DESCRIPTION' in secs
    # option tokens per section
    def toks(sec):
        t = re.findall(OPT_RE, secs.get(sec, ''))
        f = set(fmt_of_opt(x, True) for x in fl.get(sec, set()))
        return set(t) | f, set(t), f
    o, ot, of = toks('OPTIONS')
    d, dt, df = toks('DESCRIPTION')
    res['n_opt_sec'] = len(o); res['n_opt_text'] = len(ot); res['n_opt_fl'] = len(of)
    res['n_desc_sec'] = len(d); res['n_desc_text'] = len(dt); res['n_desc_fl'] = len(df)
    # all option-like tokens anywhere on the page
    allt = set()
    for sec, body in secs.items():
        allt.update(re.findall(OPT_RE, body))
        allt.update(fmt_of_opt(x, True) for x in fl.get(sec, set()))
    res['n_all'] = len(allt)
    res['secs_with_tokens'] = sum(1 for sec in secs if re.findall(OPT_RE, secs[sec]) or fl.get(sec))
    # inline tokens in DESCRIPTION that are Fl macros or text options
    return res


def main():
    out = 'docs/2-research/data/program-surface/CENSUS-mandoc.json'
    workers, sample, seed, fams = 8, 0, 42, list(FAMS)
    argv = sys.argv
    for i, a in enumerate(argv):
        if a == '--out':
            out = argv[i + 1]
        elif a == '--workers':
            workers = int(argv[i + 1])
        elif a == '--sample':
            sample = int(argv[i + 1])
        elif a == '--seed':
            seed = int(argv[i + 1])
        elif a == '--family':
            fams = [argv[i + 1]]

    result = {}
    for fam_short in fams:
        famdir = None
        for d in sorted(os.listdir(ROOT)):
            if d.startswith(fam_short + '-arm64'):
                famdir = os.path.join(ROOT, d)
        if not famdir:
            continue
        key = os.path.basename(famdir)
        pages = []
        base = os.path.join(famdir, 'os', 'man')
        for r, _, fs in os.walk(base):
            for f in fs:
                p = os.path.join(r, f)
                pages.append((p, os.path.relpath(p, base)))
        pages.sort(key=lambda x: x[1])
        total = len(pages)
        sampled = False
        if sample and total > sample:
            rng = random.Random(seed)
            pages = rng.sample(pages, sample)
            sampled = True
        t0 = time.time()
        rows = []
        with ProcessPoolExecutor(max_workers=workers) as ex:
            for i, res in enumerate(ex.map(one, pages, chunksize=64)):
                rows.append(res)
        fails = [r for r in rows if 'err' in r]
        ok = [r for r in rows if 'err' not in r]
        st = collections.Counter()
        st['pages'] = total
        st['pages_run'] = len(rows)
        st['sampled'] = sampled
        st['fail'] = len(fails)
        for r in ok:
            for s in INTEREST:
                if r.get('has_' + s.replace(' ', '_')):
                    st['has_' + s.replace(' ', '_')] += 1
            if r.get('has_DESCRIPTION'):
                st['has_DESCRIPTION'] += 1
            st['n_sec_total'] += r['n_sec']
            st['n_opt_sec'] += r['n_opt_sec']
            st['n_desc_sec'] += r['n_desc_sec']
            st['n_opt_text'] += r['n_opt_text']
            st['n_opt_fl'] += r['n_opt_fl']
            st['n_desc_text'] += r['n_desc_text']
            st['n_desc_fl'] += r['n_desc_fl']
            st['n_all'] += r['n_all']
            if r['n_all']:
                st['pages_with_any_token'] += 1
            if r['n_all'] and r['n_opt_sec'] == 0:
                st['pages_with_tokens_no_optsec'] += 1
                st['tokens_in_pages_without_optsec'] += r['n_all']
            if r['n_opt_sec'] == 0 and r['n_desc_sec'] > 0:
                st['no_opts_sec_but_desc_flags'] += 1
                st['tok_in_desc_only_pages'] += r['n_desc_sec']
            if r['n_opt_sec'] > 0 and r['n_desc_sec'] > 0:
                st['both'] += 1
            if r['n_opt_sec'] > 0:
                st['opt_sec_with_tokens'] += 1
            if r.get('opt_subsec'):
                st['pages_with_option_subsection'] += 1
            if r.get('has_opt_heading') and not r.get('has_OPTIONS'):
                st['options_as_subsection_only'] += 1
            if r.get('whatis_line'):
                st['has_name'] += 1
        st['seconds'] = round(time.time() - t0, 1)
        result[key] = dict(st)
        result[key]['examples_failed'] = [f['rel'] + ': ' + f['err'] for f in fails[:10]]
        result[key]['section_hist'] = dict(collections.Counter(
            s for r in ok for s in r['sections']))
        # how many distinct tokens does the OPTIONS section hold, per page with one
        optpages = [r for r in ok if r['n_opt_sec'] > 0]
        if optpages:
            result[key]['opt_sec_tokens_median'] = sorted(r['n_opt_sec'] for r in optpages)[len(optpages) // 2]
            result[key]['opt_sec_tokens_mean'] = round(sum(r['n_opt_sec'] for r in optpages) / len(optpages), 1)
            result[key]['opt_sec_tokens_max'] = max(r['n_opt_sec'] for r in optpages)
        # apex pages: most inline tokens in DESCRIPTION with no OPTIONS section
        apex = sorted([r for r in ok if r['n_opt_sec'] == 0], key=lambda r: -r['n_desc_sec'])[:8]
        result[key]['desc_only_apex'] = [{'page': r['rel'], 'desc_tokens': r['n_desc_sec'],
                                          'desc_text': r['n_desc_text'], 'desc_fl': r['n_desc_fl']} for r in apex]
        print(key, total, 'run', len(rows), 'fail', len(fails), 'opt', st['has_OPTIONS'],
              '%.1f%%' % (100.0 * st['has_OPTIONS'] / max(1, len(ok))), '%.0fs' % st['seconds'])
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, 'w', encoding='utf-8') as f:
        json.dump(result, f, indent=1)
    print('wrote', out)


if __name__ == '__main__':
    main()
