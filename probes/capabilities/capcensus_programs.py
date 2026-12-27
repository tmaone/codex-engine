#!/usr/bin/env python3
"""probes/capabilities/capcensus_programs.py — the PROGRAMS landscape capability census (2-R75,
protocol 34 §4-§5).

Evidence (all read through the claim ledger, data/claims/claims.db + the JSONL slices, no doc
re-parse):
  * sub-command nodes:  claims (cards, cards-development) predicate has_subcommand — value record
                        {name, short, options[], depth, parent, has_help}        8,381 nodes
  * program synopses:   claims (cards, cards-development) predicate has_summary — the man NAME
                        line                                                     26,463 records
  * program surface:    claims (cards, cards-development) has_option / has_env / has_config
                        distinct subject sets, for the L2 rule

Method: extract(phrase) -> (verb, object) against the curated verb/object lexicons
(capcensus_src); a (verb, object) pair is owned by one designed class or is residue; a member is
(class, program, family) with its evidence entries. Level: L1 when a member exists (confirmed
token = the captured card record), L2 when the member carries a surface (sub-node options, or
the program has an option/env/config record), L3 skipped (no observed configuration).

Output: docs/2-research/data/program-surface/CAPCENSUS-programs.json (schema capcensus-programs/1)
Usage:  python3 probes/capabilities/capcensus_programs.py [--json]
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import sqlite3
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import capcensus_src as S  # noqa: E402

REPO = os.path.dirname(os.path.dirname(os.path.abspath(HERE)))
DB = os.path.join(REPO, "data", "claims", "claims.db")
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CAPCENSUS-programs.json")
CAP89 = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CAP-classes.json")
SNAPS = ["alpine-3.24-arm64-2026-12-26", "arch-arm64-2026-12-26", "debian-13-arm64-2026-12-26",
         "fedora-45-arm64-2026-12-26", "gentoo-arm64-2026-12-26", "nixos-26.11-arm64-2026-12-26",
         "opensuse-tumbleweed-arm64-2026-12-26", "ubuntu-26.04-arm64-2026-12-26", "macos-27.3-arm64-2026-12-23"]
FAMILIES = ["ubuntu", "debian", "fedora", "opensuse", "arch", "nixos", "gentoo", "alpine", "macos"]


def load_evidence():
    db = sqlite3.connect(DB)
    c = db.cursor()
    fhs = {}

    def row_json(f, off, ln):
        fh = fhs.get(f)
        if fh is None:
            fh = fhs[f] = open(os.path.join(REPO, f), "rb")
        fh.seek(off)
        return json.loads(fh.read(ln))

    subs, sums = [], []
    for subj, f, off, ln in c.execute(
            "select subject, file, offset, length from claims where predicate='has_subcommand' "
            "and source_id in ('cards','cards-development')"):
        v = row_json(f, off, ln)["value"]
        subs.append({"subject": subj, "name": v["name"], "short": v.get("short"), "depth": v.get("depth"),
                     "parent": v.get("parent"), "nopts": len(v.get("options") or []), "has_help": v.get("has_help")})
    for subj, f, off, ln in c.execute(
            "select subject, file, offset, length from claims where predicate='has_summary' "
            "and source_id in ('cards','cards-development')"):
        v = row_json(f, off, ln)["value"]
        txt = v.get("text") if isinstance(v, dict) else str(v)
        sums.append({"subject": subj, "summary": txt or ""})
    surface = {}
    for pred in ("has_option", "has_env", "has_config"):
        s = set(r[0] for r in c.execute(
            "select distinct subject from claims where predicate=? and source_id in ('cards','cards-development')", (pred,)))
        surface[pred] = s
    db.close()
    return subs, sums, surface


def parse_subject(subj):
    parts = subj.split(":")
    return (parts[1] if len(parts) > 1 else "?"), parts[2] if len(parts) > 2 else "?"


def build():
    t0 = time.time()
    subs, sums, surface = load_evidence()
    pair_class = {}
    for cl in S.CLASSES:
        for p in cl["pairs"]:
            if p in pair_class:
                raise SystemExit("pair %r owned by two classes: %s / %s" % (p, pair_class[p], cl["id"]))
            pair_class[tuple(p)] = cl["id"]
    cls_by_id = {cl["id"]: cl for cl in S.CLASSES}
    members = collections.defaultdict(dict)           # class -> (fam, prog) -> {kinds, ev, nopts}
    pair_counts = collections.Counter()
    phrases = 0
    unparsed = collections.Counter()
    residue_phrases = collections.Counter()
    node_short_missing = 0

    def consume(subject, kind, token, phrase, nopts=0):
        nonlocal phrases
        phrases += 1
        fam, prog = parse_subject(subject)
        e = S.extract(phrase)
        if e is None:
            unparsed[phrase.strip()[:60]] += 1
            return
        pair_counts[e] += 1
        cid = pair_class.get(e)
        if cid is None:
            residue_phrases["%s:%s" % e] += 1
            return
        m = members[cid].setdefault((fam, prog), {"kinds": set(), "ev": [], "nopts": 0, "surface": False})
        m["kinds"].add(kind)
        if len(m["ev"]) < 8:
            m["ev"].append({"kind": kind, "token": token, "phrase": phrase.strip()[:200]})
        m["nopts"] = max(m["nopts"], nopts)

    for s in subs:
        if not s["short"]:
            node_short_missing += 1
            continue
        consume(s["subject"], "subcommand", s["name"], s["short"], s["nopts"])
    for s in sums:
        if not s["summary"]:
            continue
        consume(s["subject"], "summary", None, s["summary"])

    classes_out = []
    neg = []
    for cl in S.CLASSES:
        cid = cl["id"]
        mem = members.get(cid, {})
        fam_members = collections.Counter()
        out_members = []
        kinds = collections.Counter()
        ev_sample = []
        for (fam, prog), m in sorted(mem.items()):
            has_surface = bool(m["nopts"] > 0 or
                               ("program:%s:%s" % (fam, prog)) in surface["has_env"] or
                               ("program:%s:%s" % (fam, prog)) in surface["has_config"])
            lvl = "L2" if has_surface else "L1"
            fam_members[fam] += 1
            for k in m["kinds"]:
                kinds[k] += 1
            toks = [e["token"] for e in m["ev"] if e["kind"] == "subcommand" and e["token"]][:6]
            out_members.append({"program": prog, "family": fam, "kinds": sorted(m["kinds"]),
                                "level": lvl, "sub_options": m["nopts"], "tokens": toks})
            for e in m["ev"][:2]:
                if len(ev_sample) < 30:
                    ev_sample.append({"program": prog, "family": fam, "kind": e["kind"],
                                      "token": e["token"], "phrase": e["phrase"][:120]})
        by_fam = {}
        for fam in FAMILIES:
            n = fam_members.get(fam, 0)
            if n == 0:
                by_fam[fam] = {"level": "L0", "members": 0}
                neg.append({"capability": cid, "family": fam,
                            "reason": "no program in the family's card set carries a %s x %s phrase in its synopsis or sub-command shorts"
                                      % (cl["verb"], cl["object"])})
            else:
                l2 = sum(1 for x in out_members if x["family"] == fam and x["level"] == "L2")
                by_fam[fam] = {"level": "L2" if l2 else "L1", "members": n, "L2": l2, "L1": n - l2}
        classes_out.append({
            "capability": cid, "verb": cl["verb"], "object": cl["object"], "definition": cl["definition"],
            "origin": cl["origin"], "merge": cl.get("merge"), "system": bool(cl.get("system")),
            "pairs": [list(p) for p in cl["pairs"]],
            "candidates": sum(pair_counts[tuple(p)] for p in cl["pairs"]),
            "members": out_members, "n_members": len(out_members),
            "evidence_sample": ev_sample,
            "n_programs": len(set(x["program"] for x in out_members)),
            "families": [f for f in FAMILIES if fam_members.get(f)],
            "kinds": dict(kinds), "by_family": by_fam,
        })

    covered = [c for c in classes_out if c["n_members"]]
    total_pairs = sum(pair_counts.values())
    mapped = sum(c["candidates"] for c in classes_out)
    census = {
        "universe": {
            "phrases": phrases, "subcommand_nodes_with_short": sum(1 for s in subs if s["short"]),
            "subcommand_nodes": len(subs), "subcommand_nodes_without_short": node_short_missing,
            "program_synopses": len(sums),
            "program_family_subjects": len(set(s["subject"] for s in subs) | set(s["subject"] for s in sums)),
            "program_names_distinct": len(set(parse_subject(s["subject"])[1] for s in subs) |
                                          set(parse_subject(s["subject"])[1] for s in sums)),
            "extracted_candidates": total_pairs, "distinct_verb_object_pairs": len(pair_counts),
            "no_verb_phrases": sum(unparsed.values()),
            "verb_lexicon": len(S.VERBS), "object_lexicon": len(S.OBJECTS),
        },
        "designed": {"classes": len(classes_out), "reuse_89": sum(1 for c in classes_out if c["origin"] == "reuse-89"),
                     "new": sum(1 for c in classes_out if c["origin"] == "new"),
                     "pairs_owned": len(pair_class)},
        "covered": {"classes": len(covered), "classes_pct": round(100.0 * len(covered) / len(classes_out), 1),
                    "members_pairs": sum(c["n_members"] for c in classes_out),
                    "programs_distinct": len(set(x["program"] for c in classes_out for x in c["members"])),
                    "programs_pct": round(100.0 * len(set(x["program"] for c in classes_out for x in c["members"])) /
                                          max(1, len(set(parse_subject(s["subject"])[1] for s in subs) |
                                                        set(parse_subject(s["subject"])[1] for s in sums))), 1),
                    "families": len(set(x["family"] for c in classes_out for x in c["members"])),
                    "candidates_mapped": mapped, "candidates_pct": round(100.0 * mapped / total_pairs, 1),
                    "phrase_pct": round(100.0 * mapped / phrases, 1)},
        "residue": {"candidate_occurrences": total_pairs - mapped,
                    "candidate_pct": round(100.0 * (total_pairs - mapped) / total_pairs, 1),
                    "distinct_pairs": len([p for p in pair_counts if p not in pair_class]),
                    "no_verb_phrases": sum(unparsed.values()),
                    "top_pairs": [{"pair": k, "count": v} for k, v in residue_phrases.most_common(25)],
                    "top_unparsed": [{"phrase": k, "count": v} for k, v in unparsed.most_common(12)]},
        "negatives": {"cells": len(neg), "classes_with_a_negative": len(set(n["capability"] for n in neg)),
                      "note": "L0 cell = the family's card set holds no program with that verb x object phrase; an evidence-negative, not a claim that no program does it"},
        "levels": {"L1": sum(1 for c in classes_out for m in c["members"] if m["level"] == "L1"),
                   "L2": sum(1 for c in classes_out for m in c["members"] if m["level"] == "L2"),
                   "L0_cells": len(neg), "L3": 0,
                   "note": "L3 not evaluated: no surface-state snapshot says a specific knob was set for these capabilities"},
    }
    # mapping to the protocol 31 curated 89
    cap89 = json.load(open(CAP89))["curated"]["capabilities"]
    ids89 = [x["capability_id"] for x in cap89]
    by89 = {x["capability_id"]: [m["name"] for m in x["members"]] for x in cap89}
    reused = [c["capability"] for c in classes_out if c["origin"] == "reuse-89"]
    merged = [{"capability": c["capability"], "merge": c["merge"]} for c in classes_out if c.get("merge")]
    map89 = {"curated_classes": len(ids89),
             "reused_ids": reused, "n_reused": len(reused),
             "merged_into": merged,
             "curated_not_reused": [i for i in ids89 if i not in reused],
             "note": "a reuse-89 class keeps the CAP id verbatim; a new class is additive (protocol 34 §1.1 collision rule). Curated classes not reused here stay defined but carry no member in this census."}
    doc = {
        "schema": "capcensus-programs/1", "round": "2-R75", "protocol": "34 (v0.1 §4-§5)",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "sources": {"ledger": "data/claims/claims.db", "predicates": ["has_subcommand", "has_summary", "has_option", "has_env", "has_config"],
                    "sources_used": ["cards", "cards-development"], "snapshots": SNAPS,
                    "candidate_source": "probes/capabilities/capcensus_src.py (T5)", "builder": "probes/capabilities/capcensus_programs.py"},
        "census": census, "classes": classes_out, "negatives": neg[0:0] and None or None,
        "negatives_list": neg, "residue": census["residue"], "map89": map89,
        "seconds": round(time.time() - t0, 1),
    }
    doc.pop("negatives", None)
    return doc


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true")
    a = ap.parse_args()
    doc = build()
    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump(doc, fh, indent=1, ensure_ascii=False)
    c = doc["census"]
    print(json.dumps({"out": os.path.relpath(OUT, REPO), "classes": c["designed"], "covered": c["covered"],
                      "residue": {k: v for k, v in c["residue"].items() if k not in ("top_pairs", "top_unparsed")},
                      "negatives": c["negatives"]["cells"], "levels": c["levels"],
                      "seconds": doc["seconds"]}, indent=1))


if __name__ == "__main__":
    main()
