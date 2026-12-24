#!/usr/bin/env python3
"""CENSUS 1 — completions as an option source (2-R28).

Reads every completions file under data/programs/<family>/programs/*/completions/** and
parses option names, descriptions and arity for zsh (_arguments), fish (complete -l/-s/-d/-r)
and bash (lexical word scan of option lists). Then compares the names to the regex over the
same program's man + help text (OPT_RE from build_eval_set.py, decompressed text).

usage: census_completions.py [--out <json>] [--examples 5]
Deterministic: no network, no LLM, no execution of completion code.
"""
import os, sys, re, json, gzip, bz2, lzma, glob, collections

ROOT = 'data/programs'
FAMS = ['macos-27.3', 'ubuntu-26.04', 'debian-13', 'fedora-45', 'opensuse-tumbleweed',
        'arch', 'gentoo', 'nixos-system-26.11', 'alpine-3.24']
OPT_RE = re.compile(r'(?<![\w-])(--[A-Za-z0-9][-A-Za-z0-9_]*|-[A-Za-z])(?![\w-])')
SHELL_BY_DIR = {'functions': 'zsh', 'site-functions': 'zsh', 'vendor_completions.d': 'fish',
                'completions': 'bash'}


def read_bytes(p, cap=400000):
    raw = open(p, 'rb').read(cap if not p.endswith(('.gz', '.bz2', '.xz')) else 10 ** 9)
    if p.endswith('.gz'):
        raw = gzip.decompress(open(p, 'rb').read())[:cap]
    elif p.endswith('.bz2'):
        raw = bz2.decompress(open(p, 'rb').read())[:cap]
    elif p.endswith('.xz'):
        raw = lzma.decompress(open(p, 'rb').read())[:cap]
    return raw


def read_text(p, cap=400000):
    if not os.path.isfile(p):
        return ''
    try:
        raw = read_bytes(p, cap)
    except Exception:
        return ''
    txt = raw.decode('utf-8', 'replace')
    return re.sub(r'(.)\x08\1', r'\1', txt)


# ---------------------------------------------------------------- zsh
ZSH_SPEC = re.compile(
    r"^(?P<star>\*)?(?P<excl>\([^)]*\))?(?P<name>--[A-Za-z0-9][-\w]*|-[A-Za-z0-9])(?P<arity>[=+-]{0,2})(?P<rest>.*)$")


def zsh_bracketed(s, i):
    """s[i] == '['; return (content, next_index) handling escapes and nesting."""
    depth = 0
    out = []
    while i < len(s):
        c = s[i]
        if c == '\\' and i + 1 < len(s):
            out.append(s[i + 1]); i += 2; continue
        if c == '[':
            depth += 1
            if depth == 1:
                i += 1; continue
        elif c == ']':
            depth -= 1
            if depth == 0:
                return ''.join(out), i + 1
        out.append(c); i += 1
    return ''.join(out), i


def _zsh_strings(line):
    """Extract the single-quoted string literals of one line, honouring zsh's '\'' escape."""
    out = []
    i = 0
    n = len(line)
    while i < n:
        if line[i] in ("'", '"'):
            qq = line[i]
            j = i + 1
            buf = []
            while j < n:
                if line[j] == '\\' and j + 1 < n:
                    buf.append(line[j + 1]); j += 2; continue
                if line[j] == qq:
                    if line[j:j + 4] == "'\\''":
                        buf.append("'"); j += 4; continue
                    break
                buf.append(line[j]); j += 1
            if qq == '"' and '$' in ''.join(buf):
                out.append('')
            else:
                out.append(''.join(buf))
            i = j + 1
        else:
            i += 1
    return out


def _brace_specs(line):
    """Stitch brace-form zsh specs: 'PREFIX'{A,B}'SUFFIX' or {A,B}'SUFFIX' -> list of specs."""
    out = []
    q = r"""['"]"""
    for m in re.finditer(q + r"""((?:[^'"\\]|\\.)*)["']\s*\{([^{}]*)\}\s*["']((?:[^'"\\]|\\.)*)['"]""", line):
        pre, alts, suf = m.group(1), m.group(2), m.group(3)
        out.extend(pre + a + suf for a in alts.split(','))
    for m in re.finditer(r"""\{([^{}]*)\}\s*["']((?:[^'"\\]|\\.)*)['"]""", line):
        alts, suf = m.group(1), m.group(2)
        out.extend(a + suf for a in alts.split(','))
    return out


