#!/usr/bin/env python3
"""Deterministic query sets J1-J5 for the 2-R47 part-2 embedding benchmark.

Implements the generators of EMB-bmark.json -> query_sets / generators as far as the
committed data supports them, with name-leakage checks:

  J1 program selection   RUNTIME 54 (status ok) + LINGUAL 44 + G1 200 (synopsis->program) + G1h 40 authored
  J2 label/option        G2a 120 (description clause) + G2b 80 (label words) + G2c 50 (form -> label)
                         (the 2-R39 24-query battery is an exact-key graph battery, not option retrieval: omitted)
  J3 docs                G3a 200 (title tail) + G3b 120 (summary sentence) + G3c 60 (key pages) + LINGUAL 74 knobs
  J4 config/env          G4a 150 (config desc -> path) + G4b 150 (env desc -> var) + G4c 40 (which program reads X)
  J5 host split          G5a 100 (operations with cross-host form differences) + G5b 40 (sparse-resolution ops)
  J6 multilingual        NOT BUILT: 5,884 locale pages are not parsed (2-R45 S6 gate)

Output: data/emb/qsents.jsonl (one query per line, frozen by sha256 printed at the end).
"""
from __future__ import annotations

import collections
import hashlib
import json
import os
import random
import re
import sqlite3
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import corpus as C  # noqa: E402

REPO = C.REPO
P = C.D
OUT = os.path.join(C.EMB_DIR, "qsents.jsonl")
SEED = 47


def words(s):
    return len(s.split())


def has_name(text, name):
    n = name.lower()
    if len(n) < 2:
        return False
    t = text.lower()
    return re.search(r"(?<![a-z0-9])" + re.escape(n) + r"(?![a-z0-9])", t) is not None


FORM_RE = re.compile(r"(^|\s)--?[A-Za-z]")


def first_clause(s, nwords=14):
    s = re.split(r"[;.]", s)[0]
    ws = s.split()
    return " ".join(ws[:nwords]).strip(" ,:")


# --------------------------------------------------------------------------- authored G1h
G1H = [
    ("count the number of lines in a file", "wc"),
    ("print the last few lines of a file", "tail"),
    ("show the first lines of a file", "head"),
    ("show what a process has open", "lsof"),
    ("see which ports are listening", "ss"),
    ("show the network connections a host has open", "netstat"),
    ("show how much disk space each directory uses", "du"),
    ("show free space on mounted filesystems", "df"),
    ("search for files by name under a directory", "find"),
    ("print lines matching a pattern", "grep"),
    ("replace text in a stream", "sed"),
    ("print fields from a text stream", "awk"),
    ("sort lines of text", "sort"),
    ("remove duplicate lines from sorted input", "uniq"),
    ("extract columns from each line", "cut"),
    ("translate or delete characters in a stream", "tr"),
    ("build a command line from standard input", "xargs"),
    ("archive and extract files", "tar"),
    ("compress a file", "gzip"),
    ("change file permissions", "chmod"),
    ("change file ownership", "chown"),
    ("create a symbolic link", "ln"),
    ("show file status information", "stat"),
    ("identify the type of a file", "file"),
    ("locate the path of a command", "which"),
    ("report a snapshot of running processes", "ps"),
    ("send a signal to a process", "kill"),
    ("show memory usage", "free"),
    ("print system information", "uname"),
    ("show or set the system hostname", "hostname"),
    ("print the user identity", "id"),
    ("print or set the system date and time", "date"),
    ("delay for a specified time", "sleep"),
    ("copy standard input to output and files", "tee"),
    ("compare two files line by line", "diff"),
    ("print the current working directory", "pwd"),
    ("create a directory", "mkdir"),
    ("remove a file", "rm"),
    ("move or rename a file", "mv"),
    ("copy files and directories", "cp"),
    ("show the size of a file in bytes", "stat"),
    ("check whether a host answers on the network", "ping"),
    ("query DNS records for a name", "dig"),
    ("transfer data from a URL", "curl"),
    ("make an HTTP request from the command line", "wget"),
    ("filter JSON documents", "jq"),
    ("show the manual page of a command", "man"),
    ("display a text file one screen at a time", "less"),
]


