#!/usr/bin/env python3
"""adapters/cheat_sheet_common.py — 2-R66d shared mapper for cheatsheet corpora.

`s cheat/cheatsheets` (cheat, CC0-1.0) and `denisidoro/cheats` (navi, CC0-1.0) are both
comment-annotated command sheets: a comment block (`# …`, possibly several lines) describes
the command(s) that follow, blank lines separate blocks.

  cheat sheet syntax           navi cheat syntax
  -------------------          -----------------
  ---                          % tag1, tag2          (header tag line, may repeat)
  tags: [ vcs ]                # description
  syntax: bash                 cmd <arg>
  ---                          $ var: ls             (navi variable definitions, ignored)
  # To stage all changes:
  git add --all
  # or:                        (alternative form of the previous description)
  git add -u

Parsed per sheet: entries [{intent, intent_line, intent_end, comment_marker, cmd, line, end_line}],
sheets tags, syntax.  A `# or:` line (cheat) re-uses the previous comment as the intent and keeps
the `or` marker in the qualifiers; a backslash-continued or indented line continues the command.

Mapping is the NL2Bash rule (`intent_corpus.leading_program`): the subject is the program the
command invokes, for every family holding that name; if the command word is not a program of
any family the sheet's own file stem is tried (so a sheet's unusual commands still land on the
sheet's program); otherwise the entry is unmapped.  One `proposed` claim per unmapped sheet /
command name on program:<sid>:<name>.

Claims per (entry, family): intent_example (the comment text) + has_example (record
{corpus, sheet, index, intent, command, language}), anchored on the comment lines and on the
command line of the staged sheet file.
"""
from __future__ import annotations

import collections
import os
import re

from common import program_subject, proposed_program_subject, read_lines
import intent_corpus as IC

OR_MARK = re.compile(r"^or\s*:?\s*$", re.I)


def parse_sheet(path: str, navi: bool = False) -> dict:
    """Parse one cheat / navi sheet into entries (see module docstring)."""
    lines = read_lines(path)
    while lines and lines[-1] == "":
        lines.pop()
    n_lines = len(lines)
    i, tags, syntax = 0, [], None
    if lines and lines[0].strip() == "---":
        i = 1
        while i < n_lines and lines[i].strip() != "---":
            f = lines[i].strip()
            if f.startswith("tags:"):
                tags = [t.strip().strip("'\"") for t in f[5:].strip().strip("[]").split(",") if t.strip()]
            elif f.startswith("syntax:"):
                syntax = f[7:].strip()
            i += 1
        i += 1

    entries: list[dict] = []
    last_intent: dict | None = None
    block_comment: dict | None = None
    block_cmds: list[dict] = []
    cur: dict | None = None

    def close_cmd():
        nonlocal cur
        if cur is not None:
            block_cmds.append(cur)
            cur = None

    def flush_block():
        nonlocal block_comment, block_cmds, last_intent
        if block_cmds:
            it = block_comment if block_comment is not None else last_intent
            if it is not None and it.get("marker") is None:
                last_intent = {"text": it["text"], "line": it["line"], "end": it["end"]}
            for c in block_cmds:
                entries.append({"intent": it["text"] if it else None,
                                "intent_line": it["line"] if it else 0,
                                "intent_end": it["end"] if it else 0,
                                "comment_marker": (it or {}).get("marker"),
                                "cmd": c["cmd"], "line": c["line"], "end_line": c["end_line"]})
        block_cmds = []
        block_comment = None

    while i < n_lines:
        l = lines[i]
        t = l.strip()
        n = i + 1
        if not t or t == "---":
            close_cmd()
            flush_block()
            i += 1
            continue
        if navi and (t.startswith("%") or t.startswith("$ ")):
            if t.startswith("%") and not tags:
                tags = [x.strip() for x in t[1:].split(",") if x.strip()]
            close_cmd()
            flush_block()
            i += 1
            continue
        if t.startswith("#"):
            close_cmd()
            if block_cmds:
                flush_block()
            txt = t.lstrip("#").strip()
            if OR_MARK.match(txt) and last_intent is not None and block_comment is None:
                block_comment = {"text": last_intent["text"], "line": last_intent["line"],
                                 "end": last_intent["end"], "marker": "or"}
            elif block_comment is None:
                block_comment = {"text": txt, "line": n, "end": n, "marker": None}
            else:
                block_comment["text"] = (block_comment["text"] + " " + txt).strip()
                block_comment["end"] = n
            i += 1
            continue
        # a command line, or the continuation of the running one (backslash continuation only:
        # indentation in these sheets is also used for prose, so it starts a new line)
        if cur is not None and cur["cont"]:
            cur["cmd"] = (cur["cmd"].rstrip("\\").rstrip() + " " + t).strip()
            cur["end_line"] = n
            cur["cont"] = t.endswith("\\")
            i += 1
            continue
        close_cmd()
        cur = {"cmd": t, "line": n, "end_line": n, "cont": t.endswith("\\")}
        i += 1
    close_cmd()
    flush_block()
    return {"entries": entries, "tags": tags, "syntax": syntax, "lines": n_lines}


