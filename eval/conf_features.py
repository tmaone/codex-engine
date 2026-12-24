#!/usr/bin/env python3
"""2-R31 step 1-2 — build the confidence calibration unit table.

Unit: (platform, program, long option name) with per-source evidence features.

  macos  : truth = token present in the shipped binary's `strings -a` output
           (CONF-strings-macos-tokens.json, the 2-R28 probe re-run with the token list kept;
           4617/4817 pairs identical scope, recall-limited: only long names, 64% of doc names hit)
  linux  : ubuntu-26.04 / fedora-45 / alpine-3.24 strings sample of 2-R28 (50 programs/family,
           tokens_all stored in CENSUS-strings-linux.json) — same truth definition, much smaller n

Features per (program, name):
  in_man, in_help, in_docs (man|help OPT_RE), in_comp (zsh/fish/bash completion spec),
  in_mandoc_opt (mandoc -T tree, OPTIONS section/subsections), in_mandoc_all,
  parsed  = structural parse (mandoc OPTIONS item or completion record) vs regex-only,
  has_desc, arity  (completion record desc / value arity),
  cons_k        = number of the 9 families whose docs list this name for this program,
  cons_class_k  = number of same-implementation-class families (CONSENSUS-implementations class map),
  fam_n         = number of families that have a program of this name,
  hit (truth).

Writes CONF-pairs-macos.json and CONF-pairs-linux.json.
"""
import os, sys, re, json, gzip, bz2, lzma, subprocess, collections
from concurrent.futures import ProcessPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, '..', 'harvest'))
import census_mandoc as CM
import census_completions as CC

ROOT = '/Users/mds/codex-engine/'
DATA = ROOT + 'data/programs/'
OUTDIR = ROOT + 'docs/2-research/data/program-surface/'

OPT_RE = CM.OPT_RE
LONG_RE = re.compile(r'^--[a-z][a-z0-9-]{2,}$')
FAMS = ['macos-27.3-arm64-2026-12-23', 'ubuntu-26.04-arm64-2026-12-23', 'debian-13-arm64-2026-12-23',
        'fedora-45-arm64-2026-12-23', 'opensuse-tumbleweed-arm64-2026-12-23', 'arch-arm64-2026-12-23',
        'gentoo-arm64-2026-12-23', 'nixos-system-26.11-arm64-2026-12-23', 'alpine-3.24-arm64-2026-12-23']
FAMSHORT = {f: f.replace('-arm64-2026-12-23', '') for f in FAMS}
STR_FAM = {'ubuntu': 'ubuntu-26.04-arm64-2026-12-23', 'fedora': 'fedora-45-arm64-2026-12-23',
           'alpine': 'alpine-3.24-arm64-2026-12-23'}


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
    return re.sub(r'(.)\x08\1', r'\1', raw[:cap].decode('utf-8', 'replace'))


def long_opts(pdir, sub):
    names = set()
    base = os.path.join(pdir, sub)
    if not os.path.isdir(base):
        return names
    for r, _, fs in os.walk(base):
        for f in fs:
            t = read_text(os.path.join(r, f))
            if t:
                for m in OPT_RE.finditer(t):
                    if LONG_RE.match(m.group(1)):
                        names.add(m.group(1))
    return names


def comp_records(pdir):
    recs = {}
    base = os.path.join(pdir, 'completions')
    if not os.path.isdir(base):
        return recs
    for r, _, fs in os.walk(base):
        for f in fs:
            p = os.path.join(r, f)
            t = CC.read_text(p)
            if not t:
                continue
            try:
                sh = CC.shell_of(p, t)
            except Exception:
                sh = 'zsh'
            try:
                rr = {'zsh': CC.parse_zsh, 'fish': CC.parse_fish, 'bash': CC.parse_bash}.get(sh, CC.parse_zsh)(t)
            except Exception:
                rr = []
            for rec in rr:
                nm = rec.get('name')
                if nm and LONG_RE.match(nm):
                    cur = recs.setdefault(nm, {'desc': False, 'arity': False})
                    cur['desc'] = cur['desc'] or bool(rec.get('desc'))
                    cur['arity'] = cur['arity'] or bool(rec.get('arity'))
    return recs


