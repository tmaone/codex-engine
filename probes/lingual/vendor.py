#!/usr/bin/env python3
"""probes/lingual/vendor.py — anchored lingual vendor produce (protocol 26, 2-R44 pilot).

Subjects are records of the rebuilt card store and the system-knob index:
  * option.description  — option records referenced by LINGUAL-cases.json (host-specific)
  * system_knob         — knobs of LINGUAL-system.json with a man 5 anchor
  * card.description    — a small card-level slice (P-desc-card, 12k window)

Each asset is written as the protocol 26 §2 record: text, anchor (file/span/quote),
evidence, fields, aspects, metrics (words, sentence support, invented terms),
gate (G-L1..G-L6), producer, release. The produce is resumable: records already in
the release jsonl are skipped.

Usage:
  python3 probes/lingual/vendor.py subjects
  python3 probes/lingual/vendor.py produce [--n 50] [--tag timing] [--kinds option,knob,card]
  python3 probes/lingual/vendor.py gate    # re-gate the stored records
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import sys
import time
import urllib.request

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(REPO, "probes", "graph"))
sys.path.insert(0, os.path.join(REPO, "eval"))
import roff  # noqa: E402
import desc_lib as DL  # noqa: E402
import audit as AU  # noqa: E402  (probes/lingual/audit.py)

CARDS = os.path.join(REPO, "data", "cards")
PROG = os.path.join(REPO, "data", "programs")
CASES = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "LINGUAL-cases.json")
SYSTEM = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "LINGUAL-system.json")
OUT = os.path.join(REPO, "data", "lingual")
RELEASE = os.environ.get("LINGUAL_RELEASE", "2026-12-25.1")
SERVER = os.environ.get("LINGUAL_SERVER", "http://127.0.0.1:8092")
MODEL = "qwen4-35b-a3b-iq2_s"
SNAP = {"macos-27.3": "macos-27.3-arm64-2026-12-23", "ubuntu-26.04": "ubuntu-26.04-arm64-2026-12-23"}
if os.path.join(REPO, "harvest") not in sys.path:
    sys.path.insert(0, os.path.join(REPO, "harvest"))
import snapselect as _SS  # noqa: E402  (2-R60: follow the live store)
SNAP = _SS.resolve_store_snaps(CARDS, SNAP)
GATE_VERSION = "ling-gate-v1"
FLOORS = json.load(open(os.path.join(REPO, "docs", "2-research", "data", "program-surface",
                                     "LINGUAL-floors.json")))


# --------------------------------------------------------------------------- subjects
def find_option(host, prog, form):
    snap = SNAP.get(host)
    if not snap:
        return None
    p = os.path.join(CARDS, snap, prog, "card.json")
    if not os.path.exists(p):
        return None
    c = json.load(open(p))
    for o in c["options"]["value"]:
        if any(f["form"] == form for f in o["forms"]):
            return snap, c, o
    return None


def read_span(snap, file, a, b):
    path = os.path.join(PROG, snap, file)
    if not os.path.exists(path):
        return ""
    if "/man/" in file or file.startswith("man/"):
        try:
            pg = roff.ManPage(roff.read_text(path), path=path)
            t, _ = pg.render(a, b)
            return re.sub(r"\s+", " ", t).strip()
        except Exception:
            return ""
    lines = roff.read_text(path).splitlines()
    return re.sub(r"\s+", " ", " ".join(lines[max(0, a - 1):b])).strip()


def _source_quote(snap, kind, file, a, b):
    q = read_span(snap, file, a, b)
    if len(q) < 60:  # a tag-only span: extend into the description that follows
        q2 = read_span(snap, file, a, b + 4)
        if len(q2) > len(q):
            q, b = q2, b + 4
    return q, b


def option_subject(host, prog, form):
    r = find_option(host, prog, form)
    if not r:
        return None
    snap, c, o = r
    anchors = []
    for s in (o["provenance"].get("sources") or []):
        q, b2 = _source_quote(snap, s["kind"], s["file"], s["span"][0], s["span"][1])
        if q:
            anchors.append({"kind": s["kind"], "file": s["file"], "span": [s["span"][0], b2],
                            "sha256": s.get("sha256"), "quote": q[:1400]})
    if not anchors:
        return {"subject": {"type": "option", "id": f"opt:{prog}:{form}@{host}", "program": prog, "host": host},
                "host": host, "snapshot": snap, "program": prog, "form": form, "error": "no_anchor"}
    # the anchor is the longest man span when present, else the longest quote
    anchors.sort(key=lambda a: (0 if a["kind"] == "man" else 1, -len(a["quote"])))
    anchor = anchors[0]
    fields = {"forms": [f["form"] for f in o["forms"]], "setting": o.get("setting"), "arity": o.get("arity"),
              "value_kind": ((o.get("value") or {}).get("kind")), "value_name": (o.get("value") or {}).get("name"),
              "enum_values": (o.get("value") or {}).get("enum_values"), "label": o.get("label")}
    return {"subject": {"type": "option", "id": f"opt:{prog}:{form}@{host}", "program": prog, "host": host},
            "host": host, "snapshot": snap, "program": prog, "form": form, "fields": fields,
            "anchor": anchor, "evidence": anchors[:3], "deterministic": o.get("description", ""),
            "kind": "option.description",
            "min": 6, "target": 14, "max": 40}


def find_man5(page, snap_pref):
    """Locate `page` (name(sec)) in the preferred family: os/man and the program's own man dir."""
    fam = SNAP["macos-27.3"] if snap_pref == "macos" else SNAP["ubuntu-26.04"]
    m = re.match(r"^(.+)\((\w+)\)$", page)
    if not m:
        return None
    name, sec = m.group(1), m.group(2)
    base = os.path.join(PROG, fam)
    dirs = [os.path.join(base, "os", "man", f"man{sec}"),
            os.path.join(base, "programs", name, "man", f"man{sec}")]
    pat = re.compile(rf"^{re.escape(name)}\.{re.escape(sec)}(\.|$)")
    for d in dirs:
        if os.path.isdir(d):
            for f in sorted(os.listdir(d)):
                if pat.match(f):
                    return os.path.join(d, f)
    # any program's man dir of that section (env vars documented in a program page)
    pdir = os.path.join(base, "programs")
    if os.path.isdir(pdir):
        for prog in sorted(os.listdir(pdir)):
            d = os.path.join(pdir, prog, "man", f"man{sec}")
            if os.path.isdir(d):
                for f in sorted(os.listdir(d)):
                    if pat.match(f):
                        return os.path.join(d, f)
    return None


