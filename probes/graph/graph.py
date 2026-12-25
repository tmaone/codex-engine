#!/usr/bin/env python3
"""Graph store: SQLite node/edge tables materialised from the ProgramCards, the canonical
operation layer (D169/D170) and the query surface (exact + resolver + semantic).

Node types:  host, program, option, value, positional, doc, reference, operation, class,
             kind, capability, config, envvar
Edge types:  in_host, in_class, has_option, takes_value, equivalent_to, resolves_to,
             sees_also, documented_by, provides, consumes, requires, reads_config, reads_env

Keys
  host:<family-key>                       e.g. host:macos-27.3
  bin:<name>@<family-key>                 program node
  bin:<name>@<family-key>/option/<label>  option node (label unique within a card)
  bin:<name>@<family-key>/option/<label>/value
  bin:<name>@<family-key>/positional/<order>
  doc:<sha256>
  ref:<name>(<sec>)                       unresolved SEE ALSO stub
  op:<name>/<label>                       canonical operation (overlay per (name, label))
  class:<bsd|gnu|uutils|busybox|mawk|gawk|unknown>
  kind:<file|dir|data|...>                card value kind
  cap:<stdout|fs-read|fs-write|...>       effect / host capability
  config:<path>                           configuration file / directory (2-R41, protocol 23 §2.14)
  envvar:<NAME>                           environment variable (2-R41, protocol 23 §2.15)

The operation layer is class-aware: an operation is keyed by (name, label); its resolves_to
edges point at the per-host option nodes and carry the host snapshot, the implementation
class, the host's own spellings and arity.  A host that has the program but not the label is
not silently served by another class (2-R29: 20.6 % of shared names are different programs).
"""
from __future__ import annotations

import json
import os
import sqlite3
import time

import numpy as np

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
GRAPH_DIR = os.path.join(REPO, "data", "graph")
# defaults: the F1 prototype store under data/graph; override with GRAPH_DB / GRAPH_CARDS to run
# the same graph over the full card store (data/cards, 2-R40)
CARDS_DIR = os.environ.get("GRAPH_CARDS", os.path.join(GRAPH_DIR, "cards"))
DB_PATH = os.environ.get("GRAPH_DB", os.path.join(GRAPH_DIR, "graph.db"))
CALIB_PATH = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CONF-calibration.json")

SCHEMA = """
CREATE TABLE IF NOT EXISTS nodes (
  id TEXT PRIMARY KEY, type TEXT NOT NULL, name TEXT, program TEXT, family TEXT,
  class TEXT, label TEXT, props TEXT
);
CREATE TABLE IF NOT EXISTS edges (
  src TEXT NOT NULL, dst TEXT NOT NULL, type TEXT NOT NULL, label TEXT,
  method TEXT, confidence REAL, record_id TEXT, props TEXT
);
CREATE INDEX IF NOT EXISTS ix_edges_src ON edges(src, type);
CREATE INDEX IF NOT EXISTS ix_edges_dst ON edges(dst, type);
CREATE INDEX IF NOT EXISTS ix_nodes_type ON nodes(type);
CREATE INDEX IF NOT EXISTS ix_nodes_prog_label ON nodes(type, program, family, label);
CREATE TABLE IF NOT EXISTS units (
  unit_id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT, ref TEXT, family TEXT, program TEXT,
  text TEXT, vec BLOB, norm REAL
);
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT);
"""


# --------------------------------------------------------------------------- helpers
def family_key(snapshot: str) -> str:
    return snapshot.split("-arm64-")[0]


def class_of(meta: dict) -> str:
    """Implementation class from owner / real_path evidence only (2-R29 §2, never guessed
    from behaviour).  Unknown when no vendor marker exists."""
    owner = (meta.get("owner") or "")
    rp = (meta.get("real_path") or "")
    blob = f"{owner} {rp}".lower()
    if "busybox" in blob:
        return "busybox"
    if "rust-coreutils" in blob or "/cargo/bin/coreutils" in rp.lower():
        return "uutils"
    if "bsdtar" in blob or "libarchive" in blob:
        return "bsd"
    if owner.startswith("com.apple"):
        return "bsd"
    if "gawk" in blob:
        return "gawk"
    if "mawk" in blob:
        return "mawk"
    if "coreutils" in blob or "util-linux" in blob or "findutils" in blob or blob.startswith("tar") or "gnu" in blob:
        return "gnu"
    return "unknown"


def rec_id(*parts) -> str:
    import hashlib
    return "sha256:" + hashlib.sha256("|".join(str(p) for p in parts).encode()).hexdigest()[:32]


def load_cards(cards_dir: str = CARDS_DIR):
    """Yield (snapshot, card, manifest) for every card under cards_dir.

    Two layouts: the F1 prototype store (<snap>/<name>.json) and the protocol-23 card store
    (<snap>/<name>/card.json, 2-R40).  Detected per directory.
    """
    manifest = json.load(open(os.path.join(cards_dir, "_manifest.json")))
    for snap in manifest["snapshots"]:
        d = os.path.join(cards_dir, snap)
        if not os.path.isdir(d):
            continue
        for f in sorted(os.listdir(d)):
            if f.endswith(".json"):
                yield snap, json.load(open(os.path.join(d, f))), manifest
            elif os.path.isfile(os.path.join(d, f, "card.json")):
                yield snap, json.load(open(os.path.join(d, f, "card.json"))), manifest