def gen_j1(units):
    qs = []
    # RUNTIME 54
    for i, line in enumerate(open(os.path.join(P, "RUNTIME-set.jsonl"))):
        r = json.loads(line)
        g = r.get("gold") or {}
        if g.get("status") == "ok" and g.get("program"):
            qs.append({"qid": f"J1-R{i:02d}", "job": "J1", "source": "RUNTIME", "query": r["intent"].strip(),
                       "gold": {"programs": [g["program"]]}, "family": C.DOC2FAM.get(r.get("host_key", "").split("-")[0], None),
                       "host_key": r.get("host_key")})
    # LINGUAL 44
    ling = json.load(open(os.path.join(P, "LINGUAL-cases.json")))
    for c in ling["cases"]:
        exp = c.get("expected") or {}
        if exp.get("program"):
            qs.append({"qid": f"J1-L{c['id']}", "job": "J1", "source": "LINGUAL", "query": c["intent"].strip(),
                       "gold": {"programs": [exp["program"]]}, "family": None})
    # G1 synopsis -> program
    by = collections.defaultdict(list)
    for u in units:
        if u["kind"] != "program":
            continue
        name = u["name"]
        syn = u["synopsis"]
        if not syn or len(syn) < 12:
            continue
        sents = [s.strip() for s in re.split(r"(?<=[.!?])\s+", syn) if s.strip()]
        keep = []
        for s in sents:
            if has_name(s, name) or FORM_RE.search(s):
                continue
            keep.append(s)
        q = " ".join(keep).strip()
        if not q or not q[0].isalpha():
            continue
        if not (6 <= words(q) <= 30):
            continue
        if has_name(q, name):
            continue
        if "usage:" in q.lower():
            continue
        bucket = "short" if words(q) <= 12 else "long"
        by[(u["family"], bucket)].append((q, name, u["family"]))
    rnd = random.Random(SEED)
    seen = set()
    picked, per = [], collections.Counter()
    keys = sorted(by)
    for k in keys:
        rnd.shuffle(by[k])
    # round-robin over 9 families x 2 buckets, 12 each = 216 -> take 200
    idx = {k: 0 for k in keys}
    while len(picked) < 200:
        progressed = False
        for k in keys:
            if len(picked) >= 200:
                break
            lst = by[k]
            while idx[k] < len(lst):
                q, name, fam = lst[idx[k]]
                idx[k] += 1
                if q.lower() in seen:
                    continue
                seen.add(q.lower())
                picked.append({"qid": f"J1-G1-{len(picked):03d}", "job": "J1", "source": "G1", "query": q,
                               "gold": {"programs": [name]}, "family": fam})
                progressed = True
                break
        if not progressed:
            break
    qs.extend(picked)
    # G1h authored
    progs = {u["name"] for u in units if u["kind"] == "program"}
    n = 0
    for intent, prog in G1H:
        if prog not in progs:
            continue
        if has_name(intent, prog):
            continue
        qs.append({"qid": f"J1-G1h-{n:02d}", "job": "J1", "source": "G1h", "query": intent,
                   "gold": {"programs": [prog]}, "family": None})
        n += 1
        if n >= 40:
            break
    return qs


def _strat_sample(items, n, rnd, key=lambda x: x.get("family") or "", max_per=None):
    """Round-robin across family strata."""
    by = collections.defaultdict(list)
    for it in items:
        by[key(it)].append(it)
    for k in by:
        rnd.shuffle(by[k])
    out, i = [], {k: 0 for k in by}
    while len(out) < n:
        moved = False
        for k in sorted(by):
            if len(out) >= n:
                break
            if i[k] < len(by[k]):
                out.append(by[k][i[k]])
                i[k] += 1
                moved = True
        if not moved:
            break
    return out