def knob_anchor(knob, page, snap_pref):
    """Find the man page of a knob in the preferred family and return its NAME + best paragraph."""
    fam = SNAP["macos-27.3"] if snap_pref == "macos" else SNAP["ubuntu-26.04"]
    p = find_man5(page, snap_pref)
    if not p:
        return None
    txt = roff.read_text(p)
    pg = roff.ManPage(txt, nm=page.split("(")[0], path=p)
    name, lmap = pg.name_line()
    sec = pg.section("DESCRIPTION") or pg.section("ENVIRONMENT") or pg.section("NAME")
    body = ""
    if sec:
        t, lm = pg.render(sec[0], sec[1])
        body = re.sub(r"\s+", " ", t).strip()
    key = os.path.basename(knob).lstrip(".") or knob
    if knob.startswith("kern.") or ("." in knob and "/" not in knob and not knob.startswith("com.")):
        key = knob.split(".")[-1]
    raw_paras = re.split(r"\.(?:PP|IP|TP|br|sp)\b", "\n".join(pg.lines[sec[0] - 1:sec[1]])) if sec else []
    best = ""
    if sec:
        # paragraph line ranges inside the section, rendered through the same roff renderer as the cards
        bounds = [sec[0] - 1]
        for i in range(sec[0], sec[1] + 1):
            s2 = pg.lines[i - 1]
            if re.match(r"^\.(PP|IP|TP|br|sp|HP|TQ)\b", s2) or s2.startswith((".PP", ".IP", ".TP")):
                bounds.append(i - 1)
        bounds.append(sec[1])
        bounds = sorted(set(bounds))
        for a, b in zip(bounds, bounds[1:]):
            if b <= a:
                continue
            try:
                t, _ = pg.render(a, b)
            except Exception:
                continue
            r = re.sub(r"\s+", " ", t).strip()
            if key and key.lower() in r.lower() and len(r) > len(best) and len(r) < 1400:
                best = r
    quote = (name + ". " if name else "") + (best[:900] if best else body[:900])
    return {"kind": "man5-paragraph", "file": os.path.relpath(p, os.path.join(PROG, fam)).replace("\\", "/"),
            "page": page, "quote": re.sub(r"\s+", " ", quote).strip()[:1100],
            "sha256": hashlib.sha256(txt.encode()).hexdigest()}


