#!/usr/bin/env python3
"""claims/migrate_docs.py — migrate data/docs and data/docs-development into claims (2-R63).

A doc record (protocol 27 §4, probes/docs/parse.py) is one page.  Mapping:

  doc record fields                                        predicate          value
  doc_id, family, section, name, title_line, synopsis,     has_doc            the record minus
  description, options[], files[], environment[], stats,                      summary/level/see_also/
  provenance                                                                  cross_links
  summary                                                  has_summary        text
  level                                                    belongs_to_level   enum (program|system|development)
  see_also[]                                               see_also           list of refs (when non-empty)
  cross_links                                              has_field          cross_links verbatim
    cross_links.card / card_id   → derived documents       documents          ref program:<family>:<card>
    cross_links.knobs[]          → derived describes_knob  describes_knob     text
    cross_links.config_paths[]   → derived describes_format describes_format  path

parity: has_doc + has_summary + belongs_to_level + see_also + cross_links reconstruct the record.
describes_syscall: the parse records carry no syscall cross-link field (checked both stores), so no
such claim is emitted (reported as an open item).

Source: T1 corpus; anchor data/docs[-development]/<family>/<section>/<name>.json + sha256.
Usage: python3 claims/migrate_docs.py [--store docs|docs-development|all] [--limit N]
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
RELEASE = "2026-12-26"
KEEP_IN_HAS_DOC = None  # computed per record


def lead(r: dict) -> dict:
    return {k: v for k, v in r.items() if k not in ("summary", "level", "see_also", "cross_links")}


def emit_doc(w: L.Writer, r: dict, rel: str, sha: str, store: str, counts: collections.Counter):
    fam, sec, name = r["family"], str(r["section"]), r["name"]
    subject = f"doc:{fam}:{sec}:{name}"
    q = {"family": fam, "section": sec, "level": r.get("level"), "doc_id": r.get("doc_id"), "store": store}
    w.add(subject, "has_doc", lead(r), "record", L.anchor(rel, sha, pointer="record"), "extracted", 0.9,
          dict(q, field="record"), "active")
    counts["has_doc"] += 1
    w.add(subject, "has_summary", r.get("summary"), "text", L.anchor(rel, sha, pointer="summary"),
          "extracted", 0.8, dict(q, field="summary"), "active")
    counts["has_summary"] += 1
    w.add(subject, "belongs_to_level", r.get("level"), "enum", L.anchor(rel, sha, pointer="level"),
          "mapped", 0.95, dict(q, field="level"), "active")
    counts["belongs_to_level"] += 1
    if r.get("see_also"):
        w.add(subject, "see_also", r["see_also"], "list", L.anchor(rel, sha, pointer="see_also"),
              "extracted", 0.9, dict(q, field="see_also"), "active")
        counts["see_also"] += 1
    cl = r.get("cross_links") or {}
    w.add(subject, "has_field", cl, "record", L.anchor(rel, sha, pointer="cross_links"), "extracted", 0.9,
          dict(q, field="cross_links"), "active")
    counts["has_field"] += 1
    # derived projections of cross_links
    if cl.get("card"):
        w.add(subject, "documents", f"program:{fam}:{cl['card']}", "ref",
              L.anchor(rel, sha, pointer="cross_links.card"), "mapped", 0.9,
              dict(q, field="cross_links", card_id=cl.get("card_id"), derived_from="cross_links"), "active")
        counts["documents"] += 1
    for knob in cl.get("knobs") or []:
        if isinstance(knob, dict):
            kv = knob.get("id") or knob.get("knob") or knob.get("key") or json.dumps(knob, sort_keys=True)
            kq = dict(q, field="cross_links", derived_from="cross_links", knob=knob)
        else:
            kv = str(knob)
            kq = dict(q, field="cross_links", derived_from="cross_links")
        w.add(subject, "describes_knob", kv, "text", L.anchor(rel, sha, pointer="cross_links.knobs"),
              "mapped", 0.8, kq, "active")
        counts["describes_knob"] += 1
    for cp in cl.get("config_paths") or []:
        w.add(subject, "describes_format", str(cp), "path", L.anchor(rel, sha, pointer="cross_links.config_paths"),
              "mapped", 0.8, dict(q, field="cross_links", derived_from="cross_links"), "active")
        counts["describes_format"] += 1


def run(store: str, limit: int | None = None) -> dict:
    root = os.path.join(REPO, "data", store)
    w = L.Writer(store, RELEASE, tier="T1", licence=L.LIC["corpus-doc"],
                 inputs={"stores": [f"data/{store}"], "protocol": "27 (doc record)"})
    counts = collections.Counter()
    per_family = {}
    n = 0
    for fam in sorted(d for d in os.listdir(root) if os.path.isdir(os.path.join(root, d))):
        froot = os.path.join(root, fam)
        fn = 0
        for sec in sorted(d for d in os.listdir(froot) if os.path.isdir(os.path.join(froot, d))):
            sroot = os.path.join(froot, sec)
            for fnm in sorted(os.listdir(sroot)):
                if not fnm.endswith(".json") or fnm == "_manifest.json":
                    continue        # section dirs hold doc records only, including names like _exit, __clone2
                p = os.path.join(sroot, fnm)
                raw = open(p, "rb").read()
                sha = hashlib.sha256(raw).hexdigest()
                r = json.loads(raw)
                emit_doc(w, r, os.path.relpath(p, REPO), sha, store, counts)
                n += 1
                fn += 1
                if limit and n >= limit:
                    break
            if limit and n >= limit:
                break
        per_family[fam] = fn
        if limit and n >= limit:
            break
    w.inputs.update({"records": n, "per_family": per_family, "claims_by_predicate": dict(counts)})
    info = w.finalize()
    info.update({"records": n, "by_predicate": dict(counts)})
    return info


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--store", default="all", choices=["docs", "docs-development", "all"])
    ap.add_argument("--limit", type=int, default=None)
    a = ap.parse_args()
    stores = ["docs", "docs-development"] if a.store == "all" else [a.store]
    for s in stores:
        print(json.dumps(run(s, a.limit), indent=1))


if __name__ == "__main__":
    main()