# --------------------------------------------------------------------------- confidence (2-R31)
class Confidence:
    """2-R31 evidence-profile lookup with the logistic fallback.

    score = calibrated probability that the option name is realised in the shipped binary,
    read from the per-platform profile table (smoothed: (hit + 5*base)/(n + 5)); unseen or
    thin profiles (n < 30) use the published logistic weights.  Bucket is read from the score
    (high >= 0.65, medium >= 0.40, low < 0.40).  Linux weights are the provisional ones 2-R31
    says not to ship; they are recorded as `conf-v1:linux-provisional`.
    """

    def __init__(self, path: str = CALIB_PATH):
        c = json.load(open(path))
        self.base = {}
        self.table = {}
        self.weights = {}
        for p, v in c["platforms"].items():
            self.base[p] = v.get("baseline_rate", 0.5)
            self.table[p] = {}
            for row in v.get("profile_table", []):
                self.table[p][row["profile"]] = (row["hit"], row["n"])
            self.weights[p] = v.get("weights_v2") or v.get("weights")

    @staticmethod
    def profile_key(feat: dict) -> str:
        parts = []
        if feat.get("in_man"):
            parts.append("man")
        if feat.get("in_help"):
            parts.append("help")
        if feat.get("in_comp"):
            parts.append("comp")
        if feat.get("in_mopt"):
            parts.append("mandoc_opt")
        return "+".join(parts) if parts else "none"

    def score(self, platform: str, feat: dict, cons_k: int, fam_n: int):
        key = self.profile_key(feat)
        base = self.base.get(platform, 0.5)
        t = self.table.get(platform, {}).get(key)
        if t and t[1] >= 30:
            hit, n = t
            s = (hit + 5 * base) / (n + 5)
            return round(min(max(s, 0.0), 1.0), 4), f"conf-v1:{platform}:profile", key
        w = self.weights.get(platform) or self.weights.get("macos")
        terms = w["terms"]
        caps = w["caps"]
        if platform == "macos":
            docs_sources = min(feat.get("in_man", 0) + feat.get("in_help", 0), 2)
            x = w["intercept"] + terms["docs_sources"] * docs_sources / caps["docs_sources"] \
                + terms["in_comp"] * feat.get("in_comp", 0) + terms["in_mopt"] * feat.get("in_mopt", 0) \
                + terms["parsed"] * feat.get("parsed", 0) + terms["has_desc"] * feat.get("has_desc", 0) \
                + terms["arity"] * feat.get("arity", 0) \
                + terms["cons_k"] * min(cons_k, caps["cons_k"]) / caps["cons_k"] \
                + terms["fam_n"] * min(fam_n, caps["fam_n"]) / caps["fam_n"]
        else:
            n_sources = feat.get("in_man", 0) + feat.get("in_help", 0) + feat.get("in_comp", 0)
            x = w["intercept"] + terms.get("n_sources", 0) * min(n_sources, caps["n_sources"]) / caps["n_sources"] \
                + terms.get("parsed", 0) * feat.get("parsed", 0) + terms.get("has_desc", 0) * feat.get("has_desc", 0) \
                + terms.get("arity", 0) * feat.get("arity", 0) \
                + terms.get("cons_k", 0) * min(cons_k, caps["cons_k"]) / caps["cons_k"] \
                + terms.get("fam_n", 0) * min(fam_n, caps["fam_n"]) / caps["fam_n"]
        s = 1.0 / (1.0 + np.exp(-x))
        return round(float(s), 4), f"conf-v1:{platform}:logistic", key

    @staticmethod
    def bucket(score: float) -> str:
        if score >= 0.65:
            return "high"
        if score >= 0.40:
            return "medium"
        return "low"


# --------------------------------------------------------------------------- build
# --------------------------------------------------------------------------- docs (protocol 27)
DOCS_DIR = os.environ.get("GRAPH_DOCS", os.path.join(REPO, "data", "docs"))
LINGUAL_SUBJECTS = os.path.join(REPO, "data", "lingual", "subjects.json")


def add_doc_nodes(con, node, edge, node_once, fam_keys):
    """Pass 1b: doc nodes and edges of protocol 27 §5 (2-R45).

    Input: data/docs/<family>/_manifest.jsonl (written by probes/docs/parse.py) — one line per
    man page of the family, with the compact fields the graph needs (summary, level, flags,
    resolved see_also doc_ids, config-path / knob / card matches).

    Nodes:  doc:<family>/<section>/<name>  type doc   (family attr = graph family key)
            level:<program|system|development>          type level
            api:<name>                                  type api   (development-level pages)
            knob:<knob>                                 type knob  (2-R43 system index)
            lingual:<subject-id>                        type lingual (2-R44 store, when present)
    Edges:  belongs_to_level, documents (doc → program card), describes_format (doc → config),
            describes_knob (doc → knob), describes_syscall (doc → api), see_also (doc → doc),
            is_source_of (doc → lingual asset).
    """
    if not os.path.isdir(DOCS_DIR):
        return {"docs": 0, "skipped": "no data/docs"}
    short2fk = {}
    for snap, fk in fam_keys.items():
        short2fk[fk.split("-")[0]] = fk
    have_prog = {r[0] for r in con.execute("SELECT id FROM nodes WHERE type='program'")}
    docs = {
        "docs": 0, "by_level": {}, "by_family": {}, "edges": {},
        "documents": 0, "documents_unattached": 0, "describes_format": 0,
        "describes_knob": 0, "describes_syscall": 0, "see_also": 0, "is_source_of": 0,
    }

    def bump(k):
        docs["edges"][k] = docs["edges"].get(k, 0) + 1

    lingual_by_doc = {}
    if os.path.isfile(LINGUAL_SUBJECTS):
        try:
            subj = json.load(open(LINGUAL_SUBJECTS))
        except Exception:
            subj = {}

        def host_short(h):
            if not h:
                return None
            for fk in fam_keys.values():
                if fk == h or fk.startswith(h) or h.startswith(fk.split("-")[0]):
                    return fk.split("-")[0]
            return h.split("-")[0]

        for kind, items in subj.items():
            for s in items or []:
                sid = (s.get("subject") or {}).get("id")
                if not sid:
                    continue
                an = s.get("anchor") or {}
                host = host_short(s.get("host") or (s.get("subject") or {}).get("host"))
                doc_id = None
                if kind == "knobs":
                    page = an.get("page") or ""
                    if "(" in page:
                        nm2, sec2 = page[:-1].split("(", 1)
                        doc_id = f"{host}/{sec2}/{nm2}"
                else:
                    f = an.get("file") or ""
                    # programs/<name>/man/man1/<name>.1  →  <host>/1/<name>
                    parts = f.split("/")
                    if "man" in parts:
                        i = parts.index("man")
                        if i + 2 < len(parts):
                            sd = parts[i + 1].replace("man", "")
                            fn = parts[i + 2]
                            nm2 = fn.rsplit(".", 1)[0]
                            doc_id = f"{host}/{sd}/{nm2}"
                if doc_id:
                    lingual_by_doc.setdefault(doc_id, []).append(
                        {"id": sid, "kind": kind, "host": host, "snapshot": s.get("snapshot")})

    for short, fk in sorted(short2fk.items()):
        mf = os.path.join(DOCS_DIR, short, "_manifest.jsonl")
        if not os.path.isfile(mf):
            continue
        for line in open(mf):
            line = line.strip()
            if not line:
                continue
            d = json.loads(line)
            did = "doc:" + d["doc_id"]
            lvl = d["level"]
            node(did, "doc", name=d["name"], program=d.get("card") if d.get("card") else None,
                 family=fk, label=lvl,
                 props={"doc_id": d["doc_id"], "family": short, "section": d["section"],
                        "level": lvl, "name": d["name"], "title_line": d.get("title_line", ""),
                        "summary": d.get("summary", ""), "has_options": bool(d.get("has_options")),
                        "n_options": d.get("n_options", 0), "n_files": d.get("n_files", 0),
                        "n_env": d.get("n_env", 0), "words_desc": d.get("words_desc", 0),
                        "see_also_refs": d.get("see_also_refs", 0),
                        "mentions": d.get("mentions", []), "config_paths": d.get("config_paths", []),
                        "knobs": d.get("knobs", []), "card": d.get("card"),
                        "card_id": d.get("card_id"), "sha256": d.get("sha256"),
                        "aliases": d.get("aliases", []),
                        "file": d.get("file"), "compression": d.get("compression")})
            docs["docs"] += 1
            docs["by_level"][lvl] = docs["by_level"].get(lvl, 0) + 1
            docs["by_family"][short] = docs["by_family"].get(short, 0) + 1

            node_once(f"level:{lvl}", "level", name=lvl, props={"protocol": "27 §2"})
            edge(did, f"level:{lvl}", "belongs_to_level", label=lvl, method="classified",
                 conf=1.0, rid=rec_id(d["doc_id"], "level"))
            bump("belongs_to_level")

            # documents: doc → program card (command pages, name match, card present in the graph)
            card = d.get("card")
            if card and f"bin:{card}@{fk}" in have_prog:
                edge(did, f"bin:{card}@{fk}", "documents", label=card, method="parsed",
                     conf=1.0, rid=rec_id(d["doc_id"], "documents", card),
                     props={"rule": "page name == card name, command section"})
                docs["documents"] += 1
                bump("documents")
            else:
                docs["documents_unattached"] += 1

            # describes_format: man 4/5 page name == basename of a config path seen on cards
            for path in d.get("config_paths") or []:
                cid = f"config:{path}"
                node_once(cid, "config", name=path, props={"from_doc": True})
                edge(did, cid, "describes_format", label=path, method="name-match", conf=0.8,
                     rid=rec_id(d["doc_id"], "format", path),
                     props={"rule": "page name == basename(config path)"})
                docs["describes_format"] += 1
                bump("describes_format")

            # describes_knob: the 2-R43 system index already names this page for the knob
            for knob in d.get("knobs") or []:
                kid = f"knob:{knob}"
                node_once(kid, "knob", name=knob, props={"source": "LINGUAL-system.json"})
                edge(did, kid, "describes_knob", label=knob, method="parsed", conf=1.0,
                     rid=rec_id(d["doc_id"], "knob", knob))
                docs["describes_knob"] += 1
                bump("describes_knob")

            # describes_syscall: development-level pages → api node (shared across families)
            if lvl == "development":
                aid = f"api:{d['name']}"
                node_once(aid, "api", name=d["name"], props={"section": d["section"]})
                edge(did, aid, "describes_syscall", label=f"{d['name']}({d['section']})",
                     method="classified", conf=1.0, rid=rec_id(d["doc_id"], "api"),
                     props={"section": d["section"], "family": short})
                docs["describes_syscall"] += 1
                bump("describes_syscall")

            # see_also: resolved page refs inside the same family
            for tgt in d.get("see_also") or []:
                edge(did, "doc:" + tgt, "see_also", label=tgt, method="parsed", conf=1.0,
                     rid=rec_id(d["doc_id"], "see_also", tgt), props={"resolved": True})
                docs["see_also"] += 1
                bump("see_also")

            # is_source_of: the 2-R44 lingual assets anchored on this page
            for a in lingual_by_doc.get(d["doc_id"], []):
                lid = f"lingual:{a['id']}"
                node_once(lid, "lingual", name=a["id"], family=fk,
                          props={"subject": a["id"], "kind": a["kind"], "host": a["host"]})
                edge(did, lid, "is_source_of", label=a["kind"], method="parsed", conf=1.0,
                     rid=rec_id(d["doc_id"], "lingual", a["id"]))
                docs["is_source_of"] += 1
                bump("is_source_of")
    return docs