def parse_zsh(txt):
    """Records from _arguments specs. Specs are single/double-quoted strings; brace forms
    ('(-H --host)'{-H+,--host=}'[desc]') are stitched before parsing."""
    recs = []
    seen = set()
    for line in txt.splitlines():
        if '-' not in line:
            continue
        cands = _zsh_strings(line)
        if '{' in line and '}' in line:
            cands.extend(_brace_specs(line))
        for s2 in cands:
            if len(s2) < 2 or '-' not in s2[:40]:
                continue
            sm = ZSH_SPEC.match(s2)
            if not sm:
                continue
            rest = sm.group('rest')
            if rest and rest[0] not in '[:':
                continue
            name = sm.group('name')
            desc = None
            if rest.startswith('['):
                desc, _ = zsh_bracketed(rest, 0)
            has_arg = sm.group('arity') in ('=', '+', '-') or (':' in rest)
            key = (name, desc)
            if key in seen:
                continue
            seen.add(key)
            recs.append({'name': name, 'desc': desc, 'arity': 1 if has_arg else 0,
                         'shell': 'zsh', 'spec': s2[:120]})
    return recs


# ---------------------------------------------------------------- fish
def _fish_val(line, long_opt, short_opt):
    m = re.search(r'(?<![\w-])%s(?:\s*=|\s+|=)' % long_opt, line)
    if not m:
        m = re.search(r'(?<![\w-])%s(?:\s*=|\s+|=)' % short_opt, line)
    if not m:
        return None
    i = m.end()
    while i < len(line) and line[i] == ' ':
        i += 1
    if i >= len(line):
        return None
    if line[i] in "'\"":
        q = line[i]
        j = i + 1
        out = []
        while j < len(line):
            if line[j] == '\\' and j + 1 < len(line):
                out.append(line[j + 1]); j += 2; continue
            if line[j] == q:
                # fish's escaped quote inside single quotes: '\''  -> a literal ' and reopen
                if line[j:j + 4] == "'\\''":
                    out.append("'"); j += 4; continue
                break
            out.append(line[j]); j += 1
        return ''.join(out)
    m2 = re.match(r'[^\s)]+', line[i:])
    return m2.group(0) if m2 else None


def parse_fish(txt):
    recs = []
    for line in txt.splitlines():
        if not re.match(r'\s*complete\b', line):
            # continuation lines of a multi-line `complete ... \` command
            continue
        longs = re.findall(r"(?<![\w-])(?:--long-option|-l)(?:\s*=\s*|\s+)'?([A-Za-z0-9][-\w]*)'?", line)
        shorts = re.findall(r"(?<![\w-])(?:--short-option|-s)(?:\s*=\s*|\s+)'?([A-Za-z0-9])'?", line)
        # careful: '-s' inside a quoted description must not count; filter shorts/longs to
        # those not inside a description string
        desc = _fish_val(line, r'--description', r'-d')
        arity = 1 if re.search(r'(?:^|\s)(?:-r|-x|--require-parameter|--exclusive)(?:\s|$)', line) else 0
        for ln in longs:
            recs.append({'name': '--' + ln, 'desc': desc, 'arity': arity, 'shell': 'fish',
                         'spec': line.strip()[:120]})
        for sh in shorts:
            recs.append({'name': '-' + sh, 'desc': desc, 'arity': arity, 'shell': 'fish',
                         'spec': line.strip()[:120]})
    return recs


# ---------------------------------------------------------------- bash
def _bash_wordlist(tokens):
    """True if a token list looks like an option word-list (>=2 tokens, >=60 % option-like)."""
    toks = [t for t in tokens if t]
    opts = [t for t in toks if OPT_RE.fullmatch(t.rstrip('=,:;')) or re.fullmatch(r'--?[A-Za-z0-9][-\w]*=?', t)]
    return len(opts) >= 2 and len(opts) / max(1, len(toks)) >= 0.6, opts


