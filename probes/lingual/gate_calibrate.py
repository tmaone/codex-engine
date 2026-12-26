#!/usr/bin/env python3
"""probes/lingual/gate_calibrate.py — 2-R67 calibration of ling-gate-v1 (lingual/gate.py).

Three evidence arms, gated twice (ling-gate-v1 and ling-gate-v1.1):

  A  pilot      the 110 assets 2-R44 produced with the ultra tier (data/lingual/releases/2026-12-25.1)
  B  ultra53    the 53 description_synth texts of 2-R42 (ULTRA-desc-53.jsonl) against their page window
  C  extractive a fresh deterministic sample from the rebuilt stores: 200 card descriptions,
                500 option descriptions, 50 env + 50 config records, 200 T7 knobs (nix/sysctl/kconfig)
                with a description claim, gated against their own anchor span (knob: the T7 record)

plus the case set (LINGUAL-cases.json, §9 query 9) and the release skeleton the pilot subset becomes
when re-gated (data/lingual/releases/2026-12-26.1).

Usage: python3 probes/lingual/gate_calibrate.py [--release-skeleton]
Writes docs/2-research/data/program-surface/LINGUAL-gate-calibration.json.
"""
from __future__ import annotations

import argparse
import collections
import glob
import json
import os
import random
import sqlite3
import sys
import time

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
for p in (os.path.join(REPO, "lingual"), os.path.join(REPO, "eval")):
    if p not in sys.path:
        sys.path.insert(0, p)
import gate as G  # noqa: E402
import store as ST  # noqa: E402
import anchors as AN  # noqa: E402

D = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
CASES = os.path.join(D, "LINGUAL-cases.json")
ULTRA53 = os.path.join(D, "ULTRA-desc-53.jsonl")
ULTRA_DESC = os.path.join(D, "ULTRA-desc.json")
OUT = os.path.join(D, "LINGUAL-gate-calibration.json")
PILOT = os.path.join(REPO, "data", "lingual", "releases", "2026-12-25.1", "records")
CLAIMS_DB = os.path.join(REPO, "data", "claims", "claims.db")
CARDS = os.path.join(REPO, "data", "cards")
SEED = 20261226
VARIANTS = ("ling-gate-v1", "ling-gate-v1.1")


