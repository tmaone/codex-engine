#!/usr/bin/env python3
"""probes/lingual/produce_pilot.py — 2-R68 lingual produce pilot on the P-*-v1 prompt family.

Selects a stratified sample of subjects (card.description, option.description, env_var,
config_path, system_knob), builds the P-*-v1 prompt from `lingual/prompts/<kind>.md` (system block,
user template filled with the anchored quote and the structured fields), calls llama-server
(greedy, JSON-schema constrained), parses the JSON reply, gates it with `lingual/gate.py`
(ling-gate-v1 and ling-gate-v1.1), and writes the protocol 26 §2 asset to
`data/lingual/pilot/<model>/records.jsonl` (resumable).

Subcommands
  select   build the stratified sample  -> data/lingual/pilot/sample.json
  produce  call the model on the sample (resumable) -> data/lingual/pilot/<model>/records.jsonl
  report   aggregate gate/timing -> docs/2-research/data/program-surface/LINGUAL-produce-pilot.json
  release  build the pilot release data/lingual/releases/<id> from chosen model-per-kind assets

Only one llama-server at a time; the script never starts or stops servers (see the shell snippet in
the report).  --port selects the live server.
"""
from __future__ import annotations

import argparse
import collections
import glob
import json
import os
import random
import re
import sqlite3
import sys
import time
import urllib.request

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
for _p in (os.path.join(REPO, "lingual"), os.path.join(REPO, "eval"), os.path.join(REPO, "probes", "graph")):
    if _p not in sys.path:
        sys.path.insert(0, _p)
import gate as G  # noqa: E402
import store as ST  # noqa: E402
import anchors as AN  # noqa: E402

D = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
OUT_JSON = os.path.join(D, "LINGUAL-produce-pilot.json")
PILOT_ROOT = os.path.join(REPO, "data", "lingual", "pilot")
SAMPLE_PATH = os.path.join(PILOT_ROOT, "sample.json")
CLAIMS_DB = os.path.join(REPO, "data", "claims", "claims.db")
PROMPT_DIR = os.path.join(REPO, "lingual", "prompts")
SEED = 20261227

KIND_PROMPT = {
    "card.description": "card.description.md",
    "option.description": "option.description.md",
    "env_var": "env_var.md",
    "config_path": "config_path.md",
    "system_knob": "system_knob.md",
}
# sample plan (task brief)
PLAN = {"card.description": 30, "option.description": 40, "env_var": 20, "config_path": 20,
        "system_knob": 60}
PLAN_OPT_MAN = 28       # of the 40 options: 28 man anchors, 12 help anchors
# knob sources: (claims source_id, knob_kind, layer, volatility, count)  — layer/volatility per
# protocol 25 §2/§3.3: kconfig = compile-time built-in (L0, static); sysctl = kernel default (L0),
# sysctl overrides are the protocol's "slow" example; nix = NixOS module output (L2, static).
KNOB_PLAN = (
    ("kconfig-db", "kconfig", "L0", "static", 25),
    ("sysctl-db", "sysctl", "L0", "slow", 15),
    ("nix", "nix", "L2", "static", 20),
)
MODELS = {
    "2b": {"gguf": "Qwen3.5-2B-Q4_K_M.gguf", "model": "qwen3.5-2b-q4_k_m", "chat": "qwen",
           "port": 8095, "recipe": "llama-server -ngl 99 -c 8192 -t 4 -np 1 --no-warmup (2-R30)"},
    "4b": {"gguf": "Qwen3.5-4B-Q4_K_M.gguf", "model": "qwen3.5-4b-q4_k_m", "chat": "qwen",
           "port": 8096, "recipe": "llama-server -ngl 99 -c 8192 -t 4 -np 1 --no-warmup (2-R30)"},
    "ultra": {"gguf": None, "model": "qwen4-35b-a3b-iq2_s", "chat": "ultra", "port": 8092,
              "recipe": "start_ultra_recipe.sh (2-R42 §4.4, -c 32768, wired limit 13824)"},
}
# full-produce corpus counts for the extrapolation (task brief + measured card store)
CORPUS = {
    "card.description": {"n": 3539, "note": "eligible cards, available_words >= 400 (measured on the "
                                              "current 12,877-card store; 2-R42's 2,516 was the older "
                                              "9,503-card store)"},
    "option.description": {"n": 305000, "note": "106k baseline + 199k dev (task brief); the current "
                                                "card store carries 152,036 options in 12,877 cards"},
    "env_var": {"n": 10286, "note": "task brief (current card store: 5,121)"},
    "config_path": {"n": 5943, "note": "task brief (current card store: 3,250)"},
    "system_knob": {"n": 46000, "note": "task brief (nix 28k descriptions, kconfig 17.6k, sysctl 1.3k)"},
}
N_PREDICT = {"card.description": 2400, "option.description": 520, "env_var": 300,
             "config_path": 300, "system_knob": 340}
KIND_MIN = {"card.description": 40, "option.description": 6, "env_var": 6, "config_path": 5,
            "system_knob": 8}
KIND_TARGET = {"card.description": 400, "option.description": 14, "env_var": 20, "config_path": 15,
               "system_knob": 25}
KIND_MAX = {"card.description": 1000, "option.description": 40, "env_var": 50, "config_path": 50,
            "system_knob": 60}


def _now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def na(v):
    if v is None or v == "" or v == []:
        return "n/a"
    if isinstance(v, (list, tuple)):
        return ", ".join(str(x) for x in v)
    return str(v)


# --------------------------------------------------------------------------- prompts
def load_prompt(kind: str, fname: str | None = None) -> dict:
    txt = open(os.path.join(PROMPT_DIR, fname or KIND_PROMPT[kind])).read()
    pid = re.search(r"^prompt_id:\s*(\S+)", txt, re.M).group(1)
    system = re.search(r"## System\s*\n+\s*```[^\n]*\n(.*?)\n```", txt, re.S).group(1).strip()
    user = re.search(r"## User template\s*\n+\s*```[^\n]*\n(.*?)\n```", txt, re.S).group(1).strip()
    ver = re.search(r"^version:\s*(\S+)", txt, re.M).group(1)
    return {"prompt_id": pid, "version": ver, "system": system, "user": user,
            "file": os.path.join("lingual", "prompts", fname or KIND_PROMPT[kind])}


def fill_template(template: str, mapping: dict) -> str:
    """Replace {name} placeholders for word-like keys only (never JSON braces)."""
    def sub(m):
        k = m.group(1)
        if k in mapping:
            return str(mapping[k])
        return m.group(0)
    return re.sub(r"\{(\w+)\}", sub, template)


