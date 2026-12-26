#!/usr/bin/env python3
"""probes/lingual/cases_v2.py — protocol 26 §4b–§4d verification suite (LINGUAL-cases-v2).

Stratified, deterministic, record-derived case set for the lingual produce:

  * `card.description` — ~200 cards across family × doc richness (rich / medium / thin / help-only)
    × option-count bin × program class;
  * short-span kinds `option.description`, `env_var`, `config_path`, `system_knob` — 100 each,
    stratified by anchor type (man block / man paragraph / help span / T7 record) and anchor length.

Every gold value is derived from the record and its anchor span (`lingual/anchors.py`,
`lingual/gate.py`): the options/forms/env names/paths/knob names and types, the aspects the gate
will require for that record (`gate.aspects_for` on the empty text, which reads the record fields
and the anchor), the literals the text must keep closed-world, and the anchor length / sha.
No model is involved in the gold.

Split: every third case of each (kind, stratum) is `holdout` (~1/3); the rest `dev` (~2/3).
Selection: score = sha256(seed|key) order inside each stratum (deterministic, no RNG state).

Usage:
  python3 probes/lingual/cases_v2.py generate          # writes LINGUAL-cases-v2.json (+ scan cache)
  python3 probes/lingual/cases_v2.py verify --release-dir data/lingual/releases/<id>
  python3 probes/lingual/cases_v2.py summary
"""
from __future__ import annotations

import argparse
import collections
import glob
import hashlib
import json
import os
import random
import re
import sqlite3
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
for _p in (os.path.join(REPO, "lingual"), os.path.join(REPO, "eval"), HERE):
    if _p not in sys.path:
        sys.path.insert(0, _p)
import anchors as AN   # noqa: E402
import gate as G       # noqa: E402
import context as CX   # noqa: E402

D = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
OUT_JSON = os.path.join(D, "LINGUAL-cases-v2.json")
CACHE_ROOT = os.path.join(REPO, "data", "lingual", "cases-v2")
SCAN_PATH = os.path.join(CACHE_ROOT, "cards-scan.jsonl")
SEED = "2-R71"
CLAIMS_DB = os.path.join(REPO, "data", "claims", "claims.db")

CARD_N = 200
SHORT_N = {"option.description": 100, "env_var": 100, "config_path": 100, "system_knob": 100}
KNOB_CLASS = {"kconfig": ("L0", "static"), "sysctl": ("L0", "slow"), "nix": ("L2", "static")}
KNOB_SOURCE_ID = {"kconfig": "kconfig-db", "sysctl": "sysctl-db", "nix": "nix"}
# length mix per source (feasible against each source's own distribution: kconfig is mostly 20-59,
# nix mostly <20, sysctl 20-59 and 60-149)
KNOB_LEN_Q = {"kconfig": {"short<20": 0.25, "20-59": 0.45, "60-149": 0.25, "long150+": 0.05},
              "sysctl": {"short<20": 0.15, "20-59": 0.40, "60-149": 0.35, "long150+": 0.10},
              "nix": {"short<20": 0.45, "20-59": 0.40, "60-149": 0.12, "long150+": 0.03}}
ENUM = {"sysctl": "sysctl", "defaults": "defaults", "nix": "nix-env"}


def _now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def score(*parts) -> str:
    return hashlib.sha256("|".join([SEED] + [str(p) for p in parts]).encode()).hexdigest()


def sha(s: str) -> str:
    return hashlib.sha256((s or "").encode()).hexdigest()[:16]


def wc(s: str) -> int:
    return len((s or "").split())