# --------------------------------------------------------------------------- stats helpers
def summarize(items: list[tuple[dict, dict]]) -> dict:
    """items = [(rec, gate_record result)] -> counts, per-rule failure counts, aspects, examples."""
    n = len(items)
    st = collections.Counter()
    by_rule = collections.Counter()       # failure strings per rule
    rule_records = collections.Counter()  # records having at least one failure of a rule
    by_kind = collections.defaultdict(lambda: {"n": 0, "pass": 0, "below_floor": 0, "rejected": 0,
                                              "fail_by_rule": collections.Counter()})
    asp_missing = collections.Counter()
    examples = collections.defaultdict(list)
    words, sups, invented_tot = [], [], 0
    for rec, res in items:
        g = res["gate"]
        kind = rec.get("kind")
        st[g["status"]] += 1
        by_kind[kind]["n"] += 1
        by_kind[kind][g["status"]] += 1
        rules_seen = set()
        for f in g["failures"]:
            rn = f.split()[0]
            by_rule[rn] += 1
            rules_seen.add(rn)
            by_kind[kind]["fail_by_rule"][rn] += 1
            if len(examples[rn]) < 6:
                examples[rn].append({"record_id": rec.get("record_id"), "kind": kind, "family": rec.get("family"),
                                     "failure": f, "text": (rec.get("text") or "")[:280]})
        for rn in rules_seen:
            rule_records[rn] += 1
        for m in g["rules"]["G-L4"]["missing"]:
            asp_missing[f"{kind}:{m}"] += 1
        w = res["metrics"]["words"]
        s = res["metrics"]["mean_sentence_support"]
        words.append(w)
        sups.append(s)
        invented_tot += len(res["metrics"]["invented_terms"])
    def med(xs):
        xs = sorted(xs)
        return xs[len(xs) // 2] if xs else 0
    out = {
        "n": n, "pass": st.get("pass", 0), "below_floor": st.get("below_floor", 0),
        "rejected": st.get("rejected", 0),
        "pass_pct": round(100.0 * st.get("pass", 0) / n, 1) if n else None,
        "rule_pass_pct": {rn: round(100.0 * (n - rule_records.get(rn, 0)) / n, 1) if n else None
                          for rn in ("G-L1", "G-L2", "G-L3", "G-L4", "G-L5", "G-L6", "G-L7")},
        "rule_fail_records": {rn: rule_records.get(rn, 0) for rn in ("G-L1", "G-L2", "G-L3", "G-L4", "G-L5", "G-L6", "G-L7")},
        "fail_by_rule": {rn: by_rule.get(rn, 0) for rn in ("G-L1", "G-L2", "G-L3", "G-L4", "G-L5", "G-L6", "G-L7")},
        "aspect_missing": dict(asp_missing.most_common(20)),
        "words_median": med(words), "support_median": med(sups),
        "support_mean": round(sum(sups) / n, 3) if n else None,
        "invented_terms_total": invented_tot,
        "by_kind": {k: {"n": v["n"], "pass": v["pass"], "below_floor": v["below_floor"],
                        "rejected": v["rejected"], "fail_by_rule": dict(v["fail_by_rule"])}
                    for k, v in sorted(by_kind.items())},
        "examples": {k: v for k, v in examples.items()},
    }
    return out


def gate_arm(records: list[dict], floors: dict, variants=VARIANTS) -> dict:
    out = {}
    for var in variants:
        idx = G.DuplicateIndex()
        for r in records:
            idx.add(r.get("record_id") or "", r.get("text"))
        items = [(r, G.gate_record(r, floors=floors, peers=idx, variant=var)) for r in records]
        out[var] = summarize(items)
    return out


def knob_fields_filled(records: list[dict], floors: dict) -> dict:
    """Counterfactual: the same knob assets with the §4 P-knob structured fields present
    (layer, volatility).  Shows what the gate yields once the produce emits the shape."""
    recs = []
    for r in records:
        if r.get("kind") != "system_knob":
            continue
        c = json.loads(json.dumps(r))
        c.setdefault("fields", {})
        c["fields"]["layer"] = "L4"
        c["fields"]["volatility"] = "dynamic"
        recs.append(c)
    if not recs:
        return {"n": 0}
    res = gate_arm(recs, floors, variants=("ling-gate-v1",))["ling-gate-v1"]
    return {"n": res["n"], "pass": res["pass"], "pass_pct": res["pass_pct"],
            "rule_fail_records": res["rule_fail_records"], "aspect_missing": res["aspect_missing"],
            "note": "fields.layer='L4', fields.volatility='dynamic' set as placeholders so the §4 P-knob "
                    "shape is complete; G-L6 still checks agreement where the text names a layer/volatility"}


# --------------------------------------------------------------------------- A: pilot
def pilot_arm(floors: dict) -> tuple[list[dict], dict]:
    """The 2-R44 assets, re-anchored from the current store.

    The stored §2 records keep anchor.quote clipped to 400 chars (evidence 300): the gate scores
    against the full span the produce saw, so the anchor is re-derived here with the same reads the
    produce used (lingual/anchors.py + probes/lingual/vendor.py: knob_subjects).  The re-anchor counts
    are reported; a record whose span cannot be re-derived keeps its stored quote."""
    sys.path.insert(0, os.path.join(REPO, "probes", "lingual"))
    import vendor as V  # noqa: E402
    snaps = AN.snapshots()
    recs = []
    for fn in sorted(os.listdir(PILOT)):
        if fn.endswith(".jsonl"):
            recs += [json.loads(l) for l in open(os.path.join(PILOT, fn))]
    knob_anchors = {s["subject"]["id"]: s["anchor"] for s in V.knob_subjects() if not s.get("error")}
    stat = collections.Counter()
    doc_windows = {}
    cards = {}
    for r in recs:
        kind = r["kind"]
        subj = r.get("subject") or {}
        r.setdefault("fields", {})
        if kind == "card.description":
            prog = subj.get("program")
            host = subj.get("host") or "ubuntu-26.04"
            snap = snaps.get(host) or snaps.get(host.split("-")[0])
            cp = AN.card_path(snap, prog) if snap else None
            if cp:
                card = json.load(open(cp))
                w = AN.doc_window_text(card, snap, prog)
                r["document"] = w["quote"]
                r["anchor"]["file"] = w.get("file")
                doc_windows[r["record_id"]] = len(w["quote"])
                stat["card_reanchored"] += 1
            else:
                stat["card_stored_quote"] += 1
        elif kind == "option.description":
            host = subj.get("host")
            snap = snaps.get(host) or snaps.get(host.split("-")[0]) if host else None
            forms = r["fields"].get("forms") or []
            cp = AN.card_path(snap, subj.get("program")) if snap else None
            a = None
            if cp and forms:
                key = (snap, subj.get("program"))
                if key not in cards:
                    cards[key] = json.load(open(cp))
                a = AN.option_anchor(cards[key], snap, forms[0])
            if a and len(a["quote"]) > len(r["anchor"].get("quote") or ""):
                r["anchor"] = {k: a.get(k) for k in ("kind", "file", "span", "quote")}
                stat["option_reanchored"] += 1
            else:
                stat["option_stored_quote"] += 1
        elif kind == "system_knob":
            a = knob_anchors.get(subj.get("id"))
            if a and len(a.get("quote") or "") > len(r["anchor"].get("quote") or ""):
                r["anchor"] = {"kind": a.get("kind"), "file": a.get("file"), "page": a.get("page"),
                               "quote": a.get("quote")}
                stat["knob_reanchored"] += 1
            else:
                stat["knob_stored_quote"] += 1
    return recs, {"doc_windows_chars": doc_windows, "reanchor": dict(stat)}


def pilot_attribution(recs: list[dict], floors: dict) -> dict:
    """Which rules cause the 34.5 % (strict) and 49 % (v1.1-record) pilot numbers (2-R44 §4)."""
    idx = G.DuplicateIndex()
    for r in recs:
        idx.add(r["record_id"], r["text"])
    stored = collections.Counter()
    v1 = collections.Counter()
    combos = collections.Counter()
    for r in recs:
        res = G.gate_record(r, floors=floors, peers=idx, variant="ling-gate-v1")
        fails = res["gate"]["failures"]
        rules = sorted({f.split()[0] for f in fails})
        v1["pass" if not fails else "fail"] += 1
        combos["+".join(rules) if rules else "pass"] += 1
        stored[(r["kind"], bool(r["gate"].get("pass")), bool(r["gate"].get("v11_pass")))] += 1
    # stored pilot gate (2-R44 code, on the pilot's own anchors) vs this gate
    out = {
        "stored_strict_pass": sum(1 for r in recs if r["gate"].get("pass")),
        "stored_v11_pass": sum(1 for r in recs if r["gate"].get("v11_pass")),
        "stored_strict_by_kind": {}, "stored_v11_by_kind": {},
        "ling_gate_v1_pass": v1.get("pass", 0),
        "ling_gate_v1_pass_pct": round(100.0 * v1.get("pass", 0) / len(recs), 1),
        "failure_combinations_top": combos.most_common(12),
    }
    for kind in sorted({r["kind"] for r in recs}):
        sub = [r for r in recs if r["kind"] == kind]
        out["stored_strict_by_kind"][kind] = sum(1 for r in sub if r["gate"].get("pass"))
        out["stored_v11_by_kind"][kind] = sum(1 for r in sub if r["gate"].get("v11_pass"))
    # decomposition: how many fail G-L2 strict only, G-L4 action_verb only, both
    dec = collections.Counter()
    for r in recs:
        res = G.gate_record(r, floors=floors, peers=idx, variant="ling-gate-v1")
        rules = set(f.split()[0] for f in res["gate"]["failures"])
        l2 = "G-L2" in rules
        l4 = any(f.startswith("G-L4 aspect action_verb") for f in res["gate"]["failures"])
        dec[("G-L2" if l2 else "") + ("+action_verb" if l4 else "") or "neither"] += 1
    out["l2_vs_verb"] = dict(dec)
    return out


# --------------------------------------------------------------------------- B: ultra 53
def ultra53_arm(floors: dict) -> tuple[list[dict], dict]:
    snaps = AN.snapshots()
    rows = [json.loads(l) for l in open(ULTRA53)]
    recs, skipped = [], []
    fam_snap = {"debian": "debian-13", "nixos": "nixos-26.11", "macos": "macos-27.3", "ubuntu": "ubuntu-26.04",
                "arch": "arch", "fedora": "fedora-45", "gentoo": "gentoo", "alpine": "alpine-3.24",
                "opensuse": "opensuse-tumbleweed"}
    for i, r in enumerate(rows):
        fam = r["family"]
        snap = snaps.get(fam_snap.get(fam, fam))
        cp = AN.card_path(snap, r["name"]) if snap else None
        text = r.get("description") or ""
        if not cp or not text:
            skipped.append({"id": r["id"], "why": "no card/page in the current store" if not cp else "empty text"})
            continue
        card = json.load(open(cp))
        w = AN.doc_window_text(card, snap, r["name"])
        rec = {
            "record_id": f"ultra53:{r['id']}", "kind": "card.description",
            "subject": {"type": "program", "id": f"prog:{r['name']}", "program": r["name"], "host": fam},
            "snapshot": snap, "family": fam, "text": text, "lang": "en",
            "anchor": {"kind": "document-window", "file": w.get("file"), "quote": w["quote"]},
            "fields": {"name": r["name"], "available_words": r.get("available_words")},
            "producer": {"method": "synth", "model": "qwen4-35b-a3b-iq2_s", "prompt_id": "D2-synth",
                         "recipe": "2-R42 §4.2"},
            "doc_chars": r.get("doc_chars"), "window_chars": r.get("window_chars"),
            "reported": {"mean_support": r.get("mean_support"), "words": r.get("words"),
                         "invented_options": r.get("invented_options"),
                         "support_gate_passed": r.get("support_gate_passed")},
        }
        recs.append(rec)
    return recs, {"n": len(recs), "skipped": skipped}


# --------------------------------------------------------------------------- C: extractive
def sample_cards(n_card=200, n_opt=500, n_env=50, n_cfg=50):
    rng = random.Random(SEED)
    card_paths = sorted(glob.glob(os.path.join(CARDS, "*", "*", "card.json")))
    rng.shuffle(card_paths)
    opts, envs, cfgs = [], [], []
    for p in sorted(glob.glob(os.path.join(CARDS, "*", "*", "card.json"))):
        snap = p.split(os.sep)[-3]
        if snap.startswith("_"):
            continue
        c = json.load(open(p))
        prog = (c.get("program", {}).get("value", {}) or {}).get("name") or os.path.basename(os.path.dirname(p))
        for o in (c.get("options", {}).get("value") or []):
            if (o.get("description") or "").strip():
                opts.append((p, snap, prog, o))
        for e in (c.get("env_vars", {}).get("value") or []):
            if (e.get("description") or "").strip():
                envs.append((p, snap, prog, e))
        for g in (c.get("config_files", {}).get("value") or []):
            if (g.get("description") or "").strip():
                cfgs.append((p, snap, prog, g))
    return card_paths, opts, envs, cfgs


def extractive_arm(floors: dict, n_card=200, n_opt=500, n_env=50, n_cfg=50) -> tuple[list[dict], dict]:
    rng = random.Random(SEED)
    card_paths, opts, envs, cfgs = sample_cards()
    recs = []
    diag = collections.Counter()

    # --- card.description (text = the card's extractive description, anchor = page window)
    for p in rng.sample(card_paths, min(n_card, len(card_paths))):
        snap = p.split(os.sep)[-3]
        c = json.load(open(p))
        prog = (c.get("program", {}).get("value", {}) or {}).get("name") or os.path.basename(os.path.dirname(p))
        dv = c.get("description", {}).get("value") or {}
        text = (dv.get("text") or "").strip()
        w = AN.doc_window_text(c, snap, prog)
        recs.append({
            "record_id": f"ext:card.description:{snap}/{prog}", "kind": "card.description",
            "subject": {"type": "program", "id": f"prog:{prog}", "program": prog, "host": snap},
            "snapshot": snap, "family": snap.split("-")[0], "text": text, "lang": "en",
            "anchor": {"kind": "document-window", "file": w.get("file"), "quote": w["quote"]},
            "fields": {"name": prog, "available_words": dv.get("available_words")},
            "producer": {"method": "extracted", "model": None, "prompt_id": None}})

    # --- option.description (text = the option's extractive description, anchor = its own span)
    tmp = rng.sample(opts, min(n_opt, len(opts)))
    card_cache = {}
    for p, snap, prog, o in tmp:
        if p not in card_cache:
            card_cache[p] = json.load(open(p))
        card = card_cache[p]
        form = (o["forms"][0]["form"] if o.get("forms") else None)
        a = AN.option_anchor(card, snap, form)
        if not a:
            diag["option_no_anchor"] += 1
            continue
        val = o.get("value") if isinstance(o.get("value"), dict) else {}
        recs.append({
            "record_id": f"ext:option.description:{snap}/{prog}/{form}", "kind": "option.description",
            "subject": {"type": "option", "id": o["id"], "program": prog, "host": snap},
            "snapshot": snap, "family": snap.split("-")[0], "text": (o.get("description") or "").strip(), "lang": "en",
            "anchor": a, "fields": {"forms": [f["form"] for f in (o.get("forms") or [])],
                                   "setting": o.get("setting"), "arity": o.get("arity"),
                                   "value_kind": val.get("kind"), "value_name": val.get("name"),
                                   "enum_values": val.get("enum_values"), "label": o.get("label"),
                                   "default": val.get("default")},
            "producer": {"method": "extracted", "model": None, "prompt_id": None}})

    # --- env_var / config_path
    for p, snap, prog, e in rng.sample(envs, min(n_env, len(envs))):
        c = card_cache.get(p) or json.load(open(p)); card_cache[p] = c
        a = AN.field_anchor(e, snap)
        if not a:
            diag["env_no_anchor"] += 1
            continue
        recs.append({
            "record_id": f"ext:env_var:{snap}/{prog}/{e.get('name')}", "kind": "env_var",
            "subject": {"type": "env", "id": f"env:{e.get('name')}", "program": prog, "host": snap},
            "snapshot": snap, "family": snap.split("-")[0], "text": (e.get("description") or "").strip(),
            "lang": "en", "anchor": a,
            "fields": {"name": e.get("name"), "kind": e.get("kind"), "default": e.get("default"),
                       "values": e.get("values"), "related_option": e.get("related_option")},
            "producer": {"method": "extracted", "model": None, "prompt_id": None}})
    for p, snap, prog, g in rng.sample(cfgs, min(n_cfg, len(cfgs))):
        c = card_cache.get(p) or json.load(open(p)); card_cache[p] = c
        a = AN.field_anchor(g, snap)
        if not a:
            diag["cfg_no_anchor"] += 1
            continue
        recs.append({
            "record_id": f"ext:config_path:{snap}/{prog}/{g.get('path')}", "kind": "config_path",
            "subject": {"type": "config", "id": f"cfg:{g.get('path')}", "program": prog, "host": snap},
            "snapshot": snap, "family": snap.split("-")[0], "text": (g.get("description") or "").strip(),
            "lang": "en", "anchor": a,
            "fields": {"path": g.get("path"), "role": g.get("role"), "access": g.get("access"),
                       "format": g.get("format")},
            "producer": {"method": "extracted", "model": None, "prompt_id": None}})

    # --- system knobs from the T7 claims (nix / sysctl / kconfig descriptions)
    kn = knob_sample(n_nix=100, n_sysctl=40, n_kconfig=60)
    diag.update(kn["diag"])
    recs += kn["recs"]
    return recs, {"n": len(recs), "diag": dict(diag), "sample": {"cards_available": len(card_paths),
                "options_with_text": len(opts), "env_with_text": len(envs), "config_with_text": len(cfgs)},
                "seed": SEED}


def _claim_value(con, row):
    fn = row["file"]
    p = fn if os.path.isabs(fn) else os.path.join(REPO, fn)
    with open(p, "rb") as f:
        f.seek(row["offset"])
        return json.loads(f.read(row["length"]))["value"]


def knob_sample(n_nix=100, n_sysctl=40, n_kconfig=60) -> dict:
    rng = random.Random(SEED)
    diag = collections.Counter()
    if not os.path.exists(CLAIMS_DB):
        return {"recs": [], "diag": {"claims_db_missing": 1}}
    con = sqlite3.connect(CLAIMS_DB)
    con.row_factory = sqlite3.Row
    recs = []
    sample = collections.Counter()
    for source, domain, want in (("nix", "nix", n_nix), ("sysctl-db", "sysctl", n_sysctl), ("kconfig-db", "kconfig", n_kconfig)):
        subj = [r["subject"] for r in con.execute(
            "select distinct subject from claims where source_id = ? and predicate = 'has_description' "
            "and subject like 'knob:%' order by subject", (source,))]
        pick = rng.sample(subj, min(want, len(subj)))
        for s in pick:
            rows = con.execute("select * from claims where source_id = ? and subject = ? and predicate in "
                               "('has_description','has_type','has_default','has_summary') order by predicate",
                               (source, s)).fetchall()
            vals = {}
            for r in rows:
                vals.setdefault(r["predicate"], []).append(_claim_value(con, r))
            desc = (vals.get("has_description") or [""])[0]
            if not isinstance(desc, str) or not desc.strip():
                diag["knob_empty_description"] += 1
                continue
            anchor_text = desc
            for k in ("has_type", "has_default", "has_summary"):
                v = (vals.get(k) or [None])[0]
                if isinstance(v, (str, int, float, bool)) and v not in (None, ""):
                    anchor_text += "\n" + f"{k[4:]}: {v}"
            knob = s[len("knob:"):]
            recs.append({
                "record_id": f"ext:system_knob:{knob}", "kind": "system_knob",
                "subject": {"type": "knob", "id": s, "program": None, "host": domain},
                "snapshot": None, "family": "nixos" if domain == "nix" else ("sysctl-kernel" if domain == "sysctl" else "kconfig"),
                "text": desc.strip(), "lang": "en",
                "anchor": {"kind": "t7-record", "file": f"claims/{source}", "quote": anchor_text},
                "fields": {"knob": knob, "knob_kind": domain, "layer": None, "volatility": None,
                           "evidence_tier": "T7", "type": (vals.get("has_type") or [None])[0],
                           "default": (vals.get("has_default") or [None])[0], "enumerator": None},
                "producer": {"method": "extracted", "model": None, "prompt_id": None, "source": source}})
            sample[domain] += 1
    con.close()
    return {"recs": recs, "diag": dict(diag), "sample": dict(sample)}


# --------------------------------------------------------------------------- reference (2B / 4B)
def reference_2b() -> dict:
    d = json.load(open(ULTRA_DESC))
    return {
        "note": "2-R42 §4.2 on the same 53 eligible cards. The 2B per-record texts lived in git-ignored "
                "data/cards/_model_sample/runs_synth.jsonl and are no longer on disk; the 53 rows here are the "
                "stored aggregate of the same strict scorer ling-gate-v1 uses. 4B description_synth was not run.",
        "2B_53": {k: d["2B_53"].get(k) for k in ("n", "valid", "truncated", "words_median", "words_mean",
                                                 "mean_support_median", "mean_support_mean", "sentences_ge_08_mean",
                                                 "support_gate_passed", "gate_pct_passed") if k in d["2B_53"]},
        "2B_53_all": d["2B_53"],
        "ultra_53": {k: d["ultra_53"].get(k) for k in ("n", "valid", "words_median", "mean_support_median",
                                                       "mean_support_mean", "support_gate_passed") if k in d["ultra_53"]},
    }


# --------------------------------------------------------------------------- run
def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--release-skeleton", action="store_true", default=True)
    ap.add_argument("--no-release", action="store_true")
    ap.add_argument("--out", default=OUT)
    a = ap.parse_args()
    floors = G.load_floors()
    t0 = time.time()
    out = {"meta": {"schema": "LINGUAL-gate-calibration-v1", "round": "2-R67", "generated": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                    "gate_version": G.GATE_VERSION, "variants": list(VARIANTS), "seed": SEED,
                    "script": "probes/lingual/gate_calibrate.py",
                    "code": ["lingual/gate.py", "lingual/store.py", "lingual/anchors.py"],
                    "floors": "lingual/floors.json (copy of LINGUAL-floors.json)"}}

    # A pilot
    pilot, docw = pilot_arm(floors)
    out["arms"] = {"pilot_ultra": {"n": len(pilot), "kinds": dict(collections.Counter(r["kind"] for r in pilot)),
                                   "reanchor": docw, "variants": gate_arm(pilot, floors)}}
    out["pilot_rule_attribution"] = pilot_attribution(pilot, floors)

    # B ultra53
    u53, u53_meta = ultra53_arm(floors)
    out["arms"]["ultra53"] = {"n": len(u53), "skipped": u53_meta["skipped"], "variants": gate_arm(u53, floors)}
    out["reference_2b_4b"] = reference_2b()
    out["arms"]["pilot_ultra"]["knob_fields_filled_v1"] = knob_fields_filled(pilot, floors)

    # C extractive
    ext, ext_meta = extractive_arm(floors)
    out["arms"]["extractive"] = {"n": len(ext), "meta": ext_meta, "variants": gate_arm(ext, floors)}
    out["arms"]["extractive"]["kinds"] = dict(collections.Counter(r["kind"] for r in ext))
    out["arms"]["extractive"]["knob_fields_filled_v1"] = knob_fields_filled(ext, floors)

    # D cases + E release skeleton from the pilot subset (re-gated)
    release_info = {}
    if not a.no_release:
        release_records = []
        for r in pilot:
            rec = {k: r[k] for k in ("record_id", "kind", "subject", "snapshot", "text", "lang", "anchor",
                                     "evidence", "fields", "producer", "family") if k in r}
            rec["document"] = r.get("document") if r["kind"] == "card.description" else None
            if not rec.get("document"):
                rec.pop("document", None)
            rec["producer"] = dict(rec.get("producer") or {}, method="synth")
            release_records.append(rec)
        res = ST.build_release(release_records, "2026-12-26.1", variant="ling-gate-v1",
                               producer={"method": "synth", "model": "qwen4-35b-a3b-iq2_s",
                                         "recipe": "2-R42 §4.4 recipe (wired limit 13824); subset = 2-R44 pilot re-gated"},
                               supersedes="2026-12-25.1", update_current=False)
        release_info = {"release_id": "2026-12-26.1", "dir": os.path.relpath(res["dir"], REPO),
                        "counts": res["release"]["counts"], "manifest_sha256": res["release"]["manifest_sha256"],
                        "gate_report_rules": {k: {"fail": v["fail"]} for k, v in res["gate_report"]["rules"].items()},
                        "note": "calibration subset = the 110 pilot assets re-gated under ling-gate-v1 "
                                "(index.sqlite rebuilt over every release on disk; `current` not moved)"}
    out["release_skeleton"] = release_info

    # cases: use the pilot release records directly (store index includes it)
    try:
        s = ST.Store(release="2026-12-25.1")
        # status comes from the stored release; compute against the re-gated release if built
        out["cases_on_pilot_release"] = {k: v for k, v in s.case_coverage().items() if k != "detail"}
        s.close()
    except Exception as e:  # pragma: no cover
        out["cases_on_pilot_release"] = {"error": repr(e)}
    if release_info:
        s = ST.Store(release="2026-12-26.1")
        cc = s.case_coverage()
        out["cases_on_calibration_release"] = {k: v for k, v in cc.items() if k != "detail"}
        out["cases_detail"] = cc["detail"]
        s.close()

    out["meta"]["seconds"] = round(time.time() - t0, 1)
    os.makedirs(os.path.dirname(a.out), exist_ok=True)
    json.dump(out, open(a.out, "w"), indent=1)
    print("wrote", a.out, "secs", out["meta"]["seconds"])
    for arm, d in out["arms"].items():
        for var, sm in d["variants"].items():
            print(f"{arm:14s} {var:14s} n={sm['n']:4d} pass={sm['pass']:4d} ({sm['pass_pct']}%) "
                  f"below={sm['below_floor']} rej={sm['rejected']} fail={sm['fail_by_rule']}")


if __name__ == "__main__":
    main()