def prompt_mapping(item: dict) -> dict:
    kind = item["kind"]
    f = item["fields"]
    base = {"anchor": (item.get("anchor") or {}).get("quote", ""), "target": item.get("target"),
            "min": item.get("min"), "max": item.get("max")}
    if item.get("context_text"):
        base["context"] = item["context_text"]     # ctxplan-v1 fed context (P-*-v3 prompts, protocol 26 §4b)
    if kind == "card.description":
        base.update({"name": f.get("name"), "family": item.get("family"), "n_options": f.get("n_options"),
                     "available_words": f.get("available_words"),
                     "document": (item.get("document") or "")[:AN.WINDOW_CHARS]})
    elif kind == "option.description":
        base.update({"forms": na(f.get("forms")), "setting": na(f.get("setting")),
                     "arity": na(f.get("arity")), "value_kind": na(f.get("value_kind")),
                     "default": na(f.get("default"))})
    elif kind == "env_var":
        base.update({"name": na(f.get("name")), "kind": na(f.get("kind")), "values": na(f.get("values")),
                     "related_option": na(f.get("related_option"))})
    elif kind == "config_path":
        base.update({"path": na(f.get("path")), "role": na(f.get("role")),
                     "access": na(f.get("access")), "format": na(f.get("format"))})
    elif kind == "system_knob":
        base.update({"knob": na(f.get("knob")), "kind": na(f.get("knob_kind")),
                     "layer": na(f.get("layer")), "volatility": na(f.get("volatility")),
                     "evidence_tier": na(f.get("evidence_tier"))})
    return base


def build_prompt(item: dict, prompt: dict) -> tuple[str, str]:
    user = fill_template(prompt["user"], prompt_mapping(item))
    return prompt["system"], user


V3_PROMPT = {"card.description": "card.description.v3.md", "option.description": "option.description.v3.md",
             "env_var": "env_var.v3.md", "config_path": "config_path.v3.md", "system_knob": "system_knob.v3.md"}


def prepare_plan(item: dict, con=None) -> dict:
    """ctxplan-v1 context for a produce item (protocol 26 §4b): sets item['context_text'].

    The plan is built from the card record (or the knob's T7 fields) + the item's main text; the
    fed blocks are assembled for the prompt and the evidence text becomes the gate anchor.
    """
    import context as CX
    kind = item["kind"]
    f = item["fields"]
    snap, prog = item.get("snapshot"), item.get("program")
    main_text = ((item.get("anchor") or {}).get("quote") or "")
    if kind == "card.description":
        card = json.load(open(os.path.join("data", "cards", snap, prog, "card.json")))
        src = {"card": card, "snap": snap, "program": prog, "family": item.get("family"),
               "document": item.get("document") or ""}
    elif kind == "option.description":
        card = json.load(open(os.path.join("data", "cards", snap, prog, "card.json")))
        forms = set((f.get("forms") or []) if isinstance(f.get("forms"), list) else [])
        opt = next((o for o in (card.get("options", {}).get("value") or [])
                    if forms & {x.get("form") for x in (o.get("forms") or [])}), None)
        if opt is None:
            raise ValueError(f"option record not found for {item['item_id']}")
        src = {"card": card, "snap": snap, "program": prog, "family": item.get("family"), "record": opt,
               "main_text": main_text, "anchor_kind": (item.get("anchor") or {}).get("kind")}
    elif kind in ("env_var", "config_path"):
        card = json.load(open(os.path.join("data", "cards", snap, prog, "card.json")))
        key = "name" if kind == "env_var" else "path"
        target = (item["subject"].get("id") or "").split(":", 1)[1]
        coll = ((card.get("env_vars") if kind == "env_var" else card.get("config_files")) or {}).get("value") or []
        rec = next((r for r in coll if r.get(key) == target), None)
        if rec is None:
            raise ValueError(f"{kind} record not found for {item['item_id']}")
        src = {"card": card, "snap": snap, "program": prog, "family": item.get("family"), "record": rec,
               "main_text": main_text}
    else:
        src = {"fields": f, "main_text": main_text, "snap": None}
    plan = CX.build(kind, src, con if con is not None else CX.connect())
    item["context_text"] = CX.assemble_for_produce(plan)
    item["context_plan"] = plan
    return plan


def build_chat(system: str, user: str, chat: str) -> str:
    if chat == "qwen":      # 2-R30 / 2-R36 convention for Qwen3.5-2B/4B: ChatML + no-think prefix
        return ("<|im_start|>system\n" + system + "<|im_end|>\n<|im_start|>user\n" + user +
                "<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n")
    return ("<|im_start|>system\n" + system + "<|im_end|>\n<|im_start|>user\n" + user +
            "<|im_end|>\n<|im_start|>assistant\n\n\n")


def schema_for(kind: str) -> dict:
    if kind == "card.description":
        return {"type": "object", "additionalProperties": False, "required": ["text"],
                "properties": {"text": {"type": "string"}}}
    if kind == "option.description":
        return {"type": "object", "additionalProperties": False, "required": ["text", "claims"],
                "properties": {
                    "text": {"type": "string"},
                    "claims": {"type": "array", "maxItems": 5, "items": {
                        "type": "object", "additionalProperties": False,
                        "required": ["sentence", "quote"],
                        "properties": {"sentence": {"type": "string", "maxLength": 300},
                                       "quote": {"type": "string", "maxLength": 300}}}}}}
    if kind == "env_var":
        return {"type": "object", "additionalProperties": False, "required": ["text"],
                "properties": {"text": {"type": "string"}, "default": {"type": "string"},
                               "precedence": {"type": "string"}}}
    if kind == "config_path":
        return {"type": "object", "additionalProperties": False, "required": ["text"],
                "properties": {"text": {"type": "string"}, "format": {"type": "string"}}}
    if kind == "system_knob":
        return {"type": "object", "additionalProperties": False,
                "required": ["text", "layer", "volatility"],
                "properties": {"text": {"type": "string"},
                               "layer": {"type": "string", "enum": ["L0", "L1", "L2", "L3", "L4", "L5",
                                                                    "L6", "L7"]},
                               "volatility": {"type": "string", "enum": ["static", "slow", "dynamic",
                                                                         "volatile"]}}}
    raise KeyError(kind)


# --------------------------------------------------------------------------- sample selection
def _subj(kind, sid, program, host):
    t = {"option.description": "option", "card.description": "program", "env_var": "env",
         "config_path": "config", "system_knob": "knob"}[kind]
    return {"type": t, "id": sid, "program": program, "host": host}


def _round_robin(pools: dict, n: int, used: set) -> list:
    """Take n items round-robin across families (keys of pools), deterministic order."""
    fams = sorted(pools)
    out = []
    i = 0
    while len(out) < n:
        progressed = False
        for fam in fams:
            while pools[fam] and pools[fam][0]["item_id"] in used:
                pools[fam].pop(0)
            if pools[fam] and len(out) < n:
                it = pools[fam].pop(0)
                used.add(it["item_id"])
                out.append(it)
                progressed = True
        i += 1
        if not progressed:
            break
    return out


