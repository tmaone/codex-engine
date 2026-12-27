#!/usr/bin/env python3
"""cards/build_cards.py — full deterministic ProgramCard builder (protocol 23, stages 0–6).

Builds a card for EVERY program of the 8 host-family snapshots under data/programs/ plus the
Alpine container-extension snapshot, and writes the per-field record DAG of protocol 23 §3.3:

  data/cards/<snapshot>/<name>/
      card.json            merged view (schemas/program-card.schema.json v1.0)
      fields/<field>.json  one record per field: value, provenance, record_id, depends_on, versions
      provenance.jsonl     derivation log (accepted + rejected records, gates)

Stages
  0  discovery/meta      programs.jsonl / programs/<name>/meta.json (missing meta -> quarantined, logged)
  1  doc bundle          man/help/completions/whatis/package summary (probes/graph/cardbuild.py)
  2  deterministic parse options (man tree, help table, completion spec, usage line), synopsis,
                         description (expanded extractive, 2-R30 rule R4), usage, inputs, outputs,
                         positionals, outcome (EXIT STATUS), references (SEE ALSO), coverage
  3  model pass          NOT run here: description_synth is the pending placeholder (2-R30 §8 gate rule)
  4  merge/adjudicate    man > completions > package > whatis > help precedence; disagreements kept
  5  validation gates    G1–G8 (protocol 23 §4.6), recorded per card
  6  materialisation     card.json + field records + provenance.jsonl

Confidence is the 2-R31 object: provenance.confidence keeps the schema enum (= bucket) and
provenance.confidence_detail carries {score, bucket, basis, calibration, profile} from the
per-platform evidence-profile lookup (CONF-calibration.json) with the logistic fallback.
Consensus is annotation only (2-R29 §8.1): options[].consensus = support_same_class / other class.

Usage:
  python3 cards/build_cards.py [--snapshots all] [--out data/cards] [--limit N] [--no-validate]
                               [--index-only] [--reuse-index]
Writes data/cards/_manifest.json, _build_stats.json, _gates.json, _cross_family_index.json.
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
for p in (HERE, os.path.join(REPO, "probes", "graph"), os.path.join(REPO, "harvest")):
    if p not in sys.path:
        sys.path.insert(0, p)

import cardlib as L  # noqa: E402
import cardbuild  # noqa: E402
import labels  # noqa: E402

SCHEMA_PATH = os.path.join(REPO, "schemas", "program-card.schema.json")
PROGRAMS_ROOT = os.path.join(REPO, "data", "programs")
CONTAINER_ROOT = os.path.join(REPO, "data", "container-extension")
DEV_ROOT = os.path.join(REPO, "data", "development")     # 2-R48 development landscape
DEFAULT_OUT = os.path.join(REPO, "data", "cards")

import snapselect  # noqa: E402  (2-R60: one canonical snapshot per family, VM/host first)


# --------------------------------------------------------------------------- stage 0: discovery
def discover_snapshots(only: str | None = None, include_dev: bool = False):
    """One snapshot per family, deterministically (harvest/snapselect.py, 2-R60).

    VM / host snapshots beat the container ones and the latest date wins, so a family that
    still has a container snapshot (2026-12-23) AND a VM snapshot (2026-12-26) is built from
    the VM one only.  `include_dev` selects the development landscape root instead."""
    roots = [DEV_ROOT] if include_dev else [PROGRAMS_ROOT, CONTAINER_ROOT]
    out = []
    for c in snapselect.select(roots=roots):
        snapshot = c["snapshot"]
        family_key = snapshot.split("-arm64-")[0]          # arch, nixos-26.11, macos-27.3
        family_short = family_key.split("-")[0]            # macos, alpine, nixos
        if only and only != "all":
            want = {x.strip() for x in only.split(",") if x.strip()}
            if snapshot not in want and family_key not in want and family_short not in want:
                continue
        out.append({"snapshot": snapshot, "dir": c["dir"], "family_key": family_key,
                    "family_short": family_short, "root": c["root"],
                    "source": c["source"], "development": c["development"]})
    return out


def list_programs(snap_dir: str):
    """Stage 0: every program directory with a readable meta.json; others quarantined."""
    pd = os.path.join(snap_dir, "programs")
    names, quarantined = [], []
    for n in sorted(os.listdir(pd)):
        d = os.path.join(pd, n)
        if not os.path.isdir(d) or n.startswith("."):
            continue
        try:
            json.load(open(os.path.join(d, "meta.json")))
            names.append(n)
        except Exception as e:
            quarantined.append({"name": n, "reason": f"meta.json unreadable: {type(e).__name__}"})
    return names, quarantined


# --------------------------------------------------------------------------- pass A: cross-family index
def build_index(snaps, log=print):
    """Pass A: per (name, family) presence, docs, class, and documented long forms."""
    idx = {"present": collections.defaultdict(list), "docs": collections.defaultdict(dict),
           "classes": collections.defaultdict(dict), "longs": collections.defaultdict(lambda: collections.defaultdict(set))}
    errors = []
    for sn in snaps:
        sd = sn["dir"]
        fk = sn["family_key"]
        syn = cardbuild.Syn(sd)
        names, _ = list_programs(sd)
        t0 = time.perf_counter()
        for nm in names:
            try:
                card, st, ctx = cardbuild.build_card(sd, nm, sn["snapshot"], sn["family_short"], syn, with_ctx=True)
            except Exception as e:
                errors.append({"snapshot": sn["snapshot"], "name": nm, "error": repr(e)[:200]})
                continue
            idx["present"][nm].append(fk)
            idx["classes"][nm][fk] = L.class_of(ctx["meta"])
            idx["docs"][nm][fk] = bool(st["man_used"] or st["help_used"])
            for o in card["options"]["value"]:
                feat = o.get("features") or {}
                if not (feat.get("in_man") or feat.get("in_help")):
                    continue
                for f in o["forms"]:
                    if f["form"].startswith("--"):
                        idx["longs"][nm][f["form"].split("=")[0]].add(fk)
        log(f"index {sn['snapshot']}: {len(names)} programs in {time.perf_counter()-t0:.1f}s")
    out = {"present": {k: sorted(v) for k, v in idx["present"].items()},
           "docs": {k: v for k, v in idx["docs"].items()},
           "classes": {k: v for k, v in idx["classes"].items()},
           "longs": {k: {lf: sorted(v) for lf, v in d.items()} for k, d in idx["longs"].items()},
           "errors": errors}
    return out


def index_from_json(d):
    return {"present": d["present"], "docs": d["docs"], "classes": d["classes"],
            "longs": {k: {lf: set(v) for lf, v in dd.items()} for k, dd in d["longs"].items()}}


# --------------------------------------------------------------------------- stage 4–5: transform
def fix_prov(p, method=None, detail=None, note=None, review=None, confidence=None):
    if p is None:
        return p
    p["review"] = dict(p.get("review") or {})
    p["review"]["by"] = L.BUILDER
    p["review"]["at"] = L.DATE
    if method:
        p["method"] = method
    if note:
        p["review"]["note"] = note
    if review:
        p["review"]["status"] = review
    if detail is not None:
        L.attach_confidence(p, detail)
    elif confidence:
        p["confidence"] = confidence
    return p


def transform(card, st, ctx, syn, sn, name, index, conf):
    snapshot, fk, fs = sn["snapshot"], sn["family_key"], sn["family_short"]
    ctx["stats"] = st
    meta = ctx["meta"]
    card["schema_version"] = L.SCHEMA_VERSION
    card["card_id"] = f"{fk}-arm64/{snapshot}/{name}"

    # ---- program (identity)
    pv = card["program"]["value"]
    pv["impl_class"] = L.class_of(meta)
    fix_prov(card["program"]["provenance"], "parsed",
             L.conf_detail(1.0, "high", ["dataset-meta", "man"] if ctx.get("man_rel") else ["dataset-meta"], "rule-v1"))

    # ---- synopsis
    sv = card["synopsis"]["value"]
    if not sv["sentences"]:
        sv["sentences"] = [{"text": "", "sources": []}]
        sv["text"] = ""
        fix_prov(card["synopsis"]["provenance"], "pending", L.conf_detail(0.0, "low", [], "rule-v1"), review="pending")
    else:
        fix_prov(card["synopsis"]["provenance"], "extracted" if card["synopsis"]["provenance"]["method"] != "pending" else "extracted",
                 L.conf_detail(0.9, "high", sorted({s["kind"] for x in sv["sentences"] for s in x["sources"]}), "rule-v1"))

    # ---- description (expanded extractive, 2-R30)
    dval, dprov = L.expanded_description(ctx, card)
    card["description"] = {"value": dval, "provenance": dprov}

    # ---- description_synth: pending placeholder (stage 3 not run in this build)
    synth = card["description_synth"]
    synth["value"]["gate"] = {"sentence_support": 0.0, "passed": False, "unsupported_sentences": 0,
                              "available_words": dval["available_words"],
                              "eligible": bool(dval["available_words"] >= 400),
                              "rule": "populate only where available_words>=400 and mean sentence support>=0.5 (2-R30 §8.2)"}
    fix_prov(synth["provenance"], "pending", L.conf_detail(0.0, "low", [], "rule-v1"),
             note="not run in the deterministic build: placeholder; 2B P2 + sentence-support gate is stage 3", review="pending")

    # ---- positionals / inputs / outputs
    L.enrich_positionals(card, ctx, name)
    card["inputs"] = {"value": L.build_inputs(card, ctx),
                      "provenance": fix_prov(card["inputs"]["provenance"], "deduced",
                                             L.conf_detail(0.6 if card["positionals"]["value"] else 0.2,
                                                           "medium" if card["positionals"]["value"] else "low",
                                                           ["man", "synopsis"], "rule-v1"))}
    card["outputs"] = {"value": L.build_outputs(card, ctx),
                       "provenance": fix_prov(card["outputs"]["provenance"], "deduced",
                                              L.conf_detail(0.5, "medium", ["man", "option-label"], "rule-v1"))}
    card["positionals"]["provenance"] = fix_prov(card["positionals"]["provenance"], None,
                                                 L.conf_detail(0.3, "low", ["synopsis", "operand-block"], "rule-v1"))
    for p in card["positionals"]["value"]:
        fix_prov(p["provenance"])
        p["provenance"].setdefault("confidence_detail", L.conf_detail(0.3, "low", ["synopsis"], "rule-v1"))

    # ---- outcome
    card["outcome"] = L.build_outcome(card, ctx)

    # ---- usage
    uv = card["usage"]["value"]
    inv = list(uv.get("invocations") or [])
    have = {i["argv"] for i in inv}
    if ctx.get("hlp"):
        for u in ctx["hlp"].get("usage", []):
            if u not in have:
                inv.append({"argv": u, "sources": [L.src("help", ctx["help_rel"], ctx["help_sha"], 1, 1)]})
                have.add(u)
    if not uv.get("text"):
        if inv:
            uv["text"] = inv[0]["argv"]
        elif card["synopsis"]["value"]["text"]:
            uv["text"] = card["synopsis"]["value"]["text"]
        else:
            uv["text"] = ""
    uv["invocations"] = inv[:10]
    uprov = card["usage"]["provenance"]
    if not uprov.get("sources"):
        if uv["text"] or inv:
            uprov["sources"] = list(card["synopsis"]["provenance"].get("sources") or []) or \
                [L.src("dataset-meta", ctx["meta_rel"], ctx["meta_sha"], 1, ctx["meta_lines"])]
        else:
            uv["text"] = ""
    card["usage"]["provenance"] = fix_prov(uprov,
                                           "deduced" if (inv or uv["text"]) else "pending",
                                           L.conf_detail(0.6 if inv else 0.2, "medium" if inv else "low",
                                                         ["synopsis", "help-usage"], "rule-v1"))

    # ---- references
    refs = card["references"]["value"]
    for r in refs:
        if r.get("resolved"):
            r["target"] = f"data/cards/{snapshot}/{r['name']}/card.json"
        if isinstance(r.get("section"), str) and r["section"].isdigit():
            r["section"] = int(r["section"])
        fix_prov(r["provenance"], "parsed", L.conf_detail(1.0, "high", ["man"], "rule-v1"))
    card["references"]["provenance"] = fix_prov(card["references"]["provenance"],
                                                "parsed" if refs else "pending",
                                                L.conf_detail(1.0 if refs else 0.0, "high" if refs else "low",
                                                              ["man"], "rule-v1"))

    # ---- coverage
    card["coverage"] = L.build_coverage(card, ctx, syn, name, snapshot, sn["dir"], os.path.join(sn["dir"], "programs", name))

    # ---- operational surface (protocol 23 §2.14/§2.15, 2-R41): config_files[] + env_vars[]
    card["config_files"], card["env_vars"] = L.build_operating_surface(card, ctx, name)

    # ---- subcommands (protocol 23 §2.16, 2-R74): from the snapshot's subcommand captures
    card["subcommands"] = L.build_subcommands(card, ctx, name, sn["dir"])

    # ---- options: confidence (2-R31) + consensus (2-R29) + provenance
    platform = "macos" if fs == "macos" else "linux"
    fam_n = len(index["present"].get(name) or [])
    for o in card["options"]["value"]:
        feat = dict(o.get("features") or {})
        feat["has_desc"] = 1 if o.get("description") else 0
        feat["arity"] = 1 if feat.get("arity_known") else 0
        cons_k = 0
        if feat.get("in_man") or feat.get("in_help"):
            for f in o["forms"]:
                if f["form"].startswith("--"):
                    holders = index["longs"].get(name, {}).get(f["form"].split("=")[0], set())
                    cons_k = max(cons_k, len(set(holders) - {fk}))
        score, calib, pkey = conf.score(platform, feat, cons_k, fam_n)
        bucket = conf.bucket(score)
        basis = [nm for flag, nm in (("in_man", "man"), ("in_help", "help"), ("in_comp", "completions"),
                                     ("in_mopt", "mandoc_opt")) if feat.get(flag)]
        detail = {"score": score, "bucket": bucket, "basis": basis, "calibration": calib,
                  "profile_key": pkey,
                  "profile": {"in_man": feat.get("in_man", 0), "in_help": feat.get("in_help", 0),
                              "in_comp": feat.get("in_comp", 0), "in_mopt": feat.get("in_mopt", 0),
                              "parsed": feat.get("parsed", 0), "has_desc": feat.get("has_desc", 0),
                              "arity": feat.get("arity", 0), "cons_k": cons_k, "fam_n": fam_n}}
        L.attach_confidence(o["provenance"], detail)
        fix_prov(o["provenance"], o["provenance"].get("method") or "parsed")
        for fp in (o.get("field_provenance") or {}).values():
            fix_prov(fp)
        o["consensus"] = L.consensus_for(o, name, fk, index, pv["impl_class"])
    oprov = card["options"]["provenance"]
    if not oprov.get("sources"):
        oprov["sources"] = [L.src("dataset-meta", ctx["meta_rel"], ctx["meta_sha"], 1, ctx["meta_lines"])]
        oprov["method"] = "parsed"
        oprov["review"]["note"] = "no option forms parsed from the snapshot documents; empty option set"
    fix_prov(oprov)
    oprov["confidence_detail"] = L.conf_detail(1.0 if oprov["confidence"] == "high" else (0.6 if oprov["confidence"] == "medium" else 0.2),
                                               oprov["confidence"], sorted({s["kind"] for s in oprov["sources"]}), "rule-v1")

    # ---- disagreements: provenance by the builder
    for d in card.get("disagreements", []):
        d["resolution"] = d.get("resolution", "recorded")

    # ---- undocumented candidates (macOS only, where the 2-R28 strings data exists)
    und = L.undoc_candidates(snapshot, name, index)
    if und:
        card["undocumented_candidates"] = und

    # ---- provenance source paths relative to the snapshot directory
    L.fix_source_paths(card, name)

    # ---- every provenance record carries the protocol version of this builder (v1.1)
    L.stamp_schema_version(card)

    # ---- 2-R76: capture-failure flag. A card whose only help capture was a harness failure
    # message keeps empty synopsis/description/usage (pending) and carries the flag
    # build_stats.help_capture_failed plus this review note on the three help-derived fields.
    if st.get("help_capture_failed") and not st.get("help_used"):
        note = ("help capture failed (timeout/core-dump signature, 2-R76): no usable help text; "
                "field left at its clean-source value only")
        for fld in ("synopsis", "description", "usage"):
            fp = (card.get(fld) or {}).get("provenance")
            if not isinstance(fp, dict):
                continue
            fp["review"] = dict(fp.get("review") or {})
            prev = fp["review"].get("note")
            fp["review"]["note"] = (prev + "; " + note) if prev else note

    # ---- gates
    card["gates"] = L.compute_gates(card, ctx, name)
    card["build_stats"] = st
    return card


# --------------------------------------------------------------------------- stage 6: write DAG
def write_card(card, sn, name, out_root, index, validators=None, schema=None):
    snapshot = sn["snapshot"]
    base = os.path.join(out_root, snapshot, name)
    fdir = os.path.join(base, "fields")
    os.makedirs(fdir, exist_ok=True)
    prov_lines = []
    recs = {}

    # program first: every other record depends on it
    env_prog = card["program"]
    rec0 = L.make_field_record("program", snapshot, sn["family_key"], name, env_prog, None)
    rid0 = rec0["record_id"]
    recs["program"] = rec0

    versions_extra = {"label_map": labels.LABEL_MAP_VERSION, "short_label_map": labels.SHORT_LABEL_MAP_VERSION,
                      "kind_map": labels.KIND_MAP_VERSION, "confidence": "conf-v1",
                      "consensus": "consensus-annotation-v1"}
    for field in ["synopsis", "description", "description_synth", "usage", "inputs", "outputs", "options",
                  "positionals", "outcome", "references", "coverage", "config_files", "env_vars",
                  "subcommands"]:
        envl = card[field]
        recs[field] = L.make_field_record(field, snapshot, sn["family_key"], name, envl, rid0,
                                          versions_extra=versions_extra if field == "options" else None)
    # disagreements (card-level array)
    dis = card.get("disagreements", [])
    dis_srcs = _collect_sources(dis) or card["program"]["provenance"]["sources"][:1]
    dis_env = {"value": dis,
               "provenance": L.prov("deduced", dis_srcs, confidence="medium",
                                    note="source conflicts recorded, never silently resolved (protocol 23 §4.4)")}
    recs["disagreements"] = L.make_field_record("disagreements", snapshot, sn["family_key"], name, dis_env, rid0)
    card_env_dis = dis_env
    # undocumented candidates (optional)
    und_env = None
    if card.get("undocumented_candidates"):
        und = card["undocumented_candidates"]
        srcs = []
        for it in und[:4]:
            for s in it["provenance"]["sources"]:
                if s not in srcs:
                    srcs.append(s)
        und_env = {"value": und,
                   "provenance": L.prov("inferred", srcs, confidence="low",
                                        note="binary strings cross-check (2-R28, D167): low confidence, never a card option")}
        recs["undocumented_candidates"] = L.make_field_record("undocumented_candidates", snapshot,
                                                              sn["family_key"], name, und_env, rid0)

    # write field records + provenance lines
    for field, rec in recs.items():
        with open(os.path.join(fdir, f"{field}.json"), "w", encoding="utf-8") as f:
            json.dump(rec, f, ensure_ascii=False)
        envl = {"value": rec["value"], "provenance": rec["provenance"]}
        outcome = "pending" if rec["provenance"].get("method") == "pending" else "accepted"
        prov_lines.append(L.provenance_line(field, snapshot, name, envl, rec["record_id"], rec["versions"],
                                            outcome=outcome))
    # rejected candidates (G1): every rejection is a line in provenance.jsonl
    for form in (card.get("build_stats", {}).get("gate_dropped_forms") or []):
        prov_lines.append({"at": L.DATE, "program": name, "family": snapshot, "field": "options", "item": form,
                           "record_id": None, "method": "parsed", "parser": "mdoc-options-v1",
                           "model": None, "prompt_id": None,
                           "sources": [{"file": card["program"]["provenance"]["sources"][0].get("file"),
                                        "sha256": card["program"]["provenance"]["sources"][0].get("sha256"),
                                        "span": [1, 1]}],
                           "outcome": "rejected", "gate": "G1",
                           "reason": "option form does not occur in the decoded full document text"})
    with open(os.path.join(base, "provenance.jsonl"), "w", encoding="utf-8") as f:
        for line in prov_lines:
            f.write(json.dumps(line, ensure_ascii=False) + "\n")

    # merged view
    merged = {"schema_version": L.SCHEMA_VERSION, "card_id": card["card_id"]}
    for field in ["program", "synopsis", "description", "description_synth", "usage", "inputs", "outputs",
                  "options", "positionals", "outcome", "references", "coverage", "config_files", "env_vars",
                  "subcommands"]:
        merged[field] = card[field]
    merged["disagreements"] = card.get("disagreements", [])
    if card.get("undocumented_candidates"):
        merged["undocumented_candidates"] = card["undocumented_candidates"]
    merged["gates"] = card["gates"]
    merged["build_stats"] = card["build_stats"]
    merged["record_ids"] = {k: v["record_id"] for k, v in recs.items()}
    with open(os.path.join(base, "card.json"), "w", encoding="utf-8") as f:
        json.dump(merged, f, ensure_ascii=False)

    errs = []
    if validators is not None:
        for e in validators.iter_errors(merged):
            loc = "/".join(str(x) for x in list(e.absolute_path)[:4])
            errs.append(f"{loc}: {e.message[:160]}")
            if len(errs) >= 6:
                break
    return merged, errs


def _collect_sources(dis):
    out, seen = [], set()
    for d in dis:
        for s in d.get("sources", []):
            k = (s.get("file"), s.get("sha256"), tuple(s.get("span") or []))
            if k in seen:
                continue
            seen.add(k)
            out.append(s)
    return out[:8]


# --------------------------------------------------------------------------- main
def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--snapshots", default="all")
    ap.add_argument("--out", default=DEFAULT_OUT)
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--names", default="")
    ap.add_argument("--no-validate", action="store_true")
    ap.add_argument("--index-only", action="store_true")
    ap.add_argument("--reuse-index", action="store_true")
    ap.add_argument("--no-write", action="store_true")
    ap.add_argument("--include-dev", action="store_true",
                    help="also discover the development-landscape snapshots (data/development, 2-R48)")
    args = ap.parse_args()

    t0 = time.perf_counter()
    snaps = discover_snapshots(args.snapshots, include_dev=args.include_dev)
    if not snaps:
        raise SystemExit("no snapshots found")
    os.makedirs(args.out, exist_ok=True)
    idx_path = os.path.join(args.out, "_cross_family_index.json")

    # ---------------- pass A: index
    if args.reuse_index and os.path.isfile(idx_path):
        index = index_from_json(json.load(open(idx_path)))
        print("index reused from", idx_path)
    else:
        print("pass A: cross-family index over", len(snaps), "snapshots")
        raw = build_index(snaps)
        with open(idx_path, "w", encoding="utf-8") as f:
            json.dump(raw, f, ensure_ascii=False)
        index = index_from_json(raw)
        print(f"index: {len(raw['present'])} names, {len(raw['longs'])} with long options, "
              f"{len(raw['errors'])} errors in {time.perf_counter()-t0:.1f}s")
    if args.index_only:
        return

    # ---------------- validators
    validators = schema = None
    if not args.no_validate:
        import jsonschema
        schema = json.load(open(SCHEMA_PATH))
        validators = jsonschema.Draft202012Validator(schema)

    conf = L.Conf()
    names_filter = {x.strip() for x in args.names.split(",") if x.strip()} if args.names else None

    # ---------------- pass B: build + write
    all_stats = []
    per_family = {}
    gate_agg = {}
    val_errors = []
    n_valid = n_invalid = n_quarantined = 0
    for sn in snaps:
        sd = sn["dir"]
        syn = cardbuild.Syn(sd)
        names, quarantined = list_programs(sd)
        if names_filter:
            names = [n for n in names if n in names_filter]
        if args.limit:
            names = names[:args.limit]
        n_quarantined += len(quarantined)
        t1 = time.perf_counter()
        fam = {"snapshot": sn["snapshot"], "family": sn["family_short"], "programs": len(names),
               "quarantined": quarantined, "cards": 0, "errors": 0, "valid": 0, "invalid": 0,
               "gates": collections.Counter(), "options": 0, "positionals": 0, "inputs": 0, "outputs": 0,
               "references": 0, "references_resolved": 0, "disagreements": 0, "undocumented": 0,
               "synopsis_ok": 0, "description_pending": 0, "description_short": 0, "description_band": 0,
               "exit_status": 0, "usage_invocations": 0, "man_used": 0, "help_used": 0, "comp_used": 0,
               "whatis_used": 0, "pkgdesc_used": 0, "subhelp": 0, "docdir": 0, "zero_options": 0,
               "desc_words": [], "desc_available": [], "conf_buckets": collections.Counter(),
               "env_vars": 0, "config_files": 0, "cards_env": 0, "cards_config": 0,
               "cards_inline_only_env": 0, "env_evidence": collections.Counter(),
               "cfg_kinds": collections.Counter(), "cfg_roles": collections.Counter(),
               "consensus_levels": collections.Counter(), "label_basis": collections.Counter(),
               "origin": collections.Counter(), "build_ms": [],
               "subcomm_cards": 0, "subcomm_nodes": 0, "subcomm_d1": 0, "subcomm_d2": 0,
               "subcomm_with_help": 0, "subcomm_with_short": 0, "subcomm_with_options": 0,
               "subcomm_options": 0, "subcomm_confirmed": 0, "subcomm_unconfirmed": 0,
               "subcomm_man": 0}
        for name in names:
            try:
                card, st, ctx = cardbuild.build_card(sd, name, sn["snapshot"], sn["family_short"], syn, with_ctx=True)
                card = transform(card, st, ctx, syn, sn, name, index, conf)
            except Exception as e:  # a per-card failure is logged, never silently dropped
                all_stats.append({"snapshot": sn["snapshot"], "name": name, "error": repr(e)[:300]})
                fam["errors"] += 1
                continue
            if args.no_write:
                merged, errs = card, []
            else:
                merged, errs = write_card(card, sn, name, args.out, index, validators=validators, schema=schema)
            fam["cards"] += 1
            if validators is not None:
                if errs:
                    fam["invalid"] += 1
                    n_invalid += 1
                    val_errors.append({"snapshot": sn["snapshot"], "name": name, "errors": errs})
                else:
                    fam["valid"] += 1
                    n_valid += 1
            g = card["gates"]
            for k in ("G1_forms_in_doc", "G2_dash", "G3_labels", "G4_kinds", "G5_subcommands",
                      "G6_required_fields", "G7_provenance", "G8_span_contract", "G8_description"):
                if g.get(k):
                    fam["gates"][k] += 1
            fam["gates"]["G1_rejected_candidates"] += g.get("G1_rejected_candidates", 0)
            opts = card["options"]["value"]
            fam["options"] += len(opts)
            fam["positionals"] += len(card["positionals"]["value"])
            fam["inputs"] += len(card["inputs"]["value"])
            fam["outputs"] += len(card["outputs"]["value"])
            fam["references"] += len(card["references"]["value"])
            fam["references_resolved"] += sum(1 for r in card["references"]["value"] if r.get("resolved"))
            fam["disagreements"] += len(card.get("disagreements", []))
            fam["undocumented"] += len(card.get("undocumented_candidates", []))
            if card["synopsis"]["value"]["sentences"] and card["synopsis"]["value"]["text"]:
                fam["synopsis_ok"] += 1
            dv = card["description"]["value"]
            if not dv["sentences"]:
                fam["description_pending"] += 1
            if dv.get("short_of_target"):
                fam["description_short"] += 1
            if 400 <= len(dv["text"].split()) <= 1000:
                fam["description_band"] += 1
            fam["desc_words"].append(len(dv["text"].split()))
            fam["desc_available"].append(dv.get("available_words", 0))
            if "exit_status" in card["outcome"]["value"]:
                fam["exit_status"] += 1
            if card["usage"]["value"].get("invocations"):
                fam["usage_invocations"] += 1
            fam["man_used"] += 1 if st.get("man_used") else 0
            fam["help_used"] += 1 if st.get("help_used") else 0
            fam["comp_used"] += 1 if st.get("comp_used") else 0
            fam["whatis_used"] += 1 if st.get("whatis_used") else 0
            fam["pkgdesc_used"] += 1 if st.get("pkgdesc_used") else 0
            cov = card["coverage"]["value"]
            fam["subhelp"] += 1 if cov["subhelp"]["present"] else 0
            fam["docdir"] += 1 if cov["docdir"]["present"] else 0
            if not opts:
                fam["zero_options"] += 1
            for o in opts:
                fam["conf_buckets"][o["provenance"]["confidence_detail"]["bucket"]] += 1
                fam["consensus_levels"][o["consensus"]["level"]] += 1
                fam["label_basis"][o.get("label_basis")] += 1
                fam["origin"][o.get("origin")] += 1
            ev, cf = card["env_vars"]["value"], card["config_files"]["value"]
            fam["env_vars"] += len(ev)
            fam["config_files"] += len(cf)
            fam["cards_env"] += 1 if ev else 0
            fam["cards_config"] += 1 if cf else 0
            if ev and all(x["evidence"].startswith("inline") for x in ev):
                fam["cards_inline_only_env"] += 1
            for x in ev:
                fam["env_evidence"][x["evidence"]] += 1
            for x in cf:
                fam["cfg_kinds"][x["kind"]] += 1
                fam["cfg_roles"][x["role"]] += 1
            subs = card["subcommands"]["value"]
            if subs:
                fam["subcomm_cards"] += 1
                fam["subcomm_nodes"] += len(subs)
                fam["subcomm_d1"] += sum(1 for s in subs if s["depth"] == 1)
                fam["subcomm_d2"] += sum(1 for s in subs if s["depth"] == 2)
                fam["subcomm_with_help"] += sum(1 for s in subs if s.get("has_help"))
                fam["subcomm_with_short"] += sum(1 for s in subs if s.get("short"))
                fam["subcomm_with_options"] += sum(1 for s in subs if s["options"])
                fam["subcomm_options"] += sum(len(s["options"]) for s in subs)
                fam["subcomm_confirmed"] += sum(1 for s in subs if s.get("confirmed"))
                fam["subcomm_unconfirmed"] += sum(1 for s in subs if not s.get("confirmed"))
                fam["subcomm_man"] += sum(1 for s in subs if "man-rendered" in
                                          ((s.get("provenance") or {}).get("review", {}).get("note") or ""))
            fam["build_ms"].append(st.get("build_ms", 0))
            all_stats.append({"snapshot": sn["snapshot"], "family": sn["family_short"], "name": name,
                              "n_options": len(opts), "n_positionals": len(card["positionals"]["value"]),
                              "n_env_vars": len(ev), "n_config_files": len(cf),
                              "n_subcommands": len(subs),
                              "n_subcommand_options": sum(len(s["options"]) for s in subs),
                              "n_references": len(card["references"]["value"]),
                              "desc_words": len(dv["text"].split()), "available_words": dv.get("available_words", 0),
                              "target_words": dv.get("target_words"), "short_of_target": dv.get("short_of_target"),
                              "gates": {k: bool(g.get(k)) for k in ("G1_forms_in_doc", "G2_dash", "G3_labels",
                                                                    "G4_kinds", "G5_subcommands", "G6_required_fields",
                                                                    "G7_provenance", "G8_span_contract", "G8_description")},
                              "valid": not errs, "build_ms": st.get("build_ms", 0)})
        fam["gates"] = dict(fam["gates"])
        for k in ("conf_buckets", "consensus_levels", "label_basis", "origin", "env_evidence",
                  "cfg_kinds", "cfg_roles"):
            fam[k] = dict(fam[k])
        dw = sorted(fam["desc_words"])
        fam["desc_words_stats"] = {"mean": round(sum(dw) / max(1, len(dw)), 1),
                                   "median": dw[len(dw) // 2] if dw else 0,
                                   "p90": dw[int(0.9 * (len(dw) - 1))] if dw else 0, "max": dw[-1] if dw else 0}
        da = sorted(fam["desc_available"])
        fam["desc_available_stats"] = {"median": da[len(da) // 2] if da else 0,
                                       "p90": da[int(0.9 * (len(da) - 1))] if da else 0,
                                       "ge400": sum(1 for x in da if x >= 400), "ge1000": sum(1 for x in da if x >= 1000)}
        bm = sorted(fam["build_ms"])
        fam["build_ms_stats"] = {"mean": round(sum(bm) / max(1, len(bm)), 2),
                                 "median": round(bm[len(bm) // 2], 2) if bm else 0,
                                 "p95": round(bm[int(0.95 * (len(bm) - 1))], 2) if bm else 0,
                                 "max": round(bm[-1], 2) if bm else 0, "total_s": round(sum(bm) / 1000, 2)}
        fam.pop("desc_words"); fam.pop("desc_available"); fam.pop("build_ms")
        per_family[sn["snapshot"]] = fam["cards"]
        gate_agg[sn["snapshot"]] = fam
        print(f"{sn['snapshot']}: cards={fam['cards']} valid={fam['valid']} invalid={fam['invalid']} "
              f"err={fam['errors']} opts={fam['options']} env={fam['env_vars']} cfg={fam['config_files']} "
              f"sub={fam['subcomm_nodes']} subopt={fam['subcomm_options']} "
              f"G8={fam['gates'].get('G8_description', 0)} "
              f"short={fam['description_short']} in {time.perf_counter()-t1:.1f}s")

    wall = round(time.perf_counter() - t0, 2)
    manifest = {
        "built_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "builder": "cards/build_cards.py", "builder_version": "1.1",
        "protocol": "docs/3-implementation/23-program-card-expression-protocol.md",
        "schema": "schemas/program-card.schema.json",
        "snapshots": [s["snapshot"] for s in snaps],
        "families": [s["family_key"] for s in snaps],
        "names": sorted(index["present"].keys()),
        "n_names": len(index["present"]),
        "cards": sum(per_family.values()), "per_family": per_family,
        "quarantined": n_quarantined, "card_errors": sum(1 for s in all_stats if "error" in s),
        "validation": {"valid": n_valid, "invalid": n_invalid, "errors_sample": val_errors[:20]},
        "parser_versions": L.PARSERS, "mappings": L.MAPPINGS,
        "stage3_model_pass": None,
        "wall_seconds": wall,
    }
    if not args.no_write:
        with open(os.path.join(args.out, "_manifest.json"), "w", encoding="utf-8") as f:
            json.dump(manifest, f, ensure_ascii=False)
        with open(os.path.join(args.out, "_build_stats.json"), "w", encoding="utf-8") as f:
            json.dump(all_stats, f, ensure_ascii=False)
        with open(os.path.join(args.out, "_gates.json"), "w", encoding="utf-8") as f:
            json.dump({"by_snapshot": gate_agg, "validation": manifest["validation"],
                       "built_at": manifest["built_at"]}, f, ensure_ascii=False, indent=1)
    print(f"cards={manifest['cards']} valid={n_valid} invalid={n_invalid} wall={wall}s")


if __name__ == "__main__":
    main()