def build(db_path: str = DB_PATH, cards_dir: str = CARDS_DIR, verbose: bool = True):
    if os.path.exists(db_path):
        os.remove(db_path)
    os.makedirs(os.path.dirname(db_path), exist_ok=True)
    con = sqlite3.connect(db_path)
    con.executescript(SCHEMA)
    t0 = time.perf_counter()

    cards = list(load_cards(cards_dir))
    manifest = cards[0][2] if cards else {}
    names = manifest.get("names", [])
    snapshots = manifest.get("snapshots", [])
    fam_keys = {s: family_key(s) for s in snapshots}

    def node(nid, ntype, name=None, program=None, family=None, cls=None, label=None, props=None):
        con.execute("INSERT OR REPLACE INTO nodes(id,type,name,program,family,class,label,props) VALUES (?,?,?,?,?,?,?,?)",
                    (nid, ntype, name, program, family, cls, label, json.dumps(props or {}, ensure_ascii=False)))

    def edge(src, dst, etype, label=None, method="parsed", conf=None, rid=None, props=None):
        con.execute("INSERT INTO edges(src,dst,type,label,method,confidence,record_id,props) VALUES (?,?,?,?,?,?,?,?)",
                    (src, dst, etype, label, method, conf, rid, json.dumps(props or {}, ensure_ascii=False)))

    def node_once(nid, ntype, name=None, program=None, family=None, cls=None, label=None, props=None):
        """Insert a shared vocabulary node (config, envvar) once; the first writer keeps its props."""
        con.execute("INSERT OR IGNORE INTO nodes(id,type,name,program,family,class,label,props) VALUES (?,?,?,?,?,?,?,?)",
                    (nid, ntype, name, program, family, cls, label, json.dumps(props or {}, ensure_ascii=False)))

    # ---- pass 0: hosts, classes, presence index (for cons_k / fam_n)
    for s in snapshots:
        node(f"host:{fam_keys[s]}", "host", name=fam_keys[s], family=fam_keys[s],
             props={"snapshot": s, "family": s.split("-")[0]})
    present = {}          # (name, family_key)
    long_docs = {}        # (name, long form) -> set(family_key) whose man/help docs list the form
    for snap, card, _ in cards:
        fk = fam_keys[snap]
        pv = card["program"]["value"]
        present[(pv["name"], fk)] = True
        for o in card["options"]["value"]:
            feat = o.get("features") or {}
            if not (feat.get("in_man") or feat.get("in_help")):
                continue
            for f in o["forms"]:
                if f["form"].startswith("--"):
                    long_docs.setdefault((pv["name"], f["form"].split("=")[0]), set()).add(fk)

    # ---- pass 1: nodes + card-local edges
    class_conf = Confidence()
    stats = {"nodes": 0, "edges": 0, "ops": 0}
    for snap, card, _ in cards:
        fk = fam_keys[snap]
        pv = card["program"]["value"]
        name = pv["name"]
        cls = class_of({"owner": pv.get("owner"), "real_path": pv.get("real_path")})
        prog_id = f"bin:{name}@{fk}"
        node(prog_id, "program", name=name, program=name, family=fk, cls=cls,
             props={"snapshot": snap, "kind": pv.get("kind"), "owner": pv.get("owner"),
                    "real_path": pv.get("real_path"), "paths": pv.get("paths"),
                    "synopsis": card["synopsis"]["value"]["text"],
                    "coverage": {k: v.get("present") for k, v in card["coverage"]["value"].items()},
                    "card_id": card.get("card_id")})
        edge(prog_id, f"host:{fk}", "in_host", label=fk, rid=rec_id(snap, name, "host"))
        node(f"class:{cls}", "class", name=cls, cls=cls, props={})
        edge(prog_id, f"class:{cls}", "in_class", label=cls,
             conf=1.0 if cls != "unknown" else 0.2, rid=rec_id(snap, name, "class"))

        # docs
        doc_ids = {}

        def doc_node(source: dict):
            key = (source.get("file"), source.get("sha256"))
            if key in doc_ids:
                return doc_ids[key]
            did = f"doc:{source.get('sha256')}"
            node(did, "doc", name=source.get("file"), family=fk,
                 props={"kind": source.get("kind"), "file": source.get("file"), "sha256": source.get("sha256")})
            doc_ids[key] = did
            return did

        seen_doc_edges = set()
        for s in card["options"]["provenance"]["sources"] + card["synopsis"]["provenance"]["sources"] + \
                card["references"]["provenance"]["sources"]:
            if s.get("sha256") and s.get("file"):
                did = doc_node(s)
                if did not in seen_doc_edges:
                    seen_doc_edges.add(did)
                    edge(prog_id, did, "documented_by", label=s.get("kind"), method="parsed",
                         conf=1.0, rid=rec_id(name, s.get("file")))

        # options
        opt_ids = {}
        for o in card["options"]["value"]:
            oid = f"{prog_id}/option/{o['label']}"
            oform = [f["form"] for f in o["forms"]]
            feat = dict(o.get("features") or {})
            feat["has_desc"] = 1 if o.get("description") else 0
            feat["arity"] = 1 if feat.get("arity_known") else 0
            platform = "macos" if fk.startswith("macos") else "linux"
            # cons_k: other sampled families whose man/help docs list the same long form
            cons_k = 0
            for f in oform:
                if f.startswith("--") and (feat.get("in_man") or feat.get("in_help")):
                    others = long_docs.get((name, f), set())
                    cons_k = max(cons_k, len(others - {fk}))
            fam_n = sum(1 for (n2, f2) in present if n2 == name)
            score, calib, pkey = class_conf.score(platform, feat, cons_k, fam_n)
            bucket = class_conf.bucket(score)
            conf_obj = {"score": score, "bucket": bucket,
                        "basis": [nm2 for flag, nm2 in (("in_man", "man"), ("in_help", "help"),
                                                        ("in_comp", "completions"), ("in_mopt", "mandoc_opt"))
                                  if feat.get(flag)],
                        "calibration": calib, "profile_key": pkey,
                        "profile": {"in_man": feat.get("in_man", 0), "in_help": feat.get("in_help", 0),
                                    "in_comp": feat.get("in_comp", 0), "in_mopt": feat.get("in_mopt", 0),
                                    "parsed": feat.get("parsed", 0), "has_desc": feat.get("has_desc", 0),
                                    "arity": feat.get("arity", 0), "cons_k": cons_k, "fam_n": fam_n}}
            node(oid, "option", name=o["label"], program=name, family=fk, cls=cls, label=o["label"],
                 props={"forms": o["forms"], "setting": o["setting"], "arity": o["arity"],
                        "description": o.get("description", ""), "value": o.get("value"),
                        "origin": o.get("origin"), "label_basis": o.get("label_basis"),
                        "confidence": conf_obj, "card": card.get("card_id")})
            edge(prog_id, oid, "has_option", label=o["label"], method="parsed",
                 conf=score, rid=rec_id(snap, name, o["label"]))
            opt_ids[o["label"]] = oid
            if o.get("value"):
                vid = f"{oid}/value"
                node(vid, "value", name=o["value"]["name"], program=name, family=fk, cls=cls,
                     props={"kind": o["value"]["kind"], "enum_values": o["value"].get("enum_values")})
                edge(oid, vid, "takes_value", label=f"{o['value']['kind']}:{o['value']['name']}",
                     method="deduced", conf=score, rid=rec_id(snap, name, o["label"], "value"))
            # documented_by: the primary man source of the option
            srcs = o["provenance"]["sources"]
            mans = [s for s in srcs if s.get("kind") == "man"]
            if mans:
                did = doc_node(mans[0])
                edge(oid, did, "documented_by", label="man", method="parsed", conf=1.0,
                     rid=rec_id(snap, name, o["label"], "doc"))

        # positionals
        for p in card["positionals"]["value"]:
            pid = f"{prog_id}/positional/{p['order']}"
            node(pid, "positional", name=p["name"], program=name, family=fk, cls=cls,
                 props={"kind": p["kind"], "required": p["required"], "arity": p["arity"]})
            edge(prog_id, pid, "has_positional", label=p["name"], method="deduced", conf=0.3)

        # kinds / capabilities
        for i in card["inputs"]["value"]:
            k = i.get("kind", "data")
            node(f"kind:{k}", "kind", name=k, props={})
            edge(prog_id, f"kind:{k}", "consumes", label=k, method="deduced", conf=0.3)
        for o in card["outputs"]["value"]:
            k = o.get("kind", "data")
            node(f"kind:{k}", "kind", name=k, props={})
            edge(prog_id, f"kind:{k}", "provides", label=k, method="deduced", conf=0.3)
        for e in card["outcome"]["value"].get("effects", []):
            k = e.get("kind", "none")
            node(f"cap:{k}", "capability", name=k, props={})
            edge(prog_id, f"cap:{k}", "requires", label=k, method="inferred", conf=0.3)

        # references (see_also)
        for r in card["references"]["value"]:
            tname = r["name"]
            if r.get("resolved"):
                dst = f"bin:{tname}@{fk}"
                tgt_dir = os.path.join(REPO, "data", "programs", snap, "programs", tname)
                if os.path.isdir(tgt_dir):
                    # placeholder: INSERT OR IGNORE so a real card parsed earlier is never clobbered
                    con.execute("INSERT OR IGNORE INTO nodes(id,type,name,program,family,class,label,props) VALUES (?,?,?,?,?,?,?,?)",
                                (dst, "program", tname, tname, fk, None, None, json.dumps({"stub": True})))
            else:
                dst = f"ref:{tname}({r.get('section')})"
                node(dst, "reference", name=tname, props={"section": r.get("section"), "resolved": False})
            edge(prog_id, dst, "sees_also", label=f"{tname}({r.get('section')})", method="parsed",
                 conf=1.0, rid=rec_id(snap, name, tname), props={"resolved": bool(r.get("resolved"))})

        # operational surface (protocol 23 §2.14/§2.15, 2-R41): config files and env vars
        for cf in (card.get("config_files") or {}).get("value") or []:
            path = cf.get("path")
            if not path:
                continue
            cid = f"config:{path}"
            cconf = float((cf.get("confidence_detail") or {}).get("score", 0.3) or 0.3)
            node_once(cid, "config", name=path,
                      props={"kind": cf.get("kind"), "role": cf.get("role"), "format": cf.get("format"),
                             "access": cf.get("access"), "description": cf.get("description")})
            edge(prog_id, cid, "reads_config", label=path, method=cf.get("provenance", {}).get("method", "parsed"),
                 conf=cconf, rid=rec_id(snap, name, "reads_config", path),
                 props={"kind": cf.get("kind"), "role": cf.get("role"), "format": cf.get("format"),
                        "access": cf.get("access"), "description": cf.get("description"),
                        "evidence": cf.get("evidence")})
        for ev in (card.get("env_vars") or {}).get("value") or []:
            nm = ev.get("name")
            if not nm:
                continue
            eid = f"envvar:{nm}"
            econf = float((ev.get("confidence_detail") or {}).get("score", 0.3) or 0.3)
            node_once(eid, "envvar", name=nm,
                      props={"kind": ev.get("kind"), "default": ev.get("default"), "values": ev.get("values"),
                             "required": ev.get("required"), "description": ev.get("description")})
            edge(prog_id, eid, "reads_env", label=nm, method=ev.get("provenance", {}).get("method", "parsed"),
                 conf=econf, rid=rec_id(snap, name, "reads_env", nm),
                 props={"kind": ev.get("kind"), "default": ev.get("default"), "required": ev.get("required"),
                        "related_option": ev.get("related_option"), "description": ev.get("description"),
                        "evidence": ev.get("evidence")})

    # ---- pass 1b: documentation corpus (protocol 27 §5, 2-R45)
    # GRAPH_NO_DOCS=1 builds the same graph without the doc pass (battery A/B, 2-R45)
    if os.environ.get("GRAPH_NO_DOCS"):
        docs_stats = {"docs": 0, "skipped": "GRAPH_NO_DOCS"}
    else:
        docs_stats = add_doc_nodes(con, node, edge, node_once, fam_keys)
    stats["docs"] = docs_stats

    # drop program nodes created as placeholders by sees_also that have no card of their own
    cur = con.execute("SELECT id, props FROM nodes WHERE type='program'")
    for nid, props in cur.fetchall():
        if json.loads(props or "{}") == {"stub": True}:
            con.execute("DELETE FROM nodes WHERE id=?", (nid,))

    # ---- pass 2: canonical operation overlay + equivalent_to (D168-D170)
    for nm in names:
        labels_by_host = {}
        for fk in fam_keys.values():
            rows = con.execute("SELECT id,label FROM nodes WHERE type='option' AND program=? AND family=?", (nm, fk)).fetchall()
            labels_by_host[fk] = dict((r[1], r[0]) for r in rows)
        all_labels = sorted({lab for d in labels_by_host.values() for lab in d})
        for lab in all_labels:
            holders = {fk: d[lab] for fk, d in labels_by_host.items() if lab in d}
            if len(holders) < 2:
                continue  # an operation is a cross-host vocabulary entry; single-host labels stay options
            op_id = f"op:{nm}/{lab}"
            node(op_id, "operation", name=lab, program=nm, label=lab,
                 props={"label": lab, "program": nm, "hosts": sorted(holders)})
            stats["ops"] += 1
            for fk, oid in sorted(holders.items()):
                o = con.execute("SELECT props,class FROM nodes WHERE id=?", (oid,)).fetchone()
                oprops = json.loads(o[0])
                edge(op_id, oid, "resolves_to", label=lab, method="deduced", conf=1.0,
                     rid=rec_id(nm, lab, fk),
                     props={"host": fk, "class": con.execute("SELECT class FROM nodes WHERE id=?", (f"bin:{nm}@{fk}",)).fetchone()[0],
                            "forms": [f["form"] for f in oprops["forms"]], "arity": oprops["arity"],
                            "setting": oprops["setting"], "value_kind": (oprops.get("value") or {}).get("kind")})
            # equivalent_to: star from the canonical host's option (alphabetically first host key)
            hosts_sorted = sorted(holders)
            canon = holders[hosts_sorted[0]]
            for fk in hosts_sorted[1:]:
                edge(canon, holders[fk], "equivalent_to", label=lab, method="deduced", conf=1.0,
                     rid=rec_id(nm, lab, hosts_sorted[0], fk),
                     props={"rule": "same-(name,label)-across-hosts", "a_host": hosts_sorted[0], "b_host": fk})

    con.commit()
    # counts
    for t in ("node", "edge"):
        pass
    stats["nodes"] = con.execute("SELECT COUNT(*) FROM nodes").fetchone()[0]
    stats["edges"] = con.execute("SELECT COUNT(*) FROM edges").fetchone()[0]
    by_type = dict(con.execute("SELECT type, COUNT(*) FROM nodes GROUP BY type").fetchall())
    by_edge = dict(con.execute("SELECT type, COUNT(*) FROM edges GROUP BY type").fetchall())
    stats["nodes_by_type"] = by_type
    stats["edges_by_type"] = by_edge
    con.execute("INSERT OR REPLACE INTO meta(key,value) VALUES ('build', ?)",
                (json.dumps({"built_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                             "seconds": round(time.perf_counter() - t0, 2), "cards": len(cards),
                             "calls": stats, "manifest": {k: manifest.get(k) for k in
                                                          ("snapshots", "n_names", "cards", "parser_versions")}},
                            ensure_ascii=False),))
    con.commit()
    if verbose:
        print(json.dumps(stats, indent=1))
    return stats