def gen_j2(units):
    rnd = random.Random(SEED + 1)
    qs = []
    opts = [u for u in units if u["kind"] == "option"]
    # G2a description clause -> option
    cand = []
    for u in opts:
        d = u["desc"]
        if words(d) < 6:
            continue
        if u["label"] and u["label"].lower() in d.lower():
            continue
        if any(f and f in d for f in [x.strip() for x in u["forms"].split(",")]):
            continue
        if has_name(d, u["program"]):
            continue
        q = first_clause(d, 14)
        if words(q) < 3 or len(q) > 110:
            continue
        if FORM_RE.search(q) or (u["label"] and u["label"].lower() in q.lower()):
            continue
        if has_name(q, u["program"]):
            continue
        cand.append({"qid": "", "job": "J2", "source": "G2a", "query": q,
                     "gold": {"pl": [[u["program"], u["label"]]]}, "family": u["family"]})
    seen, ded = set(), []
    for c in cand:
        k = (c["query"].lower(), c["gold"]["pl"][0][0])
        if k in seen:
            continue
        seen.add(k)
        ded.append(c)
    sel = _strat_sample(ded, 120, rnd)
    for i, c in enumerate(sel):
        c["qid"] = f"J2-G2a-{i:03d}"
    qs.extend(sel)
    # G2b label words -> option
    REW = ["option to {w}", "{w} option", "enable {w}", "use {w}", "{w} flag", "set {w}"]
    cand = []
    for u in opts:
        lab = u["label"] or ""
        parts = lab.split("-")
        if len(parts) < 2 or not all(p.isalpha() for p in parts):
            continue
        if len(lab) < 6:
            continue
        w = " ".join(parts)
        rw = REW[int(hashlib.md5(lab.encode()).hexdigest()[:6], 16) % len(REW)].format(w=w)
        if has_name(rw, u["program"]) or lab.lower() in rw.lower():
            continue
        cand.append({"qid": "", "job": "J2", "source": "G2b", "query": rw,
                     "gold": {"pl": [[u["program"], lab]]}, "family": u["family"]})
    seen, ded = set(), []
    for c in cand:
        if c["query"].lower() in seen:
            continue
        seen.add(c["query"].lower())
        ded.append(c)
    sel = _strat_sample(ded, 80, rnd)
    for i, c in enumerate(sel):
        c["qid"] = f"J2-G2b-{i:03d}"
    qs.extend(sel)
    # G2c form -> label
    cand = []
    for u in opts:
        forms = [f.strip() for f in u["forms"].split(",") if f.strip().startswith("--")]
        if not forms:
            continue
        f0 = max(forms, key=len)
        if len(f0) < 6:
            continue
        q = f"command line option {f0}"
        if has_name(q, u["program"]):
            continue
        cand.append({"qid": "", "job": "J2", "source": "G2c", "query": q,
                     "gold": {"pl": [[u["program"], u["label"]]]}, "family": u["family"]})
    sel = _strat_sample(cand, 50, rnd)
    for i, c in enumerate(sel):
        c["qid"] = f"J2-G2c-{i:02d}"
    qs.extend(sel)
    return qs


def gen_j3(units):
    rnd = random.Random(SEED + 2)
    qs = []
    docs = [u for u in units if u["kind"] == "doc"]
    # G3a title tail -> page (stratified development 100 / system 50 / program 50)
    pools = collections.defaultdict(list)
    for u in docs:
        t = u["title"]
        if " - " not in t:
            continue
        tail = t.split(" - ", 1)[1].strip()
        tail = re.sub(r"\(\d+[a-z]*\)", "", tail).strip()
        if len(tail.split()) < 5:
            continue
        if "\\" in tail or "*" in tail or "nr " == tail[:3]:
            continue
        if has_name(tail, u["name"]):
            continue
        pools[u["level"]].append({"qid": "", "job": "J3", "source": "G3a", "query": tail,
                                  "gold": {"docids": [u["uid"][4:]], "docnames": [u["name"]]},
                                  "family": u["family"], "level": u["level"]})
    sel = []
    for lvl, want in (("development", 100), ("system", 50), ("program", 50)):
        lst = pools.get(lvl, [])
        rnd.shuffle(lst)
        sel.extend(lst[:want])
    for i, c in enumerate(sel):
        c["qid"] = f"J3-G3a-{i:03d}"
    qs.extend(sel)
    # G3b summary sentence -> page
    cand = []
    for u in docs:
        s = u["summary"]
        if not s:
            continue
        sent = re.split(r"(?<=[.!?])\s+", s)[0].strip()
        w = words(sent)
        if not (8 <= w <= 40):
            continue
        if has_name(sent, u["name"]):
            continue
        cand.append({"qid": "", "job": "J3", "source": "G3b", "query": sent,
                     "gold": {"docids": [u["uid"][4:]], "docnames": [u["name"]]},
                     "family": u["family"], "level": u["level"]})
    sel = _strat_sample(cand, 120, rnd)
    for i, c in enumerate(sel):
        c["qid"] = f"J3-G3b-{i:03d}"
    qs.extend(sel)
    # G3c key pages (name_desc -> page, name-level gold)
    ls = json.load(open(os.path.join(P, "LINGUAL-system.json")))
    docnames = {u["name"] for u in docs}
    n = 0
    keypages = []
    for e in ls.get("macos_man5", []):
        keypages.append(("macos", e["page"], e.get("name_desc") or ""))
    lk = ls.get("linux_key_pages", {}).get("ubuntu", {})
    for e in (lk.get("pages", []) if isinstance(lk, dict) else []):
        keypages.append(("ubuntu", e["page"], e.get("name_desc") or ""))
    for fam, page, nd in keypages:
        base = re.sub(r"\(\w+\)$", "", page)
        if not nd or len(nd.split()) < 2 or base not in docnames:
            continue
        qs.append({"qid": f"J3-G3c-{n:02d}", "job": "J3", "source": "G3c", "query": nd,
                   "gold": {"docnames": [base]}, "family": fam, "level": "system"})
        n += 1
        if n >= 60:
            break
    # LINGUAL-system 74 documented knobs -> page
    n = 0
    for k in ls["knobs"]:
        if not k.get("documented"):
            continue
        page = None
        for fam in ("ubuntu", "macos"):
            v = (k.get("doc") or {}).get(fam)
            if v and v.get("page"):
                page = re.sub(r"\(\w+\)$", "", v["page"])
                famk = "ubuntu" if fam == "ubuntu" else "macos"
                break
        if not page or page not in docnames:
            continue
        qs.append({"qid": f"J3-LS-{n:02d}", "job": "J3", "source": "LINGUAL-system",
                   "query": f"which manual page documents the {k['kind']} {k['knob']}",
                   "gold": {"docnames": [page]}, "family": famk, "level": "system"})
        n += 1
    return qs


