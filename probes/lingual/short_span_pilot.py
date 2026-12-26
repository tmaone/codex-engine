#!/usr/bin/env python3
"""probes/lingual/short_span_pilot.py — 2-R69 re-pilot of the three short-span kinds.

The 2-R68 pilot showed the short-span kinds (system_knob, env_var, config_path) blocked by three
things: the prompts echoed the aspect checklist as prose (P-knob/ P-env / P-cfg v1), the env/config
anchors were one-line provenance fragments, and the 0.80 support floor was calibrated on 400-word
documents.  This script re-pilots the SAME stratified sample (the 2-R68 item ids) with:

  * P-knob-v2 / P-env-v2 / P-cfg-v2 (`lingual/prompts/<kind>.v2.md`)
  * env/config anchors = the man ENVIRONMENT / FILES block (`anchors.field_block_anchor`),
    fields filled from the parsed card record (else the `n/a` sentinel)
  * knobs: declared layer/volatility (protocol 25 §2/§3.3), scalar default only (else n/a)
  * gate ling-gate-v1.2 (short-anchor one-token leniency, G-L6 literal guard, P4 sentinels)

Subcommands
  select   rebuild the 100-item sample -> data/lingual/pilot/r69/sample.json
  produce  call llama-server on the sample -> data/lingual/pilot/r69/<model>/records.jsonl
  report   aggregate before/after -> docs/2-research/data/program-surface/LINGUAL-short-span.json

One llama-server at a time (started/stopped outside this script).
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
import produce_pilot as PP  # noqa: E402

R69_ROOT = os.path.join(PP.PILOT_ROOT, "r69")
SAMPLE_PATH = os.path.join(R69_ROOT, "sample.json")
OUT_JSON = os.path.join(PP.D, "LINGUAL-short-span.json")
R68_JSON = os.path.join(PP.D, "LINGUAL-produce-pilot.json")
OLD_SAMPLE = PP.SAMPLE_PATH
KINDS = ("system_knob", "env_var", "config_path")
PROMPT_FILES = {"system_knob": "system_knob.v2.md", "env_var": "env_var.v2.md",
                "config_path": "config_path.v2.md"}
GATE_V11, GATE_V12 = "ling-gate-v1.1", "ling-gate-v1.2"
NA = "n/a"


def _now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def val_or_na(v):
    return v if G.has_value(v) else NA


# --------------------------------------------------------------------------- prompts
def load_prompt(kind: str) -> dict:
    txt = open(os.path.join(PP.PROMPT_DIR, PROMPT_FILES[kind])).read()
    pid = re.search(r"^prompt_id:\s*(\S+)", txt, re.M).group(1)
    system = re.search(r"## System\s*\n+\s*```[^\n]*\n(.*?)\n```", txt, re.S).group(1).strip()
    user = re.search(r"## User template\s*\n+\s*```[^\n]*\n(.*?)\n```", txt, re.S).group(1).strip()
    ver = re.search(r"^version:\s*(\S+)", txt, re.M).group(1)
    return {"prompt_id": pid, "version": ver, "system": system, "user": user,
            "file": os.path.join("lingual", "prompts", PROMPT_FILES[kind])}


def prompt_mapping(item: dict) -> dict:
    kind = item["kind"]
    f = item["fields"]
    base = {"anchor": item["anchor"]["quote"], "target": item.get("target"), "min": item.get("min"),
            "max": item.get("max")}
    if kind == "system_knob":
        base.update({"knob": val_or_na(f.get("knob")), "kind": val_or_na(f.get("knob_kind")),
                     "layer": val_or_na(f.get("layer")), "volatility": val_or_na(f.get("volatility")),
                     "evidence_tier": val_or_na(f.get("evidence_tier"))})
    elif kind == "env_var":
        base.update({"name": val_or_na(f.get("name")), "kind": val_or_na(f.get("kind")),
                     "values": val_or_na(f.get("values")), "related_option": val_or_na(f.get("related_option")),
                     "default": val_or_na(f.get("default"))})
    elif kind == "config_path":
        base.update({"path": val_or_na(f.get("path")), "role": val_or_na(f.get("role")),
                     "access": val_or_na(f.get("access")), "format": val_or_na(f.get("format"))})
    return base


def build_prompt(item: dict, prompt: dict) -> tuple[str, str]:
    return prompt["system"], PP.fill_template(prompt["user"], prompt_mapping(item))


# --------------------------------------------------------------------------- select
def cmd_select(args):
    old = json.load(open(OLD_SAMPLE))
    items = []
    stats = collections.Counter()
    cache = {}
    for it in old["items"]:
        if it["kind"] not in KINDS:
            continue
        it = json.loads(json.dumps(it))
        kind = it["kind"]
        if kind in ("env_var", "config_path"):
            snap, prog = it["snapshot"], it["program"]
            c = cache.setdefault((snap, prog), json.load(open(f"data/cards/{snap}/{prog}/card.json")))
            key = "name" if kind == "env_var" else "path"
            target = it["subject"]["id"].split(":", 1)[1]
            coll = ((c.get("env_vars") if kind == "env_var" else c.get("config_files")) or {}).get("value") or []
            rec = next((r for r in coll if r.get(key) == target), None)
            if rec is None:
                raise SystemExit(f"record missing for {it['item_id']}")
            a = AN.env_or_cfg_anchor(rec, snap, kind)
            it["anchor_r68"] = dict(it["anchor"])
            it["anchor"] = {k: a.get(k) for k in ("kind", "file", "span", "sha256", "section", "chars", "match")
                            if a.get(k) is not None}
            it["anchor"]["quote"] = a["quote"]
            it["anchor"]["method"] = ("block" if a.get("kind") == "man-block"
                                      else ("para" if a.get("kind") == "man" else "span"))
            it["evidence"] = [{"kind": a.get("kind"), "file": a.get("file"), "span": a.get("span"),
                               "sha256": a.get("sha256"), "quote": a["quote"][:300]}]
            if kind == "env_var":
                it["fields"] = {"name": rec.get("name"), "kind": val_or_na(rec.get("kind")),
                                "default": val_or_na(rec.get("default")), "values": val_or_na(rec.get("values")),
                                "related_option": val_or_na(rec.get("related_option"))}
            else:
                it["fields"] = {"path": rec.get("path"), "role": val_or_na(rec.get("role")),
                                "access": val_or_na(rec.get("access")), "format": val_or_na(rec.get("format"))}
            stats[f"{kind}:{it['anchor']['method']}"] += 1
        else:  # knob: keep the T7 anchor, sanitise the declared fields
            f = it["fields"]
            f["default"] = (G.simple_literal(f.get("default")) or NA)
            f["type"] = val_or_na(f.get("type"))
            f["layer"] = val_or_na(f.get("layer"))
            f["volatility"] = val_or_na(f.get("volatility"))
            stats[f"knob:{f.get('knob_kind')}:{f['layer']}/{f['volatility']}"] += 1
        items.append(it)
    os.makedirs(R69_ROOT, exist_ok=True)
    meta = {
        "schema": "lingual-short-span-sample-v1", "round": "2-R69", "seed": old["meta"].get("seed"),
        "created": _now(), "source_sample": "data/lingual/pilot/sample.json (2-R68, same item ids)",
        "counts": dict(collections.Counter(x["kind"] for x in items)),
        "anchor_methods": dict(collections.Counter(
            (x.get("anchor") or {}).get("method", "t7-record") for x in items)),
        "prompt_versions": {k: load_prompt(k)["prompt_id"] for k in KINDS},
        "knob_layer_volatility": {k: {"layer": l, "volatility": v} for k, _d, l, v, _n in PP.KNOB_PLAN},
        "stats": dict(stats),
    }
    json.dump({"meta": meta, "items": items}, open(SAMPLE_PATH, "w"), indent=1)
    print(json.dumps(meta, indent=1))
    return meta


def load_sample() -> list:
    return json.load(open(SAMPLE_PATH))["items"]


# --------------------------------------------------------------------------- produce
def produce_one(item: dict, model: str, port: int, prompts: dict) -> tuple[dict, dict]:
    kind = item["kind"]
    pr = prompts[kind]
    system, user = build_prompt(item, pr)
    chat = PP.build_chat(system, user, PP.MODELS[model]["chat"])
    out, tim = PP.llm(chat, PP.N_PREDICT[kind], PP.schema_for(kind), port=port)
    d = PP.parse_json(out)
    log = {"timing": tim, "attempts": 1, "parsed": bool(d), "prompt_chars": len(chat),
           "prompt_id": pr["prompt_id"], "prompt_version": pr["version"]}
    if d:
        text = d["text"].strip()
        model_fields = {k: v for k, v in d.items() if k != "text"}
    else:
        text = ""
        model_fields = {}
    rec = {
        "record_id": PP.record_id_for(item),
        "kind": kind,
        "subject": item["subject"],
        "snapshot": item.get("snapshot"),
        "text": text,
        "lang": "en",
        "anchor": {k: item["anchor"].get(k) for k in ("kind", "file", "span", "sha256", "section", "chars",
                                                      "match", "method") if item["anchor"].get(k) is not None},
        "evidence": item.get("evidence"),
        "fields": item["fields"],
        "producer": {"method": "synth", "model": PP.MODELS[model]["model"], "recipe": PP.MODELS[model]["recipe"],
                     "prompt_id": pr["prompt_id"], "params": {"temperature": 0, "top_k": 1, "seed": 42},
                     "n_predict": PP.N_PREDICT[kind], "latency_s": tim["wall_s"],
                     "tokens": {"prompt": tim["n_prompt"], "out": tim["n_out"]},
                     "prompt_per_s": tim["prompt_per_s"], "pred_per_s": tim["pred_per_s"],
                     "parsed": bool(d), "raw_output_head": (out or "")[:200]},
        "family": item.get("family"),
    }
    rec["anchor"]["quote"] = (item["anchor"]["quote"] or "")[:1400]
    log["model_fields"] = model_fields
    if kind == "system_knob":
        log["layer_agree"] = (str(model_fields.get("layer", "")).upper()
                              == str(item["fields"].get("layer") or "").upper())
        log["volatility_agree"] = (str(model_fields.get("volatility", "")).lower()
                                   == str(item["fields"].get("volatility") or "").lower())
    return rec, log


def load_done(model: str) -> set:
    p = os.path.join(R69_ROOT, model, "records.jsonl")
    out = set()
    if os.path.exists(p):
        for l in open(p):
            try:
                out.add(json.loads(l)["record_id"])
            except Exception:
                pass
    return out


def cmd_produce(args):
    floors = G.load_floors()
    items = load_sample()
    model = args.model
    if args.kinds:
        want = set(args.kinds.split(","))
        items = [x for x in items if x["kind"] in want]
    if args.limit:
        items = items[:args.limit]
    prompts = {k: load_prompt(k) for k in KINDS}
    done = load_done(model)
    todo = [x for x in items if PP.record_id_for(x) not in done]
    d = os.path.join(R69_ROOT, model)
    os.makedirs(d, exist_ok=True)
    out_p = os.path.join(d, "records.jsonl")
    log_p = os.path.join(d, "run_log.jsonl")
    port = args.port or PP.MODELS[model]["port"]
    print(f"{model}: sample {len(items)} todo {len(todo)} port {port}", flush=True)
    t0 = time.time()
    n = 0
    for i, item in enumerate(todo, 1):
        try:
            rec, log = produce_one(item, model, port, prompts)
        except Exception as e:
            print("ERR", item["item_id"], repr(e)[:200], flush=True)
            with open(log_p, "a") as f:
                f.write(json.dumps({"item_id": item["item_id"], "error": repr(e)[:300]}) + "\n")
            continue
        res11 = G.gate_record(rec, floors=floors, variant=GATE_V11)
        res12 = G.gate_record(rec, floors=floors, variant=GATE_V12)
        rec["gate"] = res12["gate"]
        rec["metrics"] = res12["metrics"]
        rec["aspects"] = res12["aspects"]
        rec["floor"] = res12["floor"]
        rec["text_sha256"] = G.text_hash(rec["text"])
        rec["gate_v11"] = {"pass": res11["gate"]["pass"], "status": res11["gate"]["status"],
                           "failures": res11["gate"]["failures"]}
        rec["pilot"] = {"model": model, "timing": log["timing"], "parsed": log["parsed"],
                        "model_fields": log["model_fields"], "layer_agree": log.get("layer_agree"),
                        "volatility_agree": log.get("volatility_agree"), "prompt_chars": log["prompt_chars"],
                        "attempts": 1, "item_id": item["item_id"], "prompt_id": log["prompt_id"]}
        with open(out_p, "a") as f:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
        with open(log_p, "a") as f:
            f.write(json.dumps({"item_id": item["item_id"], "record_id": rec["record_id"], "kind": rec["kind"],
                                "pass_v11": res11["gate"]["pass"], "pass_v12": res12["gate"]["pass"],
                                "timing": log["timing"], "failures_v11": res11["gate"]["failures"],
                                "failures_v12": res12["gate"]["failures"]}) + "\n")
        n += 1
        print(f"{i}/{len(todo)} {rec['kind']:<13} {item['item_id'][-44:]:<44} v11={int(res11['gate']['pass'])} "
              f"v12={int(res12['gate']['pass'])} w={res12['metrics']['words']} "
              f"sup={res12['metrics']['mean_sentence_support']} s={log['timing']['wall_s']} "
              f"{';'.join(res12['gate']['failures'])[:60]}", flush=True)
    print(json.dumps({"model": model, "produced": n, "todo": len(todo),
                      "wall_s": round(time.time() - t0, 1)}, indent=1), flush=True)


# --------------------------------------------------------------------------- report
def _pct(a, b):
    return round(100.0 * a / b, 1) if b else None


def _med(xs):
    xs = sorted(x for x in xs if x is not None)
    return xs[len(xs) // 2] if xs else None


def _p(xs, q):
    xs = sorted(x for x in xs if x is not None)
    return xs[min(len(xs) - 1, int(len(xs) * q))] if xs else None


def summarise(model: str, variant: str, records_path: str) -> dict:
    if not os.path.exists(records_path):
        return {}
    rows = [json.loads(l) for l in open(records_path) if l.strip()]
    floors = G.load_floors()
    idx = G.DuplicateIndex()
    for r in rows:
        idx.add(r["record_id"], r.get("text"))
    by_kind = collections.defaultdict(list)
    for r in rows:
        by_kind[r["kind"]].append(r)
    out = {"model": PP.MODELS[model]["model"], "n": len(rows), "variant": variant, "by_kind": {}}
    for kind in KINDS:
        recs = by_kind.get(kind) or []
        if not recs:
            continue
        c = collections.Counter()
        fail_lines = collections.Counter()
        asp_missing = collections.Counter()
        words, sups, sups_raw = [], [], []
        inv_records = 0
        times, p_tok, o_tok, pred_s = [], [], [], []
        parsed = 0
        only_gl2 = waive_gl2 = 0
        l6_types = collections.Counter()
        echo_total = echo_agree = 0
        examples = collections.defaultdict(list)
        for r in recs:
            res = G.gate_record(r, floors=floors, peers=idx, variant=variant)
            g = res["gate"]
            rules = {f.split()[0] for f in g["failures"]}
            only_gl2 += int(rules == {"G-L2"})
            waive_gl2 += int(not (rules - {"G-L2"}))
            c[g["status"]] += 1
            if g["pass"]:
                c["passed"] += 1
            for f in g["failures"]:
                rn = f.split()[0]
                fail_lines[rn] += 1
                if rn == "G-L6":
                    l6_types[f[5:].split("'")[0].strip()[:40]] += 1
                if len(examples[rn]) < 3:
                    examples[rn].append({"record_id": r["record_id"], "failure": f,
                                         "text": (r.get("text") or "")[:220],
                                         "support": res["metrics"]["mean_sentence_support"]})
            for rn in rules:
                c[f"rule_{rn}"] += 1
            for m in g["rules"]["G-L4"]["missing"]:
                asp_missing[m] += 1
            words.append(res["metrics"]["words"])
            sups.append(res["metrics"]["mean_sentence_support"])
            sups_raw.append(res["metrics"].get("mean_sentence_support_raw"))
            inv_records += int(bool(res["metrics"]["invented_terms"]))
            t = (r.get("pilot") or {}).get("timing") or {}
            times.append(t.get("wall_s"))
            p_tok.append(t.get("n_prompt"))
            o_tok.append(t.get("n_out"))
            pred_s.append(t.get("pred_per_s"))
            parsed += int(bool((r.get("pilot") or {}).get("parsed")))
            if kind == "system_knob":
                pl = r.get("pilot") or {}
                if pl.get("layer_agree") is not None:
                    echo_total += 2
                    echo_agree += int(bool(pl.get("layer_agree"))) + int(bool(pl.get("volatility_agree")))
        n = len(recs)
        ts = [x for x in times if x is not None]
        mean_s = round(sum(ts) / max(1, len(ts)), 2)
        corpus = PP.CORPUS[kind]["n"]
        st = {
            "n": n, "pass": c["passed"], "pass_pct": _pct(c["passed"], n),
            "status": {"pass": c["pass"], "below_floor": c["below_floor"], "rejected": c["rejected"]},
            "fail_by_rule_records": {rn: c[f"rule_{rn}"] for rn in ("G-L1", "G-L2", "G-L3", "G-L4", "G-L5",
                                                                   "G-L6", "G-L7")},
            "fail_by_rule_lines": {rn: fail_lines.get(rn, 0) for rn in ("G-L1", "G-L2", "G-L3", "G-L4", "G-L5",
                                                                       "G-L6", "G-L7")},
            "aspect_missing": dict(asp_missing.most_common(12)),
            "words_median": _med(words), "support_median": _med(sups),
            "support_median_raw": _med(sups_raw), "support_mean": round(sum(sups) / n, 3),
            "invented_records": inv_records, "parsed": parsed,
            "only_gl2": only_gl2, "pass_if_gl2_waived": waive_gl2,
            "gl6_types": dict(l6_types),
            "timing": {"mean_s": mean_s, "median_s": _med(times), "p90_s": _p(times, 0.9),
                       "prompt_tokens_mean": round(sum(x for x in p_tok if x) / max(1, len([x for x in p_tok if x])), 0),
                       "out_tokens_mean": round(sum(x for x in o_tok if x) / max(1, len([x for x in o_tok if x])), 0),
                       "pred_per_s_median": _med(pred_s)},
            "extrapolation_hours": round(corpus * mean_s / 3600.0, 1), "corpus_n": corpus,
            "examples": dict(examples),
        }
        if kind == "system_knob":
            st["knob_layer_volatility_echo_agreement_pct"] = _pct(echo_agree, echo_total)
        out["by_kind"][kind] = st
    return out


def cmd_report(args):
    sample = json.load(open(SAMPLE_PATH))
    old = json.load(open(R68_JSON)) if os.path.exists(R68_JSON) else {}
    floors = G.load_floors()
    new_p = os.path.join(R69_ROOT, "2b", "records.jsonl")
    old_p = os.path.join(PP.PILOT_ROOT, "2b", "records.jsonl")
    # before: the 2-R68 2b records re-gated under v1.2 (rule effect only)
    out = {
        "meta": {"schema": "LINGUAL-short-span-v1", "round": "2-R69", "generated": _now(),
                 "script": "probes/lingual/short_span_pilot.py",
                 "gate_versions": list(G.GATE_VERSIONS), "rule_version": GATE_V12,
                 "prompts": {k: load_prompt(k)["prompt_id"] for k in KINDS},
                 "sample": sample["meta"],
                 "note": "same 100 item ids as 2-R68 (60 system_knob, 20 env_var, 20 config_path); "
                         "before = 2-R68 records (v1 prompts, span anchors, ling-gate-v1.1); "
                         "after = P-*-v2 prompts, block anchors, fields with n/a sentinel, ling-gate-v1.2"},
        "before_v11": {}, "after_v11": {}, "after_v12": {}, "rule_only_v12_on_r68": {},
        "prompt_anchor_only_v11_on_r69": {}, "excluded": {}}
    for m in ("2b", "4b"):
        if old.get("models", {}).get(m):
            bk = old["models"][m]["by_kind"]
            out["before_v11"][m] = {k: {kk: bk[k][kk] for kk in ("n", "pass_v11", "pass_v11_pct", "words_median",
                                                                  "support_median", "timing", "extrapolation")}
                                    for k in KINDS if k in bk}
        old_recs = os.path.join(PP.PILOT_ROOT, m, "records.jsonl")
        new_recs = os.path.join(R69_ROOT, m, "records.jsonl")
        if os.path.exists(new_recs):
            out["after_v12"][m] = summarise(m, GATE_V12, new_recs)
            out["after_v11"][m] = summarise(m, GATE_V11, new_recs)
        if os.path.exists(old_recs) and m == "4b":
            # rule-only counterfactual on the 2-R68 records (only the 3 kinds)
            tmp = os.path.join(R69_ROOT, "r68_records_tmp.jsonl")
            rows = [json.loads(l) for l in open(old_recs) if l.strip()]
            rows = [r for r in rows if r["kind"] in KINDS]
            with open(tmp, "w") as f:
                for r in rows:
                    f.write(json.dumps(r) + "\n")
            before = summarise(m, GATE_V12, tmp)
            out["rule_only_v12_on_r68"][m] = {k: {kk: v[kk] for kk in ("n", "pass", "pass_pct", "fail_by_rule_records",
                                                                       "aspect_missing", "support_median")}
                                              for k, v in before.get("by_kind", {}).items()}
            os.remove(tmp)
    # one-regeneration experiment (2-R44 loop) on the G-L2-only failures
    retry = {}
    for m in ("2b", "4b"):
        for tag in ("-greedy", "-t04"):
            p = os.path.join(R69_ROOT, m, f"retry{tag}.json")
            if not os.path.exists(p):
                continue
            rj = json.load(open(p))
            fl = collections.Counter()
            for row in rj["rows"]:
                fl[row["kind"]] += int(bool(row["pass"]))
            retry[f"{m}{tag}"] = {"n": rj["n"], "flipped": rj["flipped"], "flipped_by_kind": dict(fl),
                                  "temperature": rj.get("temperature"), "top_k": rj.get("top_k")}
    out["retry_one_regeneration"] = retry
    out["rule_changes_v12"] = [
        "G-L2 short-anchor leniency: anchor < 200 words -> a sentence with >= 3 content tokens is scored "
        "min(1.0, matched/(n_content-1)) (one unanchored content token forgiven); mean >= 0.80 and drop < 0.6 "
        "unchanged; sentences of 1-2 content tokens unchanged",
        "G-L2 evidence vocabulary: for a span-anchored asset the support anchor is the anchor block + the "
        "record's declared field values (kind, type, knob_kind, values, format, role, access, default, layer, "
        "volatility, evidence_tier) - the fields protocol 26 §4 gives the prompt",
        "G-L4 env_var: default_stated required only where the record's default or the anchor carries a default "
        "(strict default-stated test: 'default is X', 'defaults to X', 'default: X', 'if unset'); effect accepts "
        "the verb stems of audit.ENV_EFFECT (controlling, setting, specifying ...)",
        "G-L4 config_path: format required only where fields.format or the anchor carries it; role/access sentinel "
        "n/a",
        "G-L4 system_knob / option.description: a default is required only where the anchor states a default value "
        "(strict test), not where the anchor merely uses the word 'default' as an adjective",
        "G-L6: 'default is not stated' / 'default: n/a' / an article / a non-scalar field value ('[ ]', '{ }', a "
        "Kconfig block) is not a stated default; complex field defaults are not compared; role/access conflict is "
        "skipped when the declared value has no vocabulary row (runtime)",
        "P4 sentinels: a declared field equal to the n/a sentinel carries no value and does not make an aspect "
        "required",
    ]
    out["verdict"] = {
        "system_knob": {"produce_ready_4b": True, "pass_v12": (out["after_v12"].get("4b", {}).get("by_kind", {})
                                                               .get("system_knob", {}).get("pass_pct")),
                        "model": "4b", "prompt": "P-knob-v2", "gate": GATE_V12},
        "env_var": {"produce_ready_4b": False, "qualification": "ENVIRONMENT-block subset only (13/20); "
                                                                 "2B 7/13, 4B 4/13; 0/7 without a block",
                    "pass_v12": (out["after_v12"].get("4b", {}).get("by_kind", {}).get("env_var", {}).get("pass_pct"))},
        "config_path": {"produce_ready_4b": True, "qualification": "FILES-block anchors only (20/20 of the "
                                                                  "sample); 5.2 h for 5,943 records",
                        "pass_v12": (out["after_v12"].get("4b", {}).get("by_kind", {}).get("config_path", {}).get("pass_pct")),
                        "model": "4b", "prompt": "P-cfg-v2", "gate": GATE_V12},
    }
    # anchor diagnostics
    diag = {}
    for kind in KINDS:
        its = [x for x in sample["items"] if x["kind"] == kind]
        aw = [len(x["anchor"]["quote"].split()) for x in its]
        diag[kind] = {"n": len(its), "anchor_words_p10": _p(aw, 0.1), "anchor_words_median": _med(aw),
                      "anchor_words_p90": _p(aw, 0.9),
                      "anchor_methods": dict(collections.Counter(
                          (x.get("anchor") or {}).get("method", "t7-record") for x in its)),
                      "fields_non_na": {k: sum(1 for x in its if G.has_value(x["fields"].get(k)))
                                        for k in sorted({kk for x in its for kk in x["fields"]})}}
    out["sample_diagnostics"] = diag
    os.makedirs(os.path.dirname(OUT_JSON), exist_ok=True)
    json.dump(out, open(OUT_JSON, "w"), indent=1)
    print("wrote", OUT_JSON)
    for m in ("2b", "4b"):
        for tag in ("after_v11", "after_v12"):
            for kind, st in (out[tag].get(m) or {}).get("by_kind", {}).items():
                print(f"{tag:10s} {m} {kind:13s} n={st['n']:3d} pass={st['pass']:3d} ({st['pass_pct']}%) "
                      f"sup={st['support_median']} w={st['words_median']} s={st['timing']['mean_s']} "
                      f"h={st['extrapolation_hours']} fail={ {k: v for k, v in st['fail_by_rule_records'].items() if v} }")
    for m, v in out["rule_only_v12_on_r68"].items():
        for kind, st in v.items():
            print(f"rule_only_v12 {m} {kind:13s} pass={st['pass']}/{st['n']} sup={st['support_median']}")
    return out


def main():
    ap = argparse.ArgumentParser(description="2-R69 short-span re-pilot (knob/env/config)")
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("select")
    p = sub.add_parser("produce")
    p.add_argument("--model", required=True, choices=["2b", "4b"])
    p.add_argument("--port", type=int, default=None)
    p.add_argument("--kinds", default="")
    p.add_argument("--limit", type=int, default=0)
    sub.add_parser("report")
    a = ap.parse_args()
    if a.cmd == "select":
        cmd_select(a)
    elif a.cmd == "produce":
        cmd_produce(a)
    elif a.cmd == "report":
        cmd_report(a)


if __name__ == "__main__":
    main()