# --------------------------------------------------------------------------- queries
class Graph:
    def __init__(self, db_path: str = DB_PATH):
        self.con = sqlite3.connect(db_path)
        self.con.row_factory = sqlite3.Row

    # -- meta
    def meta(self):
        r = self.con.execute("SELECT value FROM meta WHERE key='build'").fetchone()
        return json.loads(r[0]) if r else {}

    def hosts(self):
        return [r[0] for r in self.con.execute("SELECT name FROM nodes WHERE type='host' ORDER BY name")]

    # -- exact: label across programs
    def programs_with_label(self, label: str):
        rows = self.con.execute(
            "SELECT n.program, n.family, n.id, n.props, n.class FROM nodes n WHERE n.type='option' AND n.label=? ORDER BY n.program, n.family",
            (label,)).fetchall()
        out = {}
        for r in rows:
            p = json.loads(r["props"])
            out.setdefault(r["program"], []).append({"host": r["family"], "class": r["class"],
                                                     "forms": [f["form"] for f in p["forms"]],
                                                     "arity": p["arity"],
                                                     "confidence": p["confidence"]["score"]})
        return out

    def options(self, name: str, family: str | None = None):
        q = "SELECT * FROM nodes WHERE type='option' AND program=?"
        args = [name]
        if family:
            q += " AND family=?"
            args.append(family)
        out = []
        for r in self.con.execute(q + " ORDER BY family, label", args):
            p = json.loads(r["props"])
            out.append({"host": r["family"], "class": r["class"], "label": r["label"],
                        "forms": [f["form"] for f in p["forms"]], "arity": p["arity"],
                        "value": p.get("value"), "origin": p["origin"],
                        "confidence": p["confidence"], "description": p["description"][:200]})
        return out

    def operation(self, name: str, label: str):
        op = self.con.execute("SELECT * FROM nodes WHERE id=?", (f"op:{name}/{label}",)).fetchone()
        rows = self.con.execute(
            "SELECT e.props AS ep, e.dst AS opt FROM edges e WHERE e.src=? AND e.type='resolves_to'",
            (f"op:{name}/{label}",)).fetchall()
        return op, rows

    def operations_of(self, name: str):
        rows = self.con.execute("SELECT label, props FROM nodes WHERE type='operation' AND program=? ORDER BY label", (name,)).fetchall()
        return [dict(r) for r in rows]

    def see_also(self, name: str, family: str | None = None):
        q = "SELECT e.*, n.type AS dst_type FROM edges e LEFT JOIN nodes n ON n.id=e.dst WHERE e.type='sees_also' AND e.src LIKE ?"
        args = [f"bin:{name}@%"]
        if family:
            args[0] = f"bin:{name}@{family}"
        out = []
        for r in self.con.execute(q, args):
            out.append({"from": r["src"], "to": r["dst"], "target": r["label"], "resolved": r["dst_type"] == "program",
                        "dst_type": r["dst_type"]})
        return out

    # -- resolver (D170): operation -> per-host option -> argv fragment or host-specific error
    # ---- docs (protocol 27 §5, 2-R45)
    def doc_counts(self, family: str | None = None):
        """Doc nodes and doc edges, optionally for one family key (e.g. ubuntu-26.04)."""
        q = self.con.execute
        w = " WHERE type='doc' AND json_extract(props,'$.doc_id') IS NOT NULL"
        args = ()
        if family:
            w += " AND (json_extract(props,'$.family')=? OR family LIKE ?)"
            args = (family, family.split("-")[0] + "%")
        out = {"docs": q("SELECT COUNT(*) FROM nodes" + w, args).fetchone()[0]}
        out["by_level"] = dict(q("SELECT label, COUNT(*) FROM nodes" + w +
                                 " GROUP BY label", args).fetchall())
        out["docs_by_family"] = dict(q("SELECT json_extract(props,'$.family'), COUNT(*) FROM nodes "
                                       "WHERE type='doc' AND json_extract(props,'$.doc_id') "
                                       "IS NOT NULL GROUP BY 1").fetchall())
        ew = ""
        eargs = ()
        if family:
            ew = (" WHERE src IN (SELECT id FROM nodes WHERE type='doc' AND "
                  "json_extract(props,'$.doc_id') IS NOT NULL AND (json_extract(props,'$.family')=? "
                  "OR family LIKE ?))")
            eargs = (family, family.split("-")[0] + "%")
        out["edges_by_type"] = {r[0]: r[1] for r in q(
            "SELECT type, COUNT(*) FROM edges" + (ew or " WHERE type IN "
            "('belongs_to_level','documents','describes_format','describes_knob',"
            "'describes_syscall','is_source_of','see_also') AND src LIKE 'doc:%'") +
            " GROUP BY type", eargs).fetchall()}
        return out

    def docs_by_level(self, family: str | None = None, level: str | None = None,
                      limit: int | None = None):
        """List (doc_id, section, name, family, summary) of the docs at a level; family is the
        short name (ubuntu, macos) or a graph family key (ubuntu-26.04)."""
        sql = ("SELECT id, json_extract(props,'$.family'), json_extract(props,'$.section'), "
               "name, json_extract(props,'$.summary') FROM nodes WHERE type='doc' "
               "AND json_extract(props,'$.doc_id') IS NOT NULL")
        args = []
        if family:
            sql += " AND (json_extract(props,'$.family')=? OR family LIKE ?)"
            args += [family, family.split("-")[0] + "%"]
        if level:
            sql += " AND label=?"
            args.append(level)
        sql += " ORDER BY json_extract(props,'$.family'), json_extract(props,'$.section'), name"
        if limit:
            sql += " LIMIT %d" % int(limit)
        return [{"doc_id": r[0], "family": r[1], "section": r[2], "name": r[3], "summary": r[4]}
                for r in self.con.execute(sql, args).fetchall()]

    def docs_not_attached(self, family: str | None = None, level: str | None = None,
                          limit: int | None = None):
        """Docs with no `documents` edge to a program card (the no-card surface)."""
        sql = ("SELECT n.id, json_extract(n.props,'$.family'), json_extract(n.props,'$.section'), "
               "n.name, n.label, json_extract(n.props,'$.summary') FROM nodes n WHERE n.type='doc' "
               "AND json_extract(n.props,'$.doc_id') IS NOT NULL "
               "AND NOT EXISTS (SELECT 1 FROM edges e WHERE e.src=n.id AND e.type='documents')")
        args = []
        if family:
            sql += " AND (json_extract(n.props,'$.family')=? OR n.family LIKE ?)"
            args += [family, family.split("-")[0] + "%"]
        if level:
            sql += " AND n.label=?"
            args.append(level)
        sql += " ORDER BY n.family, n.name"
        if limit:
            sql += " LIMIT %d" % int(limit)
        rows = self.con.execute(sql, args).fetchall()
        total = self.con.execute(
            "SELECT COUNT(*) FROM (" + sql.split(" ORDER BY")[0] + ")",
            args).fetchone()[0]
        return {"count": total,
                "docs": [{"doc_id": r[0], "family": r[1], "section": r[2], "name": r[3],
                          "level": r[4], "summary": r[5]} for r in rows]}

    def docs_mentioning(self, term: str, family: str | None = None, limit: int | None = None):
        """Docs whose indexed terms (or name/summary) mention `term`, e.g. ssh_config, systemd,
        launchd, sysctl, sudoers."""
        sql = ("SELECT n.id, json_extract(n.props,'$.family'), json_extract(n.props,'$.section'), "
               "n.name, n.label, json_extract(n.props,'$.summary') FROM nodes n "
               "WHERE n.type='doc' AND json_extract(n.props,'$.doc_id') IS NOT NULL AND ("
               " EXISTS (SELECT 1 FROM json_each(json_extract(n.props,'$.mentions')) WHERE value=?) "
               " OR n.name LIKE ? OR json_extract(n.props,'$.summary') LIKE ?)")
        args = [term, "%" + term + "%", "%" + term + "%"]
        if family:
            sql += " AND (json_extract(n.props,'$.family')=? OR n.family LIKE ?)"
            args += [family, family.split("-")[0] + "%"]
        sql += " ORDER BY n.family, n.name"
        if limit:
            sql += " LIMIT %d" % int(limit)
        rows = self.con.execute(sql, args).fetchall()
        total = self.con.execute("SELECT COUNT(*) FROM (" + sql.split(" ORDER BY")[0] + ")", args).fetchone()[0]
        by_family = {}
        for r in rows:
            by_family[r[1]] = by_family.get(r[1], 0) + 1
        return {"term": term, "count": total, "by_family_shown": by_family,
                "docs": [{"doc_id": r[0], "family": r[1], "section": r[2], "name": r[3],
                          "level": r[4], "summary": r[5]} for r in rows]}

    def resolve(self, name: str, label: str, hosts: list[str] | None = None, value: str | None = None):
        all_hosts = self.hosts()
        want = hosts or all_hosts
        _, rows = self.operation(name, label)
        by_host = {}
        for r in rows:
            ep = json.loads(r["ep"])
            by_host[ep["host"]] = (ep, r["opt"])
        out = {"request": {"name": name, "label": label, "value": value}, "hosts": {}}
        # other labels of the same program that could be the synonym on hosts lacking the label
        for fk in want:
            have_prog = self.con.execute("SELECT 1 FROM nodes WHERE id=?", (f"bin:{name}@{fk}",)).fetchone()
            if not have_prog:
                out["hosts"][fk] = {"ok": False, "error": "program_not_installed", "host": fk,
                                    "message": f"{name} is not present on host {fk} in this graph"}
                continue
            if fk not in by_host:
                cls = self.con.execute("SELECT class FROM nodes WHERE id=?", (f"bin:{name}@{fk}",)).fetchone()
                out["hosts"][fk] = {"ok": False, "error": "behaviour_unavailable_on_host", "host": fk,
                                    "class": cls[0] if cls else None,
                                    "message": f"{name} exists on {fk} but no option is labelled '{label}' there; no substitution is made"}
                continue
            ep, opt_id = by_host[fk]
            forms = ep.get("forms") or []
            longs = [f for f in forms if f.startswith("--")]
            shorts = [f for f in forms if not f.startswith("--")]
            form = longs[0] if longs else (shorts[0] if shorts else None)
            arity = ep.get("arity")
            vname = (self.con.execute("SELECT props FROM nodes WHERE id=?", (opt_id,)).fetchone()[0])
            vprops = json.loads(vname)
            v = (vprops.get("value") or {}).get("name")
            fragment = form
            setting = ep.get("setting")
            if arity and arity != "nullary":
                val = value if value is not None else f"<{v or 'value'}>"
                if setting == "optional-arg":
                    fragment = f"{form}[={val}]" if form.startswith("--") else f"{form} [{val}]"
                elif setting == "--arg=V":
                    fragment = f"{form}={val}" if form.startswith("--") else f"{form} {val}"
                else:
                    fragment = f"{form} {val}"
            out["hosts"][fk] = {"ok": True, "argv_fragment": fragment, "form": form, "forms": forms,
                                "arity": arity, "value_kind": ep.get("value_kind"),
                                "class": ep.get("class"), "option": opt_id,
                                "equivalents": [f for f in forms if f != form]}
        return out

    def capability_matrix(self, name: str, label: str, hosts: list[str] | None = None):
        r = self.resolve(name, label, hosts)
        return {fk: (v["argv_fragment"] if v.get("ok") else f"ERROR:{v['error']}") for fk, v in r["hosts"].items()}

    # -- operational surface (2-R41): which programs read a config path / use an env var
    def programs_reading_config(self, path: str, by_prefix: bool = True):
        """Programs whose card lists `path` in config_files[].  Default: exact path or under it."""
        pat = path.rstrip("/")
        if pat.endswith("*"):
            pat, by_prefix = pat.rstrip("*").rstrip("/"), True
        q = ("SELECT p.program, p.family, e.label AS path, e.props AS ep, e.confidence AS score "
             "FROM edges e JOIN nodes p ON p.id=e.src WHERE e.type='reads_config' AND (e.label=?")
        args = [pat]
        if by_prefix:
            q += " OR e.label LIKE ?"
            args.append(pat + "/%")
        q += ")"
        return [{"program": r["program"], "host": r["family"], "path": r["path"],
                 "role": json.loads(r["ep"]).get("role"), "access": json.loads(r["ep"]).get("access"),
                 "confidence": r["score"], "description": (json.loads(r["ep"]).get("description") or "")[:200]}
                for r in self.con.execute(q + " ORDER BY p.program, p.family, e.label", args)]

    def programs_using_env(self, name: str, by_prefix: bool = False):
        """Programs whose card lists `name` in env_vars[]; `PREFIX*` matches by prefix."""
        nm = name
        if nm.endswith("*"):
            nm, by_prefix = nm.rstrip("*"), True
        q = ("SELECT p.program, p.family, e.label AS name, e.props AS ep, e.confidence AS score "
             "FROM edges e JOIN nodes p ON p.id=e.src WHERE e.type='reads_env' AND (e.label=?")
        args = [nm]
        if by_prefix:
            q += " OR e.label LIKE ?"
            args.append(nm + "%")
        q += ")"
        return [{"program": r["program"], "host": r["family"], "name": r["name"],
                 "kind": json.loads(r["ep"]).get("kind"), "confidence": r["score"],
                 "related_option": json.loads(r["ep"]).get("related_option"),
                 "description": (json.loads(r["ep"]).get("description") or "")[:200]}
                for r in self.con.execute(q + " ORDER BY p.program, p.family", args)]

    def top_env_vars(self, n: int = 20):
        """Most widely used environment variables: distinct program cards, distinct program names."""
        return [{"name": r[0], "cards": r[1], "programs": r[2]}
                for r in self.con.execute(
                    "SELECT e.label, COUNT(DISTINCT p.id), COUNT(DISTINCT p.program) "
                    "FROM edges e JOIN nodes p ON p.id=e.src WHERE e.type='reads_env' "
                    "GROUP BY e.label ORDER BY 2 DESC, e.label LIMIT ?", (n,))]

    def top_config_paths(self, n: int = 20):
        return [{"path": r[0], "cards": r[1], "programs": r[2]}
                for r in self.con.execute(
                    "SELECT e.label, COUNT(DISTINCT p.id), COUNT(DISTINCT p.program) "
                    "FROM edges e JOIN nodes p ON p.id=e.src WHERE e.type='reads_config' "
                    "GROUP BY e.label ORDER BY 2 DESC, e.label LIMIT ?", (n,))]

    # -- pattern: programs that consume/provide a kind and have a label
    def pattern(self, consumes: str | None = None, provides: str | None = None, label: str | None = None):
        q = ["SELECT DISTINCT p.id, p.program, p.family FROM nodes p WHERE p.type='program'"]
        args = []
        if consumes:
            q.append("AND EXISTS (SELECT 1 FROM edges e WHERE e.src=p.id AND e.type='consumes' AND e.label=?)")
            args.append(consumes)
        if provides:
            q.append("AND EXISTS (SELECT 1 FROM edges e WHERE e.src=p.id AND e.type='provides' AND e.label=?)")
            args.append(provides)
        if label:
            q.append("AND EXISTS (SELECT 1 FROM nodes o WHERE o.type='option' AND o.program=p.program AND o.family=p.family AND o.label=?)")
            args.append(label)
        return [dict(r) for r in self.con.execute(" ".join(q) + " ORDER BY p.program, p.family", args)]


