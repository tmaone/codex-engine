#!/usr/bin/env python3
"""Help-capture reader for the graph prototype (F1).

The dataset keeps up to ten captured help forms per program (help/<n>.{out,err,rc});
the probe order is fixed by the harness: 1 --help, 2 -h, 3 -help, 4 -?, 5 --usage,
6 -H, 7 help, 8 h, 9 ?, 10 usage (72 10).  Shape matters more than the flag, so a
capture is accepted as help only when it carries option-shaped lines or a usage line.

Three option-table shapes occur in the corpus:
  * busybox tab table:  "\\t-o FILE\\tOutput to FILE"
  * aligned columns:    "  -a, --all            show all"
  * clap / uutils block: "      --sort <sort>" then an indented description line
Parsing returns option records {forms, arg, optional, desc, line}.
"""
from __future__ import annotations

import glob
import os
import re

HELP_FORMS = ["--help", "-h", "-help", "-?", "--usage", "-H", "help", "h", "?", "usage"]

OPT_LONG = re.compile(r"^(--[A-Za-z][-A-Za-z0-9_]*)(.*)$")
OPT_SHORT = re.compile(r"^(-[A-Za-z0-9])(.*)$")
ARG_TOKEN = re.compile(r"^(?:<[^>]+>|\[[^\]]+\]|[A-Z][A-Z0-9_|.<>\[\]-]*)$")


def _arg_spec(rest: str) -> dict | None:
    """Parse what follows an option name in a help header: '', '=FILE', ' <FILE>', '[=X]'."""
    rest = rest.strip()
    if not rest:
        return None
    m = re.match(r"^(\[?=)\s*(.+?)(\]?)(\.\.\.)?$", rest)
    if m:
        val = m.group(2).strip("<>[]")
        return {"attachment": "optional" if m.group(1).startswith("[") or m.group(3) else "attached",
                "value": val, "optional": bool(m.group(1).startswith("[") or m.group(3))}
    m = re.match(r"^(?:<([^>]+)>|\[([^\]]+)\]|(\S+))$", rest)
    if m:
        val = m.group(1) or m.group(2) or m.group(3)
        return {"attachment": "optional" if m.group(2) else "separate",
                "value": val, "optional": bool(m.group(2))}
    return None


def parse_header(header: str) -> dict | None:
    """Split an option header (e.g. '-o, --output <FILENAME>' or '-c, --check[=<check>...]')
    into forms and an optional value spec."""
    header = header.strip().rstrip(",").strip()
    if not header.startswith("-"):
        return None
    toks = header.replace(",", " ").split()
    forms = []
    arg = None
    i = 0
    while i < len(toks):
        t = toks[i]
        if t.startswith("--") and len(t) > 2:
            m = OPT_LONG.match(t)
            if not m:
                i += 1
                continue
            name, rest = m.group(1), m.group(2)
            spec = _arg_spec(rest)
            if spec is None and i + 1 < len(toks) and ARG_TOKEN.match(toks[i + 1].rstrip(".,")):
                spec = _arg_spec(toks[i + 1])
                if spec:
                    i += 1
            forms.append({"form": name, "style": "long",
                          "attachment": spec["attachment"] if spec else "none"})
            if spec and arg is None:
                arg = spec
            i += 1
            continue
        # single-dash long forms (groff -asc-height, find -daystart, X -rv, java -classpath)
        if not t.startswith("--") and len(t) > 2 and re.match(r"^-[A-Za-z][-A-Za-z0-9_]*", t):
            m = re.match(r"^(-[A-Za-z][-A-Za-z0-9_]*)(.*)$", t)
            if m:
                name, rest = m.group(1), m.group(2)
                spec = _arg_spec(rest)
                if spec is None and i + 1 < len(toks) and ARG_TOKEN.match(toks[i + 1].rstrip(".,")):
                    spec = _arg_spec(toks[i + 1])
                    if spec:
                        i += 1
                forms.append({"form": name, "style": "long",
                              "attachment": spec["attachment"] if spec else "none"})
                if spec and arg is None:
                    arg = spec
                i += 1
                continue
        if OPT_SHORT.match(t) and not t.startswith("--") and len(t) == 2:
            spec = None
            if i + 1 < len(toks) and ARG_TOKEN.match(toks[i + 1].rstrip(".,")):
                spec = _arg_spec(toks[i + 1])
                if spec:
                    i += 1
            forms.append({"form": t, "style": "short",
                          "attachment": spec["attachment"] if spec else "none"})
            if spec and arg is None:
                arg = spec
            i += 1
            continue
        # stray argument token after a flag: bind it to the last form
        if forms and arg is None:
            spec = _arg_spec(t)
            if spec:
                arg = spec
                forms[-1]["attachment"] = spec["attachment"]
        i += 1
    if not forms:
        return None
    return {"forms": forms, "arg": arg}


def _enum_from_desc(desc: str) -> list[str] | None:
    m = re.search(r"possible values?:\s*([^\]]+?)(?:\]|\.$|$)", desc)
    if m:
        vals = [v.strip(" .[]") for v in m.group(1).split(",")]
        vals = [v for v in vals if v]
        if len(vals) >= 2:
            return vals
    return None