def knob_subjects():
    sd = json.load(open(SYSTEM))
    out = []
    for k in sd["knobs"]:
        knob = k["knob"]
        host_pref = {"macos": "macos", "ubuntu": "ubuntu"}
        anchors = []
        for fam, doc in (k.get("doc") or {}).items():
            page = (doc or {}).get("page")
            name_desc = (doc or {}).get("name_desc") or ""
            if page:
                a = knob_anchor(knob, page, fam)
                if a:
                    anchors.append(dict(a, family=fam, name_desc=name_desc))
        if not anchors:
            out.append({"subject": {"type": "knob", "id": f"knob:{knob}", "program": None, "host": "both"},
                        "kind": "system_knob", "knob": knob, "knob_kind": k.get("kind"),
                        "documented": bool(k.get("documented")), "error": "no_anchor"})
            continue
        anchors.sort(key=lambda a: (0 if a["family"] == "macos" else 1, -len(a["quote"])))
        out.append({"subject": {"type": "knob", "id": f"knob:{knob}", "program": None, "host": "both"},
                    "kind": "system_knob", "knob": knob, "knob_kind": k.get("kind"),
                    "documented": True, "host": anchors[0]["family"],
                    "snapshot": SNAP["macos-27.3"] if anchors[0]["family"] == "macos" else SNAP["ubuntu-26.04"],
                    "fields": {"knob": knob, "kind": k.get("kind"), "layer": None, "volatility": None,
                               "evidence_tier": "T1" if anchors[0]["family"] == "macos" else "T1"},
                    "anchor": anchors[0], "evidence": anchors[:2],
                    "min": 8, "target": 25, "max": 60})
    return out


def case_option_subjects():
    d = json.load(open(CASES))
    seen, out = set(), []
    for c in d["cases"]:
        exp = c.get("expected") or {}
        prog = exp.get("program")
        if not prog:
            continue
        hosts = list(SNAP) if c["host"] == "both" else [c["host"]]
        for f in exp.get("option_forms") or []:
            for h in hosts:
                key = (h, prog, f)
                if key in seen:
                    continue
                s = option_subject(h, prog, f)
                if s is None:
                    continue
                seen.add(key)
                s["case_ids"] = [c["id"]]
                s["group"] = c.get("group")
                out.append(s)
            # record cases that reference a form absent on every named host (record gap)
    return out


def card_slice(names=("ls", "tar", "sed", "sysctl"), host="ubuntu-26.04"):
    snap = SNAP[host]
    out = []
    for name in names:
        p = os.path.join(CARDS, snap, name, "card.json")
        if not os.path.exists(p):
            continue
        c = json.load(open(p))
        d = c["description"]["value"]
        srcs = c["description"]["provenance"]["sources"] or []
        rel = srcs[0]["file"] if srcs else ""
        doc = d.get("text", "")
        # the 12k-char document window (protocol 26 P-desc-card): the man page rendered, else the card text
        mpath = os.path.join(PROG, snap, rel) if rel else ""
        if rel and os.path.exists(mpath) and "/man/" in rel:
            t = roff.read_text(mpath)
            pg = roff.ManPage(t, nm=name, path=mpath)
            txt, _ = pg.render(1, len(pg.lines))
            if len(txt) > len(doc):
                doc = txt
                for secname in ("DESCRIPTION", "SYNOPSIS"):
                    s = pg.section(secname)
                    if s:
                        t2, _ = pg.render(*s)
                        if len(t2) > 400:
                            doc = t2 + "\n\n" + doc
                            break
        out.append({"subject": {"type": "program", "id": f"prog:{name}", "program": name, "host": host},
                    "kind": "card.description", "host": host, "snapshot": snap, "program": name,
                    "available_words": d.get("available_words"), "document": doc[:12000],
                    "anchor": {"kind": "document-window", "file": rel, "quote": doc[:12000]},
                    "fields": {"name": name, "available_words": d.get("available_words")},
                    "min": 400, "target": min(max(int(round(d.get("available_words", 0) / 100.0)) * 100, 400), 1000),
                    "max": 1000})
    return out


