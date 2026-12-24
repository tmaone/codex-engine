#!/usr/bin/env python3
"""CENSUS 3 — whatis / package description / first-help-line synopsis floor (2-R28).

For every family: does a whatis index exist and how many entries does it hold (macOS ships
the dump raw/meta/whatis_lookup.txt; the Linux snapshots ship man-db's index.db, which is a
Berkeley DB bound to its original manpath and was checked to be unreadable from the host —
the NAME-section floor is reported alongside it); how many programs have a package
description in os/package-db; and how many programs can get a one-line synopsis
deterministically from at least one of the three sources.

usage: census_whatis.py [--out json]
"""
import os, sys, re, json, gzip, bz2, lzma, collections

ROOT = 'data/programs'
FAMS = ['macos-27.3', 'ubuntu-26.04', 'debian-13', 'fedora-45', 'opensuse-tumbleweed',
        'arch', 'gentoo', 'nixos-system-26.11', 'alpine-3.24']
STRICT_HELP = re.compile(r'^([A-Za-z][\w.+-]*)\s+[-–—]\s+(\S.{7,})$')
LOOSE_HELP = re.compile(r'^\s*(\S.*\S)\s*$')


def read_text(p, cap=200000):
    try:
        with open(p, 'rb') as f:
            raw = f.read()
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


def load_pkg_desc(famdir):
    """Return {package: summary} and the source file used."""
    pd = os.path.join(famdir, 'os', 'package-db')
    out = {}
    src = None
    d = os.path.join(pd, 'descriptions.tsv')
    if os.path.isfile(d):
        src = 'descriptions.tsv'
        for line in open(d, encoding='utf-8', errors='replace'):
            parts = line.rstrip('\n').split('\t')
            if len(parts) >= 3 and parts[0] and parts[2].strip():
                out.setdefault(parts[0], parts[2].strip())
            elif len(parts) == 2 and parts[0] and parts[1].strip():
                # fedora / openSUSE / alpine: package<TAB>summary
                out.setdefault(parts[0], parts[1].strip())
    p = os.path.join(pd, 'pkg-info.txt')
    if os.path.isfile(p) and not out:
        src = 'pkg-info.txt'
        name = None
        for line in open(p, encoding='utf-8', errors='replace'):
            m = re.match(r'^Name\s*:\s*(\S+)', line)
            if m:
                name = m.group(1)
                continue
            m = re.match(r'^Description\s*:\s*(.+)$', line)
            if m and name:
                out[name] = m.group(1).strip()
    return out, src


def man_name_desc(pdir):
    """Synopsis from the program's own man pages: .Nd (mdoc) or the NAME line (man)."""
    base = os.path.join(pdir, 'man')
    if not os.path.isdir(base):
        return None
    for r, _, fs in os.walk(base):
        for f in sorted(fs):
            t = read_text(os.path.join(r, f))
            if not t:
                continue
            m = re.search(r'\.Nd\s+(.+)', t)
            if m:
                d = m.group(1).strip()
                if d and not d.startswith('\\'):
                    return d
            m = re.search(r'\.SH\s+NAME\s*\n(.+)', t)
            if m:
                line = m.group(1).strip()
                mm = re.match(r'^(\S+)\s+-{1,2}\s*(.+)$', line)
                if mm and len(mm.group(2)) > 3:
                    return mm.group(2).strip()
                mm = re.match(r'^(\S+)\s+\\?-\s*(.+)$', line)
                if mm and len(mm.group(2)) > 3:
                    return mm.group(2).strip()
    return None


PROSE_BAD = re.compile(r'[\[<>{}=]|usage|unrecogni[sz]ed|invalid option|error|try \'|try "|for more information', re.I)


def _prose(line):
    """A help line that reads as a one-line description rather than a usage pattern."""
    s = line.strip()
    if len(s) < 25 or len(s.split()) < 5:
        return False
    if PROSE_BAD.search(s):
        return False
    if s.endswith(':'):
        return False
    return s[0].isupper() or s[:2] in ('a ', 'an', 'to', 'no')


def help_synopsis(pdir):
    """(text, rule) from the program's own help captures: rule 1 = 'name - sentence',
    rule 2 = first prose line (see _prose)."""
    hd = os.path.join(pdir, 'help')
    if not os.path.isdir(hd):
        return None, None
    prose = None
    for i in range(1, 11):
        for ext in ('out', 'err'):
            p = os.path.join(hd, '%d.%s' % (i, ext))
            if not os.path.isfile(p) or os.path.getsize(p) == 0:
                continue
            t = read_text(p, 20000)
            for line in t.splitlines()[:25]:
                s = line.strip()
                if not s:
                    continue
                m = STRICT_HELP.match(s)
                if m:
                    return m.group(2).strip(), 'strict'
                if prose is None and _prose(s):
                    prose = s[:200]
    return prose, ('prose' if prose else None)


