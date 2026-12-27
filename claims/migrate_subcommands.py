#!/usr/bin/env python3
"""claims/migrate_subcommands.py — sub-command subjects into the ledger (T1, protocol 28 §8, 2-R74).

The cards carry `subcommands[]` (protocol 23 §2.16, schema v1.2): one record per captured
sub-command node.  claims/migrate_cards.py writes the program-level `has_subcommand` claims
(one per node, value = the node record verbatim).  This migrator adds the sub-command SUBJECTS
of protocol 28 §8 — `program:<family>:<name>#<subcmd>`, depth 2 joined with '/'
(`program:debian:git#history/undo`) — so the sub-command's own record is queryable directly:

  subject                      predicate        value
  program:<fam>:<name>#<sub>   has_summary      node.short (text; only when the capture gave one)
  program:<fam>:<name>#<sub>   has_option       each node option, §2.7 option record verbatim (record)
  program:<fam>:<name>#<sub>   has_subcommand   each DEPTH-2 child node record verbatim (record) —
                                                  the sub-command's own has_subcommand
  program:<fam>:<name>#<sub>   has_field        the node record minus options
                                                  (field=subcommand_record; name, short, depth,
                                                  parent, source, confirmed, has_help, confidence)

Source: `subcommands` (release 2026-12-26, T1), both card stores (qualifiers store/frame/family/
snapshot/tool/subcommand/depth/path).  Method: extracted (card provenance parsed/extracted →
extracted, deduced → inferred, pending → inferred + status `proposed`).  Anchor: the card.json
record itself (file + sha256 + pointer `subcommands.value[i]` / `.options[j]`), so every claim
traces to the card and through it to the subhelp capture.

Idempotent on claim_id.  Usage:
  python3 claims/migrate_subcommands.py [--store all|cards|cards-development] [--check]
"""
from __future__ import annotations

import argparse
import collections
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import claimlib as L  # noqa: E402

REPO = L.REPO
SOURCE = "subcommands"
RELEASE = "2026-12-26"
METHOD_MAP = {"parsed": "extracted", "extracted": "extracted", "inferred": "inferred",
              "deduced": "inferred", "pending": "inferred"}


def method_of(prov: dict) -> tuple[str, float, str]:
    m = (prov or {}).get("method", "parsed")
    method = METHOD_MAP.get(m, "extracted")
    det = (prov or {}).get("confidence_detail") or {}
    conf = det.get("score", (prov or {}).get("confidence", "medium"))
    status = "proposed" if m == "pending" else "active"
    return method, conf, status


def snapshots(store: str) -> list[str]:
    root = os.path.join(REPO, "data", store)
    return sorted(d for d in os.listdir(root)
                  if os.path.isdir(os.path.join(root, d)) and not d.startswith((".", "_")))


def node_subject(family: str, name: str, path: list[str]) -> str:
    return f"program:{family}:{name}#" + "/".join(path)


def emit_program(w: L.Writer, c: dict, rel: str, fsha: str, store: str, snapshot: str, frame: str,
                 counts: collections.Counter) -> None:
    pv = c["program"]["value"]
    family, name = pv["family"], pv["name"]
    env = c.get("subcommands") or {}
    nodes = env.get("value") if isinstance(env, dict) else env
    if not nodes:
        return
    base_q = {"family": family, "snapshot": snapshot, "frame": frame, "store": store, "tool": name}
    children: dict[tuple, list] = collections.defaultdict(list)
    for i, n in enumerate(nodes):
        if n.get("depth") == 2 and n.get("parent"):
            children[(n["parent"],)].append((i, n))

    def ptr(p: str) -> dict:
        return L.anchor(rel, fsha, pointer=p)

    for i, n in enumerate(nodes):
        path = [n["parent"], n["name"]] if n.get("depth") == 2 and n.get("parent") else [n["name"]]
        subj = node_subject(family, name, path)
        q = dict(base_q, subcommand=n["name"], depth=n.get("depth"), path="/".join(path),
                 node_subject=subj)
        method, conf, status = method_of(n.get("provenance"))
        node_ptr = f"subcommands.value[{i}]"
        short = n.get("short")
        if short:
            sm, sc, ss = method_of((n.get("field_provenance") or {}).get("short") or n.get("provenance"))
            w.add(subj, "has_summary", short, "text", ptr(node_ptr + ".short"), sm, sc,
                  dict(q, field="short"), ss)
            counts["has_summary"] += 1
        for j, o in enumerate(n.get("options") or []):
            om, oc, os_ = method_of(o.get("provenance"))
            oq = dict(q, field="subcommands.options", index=j, label=o.get("label"),
                      forms=[x.get("form") for x in (o.get("forms") or [])])
            w.add(subj, "has_option", o, "record", ptr(f"{node_ptr}.options[{j}]"), om, oc, oq, os_)
            counts["has_option"] += 1
        for j, ch in children.get((n["name"],), []):
            if n.get("depth") != 1:
                continue
            cm, cc, cs = method_of(ch.get("provenance"))
            cq = dict(q, field="subcommands.children", index=j, name=ch["name"], depth=2,
                      node_subject=node_subject(family, name, [n["name"], ch["name"]]))
            w.add(subj, "has_subcommand", ch, "record", ptr(f"subcommands.value[{j}]"), cm, cc, cq, cs)
            counts["has_subcommand"] += 1
        rec = {k: v for k, v in n.items() if k != "options"}
        w.add(subj, "has_field", rec, "record", ptr(node_ptr), method, conf,
              dict(q, field="subcommand_record"), status)
        counts["has_field"] += 1


