#!/usr/bin/env python3
"""adapters/nl2bash.py — T7 adapter: NL2Bash `data/bash` → intent_example / has_example (2-R66d).

Source: TellinaTool/nl2bash, **data/bash only** (the rest of the repository is GPL-3.0 and is
not touched; data/bash/LICENSE is MIT, Copyright (c) 2020 NL2Bash dataset).  Three files at a
pinned commit:

    data/bash/all.nl   12,607 English descriptions, one per line
    data/bash/all.cm   12,607 shell commands, line-aligned with all.nl (same index)
    data/bash/LICENSE  MIT

Mapping (protocol 28 §6.2 / §8, the tldr rule):
  * the invoked program = the first command word of the command line (leading_program: skips
    VAR= assignments, flags, wrappers such as sudo/xargs/env);
  * a name held by >= 1 family → `program:<family>:<name>` for every such family:
        intent_example  text   the NL description (the "(GNU specific) " platform marker is
                              stripped into qualifiers.platform_note, the rest verbatim)
        has_example     record {corpus, index, intent, command, language, platform_note?}
    anchored on the .nl line and on the .cm line respectively (both sha256 in the manifest);
  * the marker restricts the families when it names a platform: GNU/Linux → the 8 Linux
    families, Mac OSX / BSD → macos, none → every family that holds the name;
  * a name held by no family → ONE `proposed` claim on `program:nl2bash:<name>` (has_example
    record of the first pair, `candidate_match: []`) when it is a plausible program name;
    shell builtins (`set`, `shopt`, `history`, …) and unparseable words are listed in
    `_unmapped.jsonl`, not proposed.
"""
from __future__ import annotations

import collections
import json
import os
import re

from common import (Adapter, LICENCES, RELEASE, build_manifest, load_manifest, now_iso, program_subject,
                    proposed_program_subject, read_lines, rel, save_manifest, sha256_file, source_dir, stage_url)
import intent_corpus as IC

SID = "nl2bash"
SPEC = LICENCES[SID]
POLICY = IC.policy(SID, propose=True)
REPO = "TellinaTool/nl2bash"
PINNED_COMMIT = "d6b9f5bdff45621d190134e31ab63b7bf7002190"   # master head at 2026-04-18
RAW = "https://raw.githubusercontent.com/%s/%%s/data/bash/%%s" % REPO
FILES = ("all.nl", "all.cm", "LICENSE")

PLATFORM = re.compile(r"^\((GNU[^)]{0,40}|Linux[^)]{0,40}|Linux-specific|Mac OSX specific|BSD specific)\)\s*")


def split_note(text: str) -> tuple[str | None, str]:
    m = PLATFORM.match(text)
    if not m:
        return None, text.strip()
    return m.group(1).strip(), text[m.end():].strip()


def only_families(note: str | None):
    if not note:
        return None
    n = note.lower()
    if "gnu" in n or "linux" in n:
        return IC.LINUX_FAMILIES
    if "osx" in n or "bsd" in n or "mac" in n:
        return ("macos",)
    return None