def parse_bash(txt):
    """Bash-completion scripts carry no structured option spec. Extract from:
    (a) quoted word-lists made only of options ('-d --download-only ...' or the multi-line
        [STANDALONE]/[ARG] arrays in systemd completions) -> arity from a trailing '=' on the
        token, or 1 when the string is the value of an *ARG*-named array element;
    (b) unquoted array literals: opts=(-h --help ...);
    (c) case arms: '--opt|-o)' followed by a completion action -> arity 1.
    """
    recs = []
    arg_label = re.compile(r'\[[A-Za-z_]*(?:ARG|WITH|PARAM|VALUE)[A-Za-z_]*\]\s*=\s*$')
    spans = []
    for q in ("'", '"'):
        rx = q + r"((?:[^" + q + r"\\]|\\.)*)" + q
        spans.extend((m.start(), m.group(1)) for m in re.finditer(rx, txt, re.S))
    for _pos, body in sorted(spans):
        if '$' in body or '`' in body:
            continue
        toks = body.split()
        ok, opts = _bash_wordlist(toks)
        if not ok:
            continue
        prefix = txt[max(0, _pos - 80):_pos]
        in_arg = bool(arg_label.search(prefix))
        for t in opts:
            name = t.rstrip('=,:;')
            if not OPT_RE.fullmatch(name):
                continue
            arity = 1 if (t.endswith('=') or in_arg) else 0
            recs.append({'name': name, 'desc': None, 'arity': arity, 'shell': 'bash', 'spec': body.strip()[:120]})
    for m in re.finditer(r'(?m)^\s*(?:local\s+|declare\s+)?[A-Za-z_]\w*=\(([^)]*)\)', txt):
        ok, opts = _bash_wordlist(m.group(1).split())
        if not ok:
            continue
        in_arg = bool(re.search(r'(?:ARG|WITH|PARAM|VALUE)', m.group(0)[:m.group(0).index('=')], re.I))
        for t in opts:
            name = t.rstrip('=,:;')
            if not OPT_RE.fullmatch(name):
                continue
            recs.append({'name': name, 'desc': None, 'arity': 1 if (t.endswith('=') or in_arg) else 0,
                         'shell': 'bash', 'spec': m.group(0).strip()[:120]})
    for line in txt.splitlines():
        s2 = line.strip().replace('"', '')
        m = re.match(r'^((?:--?[A-Za-z0-9][-\w]*|-.)(?:\s*\|\s*(?:--?[A-Za-z0-9][-\w]*|-.)\)?)*)\s*\)(.*)$', s2)
        if not m:
            continue
        body = m.group(2)
        takes = bool(re.search(r'compgen|_\w+|compopt', body))
        for name in re.findall(r'--?[A-Za-z0-9][-\w]*|-', m.group(1)):
            if not re.fullmatch(r'--[A-Za-z0-9][-\w]*|-[A-Za-z0-9]', name):
                continue
            recs.append({'name': name, 'desc': None, 'arity': 1 if takes else 0, 'shell': 'bash',
                         'spec': s2[:120]})
    return recs


def shell_of(path, txt):
    """Shell by content first, directory name second. Bash-completion scripts also call
    `complete -F`, so a bare 'complete -' match must not classify them as fish."""
    d = os.path.basename(os.path.dirname(path))
    sh = SHELL_BY_DIR.get(d)
    head = txt[:2000]
    if head.lstrip().startswith('#compdef') or 'compdef ' in head[:400]:
        return 'zsh'
    if re.search(r'^\s*complete\s+-F\b|\bcompgen\b|shellcheck shell=bash|_longopt', txt[:6000], re.M):
        return 'bash'
    if re.search(r'^\s*complete\s+(?:--command|-c)\b|--long-option|-l\s+[\'"]?\w', txt[:6000], re.M) or \
       re.search(r'^\s*complete\s+.*-[ls]\s', txt[:6000], re.M):
        return 'fish'
    if sh:
        return sh
    if 'complete' in head:
        return 'bash'
    return 'unknown'


ROFF_ESC = re.compile(r'\\[-\\]')