def parse_help_text(text: str) -> dict:
    """Parse one help capture. Returns {options, usage, prose, tagline, n_option_lines}."""
    lines = text.splitlines()
    options = []
    usage = []
    prose = []
    tagline = ""
    i = 0
    n = len(lines)
    while i < n:
        line = lines[i].rstrip()
        s = line.strip()
        if not s:
            i += 1
            continue
        low = s.lower()
        if low.startswith("usage:") or low.startswith("usage :"):
            usage.append(s)
            # the one-line tagline of a busybox-style help sits right after the usage block
            j = i + 1
            while j < n and j <= i + 3 and not tagline:
                cand = lines[j].strip()
                if cand and not cand.startswith("-") and not cand.startswith("BusyBox") \
                        and not cand.endswith(":") and not cand.startswith("[") and len(cand) > 3:
                    tagline = cand
                    break
                j += 1
            i += 1
            continue
        # busybox tab table
        m = re.match(r"^\t(-[A-Za-z0-9])(?:\s+([A-Za-z][-\w\[\].,]*))?\t+(.*)$", line)
        if m:
            spec = None
            if m.group(2):
                spec = _arg_spec(m.group(2))
            options.append({"forms": [{"form": m.group(1), "style": "short",
                                       "attachment": spec["attachment"] if spec else "none"}],
                            "arg": spec, "desc": m.group(3).strip(), "line": i + 1})
            i += 1
            continue
        if s.startswith("-") and not s.startswith("---"):
            header = desc = None
            if re.match(r"^-\s", s) or re.match(r"^-\S*\s+-\S", s) and False:
                pass
            m = re.match(r"^(\s*)(\S.*?)(?:\s{2,}|\t+)(\S.*)$", line)
            if m and m.group(2).startswith("-"):
                header, desc = m.group(2), m.group(3)
                lineno = i + 1
            elif re.match(r"^(?:-[A-Za-z0-9](?:,\s*)?)?--[A-Za-z][\w-]*(?:[= ][^\s]+|\[=[^\]]+\])?\s*$", s) or \
                    re.match(r"^-[A-Za-z0-9](?:, --[\w-]+)?(?:\s+[A-Za-z][\w<>\[\].-]*)?\s*$", s):
                header, desc, lineno = s, "", i + 1
                j = i + 1
                while j < n and lines[j].strip() == "":
                    j += 1
                if j < n and not lines[j].lstrip().startswith("-") and \
                        len(lines[j]) - len(lines[j].lstrip()) > len(line) - len(line.lstrip()):
                    desc = lines[j].strip()
                    i = j
            if header:
                rec = parse_header(header)
                if rec:
                    rec["desc"] = re.sub(r"\s+", " ", desc).strip()
                    rec["line"] = lineno
                    options.append(rec)
        elif not usage and not options:
            prose.append(s)
        i += 1
    # dedupe by first form, merge descriptions
    by_form = {}
    merged = []
    for o in options:
        key = None
        long = [f["form"] for f in o["forms"] if f["style"] == "long"]
        key = long[0] if long else o["forms"][0]["form"]
        if key in by_form:
            prev = by_form[key]
            if not prev["desc"] and o["desc"]:
                prev["desc"] = o["desc"]
            for f in o["forms"]:
                if f["form"] not in {x["form"] for x in prev["forms"]}:
                    prev["forms"].append(f)
            continue
        by_form[key] = o
        merged.append(o)
    # table-form header lines (SYNOPSIS style) may have been counted; drop pure-bundle rows
    noise = sum(1 for l in lines if re.search(r"unrecognized option|invalid option|Try '.*--help'|unknown option|^error:", l))
    return {"options": merged, "usage": usage, "prose": prose, "tagline": tagline,
            "n_option_lines": len(merged), "noise": noise}


def load_help(prog_dir: str) -> dict | None:
    """Pick the best help capture of one program. Returns the parse plus argv/rc/path."""
    best = None
    for n in range(1, len(HELP_FORMS) + 1):
        for ext in ("out", "err"):
            p = os.path.join(prog_dir, "help", f"{n}.{ext}")
            if not os.path.isfile(p):
                continue
            try:
                text = open(p, "rb").read().decode("utf-8", "replace")
            except Exception:
                continue
            if len(text.strip()) < 20:
                continue
            parsed = parse_help_text(text)
            score = (len(parsed["options"]), -parsed.get("noise", 0), 1 if parsed["usage"] else 0, len(text))
            rec = dict(parsed, argv=HELP_FORMS[n - 1], rc=_rc(prog_dir, n), path=p,
                       rel=f"programs/{os.path.basename(prog_dir)}/help/{n}.{ext}",
                       text_len=len(text), score=score)
            if best is None or rec["score"] > best["score"]:
                best = rec
    if best and (best["options"] or best["usage"] or best["prose"]):
        return best
    return best


def _rc(prog_dir: str, n: int):
    p = os.path.join(prog_dir, "help", f"{n}.rc")
    if os.path.isfile(p):
        try:
            return int(open(p).read().strip())
        except Exception:
            return None
    return None