def mandoc_sets(args):
    """(program, path) -> (program, opt_tokens, all_tokens)."""
    prog, path = args
    opt, allt = set(), set()
    try:
        data = CM.decompress(path)
        p = subprocess.run(['mandoc', '-T', 'tree'], input=data, capture_output=True, timeout=60)
        if p.returncode != 0 or not p.stdout.strip():
            return prog, opt, allt
        secs, fl, _, _ = CM.parse_tree(p.stdout.decode('utf-8', 'replace'))
    except Exception:
        return prog, opt, allt
    for sec, body in secs.items():
        toks = set(re.findall(OPT_RE, body)) | set(CM.fmt_of_opt(x, True) for x in fl.get(sec, set()))
        toks = set(t for t in toks if LONG_RE.match(t))
        allt |= toks
        if sec.startswith('OPTION'):
            opt |= toks
    return prog, opt, allt


def program_sources(famdir, prog):
    pdir = os.path.join(DATA, famdir, 'programs', prog)
    man = long_opts(pdir, 'man')
    help_ = long_opts(pdir, 'help')
    comp = comp_records(pdir)
    manfiles = []
    mb = os.path.join(pdir, 'man')
    if os.path.isdir(mb):
        for r, _, fs in os.walk(mb):
            for f in fs:
                manfiles.append((prog, os.path.join(r, f)))
    return man, help_, comp, manfiles


def consensus_maps(needed, famdirs):
    """docs long-name sets per (family, program) for programs in `needed`; family presence count."""
    per = {}          # (famdir, prog) -> set
    present = collections.Counter()
    for fam in famdirs:
        pbase = os.path.join(DATA, fam, 'programs')
        if not os.path.isdir(pbase):
            continue
        for prog in os.listdir(pbase):
            if prog not in needed or not os.path.isdir(os.path.join(pbase, prog)):
                continue
            present[prog] += 1
            pdir = os.path.join(pbase, prog)
            per[(fam, prog)] = long_opts(pdir, 'man') | long_opts(pdir, 'help')
    return per, present


