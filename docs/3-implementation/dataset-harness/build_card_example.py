#!/usr/bin/env python3
"""Build one worked ProgramCard example from the frozen macOS dataset.

Program: sort (macOS 27.3 arm64 snapshot, 2026-12-23).
Stages exercised: 0 (meta), 1 (doc bundle), 2 (deterministic parsers: mdoc roff
option blocks, SYNOPSIS, NAME, SEE ALSO, ENVIRONMENT, FILES, EXIT STATUS, zsh
completion specs, whatis), 4 (merge: man + completion, disagreements recorded),
5 (validation gates).  No model pass is run: description_synth is a placeholder
with method "pending" (protocol 23, hook D-description).

Output: docs/3-implementation/schemas/examples/macos-27.3-sort.card.json
Usage:  python3 docs/3-implementation/dataset-harness/build_card_example.py
"""
from __future__ import annotations

import hashlib
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
FAMILY = "macos-27.3-arm64"
SNAPSHOT = "macos-27.3-arm64-2026-12-23"
SNAP = ROOT / "data" / "programs" / SNAPSHOT
PROG = SNAP / "programs" / "sort"
OUT = ROOT / "docs" / "3-implementation" / "schemas" / "examples" / "macos-27.3-sort.card.json"
TODAY = "2026-12-24"

MAN = PROG / "man" / "man1" / "sort.1"
COMP = PROG / "completions" / "functions" / "_sort"
HELP1 = PROG / "help" / "1.out"
WHATIS = SNAP / "os" / "man-index" / "whatis"
META = PROG / "meta.json"

man_bytes = MAN.read_bytes()
man_sha = hashlib.sha256(man_bytes).hexdigest()
lines = man_bytes.decode("utf-8", errors="replace").splitlines()

comp_bytes = COMP.read_bytes()
comp_sha = hashlib.sha256(comp_bytes).hexdigest()
comp_text = comp_bytes.decode("utf-8", errors="replace")
comp_lines = comp_text.splitlines()

help_sha = hashlib.sha256(HELP1.read_bytes()).hexdigest()
whatis_bytes = WHATIS.read_bytes()
whatis_sha = hashlib.sha256(whatis_bytes).hexdigest()
whatis_lines = whatis_bytes.decode("utf-8", errors="replace").splitlines()
whatis_line_no = next(i + 1 for i, l in enumerate(whatis_lines) if l.startswith("sort(1)"))
meta_bytes = META.read_bytes()
meta_sha = hashlib.sha256(meta_bytes).hexdigest()
meta = json.loads(meta_bytes)