# --------------------------------------------------------------------------- scan
def scan_cards(force: bool = False) -> list[dict]:
    """One pass over data/cards: per card, the fields the strata and the gold need."""
    os.makedirs(CACHE_ROOT, exist_ok=True)
    if os.path.exists(SCAN_PATH) and not force:
        return [json.loads(l) for l in open(SCAN_PATH)]
    paths = sorted(glob.glob(os.path.join(AN.CARD_ROOT, "*", "*", "card.json")))
    out = []
    t0 = time.time()
    for p in paths:
        snap = p.split(os.sep)[-3]
        prog = p.split(os.sep)[-2]
        if snap.startswith("_"):
            continue
        try:
            c = json.load(open(p))
        except Exception:
            continue
        dv = (c.get("description") or {}).get("value") or {}
        psrc = (((c.get("description") or {}).get("provenance") or {}).get("sources") or [])
        cv = (c.get("coverage") or {}).get("value") or {}
        options = []
        for o in (c.get("options", {}).get("value") or []):
            forms = [f.get("form") for f in (o.get("forms") or []) if f.get("form")]
            if not forms:
                continue
            srcs = (o.get("provenance") or {}).get("sources") or []
            options.append({"id": o.get("id"), "forms": forms, "label": o.get("label"),
                            "setting": o.get("setting"), "arity": o.get("arity"),
                            "label_basis": o.get("label_basis"),
                            "desc_words": wc(o.get("description") or ""),
                            "src_kinds": sorted({s.get("kind") for s in srcs if s.get("kind")}),
                            "features": (o.get("features") or {}) if isinstance(o.get("features"), dict) else {}})
        envs, cfgs = [], []
        for r in ((c.get("env_vars") or {}).get("value") or []):
            srcs = (r.get("provenance") or {}).get("sources") or []
            envs.append({"name": r.get("name"), "kind": r.get("kind"), "default": r.get("default"),
                         "values": r.get("values"), "related_option": r.get("related_option"),
                         "src_kinds": sorted({s.get("kind") for s in srcs if s.get("kind")})})
        for r in ((c.get("config_files") or {}).get("value") or []):
            srcs = (r.get("provenance") or {}).get("sources") or []
            cfgs.append({"path": r.get("path"), "role": r.get("role"), "access": r.get("access"),
                         "format": r.get("format"), "related_option": r.get("related_option"),
                         "src_kinds": sorted({s.get("kind") for s in srcs if s.get("kind")})})
        out.append({
            "snapshot": snap, "family": snap.split("-")[0], "program": prog,
            "available_words": dv.get("available_words") or wc(dv.get("text") or ""),
            "desc_src_kind": psrc[0].get("kind") if psrc else None,
            "man_present": bool((cv.get("man") or {}).get("present")),
            "help_present": bool((cv.get("help") or {}).get("present")),
            "subhelp_present": bool((cv.get("subhelp") or {}).get("present")),
            "comp_present": bool((cv.get("completions") or {}).get("present")),
            "pkg_present": bool((cv.get("pkgdesc") or {}).get("present")),
            "whatis_present": bool((cv.get("whatis") or {}).get("present")),
            "class": (c.get("program", {}).get("value") or {}).get("class"),
            "kind": (c.get("program", {}).get("value") or {}).get("kind"),
            "synopsis_words": wc(((c.get("synopsis") or {}).get("value") or {}).get("text") or ""),
            "n_options": len(options), "n_env": len(envs), "n_cfg": len(cfgs),
            "n_positionals": len((c.get("positionals") or {}).get("value") or []),
            "has_subcommands": bool((c.get("subcommands") or {}).get("value")),
            "options": options, "envs": envs, "cfgs": cfgs,
        })
    with open(SCAN_PATH, "w") as f:
        for r in out:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    print(f"scan: {len(out)} cards in {time.time() - t0:.1f}s -> {os.path.relpath(SCAN_PATH, REPO)}", flush=True)
    return out


def richness(c: dict) -> str:
    if not c["man_present"] or c.get("desc_src_kind") != "man":
        return "help-only" if (c["help_present"] or c["subhelp_present"]) else "no-doc"
    aw = c["available_words"]
    return "rich" if aw >= 400 else ("medium" if aw >= 150 else "thin")


def optbin(n: int) -> str:
    if n <= 5:
        return "0-5"
    if n <= 20:
        return "6-20"
    if n <= 60:
        return "21-60"
    return "61+"


def cls_bucket(c: str | None) -> str:
    c = (c or "").lower()
    if any(x in c for x in ("admin", "system", "daemon", "kernel", "service", "server")):
        return "admin"
    if "user" in c:
        return "user"
    return "other"


