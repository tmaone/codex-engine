#!/usr/bin/env python3
"""C-consensus shared extraction library (2-R29).

One record per (family, program) for every program name present in >= 3 family snapshots:
  - docs   : long/short option names from OPT_RE over DECOMPRESSED man + help text (reuses
             census_completions.docs_opts / build_eval_set.OPT_RE, roff-unescaped form)
  - comp   : long option names from the completions parser (census_completions.parse_*)
  - mandoc : long option names inside OPTIONS sections/subsections (census_mandoc tree walk,
             extended to option-named subsections)
  - vendor evidence (owner, real_path, doc_dir, text markers) for implementation identity
  - has_docs: whether the program has any man/help text at all

Cache: a JSON file so the measurement script can be re-run without re-walking the dataset.
No network, no LLM, no execution of harvested code.
"""
import os, sys, re, json, gzip, bz2, lzma, subprocess, collections
from concurrent.futures import ProcessPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import census_completions as cc          # OPT_RE, ROFF_ESC, read_text, parse_zsh/fish/bash, shell_of
import census_mandoc as cm               # fmt_of_opt

ROOT = 'data/programs'
FAMS = ['macos-27.3', 'ubuntu-26.04', 'debian-13', 'fedora-45', 'opensuse-tumbleweed',
        'arch', 'gentoo', 'nixos-system-26.11', 'alpine-3.24']
OPT_RE = cc.OPT_RE
CACHE = '/Users/mds/.hermes/cache/scratch/consensus_extract.json'


def fam_dir(short):
    for d in sorted(os.listdir(ROOT)):
        if d.startswith(short + '-arm64-'):
            return d
    return None


def decompress(path):
    raw = open(path, 'rb').read()
    if path.endswith('.gz'):
        return gzip.decompress(raw)
    if path.endswith('.bz2'):
        return bz2.decompress(raw)
    if path.endswith('.xz'):
        return lzma.decompress(raw)
    return raw


# ------------------------------------------------------------- mandoc OPTIONS tokens
def mandoc_options(path):
    """Section-aware mandoc walk. Returns (long_set, short_set, has_options_heading).

    Same tree grammar as census_mandoc.parse_tree, but keeps Ss subsection titles so that
    an `OPTIONS` subsection under DESCRIPTION is credited (2-R28 showed 14.7 % vs 13.7 % of
    macOS pages put options in such a subsection)."""
    try:
        data = decompress(path)
        p = subprocess.run(['mandoc', '-T', 'tree'], input=data,
                           capture_output=True, timeout=60)
    except Exception:
        return set(), set(), False
    if p.returncode != 0 or not p.stdout.strip():
        return set(), set(), False
    cur_sh, cur_ss = None, None
    mode = None                    # 'sh-head' | 'ss-head' | 'body'
    texts = collections.defaultdict(list)
    fl = collections.defaultdict(set)
    fl_indent = None
    for line in p.stdout.decode('utf-8', 'replace').splitlines():
        s = line.lstrip()
        ind = len(line) - len(s)
        if s.startswith(('Sh (block)', 'SH (block)')):
            cur_sh, cur_ss, mode = '', None, 'sh-head'
            fl_indent = None
            continue
        if s.startswith(('Ss (block)', 'SS (block)')):
            cur_ss, mode = '', 'ss-head'
            fl_indent = None
            continue
        if mode == 'sh-head':
            if ' (text)' in line:
                cur_sh = line.split(' (text)', 1)[0].strip().upper()
                mode = 'body'
                continue
            if s.startswith(('Sh (body)', 'SH (body)')):
                mode = 'body'
            elif s.startswith(('Sh (head)', 'SH (head)')):
                pass
            else:
                mode = 'body'
            continue
        if mode == 'ss-head':
            if ' (text)' in line:
                cur_ss = line.split(' (text)', 1)[0].strip().upper()
                mode = 'body'
                continue
            if s.startswith(('Ss (body)', 'SS (body)')):
                mode = 'body'
            elif s.startswith(('Ss (head)', 'SS (head)')):
                pass
            else:
                mode = 'body'
            continue
        if cur_sh is None:
            continue
        if 'Fl (elem)' in s or 'Fl (block)' in s:
            fl_indent = ind
            continue
        if ' (text)' in line:
            payload = line.split(' (text)', 1)[0].strip()
            if fl_indent is not None and ind > fl_indent:
                tok = payload.strip().strip('.,;:()')
                if tok and not tok.startswith('\\'):
                    fl[(cur_sh, cur_ss)].add(tok)
                fl_indent = None
            texts[(cur_sh, cur_ss)].append(payload)
    longs, shorts, has_opt = set(), set(), False
    for key in set(texts) | set(fl):
        sh, ss = key
        in_opt = (sh or '').startswith('OPTIONS') or (ss and ('OPTION' in ss or 'FLAGS' in ss))
        if not in_opt:
            continue
        if (sh or '').startswith('OPTIONS') or (ss and 'OPTION' in ss):
            has_opt = True
        for t in re.findall(OPT_RE, ' '.join(texts.get(key, []))):
            (longs if t.startswith('--') else shorts).add(t)
        for f in fl.get(key, set()):
            t = cm.fmt_of_opt(f, True)
            (longs if t.startswith('--') else shorts).add(t)
    return longs, shorts, has_opt