def main():
    which = sys.argv[1] if len(sys.argv) > 1 else 'macos'
    if which == 'macos':
        fam = 'macos-27.3-arm64-2026-12-23'
        tokf = json.load(open(OUTDIR + 'CONF-strings-macos-tokens.json'))['tokens']
        truth = {p: set(v) for p, v in tokf.items()}
        targets = sorted(p for p in os.listdir(os.path.join(DATA, fam, 'programs'))
                         if os.path.isdir(os.path.join(DATA, fam, 'programs', p)))
    else:
        cs = json.load(open(OUTDIR + 'CENSUS-strings-linux.json'))
        targets = []
        truth = {}
        for key, fam in STR_FAM.items():
            fam = fam.replace('-arm64-2026-12-23', '-arm64-2026-12-23')
            for prog, rec in cs[key]['per_program'].items():
                if rec.get('found'):
                    truth[(fam, prog)] = set(rec.get('tokens_all') or [])
                    targets.append((fam, prog))
        fam = None

    # ---- gather per-program source sets
    src = {}         # key -> dict
    mandoc_jobs = []
    if which == 'macos':
        for prog in targets:
            man, help_, comp, manfiles = program_sources(fam, prog)
            src[(fam, prog)] = {'man': man, 'help': help_, 'comp': comp}
            mandoc_jobs.extend(manfiles)
    else:
        for (f, prog) in targets:
            man, help_, comp, manfiles = program_sources(f, prog)
            src[(f, prog)] = {'man': man, 'help': help_, 'comp': comp}
            mandoc_jobs.extend(manfiles)

    print('programs', len(src), 'man pages', len(mandoc_jobs), flush=True)
    mob = collections.defaultdict(lambda: [set(), set()])
    with ProcessPoolExecutor(max_workers=8) as ex:
        for i, (prog, opt, allt) in enumerate(ex.map(mandoc_sets, mandoc_jobs, chunksize=4)):
            mob[prog][0] |= opt
            mob[prog][1] |= allt
            if i % 500 == 0:
                print('mandoc', i, '/', len(mandoc_jobs), flush=True)

    # ---- consensus across the 9 families for the programs in scope
    needed = set(p for (_, p) in src)
    per, present = consensus_maps(needed, FAMS)
    print('consensus programs', len(per), flush=True)

    # ---- class map (CONSENSUS-implementations)
    impl = json.load(open(OUTDIR + 'CONSENSUS-implementations.json'))
    cls_part = impl.get('class_per_program') or impl.get('names') or {}
    print('class map entries', len(cls_part), flush=True)

    rows = []
    for key, s in src.items():
        f, prog = key
        opt, allt = mob.get(prog, [set(), set()])
        # NOTE: mandoc sets are keyed by program name only (a program can occur in >1 family in the
        # linux sample; mandoc pages of both are unioned — acceptable, pages are the same program)
        names = set(s['man']) | set(s['help']) | set(s['comp']) | set(allt)
        names = set(n for n in names if LONG_RE.match(n))
        for n in names:
            in_man = n in s['man']; in_help = n in s['help']
            in_comp = n in s['comp']; in_mopt = n in opt; in_mall = n in allt
            in_docs = in_man or in_help
            parsed = in_mopt or in_comp
            cons_k = sum(1 for ff in FAMS if ff != f and n in per.get((ff, prog), set()))
            # same-class: families sharing the implementation class of (prog, f)
            own = None
            if isinstance(cls_part, dict) and prog in cls_part:
                v = cls_part[prog]
                own = v.get(FAMSHORT[f]) if isinstance(v, dict) else None
            if own and own != 'unknown':
                cons_class_k = sum(1 for ff in FAMS if ff != f and isinstance(cls_part.get(prog), dict)
                                   and cls_part[prog].get(FAMSHORT[ff]) == own)
            else:
                cons_class_k = None
            t = truth.get(prog if which == 'macos' else key)
            hit = 1 if (t is not None and n in t) else 0
            rows.append({'family': FAMSHORT[f], 'program': prog, 'name': n,
                         'in_man': int(in_man), 'in_help': int(in_help), 'in_docs': int(in_docs),
                         'in_comp': int(in_comp), 'in_mopt': int(in_mopt), 'in_mall': int(in_mall),
                         'parsed': int(parsed),
                         'has_desc': int(s['comp'].get(n, {}).get('desc', False)),
                         'arity': int(s['comp'].get(n, {}).get('arity', False)),
                         'cons_k': cons_k, 'cons_class_k': cons_class_k,
                         'fam_n': present.get(prog, 0), 'hit': hit})
        if len(rows) % 2000 < 50:
            print('rows', len(rows), flush=True)

    out = OUTDIR + ('CONF-pairs-macos.json' if which == 'macos' else 'CONF-pairs-linux.json')
    res = {'meta': {'unit': '(family, program, long option name)', 'platform': which,
                    'n_rows': len(rows),
                    'n_positive': sum(r['hit'] for r in rows),
                    'truth': 'strings -a token present in the shipped binary (2-R28 probe); recall-limited, hit = lower bound',
                    'sources': {'in_man': 'OPT_RE over programs/<p>/man', 'in_help': 'OPT_RE over programs/<p>/help',
                                'in_comp': 'completion spec record (census_completions parsers)',
                                'in_mopt': 'mandoc -T tree, OPTIONS section/subsections',
                                'in_mall': 'mandoc -T tree, any section',
                                'parsed': 'in_mopt or completion record (structural) else regex',
                                'cons_k': 'other families (of 9) whose docs list the name for the same program',
                                'cons_class_k': 'other families of the same implementation class (null when class unknown)',
                                'fam_n': 'families that ship a program of this name'}},
           'rows': rows}
    json.dump(res, open(out, 'w'))
    print('wrote', out, 'rows', len(rows), 'positive', res['meta']['n_positive'])


if __name__ == '__main__':
    main()