# --------------------------------------------------------------------------- prompts (P-* v1)
NO_EXTRA = ("Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not "
            "state. Name option forms and literals exactly as the anchor spells them. If the anchor does not "
            "state a default, a precedence or an interaction, do not mention one.")
JSON_SHAPE = 'Reply with one JSON object and nothing else: {"text": "<the description>", "claims": [{"sentence": "<one sentence of the text>", "quote": "<the words of the anchor that support it>"}]}'


def prompt_option(s):
    f = s["fields"]
    val = f"{f.get('value_kind') or ('value' if f.get('arity') not in (None, 'nullary') else 'none')}"
    user = (f"Option forms: {', '.join(f['forms'])}\n"
            f"Setting: {f.get('setting')}; arity: {f.get('arity')}; value: {f.get('value_name') or val}\n"
            f"Anchor (verbatim from the manual):\n<<<\n{s['anchor']['quote']}\n>>>\n\n"
            f"Write {s['target']} words (at most {s['max']}) describing what the option does: start with a verb, "
            f"state the value kind if it takes a value, the default if the anchor states one, and any interaction "
            f"the anchor states. No lists, no markdown.\n{JSON_SHAPE}")
    return sys_prompt("command-line option", "P-desc-opt-v1", user)


def prompt_knob(s):
    user = (f"Knob: {s['knob']} ({s.get('knob_kind')})\n"
            f"Anchor (verbatim from the manual page):\n<<<\n{s['anchor']['quote']}\n>>>\n\n"
            f"Write {s['target']} words (at most {s['max']}) saying what the knob is for, its type or units and "
            f"its layer or file format if the anchor states them. No lists, no markdown.\n{JSON_SHAPE}")
    return sys_prompt("system configuration file, environment variable or kernel knob", "P-knob-v1", user)


def prompt_card(s):
    doc = s["document"][:12000]
    user = (f"Program: {s['program']}\nDocument (first 12,000 characters):\n<<<\n{doc}\n>>>\n\n"
            f"Write about {min(s['target'], 480)} words (at least {s['min']}, at most {s['max']}) describing the "
            f"program: purpose first, then the "
            f"mechanism and scope, the named options that matter, inputs and outputs, and any caveats the "
            f"document states. No lists, no markdown, no heading.\n{JSON_SHAPE}")
    return sys_prompt("program from its manual page", "P-desc-card-v1", user)


def sys_prompt(what, pid, user):
    system = (f"You write the description of one {what} for a documentation record. Do not reason step by "
              f"step; answer immediately. {NO_EXTRA}")
    return ("<|im_start|>system\n" + system + "<|im_end|>\n<|im_start|>user\n" + user +
            "<|im_end|>\n<|im_start|>assistant\n\n\n"), pid


# --------------------------------------------------------------------------- model call
CLAIM = {"type": "object", "additionalProperties": False, "required": ["sentence", "quote"],
         "properties": {"sentence": {"type": "string", "maxLength": 300},
                        "quote": {"type": "string", "maxLength": 300}}}


def out_schema(max_text=400, max_claims=6):
    return {"type": "object", "additionalProperties": False, "required": ["text", "claims"],
            "properties": {"text": {"type": "string", "maxLength": max_text},
                           "claims": {"type": "array", "maxItems": max_claims, "items": CLAIM}}}


