#!/usr/bin/env python3
"""probes/capabilities/capcensus_dev.py — the DEVELOPMENT landscape capability census (2-R78,
protocol 34 §4-§5).

Evidence (all read through the claim ledger, data/claims/claims.db):
  * development tool inventory: the curated DEV_TOOLS table (capcensus_dev_src) matched to the
    development card store's program names (cards-development has_summary records) — the
    development frames' toolchain (2-R48: compilers, binutils, build systems, VCS, language
    package managers, test runners, formatters, debuggers, profilers, packagers, signers, docs)
  * dev synopses: has_summary (cards-development)
  * dev sub-command nodes: has_subcommand (cards-development) — 5,025 nodes, 2,866 with a short
  * dev options: has_option (cards-development) — option-action candidates (OPTION_ACTIONS)
  * surface for the L2 rule: has_option / has_env / has_config distinct subject sets

Method: a candidate is (a) the inventory's primary capability for a tool confirmed by the card
record, (b) a (verb, object) pair read from a synopsis or a sub-command short by extract(),
(c) a sub-command token of a dev tool (TOKEN_CLASS), (d) a curated (tool, option) action
(OPTION_ACTIONS). A pair is owned by one designed class or is residue. Level: L1 when a member
exists, L2 when the member carries a surface (sub-node options, or the program has an
option/env/config record), L0 when the family has no member, L3 not evaluated.

Output: docs/2-research/data/program-surface/CAPCENSUS-dev.json (schema capcensus-dev/1)
Usage:  python3 probes/capabilities/capcensus_dev.py [--json]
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
import capcensus_dev_src as S  # noqa: E402

REPO = os.path.dirname(os.path.dirname(os.path.abspath(HERE)))
DB = os.path.join(REPO, "data", "claims", "claims.db")
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CAPCENSUS-dev.json")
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

    sums, subs, opts = [], [], []
    for subj, f, off, ln in c.execute(
            "select subject, file, offset, length from claims where source_id='cards-development' "
            "and predicate='has_summary'"):
        v = row_json(f, off, ln)["value"]
        txt = v.get("text") if isinstance(v, dict) else str(v)
        sums.append({"subject": subj, "summary": txt or ""})
    for subj, f, off, ln in c.execute(
            "select subject, file, offset, length from claims where source_id='cards-development' "
            "and predicate='has_subcommand'"):
        v = row_json(f, off, ln)["value"]
        subs.append({"subject": subj, "name": v["name"], "short": v.get("short"),
                     "nopts": len(v.get("options") or [])})
    for subj, f, off, ln in c.execute(
            "select subject, file, offset, length from claims where source_id='cards-development' "
            "and predicate='has_option'"):
        v = row_json(f, off, ln)["value"]
        opts.append({"subject": subj, "label": v.get("label")})
    surface = {}
    for pred in ("has_option", "has_env", "has_config"):
        surface[pred] = set(r[0] for r in c.execute(
            "select distinct subject from claims where source_id='cards-development' and predicate=?", (pred,)))
    db.close()
    return sums, subs, opts, surface


def parse_subject(subj):
    parts = subj.split(":")
    return (parts[1] if len(parts) > 1 else "?"), parts[2] if len(parts) > 2 else "?"


def build():
    t0 = time.time()
    sums, subs, opts, surface = load_evidence()
    pair_class = {}
    for cl in S.CLASSES:
        for p in cl["pairs"]:
            if p in pair_class:
                raise SystemExit("pair %r owned by two classes: %s / %s" % (p, pair_class[p], cl["id"]))
            pair_class[p] = cl["id"]
    dead_pairs = sorted("%s:%s" % p for p in pair_class if p[0] not in S.VERBS)
    if dead_pairs:
        raise SystemExit("pairs whose verb is not in the lexicon: %s" % dead_pairs)

    # ---- inventory ---------------------------------------------------------
    inventory = {}                       # tool -> info
    tool_of = {}                         # (fam, prog) -> canonical tool
    inv_records = 0
    for s in sums:
        fam, prog = parse_subject(s["subject"])
        canon, explicit = S.canonical(prog)
        if canon is None:
            continue
        tool_of[(fam, prog)] = canon
        t = inventory.setdefault(canon, {"tool": canon, "role": S.DEV_TOOLS[canon][0],
                                         "primary": S.DEV_TOOLS[canon][1], "explicit": explicit,
                                         "families": [], "programs": []})
        t["families"].append(fam)
        t["programs"].append(prog)
        inv_records += 1
    for t in inventory.values():
        t["families"] = sorted(set(t["families"]), key=FAMILIES.index)
        t["n_programs"] = len(set(t["programs"]))
        t["programs"] = sorted(set(t["programs"]))[:8]
        t["present_in"] = len(t["families"])

    members = collections.defaultdict(dict)      # class -> (fam, prog) -> record
    pair_counts = collections.Counter()
    phrases = 0
    unparsed = collections.Counter()
    residue_phrases = collections.Counter()
    candidate_kinds = collections.Counter()
    tok_unparsed = collections.Counter()

    def member(cid, fam, prog, kind, token, phrase, nopts=0):
        m = members[cid].setdefault((fam, prog), {"kinds": set(), "ev": [], "nopts": 0})
        m["kinds"].add(kind)
        if len(m["ev"]) < 8:
            m["ev"].append({"kind": kind, "token": token, "phrase": (phrase or "").strip()[:200]})
        m["nopts"] = max(m["nopts"], nopts)

    def consume(subject, kind, token, phrase, nopts=0, cid_override=None):
        """lexical candidate from a phrase; returns 'mapped'|'residue'|'unparsed'|'skip'."""
        nonlocal phrases
        phrases += 1
        fam, prog = parse_subject(subject)
        if cid_override is not None:
            candidate_kinds[kind] += 1
            member(cid_override, fam, prog, kind, token, phrase, nopts)
            return "mapped"
        e = S.extract(phrase)
        if e is None:
            unparsed[phrase.strip()[:60]] += 1
            tok_unparsed[phrase.strip()[:60]] += 1
            return "unparsed"
        candidate_kinds[kind] += 1
        pair_counts[e] += 1
        cid = pair_class.get(e)
        if cid is None:
            residue_phrases["%s:%s" % e] += 1
            return "residue"
        member(cid, fam, prog, kind, token, phrase, nopts)
        return "mapped"

    # (a) inventory candidates (T5 candidate, confirmed by the card record)
    inv_candidates = 0
    inv_by_class = collections.Counter()
    for (fam, prog), canon in tool_of.items():
        prim = inventory[canon]["primary"]
        if not prim:
            continue
        inv_candidates += 1
        inv_by_class[prim] += 1
        member(prim, fam, prog, "inventory", canon, "development tool inventory: %s (%s)" % (canon, inventory[canon]["role"]))

    # (b) dev-tool synopses
    phrase_kind = collections.Counter()
    syn_text = {}
    for s in sums:
        fam, prog = parse_subject(s["subject"])
        if (fam, prog) not in tool_of:
            continue
        syn_text[(fam, prog)] = s["summary"]
        r = consume(s["subject"], "synopsis", None, s["summary"])
        phrase_kind[r] += 1

    # (c) sub-command nodes of the inventory tools: shorts through the lexicon, tokens via
    # TOKEN_CLASS (nodes of non-inventory tools belong to the programs landscape, not here)
    sub_by_tool = collections.Counter()
    tool_sub_nodes = 0
    tool_sub_short = 0
    for sb in subs:
        fam, prog = parse_subject(sb["subject"])
        canon = tool_of.get((fam, prog))
        if canon is None:
            continue
        tool_sub_nodes += 1
        if sb["short"]:
            tool_sub_short += 1
            r = consume(sb["subject"], "subcommand", sb["name"], sb["short"], sb["nopts"])
            phrase_kind[r] += 1
            sub_by_tool[canon] += 1
        if sb["name"] in S.TOKEN_CLASS.get(canon, {}):
            cid = S.TOKEN_CLASS[canon][sb["name"]]
            candidate_kinds["subcommand-token"] += 1
            member(cid, fam, prog, "subcommand-token", sb["name"],
                   sb["short"] or "sub-command token of %s" % canon, sb["nopts"])
            sub_by_tool[canon] += 1

    # (d) option-action candidates of inventory tools
    opt_seen = collections.Counter()
    for o in opts:
        fam, prog = parse_subject(o["subject"])
        canon = tool_of.get((fam, prog))
        if not canon:
            continue
        cid = S.OPTION_ACTIONS.get((canon, o["label"]))
        if not cid:
            continue
        candidate_kinds["option"] += 1
        opt_seen[(canon, o["label"])] += 1
        member(cid, fam, prog, "option", o["label"], "option --%s of %s" % (o["label"], canon))

    # ---- classes out -------------------------------------------------------
    classes_out, neg = [], []
    for cl in S.CLASSES:
        cid = cl["id"]
        mem = members.get(cid, {})
        fam_members = collections.Counter()
        out_members = []
        kinds = collections.Counter()
        ev_sample = []
        for (fam, prog), m in sorted(mem.items()):
            subj = "program:%s:%s" % (fam, prog)
            has_surface = bool(m["nopts"] > 0 or subj in surface["has_env"] or subj in surface["has_config"])
            lvl = "L2" if has_surface else "L1"
            fam_members[fam] += 1
            for k in m["kinds"]:
                kinds[k] += 1
            toks = [e["token"] for e in m["ev"] if e["kind"] in ("subcommand-token", "option", "subcommand") and e["token"]][:6]
            out_members.append({"program": prog, "family": fam, "kinds": sorted(m["kinds"]), "level": lvl,
                                "sub_options": m["nopts"], "tokens": toks,
                                "tool": tool_of.get((fam, prog), prog)})
            for e in m["ev"][:2]:
                if len(ev_sample) < 30:
                    ev_sample.append({"program": prog, "family": fam, "kind": e["kind"], "token": e["token"],
                                      "phrase": e["phrase"][:140]})
        by_fam = {}
        for fam in FAMILIES:
            n = fam_members.get(fam, 0)
            if n == 0:
                by_fam[fam] = {"level": "L0", "members": 0}
                neg.append({"capability": cid, "family": fam,
                            "reason": "no member of the development tool inventory in the %s dev card store implements %s x %s" % (fam, cl["verb"], cl["object"])})
            else:
                l2 = sum(1 for x in out_members if x["family"] == fam and x["level"] == "L2")
                by_fam[fam] = {"level": "L2" if l2 else "L1", "members": n, "L2": l2, "L1": n - l2}
        classes_out.append({
            "capability": cid, "verb": cl["verb"], "object": cl["object"], "definition": cl["definition"],
            "origin": cl["origin"], "merge": cl.get("merge"), "note": cl.get("note"),
            "pairs": [list(p) for p in cl["pairs"]],
            "inventory_candidates": inv_by_class.get(cid, 0),
            "members": out_members, "n_members": len(out_members),
            "evidence_sample": ev_sample,
            "n_programs": len(set(x["program"] for x in out_members)),
            "n_tools": len(set(x["tool"] for x in out_members)),
            "families": [f for f in FAMILIES if fam_members.get(f)],
            "kinds": dict(kinds), "by_family": by_fam,
        })

    covered = [c for c in classes_out if c["n_members"]]
    total_lex = sum(pair_counts.values())
    mapped_lex = sum(v for k, v in pair_counts.items() if k in pair_class)
    lexical_candidates = total_lex

    # cross-census pair collision: pairs whose programs-census owner differs from the dev owner
    coll = []
    pg_path = os.path.join(os.path.dirname(OUT), "CAPCENSUS-programs.json")
    if os.path.exists(pg_path):
        pg = json.load(open(pg_path))
        pg_pairs = {}
        for c in pg["classes"]:
            for p in c["pairs"]:
                pg_pairs[tuple(p)] = c["capability"]
        for p, cid in pair_class.items():
            if p in pg_pairs and pg_pairs[p] != cid:
                coll.append({"pair": "%s:%s" % p, "dev_class": cid, "programs_class": pg_pairs[p]})

    census = {
        "universe": {
            "inventory_tools": len(inventory),
            "inventory_tool_records": inv_records,          # program@family records of the inventory
            "inventory_phrases_synopses": sum(1 for k in tool_of),
            "dev_subcommand_nodes": len(subs),
            "dev_subcommand_nodes_with_short": sum(1 for s in subs if s["short"]),
            "dev_subcommand_nodes_without_short": sum(1 for s in subs if not s["short"]),
            "inventory_subcommand_nodes": tool_sub_nodes,
            "inventory_subcommand_nodes_with_short": tool_sub_short,
            "dev_options": len(opts),
            "phrases_read": phrases,
            "inventory_candidates": inv_candidates,
            "lexical_candidates": lexical_candidates,
            "candidates_total": inv_candidates + lexical_candidates + sum(
                candidate_kinds[k] for k in ("subcommand-token", "option")),
            "candidate_kinds": dict(candidate_kinds),
            "distinct_pairs": len(pair_counts),
            "no_verb_phrases": sum(unparsed.values()),
            "verb_lexicon": len(S.VERBS), "object_lexicon": len(S.OBJECTS),
            "tool_roles": dict(collections.Counter(t["role"] for t in inventory.values())),
        },
        "designed": {"classes": len(classes_out),
                     "reuse_programs": sum(1 for c in classes_out if c["origin"] == "reuse-programs"),
                     "reuse_89": sum(1 for c in classes_out if c["origin"] == "reuse-89"),
                     "new": sum(1 for c in classes_out if c["origin"] == "new"),
                     "pairs_owned": len(pair_class)},
        "covered": {"classes": len(covered), "classes_pct": round(100.0 * len(covered) / len(classes_out), 1),
                    "uncovered_classes": [c["capability"] for c in classes_out if not c["n_members"]],
                    "members": sum(c["n_members"] for c in classes_out),
                    "tools_distinct": len(set(x["tool"] for c in classes_out for x in c["members"])),
                    "programs_distinct": len(set(x["program"] for c in classes_out for x in c["members"])),
                    "families": len(set(x["family"] for c in classes_out for x in c["members"])),
                    "lexical_candidates_mapped": mapped_lex,
                    "lexical_candidates_pct": round(100.0 * mapped_lex / max(1, lexical_candidates), 1),
                    "phrase_pct": round(100.0 * mapped_lex / max(1, phrases), 1)},
        "residue": {"lexical_candidate_occurrences": lexical_candidates - mapped_lex,
                    "lexical_candidate_pct": round(100.0 * (lexical_candidates - mapped_lex) / max(1, lexical_candidates), 1),
                    "distinct_pairs": len([p for p in pair_counts if p not in pair_class]),
                    "no_verb_phrases": sum(unparsed.values()),
                    "subcommand_nodes_without_short": sum(1 for s in subs if not s["short"]),
                    "top_pairs": [{"pair": k, "count": v} for k, v in residue_phrases.most_common(25)],
                    "top_unparsed": [{"phrase": k, "count": v} for k, v in unparsed.most_common(12)]},
        "negatives": {"cells": len(neg),
                      "classes_with_a_negative": len(set(n["capability"] for n in neg)),
                      "classes_L0_everywhere": [c["capability"] for c in classes_out if not c["n_members"]],
                      "note": "L0 cell = no member of the dev tool inventory in that family's dev card store implements the class; an evidence-negative, not a claim that no tool does it"},
        "levels": {"L1": sum(1 for c in classes_out for m in c["members"] if m["level"] == "L1"),
                   "L2": sum(1 for c in classes_out for m in c["members"] if m["level"] == "L2"),
                   "L0_cells": len(neg), "L3": 0,
                   "note": "L3 not evaluated: no observed configuration record attributes a set value to a dev capability"},
        "cross_census_pair_collisions": coll,
    }
    doc = {
        "schema": "capcensus-dev/1", "round": "2-R78", "protocol": "34 (v0.1 §4-§5)",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "sources": {"ledger": "data/claims/claims.db", "source_id": "cards-development",
                    "predicates": ["has_summary", "has_subcommand", "has_option", "has_env", "has_config"],
                    "candidate_source": "probes/capabilities/capcensus_dev_src.py (T5)",
                    "builder": "probes/capabilities/capcensus_dev.py",
                    "inventory": "DEV_TOOLS (dev toolchain inventory, 2-R48 frames)"},
        "census": census, "classes": classes_out, "negatives_list": neg,
        "residue": census["residue"], "inventory": sorted(inventory.values(), key=lambda t: (-t["present_in"], t["tool"])),
        "seconds": round(time.time() - t0, 1),
    }
    return doc


def c_by_fam(c, classes_out):
    return False


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true")
    a = ap.parse_args()
    doc = build()
    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump(doc, fh, indent=1, ensure_ascii=False)
    c = doc["census"]
    print(json.dumps({"out": os.path.relpath(OUT, REPO), "universe": c["universe"], "designed": c["designed"],
                      "covered": c["covered"], "negatives": c["negatives"]["cells"], "levels": c["levels"],
                      "residue_top": c["residue"]["top_pairs"][:12], "residue_unparsed": c["residue"]["top_unparsed"][:6],
                      "seconds": doc["seconds"]}, indent=1))


if __name__ == "__main__":
    main()
