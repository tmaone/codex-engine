#!/usr/bin/env python3
"""R-PROG-5 probes (read-only, macOS 27.3.1 host).

Measures:
  1. Placeholder vocabulary in real --help output: how an option's kind is
     signalled by the <metavar> token, and how often each kind appears.
  2. Option-syntax features present in help text: --no- negation, [=] optional
     argument, = joined, ... repetition, comma-separated alternatives.
  3. mdoc SYNOPSIS idiom frequency on the host's own man1 pages (.Op Fl,
     .Fl x .Ar, .Ar ... , .Cm) -- the arity/kind encoding of mdoc.
  4. Subcommand-surface side counts for R-PROG-6 (git help -a, brew commands,
     docker --help, cargo --list, npm --help).

Writes PROG-r5-probes.json. No writes outside this directory; no network.
"""
import json, os, re, subprocess, glob, collections

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "PROG-r5-probes.json")

def run(cmd, timeout=20):
    try:
        p = subprocess.run(cmd, shell=True, capture_output=True, text=True,
                           timeout=timeout, stdin=subprocess.DEVNULL,
                           env={"PATH": "/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin", "LC_ALL": "C",
                               "HOME": os.environ.get("HOME", "/Users/mds")})
        return p.returncode, p.stdout, p.stderr
    except Exception as e:
        return None, "", f"{type(e).__name__}: {e}"

# --- 1+2: help text vocabulary ------------------------------------------------
HELP_CMDS = {
    "curl": "curl --help all",
    "git_commit": "git commit -h",
    "cargo_build": "cargo build --help",
    "docker_run": "docker run --help",
    "docker": "docker --help",
    "brew": "brew --help",
}

# A placeholder is the <...> token on an option line. Classify by the words in it.
KIND_RULES = [
    ("url",        r"url|uri|http|scheme"),
    ("file",       r"file|filename|file_name"),
    ("dir",        r"dir|directory|folder|path"),
    ("list",       r"list|,|\||multi"),
    ("enum",       r"mode|level|when|kind|type|method|format|policy|strategy|auto|always|never"),
    ("number",     r"num|count|size|n\b|retry|seconds|time|timeout|rate|limit"),
    ("device",     r"device|dev"),
    ("pattern",    r"glob|pattern|regex|expr"),
    ("identity",   r"id|name|ref|commit|branch|tag|image|label|key|user|host"),
    ("data",       r"data|string|text|body|content|value"),
]

def classify(ph):
    s = ph.lower()
    for kind, pat in KIND_RULES:
        if re.search(pat, s):
            return kind
    return "unclassified"

help_stats = {}
for name, cmd in HELP_CMDS.items():
    rc, out, err = run(cmd)
    text = out if out.strip() else err
    lines = text.splitlines()
    opt_lines = [l for l in lines if re.match(r"^\s{0,8}-{1,2}[A-Za-z0-9]", l)]
    placeholders, kinds = [], collections.Counter()
    for l in opt_lines:
        phs = re.findall(r"<([^<>]+)>", l)
        for ph in phs:
            placeholders.append(ph)
            kinds[classify(ph)] += 1
    joined = len(re.findall(r"--[A-Za-z0-9-]+=", text))
    go_types = collections.Counter(re.findall(r"\s(string|strings|list|map|uint16|uint8|int|duration|binary|float|int64|uint)\b", text))
    help_stats[name] = {
        "rc": rc, "lines": len(lines),
        "option_lines": len(opt_lines),
        "options_with_placeholder": sum(1 for l in opt_lines if "<" in l),
        "placeholders": len(placeholders),
        "placeholder_kinds": dict(kinds),
        "syntax": {
            "no_dash_prefix": len(re.findall(r"--no-", text)),
            "bracket_no": len(re.findall(r"--\[no-\]", text)),
            "equals_joined": joined,
            "optional_arg_equals_brackets": len(re.findall(r"\[=", text)),
            "ellipsis": len(re.findall(r"\.\.\.", text)),
            "pipe_alternatives": len(re.findall(r"\|", text)),
        },
        "sample_placeholders": placeholders[:40],
        "go_type_words": dict(go_types),
    }

# --- 3: mdoc SYNOPSIS idiom frequency on host man1 ----------------------------
MAN1 = sorted(glob.glob("/usr/share/man/man1/*.1"))
import random
random.seed(17)
sample = random.sample(MAN1, min(300, len(MAN1)))
mdoc = {"pages_sampled": len(sample), "pages_with_SYNOPSIS": 0, "pages_mdoc": 0,
        "Op_Fl": 0, "Fl_Ar": 0, "Op_Ar": 0, "Ar_ellipsis": 0, "Cm": 0, "Ns": 0,
        "Oo": 0, "pipe_alt_in_synopsis": 0, "pages_with_Fl": 0, "pages_with_Ar_ellipsis": 0}