def fetch(release: str = RELEASE) -> dict:
    d = source_dir(SID, release)
    man0 = load_manifest(SID, release)
    commit = (man0 or {}).get("inputs", {}).get("commit") or IC.github_head(REPO, "master") or PINNED_COMMIT
    files = []
    for name in FILES:
        url = RAW % (commit, name)
        rec = stage_url(SID, release, name, url, note="NL2Bash data/bash @ %s" % commit[:12])
        rec["url"] = url
        files.append(rec)
    nl = read_lines(os.path.join(d, "all.nl"))
    cm = read_lines(os.path.join(d, "all.cm"))
    manifest = build_manifest(SPEC, files, "https://github.com/%s/tree/%s/data/bash" % (REPO, commit),
                              release=release, subject_policy=POLICY,
                              extra={"commit": commit, "upstream": "https://github.com/%s" % REPO,
                                     "fetched_ref": "master @ %s" % now_iso(),
                                     "dataset": "data/bash (MIT); repository code (GPL-3.0) not ingested",
                                     "pair_lines": {"all.nl": len(nl), "all.cm": len(cm)}})
    save_manifest(SID, release, manifest)
    return manifest


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    p_nl, p_cm = os.path.join(d, "all.nl"), os.path.join(d, "all.cm")
    r_nl, r_cm = rel(p_nl), rel(p_cm)
    s_nl, s_cm = sha256_file(p_nl), sha256_file(p_cm)
    nl = read_lines(p_nl)
    cm = read_lines(p_cm)
    if nl and nl[-1] == "":
        nl.pop()
    if cm and cm[-1] == "":
        cm.pop()

    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "commit": man.get("inputs", {}).get("commit")})
    nf = IC.name_families(a.program_universe())
    known = set(nf)

    st = collections.Counter()
    fam_hits = collections.Counter()
    note_counts = collections.Counter()
    mapped_names = set()
    unmapped: dict[str, dict] = {}
    unmapped_rows: list[dict] = []
    for i, (raw_intent, cmd) in enumerate(zip(nl, cm)):
        note, intent = split_note(raw_intent)
        cmd = cmd.strip()
        if not intent or not cmd:
            st["pair_empty"] += 1
            continue
        st["pairs"] += 1
        if note:
            note_counts[note] += 1
        name = IC.leading_program(cmd, known)
        only = only_families(note)
        fams = IC.families_for(nf, name, only)
        if not fams:
            st["pairs_unmapped"] += 1
            if only and IC.families_for(nf, name):
                why = "platform_restricted_away"
            else:
                why = IC.what_is(name)
            u = unmapped.setdefault(name or "", {"name": name, "pairs": 0, "first_index": i,
                                                 "first_intent": intent, "first_command": cmd,
                                                 "why": why})
            u["pairs"] += 1
            unmapped_rows.append({"index": i, "nl_line": i + 1, "cm_line": i + 1, "program": name,
                                  "why": why, "intent": intent[:200], "command": cmd[:200]})
            continue
        st["pairs_mapped"] += 1
        st["pair_family"] += len(fams)
        mapped_names.add(name)
        for fam in fams:
            fam_hits[fam] += 1
            subj = program_subject(fam, name)
            base = {"family": fam, "corpus": SID, "language": "en", "index": i, "program": name,
                    "nl_line": i + 1, "cm_line": i + 1}
            if note:
                base["platform_note"] = note
            a.emit(subj, "intent_example", intent, "text",
                   IC.example_anchor(r_nl, s_nl, i + 1, pointer="pair[%d].nl" % i),
                   "extracted", 0.8, dict(base, command=cmd))
            rec = {"corpus": SID, "index": i, "intent": intent, "command": cmd, "program": name,
                   "language": "en"}
            if note:
                rec["platform_note"] = note
            a.emit(subj, "has_example", rec, "record",
                   IC.example_anchor(r_cm, s_cm, i + 1, pointer="pair[%d].cm" % i),
                   "extracted", 0.8, dict(base))

    # unmapped names → proposed (plausible program names only)
    n_prop = 0
    for name in sorted(unmapped):
        u = unmapped[name]
        why = u["why"]
        if why != "unmapped_program":
            continue
        a.propose(proposed_program_subject("nl2bash", name), "has_example",
                  {"corpus": SID, "index": u["first_index"], "intent": u["first_intent"],
                   "command": u["first_command"], "name": name, "pairs": u["pairs"], "language": "en"},
                  "record", IC.example_anchor(r_cm, s_cm, u["first_index"] + 1,
                                              pointer="pair[%d].cm" % u["first_index"]),
                  qualifiers={"namespace": "nl2bash", "name": name, "pair_count": u["pairs"],
                              "first_command": u["first_command"][:200],
                              "first_intent": u["first_intent"][:200],
                              "candidate_match": [], "reason": "no family holds a program of this name"})
        n_prop += 1
    a.unmapped = sorted(n for n in unmapped if n)
    IC.write_unmapped(SID, release, unmapped_rows)

    by_why = collections.Counter(u["why"] for u in unmapped.values())
    extra = {"pairs_total": st["pairs"], "pairs_mapped": st["pairs_mapped"],
             "pairs_unmapped": st["pairs_unmapped"], "pair_family_claims": st["pair_family"],
             "pairs_empty": st["pair_empty"], "names_mapped": len(mapped_names),
             "families": dict(fam_hits), "platform_notes": dict(note_counts),
             "unmapped_names": len([n for n in unmapped if n]),
             "unmapped_by_why": dict(by_why), "proposed_subjects": n_prop,
             "proposed_names": sorted(n for n, u in unmapped.items() if u["why"] == "unmapped_program"),
             "anchor_files": {"nl": {"file": r_nl, "sha256": s_nl, "lines": len(nl)},
                              "cm": {"file": r_cm, "sha256": s_cm, "lines": len(cm)}},
             "files_ingested": list(FILES),
             "licence_note": "data/bash only (MIT); the GPL-3.0 code tree of the repository is not ingested"}
    info = a.finish(extra=extra)
    info["manifest"] = man
    info["extra"] = extra
    return info


def run(release: str = RELEASE) -> dict:
    if load_manifest(SID, release) is None:
        fetch(release)
    return ingest(release)


if __name__ == "__main__":
    r = run()
    print(json.dumps({k: v for k, v in r.items() if k in ("claims", "added", "duplicates", "by_predicate",
                                                          "by_status", "subjects", "conflicts", "extra",
                                                          "seconds")}, indent=1)[:3000])
