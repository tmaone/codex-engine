#!/usr/bin/env python3
"""Extract subcommand candidates from a family's captured program help (spec 22 §4 step 4).

usage: extract_subcommands.py <snapshot-dir> [--family NAME]

Reads  <snap>/programs/<name>/help/<i>.{out,err}      (10 program-level help forms)
       <snap>/raw/meta/forms.txt                      (form index -> form name)
Writes <snap>/programs/<name>/sub_candidates.json     (one file per program with >=1 candidate)
       <snap>/subcommands/candidates.tsv              (name<TAB>sub<TAB>source  — probe input)
       <snap>/subcommands/stats.json                  (extraction counts)

The parser is deliberately tolerant (help text has no schema). Three sources:
  A. command lists under a heading (Commands:, Subcommands:, Most used commands:, Actions:, ...)
  B. comma-separated name runs (busybox "Currently defined functions: [, [[, acpid, ...")
  C. brace/angle alternations in a usage line (usage: prog {start|stop|status})
Candidates are filtered against a generic-word stop list and 'help' (which is a probed form).
"""
import json, os, re, sys

FORMS_DEFAULT = ['--help', '-h', '-help', '-?', '--usage', '-H', 'help', 'h', '?', 'usage']

# headings that introduce a command list
HEAD_RE = re.compile(
    r'^(?:[a-z0-9 ./_+()-]{0,40}?\b)?'
    r'(commands|subcommands|sub-commands|sub commands|actions|operations|applets|functions|modules|verbs)'
    r'(?:\s+(?:are|is|include|includes|supported|available|list|and\s+\w+))*\s*:?\s*$')
# a heading must be short and not a sentence
HEAD_STOP = {'see', 'the', 'use', 'for', 'run', 'type', 'these', 'with', 'and', 'to', 'of', 'in', 'is', 'are', 'below', 'following'}
NAME_RE = re.compile(r'^[A-Za-z][A-Za-z0-9:._+-]*$')
BRACE_RE = re.compile(r'\{(\s*[A-Za-z][A-Za-z0-9_:.+-]*(?:\s*[|,]\s*[A-Za-z][A-Za-z0-9_:.+-]*)+\s*)\}')
COMMA_RUN_RE = re.compile(r'^\s*([^,\s]+(?:\s*,\s*[^,\s]+){3,})\s*,?\s*$')
USAGE_WORD_RE = re.compile(r'^\s*usage\s*:', re.I)
ANSI_RE = re.compile(r'\x1b\[[0-9;]*[A-Za-z]')

# things that look like a token but are not subcommands
STOP = set('''
help usage options option command commands subcommand subcommands cmd cmds args arg argument arguments
name names file files url path dir directory desc description about examples example see also note
notes default none all text string value values input output item items key keys more other syntax
summary flags flag program prog progname tool tools util utils exit state type mode level format
shell script code source target dest destination end this that which what when
where how why yes no true false error warning verbose quiet line
the and are as unless from into not but you your can may will has have been being these those
then than while such each per via if it is in on or of to by at an be so out off over any some
there their them they we our its his her she he 
'''.split())

# words that are placeholders in usage lines, never real subcommands
PLACEHOLDER = STOP | set('''
<command> <subcommand> <cmd> <action> <args> <arg> <options> <name> <file> <url> <service> <unit> <pattern>
[command] [options] [args] [file] [args...] ...
'''.split())


def clean(text):
    text = ANSI_RE.sub('', text)
    return text.replace('\r\n', '\n').replace('\r', '\n')


def accept(name, extra_stop=()):
    if not name or name.lower() in STOP or name in extra_stop:
        return False
    if name.endswith('.'):          # sentence fragment, not a command name
        return False
    if name.lower() in ('help', 'usage', 'options'):
        return False
    if not (2 <= len(name) <= 40):
        return False
    if name.isupper():   # COMMAND / OPTIONS: placeholders in usage lines
        return False
    if not NAME_RE.match(name):
        return False
    if name.startswith('-'):
        return False
    return True


def is_heading(stripped):
    low = stripped.lower().strip().rstrip(':')
    if not low or len(low) > 60:
        return False
    if low.startswith('-') or low.startswith('*'):
        return False
    if not HEAD_RE.match(low):
        return False
    if re.search(r'\b(see|run|type|below|following|these|use|for more|with the)\b', low):
        return False
    if len(re.findall(r'[a-z]+', low)) > 5:
        return False
    return True


