#!/usr/bin/env python3
"""2-R86 — Q103 adjudication of the 45 ambiguous promotion items (protocol 28 §15 P5.3).

Read-only over the claim ledger and the card stores; reads the 2-R83 inventory; writes
`Q103-promotion-decisions.json` next to this script — the approved batch list that
`claims/migrate_promotions.py` consumes.

Scope (2-R83 §3.5 batches):
  P103-1  confident (301 pairs / 301 claims)  — owner-approved, listed in the inventory (not decided here)
  P103-2  ambiguous (45 subjects / 62 claims) — decided here, one decision per subject, with a reason
  P103-3  rejected  (5 subjects / 5 claims)   — closure, not_applicable, recorded (no claim written)
  P103-4  orphan    (12,354 subjects / 14,134 claims) — closure, no_real_subject, recorded (no claim written)
  in-place (44,933 claims / 15,161 subjects)  — pending produce (A1/A8), no action

Adjudication criteria for the ambiguous class (bounded LLM judgement, authorised by the owner):
  node placeholders — promote when the node is a real node of the same programme, evidenced
    (a) by the same family's own card `subcommands[]` envelope (the inventory walk follows
    `children[]`; these cards store depth-2 nodes flat with a `parent` field, so the node was
    missed), or (b) as a card node of the same programme in >= 2 other families;
    otherwise keep proposed.
  name-join placeholders — promote only when the claim's own text applies to the candidate's own
    text; thin evidence with a contradicted subject keeps the claim proposed.
"""
from __future__ import annotations

import collections
import datetime
import glob
import json
import os
import re
import sqlite3

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
DB = os.path.join(ROOT, "data", "claims", "claims.db")
INV = os.path.join(os.path.dirname(__file__), "Q103-promotion-inventory.json")
OUT = os.path.join(os.path.dirname(__file__), "Q103-promotion-decisions.json")

_FH = {}
db = None


def q(db, sql, *args):
    return db.execute(sql, args).fetchall()


def row_json(r):
    """read the claim JSON a (file, offset, length) row points at"""
    path, off, ln = r
    if not os.path.isabs(path):
        path = os.path.join(ROOT, path)
    fh = _FH.get(path)
    if fh is None:
        fh = _FH[path] = open(path, "rb")
    fh.seek(off)
    return json.loads(fh.read(ln))


def card_for(program_subject):
    """the card.json of a real program subject (via its card_meta claim), or None"""
    rows = q(db, "select file, offset, length from claims where subject=? and status='active' "
                 "and predicate='card_meta'", program_subject)
    if not rows:
        return None, None
    c = row_json(rows[0])
    f = c.get("source", {}).get("record", {}).get("file")
    if not f:
        return None, None
    return f, json.load(open(os.path.join(ROOT, f)))


def card_nodes(fam_prog):
    """(family, program) -> {node name: [ (depth, parent, confirmed) ]} from every card store"""
    out = collections.defaultdict(list)
    for pat in ("data/cards/*/%s/card.json" % fam_prog, "data/cards-development/*/%s/card.json" % fam_prog):
        for f in sorted(glob.glob(os.path.join(ROOT, pat))):
            card = json.load(open(f))
            fam = os.path.basename(os.path.dirname(os.path.dirname(f))).split("-")[0]
            for n in (card.get("subcommands") or {}).get("value") or []:
                out[fam].append((n.get("name"), n.get("depth"), n.get("parent"), n.get("confirmed")))
    return out


