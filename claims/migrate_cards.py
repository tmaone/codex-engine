#!/usr/bin/env python3
"""claims/migrate_cards.py — migrate data/cards and data/cards-development into claims (2-R63).

A ProgramCard (protocol 23, schema v1.1) is a tree of field records `{value, provenance}`.
The mapping keeps every field, so a card can be projected back from its claims without loss
(claims/parity.py does exactly that):

  card.json field   predicate                value
  schema_version/card_id/gates/build_stats/record_ids + the provenance envelope of every
  field + any unknown top-level key        card_meta   {"schema_version", "card_id", "gates",
                                            "build_stats", "record_ids", "envelopes", "extra"}
  program           is_a                    program.value   (+ derived owned_by_package / installed_at)
  synopsis          has_summary             synopsis.value
  description       has_description         description.value
  usage             has_usage               usage.value
  outcome           has_outcome             outcome.value
  options           has_option   (per item) options.value[i]
  positionals       has_operand  (per item) positionals.value[i]
  env_vars          has_env      (per item) env_vars.value[i]
  config_files      has_config   (per item) config_files.value[i]
  references        see_also     (per item) references.value[i]
  subcommands       has_subcommand (per item, vkey = the sub-command word; 2-R74) — the
                    per-subcommand SUBJECTS program:<family>:<name>#<subcmd> are written by
                    claims/migrate_subcommands.py from the same cards
  description_synth / inputs / outputs / coverage / disagreements  has_field (field=name)

Source: T1 corpus (the cards are the parsed program surface), method extracted (card provenance
method mapped parsed→extracted, inferred/deduced/pending→inferred; a pending placeholder claim
gets status `proposed`).  Anchor: data/cards/<snap>/<prog>/card.json + sha256 + pointer.

Usage: python3 claims/migrate_cards.py [--store cards|cards-development|all] [--limit N]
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
FIELD_PRED = {"program": "is_a", "synopsis": "has_summary", "description": "has_description",
              "usage": "has_usage", "outcome": "has_outcome"}
ITEM_FIELDS = {"options": "has_option", "positionals": "has_operand", "env_vars": "has_env",
               "config_files": "has_config", "references": "see_also", "subcommands": "has_subcommand"}
RESIDUAL_FIELDS = ["description_synth", "inputs", "outputs", "coverage", "disagreements"]
META_FIELDS = ["schema_version", "card_id", "gates", "build_stats", "record_ids"]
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
                  if os.path.isdir(os.path.join(root, d)) and not d.startswith("."))


def emit_card(w: L.Writer, c: dict, rel: str, fsha: str, store: str, snapshot: str, frame: str,
              aux) -> dict:
    pv = c["program"]["value"]
    family = pv["family"]
    name = pv["name"]
    subject = f"program:{family}:{name}"
    base_q = {"family": family, "snapshot": snapshot, "frame": frame, "store": store}
    counts = collections.Counter()

    def ptr(p: str) -> dict:
        return L.anchor(rel, fsha, pointer=p)

    # ---- provenance envelopes + meta
    envelopes = {}
    extra = {}
    meta = {}
    for k, v in c.items():
        if k in META_FIELDS:
            meta[k] = v
            continue
        if k in ITEM_FIELDS:
            if isinstance(v, dict) and "value" in v and "provenance" in v:
                envelopes[k] = v["provenance"]
            continue        # a bare list (subcommands) is itemised without an envelope
        if isinstance(v, dict) and "value" in v and "provenance" in v:
            envelopes[k] = v["provenance"]
        else:
            extra[k] = v
    meta["envelopes"] = {k: v for k, v in envelopes.items() if v is not None}
    if extra:
        meta["extra"] = extra
    m_method, m_conf, m_status = method_of({})
    w.add(subject, "card_meta", meta, "record", ptr("card"), "extracted", 1.0,
          dict(base_q, field="card_meta"), "active")
    counts["card_meta"] += 1

    # ---- dedicated fields
    for field, pred in FIELD_PRED.items():
        if field not in c:
            continue
        f = c[field]
        method, conf, status = method_of(f.get("provenance"))
        w.add(subject, pred, f["value"], "record", ptr(field), method, conf,
              dict(base_q, field=field), status)
        counts[pred] += 1

    # ---- residual full-record fields (fields that are envelopes with no dedicated predicate)
    for field in RESIDUAL_FIELDS:
        if field not in c or field not in envelopes:
            continue
        f = c[field]
        method, conf, status = method_of(f.get("provenance") if isinstance(f, dict) else {})
        w.add(subject, "has_field", f["value"] if isinstance(f, dict) and "value" in f else f,
              "record" if isinstance(f, (dict, list)) else "text", ptr(field), method, conf,
              dict(base_q, field=field), status)
        counts["has_field"] += 1

    # ---- itemised fields
    for field, pred in ITEM_FIELDS.items():
        if field not in c:
            continue
        f = c[field]
        fvals = f.get("value") if isinstance(f, dict) else f
        if not fvals:
            continue
        fm, fc, fs = method_of(f.get("provenance") if isinstance(f, dict) else {})
        for i, item in enumerate(fvals):
            q = dict(base_q, field=field, index=i)
            method, conf, status = fm, fc, fs
            if isinstance(item, dict) and "provenance" in item:
                method, conf, status = method_of(item["provenance"])
            vkey = None
            vtype = "record"
            if field == "options":
                q["label"] = item.get("label")
                q["forms"] = [x.get("form") for x in (item.get("forms") or [])]
                vkey = "%s\x1f%s" % (item.get("label"), ",".join(sorted(x or "" for x in q["forms"])))
                if aux is not None:
                    aux.write(json.dumps({"source_id": w.source_id, "family": family, "program": name,
                                          "label": item.get("label"),
                                          "forms": sorted(x or "" for x in q["forms"])},
                                         ensure_ascii=False) + "\n")
            elif field == "env_vars":
                q["name"] = item.get("name")
            elif field == "config_files":
                q["path"] = item.get("path")
            elif field == "references":
                vtype = "ref"
                q["ref"] = {"name": item.get("name"), "section": item.get("section")}
            elif field == "subcommands":
                q["name"] = item.get("name")
                q["depth"] = item.get("depth")
                if item.get("parent"):
                    q["parent"] = item.get("parent")
                vkey = item.get("name")
            w.add(subject, pred, item, vtype, ptr(f"{field}[{i}]"), method, conf, q, status, vkey=vkey)
            counts[pred] += 1

    # ---- derived packaging / install projections of is_a
    method, conf, status = method_of(c["program"].get("provenance"))
    owner = pv.get("owner")
    if owner:
        w.add(subject, "owned_by_package", {"family": family, "owner": owner}, "ref", ptr("program"),
              "mapped", conf, dict(base_q, field="program", derived_from="is_a"), "active")
        counts["owned_by_package"] += 1
    for path in pv.get("paths") or []:
        w.add(subject, "installed_at", path, "path", ptr("program"), "mapped", conf,
              dict(base_q, field="program", derived_from="is_a"), "active")
        counts["installed_at"] += 1
    return counts


def run(store: str, limit: int | None = None) -> dict:
    frame = "dev" if store == "cards-development" else "baseline"
    aux_path = os.path.join(L.LEDGER_ROOT, "_aux", f"cards-options-{store}.jsonl")
    os.makedirs(os.path.dirname(aux_path), exist_ok=True)
    aux = open(aux_path, "w", encoding="utf-8")
    w = L.Writer(store, RELEASE, tier="T1", licence=L.LIC["corpus"],
                 inputs={"stores": [f"data/{store}"], "protocol": "23 (ProgramCard v1.1)"})
    tot = collections.Counter()
    n_cards = 0
    snaps = snapshots(store)
    for sn in snaps:
        sroot = os.path.join(REPO, "data", store, sn)
        progs = sorted(d for d in os.listdir(sroot) if os.path.isdir(os.path.join(sroot, d)))
        for prog in progs:
            p = os.path.join(sroot, prog, "card.json")
            if not os.path.exists(p):
                continue
            raw = open(p, "rb").read()
            fsha = hashlib.sha256(raw).hexdigest()
            c = json.loads(raw)
            rel = os.path.relpath(p, REPO)
            cnt = emit_card(w, c, rel, fsha, store, sn, frame, aux)
            tot.update(cnt)
            n_cards += 1
            if limit and n_cards >= limit:
                break
        if limit and n_cards >= limit:
            break
    aux.close()
    w.inputs.update({"snapshots": snaps, "cards": n_cards, "options": tot.get("has_option", 0),
                     "positionals": tot.get("has_operand", 0), "env_vars": tot.get("has_env", 0),
                     "config_files": tot.get("has_config", 0), "references": tot.get("see_also", 0),
                     "claims_by_predicate": dict(tot)})
    info = w.finalize()
    info["cards"] = n_cards
    info["by_predicate"] = dict(tot)
    return info


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--store", default="all", choices=["cards", "cards-development", "all"])
    ap.add_argument("--limit", type=int, default=None)
    a = ap.parse_args()
    stores = ["cards", "cards-development"] if a.store == "all" else [a.store]
    for s in stores:
        info = run(s, a.limit)
        print(json.dumps(info, indent=1))


if __name__ == "__main__":
    main()
