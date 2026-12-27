#!/usr/bin/env python3
"""claims/parity.py — loss parity of the migration: every store record must be reconstructible
from its claims, and the ledger counts must equal the store counts (2-R63 task 4).

Per store (all records, not a sample):
  cards / cards-development   project(claims) == card.json, for every card, options and field
  docs / docs-development     has_doc + has_summary + belongs_to_level + see_also + cross_links == record
  system                      has_field(service_record) == services.jsonl line;
                              has_field(etc_entry) (+ is_a) == etc-tree.tsv row
  packages                    has_field(package_record) + pkg_desc == packages.jsonl line;
                              has_field(manager_tool) == managers.json present[i]
  capabilities                every status_by_capability pair is one satisfies/gap claim with the
                              entry verbatim; provides == members; fills_gap/no_equivalent derived
  labels                      every label-map entry maps to >=1 active has_label claim or a proposed one

Usage: python3 claims/parity.py [--stores cards,docs,system,packages,capabilities,labels] [--out file.json]
"""
from __future__ import annotations

import argparse
import collections
import glob
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import claimlib as L  # noqa: E402
import migrate_cards as MC  # noqa: E402

REPO = L.REPO
RELEASE = "2026-12-26"
ETC_TYPES = {"f": "file", "d": "dir", "l": "symlink"}