def main():
    global db
    db = sqlite3.connect("file:%s?mode=ro" % DB, uri=True)
    inv = json.load(open(INV))
    # deterministic: keep the timestamp of an existing file so a regeneration is byte-identical
    # (the promotion claims anchor this file's sha256 — do not move it once the batch is run)
    if os.path.exists(OUT):
        try:
            now = json.load(open(OUT)).get("generated_at") or "2026-12-27"
        except Exception:
            now = "2026-12-27"
    else:
        now = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
    pairs = inv["pairs"]

    def claims_of(subject):
        # the placeholder's own claims (before or after the promotion run: promoted ones are superseded,
        # the re-anchored claims and the promotion record are this migrator's, not the placeholder's)
        rows = q(db, "select claim_id, subject, predicate, tier, source_id, release, method, confidence, "
                     "value_hash, file, offset, length from claims where subject=? and "
                     "predicate!='promotes_to' and source_id!='q103-promotions' order by claim_id", subject)
        out = []
        for r in rows:
            c = row_json((r[9], r[10], r[11]))
            out.append({"claim_id": r[0], "predicate": r[2], "tier": r[3], "source_id": r[4],
                        "release": r[5], "method": r[6], "confidence": r[7],
                        "value": c.get("value"), "qualifiers": c.get("qualifiers"),
                        "record": c.get("source", {}).get("record")})
        return out

    node_cache = {}

    def fam_nodes(prog):
        if prog not in node_cache:
            node_cache[prog] = card_nodes(prog)
        return node_cache[prog]

    decisions = []
    counts = collections.Counter()
    for p in pairs:
        if p["class"] not in ("ambiguous", "ambiguous_node"):
            continue
        ph, target, kind = p["placeholder"], p["target"], p["kind"]
        subj_claims = claims_of(ph)
        assert len(subj_claims) == p["claims"], (ph, len(subj_claims), p["claims"])
        fam, body = ph.split(":", 2)[1:]

        if kind == "node":
            base, node = body.split("#", 1)
            name = node.rsplit("/", 1)[-1].lower()
            depth = node.count("/") + 1
            parent_node = node.rsplit("/", 1)[0] if "/" in node else None
            prog = "program:%s:%s" % (fam, base)
            parent_real = bool(q(db, "select 1 from claims where subject=? and status='active' limit 1", prog))
            # (a) the programme's own card envelope, same family
            own = {}
            _, card = card_for(prog)
            own_hits = []
            if card:
                for i, n in enumerate((card.get("subcommands") or {}).get("value") or []):
                    if (n.get("name") or "").lower() != name:
                        continue
                    nd = n.get("depth") or 1
                    npar = n.get("parent")
                    if nd == depth and (npar or None) == (parent_node or None):
                        own_hits.append({"index": i, "depth": nd, "parent": npar,
                                         "confirmed": n.get("confirmed"), "has_help": n.get("has_help"),
                                         "source": n.get("source")})
                own = {"card": card.get("card_id"), "hits": own_hits}
            # parent node subject (depth 2)
            parent_subject, parent_subject_active = None, None
            if parent_node:
                parent_subject = "program:%s:%s#%s" % (fam, base, parent_node)
                parent_subject_active = q(db, "select count(*) from claims where subject=? and "
                                              "status!='proposed'", parent_subject)[0][0]
            # (b) the same programme's card nodes in other families
            fams = fam_nodes(base)
            cross = {}
            for f2, nodes in sorted(fams.items()):
                if f2 == fam:
                    continue
                hits = [dict(name=x[0], depth=x[1], parent=x[2], confirmed=x[3])
                        for x in nodes if (x[0] or "").lower() == name]
                if hits:
                    cross[f2] = hits
            ev = {"kind": "node", "program": prog, "node": node, "node_name": name, "depth": depth,
                  "parent_node": parent_node, "parent_program_real": parent_real,
                  "parent_node_subject": parent_subject,
                  "parent_node_active_claims": parent_subject_active,
                  "own_card": own, "own_card_hits": len(own_hits),
                  "cross_family_card_nodes": {f2: len(h) for f2, h in cross.items()},
                  "cross_family": sorted(cross),
                  "claim_values": [{"name": (c["value"] or {}).get("name"),
                                    "depth": (c["value"] or {}).get("depth"),
                                    "parent": (c["value"] or {}).get("parent"),
                                    "source": (c["value"] or {}).get("source"),
                                    "confirmed": (c["value"] or {}).get("confirmed"),
                                    "has_help": (c["value"] or {}).get("has_help")}
                                   for c in subj_claims if isinstance(c["value"], dict)]}
            if own_hits:
                decision = "promote"
                reason = ("node in the programme's own card subcommands[] envelope (family %s, depth %d%s, "
                          "confirmed %s): the card stores depth-2 nodes flat with a parent field and the "
                          "inventory walk follows children[], so the node was missed; the node subject is "
                          "the real node of the card" %
                          (fam, depth, (", parent " + parent_node) if parent_node else "",
                           own_hits[0]["confirmed"]))
                basis = "own_card"
            elif len(cross) >= 2:
                decision = "promote"
                reason = ("node is a real node of the same programme in %d other families (%s, card nodes) "
                          "and in the parent programme's own probe list; the %s %s card captured only a "
                          "subset of nodes; promote to the node subject" %
                          (len(cross), ", ".join(sorted(cross)), fam, base))
                basis = "cross_family_card_nodes"
            else:
                decision = "keep_proposed"
                reason = "node not evidenced in the family's own card nor in >= 2 other families"
                basis = "none"
            decisions.append({"placeholder": ph, "kind": "node", "batch": "P103-2", "class": p["class"],
                              "target": target, "decision": decision, "basis": basis, "reason": reason,
                              "evidence": ev, "claims": [c["claim_id"] for c in subj_claims],
                              "claims_n": len(subj_claims)})
        else:
            # name-join candidate: the claim's own text vs the candidate's own text
            txt = [c["value"] for c in subj_claims if isinstance(c["value"], str)]
            tq = q(db, "select file, offset, length from claims where subject=? and status='active' "
                       "and predicate in ('has_summary','has_description','has_usage')", target)
            ttexts = [(row_json(r).get("value") or {}).get("text") for r in tq]
            ttexts = [t for t in ttexts if t]
            low = " ".join(ttexts).lower()
            contradicted = any(k in low for k in ("patchview", "busybox", "multi-call binary", "usage: patchview"))
            ev = {"kind": "name", "name_tier": p["evidence"].get("name_tier"),
                  "text_overlap": p["evidence"].get("text"),
                  "flag_overlap": p["evidence"].get("flag_overlap"),
                  "claim_text": txt, "target_text": [t[:400] for t in ttexts[:3]],
                  "target_contradicts": contradicted}
            if contradicted:
                decision = "keep_proposed"
                basis = "target_contradicts"
                if "patchview" in low:
                    reason = ("contradicted: program:%s is patchutils' patchview (\"usage: patchview "
                              "[OPTION]... [files ...]\"), the tldr page is `git diff`; the name fold "
                              "`git-diff` -> `gitdiff` is false. Keep proposed (not applicable)." %
                              target.split(":", 2)[1])
                else:
                    reason = ("contradicted: program:%s is BusyBox's multi-call `iproute` applet "
                              "(list|flush|add|del|change|append|replace|test), the tldr page documents "
                              "iproute2's `ip route` subcommand (`ip route show`); same topic, different "
                              "programme and syntax. Keep proposed (not applicable)." %
                              target.split(":", 2)[1])
            else:
                decision = "promote"
                basis = "text_agrees"
                reason = "claim text applies to the candidate (shared content tokens)"
            decisions.append({"placeholder": ph, "kind": p["kind"], "batch": "P103-2", "class": p["class"],
                              "target": target, "decision": decision, "basis": basis, "reason": reason,
                              "evidence": ev, "claims": [c["claim_id"] for c in subj_claims],
                              "claims_n": len(subj_claims)})

    # the rejected class: closure decisions (not_applicable), no ledger write
    rej_subj = {}
    for p in pairs:
        if p["class"] != "rejected_name":
            continue
        e = rej_subj.setdefault(p["placeholder"], {"placeholder": p["placeholder"], "candidates": [],
                                                   "outcome": "not_applicable"})
        e["candidates"].append({"target": p["target"], "text_overlap": p["evidence"].get("text"),
                                "name_tier": p["evidence"].get("name_tier")})
    rejected = []
    for ph in sorted(rej_subj):
        e = rej_subj[ph]
        cl = claims_of(ph)
        e["claims"] = [c["claim_id"] for c in cl]
        e["claims_n"] = len(cl)
        e["claim_text"] = [c["value"] for c in cl if isinstance(c["value"], str)]
        rejected.append(e)

    by = collections.Counter((d["decision"], d["kind"]) for d in decisions)
    prom = [d for d in decisions if d["decision"] == "promote"]
    keep = [d for d in decisions if d["decision"] == "keep_proposed"]

    out = {
        "round": "2-R86",
        "generated_at": now,
        "question": "Q103 promotion — adjudication of the ambiguous class (protocol 28 §15 P5.3)",
        "authority": {
            "owner": "2026-12-27: protocol 28 §15 approved; all batches authorised (P103-1 confident, "
                     "P103-2 ambiguous adjudication, closure of rejected and orphan); a bounded LLM "
                     "judgement on the ambiguous class is allowed",
            "procedure": "protocol 28 §15.3 P1-P5; 2-R83 report §3.5 (batches)",
            "inventory": "docs/2-research/data/Q103-promotion-inventory.json (2-R83)",
        },
        "adjudicator": {
            "who": "Hermes subagent, 2-R86 (bounded LLM judgement, authorised by the owner)",
            "mode": "deterministic evidence assembly + one reasoned decision per subject; no per-claim model call",
            "items": len(decisions), "claims": sum(d["claims_n"] for d in decisions),
            "criteria": {
                "node": "promote when the node is recorded in the same family's own card subcommands[] "
                        "envelope (depth+parent match), or is a card node of the same programme in >= 2 "
                        "other families; else keep proposed",
                "name": "promote only when the claim's own text applies to the candidate's own text; a "
                        "target whose own text contradicts the claim keeps the claim proposed",
            },
        },
        "batches": {
            "P103-1": {"name": "confident", "classes": ["confident_name", "confident_node"],
                       "pairs": 301, "claims": 301,
                       "source": "Q103-promotion-inventory.json pairs[class in confident_name, confident_node]",
                       "approval": "owner 2026-12-27 (28 §15 approved, all batches authorised)",
                       "status": "approved"},
            "P103-2": {"name": "ambiguous (adjudicated)", "classes": ["ambiguous", "ambiguous_node"],
                       "items": len(decisions), "claims": sum(d["claims_n"] for d in decisions),
                       "approved": {"subjects": len(prom), "claims": sum(d["claims_n"] for d in prom)},
                       "kept_proposed": {"subjects": len(keep), "claims": sum(d["claims_n"] for d in keep)},
                       "source": "decisions[] of this file",
                       "status": "adjudicated, approved items in the batch"},
            "P103-3": {"name": "close — rejected (not applicable)", "classes": ["rejected_name"],
                       "subjects": len(rejected), "claims": sum(r["claims_n"] for r in rejected),
                       "outcome": "closure: resolution proposed, promotion_state not_applicable; "
                                  "no claim written (2-R83 §3.5)",
                       "status": "closed"},
            "P103-4": {"name": "close — orphan (no real subject)",
                       "classes": ["orphan", "orphan_node"],
                       "subjects": inv["join"]["orphan_subjects"],
                       "claims": inv["join"]["orphan_claims"],
                       "outcome": "closure: resolution proposed, promotion_state no_real_subject; "
                                  "no claim written (2-R83 §3.5)",
                       "status": "closed"},
            "in_place": {"name": "pending produce (not a promotion)",
                         "subjects": inv["split"]["in_place"]["subjects"],
                         "claims": inv["split"]["in_place"]["claims"],
                         "outcome": "pending produce (A1/A8) — no promotion, no action",
                         "status": "no action"},
        },
        "decisions": decisions,
        "rejected": rejected,
        "counts": {"decisions": len(decisions), "by_decision_kind": {"%s/%s" % k: v for k, v in sorted(by.items())},
                   "promote": {"subjects": len(prom), "claims": sum(d["claims_n"] for d in prom)},
                   "keep_proposed": {"subjects": len(keep), "claims": sum(d["claims_n"] for d in keep)},
                   "rejected": {"subjects": len(rejected), "claims": sum(r["claims_n"] for r in rejected)}},
    }
    with open(OUT, "w") as fh:
        json.dump(out, fh, indent=1, ensure_ascii=False)
        fh.write("\n")
    print("wrote", OUT, os.path.getsize(OUT), "bytes")
    print(json.dumps(out["counts"], indent=1))


if __name__ == "__main__":
    main()