def ingest_sheets(a, nf: dict, items: list[dict], sid: str,
                  only_by_sheet: dict | None = None) -> dict:
    """Emit intent_example / has_example for parsed sheets; return counters + unmapped rows."""
    only_by_sheet = only_by_sheet or {}
    known = set(nf)
    st = collections.Counter()
    fam_hits = collections.Counter()
    unmapped: dict[str, dict] = {}
    stem_unmapped: dict[str, dict] = {}
    unmapped_rows: list[dict] = []
    for item in items:
        sheet, stem, rel_path, sha, parsed = item["sheet"], item["stem"], item["rel"], item["sha"], item["parsed"]
        only = only_by_sheet.get(sheet)
        for idx, e in enumerate(parsed["entries"]):
            cmd, intent = e["cmd"].strip(), (e["intent"] or "").strip()
            if not cmd:
                continue
            st["entries"] += 1
            name = IC.leading_program(cmd, known)
            how = "command-word"
            fams = IC.families_for(nf, name, only)
            if not fams and name and (name[0].islower() or name == stem) and IC.families_for(nf, stem, only):
                # the sheet's own program stands in for its unusual commands (wrappers, `# or:` forms);
                # a Capitalised first word is prose (a manual dump, a note), not a command → no fallback
                name, fams, how = stem, IC.families_for(nf, stem, only), "sheet-stem"
            if not fams:
                st["entries_unmapped"] += 1
                key = name or stem
                why = ("platform_restricted_away" if only and (IC.families_for(nf, name) or IC.families_for(nf, stem))
                       else IC.what_is(name))
                u = unmapped.setdefault(key, {"name": key, "entries": 0, "sheet": sheet, "first_index": idx,
                                              "first_intent": intent, "first_command": cmd, "why": why})
                u["entries"] += 1
                unmapped_rows.append({"sheet": sheet, "index": idx, "line": e["line"], "program": name,
                                      "sheet_stem": stem, "why": why, "intent": intent[:200], "command": cmd[:200]})
                # a sheet is the unit of curation: an unrecognised command word inside a sheet for
                # program X is a subcommand / key binding of X, so the candidate subject is the
                # sheet's own name, not the word (r2 `af+`, kitty `ctrl+shift+t`, …)
                if not IC.families_for(nf, stem) and IC.what_is(stem) == "unmapped_program":
                    s = stem_unmapped.setdefault(stem, {"name": stem, "sheet": sheet, "entries": 0,
                                                        "first_index": idx, "first_intent": intent,
                                                        "first_command": cmd, "line": e["line"]})
                    s["entries"] += 1
                continue
            st["entries_mapped"] += 1
            st["entry_family"] += len(fams)
            for fam in fams:
                fam_hits[fam] += 1
                subj = program_subject(fam, name)
                base = {"family": fam, "corpus": sid, "language": "en", "sheet": sheet, "index": idx,
                        "program": name, "by": how}
                if parsed["tags"]:
                    base["sheet_tags"] = parsed["tags"]
                if e["comment_marker"]:
                    base["comment_marker"] = e["comment_marker"]
                if intent:
                    a.emit(subj, "intent_example", intent, "text",
                           IC.example_anchor(rel_path, sha, e["intent_line"], end_line=e["intent_end"],
                                             pointer="sheet[%d].intent" % idx),
                           "extracted", 0.8, dict(base, command=cmd))
                else:
                    st["intent_missing"] += 1
                rec = {"corpus": sid, "sheet": sheet, "index": idx, "intent": intent or None,
                       "command": cmd, "language": "en"}
                a.emit(subj, "has_example", rec, "record",
                       IC.example_anchor(rel_path, sha, e["line"], end_line=e["end_line"],
                                         pointer="sheet[%d].command" % idx),
                       "extracted", 0.8, dict(base))
    return {"st": st, "fam_hits": fam_hits, "unmapped": unmapped, "stem_unmapped": stem_unmapped,
            "unmapped_rows": unmapped_rows}


def propose_unmapped(a, sid: str, stem_unmapped: dict, anchor_of) -> int:
    """One `proposed` claim on program:<sid>:<sheet name> per unmapped sheet (candidate subject)."""
    n = 0
    for key in sorted(stem_unmapped):
        u = stem_unmapped[key]
        a.propose(proposed_program_subject(sid, key), "has_example",
                  {"corpus": sid, "sheet": u["sheet"], "index": u["first_index"], "name": key,
                   "intent": u["first_intent"], "command": u["first_command"],
                   "entries": u["entries"], "language": "en"},
                  "record", anchor_of(u),
                  qualifiers={"namespace": sid, "name": key, "sheet": u["sheet"],
                              "unmapped_entries": u["entries"], "first_command": u["first_command"][:200],
                              "first_intent": u["first_intent"][:200], "candidate_match": [],
                              "reason": "no family holds a program of this name (the sheet's own name)"})
        n += 1
    return n