def parse_whatis(path):
    """macOS whatis dump: 'name(sec)  - description', possibly several names per line."""
    ent = {}
    if not os.path.isfile(path):
        return ent
    for line in open(path, encoding='utf-8', errors='replace'):
        m = re.match(r'^(.*?)\((\w+)\)\s+-\s+(.*)$', line.rstrip('\n'))
        if not m:
            continue
        names, sec, desc = m.group(1), m.group(2), m.group(3).strip()
        for n in names.split(','):
            n = n.strip()
            if n:
                ent.setdefault(n, desc)
    return ent


def main():
    out = 'docs/2-research/data/program-surface/CENSUS-whatis.json'
    if '--out' in sys.argv:
        out = sys.argv[sys.argv.index('--out') + 1]
    result = {}
    for fam_short in FAMS:
        famdir = None
        for d in sorted(os.listdir(ROOT)):
            if d.startswith(fam_short + '-arm64'):
                famdir = os.path.join(ROOT, d)
        if not famdir:
            continue
        key = os.path.basename(famdir)
        progs = sorted(d for d in os.listdir(os.path.join(famdir, 'programs'))
                       if os.path.isdir(os.path.join(famdir, 'programs', d)) and not d.startswith('.'))
        desc, desc_src = load_pkg_desc(famdir)
        # whatis
        wpath = os.path.join(famdir, 'raw', 'meta', 'whatis_lookup.txt')
        whatis = parse_whatis(wpath) if os.path.isfile(wpath) else {}
        idx = os.path.join(famdir, 'os', 'man-index')
        idx_files = []
        if os.path.isdir(idx):
            for f in os.listdir(idx):
                idx_files.append({'file': f, 'bytes': os.path.getsize(os.path.join(idx, f))})
        st = collections.Counter()
        st['programs'] = len(progs)
        st['whatis_index_files'] = len(idx_files)
        st['whatis_entries'] = len(whatis)
        st['pkg_desc_entries'] = len(desc)
        per = {}
        for p in progs:
            pdir = os.path.join(famdir, 'programs', p)
            meta = {}
            try:
                meta = json.load(open(os.path.join(pdir, 'meta.json'), encoding='utf-8'))
            except Exception:
                pass
            owner = meta.get('owner') or meta.get('package')
            has_man = os.path.isdir(os.path.join(pdir, 'man')) and any(
                fs for _, _, fs in os.walk(os.path.join(pdir, 'man')))
            w = whatis.get(p)
            if w is None:
                # whatis lookups are case-sensitive by name; also try the page basename list
                w = whatis.get(p.split('.')[0])
            pandd = None
            if owner:
                for cand in (owner, owner.split()[0], owner.rstrip(':').replace('/', '-'),
                             '-'.join(owner.rstrip(':').split('/')[-2:]) if '/' in owner else None):
                    if cand and cand in desc:
                        pandd = desc[cand]; break
            nd = man_name_desc(pdir)
            hs, hkind = help_synopsis(pdir)
            st['has_man'] += 1 if has_man else 0
            st['whatis_hit'] += 1 if w else 0
            st['pkg_desc_hit'] += 1 if pandd else 0
            st['man_name_hit'] += 1 if nd else 0
            st['help_strict_hit'] += 1 if hkind == 'strict' else 0
            st['help_prose_hit'] += 1 if hkind == 'prose' else 0
            st['help_loose_hit'] += 1 if hkind else 0
            st['help_any_hit'] += 1 if hs else 0
            any_source = bool(w or pandd or nd or hs)
            st['any_synopsis'] += 1 if any_source else 0
            st['none'] += 0 if any_source else 1
            per[p] = {'whatis': bool(w), 'pkg': bool(pandd), 'man': bool(nd),
                      'help': hkind, 'owner': owner}
        # synopsis from man NAME is the same information as a whatis entry; report the union
        # of the three independent channels: whatis(+man NAME), package, help
        st['docs_man_or_whatis'] = sum(1 for v in per.values() if v['whatis'] or v['man'])
        st['union_3'] = sum(1 for v in per.values() if (v['whatis'] or v['man']) and v['pkg'] and v['help'])
        st['union_whatis_pkg'] = sum(1 for v in per.values() if (v['whatis'] or v['man']) and v['pkg'])
        st['union_no_help'] = sum(1 for v in per.values() if not ((v['whatis'] or v['man']) or v['pkg'] or v['help']))
        result[key] = dict(st)
        result[key]['package_desc_source'] = desc_src
        result[key]['whatis_index'] = idx_files
        result[key]['examples_no_source'] = [p for p, v in per.items()
                                             if not (v['whatis'] or v['man'] or v['pkg'] or v['help'])][:10]
        result[key]['examples_whatis'] = [(p, whatis.get(p)) for p in progs if whatis.get(p)][:5]
        print(key.split('-arm64')[0], st['programs'], 'whatis', st['whatis_hit'], 'pkg', st['pkg_desc_hit'],
              'manNAME', st['man_name_hit'], 'help', st['help_any_hit'], 'any', st['any_synopsis'],
              'none', st['none'])
        result[key]['_per_program'] = per
    with open(out, 'w', encoding='utf-8') as f:
        json.dump(result, f, indent=1)
    print('wrote', out)


if __name__ == '__main__':
    main()
