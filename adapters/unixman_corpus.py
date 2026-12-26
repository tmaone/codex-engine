#!/usr/bin/env python3
"""adapters/unixman_corpus.py — T7 adapter: UnixMan Corpus → intent_example / has_example (2-R66d).

Source: the UnixMan Corpus of Richardson & Kuhn (LREC 2014, "UnixMan Corpus: A Resource for
Language Learning in the Unix Domain"), published as research data in `yakazimir/Code-Datasets`
under `data/unixman/` at a pinned commit:

    unixman.e        11,484 English descriptions (lower-cased, detokenised), one per line
    unixman.f        11,484 command representations, line-aligned with unixman.e
    data_info.txt    the authors' split statistics

**The release carries the commands tokenised** (arguments and flags turned into typed words:
`top` → `snmpnetstat -v options -c options -cp protocol agent`, `reindexdb dbname=test` →
`reindexdb dbname test`).  The tokenised form is stored verbatim and flagged: record field
`command_form: "tokenized"`, qualifier `command_form` on every claim.  The original command
strings are not in this release (`rank_list_orig.txt` is a per-command-slot ranking list, not
line-aligned with the descriptions).

**Licence: none stated** — the Code-Datasets repository has no LICENSE file and the LREC paper
states no licence.  Protocol 28 §6.3 (owner rule 2026-12-25): licence gates shipping, never
evaluation — the text is ingested for evaluation with the licence column recording
"no licence stated"; do not bundle the text until the authors confirm a licence.

Mapping: the invoked program = the first command word of the tokenised command
(`intent_corpus.leading_program`, flags skipped) → `program:<family>:<name>` for every family
holding it: `intent_example` (the description, anchored on the .e line) and `has_example`
(record {corpus, index, intent, command, command_form, language}, anchored on the .f line).
Because the commands are typed skeletons the leading word is often a command *type* rather
than a program (`alter`, `name`, `filename`) → those pairs are **not** proposed as subjects;
they are listed in `_unmapped.jsonl`.
"""
from __future__ import annotations

import collections
import json
import os

from common import (Adapter, LICENCES, RELEASE, build_manifest, load_manifest, read_lines, rel, save_manifest,
                    sha256_file, source_dir, stage_url, program_subject)
import intent_corpus as IC

SID = "unixman"
SPEC = LICENCES[SID]
POLICY = IC.policy(SID, propose=False)
REPO = "yakazimir/Code-Datasets"
PINNED_COMMIT = "c2233baf0d2a266b6567fbdb99671d604925759c"   # master head 2018-09-20
RAW = "https://raw.githubusercontent.com/%s/%%s/data/unixman/%%s" % REPO
FILES = ("unixman.e", "unixman.f", "data_info.txt")
CITATION = ("Richardson, K. & Kuhn, J. (2014). UnixMan Corpus: A Resource for Language Learning in the "
            "Unix Domain. LREC 2014, pp. 2985-2989. https://aclanthology.org/L14-1635/")