for p in sample:
    try:
        txt = open(p, encoding="utf-8", errors="replace").read()
    except OSError:
        continue
    if ".Sh SYNOPSIS" in txt or ".Sh  SYNOPSIS" in txt:
        mdoc["pages_with_SYNOPSIS"] += 1
    else:
        continue
    if not txt.lstrip().startswith('.\\"'):  # crude; mdoc vs man(7) decided by .Op/.Fl presence
        pass
    # isolate SYNOPSIS block: until next .Sh
    m = re.search(r"\.Sh SYNOPSIS\n(.*?)(?=\n\.Sh |\Z)", txt, re.S)
    if not m:
        continue
    syn = m.group(1)
    if re.search(r"^\.(Op|Fl|Ar|Cm|Nm)\b", syn, re.M):
        mdoc["pages_mdoc"] += 1
    n = len(re.findall(r"\.Op\s+Fl\b", syn)); mdoc["Op_Fl"] += n
    n = len(re.findall(r"\.Fl\s+\S+\s+(Ns\s+)?\.?Ar\b", syn))
    # count .Fl followed by .Ar within the same logical line-run
    mdoc["Fl_Ar"] += len(re.findall(r"\.Fl\s+[A-Za-z0-9|]+\s+(?:Ns\s+)?Ar\b", syn))
    mdoc["Op_Ar"] += len(re.findall(r"\.Op\s+(?:Fl\s+\S+\s+)?\.?Ar\b", syn))
    mdoc["Op_Fl_Ar"] = mdoc.get("Op_Fl_Ar", 0) + len(re.findall(r"\.Op\s+Fl\s+[A-Za-z0-9|]+\s+Ns\s+Ar\b|\.Op\s+Fl\s+[A-Za-z0-9|]+\s+Ar\b", syn))
    mdoc["Ar_ellipsis"] += len(re.findall(r"\.Ar\s+[^\n]*\.\.\.", syn))
    mdoc["Cm"] += len(re.findall(r"\.Cm\b", syn))
    mdoc["Ns"] += len(re.findall(r"\.Ns\b", syn))
    mdoc["Oo"] += len(re.findall(r"\.Oo\b", syn))
    mdoc["pipe_alt_in_synopsis"] += len(re.findall(r"^\.[A-Za-z]+[^\n]*\|", syn, re.M))
    if re.search(r"^\.Fl\b", syn, re.M):
        mdoc["pages_with_Fl"] += 1
    if re.search(r"\.Ar[^\n]*\.\.\.", syn):
        mdoc["pages_with_Ar_ellipsis"] += 1

# --- 4: subcommand surface counts --------------------------------------------
def count_section(text, header, stop_headers):
    i = text.find(header)
    if i < 0:
        return 0
    rest = text[i + len(header):]
    for h in stop_headers:
        j = rest.find(h)
        if j >= 0:
            rest = rest[:j]
    return len(re.findall(r"^\s{1,4}[A-Za-z0-9][A-Za-z0-9_.-]*(\s|,)", rest, re.M))

rc, git_help, _ = run("git help -a")
git_sections = re.findall(r"^([A-Z][A-Za-z /]+Commands[^\n]*)$", git_help, re.M)
rc, brew_help, _ = run("brew help")
rc, docker_help, _ = run("docker --help")
rc, cargo_list, _ = run("cargo --list")
rc, npm_help, _ = run("npm --help")

def count_leading(text, indent_lo, indent_hi):
    return sum(1 for l in text.splitlines()
               if (lambda m: m and indent_lo <= len(m.group(1)) <= indent_hi)(re.match(r"^( *)([a-z0-9][a-z0-9_.-]*)\b", l)))

def npm_count(text):
    lines = text.splitlines()
    try:
        i = next(k for k, l in enumerate(lines) if l.startswith("All commands:"))
    except StopIteration:
        return 0
    names, started = [], False
    for l in lines[i + 1:]:
        if not l.strip():
            if started:
                break
            continue
        started = True
        names += [w for w in l.replace(",", " ").split() if w]
    return len(names)

sub = {
    "git_help_a_command_lines": len(re.findall(r"^   [a-z0-9][a-z0-9-]*\b", git_help, re.M)),
    "git_help_a_sections": git_sections,
    "brew_commands_lines": len([l for l in run("brew commands")[1].splitlines() if l and not l.startswith("==>")]),
    "brew_help_builtin_section": count_leading(brew_help, 0, 4),
    "docker_top_level": count_leading(docker_help, 2, 4),
    "docker_management_blocks": len(re.findall(r"^[A-Z][A-Za-z ]+Commands:", docker_help, re.M)),
    "cargo_list_lines": len([l for l in cargo_list.splitlines() if l.strip()]),
    "cargo_list_installed_block": cargo_list.find("Installed Commands"),
    "npm_all_commands": npm_count(npm_help),
}

json.dump({"help": help_stats, "mdoc": mdoc, "subcommands": sub,
           "note": "help probed with LC_ALL=C, stdin=/dev/null, 20s timeout; placeholder kind is by regex on the <metavar> token only"},
          open(OUT, "w"), indent=1)
print(json.dumps({"mdoc": mdoc, "subcommands": sub,
                  "help_summary": {k: {kk: vv for kk, vv in v.items() if kk in ("lines","option_lines","options_with_placeholder","placeholders","syntax")} for k, v in help_stats.items()}},
                 indent=1))
