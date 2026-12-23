#!/usr/bin/env python3
"""Deterministic option extraction (mandoc -T tree for man pages, regex for help).

Counts the option names a no-LLM parser can enumerate from the same corpus the
pilot fed to the model, so the model's output can be compared with a parser's.
"""
import json
import os
import re
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
CORPUS = os.path.join(HERE, "PROG-r7-pilot-corpus.json")

LONG = re.compile(r"(?<![\w-])--[A-Za-z][A-Za-z0-9][A-Za-z0-9-]*")


def man_opts(path):
    tree = subprocess.run(["mandoc", "-T", "tree", path], capture_output=True, text=True).stdout
    lines = tree.splitlines()
    names, sec, i, n = [], None, 0, len(lines)
    while i < n:
        ln = lines[i]
        m = re.match(r"^(\S+) \(head\)", ln.strip())
        if m and ln.startswith("  ") and ln.count(" ") <= 6 and "(head)" in ln:
            pass
        mm = re.search(r"\b(SYNOPSIS|DESCRIPTION|OPTIONS|OPTION|ENVIRONMENT|FILES)\b \(text\)", ln)
        if mm:
            sec = mm.group(1)
        if re.search(r"\bFl \(elem\)", ln):
            indent = len(ln) - len(ln.lstrip())
            j = i + 1
            vals = []
            while j < n:
                lj = lines[j]
                ind2 = len(lj) - len(lj.lstrip())
                if ind2 <= indent or "(elem)" in lj or "(block)" in lj:
                    break
                t = re.match(r"^\s*(.+?) \(text\)", lj)
                if t:
                    vals.append(t.group(1))
                j += 1
            for v in vals:
                v = v.strip()
                if v.startswith("-"):
                    names.append(v)
                elif v and len(v) > 1 and not v.startswith("="):
                    names.extend("-" + ch for ch in v if ch.isalnum() or ch in "?%")
            i = j
            continue
        i += 1
    return sorted(set(names))


def help_opts(path):
    txt = open(path).read()
    out = set(LONG.findall(txt))
    for m in re.finditer(r"(?<![\w-])(-[A-Za-z0-9?])\b", txt):
        out.add(m.group(1))
    return sorted(out)


rows = []
for c in json.load(open(CORPUS)):
    if c["kind"] == "man":
        opts = man_opts(f"/usr/share/man/man1/{c['name']}.1")
    else:
        opts = help_opts(c["doc"])
    rows.append({"name": c["name"], "kind": c["kind"], "det_options": len(opts),
                 "det_long": len([o for o in opts if o.startswith("--")]), "sample": opts[:8]})
    print(c["name"], rows[-1]["det_options"], rows[-1]["det_long"], opts[:6], flush=True)
json.dump(rows, open(os.path.join(HERE, "PROG-r7-detparse.json"), "w"), indent=1)