def mandoc_any_fl(path):
    """Every `Fl` macro token on the page, any section (the macOS-dominant encoding).
    Returns (long_set, short_set)."""
    try:
        data = decompress(path)
        p = subprocess.run(['mandoc', '-T', 'tree'], input=data, capture_output=True, timeout=60)
    except Exception:
        return set(), set()
    if p.returncode != 0 or not p.stdout.strip():
        return set(), set()
    longs, shorts = set(), set()
    fl_indent = None
    for line in p.stdout.decode('utf-8', 'replace').splitlines():
        s = line.lstrip()
        ind = len(line) - len(s)
        if 'Fl (elem)' in s or 'Fl (block)' in s:
            fl_indent = ind
            continue
        if fl_indent is not None:
            if ' (text)' in line and ind > fl_indent:
                payload = line.split(' (text)', 1)[0].strip()
                tok = payload.strip().strip('.,;:()')
                if tok and not tok.startswith('\\'):
                    t = cm.fmt_of_opt(tok, True)
                    (longs if t.startswith('--') else shorts).add(t)
                fl_indent = None
            elif ind <= fl_indent:
                fl_indent = None
    return longs, shorts


# ------------------------------------------------------------- vendor evidence
VENDOR_MARKERS = [
    ('busybox', re.compile(r'BusyBox v|busybox\.net', re.I)),
    ('toybox', re.compile(r'\btoybox\b', re.I)),
    ('gnu', re.compile(r'GNU (?:coreutils|bash|Awk|sed|grep|findutils|tar|diffutils|gzip|gzip|less|'
                       r'which|libc|nano|make|wget|cpio|time)|Free Software Foundation|'
                       r'GNU General Public License|gnu\.org/software', re.I)),
    ('uutils', re.compile(r'rust-coreutils|uutils|coreutils-rs', re.I)),
    ('bsd', re.compile(r'University of California|FreeBSD|NetBSD|OpenBSD')),
]

# man section dirs that describe a *program's* options; man3/mann hold library and Tcl
# command pages that the harvest attached to programs (e.g. mann/find.ntcl injects `--nxu`).
MAN_DIRS = ('man1', 'man1p', 'man5', 'man7', 'man8')


def is_program_man(relpath):
    parts = relpath.replace('\\', '/').split('/')
    if not parts:
        return False
    if parts[0] not in MAN_DIRS:
        return False
    b = parts[-1]
    return not (b.endswith('.ntcl') or b.endswith('.n') or '/tcl' in relpath.lower())


def vendor_markers(meta, text):
    ev = []
    owner = (meta.get('owner') or '')
    rp = (meta.get('real_path') or '')
    dd = ((meta.get('docs') or {}).get('doc_dir') or '')
    blob = ' '.join([owner, rp, dd])
    if 'busybox' in blob.lower():
        ev.append('busybox')
    if 'rust-coreutils' in blob.lower() or 'cargo/bin/coreutils' in rp:
        ev.append('uutils')
    if 'coreutils' in blob.lower() and 'rust-coreutils' not in blob.lower():
        ev.append('gnu')
    if owner.startswith('com.apple') or '/System/' in rp or '/usr/bin/' in rp and 'macos' in rp:
        pass
    for name, rx in VENDOR_MARKERS:
        if rx.search(text or ''):
            ev.append(name)
    if owner.startswith('com.apple.'):
        ev.append('apple')
    return sorted(set(ev))