def cls_key(c: dict) -> str:
    """Program class stratum: the program class bucket and the program kind (binary/alias/multicall)."""
    return f"{cls_bucket(c.get('class'))}/{(c.get('kind') or 'unknown')}"


# --------------------------------------------------------------------------- card cases
def card_cases(cards: list[dict], floors: dict) -> list[dict]:
    by = [c for c in cards if richness(c) != "no-doc"]
    fams = sorted({c["family"] for c in by})
    fam_q = {f: (CARD_N // len(fams)) + (1 if i < CARD_N % len(fams) else 0) for i, f in enumerate(fams)}
    rich_q = [("rich", 9), ("medium", 5), ("thin", 4), ("help-only", 4)]      # per family, sums 22
    chosen, used_prog = [], set()
    for fam in fams:
        pool = [c for c in by if c["family"] == fam]
        # candidates per richness bucket ordered by score, spread over option bins & class
        for rname, quota in rich_q:
            want = min(quota, fam_q[fam] - sum(1 for x in chosen if x["family"] == fam))
            if want <= 0:
                continue
            cand = [c for c in pool if richness(c) == rname]
            # order: round-robin over class buckets (user-facing/binary, user-facing/alias,
            # system-internal/binary …), hash order inside each, so rare classes are represented
            groups = collections.defaultdict(list)
            for c in cand:
                groups[cls_key(c)].append(c)
            for g in groups.values():
                g.sort(key=lambda c: score("card", c["snapshot"], c["program"]))
            order = []
            keys = sorted(groups)
            i = 0
            while any(groups[k] for k in keys):
                k = keys[i % len(keys)]
                if groups[k]:
                    order.append(groups[k].pop(0))
                i += 1
            got = 0
            for pass_used in (False, True):
                for c in order:
                    if got >= want:
                        break
                    if (not pass_used) and c["program"] in used_prog:
                        continue
                    if any(x["snapshot"] == c["snapshot"] and x["program"] == c["program"] for x in chosen):
                        continue
                    chosen.append(dict(c, richness=rname, optbin=optbin(c["n_options"]), cls=cls_key(c)))
                    used_prog.add(c["program"])
                    got += 1
    # top up to CARD_N over remaining cards if a bucket ran short
    if len(chosen) < CARD_N:
        have = {(x["snapshot"], x["program"]) for x in chosen}
        rest = sorted((c for c in by if (c["snapshot"], c["program"]) not in have),
                      key=lambda c: score("card-fill", c["snapshot"], c["program"]))
        for c in rest[:CARD_N - len(chosen)]:
            chosen.append(dict(c, richness=richness(c), optbin=optbin(c["n_options"]), cls=cls_key(c)))
    chosen = chosen[:CARD_N]
    # deterministic order: family, richness, program
    chosen.sort(key=lambda c: (c["family"], c["richness"], c["program"], c["snapshot"]))
    # split: every 3rd inside each stratum
    cnt = collections.Counter()
    cases = []
    for i, c in enumerate(chosen):
        sk = (c["family"], c["richness"])
        idx = cnt[sk]
        cnt[sk] += 1
        split = "holdout" if idx % 3 == 2 else "dev"
        card = json.load(open(os.path.join(AN.CARD_ROOT, c["snapshot"], c["program"], "card.json")))
        doc = AN.doc_window_text(card, c["snapshot"], c["program"])["quote"]
        sections = [s["name"] for s in CX.section_split(doc)]
        fields = {"name": c["program"], "family": c["family"], "n_options": c["n_options"],
                  "available_words": c["available_words"]}
        req = G.aspects_for("card.description", "", fields, doc[:12000], "ling-gate-v1.1")["required"]
        forms = sorted({f for o in c["options"] for f in o["forms"]})
        cases.append({
            "id": f"C{i + 1:04d}", "kind": "card.description", "split": split,
            "stratum": {"family": c["family"], "richness": c["richness"], "optbin": c["optbin"],
                        "class": c["cls"], "help_only": c["richness"] == "help-only"},
            "program": c["program"], "family": c["family"], "snapshot": c["snapshot"],
            "gold": {
                "fields": fields,
                "extractive_words": wc(((card.get("description") or {}).get("value") or {}).get("text") or ""),
                "anchor": {"kind": "document-window", "chars": min(len(doc), 12000), "words": wc(doc[:12000]),
                           "sha256_16": sha(doc[:12000]), "sections": sections},
                "aspects_required": req,
                "literals": {"option_forms": forms[:40], "n_option_forms": len(forms),
                             "n_named_options": len(forms)},
                "floor": {"min": 40, "max": 1000,
                          "target": floors["kinds"]["card.description"].get("target_rule_band")
                          if isinstance(floors.get("kinds", {}).get("card.description"), dict) else None},
                "expected_short_of_target": c["available_words"] < 400,
            },
        })
    return cases


# --------------------------------------------------------------------------- short-span cases
def _anchor_len_bin(w: int) -> str:
    if w < 20:
        return "short<20"
    if w < 60:
        return "20-59"
    if w < 150:
        return "60-149"
    return "long150+"


def _fill_pool(pool: list[dict], quota: dict, key_fields) -> list[dict]:
    """Take items from `pool` (already in hash order) to fill quota cells keyed by key_fields."""
    left = dict(quota)
    out = []
    for it in pool:
        k = tuple(it[s] for s in key_fields)
        if left.get(k, 0) > 0:
            left[k] -= 1
            out.append(it)
    return out


def option_cases(cards: list[dict], n: int, floors: dict) -> list[dict]:
    # candidates: options with a man or help evidence, score-ordered across the whole store
    cand = []
    for c in cards:
        if richness(c) == "no-doc":
            continue
        for o in c["options"]:
            if not o["forms"]:
                continue
            if "man" not in o["src_kinds"] and "help" not in o["src_kinds"]:
                continue
            cand.append((c, o))
    cand.sort(key=lambda co: score("opt", co[0]["snapshot"], co[0]["program"], co[1]["id"]))
    quota = {("man", "short<20"): 18, ("man", "20-59"): 30, ("man", "60-149"): 30, ("man", "long150+"): 12,
             ("help", "short<20"): 3, ("help", "20-59"): 5, ("help", "60-149"): 2, ("help", "long150+"): 0}
    seen_form_arity = collections.Counter()
    cases, tried = [], 0
    for c, o in cand:
        if len(cases) >= n or tried > 4000:
            break
        # prefer variety: skip when this (man/help × arity) has way more than its share
        tried += 1
        an = AN.option_anchor(_card(c["snapshot"], c["program"]), c["snapshot"], o["forms"][0])
        if not an or not an.get("quote"):
            continue
        q = an["quote"]
        akey = "help" if an.get("kind") == "help" else "man"
        lb = _anchor_len_bin(wc(q))
        k = (akey, lb)
        if quota.get(k, 0) <= 0:
            continue
        quota[k] -= 1
        card = _card(c["snapshot"], c["program"])
        rec = next((x for x in (card.get("options", {}).get("value") or []) if x.get("id") == o["id"]), None)
        fields = {"forms": o["forms"], "label": o["label"], "setting": o["setting"], "arity": o["arity"],
                  "value_kind": (o.get("features") or {}).get("value_kind") if isinstance(o.get("features"), dict) else None,
                  "default": None}
        req = G.aspects_for("option.description", "", fields, q, "ling-gate-v1.2")["required"]
        lits = sorted({f for f in o["forms"]})
        forms_in_anchor = sorted({f for f in re.findall(r"(?<![\w-])--?[A-Za-z0-9][A-Za-z0-9_-]{0,30}", q)})
        cases.append({
            "id": None, "kind": "option.description", "split": None,
            "stratum": {"anchor": akey, "anchor_len": lb, "arity": o["arity"] or "n/a",
                        "family": c["family"], "src_kinds": ",".join(o["src_kinds"])},
            "program": c["program"], "family": c["family"], "snapshot": c["snapshot"],
            "subject_id": f"opt:{c['program']}:{o['forms'][0]}",
            "gold": {"fields": fields, "anchor": {"kind": an.get("kind"), "file": an.get("file"),
                                                  "method": "man-option-span" if akey == "man" else "help-span",
                                                  "words": wc(q), "chars": len(q), "sha256_16": sha(q)},
                     "aspects_required": req, "literals": lits,
                     "forms_in_anchor": forms_in_anchor[:12],
                     "target": {"min": floors["kinds"]["option.description"]["min"],
                                "target": floors["kinds"]["option.description"]["target"],
                                "max": floors["kinds"]["option.description"]["max"]}},
        })
        seen_form_arity[k] += 1
    return cases


def field_cases(kind: str, cards: list[dict], claims_con, n: int, floors: dict) -> list[dict]:
    key = "name" if kind == "env_var" else "path"
    pool = []
    for c in cards:
        for r in (c["envs"] if kind == "env_var" else c["cfgs"]):
            if not r.get(key):
                continue
            if not r["src_kinds"]:
                continue
            pool.append((c, r))
    pool.sort(key=lambda cr: score(kind, cr[0]["snapshot"], cr[0]["program"], cr[1][key]))
    # quotas: env = block 60 / para 20 / help 20 ; config = block 88 / para 8 / help 4
    q_method = {"block": 60 if kind == "env_var" else 90, "para": 20 if kind == "env_var" else 10,
                "span": 20 if kind == "env_var" else 10}
    q_len = {"short<20": 0.30, "20-59": 0.35, "60-149": 0.25, "long150+": 0.10}
    cases, try_n = [], 0
    cache = {}
    for c, r in pool:
        if len(cases) >= n or try_n > 3000:
            break
        try_n += 1
        if "man" in r["src_kinds"]:
            cp = (c["snapshot"], c["program"])
            card = cache.setdefault(cp, _card(*cp))
            coll = ((card.get("env_vars") if kind == "env_var" else card.get("config_files")) or {}).get("value") or []
            rec = next((x for x in coll if x.get(key) == r[key]), None)
            if rec is None:
                continue
            a = AN.env_or_cfg_anchor(rec, c["snapshot"], kind)
            if not a or not a.get("quote"):
                continue
            method = "block" if a.get("kind") == "man-block" else ("para" if a.get("kind") == "man" else "span")
            fields = ({"name": r["name"], "kind": r.get("kind") or "n/a", "default": _na(r.get("default")),
                       "values": _na(r.get("values")), "related_option": _na(r.get("related_option"))}
                      if kind == "env_var" else
                      {"path": r["path"], "role": _na(r.get("role")), "access": _na(r.get("access")),
                       "format": _na(r.get("format"))})
        else:
            # help-sourced record: anchor is the recorded span (provenance), no man block possible
            card = cache.setdefault((c["snapshot"], c["program"]), _card(c["snapshot"], c["program"]))
            coll = ((card.get("env_vars") if kind == "env_var" else card.get("config_files")) or {}).get("value") or []
            rec = next((x for x in coll if x.get(key) == r[key]), None)
            if rec is None:
                continue
            a = AN.field_anchor(rec, c["snapshot"]) or AN.field_para_anchor(rec, c["snapshot"])
            if not a or not a.get("quote"):
                continue
            method = "span"
            fields = ({"name": r["name"], "kind": r.get("kind") or "n/a", "default": _na(r.get("default")),
                       "values": _na(r.get("values")), "related_option": _na(r.get("related_option"))}
                      if kind == "env_var" else
                      {"path": r["path"], "role": _na(r.get("role")), "access": _na(r.get("access")),
                       "format": _na(r.get("format"))})
        q = a["quote"]
        lb = _anchor_len_bin(wc(q))
        if q_method.get(method, 0) <= 0:
            continue
        # length mix: fill proportionally inside each method bucket
        lq = [("short<20", 2), ("20-59", 2), ("60-149", 2), ("long150+", 1)]
        q_method[method] -= 1
        req = G.aspects_for(kind, "", fields, q, "ling-gate-v1.2")["required"]
        cases.append({
            "id": None, "kind": kind, "split": None,
            "stratum": {"anchor_method": method, "anchor_kind": a.get("kind"), "anchor_len": lb,
                        "family": c["family"], "has_related_option": bool(r.get("related_option"))},
            "program": c["program"], "family": c["family"], "snapshot": c["snapshot"],
            "subject_id": (f"env:{c['program']}:{r['name']}" if kind == "env_var" else f"cfg:{c['program']}:{r['path']}"),
            "gold": {"fields": fields,
                     "anchor": {"kind": a.get("kind"), "file": a.get("file"), "method": method,
                                "words": wc(q), "chars": len(q), "sha256_16": sha(q)},
                     "aspects_required": req, "literals": [r[key]],
                     "target": {"min": floors["kinds"][kind]["min"], "target": floors["kinds"][kind]["target"],
                                "max": floors["kinds"][kind]["max"]}},
        })
    return cases


def _na(v):
    return v if G.has_value(v) else "n/a"


def knob_cases(con, n: int, floors: dict) -> list[dict]:
    """knobs: kconfig 40, sysctl 20, nix 40; description length bins; layer/volatility from the class."""
    quotas = {"kconfig": 40, "sysctl": 20, "nix": 40}
    cases = []
    for source, want in quotas.items():
        rows = con.execute(
            "select subject, file, offset, length from claims where source_id = ? and predicate = 'has_description' "
            "and subject like 'knob:%' order by subject", (KNOB_SOURCE_ID[source],)).fetchall()
        # deterministic hash order over the subject list
        rows = sorted(rows, key=lambda r: score("knob", source, r[0]))
        got, tried = 0, 0
        frac = KNOB_LEN_Q[source]
        bin_q = {b: int(round(want * f)) for b, f in frac.items()}
        bin_q["20-59"] += want - sum(bin_q.values())
        for subj, fn, off, ln in rows:
            if got >= want or tried > want * 8:
                break
            tried += 1
            try:
                with open(os.path.join(REPO, fn), "rb") as f:
                    f.seek(off)
                    val = json.loads(f.read(ln))["value"]
            except Exception:
                continue
            if not isinstance(val, str) or wc(val) < 4:
                continue
            lb = _anchor_len_bin(wc(val))
            if bin_q.get(lb, 0) <= 0:
                continue
            # the other replicated claims of this knob (type / default / summary / field)
            extra = {}
            for r2 in con.execute("select predicate, file, offset, length from claims where subject = ? and "
                                  "predicate in ('has_type','has_default','has_summary','has_field')", (subj,)).fetchall():
                try:
                    with open(os.path.join(REPO, r2[1]), "rb") as f:
                        f.seek(r2[2])
                        extra.setdefault(r2[0], json.loads(f.read(r2[3]))["value"])
                except Exception:
                    pass
            knob = subj[len("knob:"):]
            layer, vol = KNOB_CLASS[source]
            fields = {"knob": knob, "knob_kind": source, "layer": layer, "volatility": vol,
                      "evidence_tier": "T7", "type": _na(extra.get("has_type")),
                      "default": G.simple_literal(extra.get("has_default")) or "n/a",
                      "enumerator": ENUM.get(source)}
            anchor_text = val.strip()
            for k in ("has_type", "has_default", "has_summary"):
                v = extra.get(k)
                if isinstance(v, (str, int, float, bool)) and v not in (None, ""):
                    anchor_text += "\n" + f"{k[4:]}: {v}"
            req = G.aspects_for("system_knob", "", fields, anchor_text, "ling-gate-v1.2")["required"]
            bin_q[lb] -= 1
            got += 1
            cases.append({
                "id": None, "kind": "system_knob", "split": None,
                "stratum": {"source": source, "anchor_len": lb, "layer": layer, "volatility": vol,
                            "has_field": "has_field" in extra, "has_example": "has_example" in extra,
                            "domain": knob.split(":")[0] if source == "kconfig" else source},
                "program": None, "family": source, "snapshot": None,
                "subject_id": subj,
                "gold": {"fields": fields,
                         "anchor": {"kind": "t7-record", "method": "t7-record", "words": wc(anchor_text),
                                    "chars": len(anchor_text), "sha256_16": sha(anchor_text)},
                         "aspects_required": req, "literals": [knob.split(":", 1)[-1]],
                         "description_words": wc(val),
                         "has_type": "has_type" in extra, "has_default": "has_default" in extra},
            })
    return cases


_CARD_CACHE: dict = {}


def _card(snap: str, prog: str) -> dict:
    k = (snap, prog)
    if k not in _CARD_CACHE:
        _CARD_CACHE[k] = json.load(open(os.path.join(AN.CARD_ROOT, snap, prog, "card.json")))
    return _CARD_CACHE[k]


def assign_short(by_kind: dict, n: int) -> dict:
    """Trim to n, number the ids, assign the dev/holdout split (every third of each stratum)."""
    for kind in sorted(by_kind):
        sub = by_kind[kind][:n]
        cnt = collections.Counter()
        for i, c in enumerate(sub):
            sk = json.dumps({k: v for k, v in c["stratum"].items() if k in ("anchor", "anchor_method", "anchor_len", "source", "layer")}, sort_keys=True)
            idx = cnt[sk]
            cnt[sk] += 1
            c["split"] = "holdout" if idx % 3 == 2 else "dev"
            c["id"] = f"{ {'option.description': 'O', 'env_var': 'E', 'config_path': 'F', 'system_knob': 'K'}[kind]}{i + 1:03d}"
        by_kind[kind] = sub
    return by_kind


# --------------------------------------------------------------------------- generate
def cmd_generate(args):
    t0 = time.time()
    floors = G.load_floors()
    if isinstance(floors.get("kinds"), dict):
        kinds = floors["kinds"]
    else:
        kinds = {k["kind"]: k for k in floors.get("kinds", [])} if isinstance(floors.get("kinds"), list) else floors
    floors = {"kinds": kinds}
    cards = scan_cards(force=args.rescan)
    ccases = card_cases(cards, floors)
    short = assign_short({
        "option.description": option_cases(cards, SHORT_N["option.description"], floors),
        "env_var": field_cases("env_var", cards, None, SHORT_N["env_var"], floors),
        "config_path": field_cases("config_path", cards, None, SHORT_N["config_path"], floors),
        "system_knob": knob_cases(sqlite3.connect(CLAIMS_DB), SHORT_N["system_knob"], floors),
    }, 100)
    cases = ccases + short["option.description"] + short["env_var"] + short["config_path"] + short["system_knob"]
    cases.sort(key=lambda c: (c["kind"], c["id"]))
    counts = collections.Counter((c["kind"], c["split"]) for c in cases)
    strata = {k: dict(collections.Counter(json.dumps({kk: vv for kk, vv in c["stratum"].items()}, sort_keys=True)
                                          for c in cases if c["kind"] == k)) for k in sorted({c["kind"] for c in cases})}
    meta = {
        "schema": "LINGUAL-cases-v2", "round": "2-R71", "seed": SEED, "generated": _now(),
        "purpose": "Verification suite for the lingual produce (protocol 26 §3, §4b–§4d, §5): stratified deterministic "
                   "cases for card.description and the short-span kinds (option.description, env_var, config_path, "
                   "system_knob). Gold fields, required aspects and literals are derived from the record and its anchor "
                   "span (lingual/gate.aspects_for, lingual/anchors.py), never from a model.",
        "generator": "probes/lingual/cases_v2.py",
        "universe": {"cards": len(cards), "cards_with_doc": sum(1 for c in cards if richness(c) != 'no-doc')},
        "counts": {"total": len(cases), **{f"{k}|{s}": n for (k, s), n in sorted(counts.items())}},
        "by_kind": {k: sum(1 for c in cases if c["kind"] == k) for k in sorted({c["kind"] for c in cases})},
        "split_rule": "every third case of each (kind, stratum) is holdout; the rest dev",
        "selection_rule": "score = sha256(seed|key) order inside each stratum; card cases prefer distinct programs",
        "strata_fields": {
            "card.description": ["family", "richness", "optbin", "class", "help_only"],
            "option.description": ["anchor", "anchor_len", "arity", "family"],
            "env_var": ["anchor_method", "anchor_kind", "anchor_len", "family"],
            "config_path": ["anchor_method", "anchor_kind", "anchor_len", "family"],
            "system_knob": ["source", "anchor_len", "layer", "volatility", "has_field", "domain"],
        },
        "strata": strata,
        "gold_rule": "fields = the record's declared fields; aspects_required = gate.aspects_for(kind, '', fields, anchor, "
                     "rule version)['required']; literals = forms/name/path/knob; anchor = method, words, chars, sha",
    }
    json.dump({"meta": meta, "cases": cases}, open(OUT_JSON, "w"), indent=1, ensure_ascii=False)
    print(json.dumps({k: meta[k] for k in ("counts", "by_kind")}, indent=1))
    print(f"written {os.path.relpath(OUT_JSON, REPO)} in {time.time() - t0:.1f}s")
    return meta


# --------------------------------------------------------------------------- verify / summary
def cmd_summary(args):
    d = json.load(open(OUT_JSON))
    print(json.dumps({"counts": d["meta"]["counts"], "by_kind": d["meta"]["by_kind"]}, indent=1))
    for k in ("card.description", "option.description", "env_var", "config_path", "system_knob"):
        sub = [c for c in d["cases"] if c["kind"] == k]
        keys = d["meta"]["strata_fields"][k]
        dist = {kk: dict(collections.Counter(str(c["stratum"].get(kk)) for c in sub)) for kk in keys}
        print(k, json.dumps(dist)[:600])


def cmd_verify(args):
    """Score a produced release against the suite (case coverage query 9, protocol 26 §9)."""
    d = json.load(open(OUT_JSON))
    rdir = args.release_dir
    recs = []
    for p in sorted(glob.glob(os.path.join(rdir, "records", "*.jsonl"))):
        for l in open(p):
            try:
                recs.append(json.loads(l))
            except Exception:
                pass
    by_kind = collections.defaultdict(list)
    for r in recs:
        by_kind[r.get("kind")].append(r)

    def match(c, r):
        if c["kind"] == "card.description":
            return r["subject"].get("program") == c["program"] and r.get("snapshot") == c["snapshot"]
        if c["kind"] == "option.description":
            sid = r["subject"].get("id") or ""
            form = c["subject_id"].split(":", 2)[-1]
            return r["subject"].get("program") == c["program"] and (sid.endswith(form) or form in sid)
        if c["kind"] in ("env_var", "config_path"):
            sid = r["subject"].get("id") or ""
            return sid == c["subject_id"] or (r["subject"].get("program") == c["program"] and
                                             c["subject_id"].split(":", 2)[-1] in sid)
        return r["subject"].get("id") == c["subject_id"]

    out = {}
    for kind in sorted({c["kind"] for c in d["cases"]}):
        sub = [c for c in d["cases"] if c["kind"] == kind]
        tot = collections.Counter()
        for c in sub:
            hit = next((r for r in by_kind.get(kind, []) if match(c, r)), None)
            tot["cases"] += 1
            tot[f"split:{c['split']}"] += 1
            if hit is None:
                tot["missing"] += 1
                continue
            tot["covered"] += 1
            g = c.get("gate") or hit.get("gate") or {}
            if g.get("pass"):
                tot["pass"] += 1
            req = c["gold"].get("aspects_required") or []
            asp = hit.get("aspects") or {}
            if all(asp.get(a) for a in req):
                tot["aspects_ok"] += 1
            m = hit.get("metrics") or {}
            if not m.get("invented_terms"):
                tot["literals_ok"] += 1
        out[kind] = dict(tot)
    print(json.dumps(out, indent=1))


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd")
    g = sub.add_parser("generate")
    g.add_argument("--rescan", action="store_true")
    sub.add_parser("summary")
    v = sub.add_parser("verify")
    v.add_argument("--release-dir", required=True)
    a = ap.parse_args()
    if a.cmd == "generate":
        cmd_generate(a)
    elif a.cmd == "summary":
        cmd_summary(a)
    elif a.cmd == "verify":
        cmd_verify(a)
    else:
        ap.print_help()


if __name__ == "__main__":
    main()
