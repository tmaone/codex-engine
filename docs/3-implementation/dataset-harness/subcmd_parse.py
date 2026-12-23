#!/usr/bin/env python3
"""Extract subcommand candidates from a help text — tolerant multi-strategy parser."""
import re

ANSI = re.compile(r'\x1b\[[0-9;?]*[A-Za-z]|\x1b\][^\x07]*\x07')
HEAD_WORD = re.compile(r'(?i)\b(sub-?commands?|commands?|actions?|operations?|verbs?)\b')
HEAD_NEG = re.compile(r'(?i)\b(sample|example|examples|option|options|ignored|occurs|'
                      r'command-line|following command\b|run the following|doesn\'t exist|'
                      r'to create|copy them|for more|see also|abbreviat|may be preceded|'
                      r'individual command-arg|command summary|command format)\b')
STOP = set("""
help version usage options option commands command subcommands subcommand args arguments
argument example examples note notes see also alias aliases flags global common environment exit
status copyright authors more info manual all none default and or the if use synopsis description
name overview available summary remarks diagnostics files bugs history reporting author
file files input output directory pattern string value values number count type format
where when which that this from with into onto then than will shall must should can may
one two three four five is are was were be been being do does did done not no yes
prints print printsf runs run running uses using writes read reads gets get sets set
specify specifies indicated required optional possible valid current given new old
disabled enabled true false null none all any both each every other another same
""".split())
UPPER_PLACEHOLDER = {'COMMAND', 'COMMANDS', 'SUBCOMMAND', 'SUBCOMMANDS', 'ACTION', 'ACTIONS',
                     'ARG', 'ARGS', 'OPTION', 'OPTIONS', 'USAGE', 'FILE', 'FILES', 'NAME', 'NAMES',
                     'DIR', 'PATH', 'URL', 'URI', 'ID', 'KEY', 'VALUE', 'PATTERN', 'TARGET', 'MODE'}


def clean_text(b):
    if isinstance(b, bytes):
        b = b.decode('utf-8', 'replace')
    s = ANSI.sub('', b)
    return s.replace('\r\n', '\n').replace('\r', '\n')


def usable(n, progname, single_ok=False):
    if not n:
        return False
    n = n.strip().rstrip(':,')
    if not n or n.endswith('.') or '..' in n:
        return False
    if len(n) == 1 and not single_ok:
        return False
    if len(n) > 40 or n.startswith('-') or '/' in n:
        return False
    if n.lower() in STOP or n in STOP:
        return False
    if n.upper() in UPPER_PLACEHOLDER:
        return False
    if n.lower() in ('help', 'version', 'usage', 'h', '?'):
        return False
    if n == progname:
        return False
    if not re.match(r'^[A-Za-z][A-Za-z0-9:_+.@-]*$', n):
        return False
    if re.search(r'\.(txt|conf|json|log|plist|md|gz|1|8)$', n):
        return False
    if n.isupper() and len(n) > 3:
        return False
    if len(n) == 1 and not n.isalpha():
        return False
    return True


def is_heading(line):
    st = line.strip()
    if not st or len(st) > 80:
        return False
    if not HEAD_WORD.search(st):
        return False
    s3 = re.sub(r'\s*\(.*\)\s*:?\s*$', '', st).strip()
    if HEAD_NEG.search(s3):
        return False
    low = s3.lower()
    if 'options:' in low or 'option:' in low:
        return False
    if st.endswith(':'):
        return True
    s2 = st.rstrip(':').strip()
    if st.isupper() and len(s2) <= 30:
        return True
    if re.match(r'(?i)^(available|supported|valid|sub-?commands?|commands?|actions?|verbs?)\b', s2) \
            and len(s2) <= 40 and ' ' not in s2:
        return True
    # "Standard commands", "Cipher commands", "Message Digest commands (see ...)" (openssl style)
    s3 = re.sub(r'\s*\(.*\)\s*$', '', s2).strip()
    if re.match(r'(?i)^[a-z][a-z /-]{0,40}\bcommands?$', s3) and len(s3) <= 50:
        return True
    return False


