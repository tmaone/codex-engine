#!/usr/bin/env python3
"""cards/check_cards.py — independent validation + per-family stats for the built card store.

Reads data/cards/<snapshot>/<name>/{card.json,fields/*.json,provenance.jsonl} and checks, per card:
  * card.json validates against schemas/program-card.schema.json (Draft 2020-12)
  * every required field record exists (fields/<field>.json), has a record_id, and depends on
    the program record (record DAG integrity)
  * the merged view in card.json equals the field record's value (no drift between views)
  * provenance.jsonl is present and every line carries record_id/outcome/gate shape

Prints a per-family table (cards, valid, invalid, options, G8 span, G8 description, description
short_of_target, per-field record counts) and cross-checks _build_stats.json / _gates.json.
Writes the summary to --json when given.

Usage:
  python3 cards/check_cards.py [--root data/cards] [--no-schema] [--json OUT] [--quiet]
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
SCHEMA_PATH = os.path.join(REPO, "schemas", "program-card.schema.json")

REQUIRED_FIELDS = ["program", "synopsis", "description", "description_synth", "usage", "inputs",
                   "outputs", "options", "positionals", "outcome", "references", "coverage",
                   "disagreements"]
OPTIONAL_FIELDS = ["undocumented_candidates", "config_files", "env_vars", "subcommands"]
# fields that appear in the merged card.json view
MERGED_FIELDS = ["program", "synopsis", "description", "description_synth", "usage", "inputs",
                 "outputs", "options", "positionals", "outcome", "references", "coverage",
                 "config_files", "env_vars", "subcommands"]
# additive v1.1 fields (protocol 23 §2.14/§2.15, 2-R41): required from a v1.1 card onwards
V11_FIELDS = ["config_files", "env_vars"]
# additive v1.2 field (protocol 23 §2.16, 2-R74): required from a v1.2 card onwards
V12_FIELDS = ["subcommands"]


def check_card(cdir, validator, schema):
    """Return (errors, info) for one card directory."""
    errs = []
    info = {"fields": set(), "prov_lines": 0}
    p = os.path.join(cdir, "card.json")
    if not os.path.isfile(p):
        return ["missing card.json"], info
    try:
        card = json.load(open(p, encoding="utf-8"))
    except Exception as e:
        return [f"card.json unreadable: {e!r}"], info
    if validator is not None:
        for e in validator.iter_errors(card):
            errs.append(f"schema: {e.message[:160]} at {'/'.join(map(str, e.absolute_path))[:80]}")
    fdir = os.path.join(cdir, "fields")
    recs = {}
    for f in REQUIRED_FIELDS + OPTIONAL_FIELDS:
        fp = os.path.join(fdir, f"{f}.json")
        if not os.path.isfile(fp):
            if f in REQUIRED_FIELDS:
                errs.append(f"missing field record: {f}")
            continue
        info["fields"].add(f)
        try:
            rec = json.load(open(fp, encoding="utf-8"))
        except Exception as e:
            errs.append(f"field {f} unreadable: {e!r}")
            continue
        recs[f] = rec
        for k in ("record_id", "value", "provenance", "versions", "depends_on"):
            if k not in rec:
                errs.append(f"field {f} record missing {k}")
    if card.get("schema_version") in ("1.1", "1.2"):
        for f in V11_FIELDS:
            if f not in recs:
                errs.append(f"v1.1 card missing additive field record: {f}")
            elif f not in card:
                errs.append(f"v1.1 card.json missing additive field: {f}")
    if card.get("schema_version") == "1.2":
        for f in V12_FIELDS:
            if f not in recs:
                errs.append(f"v1.2 card missing additive field record: {f}")
            elif f not in card:
                errs.append(f"v1.2 card.json missing additive field: {f}")
    # record DAG: program is the root (depends only on "sources:*" records); every other record
    # lists the program record (record: "program", record_id: <sha256>) in its depends_on
    prog_id = (recs.get("program") or {}).get("record_id")
    ids = {r.get("record_id") for r in recs.values() if r.get("record_id")}
    if len(ids) != len(recs):
        errs.append("record_id not unique per card")

    def _deps(r):
        out = []
        for d in r.get("depends_on") or []:
            out.append(d if isinstance(d, dict) else {"record": str(d)})
        return out

    for f, r in recs.items():
        deps = _deps(r)
        if not deps:
            errs.append(f"field {f} has no depends_on")
            continue
        if f == "program":
            if any(not str(d.get("record", "")).startswith("sources:") for d in deps):
                errs.append("program record must depend only on sources")
        elif not any(d.get("record") == "program" and d.get("record_id") == prog_id for d in deps):
            errs.append(f"field {f} does not depend on program record")
    # merged view equals field records
    for f in MERGED_FIELDS:
        if f not in recs:
            continue
        if f not in card:
            errs.append(f"card.json missing field {f}")
        elif card[f].get("value") != recs[f].get("value"):
            errs.append(f"card.json value differs from fields/{f}.json")
    # provenance log
    pp = os.path.join(cdir, "provenance.jsonl")
    if not os.path.isfile(pp):
        errs.append("missing provenance.jsonl")
    else:
        for i, line in enumerate(open(pp, encoding="utf-8")):
            if not line.strip():
                continue
            info["prov_lines"] += 1
            try:
                pl = json.loads(line)
            except Exception:
                errs.append(f"provenance.jsonl line {i+1} not JSON")
                break
            if "outcome" not in pl or "field" not in pl:
                errs.append(f"provenance.jsonl line {i+1} missing outcome/field")
                break
    return errs, info


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=os.path.join(REPO, "data", "cards"))
    ap.add_argument("--no-schema", action="store_true")
    ap.add_argument("--json", default="")
    ap.add_argument("--quiet", action="store_true")
    ap.add_argument("--errors", type=int, default=10)
    a = ap.parse_args()

    validator = schema = None
    if not a.no_schema:
        import jsonschema
        schema = json.load(open(SCHEMA_PATH, encoding="utf-8"))
        validator = jsonschema.Draft202012Validator(schema)

    fams = collections.OrderedDict()
    bad_samples = []
    field_totals = collections.Counter()
    total = 0
    for snap in sorted(os.listdir(a.root)):
        sd = os.path.join(a.root, snap)
        if not os.path.isdir(sd) or snap.startswith("_"):
            continue
        st = {"snapshot": snap, "cards": 0, "valid": 0, "invalid": 0, "options": 0, "positionals": 0,
              "G8_span_contract": 0, "G8_description": 0, "G1_forms_in_doc": 0, "G2_dash": 0,
              "G3_labels": 0, "G4_kinds": 0, "G5_subcommands": 0, "G6_required_fields": 0,
              "G7_provenance": 0, "short_of_target": 0, "desc_words": 0, "prov_lines": 0,
              "subcomm_cards": 0, "subcomm_nodes": 0, "subcomm_d1": 0, "subcomm_d2": 0,
              "subcomm_with_help": 0, "subcomm_with_short": 0, "subcomm_with_options": 0,
              "subcomm_options": 0, "subcomm_confirmed": 0, "subcomm_unconfirmed": 0,
              "G7_fail_reasons": collections.Counter(), "G1_rejected_candidates": 0,
              "desc_word_list": [], "fields": collections.Counter()}
        for name in sorted(os.listdir(sd)):
            cdir = os.path.join(sd, name)
            if not os.path.isdir(cdir):
                continue
            errs, info = check_card(cdir, validator, schema)
            st["cards"] += 1
            total += 1
            if errs:
                st["invalid"] += 1
                if len(bad_samples) < a.errors:
                    bad_samples.append({"snapshot": snap, "name": name, "errors": errs[:5]})
                continue
            st["valid"] += 1
            card = json.load(open(os.path.join(cdir, "card.json"), encoding="utf-8"))
            st["options"] += len(card["options"]["value"])
            st["positionals"] += len(card["positionals"]["value"])
            subs = (card.get("subcommands") or {}).get("value") or []
            if subs:
                st["subcomm_cards"] += 1
                st["subcomm_nodes"] += len(subs)
                st["subcomm_d1"] += sum(1 for s in subs if s.get("depth") == 1)
                st["subcomm_d2"] += sum(1 for s in subs if s.get("depth") == 2)
                st["subcomm_with_help"] += sum(1 for s in subs if s.get("has_help"))
                st["subcomm_with_short"] += sum(1 for s in subs if s.get("short"))
                st["subcomm_with_options"] += sum(1 for s in subs if s.get("options"))
                st["subcomm_options"] += sum(len(s.get("options") or []) for s in subs)
                st["subcomm_confirmed"] += sum(1 for s in subs if s.get("confirmed"))
                st["subcomm_unconfirmed"] += sum(1 for s in subs if not s.get("confirmed"))
            g = card.get("gates", {})
            for k in ("G1_forms_in_doc", "G2_dash", "G3_labels", "G4_kinds", "G5_subcommands",
                      "G6_required_fields", "G7_provenance", "G8_span_contract", "G8_description"):
                if g.get(k):
                    st[k] += 1
            dv = card["description"]["value"]
            st["short_of_target"] += 1 if dv.get("short_of_target") else 0
            st["desc_words"] += len(dv["text"].split())
            st["desc_word_list"].append(len(dv["text"].split()))
            st["G1_rejected_candidates"] += g.get("G1_rejected_candidates", 0) or 0
            for r in (g.get("G7_reasons") or []):
                st["G7_fail_reasons"][str(r).split(":")[0]] += 1
            st["prov_lines"] += info["prov_lines"]
            for f in info["fields"]:
                st["fields"][f] += 1
                field_totals[f] += 1
        fams[snap] = st

    print(f"{'snapshot':34s} {'cards':>6s} {'valid':>6s} {'opts':>7s} {'G8sp':>5s} {'G8desc':>6s} "
          f"{'short':>5s} {'prov':>7s}")
    for snap, st in fams.items():
        print(f"{snap:34s} {st['cards']:6d} {st['valid']:6d} {st['options']:7d} {st['G8_span_contract']:5d} "
              f"{st['G8_description']:6d} {st['short_of_target']:5d} {st['prov_lines']:7d}")
    tot = {k: sum(st[k] for st in fams.values()) for k in
           ("cards", "valid", "invalid", "options", "positionals", "G8_span_contract",
            "G8_description", "short_of_target", "prov_lines")}
    print(f"{'TOTAL':34s} {tot['cards']:6d} {tot['valid']:6d} {tot['options']:7d} "
          f"{tot['G8_span_contract']:5d} {tot['G8_description']:6d} {tot['short_of_target']:5d} "
          f"{tot['prov_lines']:7d}")
    print("invalid:", tot["invalid"])
    stot = {k: sum(st[k] for st in fams.values()) for k in
            ("subcomm_cards", "subcomm_nodes", "subcomm_d1", "subcomm_d2", "subcomm_with_help",
             "subcomm_with_short", "subcomm_with_options", "subcomm_options",
             "subcomm_confirmed", "subcomm_unconfirmed")}
    print("subcommands:", stot)
    allw = sorted(w for st in fams.values() for w in st["desc_word_list"])
    if allw:
        print(f"description words: median {allw[len(allw)//2]}, p90 {allw[int(0.9*(len(allw)-1))]}, "
              f"max {allw[-1]}; cards in 400-1000 band {sum(1 for w in allw if 400 <= w <= 1000)}")
    g7 = collections.Counter()
    for st in fams.values():
        g7.update(st["G7_fail_reasons"])
    print("G7 provenance failures by field:", dict(g7))
    print("G1 rejected candidates (logged in provenance.jsonl):",
          sum(st["G1_rejected_candidates"] for st in fams.values()))

    print("\nper-field records (all families):")
    for f in REQUIRED_FIELDS + OPTIONAL_FIELDS:
        print(f"  {f:24s} {field_totals.get(f, 0):6d}")
    print("\nper-field records by family:")
    hdr = " ".join(f"{f[:8]:>8s}" for f in REQUIRED_FIELDS)
    print(f"{'snapshot':34s} {hdr}")
    for snap, st in fams.items():
        row = " ".join(f"{st['fields'].get(f, 0):8d}" for f in REQUIRED_FIELDS)
        print(f"{snap:34s} {row}")

    # cross-check _build_stats.json / _gates.json
    bs = os.path.join(a.root, "_build_stats.json")
    if os.path.isfile(bs):
        stats = json.load(open(bs, encoding="utf-8"))
        by = collections.Counter(s.get("family") for s in stats if "error" not in s)
        print("\n_build_stats entries:", len(stats), "valid:", sum(1 for s in stats if s.get("valid")))
        print("  per-family:", dict(sorted(by.items())))
        mism = [s for s in stats if "error" not in s and not s.get("valid")]
        if mism:
            print("  stats invalid entries:", len(mism))
    gp = os.path.join(a.root, "_gates.json")
    if os.path.isfile(gp):
        gj = json.load(open(gp, encoding="utf-8"))
        print("_gates.json keys:", list(gj.keys()), "snapshots:", len(gj.get("by_snapshot", {})))
        print("  validation:", {k: v for k, v in gj.get("validation", {}).items() if k != "errors_sample"})

    if bad_samples:
        print("\ninvalid samples:")
        for b in bad_samples:
            print(" ", b["snapshot"], b["name"], b["errors"][:3])

    if a.json:
        famout = {}
        for k, v in fams.items():
            vv = {kk: (dict(x) if isinstance(x, collections.Counter) else x) for kk, x in v.items()}
            wl = sorted(vv.pop("desc_word_list", []))
            vv["desc_words_stats"] = {"median": wl[len(wl) // 2] if wl else 0,
                                      "p90": wl[int(0.9 * (len(wl) - 1))] if wl else 0,
                                      "max": wl[-1] if wl else 0}
            famout[k] = vv
        out = {"total": tot, "families": famout,
               "field_totals": dict(field_totals), "invalid_samples": bad_samples,
               "schema_checked": not a.no_schema,
               "g7_fail_by_field": dict(g7),
               "g1_rejected_candidates": sum(st["G1_rejected_candidates"] for st in fams.values()),
               "desc_words": {"median": allw[len(allw) // 2] if allw else 0,
                              "p90": allw[int(0.9 * (len(allw) - 1))] if allw else 0,
                              "max": allw[-1] if allw else 0,
                              "in_band_400_1000": sum(1 for w in allw if 400 <= w <= 1000)}}
        with open(a.json, "w", encoding="utf-8") as f:
            json.dump(out, f, ensure_ascii=False, indent=1)
        print("wrote", a.json)
    return 0 if tot["invalid"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
