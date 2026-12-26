#!/usr/bin/env python3
"""probes/lingual/context_pilot.py — 2-R71 pilot: old flat feed vs the ctxplan-v1 context plan.

Old feed  = the 2-R69 / 2-R70 prompt and input: card.description on the flat 12k document window
            (P-desc-card-v1); option.description on the option span (P-desc-opt-v1); env_var /
            config_path / system_knob on the block anchor (P-env-v2, P-cfg-v2, P-knob-v2).
New feed  = the ctxplan-v1 context plan (lingual/context.py, protocol 26 §4b–§4d): the labelled
            main block + additional blocks (P-*-v3 prompts), gated against the assembled evidence
            (main + fed additional blocks); on-demand blocks are never fed.

Sample: the holdout split of LINGUAL-cases-v2.json (cards 20, option/env/config/knob 30 each).

Subcommands
  select                      -> data/lingual/pilot/r71/sample.json
  produce --feed old|new --model 2b|4b|ultra [--kinds k1,k2] [--limit N] [--manage-server]
  report                      -> data/lingual/pilot/r71/report.json (+ table on stdout)
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import re
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
for _p in (os.path.join(REPO, "lingual"), os.path.join(REPO, "eval"), HERE):
    if _p not in sys.path:
        sys.path.insert(0, _p)
import gate as G          # noqa: E402
import anchors as AN      # noqa: E402
import context as CX      # noqa: E402
import produce_pilot as PP   # noqa: E402

ROOT = os.path.join(PP.PILOT_ROOT, "r71")
SAMPLE_PATH = os.path.join(ROOT, "sample.json")
CASES = os.path.join(PP.D, "LINGUAL-cases-v2.json")
KINDS = ("card.description", "option.description", "env_var", "config_path", "system_knob")
PILOT_N = {"card.description": 20, "option.description": 30, "env_var": 30, "config_path": 30,
           "system_knob": 30}
OLD_PROMPT = {"card.description": "card.description.md", "option.description": "option.description.md",
              "env_var": "env_var.v2.md", "config_path": "config_path.v2.md", "system_knob": "system_knob.v2.md"}
NEW_PROMPT = {"card.description": "card.description.v3.md", "option.description": "option.description.v3.md",
              "env_var": "env_var.v3.md", "config_path": "config_path.v3.md", "system_knob": "system_knob.v3.md"}
GATE_CARD = "ling-gate-v1.1"
GATE_SHORT = "ling-gate-v1.2"
NA = "n/a"


def _now():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def _cut(text: str, max_words: int) -> str:
    sents = G.split_sentences(text or "")
    kept, w = [], 0
    for s in sents:
        ws = len(s.split())
        if kept and w + ws > max_words:
            break
        kept.append(s)
        w += ws
    return " ".join(kept).strip()


def _load_prompt(fname: str) -> dict:
    txt = open(os.path.join(PP.PROMPT_DIR, fname)).read()
    pid = re.search(r"^prompt_id:\s*(\S+)", txt, re.M).group(1)
    system = re.search(r"## System\s*\n+\s*```[^\n]*\n(.*?)\n```", txt, re.S).group(1).strip()
    user = re.search(r"## User template\s*\n+\s*```[^\n]*\n(.*?)\n```", txt, re.S).group(1).strip()
    ver = re.search(r"^version:\s*(\S+)", txt, re.M).group(1)
    return {"prompt_id": pid, "version": ver, "system": system, "user": user}


def _card(snap, prog):
    return json.load(open(os.path.join(AN.CARD_ROOT, snap, prog, "card.json")))


# --------------------------------------------------------------------------- select
def cmd_select(args):
    cases = json.load(open(CASES))["cases"]
    hold = [c for c in cases if c["split"] == "holdout"]
    items = []
    # ---- cards: 20 holdout cards, spread over richness and family
    cc = [c for c in hold if c["kind"] == "card.description"]
    by_r = collections.defaultdict(list)
    for c in cc:
        by_r[c["stratum"]["richness"]].append(c)
    order = ["rich", "medium", "thin", "help-only"]
    quota = {"rich": 9, "medium": 5, "thin": 3, "help-only": 3}
    fams_used = collections.Counter()
    for r in order:
        pool = sorted(by_r[r], key=lambda c: (fams_used[c["family"]], c["program"]))
        for c in pool[:quota[r]]:
            card = _card(c["snapshot"], c["program"])
            w = AN.doc_window_text(card, c["snapshot"], c["program"])
            q = (w.get("quote") or "")[:AN.WINDOW_CHARS]
            aw = c["gold"]["fields"]["available_words"]
            fams_used[c["family"]] += 1
            items.append({
                "item_id": f"card:{c['snapshot']}:{c['program']}", "case_id": c["id"], "kind": "card.description",
                "subject": {"type": "program", "id": f"prog:{c['program']}", "program": c["program"], "host": c["snapshot"]},
                "snapshot": c["snapshot"], "family": c["family"], "program": c["program"],
                "fields": c["gold"]["fields"], "anchor": {"kind": "document-window", "file": w.get("file"),
                                                          "how": w.get("how"), "quote": q[:400], "chars": len(q),
                                                          "chars_full": w.get("chars_full")},
                "document": q, "min": 40, "target": min(max(400, min(1000, int(round(aw / 100.0) * 100))), 800), "max": 1000,
                "stratum": c["stratum"],
            })
    # ---- short-span kinds: option 30, env 30, config 30, knob 30 from the holdout
    op = [c for c in hold if c["kind"] == "option.description"]
    man = [c for c in op if c["stratum"]["anchor"] == "man"]
    hlp = [c for c in op if c["stratum"]["anchor"] == "help"]
    pick = man[:26] + hlp[:4]
    for c in pick[:PILOT_N["option.description"]]:
        card = _card(c["snapshot"], c["program"])
        form = c["subject_id"].split(":", 2)[2]
        opt = next((o for o in (card.get("options", {}).get("value") or [])
                    if any(f.get("form") == form for f in (o.get("forms") or []))), None)
        if opt is None:
            continue
        a = AN.option_anchor(card, c["snapshot"], form)
        if not a:
            continue
        f = c["gold"]["fields"]
        items.append({
            "item_id": f"opt:{c['snapshot']}:{c['program']}:{form}", "case_id": c["id"], "kind": "option.description",
            "subject": {"type": "option", "id": f"opt:{c['program']}:{form}", "program": c["program"], "host": c["snapshot"]},
            "snapshot": c["snapshot"], "family": c["family"], "program": c["program"], "opt_id": opt["id"],
            "fields": {"forms": f.get("forms"), "label": f.get("label"), "setting": f.get("setting"),
                       "arity": f.get("arity"), "value_kind": f.get("value_kind"), "default": f.get("default")},
            "anchor": {"kind": a.get("kind"), "file": a.get("file"), "span": a.get("span"), "sha256": a.get("sha256"),
                       "quote": a["quote"][:1400]},
            "min": 6, "target": 14, "max": 40, "stratum": c["stratum"],
        })
    # env / config: keep the case's own anchor method mix
    for kind in ("env_var", "config_path"):
        sub = [c for c in hold if c["kind"] == kind]
        # take 70% block, 15% para, 15% span from the holdout pool (the case's own anchor method)
        want = {"block": int(PILOT_N[kind] * 0.7), "para": int(PILOT_N[kind] * 0.15),
                "span": PILOT_N[kind] - int(PILOT_N[kind] * 0.7) - int(PILOT_N[kind] * 0.15)}
        for m in ("block", "para", "span"):
            got = 0
            for c in sub:
                if got >= want[m]:
                    break
                if c["stratum"]["anchor_method"] != m:
                    continue
                card = _card(c["snapshot"], c["program"])
                key = "name" if kind == "env_var" else "path"
                target = c["subject_id"].split(":", 2)[2]
                coll = ((card.get("env_vars") if kind == "env_var" else card.get("config_files")) or {}).get("value") or []
                rec = next((r for r in coll if r.get(key) == target), None)
                if rec is None:
                    continue
                a = AN.env_or_cfg_anchor(rec, c["snapshot"], kind)
                if not a or not a.get("quote"):
                    continue
                items.append({
                    "item_id": f"{'env' if kind == 'env_var' else 'cfg'}:{c['snapshot']}:{c['program']}:{target}",
                    "case_id": c["id"], "kind": kind,
                    "subject": {"type": "env" if kind == "env_var" else "config",
                                "id": ("env" if kind == "env_var" else "cfg") + f":{c['program']}:{target}",
                                "program": c["program"], "host": c["snapshot"]},
                    "snapshot": c["snapshot"], "family": c["family"], "program": c["program"],
                    "fields": c["gold"]["fields"],
                    "anchor": {"kind": a.get("kind"), "file": a.get("file"), "span": a.get("span"),
                               "sha256": a.get("sha256"), "section": a.get("section"), "chars": a.get("chars"),
                               "match": a.get("match"), "method": c["stratum"]["anchor_method"], "quote": a["quote"][:1400]},
                    "min": 6 if kind == "env_var" else 5, "target": 20 if kind == "env_var" else 15, "max": 50,
                    "stratum": c["stratum"],
                })
                got += 1
        # top up to PILOT_N[kind] from the remaining cases of the kind (any anchor method)
        used = {i["case_id"] for i in items if i["kind"] == kind}
        for c in sub:
            if sum(1 for i in items if i["kind"] == kind) >= PILOT_N[kind]:
                break
            if c["id"] in used:
                continue
            card = _card(c["snapshot"], c["program"])
            key = "name" if kind == "env_var" else "path"
            target = c["subject_id"].split(":", 2)[2]
            coll = ((card.get("env_vars") if kind == "env_var" else card.get("config_files")) or {}).get("value") or []
            rec = next((r for r in coll if r.get(key) == target), None)
            if rec is None:
                continue
            a = AN.env_or_cfg_anchor(rec, c["snapshot"], kind)
            if not a or not a.get("quote"):
                continue
            items.append({
                "item_id": f"{'env' if kind == 'env_var' else 'cfg'}:{c['snapshot']}:{c['program']}:{target}",
                "case_id": c["id"], "kind": kind,
                "subject": {"type": "env" if kind == "env_var" else "config",
                            "id": ("env" if kind == "env_var" else "cfg") + f":{c['program']}:{target}",
                            "program": c["program"], "host": c["snapshot"]},
                "snapshot": c["snapshot"], "family": c["family"], "program": c["program"],
                "fields": c["gold"]["fields"],
                "anchor": {"kind": a.get("kind"), "file": a.get("file"), "span": a.get("span"),
                           "sha256": a.get("sha256"), "section": a.get("section"), "chars": a.get("chars"),
                           "match": a.get("match"), "method": c["stratum"]["anchor_method"], "quote": a["quote"][:1400]},
                "min": 6 if kind == "env_var" else 5, "target": 20 if kind == "env_var" else 15, "max": 50,
                "stratum": c["stratum"],
            })
    # knobs: 30 holdout knobs (kconfig 12, sysctl 6, nix 12), gradient of description length
    kk = [c for c in hold if c["kind"] == "system_knob"]
    bysrc = collections.defaultdict(list)
    for c in kk:
        bysrc[c["stratum"]["source"]].append(c)
    want = {"kconfig": 12, "sysctl": 6, "nix": 12}
    import sqlite3
    con = sqlite3.connect(PP.CLAIMS_DB)
    con.row_factory = sqlite3.Row
    knob_n = 0
    for source, n in want.items():
        for c in bysrc[source][:n]:
            subj = c["subject_id"]
            rows = con.execute("select predicate, file, offset, length from claims where subject = ? and predicate in "
                               "('has_description','has_type','has_default','has_summary')", (subj,)).fetchall()
            vals = {}
            for r in rows:
                with open(os.path.join(REPO, r["file"]), "rb") as f:
                    f.seek(r["offset"])
                    v = json.loads(f.read(r["length"]))["value"]
                vals.setdefault(r["predicate"], v)
            desc = vals.get("has_description")
            if not isinstance(desc, str) or len(desc.split()) < 4:
                continue
            anchor_text = desc.strip()
            for k in ("has_type", "has_default", "has_summary"):
                v = vals.get(k)
                if isinstance(v, (str, int, float, bool)) and v not in (None, ""):
                    anchor_text += "\n" + f"{k[4:]}: {v}"
            items.append({
                "item_id": f"knob:{subj[len('knob:'):]}", "case_id": c["id"], "kind": "system_knob",
                "subject": {"type": "knob", "id": subj, "program": None, "host": source},
                "snapshot": None, "family": source, "host": source,
                "fields": c["gold"]["fields"], "anchor": {"kind": "t7-record", "file": f"claims/{source}", "quote": anchor_text},
                "min": 8, "target": 25, "max": 60, "stratum": c["stratum"],
            })
            knob_n += 1
    os.makedirs(ROOT, exist_ok=True)
    meta = {"schema": "lingual-context-pilot-sample-v1", "round": "2-R71", "created": _now(),
            "source": "LINGUAL-cases-v2.json holdout split",
            "counts": dict(collections.Counter(i["kind"] for i in items)),
            "plan": CX.PLAN_VERSION}
    json.dump({"meta": meta, "items": items}, open(SAMPLE_PATH, "w"), indent=1)
    print(json.dumps(meta, indent=1))
    return meta


def load_sample() -> list[dict]:
    return json.load(open(SAMPLE_PATH))["items"]


# --------------------------------------------------------------------------- prompts
def _mapping(item: dict, context: str | None) -> dict:
    kind, f = item["kind"], item["fields"]
    base = {"anchor": (item.get("anchor") or {}).get("quote", ""), "target": item.get("target"),
            "min": item.get("min"), "max": item.get("max")}
    if context is not None:
        base["context"] = context
    if kind == "card.description":
        base.update({"name": f.get("name"), "family": item.get("family"), "n_options": f.get("n_options"),
                     "available_words": f.get("available_words"), "document": (item.get("document") or "")[:AN.WINDOW_CHARS]})
    elif kind == "option.description":
        base.update({"forms": PP.na(f.get("forms")), "setting": PP.na(f.get("setting")), "arity": PP.na(f.get("arity")),
                     "value_kind": PP.na(f.get("value_kind")), "default": PP.na(f.get("default"))})
    elif kind == "env_var":
        base.update({"name": PP.na(f.get("name")), "kind": PP.na(f.get("kind")), "values": PP.na(f.get("values")),
                     "related_option": PP.na(f.get("related_option"))})
    elif kind == "config_path":
        base.update({"path": PP.na(f.get("path")), "role": PP.na(f.get("role")), "access": PP.na(f.get("access")),
                     "format": PP.na(f.get("format"))})
    elif kind == "system_knob":
        base.update({"knob": PP.na(f.get("knob")), "kind": PP.na(f.get("knob_kind")), "layer": PP.na(f.get("layer")),
                     "volatility": PP.na(f.get("volatility")), "evidence_tier": PP.na(f.get("evidence_tier"))})
    return base


def build_plan(item: dict, con) -> dict:
    kind = item["kind"]
    if kind == "card.description":
        card = _card(item["snapshot"], item["program"])
        src = {"card": card, "snap": item["snapshot"], "program": item["program"], "family": item["family"],
               "document": item.get("document") or ""}
    elif kind == "option.description":
        card = _card(item["snapshot"], item["program"])
        opt = next(o for o in (card.get("options", {}).get("value") or []) if o.get("id") == item["opt_id"])
        src = {"card": card, "snap": item["snapshot"], "program": item["program"], "family": item["family"],
               "record": opt, "main_text": item["anchor"]["quote"], "anchor_kind": item["anchor"].get("kind")}
    elif kind in ("env_var", "config_path"):
        card = _card(item["snapshot"], item["program"])
        key = "name" if kind == "env_var" else "path"
        target = item["subject"]["id"].split(":", 2)[2]
        coll = ((card.get("env_vars") if kind == "env_var" else card.get("config_files")) or {}).get("value") or []
        rec = next(r for r in coll if r.get(key) == target)
        src = {"card": card, "snap": item["snapshot"], "program": item["program"], "family": item["family"],
               "record": rec, "main_text": item["anchor"]["quote"]}
    else:
        src = {"fields": item["fields"], "main_text": item["anchor"]["quote"], "snap": None}
    return CX.build(kind, src, con)


def prompt_for(item: dict, feed: str, plan: dict | None) -> tuple[dict, str, str]:
    pr = _load_prompt(OLD_PROMPT[item["kind"]] if feed == "old" else NEW_PROMPT[item["kind"]])
    ctx = CX.assemble(plan) if (feed == "new" and plan is not None) else None
    user = PP.fill_template(pr["user"], _mapping(item, ctx))
    return pr, pr["system"], user


# --------------------------------------------------------------------------- produce
def produce_one(item: dict, feed: str, model: str, port: int, floors: dict, con) -> dict:
    kind = item["kind"]
    plan = build_plan(item, con) if feed == "new" else None
    pr, system, user = prompt_for(item, feed, plan)
    chat = PP.build_chat(system, user, PP.MODELS[model]["chat"])
    out, tim = PP.llm(chat, PP.N_PREDICT[kind], PP.schema_for(kind), port=port)
    d = PP.parse_json(out)
    text = (d["text"].strip() if d else "") or ""
    mf = {k: v for k, v in (d or {}).items() if k not in ("text", "claims")}
    ev = CX.evidence_text(plan) if plan is not None else (
        (item.get("document") or "")[:AN.WINDOW_CHARS] if kind == "card.description" else item["anchor"]["quote"])
    anchor = {k: item["anchor"].get(k) for k in ("kind", "file", "span", "sha256", "section", "how", "method", "chars")
              if item["anchor"].get(k) is not None}
    anchor["quote"] = (item["anchor"].get("quote") or "")[:400]
    rec = {"record_id": PP.record_id_for(item), "case_id": item["case_id"], "kind": kind, "feed": feed, "model": model,
           "subject": item["subject"], "snapshot": item.get("snapshot"), "text": text, "lang": "en",
           "anchor": anchor, "fields": item["fields"], "family": item.get("family"),
           "producer": {"method": "synth", "model": PP.MODELS[model]["model"], "prompt_id": pr["prompt_id"],
                        "params": {"temperature": 0, "top_k": 1, "seed": 42}, "latency_s": tim["wall_s"],
                        "tokens": {"prompt": tim["n_prompt"], "out": tim["n_out"]}, "parsed": bool(d)}}
    if kind == "card.description":
        rec["document"] = ev
    if plan is not None:
        rec["context"] = CX.context_record(plan)
    if kind == "option.description":
        rec["claims"] = d.get("claims") if d and isinstance(d.get("claims"), list) else []
    variant = GATE_CARD if kind == "card.description" else GATE_SHORT
    res = G.gate_record(rec, floors=floors, peers=None, variant=variant, anchor_text=ev)
    cut = False
    if res["gate"]["rules"]["G-L1"].get("above_cap") and text:
        c = _cut(text, item["max"])
        if c and c != text:
            r2 = dict(rec)
            r2["text"] = c
            res = G.gate_record(r2, floors=floors, peers=None, variant=variant, anchor_text=ev)
            text = c
            rec["text"] = c
            cut = True
    rec.update({"gate": res["gate"], "metrics": res["metrics"], "aspects": res["aspects"], "floor": res["floor"],
                "text_sha256": G.text_hash(text)})
    rec["pilot"] = {"prompt_id": pr["prompt_id"], "prompt_chars": len(chat), "cut": cut, "model_fields": mf,
                    "latency_s": tim["wall_s"], "n_prompt": tim["n_prompt"], "n_out": tim["n_out"],
                    "evidence_chars": len(ev), "parsed": bool(d)}
    return rec


def cmd_produce(args):
    floors = G.load_floors()
    con = CX.connect()
    items = load_sample()
    if args.kinds:
        want = set(args.kinds.split(","))
        items = [x for x in items if x["kind"] in want]
    if args.limit:
        items = [x for k, x in _limit_per_kind(items, args.limit)]
    for feed in (args.feed or "old,new").split(","):
        d = os.path.join(ROOT, args.model, feed)
        os.makedirs(d, exist_ok=True)
        out_p = os.path.join(d, "records.jsonl")
        done = set()
        if os.path.exists(out_p):
            for l in open(out_p):
                try:
                    done.add(json.loads(l)["record_id"])
                except Exception:
                    pass
        todo = [x for x in items if PP.record_id_for(x) not in done]
        port = args.port or PP.MODELS[args.model]["port"]
        print(f"{args.model} {feed}: sample {len(items)} done {len(done)} todo {len(todo)} port {port}", flush=True)
        srv = None
        if args.model == "ultra" and args.manage_server:
            import produce_cards_full as PF
            srv = PF.Server(port=port)
            srv.ensure()
            print("ultra server up", flush=True)
        t0 = time.time()
        try:
            for i, it in enumerate(todo, 1):
                try:
                    rec = produce_one(it, feed, args.model, port, floors, con)
                except Exception as e:
                    print("ERR", it["item_id"], repr(e)[:200], flush=True)
                    continue
                with open(out_p, "a") as f:
                    f.write(json.dumps(rec, ensure_ascii=False) + "\n")
                m = rec["metrics"]
                print(f"{i}/{len(todo)} {rec['kind']:<18} {it['item_id'][-44:]:<44} pass={int(rec['gate']['pass'])} "
                      f"w={m['words']} sup={m['mean_sentence_support']} inv={len(m['invented_terms'])} "
                      f"chars={rec['pilot']['prompt_chars']} s={rec['pilot']['latency_s']} "
                      f"{';'.join(rec['gate']['failures'])[:70]}", flush=True)
        finally:
            if srv is not None:
                srv.stop()
                print("ultra server stopped", flush=True)
        print(json.dumps({"model": args.model, "feed": feed, "produced": len(todo),
                          "wall_s": round(time.time() - t0, 1)}, indent=1), flush=True)


def _limit_per_kind(items, n):
    cnt = collections.Counter()
    out = []
    for x in items:
        if cnt[x["kind"]] < n:
            cnt[x["kind"]] += 1
            out.append((x["kind"], x))
    return out


# --------------------------------------------------------------------------- report
def cmd_report(args):
    out = {}
    for model in ("2b", "4b", "ultra"):
        for feed in ("old", "new"):
            p = os.path.join(ROOT, model, feed, "records.jsonl")
            if not os.path.exists(p):
                continue
            recs = [json.loads(l) for l in open(p)]
            for kind in KINDS:
                sub = [r for r in recs if r["kind"] == kind]
                if not sub:
                    continue
                n = len(sub)
                fails = collections.Counter()
                for r in sub:
                    for f in r["gate"]["failures"]:
                        fails[f.split()[0]] += 1
                only_l2 = sum(1 for r in sub if r["gate"]["failures"] and all(f.startswith("G-L2") for f in r["gate"]["failures"]))
                out[f"{model}|{feed}|{kind}"] = {
                    "n": n, "pass": sum(1 for r in sub if r["gate"]["pass"]),
                    "pass_rate": round(100.0 * sum(1 for r in sub if r["gate"]["pass"]) / n, 1),
                    "only_l2": only_l2, "pass_if_l2_waived": sum(1 for r in sub if not [f for f in r["gate"]["failures"] if not f.startswith("G-L2")]),
                    "fail_rules": dict(sorted(fails.items())),
                    "mean_support": round(sum(r["metrics"]["mean_sentence_support"] for r in sub) / n, 3),
                    "mean_words": round(sum(r["metrics"]["words"] for r in sub) / n, 1),
                    "invented_total": sum(len(r["metrics"]["invented_terms"]) for r in sub),
                    "literal_support_mean": round(sum(r["metrics"]["literal_support"] for r in sub) / n, 3),
                    "prompt_chars_mean": round(sum(r["pilot"]["prompt_chars"] for r in sub) / n),
                    "evidence_chars_mean": round(sum(r["pilot"]["evidence_chars"] for r in sub) / n),
                    "latency_mean_s": round(sum(r["pilot"]["latency_s"] for r in sub) / n, 1),
                    "aspects_missing": dict(collections.Counter(a for r in sub for a in (r["gate"]["rules"]["G-L4"].get("missing") or []))),
                    "parsed": sum(1 for r in sub if r["pilot"]["parsed"]),
                }
    os.makedirs(ROOT, exist_ok=True)
    json.dump(out, open(os.path.join(ROOT, "report.json"), "w"), indent=1)
    print(f"{'model':<6}{'feed':<5}{'kind':<19}{'n':>4}{'pass':>6}{'rate':>7}{'oL2':>5}{'sup':>7}{'words':>7}{'inv':>5}{'chars':>7}{'s':>7}")
    for k, v in out.items():
        m, f, kind = k.split("|")
        print(f"{m:<6}{f:<5}{kind:<19}{v['n']:>4}{v['pass']:>6}{v['pass_rate']:>6}%{v['only_l2']:>5}"
              f"{v['mean_support']:>7}{v['mean_words']:>7}{v['invented_total']:>5}{v['prompt_chars_mean']:>7}{v['latency_mean_s']:>7}")
    return out


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd")
    sub.add_parser("select")
    p = sub.add_parser("produce")
    p.add_argument("--feed", default="old,new")
    p.add_argument("--model", required=True, choices=["2b", "4b", "ultra"])
    p.add_argument("--kinds", default=None)
    p.add_argument("--limit", type=int, default=None)
    p.add_argument("--port", type=int, default=None)
    p.add_argument("--manage-server", action="store_true")
    sub.add_parser("report")
    a = ap.parse_args()
    if a.cmd == "select":
        cmd_select(a)
    elif a.cmd == "produce":
        cmd_produce(a)
    elif a.cmd == "report":
        cmd_report(a)
    else:
        ap.print_help()


if __name__ == "__main__":
    main()