def docs_opts(progdir):
    """Option names the docs regex finds over the program's man + help text (decompressed).

    Returns (raw, normalised): `raw` is OPT_RE on the decompressed bytes, exactly as
    build_eval_set.py applies it; `normalised` additionally turns the roff escape `\\-` back
    into `-`, without which man(7) pages that write `\\-\\-force` yield no long option at all.
    """
    raw, norm = set(), set()
    for sub in ('man', 'help'):
        base = os.path.join(progdir, sub)
        if not os.path.isdir(base):
            continue
        for r, _, fs in os.walk(base):
            for f in fs:
                p = os.path.join(r, f)
                if f.endswith(('.out', '.err')) or sub == 'man':
                    t = read_text(p)
                    if t:
                        raw.update(m.group(1) for m in OPT_RE.finditer(t))
                        t2 = ROFF_ESC.sub('-', t)
                        norm.update(m.group(1) for m in OPT_RE.finditer(t2))
    return raw, norm


def main():
    out = 'docs/2-research/data/program-surface/CENSUS-completions.json'
    if '--out' in sys.argv:
        out = sys.argv[sys.argv.index('--out') + 1]
    n_examples = 5
    if '--examples' in sys.argv:
        n_examples = int(sys.argv[sys.argv.index('--examples') + 1])

    per_family = {}
    per_program = {}
    examples = []
    extra_rank = []
    for fam_short in FAMS:
        famdir = None
        for d in sorted(os.listdir(ROOT)):
            if d.startswith(fam_short + '-arm64'):
                famdir = os.path.join(ROOT, d)
        famkey = os.path.basename(famdir)
        stats = collections.Counter()
        fam_prog = {}
        files_by_shell = collections.Counter()
        recs_by_shell = collections.Counter()
        unparsed_zsh_tokens = 0
        zsh_parsed_names = 0
        for prog in sorted(os.listdir(os.path.join(famdir, 'programs'))):
            pdir = os.path.join(famdir, 'programs', prog)
            cdir = os.path.join(pdir, 'completions')
            if not os.path.isdir(cdir):
                continue
            files = []
            for r, _, fs in os.walk(cdir):
                for f in fs:
                    files.append(os.path.join(r, f))
            if not files:
                continue
            stats['programs_with_completions'] += 1
            recs = []
            for f in sorted(files):
                txt = read_text(f)
                if not txt:
                    continue
                sh = shell_of(f, txt)
                files_by_shell[sh] += 1
                stats['files'] += 1
                if sh == 'zsh':
                    r = parse_zsh(txt)
                    # lexical ceiling for zsh: how many option-like tokens the file contains
                    toks = set(m.group(1) for m in OPT_RE.finditer(txt))
                    pnames = set(x['name'] for x in r)
                    unparsed_zsh_tokens += len(toks - pnames)
                    zsh_parsed_names += len(pnames)
                elif sh == 'fish':
                    r = parse_fish(txt)
                elif sh == 'bash':
                    r = parse_bash(txt)
                else:
                    r = []
                for x in r:
                    x['file'] = os.path.relpath(f, famdir)
                    x['family'] = famkey
                    x['program'] = prog
                recs_by_shell[sh] += len(r)
                recs.extend(r)
            # dedupe per program by (name)
            byname = {}
            for x in recs:
                k = x['name']
                if k not in byname:
                    byname[k] = {'name': k, 'desc': x['desc'], 'arity': x['arity'],
                                 'shell': x['shell'], 'spec': x['spec'], 'file': x['file']}
                else:
                    if byname[k]['desc'] is None and x['desc']:
                        byname[k]['desc'] = x['desc']
                    byname[k]['arity'] = max(byname[k]['arity'], x['arity'])
            names = set(byname)
            longs = set(n for n in names if n.startswith('--'))
            shorts = set(n for n in names if not n.startswith('--'))
            withdesc = set(n for n in names if byname[n]['desc'])
            witharity = set(n for n in names if byname[n]['arity'])
            docs_raw, docs = docs_opts(pdir)
            dlong = set(n for n in docs if n.startswith('--'))
            dshort = set(n for n in docs if not n.startswith('--'))
            extra = names - docs
            desc_only = withdesc - docs
            stats['option_names'] += len(names)
            stats['long_names'] += len(longs)
            stats['short_names'] += len(shorts)
            stats['names_with_desc'] += len(withdesc)
            stats['names_with_arity'] += len(witharity)
            stats['docs_regex_names_raw'] += len(docs_raw)
            stats['docs_regex_names'] += len(docs)
            stats['docs_long'] += len(dlong)
            stats['docs_short'] += len(dshort)
            stats['overlap_any_raw'] += len(names & docs_raw)
            stats['extra_names_raw'] += len(names - docs_raw)
            stats['overlap_any'] += len(names & docs)
            stats['overlap_long'] += len(longs & dlong)
            stats['overlap_short'] += len(shorts & dshort)
            stats['extra_names'] += len(extra)
            if not docs:
                stats['progs_zero_docs'] += 1
                stats['names_in_zero_doc_progs'] += len(names)
                stats['extra_in_zero_doc_progs'] += len(extra)
                stats['long_in_zero_doc_progs'] += len(longs)
            else:
                stats['progs_with_docs'] += 1
                stats['extra_when_documented'] += len(extra)
                stats['extra_long_when_documented'] += len([n for n in extra if n.startswith('--')])
                stats['names_when_documented'] += len(names)
            stats['extra_long'] += len([n for n in extra if n.startswith('--')])
            stats['desc_only_completions'] += len(desc_only)
            fam_prog[prog] = {
                'files': len(files), 'names': len(names), 'long': len(longs), 'short': len(shorts),
                'with_desc': len(withdesc), 'with_arity': len(witharity),
                'docs_names': len(docs), 'overlap': len(names & docs), 'extra': len(extra),
                'extra_long': len([n for n in extra if n.startswith('--')]),
                'desc_only': len(desc_only),
                'extra_list': sorted(n for n in extra if n.startswith('--'))[:25],
                'desc_only_list': sorted(desc_only)[:25],
                'shells': sorted(set(byname[n]['shell'] for n in names)),
            }
            if extra:
                extra_rank.append((len([n for n in extra if n.startswith('--')]), famkey, prog,
                                   sorted(n for n in extra if n.startswith('--'))[:12]))
            if len(examples) < n_examples * 3 and len(withdesc) >= 3 and len(shorts) >= 2:
                ex = {'family': famkey, 'program': prog, 'shells': fam_prog[prog]['shells'],
                      'records': [byname[n] for n in sorted(byname)[:4]]}
                examples.append(ex)
        per_family[famkey] = dict(stats)
        per_family[famkey].update({
            'files_by_shell': dict(files_by_shell), 'records_by_shell': dict(recs_by_shell),
            'zsh_names_parsed': zsh_parsed_names,
            'zsh_lexical_tokens_not_parsed': unparsed_zsh_tokens,
            '_progs': len(os.listdir(os.path.join(famdir, 'programs'))),
        })
        per_program[famkey] = fam_prog
        print(famkey, dict(stats))
    # family totals
    tot = collections.Counter()
    for f in per_family:
        for k, v in per_family[f].items():
            if isinstance(v, int):
                tot[k] += v
    extra_rank.sort(reverse=True)
    doc = {
        'meta': {
            'report': '2-R28 source-yield census, section 1 (completions)',
            'dataset': 'data/programs/<family>-arm64-2026-12-23',
            'regex': OPT_RE.pattern,
            'doc_text': 'per program: programs/<p>/man/** and programs/<p>/help/*.{out,err}, decompressed',
            'arity_zsh': "'='/'+'/'-' after the option name, or a ':' message/action part",
            'arity_fish': "'-r'/'--require-parameter'/'-x'/'--exclusive' on the complete line",
            'arity_bash': "trailing '=' in the token, membership of an [ARG]-style assignment block, "
                          "or a '--opt|-o)' case arm with a completion action (best effort; bash "
                          "completion scripts encode arity only implicitly)",
            'desc_zsh': "the [...] part of an _arguments spec",
            'desc_fish': "'-d' / '--description' literal (single-line, unexpanded)",
            'desc_bash': 'none extracted (bash-completion word lists carry no descriptions)',
        },
        'per_family': per_family,
        'totals': dict(tot),
        'per_program': per_program,
        'top_extra_long': [{'extra_long': a, 'family': f, 'program': p, 'sample': s}
                           for a, f, p, s in extra_rank[:15]],
        'examples': examples[:n_examples],
    }
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, 'w', encoding='utf-8') as f:
        json.dump(doc, f, indent=1, ensure_ascii=False)
    print('wrote', out)
    print('total', dict(tot))


if __name__ == '__main__':
    main()