# --------------------------------------------------------------------------- semantic index
def chunk_text(text: str, max_chars: int = 1100) -> list[str]:
    text = " ".join(text.split())
    if len(text) <= max_chars:
        return [text] if text else []
    chunks = []
    cur = ""
    for sent in text.replace(". ", ".\n").split("\n"):
        if len(cur) + len(sent) + 1 > max_chars and cur:
            chunks.append(cur.strip())
            cur = sent
        else:
            cur = (cur + " " + sent).strip()
    if cur:
        chunks.append(cur.strip())
    return chunks


def semantic_units(cards_dir: str = CARDS_DIR):
    """One unit per program chunk (synopsis + description + option summary) and per option
    (label + description), both resolved to the graph node that owns them."""
    for snap, card, _ in load_cards(cards_dir):
        fk = family_key(snap)
        pv = card["program"]["value"]
        name = pv["name"]
        prog_node = f"bin:{name}@{fk}"
        syn = card["synopsis"]["value"]["text"]
        desc = card["description"]["value"]["text"]
        opts = card["options"]["value"]
        opt_txt = "; ".join(f"{o['label']}: {o.get('description','')[:160]}" for o in opts[:80])
        body = f"{name} — {syn}\n{desc}\nOptions: {opt_txt}"
        for i, ch in enumerate(chunk_text(body)):
            yield {"kind": "program", "ref": prog_node, "family": fk, "program": name,
                   "text": ch, "chunk": i}
        for o in opts:
            t = f"{o['label']} ({', '.join(f['form'] for f in o['forms'])}): {o.get('description','')}"
            yield {"kind": "option", "ref": f"{prog_node}/option/{o['label']}", "family": fk,
                   "program": name, "text": t[:600], "chunk": 0}