def parse_cmd_line(line, heading_indent):
    """Return (name, aliases, desc) or None.  line must be more indented than heading."""
    if not line.strip():
        return None
    indent = len(line) - len(line.lstrip(' \t'))
    if heading_indent is not None and indent <= heading_indent:
        return None
    body = line.strip()
    body = re.sub(r'^[-*]\s+', '', body)
    m = re.match(r'^([A-Za-z][A-Za-z0-9:_+.@-]{0,39})(.*)$', body)
    if not m:
        return None
    name, rest = m.group(1), m.group(2)
    if not rest:
        return name, [], ''
    # separator required between name and what follows: 2+ spaces, tab, ' - ', ' = ', ': '
    sep = re.match(r'^(\s{2,}|\s*\t\s*|\s+[-=:]\s+|\s*:\s+|\s*)', rest)
    gap = sep.group(1) if sep else ''
    after = rest[len(gap):]
    if not gap:
        return None
    if gap == ' ' and not after.startswith(('<', '[', '{', '#', '(', '-')):
        # single space then something: accept only when a description separator appears later
        if not re.search(r'(\s{2,}|\t| - | = | # )', rest):
            return None
        after = rest.strip()
    if not after:
        return name, [], ''
    if after.startswith('-') and not re.search(r'(\s{2,}|\t| - | # )', rest):
        return None           # an option line, not a command
    # aliases: "name, alias" or "name|alias"
    desc = after
    aliases = []
    am = re.match(r'^([,|/]\s*[A-Za-z][A-Za-z0-9:_+.@-]{0,39})', after)
    if am:
        aliases = [a for a in re.findall(r'[A-Za-z][A-Za-z0-9:_+.@-]*', am.group(1))]
        desc = after[len(am.group(1)):].strip()
    return name, aliases, desc