def run(store: str) -> dict:
    """Migrate one store or 'all' (both card stores into the same source/release)."""
    if store == "all":
        a, b = _run_store("cards"), _run_store("cards-development")
        tot = collections.Counter(a.get("by_predicate") or {})
        tot.update(b.get("by_predicate") or {})
        return {"source_id": SOURCE, "release": RELEASE, "claims": b.get("claims", a.get("claims", 0)),
                "added": a.get("added", 0) + b.get("added", 0),
                "duplicates": a.get("duplicates", 0) + b.get("duplicates", 0),
                "bytes": b.get("bytes", a.get("bytes", 0)),
                "cards_with_subcommands": a.get("cards_with_subcommands", 0) + b.get("cards_with_subcommands", 0),
                "subcommand_nodes": a.get("subcommand_nodes", 0) + b.get("subcommand_nodes", 0),
                "by_predicate": dict(tot), "by_store": {"cards": a, "cards-development": b}}
    return _run_store(store)


def _run_store(store: str) -> dict:
    frame = "dev" if store == "cards-development" else "baseline"
    w = L.Writer(SOURCE, RELEASE, tier="T1", licence=L.LIC["corpus"],
                 inputs={"stores": [f"data/{store}"], "protocol": "23 §2.16 (ProgramCard v1.2), 28 §8"})
    tot = collections.Counter()
    n_cards = n_nodes = 0
    snaps = snapshots(store)
    for sn in snaps:
        sroot = os.path.join(REPO, "data", store, sn)
        for prog in sorted(d for d in os.listdir(sroot) if os.path.isdir(os.path.join(sroot, d))):
            path = os.path.join(sroot, prog, "card.json")
            if not os.path.exists(path):
                continue
            env = json.load(open(path, encoding="utf-8")).get("subcommands") or {}
            nodes = env.get("value") if isinstance(env, dict) else env
            if not nodes:
                continue
            raw = open(path, "rb").read()
            c = json.loads(raw)
            fsha = hashlib.sha256(raw).hexdigest()
            rel = os.path.relpath(path, REPO)
            emit_program(w, c, rel, fsha, store, sn, frame, tot)
            n_cards += 1
            n_nodes += len(nodes)
    info = w.finalize()
    info["store"] = store
    info["cards_with_subcommands"] = n_cards
    info["subcommand_nodes"] = n_nodes
    info["by_predicate"] = dict(tot)
    return info


def validate_new() -> dict:
    """Schema + subject + anchor + id-recompute checks over the subcommand claims just written,
    and the witness check: every subcommand subject is witnessed by a program-level
    has_subcommand claim (cards source) with the same leaf name."""
    path = os.path.join(L.LEDGER_ROOT, SOURCE, RELEASE + ".jsonl")
    preds = {"has_summary", "has_option", "has_subcommand", "has_field"}
    errs, n = [], 0
    by = collections.Counter()
    subj_class = collections.Counter()
    seen = set()
    conn = L.connect()
    wit = collections.defaultdict(set)
    for subj, vkey in conn.execute("SELECT subject, vkey FROM claims WHERE predicate='has_subcommand' "
                                   "AND subject NOT LIKE '%#%'"):
        wit[subj].add(vkey)
    conn.close()
    orphans = 0
    with open(path, "r", encoding="utf-8") as fh:
        for ln, line in enumerate(fh, 1):
            c = json.loads(line)
            n += 1
            p = c["predicate"]
            if p not in preds:
                continue
            by[p] += 1
            subj = c["subject"]
            if "#" not in subj:
                errs.append("line %d not a subcommand subject: %s" % (ln, subj))
                continue
            if c["predicate"] not in L.PREDICATES or c["vtype"] not in L.ALLOWED_VTYPES[p]:
                errs.append("line %d predicate/vtype %s/%s" % (ln, p, c["vtype"]))
            if not L.subject_ok(subj):
                errs.append("line %d bad subject %s" % (ln, subj))
            subj_class[L.subject_class(subj)] += 1
            rec = c["source"]["record"]
            af = os.path.join(REPO, rec.get("file", ""))
            if not os.path.exists(af):
                errs.append("line %d anchor file missing %s" % (ln, rec.get("file")))
            elif rec.get("sha256") != hashlib.sha256(open(af, "rb").read()).hexdigest():
                errs.append("line %d anchor sha mismatch %s" % (ln, rec.get("file")))
            vh = L.value_hash(c["value"])
            sh = L.source_hash(c["source"]["tier"], rec)
            if L.claim_id(subj, p, vh, sh) != c["claim_id"]:
                errs.append("line %d claim_id mismatch" % ln)
            if c["claim_id"] in seen:
                errs.append("line %d duplicate claim_id in file" % ln)
            seen.add(c["claim_id"])
            parent, _, suffix = subj.partition("#")
            leaf = suffix.split("/")[-1]
            if c["status"] != "proposed" and leaf not in wit.get(parent, ()):
                orphans += 1
                if len(errs) < 20:
                    errs.append("line %d subcommand subject without program-level has_subcommand witness: %s"
                                % (ln, subj))
    return {"subcommand_claims": n, "by_predicate": dict(by), "subject_class": dict(subj_class),
            "orphans": orphans, "errors": len(errs), "error_samples": errs[:10]}


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--store", default="all", choices=["cards", "cards-development", "all"])
    ap.add_argument("--check", action="store_true", help="validate only, do not write")
    a = ap.parse_args()
    out = {}
    if not a.check:
        out["migration"] = run(a.store)
        out["validation"] = validate_new()
    else:
        out["validation"] = validate_new()
    print(json.dumps(out, indent=1))