def parse_list_after(lines, i, source_tag):
    """Collect '  name   description' rows following heading line i."""
    out = []
    blanks = 0
    j = i + 1
    while j < len(lines):
        raw = lines[j]
        s = raw.strip()
        if not s:
            if out:
                break
            blanks += 1
            if blanks >= 2:
                break
            j += 1
            continue
        if not raw[:1].isspace():
            break
        if COMMA_RUN_RE.match(raw):
            # busybox-style "Currently defined functions:" run of comma-separated names
            for x in COMMA_RUN_RE.match(raw).group(1).split(','):
                x = x.strip()
                if accept(x):
                    out.append((x, '%s+comma' % source_tag))
            j += 1
            continue
        if s.startswith('-') or s.startswith('*') or s.startswith('['):
            break
        tok = s.split(None, 1)[0]
        rest = s[len(tok):]
        # "{a,b}" or "<a|b>" style name column
        if tok[:1] in '{<[':
            items = [x.strip() for x in re.split(r'[|,]', tok.strip('{}<>[]'))]
            items = [x for x in items if accept(x)]
            if len(items) >= 1:
                out.extend((x, source_tag) for x in items)
                j += 1
                continue
            break
        if tok.endswith(','):
            tok = tok.rstrip(',')
        rowlike = (rest.strip() == '' or bool(re.search(r'\s\s', rest))
                   or rest.strip().startswith('- ') or rest.lstrip()[:1] in '[<')
        if NAME_RE.match(tok) and rowlike and len(tok) <= 40:
            # a table row: accept the name, or skip it silently if it is a stop word
            # ('help'/'version' rows must not terminate the list)
            if accept(tok):
                out.append((tok, source_tag))
            j += 1
            continue
        # continuation of a description, or an option line -> list ended
        break
    return out


def extract(text, form_name):
    """Return [(candidate, source)] for one help text."""
    lines = clean(text).split('\n')
    found = []
    n = len(lines)
    # ---- A. headings ----
    for i, line in enumerate(lines):
        s = line.strip()
        if not s:
            continue
        if is_heading(s):
            found.extend(parse_list_after(lines, i, 'heading[%s]/form:%s' % (s[:40], form_name)))
    # ---- B. (comma runs are handled inside parse_list_after, only under a heading) ----
    # ---- C. usage-line alternations ----
    for line in lines:
        if USAGE_WORD_RE.match(line) or re.match(r'^\s*usage\b', line, re.I):
            for m in BRACE_RE.finditer(line):
                items = [x.strip() for x in re.split(r'[|,]', m.group(1))]
                for x in items:
                    if accept(x):
                        found.append((x, 'usage-brace/form:%s' % form_name))
        # "Usage: prog <cmd> ..." is not a list; skip placeholders
    return found


def main():
    snap = sys.argv[1].rstrip('/')
    progs = os.path.join(snap, 'programs')
    out_dir = os.path.join(snap, 'subcommands')
    os.makedirs(out_dir, exist_ok=True)
    forms_path = os.path.join(snap, 'raw', 'meta', 'forms.txt')
    if os.path.exists(forms_path):
        forms = [l.rstrip('\n') for l in open(forms_path)]
    else:
        forms = FORMS_DEFAULT

    stats = {'programs_scanned': 0, 'programs_with_help': 0, 'programs_with_candidates': 0,
             'candidates_total': 0, 'by_source': {}}
    tsv = open(os.path.join(out_dir, 'candidates.tsv'), 'w')
    names = sorted(os.listdir(progs))
    for name in names:
        hdir = os.path.join(progs, name, 'help')
        if not os.path.isdir(hdir):
            continue
        stats['programs_scanned'] += 1
        stats['programs_with_help'] += 1
        cands = {}          # candidate -> first source
        forms_present = 0
        for idx in range(1, len(forms) + 1):
            form = forms[idx - 1]
            texts = []
            for ext in ('out', 'err'):
                p = os.path.join(hdir, '%d.%s' % (idx, ext))
                if os.path.exists(p):
                    try:
                        raw = open(p, 'rb').read(262144)
                    except OSError:
                        continue
                    if raw.strip():
                        texts.append(raw.decode('utf-8', 'replace'))
            if not texts:
                continue
            forms_present += 1
            for t in texts:
                for tok, src in extract(t, form):
                    if tok not in cands:
                        cands[tok] = src
        # 'help' is already a captured top-level form; never a subcommand candidate
        cands.pop('help', None)
        if not cands:
            continue
        stats['programs_with_candidates'] += 1
        for src in cands.values():
            kind = src.split('[')[0].split('/')[0]
            stats['by_source'][kind] = stats['by_source'].get(kind, 0) + 1
        stats['candidates_total'] += len(cands)
        rec = {'program': name, 'forms_present': forms_present,
               'candidates': [{'name': k, 'source': v, 'depth': 1} for k, v in sorted(cands.items())]}
        with open(os.path.join(progs, name, 'sub_candidates.json'), 'w', encoding='utf-8') as f:
            json.dump(rec, f, indent=1, ensure_ascii=False)
        for k, v in sorted(cands.items()):
            tsv.write('%s\t%s\t%s\n' % (name, k, v))
    tsv.close()
    with open(os.path.join(out_dir, 'stats.json'), 'w', encoding='utf-8') as f:
        json.dump(stats, f, indent=1)
    print(json.dumps(stats, indent=1))


if __name__ == '__main__':
    main()