def sha_of(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


# ---------------------------------------------------------------- provenance
def src(kind, file, sha, start, end, unit="line", quote=None):
    d = {"kind": kind, "file": file, "sha256": sha, "span": [start, end], "span_unit": unit}
    if kind == "completions":
        d["variant"] = "gnu"  # macOS zsh completions are upstream GNU/unix coverage (2-R28 §3)
    if quote:
        d["quote"] = quote
    return d


def prov(method, sources, confidence="high", review="auto-accepted", model=None,
         prompt_id=None, note=None):
    d = {
        "method": method,
        "sources": sources,
        "model": model,
        "prompt_id": prompt_id,
        "schema_version": "1.0",
        "confidence": confidence,
        "review": {"status": review, "by": "build_card_example.py", "at": TODAY},
    }
    if note:
        d["review"]["note"] = note
    return d


def env(value, provenance):
    return {"value": value, "provenance": provenance}


MAN_FILE = f"programs/sort/man/man1/sort.1"
COMP_FILE = "programs/sort/completions/functions/_sort"
HELP_FILE = "programs/sort/help/1.out"
WHATIS_FILE = "os/man-index/whatis"
META_FILE = "programs/sort/meta.json"
MAN_SPAN = src("man", MAN_FILE, man_sha, 1, len(lines))


# ---------------------------------------------------------------- roff -> text
MACROS_ARG = {"Ar", "Ev", "Cm", "Pa", "Em", "Sy", "No", "Li", "Va", "Mt", "An", "Ft", "Vt"}


def unescape(s: str) -> str:
    s = s.replace("\\\\", "\\")
    s = s.replace("\\-", "-").replace("\\&", "").replace("\\'", "'")
    s = s.replace("\\(pl", "+").replace("\\(em", "—").replace("\\(en", "–")
    s = re.sub(r"\\f(?:\[[^\]]*\]|\(..|.)", "", s)
    s = s.replace("\x01", "-")
    return s


def render_tokens(tokens):
    """Render an mdoc token list to plain text (subset used by sort.1)."""
    out = []
    i = 0
    while i < len(tokens):
        t = tokens[i]
        if t == "Fl":
            if i + 1 < len(tokens) and tokens[i + 1] == "Fl":
                if i + 2 < len(tokens):
                    out.append("--" + tokens[i + 2])
                    i += 3
                else:
                    out.append("--")
                    i += 2
            elif i + 1 < len(tokens):
                out.append("-" + tokens[i + 1])
                i += 2
            else:
                out.append("-")
                i += 1
            continue
        if t in MACROS_ARG:
            if i + 1 < len(tokens):
                out.append(unescape(tokens[i + 1]))
                i += 2
            else:
                i += 1
            continue
        if t == "Nm":
            out.append("sort")
            i += 1
            continue
        if t == "Xr":
            if i + 2 < len(tokens):
                out.append(f"{tokens[i + 1]}({tokens[i + 2]})")
                i += 3
            else:
                i += 1
            continue
        if t == "Ns":
            i += 1
            continue
        if t in ("Op", "Ql", "Dq", "Sq"):
            if i + 1 < len(tokens):
                inner = render_tokens(tokens[i + 1:])
                if t == "Op":
                    out.append(f"[{inner}]")
                elif t == "Ql":
                    out.append(f"'{inner}'")
                elif t == "Dq":
                    out.append(f'"{inner}"')
                else:
                    out.append(f"'{inner}'")
                break
            i += 1
            continue
        if t in ("Po", "Pc", "Ao", "Ac", "Bo", "Bc", "Qo", "Qc", "Do", "Dc"):
            i += 1
            continue
        out.append(unescape(t))
        i += 1
    return " ".join(x for x in out if x != "")


def render_roff_lines(start, end):
    """Return (text, lines_map): clean text of source lines [start,end] and the
    source line number of each character. Paragraph macros become a newline."""
    chars = []  # (char, lineno)
    glue = False
    for ln in range(start, end + 1):
        raw = lines[ln - 1]
        rendered = ""
        if raw.startswith("."):
            body = raw[1:]
            parts = body.split()
            if not parts:
                continue
            mac, args = parts[0], parts[1:]
            if mac in ("Pp", "sp", "br", "Dl"):
                chars.append(("\n", ln))
                glue = False
                continue
            if mac in ("Bl", "El", "Bk", "Ek", "Sm", "Xo", "Xc", "It", "Sh", "Ss", "Dd", "Dt", "Os", "Bd", "Ed"):
                continue
            if mac == "Nm":
                rendered = "sort"
            elif mac == "Fl":
                rendered = render_tokens(["Fl"] + args)
            elif mac in MACROS_ARG:
                rendered = render_tokens([mac] + args)
            elif mac in ("Op", "Ql", "Dq", "Sq"):
                rendered = render_tokens([mac] + args)
            elif mac == "Xr":
                rendered = render_tokens(["Xr"] + args)
            elif mac == "Ns":
                glue = True
                continue
            elif mac == "An":
                rendered = render_tokens(["An"] + args)
            elif mac == "Mt":
                rendered = render_tokens(["Mt"] + args)
            else:
                rendered = render_tokens(args)
        else:
            rendered = unescape(raw)
        rendered = re.sub(r"\s+", " ", rendered).strip()
        if not rendered:
            continue
        if chars and not glue and chars[-1][0] not in ("\n", " "):
            chars.append((" ", ln))
        for ch in rendered:
            chars.append((ch, ln))
        glue = False

    clean_chars, clean_lines = [], []
    prev_space = False
    for i, (ch, ln) in enumerate(chars):
        if ch == "\n":
            ch = " "
        if ch == " ":
            if prev_space or not clean_chars:
                continue
            # do not keep a space before sentence punctuation
            nxt = next((c for c, _ in chars[i + 1:] if c not in (" ", "\n")), "")
            if nxt in ".,;:)":
                continue
            prev_space = True
        else:
            prev_space = False
        clean_chars.append(ch)
        clean_lines.append(ln)
    text = "".join(clean_chars).strip()
    # trim trailing space bookkeeping
    return text, clean_lines[: len(text)]


def sentences_of(start, end, max_sentences=None):
    text, lmap = render_roff_lines(start, end)
    if not text:
        return []
    # split on sentence-final punctuation followed by whitespace
    parts = []
    last = 0
    for m in re.finditer(r"(?<=[.!?])\s+(?=[A-Z(\"'(])", text):
        parts.append((last, m.start()))
        last = m.start()
    parts.append((last, len(text)))
    out = []
    for a, b in parts:
        seg = text[a:b].strip()
        if not seg:
            continue
        # map trimmed segment back to its line range
        lead = len(text[a:b]) - len(text[a:b].lstrip())
        a2, b2 = a + lead, a + lead + len(seg)
        seg_lines = [lmap[i] for i in range(a2, min(b2, len(lmap))) if lmap[i]]
        if not seg_lines:
            continue
        out.append({"text": seg, "span": [min(seg_lines), max(seg_lines)]})
        if max_sentences and len(out) >= max_sentences:
            break
    return out


def first_sentences(start, end, n=3, min_chars=8):
    out = []
    for s in sentences_of(start, end):
        if len(s["text"]) >= min_chars:
            out.append(s)
        if len(out) >= n:
            break
    # merge into one 1-3 sentence description
    if not out:
        return None
    text = " ".join(s["text"] for s in out)
    return {"text": text, "span": [min(s["span"][0] for s in out), max(s["span"][1] for s in out)]}


# ---------------------------------------------------------------- man parsing
# Option labels: linguistic variable names (kebab-case).  The mapping table is
# the versioned label-map-v1 of protocol 23 §2.4; the fallback is the long form.
LABELS = {
    "--check": "check-sorted",
    "--merge": "merge-only",
    "--output": "output-file",
    "--buffer-size": "buffer-size",
    "--temporary-directory": "temporary-directory",
    "--unique": "unique-keys",
    "-s": "stable-sort",
    "--version": "print-version",
    "--help": "print-help",
    "--ignore-leading-blanks": "ignore-leading-blanks",
    "--dictionary-order": "dictionary-order",
    "--ignore-case": "ignore-case",
    "--general-numeric-sort": "general-numeric-sort",
    "--human-numeric-sort": "human-numeric-sort",
    "--ignore-nonprinting": "ignore-nonprinting",
    "--month-sort": "month-sort",
    "--numeric-sort": "numeric-sort",
    "--random-sort": "random-sort",
    "--reverse": "reverse-order",
    "--version-sort": "version-sort",
    "--key": "key-field",
    "--field-separator": "field-separator",
    "--zero-terminated": "zero-terminated",
    "--batch-size": "batch-size",
    "--compress-program": "compress-program",
    "--random-source": "random-source",
    "--debug": "debug-output",
    "--parallel": "parallel-threads",
    "--files0-from": "files0-from",
    "--radixsort": "radix-sort",
    "--mergesort": "merge-sort",
    "--qsort": "quick-sort",
    "--heapsort": "heap-sort",
    "--mmap": "memory-mapped-input",
}

# value kinds (owner enum) and filler-slot variable names
VALUE_KINDS = {
    "output-file": ("output-file", "file"),
    "buffer-size": ("buffer-size", "number"),
    "temporary-directory": ("directory", "dir"),
    "key-field": ("field-range", "text"),
    "field-separator": ("separator-character", "text"),
    "batch-size": ("file-count", "number"),
    "compress-program": ("compressor-program", "file"),
    "random-source": ("seed-file", "file"),
    "files0-from": ("file-list-file", "file"),
}
VALUE_DESC = {
    "check-sorted": "Optional value selecting silent checking: silent or quiet; supplied as --check=silent or --check=quiet.",
    "output-file": "The pathname of the file that receives the sorted output instead of standard output.",
    "buffer-size": "Maximum size of the main memory buffer; size modifiers %,b,K,M,G,T,P,E,Z,Y may be used.",
    "temporary-directory": "Directory in which temporary files are stored; defaults to $TMPDIR or /var/tmp.",
    "key-field": "Starting field (and optional ending field) of a restricted sort key, of the form m.n[,m.n] with optional ordering modifiers.",
    "field-separator": "Single character used as the field separator; each occurrence is significant.",
    "batch-size": "Maximum number of files that can be opened at once; the default is 16.",
    "compress-program": "Program that compresses temporary files (must decompress with -d); must be able to read standard input and write standard output.",
    "random-source": "File whose content seeds the hash-function choice in random sort.",
    "files0-from": "Name of a file that lists the input file names separated by NUL bytes.",
}


def parse_header_forms(raw, extra_lines=None):
    """Parse an .It option header into forms, arity, setting, value info."""
    head = raw
    if extra_lines:
        head = head + " " + " ".join(extra_lines)
    # -k / --key header (wrapped in .Xo/.Xc)
    if "field1" in head and "Fl k" in head and "Fl Fl key" in head:
        forms = [
            {"form": "-k", "style": "short", "attachment": "separate"},
            {"form": "--key", "style": "long", "attachment": "attached"},
        ]
        return {
            "forms": forms,
            "arity": "one",
            "setting": "--arg=V",
            "value_name": "field-range",
            "value_enum": None,
            "value_literal": None,
        }
    # split on commas that separate forms (no bracket-protected commas here)
    parts = [p.strip() for p in head.split(",")]
    forms = []
    value_name = None
    value_enum = None
    optional = False
    for part in parts:
        toks = part.split()
        if not toks:
            continue
        if toks[0] == "Fl":
            if len(toks) > 1 and toks[1] == "Fl":
                if len(toks) < 3:
                    continue
                name = toks[2]
                attachment = "none"
                arg = None
                if "=" in name:
                    name, eq_rest = name.split("=", 1)
                    if eq_rest in ("silent|quiet",):
                        optional = True
                        value_enum = eq_rest.split("|")
                        attachment = "optional"
                        arg = "mode"
                    else:
                        # literal inline value alias, e.g. --sort=general-numeric
                        forms.append({
                            "form": f"--{name}={eq_rest}",
                            "style": "long",
                            "attachment": "none",
                            "literal_value": eq_rest,
                        })
                        continue
                if "Ns" in toks and "=" in toks:
                    attachment = "attached"
                    if "Ar" in toks:
                        arg = toks[toks.index("Ar") + 1] if toks.index("Ar") + 1 < len(toks) else None
                forms.append({"form": f"--{name}", "style": "long", "attachment": attachment})
                if arg and value_name is None:
                    value_name = arg
            else:
                if len(toks) < 2:
                    continue
                short = toks[1]
                attachment = "none"
                arg = None
                if len(toks) > 2 and toks[2] == "Ar":
                    attachment = "separate"
                    arg = toks[3] if len(toks) > 3 else None
                forms.append({"form": f"-{short}", "style": "short", "attachment": attachment})
                if arg and value_name is None:
                    value_name = arg
    # dedupe forms, preferring the one that carries an attachment (e.g. --check)
    dedup = []
    seen_idx = {}
    for f in forms:
        if f["form"] in seen_idx:
            prev = dedup[seen_idx[f["form"]]]
            if prev.get("attachment", "none") == "none" and f.get("attachment", "none") != "none":
                dedup[seen_idx[f["form"]]] = f
            continue
        seen_idx[f["form"]] = len(dedup)
        dedup.append(f)
    forms = dedup
    # --help / --version are single long forms
    has_value = any(f["attachment"] in ("separate", "attached", "optional") for f in forms)
    if optional:
        arity = "optional"
        setting = "optional-arg"
    elif has_value:
        arity = "one"
        setting = "--arg=V" if any(f["attachment"] == "attached" for f in forms) else "--arg V"
    else:
        arity = "nullary"
        setting = "flag"
    # canonical value name from the doc argument when not overridden later
    if value_name in ("output",):
        value_name = "output-file"
    elif value_name in ("size", "memsize"):
        value_name = "buffer-size"
    elif value_name in ("dir", "tmpdir"):
        value_name = "directory"
    elif value_name == "char":
        value_name = "separator-character"
    elif value_name in ("num",):
        value_name = "file-count"
    elif value_name in ("PROGRAM",):
        value_name = "compressor-program"
    elif value_name in ("filename", "file"):
        value_name = "input-list-file"
    return {
        "forms": forms,
        "arity": arity,
        "setting": setting,
        "value_name": value_name,
        "value_enum": value_enum,
        "value_literal": None,
    }


# Find .Sh boundaries
sh_lines = [(i + 1, lines[i][1:].split(None, 1)[1].strip()) for i, l in enumerate(lines) if l.startswith(".Sh ")]
sh_start = {}
for idx, (ln, name) in enumerate(sh_lines):
    end = sh_lines[idx + 1][0] - 1 if idx + 1 < len(sh_lines) else len(lines)
    sh_start[name] = (ln, end)


def sh(name):
    return sh_start[name]


# Collect .It option blocks in DESCRIPTION (lines 76..380)
it_indices = [i + 1 for i, l in enumerate(lines) if l.startswith(".It ")]
blocks = []
for pos, ln in enumerate(it_indices):
    if not (77 <= ln <= 380):
        continue
    raw = lines[ln - 1][4:].strip()
    header_start, header_end = ln, ln
    extra_header_lines = None
    if raw.startswith("Xo"):
        # -k block: lines until .Xc hold the header
        j = ln
        hdr = []
        while j < len(lines) and not lines[j].startswith(".Xc"):
            part = lines[j].strip()
            if part.startswith(".Fl"):
                hdr.append(part[1:])
            j += 1
        extra_header_lines = hdr
        header_end = j
        raw = hdr[0] if hdr else ""
    if not (raw.startswith("Fl") or raw.startswith("Xo")):
        continue
    # body: until next .It / .El / .Bl / .Pp / .Sh at any level
    j = header_end + 1
    while j <= len(lines):
        nxt = lines[j - 1]
        if nxt.startswith(".It ") or nxt.startswith(".El") or nxt.startswith(".Bl") or nxt.startswith(".Pp") or nxt.startswith(".Sh"):
            break
        j += 1
    body_start = header_end + 1
    body_end = j - 1
    while body_end > body_start and not lines[body_end - 1].strip():
        body_end -= 1
    blocks.append(
        {
            "header_line": header_start,
            "header_end": header_end,
            "raw": raw,
            "extra": extra_header_lines,
            "body_start": body_start,
            "body_end": body_end,
        }
    )

options = []
by_primary_form = {}

for b in blocks:
    info = parse_header_forms(b["raw"], b["extra"])
    forms = info["forms"]
    if not forms:
        continue
    primary = forms[0]["form"]
    if primary in by_primary_form:
        # duplicate definition (e.g. -b appears twice in the man page): merge
        opt = by_primary_form[primary]
        opt["_spans"].append((b["header_line"], b["header_end"], b["body_start"], b["body_end"]))
        opt["_duplicate"] = True
        continue

    # label from long form if any else short
    long_forms = [f["form"] for f in forms if f["style"] == "long" and "=" not in f["form"]]
    key_for_label = long_forms[0] if long_forms else primary
    label = LABELS.get(key_for_label)
    if label is None:
        label = key_for_label.lstrip("-").lower() if key_for_label.startswith("--") else key_for_label.lstrip("-")
    # special: the -c group label from --check
    if any(f["form"] == "--check" for f in forms):
        label = "check-sorted"
    if primary == "-s":
        label = "stable-sort"

    desc = first_sentences(b["body_start"], b["body_end"], n=3)
    if desc is None:
        desc = {"text": "", "span": [b["body_start"], b["body_end"]]}
    opt = {
        "id": f"opt:sort:{primary}",
        "forms": forms,
        "label": label,
        "setting": info["setting"],
        "arity": info["arity"],
        "description": desc["text"],
        "_desc_span": desc["span"],
        "_header_line": b["header_line"],
        "_header_end": b["header_end"],
        "_body_start": b["body_start"],
        "_body_end": b["body_end"],
        "_spans": [(b["header_line"], b["header_end"], b["body_start"], b["body_end"])],
        "_value_name": info["value_name"],
        "_value_enum": info["value_enum"],
        "_duplicate": False,
    }
    options.append(opt)
    by_primary_form[primary] = opt

# aliases (e.g. -C in the -c block, --sort=VALUE) are forms inside one option

# ---------------------------------------------------------------- completions
def parse_completion():
    """Extract option name -> {description, arity, enum, line} from zsh _sort."""
    recs = {}

    def add(name, desc, arity=None, enum=None, line=None):
        if name in recs:
            if not recs[name]["description"] and desc:
                recs[name]["description"] = desc
            recs[name]["arity"] = recs[name]["arity"] or arity
            recs[name]["enum"] = recs[name]["enum"] or enum
            return
        recs[name] = {"description": desc, "arity": arity, "enum": enum, "line": line}

    for m in re.finditer(r"\{-(\w)(\+?),\s*(--[a-z0-9-]+)(=?\}\}?)", comp_text):
        short, plus, long, eq = m.groups()
        long = long.rstrip("}").rstrip("=")
        eq = "=" in m.group(0)
        # description follows in [...] possibly after quote
        rest = comp_text[m.end():]
        dm = re.match(r"['\"]?\[([^\]]*)\]", rest)
        desc = dm.group(1).replace("\\'", "'") if dm else ""
        arity = "one" if (plus or eq) else "nullary"
        line = comp_text[: m.start()].count("\n") + 1
        add("--" + long.lstrip("-"), desc, arity, None, line)
        if short:
            add("-" + short, desc, arity, None, line)

    # standalone short and long specs: '--check=-[desc]', '--sort=[desc]', '--debug[desc]', '-c[desc]', '-C[desc]'
    for m in re.finditer(r"(?:^|[\s'\"()])(--[a-z0-9-]+)(=-?|\+?)\[([^\]]*)\]", comp_text):
        name, suffix, desc = m.groups()
        desc = desc.replace("\\'", "'")
        arity = "one" if suffix.startswith("=") else ("optional" if suffix == "=-" else "nullary")
        line = comp_text[: m.start()].count("\n") + 1
        add(name, desc, arity, None, line)

    for m in re.finditer(r"(?:^|[\s'\"()])(-\w)(\+?)\[([^\]]*)\]", comp_text):
        name, plus, desc = m.groups()
        desc = desc.replace("\\'", "'")
        arity = "one" if plus else "nullary"
        line = comp_text[: m.start()].count("\n") + 1
        add(name, desc, arity, None, line)

    # enum values for --check
    if "--check" in recs:
        if "diagnose-first silent quiet" in comp_text:
            recs["--check"]["enum"] = ["diagnose-first", "silent", "quiet"]
            recs["--check"]["arity"] = "optional"
    # plain flags in the radix/merge argument list
    for flag in ["--radixsort", "--mergesort", "--qsort", "--heapsort", "--mmap"]:
        if flag in comp_text and flag not in recs:
            line = next(i + 1 for i, l in enumerate(comp_lines) if flag in l)
            add(flag, "", "nullary", None, line)
    for flag in ["--parallel"]:
        if flag in comp_text and flag not in recs:
            line = next(i + 1 for i, l in enumerate(comp_lines) if flag in l)
            add(flag, "set number of sorts run concurrently", "one", None, line)
    return recs


comp = parse_completion()

# Merge completion into options (sources + disagreements)
disagreements = []
for opt in options:
    matched_comp = []
    for f in opt["forms"]:
        if f["form"] in comp:
            matched_comp.append((f["form"], comp[f["form"]]))
    opt["_comp"] = matched_comp
    # record disagreements
    for form, rec in matched_comp:
        if rec["arity"] in ("one", "optional") and opt["arity"] == "nullary" and opt["label"] == "parallel-threads":
            disagreements.append({
                "field": "options",
                "item": f"{opt['label']} ({form})",
                "sources": [
                    src("man", MAN_FILE, man_sha, opt["_header_line"], opt["_header_end"]),
                    src("completions", COMP_FILE, comp_sha, rec["line"], rec["line"]),
                ],
                "note": "man documents --parallel with no argument; zsh completion declares --parallel=number (gnu variant branch). man arity kept (nullary); completion arity recorded.",
                "resolution": "recorded",
            })
    opt["_comp_enum"] = None

# --check enum disagreement
for opt in options:
    if opt["label"] == "check-sorted":
        rec = comp.get("--check")
        if rec:
            opt["_comp_enum"] = rec.get("enum")
            if rec.get("enum") and rec["enum"] != ["silent", "quiet"]:
                disagreements.append({
                    "field": "options",
                    "item": "check-sorted (--check)",
                    "sources": [
                        src("man", MAN_FILE, man_sha, opt["_header_line"], opt["_header_end"]),
                        src("completions", COMP_FILE, comp_sha, rec["line"], rec["line"]),
                    ],
                    "note": "man documents --check=silent|quiet; completion declares an optional argument with values diagnose-first silent quiet. man values kept as the value; completion adds diagnose-first, recorded as disagreement.",
                    "resolution": "recorded",
                })

# duplicate man definition -b
for opt in options:
    if opt["label"] == "ignore-leading-blanks" and opt["_duplicate"]:
        spans = opt["_spans"]
        disagreements.append({
            "field": "options",
            "item": "ignore-leading-blanks (-b, --ignore-leading-blanks)",
            "sources": [src("man", MAN_FILE, man_sha, s[0], s[1]) for s in spans],
            "note": "the man page defines -b/--ignore-leading-blanks twice (first as a global ordering option, then as a key-field option at line 234). Merged into one option; both spans kept; first definition's description used.",
            "resolution": "recorded",
        })

# ---------------------------------------------------------------- build value specs
for opt in options:
    if opt["arity"] == "nullary":
        continue
    label = opt["label"]
    vname, vkind = VALUE_KINDS.get(label, (opt["_value_name"] or "value", "text"))
    if label == "output-file":
        vname = "output-file"
    desc = VALUE_DESC.get(label)
    if desc is None:
        # fall back to the option description's sentences (span-backed)
        desc = opt["description"]
    v = {"name": vname, "description": desc, "kind": vkind}
    if opt["_value_enum"]:
        v["kind"] = "enum"
        v["enum_values"] = opt["_value_enum"]
    if opt["label"] == "check-sorted":
        v["kind"] = "enum"
        v["enum_values"] = opt["_value_enum"] or ["silent", "quiet"]
    opt["_value_spec"] = v


# ---------------------------------------------------------------- card fields
def man_src(start, end, quote=None):
    return src("man", MAN_FILE, man_sha, start, end, quote=quote)


# program
program_value = {
    "name": "sort",
    "family": FAMILY,
    "snapshot": SNAPSHOT,
    "paths": meta["paths"],
    "real_path": meta["real_path"],
    "kind": "macho",
    "class": meta["class"],
    "owner": meta["owner"],
    "version": None,
    "added_for_docs": meta["added_for_docs"],
    "in_path": meta["in_path"],
    "binary_sha256": meta["sha256"],
    "man_date": "September 4, 2019",
}
program_field = env(
    program_value,
    prov(
        "parsed",
        [
            src("dataset-meta", META_FILE, meta_sha, 1, len(meta_bytes.decode().splitlines())),
            man_src(36, 37, ".Dd September 4, 2019"),
        ],
        confidence="high",
        note="kind inferred from Mach-O snapshot; all other fields from meta.json; man_date from .Dd",
    ),
)

# synopsis (NAME + first DESCRIPTION sentence + whatis)
syn1 = sentences_of(41, 41, max_sentences=1)  # .Nd line
syn_name = syn1[0]["text"] if syn1 else "sort or merge records (lines) of text and binary files"
syn2_sents = sentences_of(60, 62, max_sentences=1)
syn2 = syn2_sents[0]["text"] if syn2_sents else "The sort utility sorts text and binary files by lines."
synopsis_sentences = [
    {"text": syn_name.rstrip(".") + ".", "sources": [man_src(41, 41, ".Nd " + syn_name), src("whatis", WHATIS_FILE, whatis_sha, whatis_line_no, whatis_line_no)]},
    {"text": syn2, "sources": [man_src(60, 62)]},
]
synopsis_field = env(
    {"text": " ".join(s["text"] for s in synopsis_sentences), "sentences": synopsis_sentences},
    prov("extracted", [man_src(39, 62), src("whatis", WHATIS_FILE, whatis_sha, whatis_line_no, whatis_line_no)], confidence="high"),
)

# description: extractive floor, 400-1000 words, every sentence span-backed
desc_specs = [
    (60, 73, 10),   # DESCRIPTION intro
    (77, 91, 3),    # -c
    (92, 95, 2),    # -m
    (96, 99, 2),    # -o
    (100, 109, 3),  # -S
    (110, 119, 2),  # -T
    (120, 132, 3),  # -u
    (133, 137, 2),  # -s
    (152, 153, 1),  # -b
    (154, 155, 1),  # -d
    (156, 158, 1),  # -f
    (159, 167, 3),  # -g
    (168, 181, 2),  # -h
    (182, 183, 1),  # -i
    (184, 186, 2),  # -M
    (187, 191, 2),  # -n
    (192, 204, 3),  # -R
    (205, 206, 1),  # -r
    (207, 217, 2),  # -V
    (254, 273, 2),  # -k
    (274, 296, 2),  # -t
    (297, 301, 2),  # -z
    (333, 335, 1),  # --debug
    (336, 338, 2),  # --parallel
    (344, 368, 2),  # radixsort/mergesort/qsort/heapsort/mmap
    (372, 380, 2),  # operands
    (508, 543, 6),  # ENVIRONMENT (first part)
    (559, 565, 2),  # FILES
    (566, 586, 4),  # EXIT STATUS
    (622, 644, 4),  # NOTES
]
desc_sentences = []
for start, end, limit in desc_specs:
    for s in sentences_of(start, end, max_sentences=limit):
        # skip very short fragments and section headers
        if len(s["text"]) < 12:
            continue
        desc_sentences.append({"text": s["text"], "sources": [man_src(s["span"][0], s["span"][1])]})
desc_text = " ".join(s["text"] for s in desc_sentences)
wc = len(desc_text.split())
# ensure 400-1000 words: if too short add remaining option bodies; if too long trim
if wc < 400:
    for b in blocks:
        s = first_sentences(b["body_start"], b["body_end"], n=1)
        if s and len(s["text"]) >= 12 and s["text"] not in desc_text:
            desc_sentences.append({"text": s["text"], "sources": [man_src(s["span"][0], s["span"][1])]})
            wc += len(s["text"].split())
            if wc >= 430:
                break
desc_text = " ".join(s["text"] for s in desc_sentences)
description_field = env(
    {"text": desc_text, "sentences": desc_sentences},
    prov("extracted", [man_src(1, len(lines))], confidence="high",
         note="extractive floor: verbatim sentences selected from the man page; every sentence carries its span"),
)

# description_synth placeholder (no model run in this step)
description_synth_field = env(
    {"text": None, "sentences": [], "gate": {"sentence_support": 0.0, "passed": False, "unsupported_sentences": 0}},
    prov(
        "pending",
        [],
        confidence="low",
        review="pending",
        model=None,
        prompt_id=None,
        note="not run: hook D-description (2B P2 prompt + sentence-support gate). Placeholder only.",
    ),
)

# usage
usage_text = (
    "sort reads lines from the named files, or from standard input when no file is given or a file operand is '-', "
    "orders them by one or more sort keys (-k) or by whole lines when no key is given, and writes the result to standard output "
    "or to the file named by -o. Ordering options (-b -d -f -g -h -i -M -n -R -r -V) apply globally or attach to a key; "
    "-c and -C check whether input is already sorted and -m merges already sorted files."
)
usage_invocations = [
    {"argv": "sort [-bcCdfghiRMmnrsuVz] [-k field1[, field2]] [-S memsize] [-T dir] [-t char] [-o output] [file ...]", "purpose": "sort or merge records by key or whole line"},
    {"argv": "sort --help", "purpose": "print help and exit"},
    {"argv": "sort --version", "purpose": "print version and exit"},
]
usage_field = env(
    {"text": usage_text, "invocations": usage_invocations},
    prov("deduced", [man_src(43, 58), man_src(60, 73), man_src(75, 380)], confidence="medium",
         note="condensed from SYNOPSIS and DESCRIPTION; spans cover the source of every claim"),
)

# inputs
def io_item(name, label, description, kind, required, assumed, sources, method="extracted", **kw):
    d = {"name": name, "label": label, "description": description, "kind": kind,
         "required": required, "assumed": assumed, "provenance": prov(method, sources, confidence="high")}
    d.update(kw)
    return d


inputs_value = [
    io_item(
        "input-file", "input files",
        "The pathname of a file to be sorted, merged, or checked. If no file operands are specified, or if a file operand is '-', the standard input is used.",
        "file", False, False, [man_src(372, 380)], method="extracted",
    ),
    io_item(
        "standard-input", "standard input",
        "The standard input is used if no file operands are specified or if a file operand is '-'.",
        "data", False, True, [man_src(374, 380)],
    ),
    io_item(
        "TMPDIR", "temporary directory",
        "Path to the directory in which temporary files will be stored; may be overridden by the -T option. When unset, /var/tmp is used.",
        "dir", False, True, [man_src(113, 119), man_src(537, 543)], default="/var/tmp",
    ),
    io_item(
        "LC_COLLATE", "collation locale",
        "Locale setting used to determine the collation for sorting records.",
        "text", False, True, [man_src(510, 512)],
    ),
    io_item(
        "LC_CTYPE", "character classification locale",
        "Locale setting used for case conversion and character classification.",
        "text", False, True, [man_src(513, 516)],
    ),
    io_item(
        "LC_ALL", "locale override",
        "Locale setting that overrides all of the other locale settings.",
        "text", False, True, [man_src(526, 529)],
    ),
    io_item(
        "GNUSORT_NUMERIC_COMPATIBILITY", "numeric compatibility switch",
        "If defined, -t will not override the locale numeric symbols; enables the older numeric-separator behaviour.",
        "text", False, True, [man_src(544, 555)],
    ),
    io_item(
        "GNUSORT_COMPATIBLE_BLANKS", "blank compatibility switch",
        "Use 'space' symbols as field separators (as modern GNU sort does).",
        "text", False, True, [man_src(556, 558)],
    ),
]
inputs_field = env(
    inputs_value,
    prov("extracted", [man_src(372, 380), man_src(508, 558), man_src(113, 119)], confidence="high",
         note="operands and ENVIRONMENT variables; assumed=true marks inputs taken from the environment/stdin"),
)

# outputs
outputs_value = [
    {
        "name": "standard-output", "label": "sorted lines", "destination": "stdout",
        "description": "The sorted or merged lines are written to standard output unless the -o option names an output file.",
        "kind": "data", "required": True, "assumed": True,
        "provenance": prov("deduced", [man_src(96, 99), man_src(60, 73)], confidence="high"),
    },
    {
        "name": "output-file", "label": "output file", "destination": "file",
        "description": "The file named by -o/--output receives the sorted output instead of standard output.",
        "kind": "file", "required": False, "assumed": False,
        "provenance": prov("extracted", [man_src(96, 99)], confidence="high"),
    },
    {
        "name": "temporary-files", "label": "temporary files", "destination": "dir",
        "description": "Temporary files /var/tmp/.bsdsort.PID.* are written in the temporary directory when the input does not fit in the memory buffer.",
        "kind": "file", "required": False, "assumed": False,
        "provenance": prov("deduced", [man_src(108, 119), man_src(559, 564)], confidence="high"),
    },
]
outputs_field = env(
    outputs_value,
    prov("extracted", [man_src(96, 99), man_src(559, 564), man_src(108, 119)], confidence="high",
         note="outputs from -o description and FILES; standard-output deduced from the -o contrast"),
)

# options
options_value = []
for opt in options:
    source_list = []
    for (hs, he, bs, be) in opt["_spans"]:
        source_list.append(man_src(hs, he))
        source_list.append(man_src(bs, be))
    comp_lines_matched = []
    for form, rec in opt.get("_comp", []):
        if rec.get("line"):
            comp_lines_matched.append(rec["line"])
    for ln in sorted(set(comp_lines_matched)):
        source_list.append(src("completions", COMP_FILE, comp_sha, ln, ln))

    field_prov = {
        "forms": prov("parsed", [man_src(opt["_header_line"], opt["_header_end"])], confidence="high"),
        "arity": prov("parsed", [man_src(opt["_header_line"], opt["_header_end"])], confidence="high"),
        "description": prov("extracted", [man_src(opt["_desc_span"][0], opt["_desc_span"][1])], confidence="high"),
        "label": prov("deduced", [man_src(opt["_header_line"], opt["_header_end"])], confidence="medium",
                      note="label-map-v1: long form name, or table entry for short-only options"),
    }
    if opt["arity"] != "nullary":
        field_prov["value"] = prov("deduced", [man_src(opt["_header_line"], opt["_header_end"]), man_src(opt["_desc_span"][0], opt["_desc_span"][1])], confidence="medium",
                                   note="value.name and value.kind from the argument model mapping; description span-backed from the option body")
    item = {
        "id": opt["id"],
        "forms": opt["forms"],
        "label": opt["label"],
        "setting": opt["setting"],
        "arity": opt["arity"],
        "description": opt["description"],
        "provenance": prov("parsed", source_list, confidence="high"),
        "field_provenance": field_prov,
    }
    if opt.get("_value_spec"):
        item["value"] = opt["_value_spec"]
    if opt["label"] == "key-field":
        item["repeatable"] = True
    options_value.append(item)

options_field = env(
    options_value,
    prov("parsed", [man_src(1, len(lines))] + [src("completions", COMP_FILE, comp_sha, 1, len(comp_lines))], confidence="high",
         note="34 options from mdoc .It blocks (options are in DESCRIPTION, not an OPTIONS section); completion specs merged as a second source"),
)

# positionals
positionals_value = [
    {
        "name": "file",
        "label": "input-file",
        "description": "The pathname of a file to be sorted, merged, or checked. If no file operands are specified, or if a file operand is '-', the standard input is used.",
        "kind": "file",
        "required": False,
        "arity": "many",
        "order": 1,
        "input_variables": ["input-file"],
        "output_variables": [],
        "provenance": prov("extracted", [man_src(372, 380), man_src(54, 54)], confidence="high"),
    }
]
positionals_field = env(
    positionals_value,
    prov("extracted", [man_src(370, 380)], confidence="high",
         note="operands list in DESCRIPTION; order from the `.It Ar file` list"),
)

# outcome
outcome_value = {
    "extensible": True,
    "text": "sort exits 0 when it sorted or merged the input (or, with -c/-C, when the input was already sorted), 1 on disorder or non-uniqueness with -c/-C, and 2 on error.",
    "exit_status": {
        "0": "Successfully sorted the input files, or with -c or -C the input file already met the sorting criteria.",
        "1": "On disorder (or non-uniqueness) with the -c or -C options.",
        "2": "An error occurred.",
    },
    "effects": [
        {"kind": "stdout", "description": "Sorted or merged lines are written to standard output unless -o names an output file."},
        {"kind": "fs-read", "description": "The input files named as operands (or standard input) are read."},
        {"kind": "fs-write", "description": "The -o output file and temporary files under the temporary directory are written."},
    ],
}
outcome_field = env(
    outcome_value,
    prov("extracted", [man_src(566, 586), man_src(96, 99), man_src(559, 564)], confidence="high",
         note="exit_status from EXIT STATUS; effects from -o/FILES/output statements"),
)

# references
references_value = []
for name, sec, line_no in [("comm", 1, 588), ("join", 1, 589), ("uniq", 1, 590)]:
    target = f"data/cards/{SNAPSHOT}/comm/card.json" if name == "comm" else f"data/cards/{SNAPSHOT}/{name}/card.json"
    references_value.append({
        "name": name,
        "section": sec,
        "resolved": True,
        "target": target,
        "provenance": prov("parsed", [man_src(line_no, line_no)], confidence="high"),
    })
references_field = env(
    references_value,
    prov("parsed", [man_src(587, 590)], confidence="high",
         note="SEE ALSO .Xr entries; all three exist in the snapshot (resolved true)"),
)

# coverage
coverage_value = {
    "man": {"present": True, "count": 1, "files": ["programs/sort/man/man1/sort.1"]},
    "help": {"present": True, "count": 10, "files": ["programs/sort/help/1.out"], "notes": "10 probe forms captured; help/1.out is the usage line (363 bytes), help/1.err empty"},
    "subhelp": {"present": False},
    "completions": {"present": True, "count": 1, "files": ["programs/sort/completions/functions/_sort"], "notes": "zsh _sort; upstream zsh, darwin variant branches parsed"},
    "info": {"present": False},
    "docdir": {"present": False},
    "whatis": {"present": True, "count": 1, "files": ["os/man-index/whatis"], "notes": f"line {whatis_line_no}: sort(1) - sort or merge records (lines) of text and binary files"},
    "pkgdesc": {"present": False},
}
coverage_field = env(
    coverage_value,
    prov("parsed", [
        src("dataset-meta", META_FILE, meta_sha, 1, len(meta_bytes.decode().splitlines())),
        man_src(1, 1),
        src("whatis", WHATIS_FILE, whatis_sha, whatis_line_no, whatis_line_no),
        src("help", HELP_FILE, help_sha, 1, 1),
        src("completions", COMP_FILE, comp_sha, 1, len(comp_lines)),
    ], confidence="high"),
)

# ---------------------------------------------------------------- validation gates (stage 5)
errors = []
# gate: label kebab-case and unique
labels_seen = {}
man_plain, _ = render_roff_lines(1, len(lines))
gate_text = "\n".join(
    (
        render_tokens(l[4:].split())
        if l.startswith((".It Fl", ".It Ar"))
        else render_tokens(l[1:].split()) if l.startswith(".Fl ") else unescape(l)
    )
    for l in lines
)
for o in options_value:
    if not re.match(r"^[a-z0-9]+(?:-[a-z0-9]+)*$", o["label"]):
        errors.append(f"label not kebab-case: {o['label']}")
    if o["label"] in labels_seen:
        errors.append(f"duplicate label: {o['label']}")
    labels_seen[o["label"]] = o
    # gate: every form name occurs in the decoded, roff-unescaped man text
    for f in o["forms"]:
        token = f["form"].split("=")[0]
        if token not in gate_text:
            errors.append(f"option form not in man text: {token}")
    # gate: dash retained
    for f in o["forms"]:
        if not f["form"].startswith("-"):
            errors.append(f"form lost leading dash: {f['form']}")
    # gate: value kind in enum
    if "value" in o:
        if o["value"]["kind"] not in ["file", "dir", "path", "url", "ip", "port", "socket", "device", "data", "text", "enum", "regexp", "number", "time", "other"]:
            errors.append(f"bad value kind: {o['value']['kind']}")
if len(desc_text.split()) < 400 or len(desc_text.split()) > 1000:
    errors.append(f"description words out of range: {len(desc_text.split())}")

card = {
    "schema_version": "1.0",
    "card_id": f"{FAMILY}/{SNAPSHOT}/sort",
    "program": program_field,
    "synopsis": synopsis_field,
    "description": description_field,
    "description_synth": description_synth_field,
    "usage": usage_field,
    "inputs": inputs_field,
    "outputs": outputs_field,
    "options": options_field,
    "positionals": positionals_field,
    "outcome": outcome_field,
    "references": references_field,
    "coverage": coverage_field,
    "disagreements": disagreements,
}

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(card, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", OUT)
print("options:", len(options_value))
print("description words:", len(desc_text.split()), "sentences:", len(desc_sentences))
print("disagreements:", len(disagreements))
print("validation errors:", errors)