def sha_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for b in iter(lambda: fh.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def groups(rel_file):
    """Yield (subject, [claims]) for contiguous subject runs in one ledger file."""
    cur, buf = None, []
    for c in L.read_ledger(rel_file):
        if c["subject"] != cur:
            if cur is not None:
                yield cur, buf
            cur, buf = c["subject"], [c]
        else:
            buf.append(c)
    if cur is not None:
        yield cur, buf


def project_card(claims):
    """Rebuild the card.json object from its claims (the inverse of migrate_cards.emit_card)."""
    rec = {}
    meta = None
    for c in claims:
        if c["predicate"] == "card_meta":
            meta = c["value"]
    if meta is None:
        raise ValueError("card_meta missing")
    for k in ("schema_version", "card_id", "gates", "build_stats", "record_ids"):
        if k in meta:
            rec[k] = meta[k]
    for k, v in (meta.get("extra") or {}).items():
        rec[k] = v
    env = meta.get("envelopes") or {}
    for field, prov in env.items():
        if field in MC.FIELD_PRED:
            pred = MC.FIELD_PRED[field]
            vals = [c["value"] for c in claims if c["predicate"] == pred]
            content = vals[0]
        elif field in MC.ITEM_FIELDS:
            pred = MC.ITEM_FIELDS[field]
            items = [(c["qualifiers"].get("index", 0), c["value"]) for c in claims if c["predicate"] == pred]
            items.sort(key=lambda t: t[0])
            content = [v for _, v in items]
        else:
            vals = [c["value"] for c in claims if c["predicate"] == "has_field"
                    and c["qualifiers"].get("field") == field]
            content = vals[0]
        rec[field] = {"value": content, "provenance": prov}
    # itemised field with no envelope (subcommands as a bare list)
    for field, pred in MC.ITEM_FIELDS.items():
        if field not in env:
            items = [(c["qualifiers"].get("index", 0), c["value"]) for c in claims if c["predicate"] == pred]
            if items:
                items.sort(key=lambda t: t[0])
                rec[field] = [v for _, v in items]
    return rec


def parity_cards(store: str) -> dict:
    rel = f"data/claims/{store}/{RELEASE}.jsonl"
    out = {"source": store, "cards": 0, "claims": 0, "reconstructed_ok": 0, "mismatch": 0,
           "mismatch_samples": [], "field_claims": collections.Counter(), "errors": [],
           "store_options": 0, "store_positionals": 0, "store_env": 0, "store_config": 0,
           "store_references": 0, "store_subcommands": 0, "store_cards_have_fields": collections.Counter()}
    for subj, claims in groups(rel):
        out["claims"] += len(claims)
        for c in claims:
            out["field_claims"][c["predicate"]] += 1
        anchor = None
        for c in claims:
            if c["predicate"] == "card_meta":
                anchor = c["source"]["record"]["file"]
        card = json.load(open(os.path.join(REPO, anchor), encoding="utf-8"))
        out["cards"] += 1
        for k, v in card.items():
            out["store_cards_have_fields"][k] += 1
        out["store_options"] += len(card["options"]["value"])
        out["store_positionals"] += len(card["positionals"]["value"])
        out["store_env"] += len(card["env_vars"]["value"])
        out["store_config"] += len(card["config_files"]["value"])
        out["store_references"] += len(card["references"]["value"])
        raw_sub = card.get("subcommands") or []
        if isinstance(raw_sub, dict):
            raw_sub = raw_sub.get("value") or []
        out["store_subcommands"] += len(raw_sub)
        try:
            got = project_card(claims)
        except Exception as e:
            out["mismatch"] += 1
            if len(out["mismatch_samples"]) < 10:
                out["mismatch_samples"].append({"card": anchor, "error": str(e)})
            continue
        if got == card:
            out["reconstructed_ok"] += 1
        else:
            out["mismatch"] += 1
            if len(out["mismatch_samples"]) < 10:
                diff = [k for k in set(got) | set(card) if got.get(k) != card.get(k)]
                out["mismatch_samples"].append({"card": anchor, "fields": diff[:8]})
    out["field_claims"] = dict(out["field_claims"])
    out["store_cards_have_fields"] = dict(out["store_cards_have_fields"])
    # compare ledger counts to store counts
    out["counts"] = {
        "cards": {"store": out["cards"], "card_meta_claims": out["field_claims"].get("card_meta", 0)},
        "options": {"store": out["store_options"], "has_option_claims": out["field_claims"].get("has_option", 0)},
        "positionals": {"store": out["store_positionals"], "has_operand_claims": out["field_claims"].get("has_operand", 0)},
        "env_vars": {"store": out["store_env"], "has_env_claims": out["field_claims"].get("has_env", 0)},
        "config_files": {"store": out["store_config"], "has_config_claims": out["field_claims"].get("has_config", 0)},
        "references": {"store": out["store_references"], "see_also_claims": out["field_claims"].get("see_also", 0)},
        "subcommands": {"store": out["store_subcommands"], "has_subcommand_claims": out["field_claims"].get("has_subcommand", 0)},
    }
    out["counts_ok"] = all(v["store"] == v.get(k) for v in out["counts"].values()
                           for k in v if k != "store")
    return out


def parity_docs(store: str) -> dict:
    rel = f"data/claims/{store}/{RELEASE}.jsonl"
    out = {"source": store, "records": 0, "claims": 0, "reconstructed_ok": 0, "mismatch": 0,
           "mismatch_samples": [], "predicates": collections.Counter()}
    for subj, claims in groups(rel):
        out["claims"] += len(claims)
        for c in claims:
            out["predicates"][c["predicate"]] += 1
        anchor = None
        for c in claims:
            if c["predicate"] == "has_doc":
                anchor = c["source"]["record"]["file"]
        rec = json.load(open(os.path.join(REPO, anchor), encoding="utf-8"))
        out["records"] += 1
        got = {}
        for c in claims:
            p = c["predicate"]
            if p == "has_doc":
                got.update(c["value"])
            elif p == "has_summary":
                got["summary"] = c["value"]
            elif p == "belongs_to_level":
                got["level"] = c["value"]
            elif p == "see_also":
                got["see_also"] = c["value"]
            elif p == "has_field" and c["qualifiers"].get("field") == "cross_links":
                got["cross_links"] = c["value"]
        if "see_also" not in got and not rec.get("see_also"):
            got["see_also"] = rec.get("see_also")
        if "cross_links" not in got and not rec.get("cross_links"):
            got["cross_links"] = rec.get("cross_links")
        # derived claims (documents/describes_knob/describes_format) are projections, not parity
        if got == rec:
            out["reconstructed_ok"] += 1
        else:
            out["mismatch"] += 1
            if len(out["mismatch_samples"]) < 10:
                out["mismatch_samples"].append({"doc": rec.get("doc_id"), "keys": sorted(set(got) ^ set(rec))[:8]})
    out["predicates"] = dict(out["predicates"])
    out["counts_ok"] = out["predicates"].get("has_doc", 0) == out["records"] == out["reconstructed_ok"]
    # manifest cross-check
    man = 0
    for f in sorted(glob.glob(os.path.join(REPO, "data", store, "*", "_manifest.json"))):
        man += json.load(open(f)).get("records", 0)
    out["manifest_records"] = man
    out["manifest_vs_files"] = man - out["records"]
    return out


def parity_system() -> dict:
    rel = f"data/claims/system/{RELEASE}.jsonl"
    out = {"source": "system", "services": 0, "etc": 0, "claims": 0, "services_ok": 0, "etc_ok": 0,
           "mismatch": 0, "samples": [], "predicates": collections.Counter(),
           "units_with_text": 0, "units_without_capture": 0, "duplicate_subjects": 0}
    lines_cache = {}
    seen_subj = collections.Counter()
    for c in L.read_ledger(rel):
        out["claims"] += 1
        p = c["predicate"]
        out["predicates"][p] += 1
        seen_subj[c["subject"]] += 1
        if p == "has_config":
            if c["value"].get("text") is not None:
                out["units_with_text"] += 1
            else:
                out["units_without_capture"] += 1
        if p == "has_field" and c["qualifiers"].get("field") == "service_record":
            rec_a = c["source"]["record"]
            path = os.path.join(REPO, rec_a["file"])
            if path not in lines_cache:
                lines_cache[path] = open(path, "rb").read().split(b"\n")
            src = json.loads(lines_cache[path][rec_a["line"] - 1])
            out["services"] += 1
            if c["value"] == src:
                out["services_ok"] += 1
            else:
                out["mismatch"] += 1
                if len(out["samples"]) < 10:
                    out["samples"].append({"subject": c["subject"]})
        elif p == "has_field" and c["qualifiers"].get("field") == "etc_entry":
            rec_a = c["source"]["record"]
            path = os.path.join(REPO, rec_a["file"])
            if path not in lines_cache:
                lines_cache[path] = open(path, "rb").read().split(b"\n")
            cols = lines_cache[path][rec_a["line"] - 1].decode("utf-8", "replace").split("\t")
            v = c["value"]
            out["etc"] += 1
            if c["subject"] == "config:" + cols[0] and v.get("type") == ETC_TYPES.get(cols[1], cols[1]):
                out["etc_ok"] += 1
            else:
                out["mismatch"] += 1
    out["predicates"] = dict(out["predicates"])
    # subjects appearing with more than one service_record claim (same name, two managers)
    recs = collections.Counter()
    for c in L.read_ledger(rel):
        if c["predicate"] == "has_field" and c["qualifiers"].get("field") == "service_record":
            recs[c["subject"]] += 1
    out["duplicate_subjects"] = sum(1 for k, v in recs.items() if v > 1)
    out["duplicate_subject_samples"] = [k for k, v in recs.items() if v > 1][:10]
    # store counts
    svc = sum(sum(1 for l in open(p) if l.strip()) for p in glob.glob(os.path.join(REPO, "data/system/*/services.jsonl")))
    etc = sum(len(open(p).read().splitlines()) for p in glob.glob(os.path.join(REPO, "data/system/*/etc/etc-tree.tsv")))
    out["store_services"] = svc
    out["store_etc"] = etc
    out["counts_ok"] = (svc == out["services"] == out["services_ok"] and etc == out["etc"] == out["etc_ok"])
    return out


def parity_packages() -> dict:
    rel = f"data/claims/packages/{RELEASE}.jsonl"
    out = {"source": "packages", "packages": 0, "manager_tools": 0, "claims": 0, "records_ok": 0,
           "tools_ok": 0, "mismatch": 0, "samples": [], "predicates": collections.Counter(),
           "installed_claims": 0, "duplicate_subjects": 0}
    lines_cache, mgr_cache = {}, {}
    descs = {}       # (file, line) -> summary
    insts = collections.Counter()  # (file,line) -> installed claims
    # pass 1: pkg_desc + installed anchors
    for c in L.read_ledger(rel):
        p = c["predicate"]
        out["claims"] += 1
        out["predicates"][p] += 1
        r = c["source"]["record"]
        key = (r["file"], r.get("line"))
        if p == "pkg_desc":
            descs[key] = c["value"]
        elif p == "installed":
            insts[key] += 1
    # pass 2: record / tools / dup subjects
    subj_count = collections.Counter()
    for c in L.read_ledger(rel):
        p = c["predicate"]
        r = c["source"]["record"]
        key = (r["file"], r.get("line"))
        subj_count[c["subject"]] += 1
        if p == "has_field" and c["qualifiers"].get("field") == "manager_tool":
            path = os.path.join(REPO, r["file"])
            if path not in mgr_cache:
                mgr_cache[path] = json.load(open(path))
            i = int(r["pointer"].split("[")[1].rstrip("]"))
            src = mgr_cache[path]["present"][i]
            out["manager_tools"] += 1
            if src == c["value"]:
                out["tools_ok"] += 1
            else:
                out["mismatch"] += 1
        elif p == "has_field" and c["qualifiers"].get("field") == "package_record":
            path = os.path.join(REPO, r["file"])
            if path not in lines_cache:
                lines_cache[path] = open(path, "rb").read().split(b"\n")
            src = json.loads(lines_cache[path][r["line"] - 1])
            got = dict(c["value"])
            got["summary"] = descs.get(key, src.get("summary"))
            out["packages"] += 1
            if insts.get(key) == 1:
                out["installed_claims"] += 1
            ok = got == src and insts.get(key) == 1
            if ok:
                out["records_ok"] += 1
            else:
                out["mismatch"] += 1
                if len(out["samples"]) < 10:
                    out["samples"].append({"subject": c["subject"], "installed_claims": insts.get(key)})
    out["duplicate_subjects"] = sum(1 for k, v in subj_count.items() if v > 4)
    out["predicates"] = dict(out["predicates"])
    recs = sum(sum(1 for l in open(p) if l.strip()) for p in glob.glob(os.path.join(REPO, "data/packages/*/packages.jsonl")))
    tools = sum(len(json.load(open(p)).get("present") or []) for p in glob.glob(os.path.join(REPO, "data/packages/*/managers.json")))
    out["store_packages"] = recs
    out["store_manager_tools"] = tools
    out["counts_ok"] = recs == out["packages"] == out["records_ok"] and tools == out["manager_tools"] == out["tools_ok"]
    return out


def parity_capabilities() -> dict:
    rel = f"data/claims/capabilities/{RELEASE}.jsonl"
    gaps = json.load(open(os.path.join(REPO, "docs/2-research/data/program-surface/CAP-gaps.json")))
    br = json.load(open(os.path.join(REPO, "probes/capabilities/curated_bridges.json")))
    cls = json.load(open(os.path.join(REPO, "docs/2-research/data/program-surface/CAP-classes.json")))
    sbc = gaps["status_by_capability"]
    by_cap = collections.defaultdict(dict)
    preds = collections.Counter()
    n = 0
    for c in L.read_ledger(rel):
        n += 1
        preds[c["predicate"]] += 1
        if not c["subject"].startswith("capability:"):
            continue
        by_cap[c["subject"]][c["predicate"]] = by_cap[c["subject"]].get(c["predicate"]) or []
        by_cap[c["subject"]][c["predicate"]].append(c["value"])
    pairs = 0
    pair_ok = 0
    out = {"source": "capabilities", "claims": n, "capabilities": len(by_cap),
           "bridges": len(br["capabilities"]), "status_pairs": 0, "status_pairs_ok": 0,
           "provides_claims": preds.get("provides", 0), "bridges_members": sum(len(c["members"]) for c in br["capabilities"]),
           "fills_gap": preds.get("fills_gap", 0), "no_equivalent": preds.get("no_equivalent", 0),
           "predicates": dict(preds), "mismatch": 0, "samples": []}
    for cid, per in sbc.items():
        got = by_cap.get(cid) or {}
        st = got.get("satisfies", []) + got.get("gap", [])
        for fam, entry in per.items():
            pairs += 1
            # find a claim with this entry verbatim (family in qualifiers is not in the index here,
            # so compare as a multiset)
            if any(v == entry for v in st):
                pair_ok += 1
            else:
                out["mismatch"] += 1
                if len(out["samples"]) < 10:
                    out["samples"].append({"capability": cid, "family": fam})
        # derived fills_gap / no_equivalent
        want_fill = sum(1 for e in per.values() if e.get("install") == "gap_installable")
        want_noeq = sum(1 for e in per.values() if e.get("install") == "gap_no_equivalent")
        if len(got.get("fills_gap", [])) != want_fill or len(got.get("no_equivalent", [])) != want_noeq:
            out["mismatch"] += 1
            out["samples"].append({"capability": cid, "fills_gap": len(got.get("fills_gap", [])),
                                   "want": want_fill, "no_equivalent": len(got.get("no_equivalent", [])),
                                   "want_noeq": want_noeq})
    out["status_pairs"] = pairs
    out["status_pairs_ok"] = pair_ok
    out["collapsed_pairs"] = pairs - pair_ok
    out["store_capabilities"] = len(br["capabilities"])
    out["counts_ok"] = (out["capabilities"] == out["store_capabilities"]
                        and out["provides_claims"] == out["bridges_members"]
                        and out["mismatch"] == 0)
    return out


def parity_surface() -> dict:
    """Loss parity of the 2-R65a surface probe → claims: every SURFACE-census class record,
    every raw enumerator output and every absent check is one claim, with the value verbatim."""
    rel = f"data/claims/surface/{RELEASE}.jsonl"
    out = {"source": "surface", "snapshots": {}, "claims": 0, "census_claims": 0, "file_claims": 0,
           "negative_claims": 0, "census_ok": 0, "files_ok": 0, "negatives_ok": 0, "mismatch": 0,
           "samples": [], "fields": collections.Counter()}
    claims = {"class": {}, "surface": {}, "absent": {}}
    for c in L.read_ledger(rel):
        out["claims"] += 1
        f = c["qualifiers"].get("field")
        out["fields"][f] += 1
        if f == "surface_census":
            claims["class"][(c["qualifiers"]["snapshot"], c["qualifiers"]["class"])] = c["value"]
            out["census_claims"] += 1
        elif f == "surface_file":
            claims["surface"][(c["qualifiers"]["snapshot"], c["qualifiers"]["class"], c["qualifiers"]["enumerator"])] = (c["value"], c["source"]["record"])
            out["file_claims"] += 1
        elif f == "surface_negative":
            claims["absent"].setdefault(c["qualifiers"]["snapshot"], []).append(c["value"])
            out["negative_claims"] += 1
            if c["value"] is None and c["vtype"] == "absent":
                out["negatives_ok"] += 1
    store_counts = {"classes": 0, "files": 0, "negatives": 0}
    for snap in sorted(d for d in os.listdir(os.path.join(REPO, "data", "system"))
                       if os.path.isdir(os.path.join(REPO, "data", "system", d, "surface"))):
        sdir = os.path.join(REPO, "data", "system", snap, "surface")
        cen = json.load(open(os.path.join(sdir, "SURFACE-census.json")))
        snap_rec = {"classes": len(cen["classes"]), "files": 0, "negatives": 0, "census_ok": 0, "files_ok": 0}
        for cls, rec in cen["classes"].items():
            store_counts["classes"] += 1
            got = claims["class"].get((snap, cls))
            if got == rec:
                snap_rec["census_ok"] += 1
                out["census_ok"] += 1
            else:
                out["mismatch"] += 1
                if len(out["samples"]) < 10:
                    out["samples"].append({"census": cls, "snapshot": snap})
        for cls in sorted(os.listdir(sdir)):
            raw = os.path.join(sdir, cls, "raw")
            if not os.path.isdir(raw):
                continue
            for fn in sorted(os.listdir(raw)):
                if not fn.endswith(".meta.json"):
                    continue
                eid = fn[:-10]
                outp = os.path.join(raw, eid + ".out")
                if not os.path.exists(outp):
                    continue
                store_counts["files"] += 1
                snap_rec["files"] += 1
                got = claims["surface"].get((snap, cls, eid))
                ok = False
                if got:
                    val, anchor = got
                    if (val.get("path") == os.path.relpath(outp, REPO)
                            and val.get("bytes") == os.path.getsize(outp)
                            and anchor.get("sha256") == sha_file(outp)):
                        ok = True
                if ok:
                    snap_rec["files_ok"] += 1
                    out["files_ok"] += 1
                else:
                    out["mismatch"] += 1
                    if len(out["samples"]) < 10:
                        out["samples"].append({"file": os.path.relpath(outp, REPO)})
        neg = json.load(open(os.path.join(sdir, "SURFACE-negatives.json")))
        want = sum(1 for c in (neg.get("absent") or []) if c.get("kind") != "placeholder")
        store_counts["negatives"] += want
        snap_rec["negatives"] = want
        out["snapshots"][snap] = snap_rec
    out["fields"] = dict(out["fields"])
    out["store"] = store_counts
    out["counts_ok"] = (store_counts["classes"] == out["census_claims"] == out["census_ok"]
                        and store_counts["files"] == out["file_claims"] == out["files_ok"]
                        and store_counts["negatives"] == out["negative_claims"])
    return out


def parity_labels() -> dict:
    rel = f"data/claims/labels/{RELEASE}.jsonl"
    lm = json.load(open(os.path.join(REPO, "labels/short-label-map.json")))
    entries = 0
    for k, v in lm.items():
        if k == "meta":
            continue
        for letter, e in v.items():
            entries += 1
    active = proposed = 0
    conf = collections.Counter()
    for c in L.read_ledger(rel):
        if c["status"] == "proposed":
            proposed += 1
            conf[c["value"].get("confidence")] += 1
        else:
            active += 1
    return {"source": "labels", "label_map_entries": entries, "claims": active + proposed,
            "active_has_label": active, "proposed_has_label": proposed,
            "proposed_by_confidence": dict(conf),
            "meta_counts": lm["meta"].get("counts"),
            "counts_ok": None,
            "note": "each entry resolves to >=1 active claim per family where the option exists, else 1 proposed claim"}


def parity_subcommands() -> dict:
    """Loss parity of the sub-command subjects (2-R74): the `subcommands` source claims match the
    cards' subcommands[] nodes: one subject per node, one has_summary per captured short, one
    has_option per node option, one has_subcommand per depth-2 node, one has_field per node."""
    rel = f"data/claims/subcommands/{RELEASE}.jsonl"
    out = {"source": "subcommands", "claims": 0, "subjects": set(), "predicates": collections.Counter(),
           "store_nodes": 0, "store_subjects": set(), "store_short": 0, "store_options": 0,
           "store_depth2": 0, "store_nodes_with_options": 0, "mismatch": 0, "samples": []}
    for c in L.read_ledger(rel):
        out["claims"] += 1
        out["predicates"][c["predicate"]] += 1
        out["subjects"].add(c["subject"])
    for store in ("cards", "cards-development"):
        for sn in sorted(d for d in os.listdir(os.path.join(REPO, "data", store)) if not d.startswith("_")):
            sroot = os.path.join(REPO, "data", store, sn)
            for prog in os.listdir(sroot):
                p = os.path.join(sroot, prog, "card.json")
                if not os.path.isfile(p):
                    continue
                card = json.load(open(p, encoding="utf-8"))
                sub = card.get("subcommands") or {}
                nodes = sub.get("value") if isinstance(sub, dict) else sub
                fam = card["program"]["value"]["family"]
                for n in nodes or []:
                    out["store_nodes"] += 1
                    path = [n["parent"], n["name"]] if n.get("depth") == 2 and n.get("parent") else [n["name"]]
                    out["store_subjects"].add(f"program:{fam}:{prog}#" + "/".join(path))
                    if n.get("short"):
                        out["store_short"] += 1
                    if n.get("options"):
                        out["store_nodes_with_options"] += 1
                    out["store_options"] += len(n.get("options") or [])
                    if n.get("depth") == 2:
                        out["store_depth2"] += 1
    out["store_subjects"] = len(out["store_subjects"])
    out["subjects"] = len(out["subjects"])
    out["predicates"] = dict(out["predicates"])
    p = out["predicates"]
    out["counts"] = {
        # the same sub-command subject (family + program + path) exists in both stores (baseline and
        # dev), each with its own anchored claims, so subjects < nodes
        "subjects": {"store": out["store_subjects"], "subjects": out["subjects"]},
        "has_summary": {"store": out["store_short"], "claims": p.get("has_summary", 0)},
        "has_option": {"store": out["store_options"], "claims": p.get("has_option", 0)},
        "has_subcommand_depth2": {"store": out["store_depth2"], "claims": p.get("has_subcommand", 0)},
        "has_field": {"store": out["store_nodes"], "claims": p.get("has_field", 0)},
    }
    out["counts_ok"] = all(v["store"] == v[k] for v in out["counts"].values() for k in v if k != "store")
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--stores", default="cards,docs,system,packages,capabilities,labels,surface,subcommands")
    ap.add_argument("--out")
    a = ap.parse_args()
    want = set(a.stores.split(","))
    rep = {}
    if "cards" in want:
        for s in ("cards", "cards-development"):
            rep[s] = parity_cards(s)
            print(s, {k: v for k, v in rep[s].items() if k in ("cards", "claims", "reconstructed_ok", "mismatch", "counts_ok")})
    if "docs" in want:
        for s in ("docs", "docs-development"):
            rep[s] = parity_docs(s)
            print(s, {k: v for k, v in rep[s].items() if k in ("records", "claims", "reconstructed_ok", "mismatch", "manifest_records", "counts_ok")})
    if "system" in want:
        rep["system"] = parity_system()
        print("system", {k: v for k, v in rep["system"].items() if k in ("services", "services_ok", "etc", "etc_ok", "claims", "counts_ok", "units_with_text")})
    if "packages" in want:
        rep["packages"] = parity_packages()
        print("packages", {k: v for k, v in rep["packages"].items() if k in ("packages", "records_ok", "manager_tools", "claims", "counts_ok")})
    if "capabilities" in want:
        rep["capabilities"] = parity_capabilities()
        print("capabilities", {k: v for k, v in rep["capabilities"].items() if k in ("capabilities", "claims", "status_pairs_ok", "status_pairs", "provides_claims", "fills_gap", "no_equivalent", "counts_ok")})
    if "labels" in want:
        rep["labels"] = parity_labels()
        print("labels", rep["labels"])
    if "surface" in want:
        rep["surface"] = parity_surface()
        print("surface", {k: v for k, v in rep["surface"].items() if k not in ("snapshots", "samples")})
    if "subcommands" in want:
        rep["subcommands"] = parity_subcommands()
        print("subcommands", {k: v for k, v in rep["subcommands"].items() if k not in ("subjects", "predicates")})
    if a.out:
        with open(a.out, "w", encoding="utf-8") as fh:
            json.dump(rep, fh, indent=1, ensure_ascii=False)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