def index_semantic(db_path: str = DB_PATH, cards_dir: str = CARDS_DIR, prefer: str = "auto",
                   verbose: bool = True):
    """Embed the units and store vectors in `units`. Returns index metadata."""
    import embed
    con = sqlite3.connect(db_path)
    con.execute("DELETE FROM units")
    units = list(semantic_units(cards_dir))
    texts = [u["text"] for u in units]
    t0 = time.perf_counter()
    emb = embed.open_embedder(prefer, corpus=texts)
    t_build = time.perf_counter() - t0
    t1 = time.perf_counter()
    vecs = emb.embed(texts)
    t_embed = time.perf_counter() - t1
    for u, v in zip(units, vecs):
        con.execute("INSERT INTO units(kind,ref,family,program,text,vec,norm) VALUES (?,?,?,?,?,?,?)",
                    (u["kind"], u["ref"], u["family"], u["program"], u["text"], v.astype(np.float32).tobytes(),
                     float(np.linalg.norm(v))))
    meta = {"embedder_kind": emb.kind, "embedder": emb.name, "dim": int(emb.dim),
            "file_sha256": getattr(emb, "sha256", ""), "model_path": getattr(emb, "model_path", ""),
            "n_units": len(units), "n_program_units": sum(1 for u in units if u["kind"] == "program"),
            "n_option_units": sum(1 for u in units if u["kind"] == "option"),
            "seconds_load": round(t_build, 2), "seconds_embed": round(t_embed, 2),
            "ms_per_unit": round(1000 * t_embed / max(1, len(units)), 2),
            "built_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}
    con.execute("INSERT OR REPLACE INTO meta(key,value) VALUES ('semantic', ?)", (json.dumps(meta),))
    con.commit()
    if verbose:
        print(json.dumps(meta, indent=1))
    return meta


class Semantic:
    def __init__(self, db_path: str = DB_PATH, prefer: str = "auto"):
        import embed
        self.con = sqlite3.connect(db_path)
        r = self.con.execute("SELECT value FROM meta WHERE key='semantic'").fetchone()
        self.meta = json.loads(r[0]) if r else {}
        self.prefer = prefer
        rows = self.con.execute("SELECT unit_id, kind, ref, family, program, text, vec FROM units").fetchall()
        self.ids = [r[0] for r in rows]
        self.kinds = [r[1] for r in rows]
        self.refs = [r[2] for r in rows]
        self.families = [r[3] for r in rows]
        self.programs = [r[4] for r in rows]
        self.texts = [r[5] for r in rows]
        if rows:
            self.M = np.vstack([np.frombuffer(r[6], dtype=np.float32) for r in rows])
        else:
            self.M = np.zeros((0, 1), dtype=np.float32)
        self._emb = None

    def _embedder(self):
        if self._emb is None:
            import embed
            kind = self.meta.get("embedder_kind", "")
            if kind.startswith("bge"):
                d = embed.find_model_dir()
                if not d:
                    raise RuntimeError("semantic index was built with bge-small ONNX but the model file is absent")
                self._emb = embed.OnnxEmbedder(d)
            else:
                self._emb = embed.TfidfEmbedder(self.texts, max_features=self.meta.get("dim", 4096))
        return self._emb

    def query(self, text: str, k: int = 5, kind: str | None = None, aggregate: bool = True):
        emb = self._embedder()
        q = emb.embed([text])[0].astype(np.float32)
        if q.shape[0] != self.M.shape[1]:
            raise RuntimeError(f"query dim {q.shape[0]} != index dim {self.M.shape[1]}")
        scores = self.M @ q
        order = np.argsort(-scores)
        hits = []
        seen = set()
        for i in order:
            if kind and self.kinds[i] != kind:
                continue
            key = self.programs[i] if aggregate else self.refs[i]
            if aggregate and key in seen:
                continue
            seen.add(key)
            hits.append({"score": round(float(scores[i]), 4), "program": self.programs[i],
                         "host": self.families[i], "kind": self.kinds[i], "ref": self.refs[i],
                         "text": self.texts[i][:300]})
            if len(hits) >= k:
                break
        return hits