def gen_j4(units):
    rnd = random.Random(SEED + 3)
    qs = []
    confs = [u for u in units if u["kind"] == "config"]
    envs = [u for u in units if u["kind"] == "envvar"]
    cand = []
    for u in confs:
        d = u["desc"]
        if words(d) < 5:
            continue
        path = u["name"]
        if path.lower() in d.lower():
            continue
        base = os.path.basename(path.rstrip("/"))
        q = d
        if base and len(base) > 3 and base.lower() in q.lower():
            q = re.sub(re.escape(base), "the file", q, flags=re.I)
        if words(q) < 4:
            continue
        cand.append({"qid": "", "job": "J4", "source": "G4a", "query": q, "gold": {"uids": [u["uid"]]},
                     "family": None})
    rnd.shuffle(cand)
    sel = cand[:150]
    for i, c in enumerate(sel):
        c["qid"] = f"J4-G4a-{i:03d}"
    qs.extend(sel)
    cand = []
    for u in envs:
        d = u["desc"]
        if words(d) < 5 or has_name(d, u["name"]):
            continue
        cand.append({"qid": "", "job": "J4", "source": "G4b", "query": d, "gold": {"uids": [u["uid"]]},
                     "family": None})
    rnd.shuffle(cand)
    sel = cand[:150]
    for i, c in enumerate(sel):
        c["qid"] = f"J4-G4b-{i:03d}"
    qs.extend(sel)
    # G4c which program reads X (program-set gold)
    con = sqlite3.connect(C.GRAPH_DB)
    prog_of = {}
    for et, kind in (("reads_config", "config"), ("reads_env", "envvar")):
        rows = con.execute("select e.dst, e.src from edges e where e.type=?", (et,)).fetchall()
        d = collections.defaultdict(set)
        for dst, src in rows:
            nm = dst.split(":", 1)[1] if ":" in dst else dst
            # src is a program node id bin:name@family
            pn = src.split(":", 1)[1].split("@")[0] if ":" in src else src
            d[nm].add(pn)
        prog_of[et] = d
    con.close()
    cand = []
    for u in units:
        if u["kind"] not in ("config", "envvar"):
            continue
        et = "reads_config" if u["kind"] == "config" else "reads_env"
        ps = prog_of[et].get(u["name"], set())
        if not (1 <= len(ps) <= 6):
            continue
        q = (f"which program reads the configuration file {u['name']}" if u["kind"] == "config"
             else f"which program uses the environment variable {u['name']}")
        cand.append({"qid": "", "job": "J4", "source": "G4c", "query": q, "gold": {"programs": sorted(ps)},
                     "family": None})
    rnd.shuffle(cand)
    sel = cand[:40]
    for i, c in enumerate(sel):
        c["qid"] = f"J4-G4c-{i:02d}"
    qs.extend(sel)
    return qs