def fetch(release: str = RELEASE) -> dict:
    d = source_dir(SID, release)
    man0 = load_manifest(SID, release)
    commit = (man0 or {}).get("inputs", {}).get("commit") or IC.github_head(REPO, "master") or PINNED_COMMIT
    files = []
    for name in FILES:
        url = RAW % (commit, name)
        rec = stage_url(SID, release, name, url, note="UnixMan data/unixman @ %s" % commit[:12])
        rec["url"] = url
        files.append(rec)
    nl = read_lines(os.path.join(d, "unixman.e"))
    cm = read_lines(os.path.join(d, "unixman.f"))
    manifest = build_manifest(SPEC, files, "https://github.com/%s/tree/%s/data/unixman" % (REPO, commit),
                              release=release, subject_policy=POLICY,
                              extra={"commit": commit, "upstream": "https://github.com/%s" % REPO,
                                     "citation": CITATION,
                                     "pair_lines": {"unixman.e": len(nl), "unixman.f": len(cm)},
                                     "licence_note": "no LICENSE file in the repository; licence not stated",
                                     "command_form": "tokenized (as released)"})
    save_manifest(SID, release, manifest)
    return manifest


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    p_e, p_f = os.path.join(d, "unixman.e"), os.path.join(d, "unixman.f")
    r_e, r_f = rel(p_e), rel(p_f)
    s_e, s_f = sha256_file(p_e), sha256_file(p_f)
    e_lines, f_lines = read_lines(p_e), read_lines(p_f)
    if e_lines and e_lines[-1] == "":
        e_lines.pop()
    if f_lines and f_lines[-1] == "":
        f_lines.pop()

    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "commit": man.get("inputs", {}).get("commit"), "command_form": "tokenized"})
    nf = IC.name_families(a.program_universe())
    known = set(nf)

    st = collections.Counter()
    fam_hits = collections.Counter()
    mapped_names = set()
    unmapped_names: dict[str, dict] = {}
    unmapped_rows: list[dict] = []
    for i, (intent_raw, cmd_raw) in enumerate(zip(e_lines, f_lines)):
        intent, tokens = intent_raw.strip(), cmd_raw.strip()
        if not intent or not tokens:
            st["pair_empty"] += 1
            continue
        st["pairs"] += 1
        name = IC.leading_program(tokens, known)
        fams = IC.families_for(nf, name)
        if not fams:
            st["pairs_unmapped"] += 1
            why = IC.what_is(name)
            u = unmapped_names.setdefault(name or "", {"name": name, "pairs": 0, "first_index": i,
                                                       "first_intent": intent, "first_command": tokens, "why": why})
            u["pairs"] += 1
            unmapped_rows.append({"index": i, "e_line": i + 1, "f_line": i + 1, "program": name,
                                  "why": why, "intent": intent[:200], "command_tokens": tokens[:200]})
            continue
        st["pairs_mapped"] += 1
        st["pair_family"] += len(fams)
        mapped_names.add(name)
        for fam in fams:
            fam_hits[fam] += 1
            subj = program_subject(fam, name)
            base = {"family": fam, "corpus": SID, "language": "en", "index": i, "program": name,
                    "e_line": i + 1, "f_line": i + 1, "command_form": "tokenized"}
            a.emit(subj, "intent_example", intent, "text",
                   IC.example_anchor(r_e, s_e, i + 1, pointer="pair[%d].e" % i),
                   "extracted", 0.75, dict(base, command=tokens))
            a.emit(subj, "has_example",
                   {"corpus": SID, "index": i, "intent": intent, "command": tokens,
                    "command_form": "tokenized", "language": "en"},
                   "record", IC.example_anchor(r_f, s_f, i + 1, pointer="pair[%d].f" % i),
                   "extracted", 0.75, dict(base))
    a.unmapped = sorted(n for n in unmapped_names if n)
    IC.write_unmapped(SID, release, unmapped_rows)

    extra = {"pairs_total": st["pairs"], "pairs_mapped": st["pairs_mapped"],
             "pairs_unmapped": st["pairs_unmapped"], "pairs_empty": st["pair_empty"],
             "pair_family_claims": st["pair_family"], "names_mapped": len(mapped_names),
             "families": dict(fam_hits),
             "unmapped_names": len([n for n in unmapped_names if n]),
             "unmapped_by_why": dict(collections.Counter(u["why"] for u in unmapped_names.values())),
             "proposed_names": 0,
             "propose_note": "not proposed: the released commands are tokenised typed skeletons, so the leading "
                             "word is often a command type (alter, name, filename), not a program name",
             "command_form": "tokenized (as released; original strings not in the release)",
             "anchor_files": {"e": {"file": r_e, "sha256": s_e, "lines": len(e_lines)},
                              "f": {"file": r_f, "sha256": s_f, "lines": len(f_lines)}},
             "citation": CITATION, "licence_status": "unstated"}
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