def extract_candidates(text, progname, use_usage=True, path=None):
    lines = clean_text(text).split('\n')
    path = list(path or [])
    cands = []
    ev = []

    def add(nm, how, heading, desc, ln, single_ok=False):
        nm = (nm or '').strip().rstrip(':,')
        if not usable(nm, progname, single_ok):
            return
        if any(c == nm for c in cands):
            return
        cands.append(nm)
        ev.append({'name': nm, 'strategy': how, 'heading': heading[:80], 'desc': desc[:120],
                   'line': ln + 1})

    # ---- A: heading blocks
    def col_tokens(l):
        """A pure multi-column name line, e.g. openssl's `asn1parse   ca   ciphers`."""
        body = l.strip()
        if not body or re.search(r'[^\x20-\x7e]', body):
            return None
        parts = [p for p in re.split(r'[ \t]{2,}', body) if p]
        if len(parts) < 2:
            return None
        for p in parts:
            if not re.match(r'^[A-Za-z][A-Za-z0-9:_.-]{0,39}$', p):
                return None
            if not usable(p, progname, single_ok=True):
                return None
        return parts

    i = 0
    while i < len(lines):
        line = lines[i]
        if is_heading(line):
            hid = len(line) - len(line.lstrip(' \t'))
            j = i + 1
            blanks = 0
            found_any = False
            colrun = []
            def flush_cols():
                pos = len(colrun)
                toks = [t for row in colrun for t in row]
                if pos >= 1 and len(toks) >= 3:
                    for row_idx, row in enumerate(colrun):
                        for t in row:
                            add(t, 'columns', line.strip(), '', j - len(colrun) - 1 + row_idx,
                                single_ok=True)
                    return True
                return False
            while j < len(lines):
                l = lines[j]
                if not l.strip():
                    blanks += 1
                    if blanks > 2:
                        break
                    j += 1
                    continue
                if is_heading(l):
                    break
                ind = len(l) - len(l.lstrip(' \t'))
                if ind == 0 and hid == 0:
                    # openssl-style column lists start at column 0 under a column-0 heading
                    ct0 = col_tokens(l)
                    if ct0:
                        colrun.append(ct0)
                        blanks = 0
                        j += 1
                        continue
                    break
                if ind < hid:
                    break
                p = parse_cmd_line(l, hid)
                blanks = 0
                if p:
                    if flush_cols():
                        found_any = True
                    colrun = []
                    name, aliases, desc = p
                    # single-letter commands are allowed when a description is present
                    ok_single = bool(desc) and name.islower()
                    add(name, 'heading', line.strip(), desc, j, single_ok=ok_single)
                    for a in aliases:
                        add(a, 'heading-alias', line.strip(), desc, j, single_ok=ok_single)
                    found_any = True
                else:
                    ct = col_tokens(l)
                    if ct:
                        colrun.append(ct)
                    else:
                        if flush_cols():
                            found_any = True
                        colrun = []
                j += 1
            if flush_cols():
                found_any = True
            if found_any:
                i = j
                continue
        i += 1

    # ---- B: usage enumeration  `[usage:] prog <word> ...`
    if use_usage:
        prog_esc = re.escape(progname)
        pat = re.compile(r'^(?:[ \t]*)(?:[Uu]sage\s*:\s*)?(?:[^\s]*/)?' + prog_esc +
                         r'[ \t]+([A-Za-z][A-Za-z0-9:_-]{0,39})(?=$|[\s)\]])')
        found = []
        for idx, l in enumerate(lines):
            m = pat.match(l)
            if not m:
                continue
            w = m.group(1)
            restline = l.strip()
            marker = any(x in restline for x in ('usage', 'Usage', '[', '{', '<', '(', '|'))
            ends = restline.endswith(w)
            if not (marker or ends):
                continue
            if not usable(w, progname):
                continue
            found.append((w, idx, restline))
        uniq = {w for w, _, _ in found}
        if len(uniq) >= 2:
            for w, idx, restline in found:
                heading = 'usage-line'
                add(w, 'usage', heading, restline[:120], idx)

    # ---- C: brace list  `usage: prog {a,b,c}`
    for idx, l in enumerate(lines):
        m = re.search(r'\b' + re.escape(progname) + r'\s+(?:\S+\s+)*?\{([A-Za-z][A-Za-z0-9,_|-]{2,})\}', l)
        if m:
            for w in re.split(r'[,|]', m.group(1)):
                add(w.strip(), 'brace', 'usage-brace', l.strip()[:120], idx)

    # ---- E: pipe list   `Usage: prog a|b|c [options]`  (sfltool)
    for idx, l in enumerate(lines):
        m = re.search(r'\b' + re.escape(progname) + r'\s+'
                      r'([A-Za-z][A-Za-z0-9._-]*(?:\|[A-Za-z][A-Za-z0-9._-]*)+)\b', l)
        if m:
            for w in m.group(1).split('|'):
                add(w, 'pipe', 'usage-pipe', l.strip()[:120], idx)

    # ---- F: bullet list   `  · prog [path...] <name> - description`  (nix multi-call CLI docs)
    bullets = []
    prefix = re.escape(progname) + ''.join(r'\s+' + re.escape(t) for t in path)
    for idx, l in enumerate(lines):
        m = re.match(r'^\s*[\u00b7\u2022*\u2023]\s+' + prefix +
                     r'\s+([A-Za-z][A-Za-z0-9:_-]{0,39})\s+[-\u2013\u2014]\s+', l)
        if m:
            bullets.append((m.group(1), idx, l.strip()))
    if len({b[0] for b in bullets}) >= 2:
        for w, idx, restline in bullets:
            add(w, 'bullet', 'bullet-list', restline[:120], idx)
    return cands, ev