def gen_j5(units):
    rnd = random.Random(SEED + 4)
    con = sqlite3.connect(C.GRAPH_DB)
    op_prog = {nid: prog for nid, prog in con.execute("select id, program from nodes where type='operation'")}
    per = collections.defaultdict(lambda: collections.defaultdict(list))
    for src, dst, props in con.execute("select src, dst, props from edges where type='resolves_to'"):
        p = json.loads(props)
        host = p.get("host")
        if not host or host not in C.HOSTNAME:
            continue
        per[src][host].append((dst, tuple(p.get("forms") or [])))
    con.close()
    human = re.compile(r"^[a-z][a-z0-9]*(-[a-z0-9]+)+$")
    g5a, g5b = [], []

    def opt_uid(dst):
        # graph node id bin:<program>@<family>/option/<label> -> benchmark unit id option:<program>@<family>/<label>
        body = dst.split(":", 1)[1] if ":" in dst else dst
        prog, rest = body.split("@", 1)
        family = rest.split("/option/")[0]
        label = rest.split("/option/", 1)[1]
        return f"option:{prog}@{family}/{label}"

    for op, hosts in sorted(per.items()):
        label = op.split("/", 1)[1] if "/" in op else op
        prog = op_prog.get(op)
        if not prog or not human.match(label):
            continue
        if len(hosts) < 2:
            continue
        formsets = collections.defaultdict(set)
        for h, lst in hosts.items():
            for dst, forms in lst:
                formsets[h].add(forms)
        distinct = {frozenset(v) for v in formsets.values() if v}
        if len(distinct) >= 2:
            for h, lst in hosts.items():
                dst, forms = lst[0]
                uid = opt_uid(dst)
                q = f"how do I {label.replace('-', ' ')} on {C.HOSTNAME[h]}"
                g5a.append({"qid": "", "job": "J5", "source": "G5a", "query": q,
                            "gold": {"options": [uid], "label": label, "program": prog, "host": h},
                            "family": C.DOC2FAM.get(C.HOSTNAME[h])})
        if 2 <= len(hosts) <= 5:
            for h, lst in hosts.items():
                dst, forms = lst[0]
                uid = opt_uid(dst)
                q = f"how do I {label.replace('-', ' ')} on {C.HOSTNAME[h]}"
                g5b.append({"qid": "", "job": "J5", "source": "G5b", "query": q,
                            "gold": {"options": [uid], "label": label, "program": prog, "host": h},
                            "family": C.DOC2FAM.get(C.HOSTNAME[h])})
    rnd.shuffle(g5a)
    rnd.shuffle(g5b)
    qs = []
    for i, c in enumerate(g5a[:100]):
        c["qid"] = f"J5-G5a-{i:03d}"
        qs.append(c)
    for i, c in enumerate(g5b[:40]):
        c["qid"] = f"J5-G5b-{i:02d}"
        qs.append(c)
    return qs


def main():
    units = C.load_units()
    qs = []
    qs += gen_j1(units)
    qs += gen_j2(units)
    qs += gen_j3(units)
    qs += gen_j4(units)
    qs += gen_j5(units)
    seen = {}
    out = []
    for q in qs:
        if q["query"].lower() in seen:
            seen[q["query"].lower()].append(q["qid"])
            continue
        seen[q["query"].lower()] = [q["qid"]]
        out.append(q)
    os.makedirs(C.EMB_DIR, exist_ok=True)
    with open(OUT, "w") as f:
        for q in out:
            f.write(json.dumps(q, ensure_ascii=False) + "\n")
    cnt = collections.Counter((q["job"], q["source"]) for q in out)
    print("queries:", len(out), "dupes dropped:", len(qs) - len(out))
    for k in sorted(cnt):
        print(f"  {k[0]} {k[1]:16s} {cnt[k]}")
    print("by job:", dict(collections.Counter(q["job"] for q in out)))
    h = hashlib.sha256(open(OUT, "rb").read()).hexdigest()
    print("sha256", h)


if __name__ == "__main__":
    main()