def _knob_sample(rng, con) -> list:
    out = []
    for source, domain, layer, vol, want in KNOB_PLAN:
        subj = [r["subject"] for r in con.execute(
            "select distinct subject from claims where source_id = ? and predicate = 'has_description' "
            "and subject like 'knob:%' order by subject", (source,))]
        pick = rng.sample(subj, min(want * 2, len(subj)))
        got = 0
        for s in pick:
            if got >= want:
                break
            rows = con.execute(
                "select * from claims where source_id = ? and subject = ? and predicate in "
                "('has_description','has_type','has_default','has_summary') order by predicate",
                (source, s)).fetchall()
            vals = {}
            for r in rows:
                vals.setdefault(r["predicate"], []).append(ST_claim_value(con, r))
            desc = (vals.get("has_description") or [""])[0]
            if not isinstance(desc, str) or len(desc.strip().split()) < 4:
                continue
            anchor_text = desc.strip()
            for k in ("has_type", "has_default", "has_summary"):
                v = (vals.get(k) or [None])[0]
                if isinstance(v, (str, int, float, bool)) and v not in (None, ""):
                    anchor_text += "\n" + f"{k[4:]}: {v}"
            knob = s[len("knob:"):]
            sid = s
            out.append({
                "item_id": f"knob:{source}:{knob}", "kind": "system_knob",
                "subject": _subj("system_knob", sid, None, domain),
                "snapshot": None, "family": domain, "host": domain,
                "fields": {"knob": knob, "knob_kind": domain, "layer": layer, "volatility": vol,
                           "evidence_tier": "T7", "type": (vals.get("has_type") or [None])[0],
                           "default": (vals.get("has_default") or [None])[0], "enumerator": None},
                "anchor": {"kind": "t7-record", "file": f"claims/{source}", "quote": anchor_text},
                "evidence": [{"kind": "t7-record", "file": f"claims/{source}", "quote": anchor_text[:300]}],
                "min": KIND_MIN["system_knob"], "target": KIND_TARGET["system_knob"],
                "max": KIND_MAX["system_knob"],
            })
            got += 1
    return out


def ST_claim_value(con, row):
    fn = row["file"]
    p = fn if os.path.isabs(fn) else os.path.join(REPO, fn)
    with open(p, "rb") as f:
        f.seek(row["offset"])
        return json.loads(f.read(row["length"]))["value"]