# ------------------------------------------------------------- per-program extraction
def extract(arg):
    famdir, name = arg
    pdir = os.path.join(ROOT, famdir, 'programs', name)
    rec = {'docs_long': [], 'docs_short': [], 'docs_long_raw': [],
           'comp_long': [], 'mandoc_long': [], 'mandoc_short': [],
           'n_man': 0, 'n_man_opt': 0, 'n_help': 0, 'n_comp_files': 0,
           'has_docs': False, 'vendor': [], 'real_path': '', 'owner': '', 'doc_dir': '',
           'alias_of': '', 'man_sections': []}
    if not os.path.isdir(pdir):
        return famdir, name, None
    try:
        meta = json.load(open(os.path.join(pdir, 'meta.json')))
    except Exception:
        meta = {}
    rec['real_path'] = meta.get('real_path') or ''
    rec['owner'] = meta.get('owner') or ''
    rec['doc_dir'] = ((meta.get('docs') or {}).get('doc_dir') or '')
    rp_base = os.path.basename(rec['real_path'])
    if rp_base and rp_base != name:
        rec['alias_of'] = rp_base
    # ---- docs: man + help, decompressed, roff-unescaped for the normalised set
    raw, norm = set(), set()
    text_sample = []
    for sub in ('man', 'help'):
        base = os.path.join(pdir, sub)
        if not os.path.isdir(base):
            continue
        for r, _, fs in os.walk(base):
            for f in fs:
                if sub == 'help' and not f.endswith(('.out', '.err')):
                    continue
                p = os.path.join(r, f)
                if sub == 'man' and not is_program_man(os.path.relpath(p, base)):
                    continue
                t = cc.read_text(p)
                if not t:
                    continue
                if sub == 'man':
                    rec['n_man'] += 1
                elif f.endswith('.out'):
                    rec['n_help'] += 1
                if len(text_sample) < 6 and len(t) > 50:
                    text_sample.append(t[:4000])
                raw.update(m.group(1) for m in OPT_RE.finditer(t))
                t2 = cc.ROFF_ESC.sub('-', t)
                norm.update(m.group(1) for m in OPT_RE.finditer(t2))
    rec['docs_long_raw'] = sorted(n for n in raw if n.startswith('--'))
    rec['docs_long'] = sorted(n for n in norm if n.startswith('--'))
    rec['docs_short'] = sorted(n for n in norm if not n.startswith('--'))
    rec['has_docs'] = bool(rec['n_man'] or rec['n_help']) and bool(raw or norm or text_sample)
    # ---- completions (reuse census_completions parsers)
    cbase = os.path.join(pdir, 'completions')
    comp = set()
    if os.path.isdir(cbase):
        files = []
        for r, _, fs in os.walk(cbase):
            for f in fs:
                files.append(os.path.join(r, f))
        rec['n_comp_files'] = len(files)
        for f in sorted(files):
            txt = cc.read_text(f)
            if not txt:
                continue
            sh = cc.shell_of(f, txt)
            try:
                if sh == 'zsh':
                    rr = cc.parse_zsh(txt)
                elif sh == 'fish':
                    rr = cc.parse_fish(txt)
                elif sh == 'bash':
                    rr = cc.parse_bash(txt)
                else:
                    rr = []
            except Exception:
                rr = []
            comp.update(x['name'] for x in rr if x['name'].startswith('--'))
    rec['comp_long'] = sorted(comp)
    # ---- mandoc OPTIONS sections (only if a man page exists)
    mbase = os.path.join(pdir, 'man')
    ml, ms, has_opt = set(), set(), False
    fll, fls = set(), set()
    if os.path.isdir(mbase):
        for r, _, fs in os.walk(mbase):
            for f in sorted(fs):
                p = os.path.join(r, f)
                if not is_program_man(os.path.relpath(p, mbase)):
                    continue
                L, S, ho = mandoc_options(p)
                ml |= L
                ms |= S
                has_opt = has_opt or ho
                if ho:
                    rec['n_man_opt'] += 1
                L2, S2 = mandoc_any_fl(p)
                fll |= L2
                fls |= S2
    rec['mandoc_long'] = sorted(ml)
    rec['mandoc_short'] = sorted(ms)
    rec['mandoc_fl_long'] = sorted(fll)
    rec['mandoc_fl_short'] = sorted(fls)
    if has_opt:
        rec['man_sections'] = ['OPTIONS']
    rec['vendor'] = vendor_markers(meta, ' '.join(text_sample))
    return famdir, name, rec


def load_names():
    """{famdir: set(names)} from programs.jsonl of all 9 snapshots."""
    out = {}
    for f in FAMS:
        d = fam_dir(f)
        names = set()
        with open(os.path.join(ROOT, d, 'programs.jsonl')) as fh:
            for line in fh:
                names.add(json.loads(line)['name'])
        out[d] = names
    return out


def build(shared_names=None, workers=8):
    """Extract all (family, name) pairs. Returns {(famdir,name): rec}."""
    names = load_names()
    jobs = []
    for d, s in names.items():
        for n in s:
            if shared_names is None or n in shared_names:
                jobs.append((d, n))
    jobs.sort()
    out = {}
    with ProcessPoolExecutor(max_workers=workers) as ex:
        for famdir, name, rec in ex.map(extract, jobs, chunksize=16):
            if rec is not None:
                out[(famdir, name)] = rec
    return out


if __name__ == '__main__':
    names = load_names()
    by = collections.defaultdict(set)
    for d, s in names.items():
        for n in s:
            by[n].add(d)
    shared = set(n for n, v in by.items() if len(v) >= 3)
    print('shared names', len(shared))
    res = build(shared)
    ser = {'%s\t%s' % k: v for k, v in res.items()}
    json.dump(ser, open(CACHE, 'w'))
    print('cached', len(ser), 'records ->', CACHE)