def llm(prompt, n_predict=220, schema=None):
    body = {"prompt": prompt, "n_predict": n_predict, "temperature": 0, "top_k": 1, "seed": 42,
            "cache_prompt": False, "stop": ["<|im_end|>", "\n\n\n"]}
    if schema:
        body["json_schema"] = schema
    req = urllib.request.Request(SERVER + "/completion", data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"})
    t0 = time.perf_counter()
    with urllib.request.urlopen(req, timeout=900) as r:
        d = json.load(r)
    wall = time.perf_counter() - t0
    return d.get("content", ""), {"wall_s": round(wall, 2), "n_prompt": d.get("tokens_evaluated"),
                                  "n_out": d.get("tokens_predicted")}


def parse_json(text):
    t = (text or "").strip()
    for pat in (r"\{.*\}",):
        m = re.search(pat, t, re.S)
        if m:
            try:
                d = json.loads(m.group(0))
                if isinstance(d, dict) and isinstance(d.get("text"), str):
                    return d
            except Exception:
                continue
    return None


# --------------------------------------------------------------------------- gate G-L1..G-L6
def literals_in(text):
    out = []
    for m in AU.LITERAL.finditer(text or ""):
        t = m.group(0).rstrip(".,;:)")
        out.append(t)
    return out


def verb_initial(text):
    """Action verb aspect: the first verb is at the start, or an adverb ('Recursively copies') precedes it."""
    if AU.starts_with_verb(text):
        return True
    toks = re.findall(r"[A-Za-z][A-Za-z-]*", text or "")[:4]
    for t in toks[1:]:
        if AU.starts_with_verb(t):
            return True
        if not t.lower().endswith("ly"):
            break
    return False


def gate(s, text, anchor_text, kind):
    words = len(re.findall(r"\S+", text or ""))
    res = {"rule_version": GATE_VERSION, "failures": []}
    # G-L1 length
    below = words < s["min"]
    above = words > s["max"]
    if below:
        res["failures"].append(f"G-L1 below_floor ({words} < {s['min']})")
    if above:
        res["failures"].append(f"G-L1 above_cap ({words} > {s['max']})")
    # G-L2 support (strict, per sentence; sentences < 0.6 dropped before the mean)
    doc_tok, doc_stem = DL.token_sets(anchor_text)
    sents = [x.strip() for x in re.split(r"(?<=[.!?])\s+", text or "") if x.strip()]
    scored, scored_l = [], []
    for sent in sents:
        r = DL.sentence_support(sent, doc_tok, doc_stem)
        if r is None:
            continue
        scored.append((sent, r["strict"]))
        scored_l.append((sent, r["loose"]))
    kept = [(x, v) for x, v in scored if v >= 0.6]
    mean_sup = round(sum(v for _, v in kept) / len(kept), 3) if kept else 0.0
    kept_l = [(x, v) for x, v in scored_l if v >= 0.6]
    loose_sup = round(sum(v for _, v in kept_l) / len(kept_l), 3) if kept_l else 0.0
    res["metrics_loose_support"] = loose_sup
    if kept and len(kept) < len(scored):
        text = " ".join(x for x, _ in kept)
    if mean_sup < 0.80:
        res["failures"].append(f"G-L2 support {mean_sup} < 0.80")
    # G-L3 closed world: literals must occur in the anchor (or be the record's own forms)
    low = anchor_text.lower()
    forms = {f.lower() for f in (s.get("fields", {}).get("forms") or [])} | {s.get("knob", "").lower()}
    invented = []
    for lit in literals_in(text):
        if lit.lower() in low or lit.lower() in forms or lit.lstrip("-").lower() in low:
            continue
        invented.append(lit)
    if invented:
        res["failures"].append(f"G-L3 invented {invented[:5]}")
    # G-L4 aspects
    aspects = {}
    if kind == "option.description":
        aspects["action_verb"] = verb_initial(text)
        if not aspects["action_verb"]:
            res["failures"].append("G-L4 aspect action_verb")
        valued = s["fields"].get("arity") not in (None, "nullary")
        if valued:
            aspects["value_kind"] = bool(AU.VALUE_KIND.search(text or ""))
            if not aspects["value_kind"]:
                res["failures"].append("G-L4 aspect value_kind")
        if AU.DEFAULT.search(anchor_text or ""):
            aspects["default"] = bool(AU.DEFAULT.search(text or ""))
            if not aspects["default"]:
                res["failures"].append("G-L4 aspect default")
        if AU.INTERACTION.search(anchor_text or ""):
            aspects["interaction"] = bool(AU.INTERACTION.search(text or ""))
            if not aspects["interaction"]:
                res["failures"].append("G-L4 aspect interaction")
        if literals_in(text):
            aspects["literal"] = True
    elif kind == "system_knob":
        aspects["meaning"] = bool(AU.ENV_EFFECT.search(text or "") or AU.CONFIG_WHAT_READ.search(text or "")
                                  or re.search(r"\b(is|are)\b", text or ""))
        aspects["type"] = bool(AU.ENV_TYPE.search(text or "") or AU.CONFIG_FORMAT.search(text or "")
                               or re.search(r"\b(format|file|line|key|entry|directory)\b", text or "", re.I))
        if not aspects["meaning"]:
            res["failures"].append("G-L4 aspect meaning")
    else:
        aspects["purpose"] = bool(AU.starts_with_verb(text) or re.search(r"\b(is|are|reads|writes|lists|prints)\b", text or ""))
    # G-L5 no template
    if s.get("deterministic") and text and text.strip() == s["deterministic"].strip():
        res["failures"].append("G-L5 template/duplicate of deterministic text")
    # G-L6 declared-field agreement: a value kind claimed must be the record's kind when recorded
    if kind == "option.description" and s["fields"].get("value_kind") and not AU.VALUE_KIND.search(text or ""):
        res["failures"].append("G-L6 declared value kind missing in text")
    res["pass"] = len(res["failures"]) == 0
    res["below_floor"] = below
    res["above_cap"] = above
    res["aspects"] = aspects
    res["metrics"] = {"words": words, "chars": len(text or ""), "sentences": len(sents),
                      "mean_sentence_support": mean_sup,
                      "mean_sentence_support_loose": loose_sup,
                      "sentences_ge_08": round(sum(1 for _, v in scored if v >= 0.8) / max(1, len(scored)), 3),
                      "invented_terms": invented, "literals": sorted(set(literals_in(text))),
                      "literal_support": 1.0 if not invented else 0.0}
    # gate v1.1-record (2-R44): stemmed support at record level + verb within the first words. Reported
    # beside the strict rule; see 2-R44 §4 — the strict rule is calibrated on 400-word documents.
    f11 = [x for x in res["failures"] if not x.startswith("G-L2") and not x.startswith("G-L4 aspect action_verb")]
    if loose_sup < 0.80:
        f11.append(f"G-L2v11 loose support {loose_sup} < 0.80")
    res["v11_pass"] = len(f11) == 0
    res["v11_failures"] = f11
    return text, res


# --------------------------------------------------------------------------- produce
def rel_dir():
    d = os.path.join(OUT, "releases", RELEASE, "records")
    os.makedirs(d, exist_ok=True)
    return d


def record_id(s, kind):
    t = s["subject"]["type"]
    if t == "option" and s.get("form"):
        sub = f"opt-{s['program']}-{s['form']}-{s['host']}".replace("/", "_").replace(":", "_")
    elif t == "knob":
        sub = "knob-" + re.sub(r"[^A-Za-z0-9._-]+", "_", s["knob"])
    elif t == "program":
        sub = f"prog-{s['program']}-{s['host']}".replace("/", "_")
    else:
        sub = s["subject"]["id"].replace(":", "-").replace("/", "_")
    return f"ling:{s.get('snapshot', 'both')}/{sub}/{kind}/r1"


def done_ids():
    d = rel_dir()
    out = set()
    for fn in os.listdir(d):
        if fn.endswith(".jsonl"):
            for l in open(os.path.join(d, fn)):
                try:
                    out.add(json.loads(l)["record_id"])
                except Exception:
                    pass
    return out


def append_record(kind, rec):
    with open(os.path.join(rel_dir(), f"{kind}.jsonl"), "a") as f:
        f.write(json.dumps(rec, ensure_ascii=False) + "\n")


def produce_one(s):
    kind = s["kind"]
    rid = record_id(s, kind)
    if kind == "option.description":
        prompt, pid = prompt_option(s)
        n_predict, schema = 300, out_schema(320, 4)
    elif kind == "system_knob":
        prompt, pid = prompt_knob(s)
        n_predict, schema = 320, out_schema(600, 6)
    else:
        prompt, pid = prompt_card(s)
        n_predict, schema = 2200, {"type": "object", "additionalProperties": False, "required": ["text"],
                                   "properties": {"text": {"type": "string", "maxLength": 3600}}}
    log = {"attempts": []}
    text, res, out_txt = None, None, ""
    for attempt in (1, 2):
        out_txt, tinfo = llm(prompt, n_predict=n_predict, schema=schema)
        log["attempts"].append(tinfo)
        d = parse_json(out_txt)
        if d and d.get("text"):
            text = d["text"].strip()
            anchor_text = s["anchor"]["quote"] if kind != "card.description" else s["document"]
            text2, res = gate(s, text, anchor_text, kind)
            if res["v11_pass"]:
                text = text2
                break
            # regenerate once naming the failing sentence (gate v1.1-record failures, 2-R44 §4)
            if attempt == 1:
                prompt = prompt + ("\n\nYour previous answer failed the gate: " + "; ".join(res["v11_failures"]) +
                                   ". Rewrite it, stating only what the anchor states and dropping the failing "
                                   "sentence.")
        else:
            res = {"rule_version": GATE_VERSION, "pass": False, "failures": ["unparseable JSON"],
                   "below_floor": False, "above_cap": False, "aspects": {}, "metrics": {}}
            if attempt == 1:
                prompt = prompt + "\n\nYour previous answer was not a JSON object. Reply with the JSON object only."
    if not text:
        text = s.get("deterministic") or ""
    pass_ = bool(res and res.get("pass"))
    v11 = bool((res or {}).get("v11_pass"))
    extractive = s.get("deterministic") or ""
    if not extractive and kind == "system_knob":
        extractive = (s["anchor"].get("quote") or "").strip()
    if not extractive and kind == "card.description":
        extractive = (s.get("document") or "")[:1000]
    adopted = "synth" if pass_ else ("synth-v11" if v11 else "extractive")
    rec = {
        "record_id": rid, "kind": kind, "subject": s["subject"], "snapshot": s.get("snapshot"),
        "text": text, "text_extractive": extractive[:1200], "adopted": adopted, "lang": "en",
        "anchor": {"kind": s["anchor"].get("kind"), "file": s["anchor"].get("file"),
                   "span": s["anchor"].get("span"), "quote": (s["anchor"].get("quote") or "")[:400]},
        "evidence": [{"kind": e.get("kind"), "file": e.get("file"), "span": e.get("span"),
                      "sha256": e.get("sha256"), "quote": (e.get("quote") or "")[:300]} for e in (s.get("evidence") or [])],
        "fields": s.get("fields") or {},
        "aspects": (res or {}).get("aspects", {}),
        "metrics": (res or {}).get("metrics", {}),
        "gate": {"rule_version": GATE_VERSION, "pass": pass_, "failures": (res or {}).get("failures", []),
                 "v11_pass": v11, "v11_failures": (res or {}).get("v11_failures", [])},
        "floor": {"min": s["min"], "target": s["target"], "max": s["max"],
                  "below_floor": bool((res or {}).get("below_floor")), "above_cap": bool((res or {}).get("above_cap"))},
        "producer": {"method": "synth", "model": MODEL, "recipe": "2-R42 §4.4 recipe (wired limit 13824)",
                     "prompt_id": pid, "params": {"temperature": 0, "seed": 42},
                     "n_predict": n_predict, "tokens": {"prompt": log["attempts"][-1].get("n_prompt"),
                                                        "out": log["attempts"][-1].get("n_out")},
                     "latency_s": log["attempts"][-1].get("wall_s"), "attempts": len(log["attempts"]),
                     "total_wall_s": round(sum(a.get("wall_s", 0) for a in log["attempts"]), 2)},
        "release": {"id": RELEASE, "built_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "supersedes": None},
        "review": {"status": "auto-accepted" if pass_ else "needs_review", "by": f"lingual/{GATE_VERSION}",
                   "at": time.strftime("%Y-%m-%d")},
        "text_sha256": hashlib.sha256((text or "").encode()).hexdigest(),
        "raw_output_head": (out_txt or "")[:200],
    }
    append_record(kind, rec)
    return rec


def cmd_subjects():
    opts = case_option_subjects()
    knobs = knob_subjects()
    cards = card_slice()
    doc = {"options": opts, "knobs": knobs, "cards": cards}
    os.makedirs(OUT, exist_ok=True)
    p = os.path.join(OUT, "subjects.json")
    json.dump(doc, open(p, "w"), indent=1)
    print(json.dumps({"options": len(opts), "options_with_anchor": sum(1 for x in opts if not x.get("error")),
                      "knob_subjects": len(knobs), "knobs_with_anchor": sum(1 for x in knobs if not x.get("error")),
                      "cards": len(cards), "path": p}, indent=1))
    return doc


def load_subjects():
    return json.load(open(os.path.join(OUT, "subjects.json")))


def cmd_produce(n=0, tag="", kinds=("option", "knob", "card")):
    subj = load_subjects()
    items = []
    if "option" in kinds:
        items += [s for s in subj["options"] if not s.get("error")]
    if "knob" in kinds:
        items += [s for s in subj["knobs"] if not s.get("error")]
    if "card" in kinds:
        items += subj["cards"]
    have = done_ids()
    todo = [s for s in items if record_id(s, s["kind"]) not in have]
    if n:
        # timing probe: stratified (options first, then knobs) — deterministic sample by index
        step = max(1, len(todo) // n)
        todo = todo[::step][:n]
    t0 = time.time()
    recs = []
    for i, s in enumerate(todo, 1):
        try:
            r = produce_one(s)
        except Exception as e:
            print("ERR", s["subject"]["id"], repr(e)[:200], flush=True)
            continue
        recs.append(r)
        print(f"{i}/{len(todo)} {r['record_id']} pass={r['gate']['pass']} words={r['metrics'].get('words')} "
              f"sup={r['metrics'].get('mean_sentence_support')} inv={len(r['metrics'].get('invented_terms') or [])} "
              f"s={r['producer']['latency_s']} att={r['producer']['attempts']} "
              f"{';'.join(r['gate']['failures'])[:70]}", flush=True)
    wall = time.time() - t0
    out = {"n": len(recs), "wall_s": round(wall, 1),
           "s_per_record": round(wall / max(1, len(recs)), 2),
           "pass": sum(1 for r in recs if r["gate"]["pass"]),
           "below_floor": sum(1 for r in recs if r["floor"]["below_floor"]),
           "mean_support": round(sum((r["metrics"].get("mean_sentence_support") or 0) for r in recs) / max(1, len(recs)), 3),
           "invented_total": sum(len(r["metrics"].get("invented_terms") or []) for r in recs),
           "prompt_tokens": sum((r["producer"]["tokens"].get("prompt") or 0) for r in recs),
           "out_tokens": sum((r["producer"]["tokens"].get("out") or 0) for r in recs)}
    print(json.dumps(out, indent=1), flush=True)
    if tag:
        json.dump(out, open(os.path.join(OUT, f"timing-{tag}.json"), "w"), indent=1)
    return out


def cmd_regate():
    """Re-run the gate over the stored records with the current gate code (no model call)."""
    subj = load_subjects()
    by_id = {}
    for s in subj["options"] + subj["knobs"] + subj["cards"]:
        if not s.get("error"):
            by_id[record_id(s, s["kind"])] = s
    d = rel_dir()
    out = []
    for fn in sorted(os.listdir(d)):
        if not fn.endswith(".jsonl"):
            continue
        rows = [json.loads(l) for l in open(os.path.join(d, fn))]
        changed = 0
        for r in rows:
            s = by_id.get(r["record_id"])
            if not s:
                continue
            kind = s["kind"]
            anchor_text = s["anchor"]["quote"] if kind != "card.description" else s["document"]
            text2, res = gate(s, r.get("text") or "", anchor_text, kind)
            r["gate"] = {"rule_version": GATE_VERSION, "pass": res["pass"], "failures": res["failures"],
                         "v11_pass": res["v11_pass"], "v11_failures": res["v11_failures"]}
            r["metrics"] = res["metrics"]
            r["aspects"] = res["aspects"]
            r["floor"] = {"min": s["min"], "target": s["target"], "max": s["max"],
                          "below_floor": res["below_floor"], "above_cap": res["above_cap"]}
            r["adopted"] = "synth" if res["pass"] else ("synth-v11" if res["v11_pass"] else "extractive")
            ext = r.get("text_extractive") or s.get("deterministic") or ""
            if not ext and kind == "system_knob":
                ext = (s["anchor"].get("quote") or "").strip()
            if not ext and kind == "card.description":
                ext = (s.get("document") or "")[:1000]
            r["text_extractive"] = ext[:1200]
            r["review"]["status"] = "auto-accepted" if res["pass"] else (
                "auto-accepted-v11" if res["v11_pass"] else "needs_review")
            changed += 1
        with open(os.path.join(d, fn), "w") as f:
            for r in rows:
                f.write(json.dumps(r, ensure_ascii=False) + "\n")
        out.append((fn, len(rows), changed))
    print(json.dumps({"regate": out}))


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["subjects", "produce", "gate", "regate"])
    ap.add_argument("--n", type=int, default=0)
    ap.add_argument("--tag", default="")
    ap.add_argument("--kinds", default="option,knob,card")
    a = ap.parse_args()
    if a.cmd == "subjects":
        cmd_subjects()
    elif a.cmd == "produce":
        cmd_produce(a.n, a.tag, tuple(a.kinds.split(",")))
    elif a.cmd == "regate":
        cmd_regate()
    else:
        print("use gate in eval/out; see LINGUAL-pilot.json")