def cmd_select(args):
    rng = random.Random(SEED)
    snaps = AN.snapshots()
    paths = sorted(glob.glob(os.path.join(AN.CARD_ROOT, "*", "*", "card.json")))
    rng.shuffle(paths)
    card_pool = collections.defaultdict(list)
    man_pool = collections.defaultdict(list)
    help_pool = collections.defaultdict(list)
    env_pool = collections.defaultdict(list)
    cfg_pool = collections.defaultdict(list)
    fams_all = sorted({k.split("-")[0] for k in snaps})
    CAP = {"card": 6, "man": 5, "help": 5, "env": 4, "cfg": 4}
    t0 = time.time()
    for n_seen, p in enumerate(paths, 1):
        if all(len(card_pool[f]) >= CAP["card"] and len(man_pool[f]) >= CAP["man"]
               and len(help_pool[f]) >= CAP["help"] and len(env_pool[f]) >= CAP["env"]
               and len(cfg_pool[f]) >= CAP["cfg"] for f in fams_all):
            break
        snap = p.split(os.sep)[-3]
        if snap.startswith("_"):
            continue
        fam = snap.split("-")[0]
        try:
            c = json.load(open(p))
        except Exception:
            continue
        prog = (c.get("program", {}).get("value", {}) or {}).get("name") or os.path.basename(os.path.dirname(p))
        dv = (c.get("description") or {}).get("value") or {}
        aw = dv.get("available_words") or 0
        if aw >= 400 and len(card_pool[fam]) < CAP["card"]:
            card_pool[fam].append({"p": p, "snap": snap, "prog": prog, "aw": aw})
        # options: up to CAP per family per anchor kind; pool-full check happens BEFORE the anchor read
        opts = (c.get("options") or {}).get("value") or []
        if opts:
            idxs = list(range(len(opts)))
            rng.shuffle(idxs)
            nm = nh = 0
            for i in idxs:
                o = opts[i]
                if nm >= 2 and nh >= 2:
                    break
                srcs = (o.get("provenance") or {}).get("sources") or []
                kinds = {s.get("kind") for s in srcs}
                has_man = "man" in kinds
                has_help = "help" in kinds or "help-text" in kinds
                if not (has_man or has_help):
                    continue
                if has_man and (nm >= 2 or len(man_pool[fam]) >= CAP["man"]):
                    if not (has_help and nh < 2 and len(help_pool[fam]) < CAP["help"]):
                        continue
                if (not has_man) and (nh >= 2 or len(help_pool[fam]) >= CAP["help"]):
                    continue
                form = (o["forms"][0]["form"] if o.get("forms") else None)
                if not form:
                    continue
                if not (o.get("description") or "").strip():
                    continue
                a = AN.option_anchor(c, snap, form)
                if not a or not a.get("quote") or len(a["quote"]) < 40:
                    continue
                kind = a.get("kind")
                if kind not in ("man", "help"):
                    continue
                if kind == "man" and (nm >= 2 or len(man_pool[fam]) >= CAP["man"]):
                    continue
                if kind == "help" and (nh >= 2 or len(help_pool[fam]) >= CAP["help"]):
                    continue
                val = o.get("value") if isinstance(o.get("value"), dict) else {}
                f = {"forms": [x["form"] for x in (o.get("forms") or [])], "setting": o.get("setting"),
                     "arity": o.get("arity"), "value_kind": val.get("kind"),
                     "value_name": val.get("name"), "enum_values": val.get("enum_values"),
                     "label": o.get("label"), "default": val.get("default")}
                item = {
                    "item_id": f"opt:{snap}:{prog}:{form}", "kind": "option.description",
                    "subject": _subj("option.description", o.get("id") or f"opt:{prog}:{form}", prog, snap),
                    "snapshot": snap, "family": fam, "host": snap, "program": prog,
                    "fields": f,
                    "anchor": {k: a.get(k) for k in ("kind", "file", "span", "sha256", "quote")},
                    "evidence": [{"kind": a.get("kind"), "file": a.get("file"), "span": a.get("span"),
                                  "sha256": a.get("sha256"), "quote": (a.get("quote") or "")[:300]}],
                    "min": KIND_MIN["option.description"], "target": KIND_TARGET["option.description"],
                    "max": KIND_MAX["option.description"],
                }
                if kind == "man":
                    if len(man_pool[fam]) < 8:
                        man_pool[fam].append(item)
                    nm += 1
                else:
                    if len(help_pool[fam]) < 8:
                        help_pool[fam].append(item)
                    nh += 1
        # env / config
        for coll, pool, want, capkey in (((c.get("env_vars") or {}).get("value") or [], env_pool, 2, "env"),
                                         ((c.get("config_files") or {}).get("value") or [], cfg_pool, 2, "cfg")):
            if len(pool[fam]) >= CAP[capkey]:
                continue
            got = 0
            for rec in coll:
                if got >= want or len(pool[fam]) >= CAP[capkey]:
                    break
                a = AN.field_anchor(rec, snap)
                if not a or not a.get("quote") or len(a["quote"].strip()) < 20:
                    continue
                if pool is env_pool:
                    sid = f"env:{rec.get('name')}"
                    kind = "env_var"
                    f = {"name": rec.get("name"), "kind": rec.get("kind"), "default": rec.get("default"),
                         "values": rec.get("values"), "related_option": rec.get("related_option")}
                    iid = f"env:{snap}:{prog}:{rec.get('name')}"
                else:
                    sid = f"cfg:{rec.get('path')}"
                    kind = "config_path"
                    f = {"path": rec.get("path"), "role": rec.get("role"), "access": rec.get("access"),
                         "format": rec.get("format")}
                    iid = f"cfg:{snap}:{prog}:{rec.get('path')}"
                item = {
                    "item_id": iid, "kind": kind,
                    "subject": _subj(kind, sid, prog, snap),
                    "snapshot": snap, "family": fam, "host": snap, "program": prog,
                    "fields": f,
                    "anchor": {k: a.get(k) for k in ("kind", "file", "span", "sha256", "quote")},
                    "evidence": [{"kind": a.get("kind"), "file": a.get("file"), "span": a.get("span"),
                                  "sha256": a.get("sha256"), "quote": (a.get("quote") or "")[:300]}],
                    "min": KIND_MIN[kind], "target": KIND_TARGET[kind], "max": KIND_MAX[kind],
                }
                if len(pool[fam]) < CAP[capkey]:
                    pool[fam].append(item)
                got += 1

    used = set()
    sample = []
    # cards: valid document window required
    n_cards = 0
    card_pools = card_pool
    for fam in card_pools:
        rng.shuffle(card_pools[fam])
    while n_cards < PLAN["card.description"]:
        got_one = False
        for fam in sorted(card_pools):
            while card_pools[fam]:
                cand = card_pools[fam].pop(0)
                if cand["p"] in used:
                    continue
                c = json.load(open(cand["p"]))
                w = AN.doc_window_text(c, cand["snap"], cand["prog"])
                q = w.get("quote") or ""
                if len(q) < 2000 or len(q.split()) < 400:
                    continue
                aw = cand["aw"]
                n_options = len((c.get("options") or {}).get("value") or [])
                target = min(max(int(round(aw / 100.0)) * 100, 400), 1000)
                sample.append({
                    "item_id": f"card:{cand['snap']}:{cand['prog']}", "kind": "card.description",
                    "subject": _subj("card.description", f"prog:{cand['prog']}", cand["prog"], cand["snap"]),
                    "snapshot": cand["snap"], "family": fam, "host": cand["snap"],
                    "program": cand["prog"],
                    "fields": {"name": cand["prog"], "family": fam, "n_options": n_options,
                               "available_words": aw},
                    "anchor": {"kind": "document-window", "file": w.get("file"), "how": w.get("how"),
                               "quote": q[:400], "chars": len(q), "chars_full": w.get("chars_full")},
                    "document": q,
                    "evidence": [{"kind": "document-window", "file": w.get("file"), "quote": q[:300]}],
                    "min": 400, "target": target, "max": 1000,
                })
                used.add(cand["p"])
                n_cards += 1
                got_one = True
                break
            if n_cards >= PLAN["card.description"]:
                break
        if not got_one:
            break
    assert n_cards == PLAN["card.description"], f"cards {n_cards}"
    # options: man / help split
    opts = _round_robin(man_pool, PLAN_OPT_MAN, used)
    opts += _round_robin(help_pool, PLAN["option.description"] - PLAN_OPT_MAN, used)
    assert len(opts) == PLAN["option.description"], f"options {len(opts)}"
    sample += opts
    envs = _round_robin(env_pool, PLAN["env_var"], used)
    cfgs = _round_robin(cfg_pool, PLAN["config_path"], used)
    assert len(envs) == PLAN["env_var"], f"env {len(envs)}"
    assert len(cfgs) == PLAN["config_path"], f"cfg {len(cfgs)}"
    sample += envs + cfgs
    # knobs
    con = sqlite3.connect(CLAIMS_DB)
    con.row_factory = sqlite3.Row
    knobs = _knob_sample(rng, con)
    con.close()
    assert len(knobs) == PLAN["system_knob"], f"knobs {len(knobs)}"
    sample += knobs

    # ultra subset: 3 cards, 3 options (2 man / 1 help), 1 env, 1 cfg, 2 knobs (1 kconfig / 1 nix)
    def take(kind, n, sub=None):
        out = []
        for it in sample:
            if it["kind"] != kind:
                continue
            if sub and not sub(it):
                continue
            out.append(it["item_id"])
            if len(out) >= n:
                break
        return out
    ultra_ids = (take("card.description", 3)
                 + take("option.description", 2, lambda x: x["anchor"]["kind"] == "man")
                 + take("option.description", 1, lambda x: x["anchor"]["kind"] == "help")
                 + take("env_var", 1) + take("config_path", 1)
                 + take("system_knob", 1, lambda x: x["fields"]["knob_kind"] == "kconfig")
                 + take("system_knob", 1, lambda x: x["fields"]["knob_kind"] == "nix"))
    for it in sample:
        if it["item_id"] in ultra_ids:
            it["ultra"] = True

    os.makedirs(PILOT_ROOT, exist_ok=True)
    meta = {
        "schema": "lingual-produce-pilot-sample-v1", "round": "2-R68", "seed": SEED,
        "created": _now(), "snapshots": snaps,
        "counts": dict(collections.Counter(x["kind"] for x in sample)),
        "by_family": dict(collections.Counter(x["family"] for x in sample)),
        "options_by_anchor_kind": dict(collections.Counter(x["anchor"]["kind"] for x in sample
                                                           if x["kind"] == "option.description")),
        "knobs_by_source": dict(collections.Counter(x["fields"]["knob_kind"] for x in sample
                                                    if x["kind"] == "system_knob")),
        "knob_layer_volatility": {k: {"layer": l, "volatility": v} for k, _d, l, v, _n in KNOB_PLAN},
        "ultra_ids": ultra_ids,
    }
    json.dump({"meta": meta, "items": sample}, open(SAMPLE_PATH, "w"), indent=1)
    print(json.dumps(meta, indent=1))
    print("wrote", SAMPLE_PATH, "secs", round(time.time() - t0, 1))
    return meta


def load_sample() -> list:
    return json.load(open(SAMPLE_PATH))["items"]


# --------------------------------------------------------------------------- model call
def llm(prompt: str, n_predict: int, schema: dict, port: int, timeout: int = 900) -> tuple[str, dict]:
    body = {"prompt": prompt, "n_predict": n_predict, "temperature": 0, "top_k": 1, "seed": 42,
            "cache_prompt": False, "stop": ["<|im_end|>"], "json_schema": schema}
    req = urllib.request.Request(f"http://127.0.0.1:{port}/completion", data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"})
    t0 = time.perf_counter()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        d = json.load(r)
    wall = round(time.perf_counter() - t0, 2)
    tim = d.get("timings") or {}
    return d.get("content", ""), {
        "wall_s": wall, "n_prompt": d.get("tokens_evaluated"), "n_out": d.get("tokens_predicted"),
        "prompt_per_s": round(tim.get("prompt_per_second", 0), 1) if tim else None,
        "pred_per_s": round(tim.get("predicted_per_second", 0), 1) if tim else None,
        "stop_type": d.get("stop_type"),
    }


def parse_json(text: str):
    t = (text or "").strip()
    dec = json.JSONDecoder()
    i = t.find("{")
    while i >= 0:
        try:
            d, _ = dec.raw_decode(t[i:])
            if isinstance(d, dict) and isinstance(d.get("text"), str):
                return d
        except Exception:
            pass
        i = t.find("{", i + 1)
    return None


def claims_check(claims, text, anchor):
    if not isinstance(claims, list):
        return {"n": 0, "valid": 0, "quote_in_anchor": 0, "sentence_in_text": 0}
    def norm(s):
        return re.sub(r"\s+", " ", (s or "").lower()).strip()
    a, tx = norm(anchor), norm(text)
    valid = qok = sok = 0
    for c in claims:
        if not isinstance(c, dict):
            continue
        q, s = c.get("quote"), c.get("sentence")
        if not isinstance(q, str) or not isinstance(s, str):
            continue
        valid += 1
        if norm(q) and norm(q) in a:
            qok += 1
        if norm(s) and norm(s) in tx:
            sok += 1
    return {"n": len(claims), "valid": valid, "quote_in_anchor": qok, "sentence_in_text": sok}


def record_id_for(item: dict) -> str:
    snap = item.get("snapshot") or "t7"
    sid = item["subject"]["id"]
    return f"ling:{snap}/{sid}/{item['kind']}/r1"


def mkdir_model(model: str) -> str:
    d = os.path.join(PILOT_ROOT, model)
    os.makedirs(d, exist_ok=True)
    return d


def load_done(model: str) -> set:
    p = os.path.join(PILOT_ROOT, model, "records.jsonl")
    out = set()
    if os.path.exists(p):
        for l in open(p):
            try:
                out.add(json.loads(l)["record_id"])
            except Exception:
                pass
    return out


def produce_one(item: dict, model: str, port: int, floors: dict, prompts: dict) -> tuple[dict, dict]:
    kind = item["kind"]
    pr = prompts[kind]
    system, user = build_prompt(item, pr)
    chat = build_chat(system, user, MODELS[model]["chat"])
    out, tim = llm(chat, N_PREDICT[kind], schema_for(kind), port=port)
    d = parse_json(out)
    log = {"timing": tim, "attempts": 1, "parsed": bool(d), "prompt_chars": len(chat),
           "prompt_id": pr["prompt_id"], "prompt_version": pr["version"]}
    if d:
        text = d["text"].strip()
        claims = d.get("claims") if kind == "option.description" else None
        model_fields = {k: v for k, v in d.items() if k not in ("text", "claims")}
    else:
        text = ""
        claims = None
        model_fields = {}
    anchor_text = item.get("document") if kind == "card.description" else item["anchor"]["quote"]
    if item.get("context_plan") is not None:      # ctxplan-v1 feed (protocol 26 §4d): gate on the fed blocks
        import context as CX
        anchor_text = CX.evidence_for_produce(item["context_plan"])
    rec = {
        "record_id": record_id_for(item),
        "kind": kind,
        "subject": item["subject"],
        "snapshot": item.get("snapshot"),
        "text": text,
        "lang": "en",
        "anchor": {k: item["anchor"].get(k) for k in ("kind", "file", "span", "sha256", "how", "chars",
                                                      "chars_full") if item["anchor"].get(k) is not None},
        "evidence": item.get("evidence"),
        "fields": item["fields"],
        "producer": {"method": "synth", "model": MODELS[model]["model"], "recipe": MODELS[model]["recipe"],
                     "prompt_id": pr["prompt_id"], "params": {"temperature": 0, "top_k": 1, "seed": 42},
                     "n_predict": N_PREDICT[kind], "latency_s": tim["wall_s"],
                     "tokens": {"prompt": tim["n_prompt"], "out": tim["n_out"]},
                     "prompt_per_s": tim["prompt_per_s"], "pred_per_s": tim["pred_per_s"],
                     "parsed": bool(d), "raw_output_head": (out or "")[:200]},
        "family": item.get("family"),
    }
    rec["anchor"]["quote"] = (item["anchor"]["quote"] or "")[:400]
    if item.get("context_plan") is not None:
        import context as CX
        rec["context"] = CX.context_record(item["context_plan"])
    if kind == "card.description":
        rec["document"] = item["document"][:AN.WINDOW_CHARS]
    if kind == "option.description":
        rec["claims"] = claims if isinstance(claims, list) else []
        rec["claims_check"] = claims_check(rec["claims"], text, anchor_text)
    log["model_fields"] = model_fields
    # model-echo agreement (env default/precedence, cfg format, knob layer/volatility)
    if kind == "system_knob":
        log["layer_agree"] = (str(model_fields.get("layer", "")).upper() == str(item["fields"].get("layer") or "").upper())
        log["volatility_agree"] = (str(model_fields.get("volatility", "")).lower()
                                   == str(item["fields"].get("volatility") or "").lower())
    return rec, log


def cmd_produce(args):
    floors = G.load_floors()
    items = load_sample()
    model = args.model
    if model == "ultra":
        items = [x for x in items if x.get("ultra")]
    if args.kinds:
        want = set(args.kinds.split(","))
        items = [x for x in items if x["kind"] in want]
    if args.limit:
        items = items[:args.limit]
    prompts = {k: (load_prompt(k, V3_PROMPT[k]) if getattr(args, "feed", "flat") == "plan" else load_prompt(k))
               for k in KIND_PROMPT}
    done = load_done(model)
    todo = [x for x in items if record_id_for(x) not in done]
    d = mkdir_model(model)
    out_p = os.path.join(d, "records.jsonl")
    log_p = os.path.join(d, "run_log.jsonl")
    port = args.port or MODELS[model]["port"]
    print(f"{model}: sample {len(items)} todo {len(todo)} port {port} feed {getattr(args, 'feed', 'flat')}", flush=True)
    t0 = time.time()
    n = 0
    for i, item in enumerate(todo, 1):
        try:
            if getattr(args, "feed", "flat") == "plan":
                prepare_plan(item)
            rec, log = produce_one(item, model, port, floors, prompts)
        except Exception as e:
            print("ERR", item["item_id"], repr(e)[:200], flush=True)
            with open(log_p, "a") as f:
                f.write(json.dumps({"item_id": item["item_id"], "error": repr(e)[:300]}) + "\n")
            continue
        # gate: v1 (normative) + v1.1
        at = None
        if item.get("context_plan") is not None:
            import context as CX
            at = CX.evidence_for_produce(item["context_plan"])
        res1 = G.gate_record(rec, floors=floors, variant="ling-gate-v1", anchor_text=at)
        res11 = G.gate_record(rec, floors=floors, variant="ling-gate-v1.1", anchor_text=at)
        rec["gate"] = res1["gate"]
        rec["metrics"] = res1["metrics"]
        rec["aspects"] = res1["aspects"]
        rec["floor"] = res1["floor"]
        rec["text_sha256"] = G.text_hash(rec["text"])
        rec["gate_v11"] = {"pass": res11["gate"]["pass"], "status": res11["gate"]["status"],
                           "failures": res11["gate"]["failures"]}
        rec["pilot"] = {"model": model, "timing": log["timing"], "parsed": log["parsed"],
                        "model_fields": log["model_fields"],
                        "layer_agree": log.get("layer_agree"),
                        "volatility_agree": log.get("volatility_agree"),
                        "prompt_chars": log["prompt_chars"], "attempts": 1,
                        "item_id": item["item_id"], "model_field_echo": True}
        with open(out_p, "a") as f:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
        with open(log_p, "a") as f:
            f.write(json.dumps({"item_id": item["item_id"], "record_id": rec["record_id"],
                                "kind": rec["kind"], "pass_v1": res1["gate"]["pass"],
                                "pass_v11": res11["gate"]["pass"], "timing": log["timing"],
                                "failures": res1["gate"]["failures"],
                                "failures_v11": res11["gate"]["failures"]}) + "\n")
        n += 1
        print(f"{i}/{len(todo)} {rec['kind']:<18} {item['item_id'][:52]:<52} v1={int(res1['gate']['pass'])} "
              f"v11={int(res11['gate']['pass'])} w={res1['metrics']['words']} "
              f"sup={res1['metrics']['mean_sentence_support']} inv={len(res1['metrics']['invented_terms'])} "
              f"s={log['timing']['wall_s']} parsed={int(log['parsed'])} {';'.join(res1['gate']['failures'])[:70]}",
              flush=True)
    wall = round(time.time() - t0, 1)
    print(json.dumps({"model": model, "produced": n, "todo": len(todo), "wall_s": wall}, indent=1), flush=True)


# --------------------------------------------------------------------------- report
def _pct(a, b):
    return round(100.0 * a / b, 1) if b else None


def _med(xs):
    xs = sorted(x for x in xs if x is not None)
    if not xs:
        return None
    return xs[len(xs) // 2]


def _p(xs, q):
    xs = sorted(x for x in xs if x is not None)
    if not xs:
        return None
    return xs[min(len(xs) - 1, int(len(xs) * q))]


def summarise_model(model: str, sample_by_id: dict) -> dict:
    p = os.path.join(PILOT_ROOT, model, "records.jsonl")
    if not os.path.exists(p):
        return {}
    rows = [json.loads(l) for l in open(p) if l.strip()]
    floors = G.load_floors()
    # G-L5 peer index over the model's own candidate set
    idx = G.DuplicateIndex()
    for r in rows:
        idx.add(r["record_id"], r.get("text"))
    by_kind = collections.defaultdict(list)
    for r in rows:
        by_kind[r["kind"]].append(r)
    out = {"model": MODELS[model]["model"], "n": len(rows), "by_kind": {}}
    all_stats = []
    all_t = []
    for kind in PLAN:
        recs = by_kind.get(kind) or []
        if not recs:
            continue
        passes = passes11 = below = rejected = 0
        by_rule = collections.Counter()
        fail_lines = collections.Counter()
        asp_missing = collections.Counter()
        words, sups, inv_terms, inv_recs = [], [], 0, 0
        times, p_tok, o_tok, pred_s = [], [], [], []
        parsed = 0
        claims_n = claims_q = claims_s = 0
        echo_total = echo_agree = 0
        parsed_text_ok = 0
        only_gl2 = waive_gl2 = 0
        l6_types = collections.Counter()
        examples = collections.defaultdict(list)
        for r in recs:
            res = G.gate_record(r, floors=floors, peers=idx, variant="ling-gate-v1")
            res11 = G.gate_record(r, floors=floors, peers=idx, variant="ling-gate-v1.1")
            g = res["gate"]
            g11 = res11["gate"]
            rules11 = {f.split()[0] for f in g11["failures"]}
            only_gl2 += int(rules11 == {"G-L2"})
            waive_gl2 += int(not (rules11 - {"G-L2"}))
            for f in g11["failures"]:
                if f.startswith("G-L6"):
                    l6_types[f[5:].split("'")[0].strip()[:30]] += 1
            passes += int(g["pass"])
            passes11 += int(g11["pass"])
            below += int(g["status"] == "below_floor")
            rejected += int(g["status"] == "rejected")
            seen = set()
            for f in g["failures"]:
                rn = f.split()[0]
                fail_lines[rn] += 1
                seen.add(rn)
                if len(examples[rn]) < 4:
                    examples[rn].append({"record_id": r["record_id"], "item_id": (r.get("pilot") or {}).get("item_id"),
                                         "failure": f, "text": (r.get("text") or "")[:240],
                                         "words": res["metrics"]["words"],
                                         "support": res["metrics"]["mean_sentence_support"]})
            for rn in seen:
                by_rule[rn] += 1
            for m in g["rules"]["G-L4"]["missing"]:
                asp_missing[m] += 1
            words.append(res["metrics"]["words"])
            sups.append(res["metrics"]["mean_sentence_support"])
            inv = res["metrics"]["invented_terms"]
            inv_terms += len(inv)
            inv_recs += int(bool(inv))
            t = (r.get("pilot") or {}).get("timing") or {}
            times.append(t.get("wall_s"))
            p_tok.append(t.get("n_prompt"))
            o_tok.append(t.get("n_out"))
            pred_s.append(t.get("pred_per_s"))
            parsed += int(bool((r.get("pilot") or {}).get("parsed")))
            if kind == "option.description":
                cc = r.get("claims_check") or {}
                claims_n += cc.get("n", 0)
                claims_q += cc.get("quote_in_anchor", 0)
                claims_s += cc.get("sentence_in_text", 0)
            if kind == "system_knob":
                pl = r.get("pilot") or {}
                if pl.get("layer_agree") is not None:
                    echo_total += 2
                    echo_agree += int(bool(pl.get("layer_agree"))) + int(bool(pl.get("volatility_agree")))
            parsed_text_ok += int(bool((r.get("text") or "").strip()))
        n = len(recs)
        mean_s = round(sum(x for x in times if x is not None) / max(1, len([x for x in times if x is not None])), 2)
        corpus = CORPUS[kind]["n"]
        st = {
            "n": n, "pass_v1": passes, "pass_v1_pct": _pct(passes, n),
            "pass_v11": passes11, "pass_v11_pct": _pct(passes11, n),
            "below_floor": below, "rejected": rejected,
            "fail_by_rule_records": {rn: by_rule.get(rn, 0) for rn in ("G-L1", "G-L2", "G-L3", "G-L4", "G-L5", "G-L6", "G-L7")},
            "fail_by_rule_lines": {rn: fail_lines.get(rn, 0) for rn in ("G-L1", "G-L2", "G-L3", "G-L4", "G-L5", "G-L6", "G-L7")},
            "aspect_missing": dict(asp_missing.most_common(12)),
            "words_median": _med(words), "words_mean": round(sum(words) / n, 1) if n else None,
            "support_median": _med(sups), "support_mean": round(sum(sups) / n, 3) if n else None,
            "invented_records": inv_recs, "invented_terms": inv_terms,
            "parsed": parsed, "nonempty_text": parsed_text_ok,
            "only_gl2_failures_v11": only_gl2, "pass_if_gl2_waived_v11": waive_gl2,
            "gl6_failure_types_v11": dict(l6_types),
            "timing": {"mean_s": mean_s, "median_s": _med(times), "p90_s": _p(times, 0.9),
                       "min_s": min([x for x in times if x is not None] or [None]),
                       "max_s": max([x for x in times if x is not None] or [None]),
                       "total_s": round(sum(x for x in times if x is not None), 1),
                       "prompt_tokens_mean": round(sum(x for x in p_tok if x) / max(1, len([x for x in p_tok if x])), 0),
                       "out_tokens_mean": round(sum(x for x in o_tok if x) / max(1, len([x for x in o_tok if x])), 0),
                       "pred_per_s_median": _med(pred_s)},
            "extrapolation": {"corpus_n": corpus, "hours_mean_s": round(corpus * mean_s / 3600.0, 1),
                              "hours_median_s": round(corpus * (_med(times) or 0) / 3600.0, 1),
                              "corpus_note": CORPUS[kind]["note"]},
            "examples": dict(examples),
        }
        if kind == "option.description":
            st["claims"] = {"total_sentences": claims_n, "quote_in_anchor": claims_q, "sentence_in_text": claims_s,
                            "quote_in_anchor_pct": _pct(claims_q, claims_n),
                            "sentence_in_text_pct": _pct(claims_s, claims_n)}
        if kind == "system_knob":
            st["knob_layer_volatility_echo_agreement_pct"] = _pct(echo_agree, echo_total)
        out["by_kind"][kind] = st
    out["overall"] = {
        "n": sum(v["n"] for v in out["by_kind"].values()),
        "pass_v1": sum(v["pass_v1"] for v in out["by_kind"].values()),
        "pass_v11": sum(v["pass_v11"] for v in out["by_kind"].values()),
        "pass_v1_pct": _pct(sum(v["pass_v1"] for v in out["by_kind"].values()),
                            sum(v["n"] for v in out["by_kind"].values())),
        "pass_v11_pct": _pct(sum(v["pass_v11"] for v in out["by_kind"].values()),
                             sum(v["n"] for v in out["by_kind"].values())),
    }
    return out


def cmd_report(args):
    sample = json.load(open(SAMPLE_PATH))
    meta = sample["meta"]
    items_by_id = {x["item_id"]: x for x in sample["items"]}
    floors = G.load_floors()
    out = {
        "meta": {
            "schema": "LINGUAL-produce-pilot-v1", "round": "2-R68", "generated": _now(),
            "gate_versions": list(G.GATE_VERSIONS), "recommended_release_variant": "ling-gate-v1.1",
            "seed": SEED, "script": "probes/lingual/produce_pilot.py",
            "code": ["lingual/gate.py", "lingual/store.py", "lingual/anchors.py", "lingual/prompts/*.md",
                     "probes/lingual/produce_pilot.py"],
            "models": {k: {"model": v["model"], "recipe": v["recipe"], "chat": v["chat"]} for k, v in MODELS.items()},
            "sample": meta,
            "produce": "one greedy attempt per record (temperature 0, top_k 1, seed 42), no regeneration; "
                       "JSON-schema constrained reply; prompt = P-*-v1 system + filled user template",
            "gate_note": "ling-gate-v1 (G-L1..G-L7) and ling-gate-v1.1 (stemmed support for anchors < 200 "
                         "words + adverb-tolerant action verb) measured on every record; G-L5 peers = the "
                         "model's own 170-record candidate set",
        },
        "corpus": CORPUS,
        "models": {},
    }
    for m in MODELS:
        s = summarise_model(m, items_by_id)
        if s:
            out["models"][m] = s
    # per-model run wall from run_log
    for m in MODELS:
        lp = os.path.join(PILOT_ROOT, m, "run_log.jsonl")
        if os.path.exists(lp):
            rows = [json.loads(l) for l in open(lp) if l.strip()]
            errs = [r for r in rows if r.get("error")]
            out["models"].setdefault(m, {})["run_log"] = {"rows": len(rows), "errors": len(errs)}
    # sample anchor diagnostics
    diag = {}
    for kind in PLAN:
        its = [x for x in sample["items"] if x["kind"] == kind]
        aw = [len(((x.get("document") if kind == "card.description" else x["anchor"]["quote"]) or "").split())
              for x in its]
        diag[kind] = {"n": len(its), "anchor_words_median": _med(aw), "anchor_words_p10": _p(aw, 0.1),
                      "anchor_words_p90": _p(aw, 0.9),
                      "anchor_kinds": dict(collections.Counter(x["anchor"].get("kind") for x in its)),
                      "families": dict(collections.Counter(x["family"] for x in its))}
    out["sample_diagnostics"] = diag

    # counterfactual A: card.description above the 1000-word cap -> cut at a sentence boundary
    # (protocol 26 §3.1) and re-gate; shows what the deterministic cut recovers.
    cut = {}
    for m in out["models"]:
        p = os.path.join(PILOT_ROOT, m, "records.jsonl")
        rows = [json.loads(l) for l in open(p) if l.strip()] if os.path.exists(p) else []
        cards = [r for r in rows if r["kind"] == "card.description"]
        if not cards:
            continue
        idx = G.DuplicateIndex()
        for r in cards:
            idx.add(r["record_id"], r.get("text"))
        n_above = n_pass_after = 0
        for r in cards:
            res0 = G.gate_record(r, floors=floors, variant="ling-gate-v1.1")
            if not res0["gate"]["rules"]["G-L1"]["above_cap"]:
                continue
            n_above += 1
            sents = G.split_sentences(r["text"])
            kept, w = [], 0
            for s in sents:
                ws = len(s.split())
                if w + ws > 1000:
                    break
                kept.append(s)
                w += ws
            c = json.loads(json.dumps(r))
            c["text"] = " ".join(kept)
            res1 = G.gate_record(c, floors=floors, variant="ling-gate-v1.1", peers=idx)
            if res1["gate"]["pass"]:
                n_pass_after += 1
        base_pass = out["models"][m]["by_kind"].get("card.description", {}).get("pass_v11", 0)
        n_cards = out["models"][m]["by_kind"].get("card.description", {}).get("n", 0)
        cut[m] = {"n_cards": n_cards, "above_cap": n_above, "pass_v11_before": base_pass,
                  "pass_v11_after_cut": base_pass + n_pass_after,
                  "pct_after_cut": _pct(base_pass + n_pass_after, n_cards)}
    out["counterfactual_card_sentence_boundary_cut"] = cut
    rel_p = os.path.join(REPO, "data", "lingual", "releases", "2026-12-26.2", "release.json")
    if os.path.exists(rel_p):
        rj = json.load(open(rel_p))
        out["pilot_release"] = {"release_id": rj["release_id"], "dir": "data/lingual/releases/2026-12-26.2",
                                "gate_version": rj["gate_version"], "counts": rj["counts"],
                                "manifest_sha256": rj["manifest_sha256"], "producer": rj["producer"],
                                "note": "passing assets only, model = 4b for every kind; supersedes "
                                        "2026-12-26.1; current pointer not moved"}
    os.makedirs(os.path.dirname(OUT_JSON), exist_ok=True)
    json.dump(out, open(OUT_JSON, "w"), indent=1)
    print("wrote", OUT_JSON)
    for m in out["models"]:
        for kind, st in out["models"][m].get("by_kind", {}).items():
            print(f"{m:5s} {kind:18s} n={st['n']:3d} v1={st['pass_v1']:3d} ({st['pass_v1_pct']}%) "
                  f"v11={st['pass_v11']:3d} ({st['pass_v11_pct']}%) w={st['words_median']} "
                  f"sup={st['support_median']} inv={st['invented_terms']} s={st['timing']['mean_s']} "
                  f"h={st['extrapolation']['hours_mean_s']} fail={ {k:v for k,v in st['fail_by_rule_records'].items() if v} }")
    return out


# --------------------------------------------------------------------------- pilot release
def cmd_release(args):
    """Build the pilot release from the chosen model per kind (default: verdict choice)."""
    sample = json.load(open(SAMPLE_PATH))
    items_by_id = {x["item_id"]: x for x in sample["items"]}
    choice = {"card.description": args.card or "4b", "option.description": args.option or "4b",
              "env_var": args.env or "4b", "config_path": args.config or "4b",
              "system_knob": args.knob or "4b"}
    recs = []
    per_kind_model = {}
    for model, kinds in ((m, [k for k, v in choice.items() if v == m]) for m in set(choice.values())):
        p = os.path.join(PILOT_ROOT, model, "records.jsonl")
        if not os.path.exists(p):
            raise SystemExit(f"missing {p}")
        for l in open(p):
            r = json.loads(l)
            if r["kind"] not in kinds:
                continue
            # only pass assets go into the pilot release (G-L5 peers over the release candidates)
            if not (r.get("gate_v11") or {}).get("pass"):
                continue
            per_kind_model.setdefault(r["kind"], model)
            clean = {k: r.get(k) for k in ("record_id", "kind", "subject", "snapshot", "text", "lang",
                                            "anchor", "evidence", "fields", "producer", "family", "claims",
                                            "document") if k in r}
            clean["anchor"] = dict(clean.get("anchor") or {})
            clean["anchor"]["quote"] = (clean["anchor"].get("quote") or "")[:400]
            clean["pilot"] = {"model": model, "item_id": (r.get("pilot") or {}).get("item_id"),
                              "timing": (r.get("pilot") or {}).get("timing")}
            recs.append(clean)
    floors = G.load_floors()
    idx = G.DuplicateIndex()
    for r in recs:
        idx.add(r["record_id"], r.get("text"))
    recs = [r for r in recs if G.gate_record(r, floors=floors, peers=idx, variant="ling-gate-v1.1")["gate"]["pass"]]
    res = ST.build_release(recs, args.release, variant="ling-gate-v1.1",
                           producer={"method": "synth",
                                     "model": {k: MODELS[v]["model"] for k, v in per_kind_model.items()},
                                     "recipe": "2-R68 produce pilot, P-*-v1 anchored prompts, greedy; "
                                               "passing assets only (ling-gate-v1.1)"},
                           supersedes=args.supersedes, update_current=False,
                           prompt_versions={k: load_prompt(k)["prompt_id"] for k in PLAN})
    print(json.dumps({"release": res["release"], "dir": os.path.relpath(res["dir"], REPO),
                      "per_kind_model": per_kind_model}, indent=1))
    return res


def main():
    ap = argparse.ArgumentParser(description="2-R68 lingual produce pilot (P-*-v1 prompts, ling-gate-v1)")
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("select")
    p = sub.add_parser("produce")
    p.add_argument("--model", required=True, choices=list(MODELS))
    p.add_argument("--port", type=int, default=None)
    p.add_argument("--kinds", default="")
    p.add_argument("--limit", type=int, default=0)
    p.add_argument("--feed", default="flat", choices=["flat", "plan"],
                   help="flat = single anchor (P-*-v1/v2); plan = ctxplan-v1 blocks (P-*-v3, protocol 26 §4b)")
    sub.add_parser("report")
    r = sub.add_parser("release")
    r.add_argument("--release", default="2026-12-26.2")
    r.add_argument("--supersedes", default="2026-12-26.1")
    for k in ("card", "option", "env", "config", "knob"):
        r.add_argument(f"--{k}", default=None)
    a = ap.parse_args()
    if a.cmd == "select":
        cmd_select(a)
    elif a.cmd == "produce":
        cmd_produce(a)
    elif a.cmd == "report":
        cmd_report(a)
    elif a.cmd == "release":
        cmd_release(a)


if __name__ == "__main__":
    main()
