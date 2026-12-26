#!/usr/bin/env python3
"""Runtime retrieval: bge-small intent embedding + host prefilter over the F1 semantic index,
expanded into candidate cards (program + host-valid operations) for the per-turn prompt and
per-turn grammar (H-grammar).

Retrieval is the same index F1 built (data/graph/graph.db `units`, bge-small-en-v1.5 int8 ONNX);
the runtime adds (a) a host prefilter — only units of the requested host's snapshot are scored,
(b) a lexical boost for program names that appear in the request, and (c) a label-level ranking
inside each candidate card so the prompt/grammar can be bounded to M operations per card.
"""
from __future__ import annotations

import json
import os
import re
import sqlite3
import sys
import time

import numpy as np

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(REPO, "probes", "graph"))
import embed  # noqa: E402

GRAPH_DIR = os.path.join(REPO, "data", "graph")
DB = os.path.join(GRAPH_DIR, "graph.db")
CARDS = os.path.join(GRAPH_DIR, "cards")
SNAP = {"macos-27.3": "macos-27.3-arm64-2026-12-23", "ubuntu-26.04": "ubuntu-26.04-arm64-2026-12-23",
        "alpine-3.24": "alpine-3.24-arm64-2026-12-23", "fedora-45": "fedora-45-arm64-2026-12-23"}
# 2-R60: the sample graph store's snapshot dirs follow what is in data/graph/cards
if os.path.join(REPO, "harvest") not in sys.path:
    sys.path.insert(0, os.path.join(REPO, "harvest"))
import snapselect as _SS  # noqa: E402
SNAP = _SS.resolve_store_snaps(CARDS, SNAP)
HOST_LABEL = {"macos-27.3": "macOS 27.3 (bsd tools)", "ubuntu-26.04": "Ubuntu 26.04 (uutils coreutils / GNU)",
              "alpine-3.24": "Alpine 3.24 (busybox)", "fedora-45": "Fedora 45 (GNU)"}


class RuntimeIndex:
    def __init__(self, db_path: str = DB, cards_dir: str = CARDS, prefer: str = "auto"):
        self.con = sqlite3.connect(db_path)
        rows = self.con.execute("SELECT unit_id, kind, ref, family, program, text, vec FROM units").fetchall()
        self.kinds = [r[1] for r in rows]
        self.refs = [r[2] for r in rows]
        self.families = [r[3] for r in rows]
        self.programs = [r[4] for r in rows]
        self.texts = [r[5] for r in rows]
        self.M = np.vstack([np.frombuffer(r[6], dtype=np.float32) for r in rows])
        meta = self.con.execute("SELECT value FROM meta WHERE key='semantic'").fetchone()
        self.meta = json.loads(meta[0]) if meta else {}
        self.emb = embed.open_embedder(prefer) if not self.meta.get("embedder_kind", "").startswith("bge") else \
            embed.OnnxEmbedder(embed.find_model_dir())
        # per-host index slices
        self.host_idx = {}
        for i, f in enumerate(self.families):
            self.host_idx.setdefault(f, []).append(i)
        # host-valid labels per (host, program) from the graph
        self.labels = {}
        for prog, fam, label, props in self.con.execute(
                "SELECT program, family, label, props FROM nodes WHERE type='option'"):
            p = json.loads(props)
            self.labels.setdefault((fam, prog), {})[label] = {
                "forms": [f["form"] for f in p["forms"]], "arity": p.get("arity"), "setting": p.get("setting"),
                "description": (p.get("description") or "").replace("\n", " "),
                "value": p.get("value"), "label_basis": p.get("label_basis"),
                "confidence": (p.get("confidence") or {}).get("score")}
        self.cards = {}
        for fam, snap in SNAP.items():
            d = os.path.join(cards_dir, snap)
            if not os.path.isdir(d):
                continue
            for fn in os.listdir(d):
                if not fn.endswith(".json"):
                    continue
                c = json.load(open(os.path.join(d, fn)))
                name = c["program"]["value"]["name"]
                self.cards[(fam, name)] = {
                    "synopsis": c["synopsis"]["value"]["text"],
                    "description": " ".join(c["description"]["value"]["text"].split()),
                    "program_class": c["program"]["value"].get("class")}
        self.t_embed = []

    def embed_query(self, text: str) -> np.ndarray:
        t = time.perf_counter()
        v = self.emb.embed([text])[0].astype(np.float32)
        self.t_embed.append((time.perf_counter() - t) * 1000.0)
        return v

    def retrieve(self, host: str, query: str, k: int = 5, m_labels: int = 14, lexical_boost: float = 0.08,
                 label_lex_boost: float = 0.0):
        """Return candidate cards for `host`; timed (embed_ms, score_ms)."""
        t0 = time.perf_counter()
        q = self.embed_query(query)
        embed_ms = (time.perf_counter() - t0) * 1000.0
        t1 = time.perf_counter()
        idx = np.array(self.host_idx.get(host, []), dtype=np.int64)
        scores = self.M[idx] @ q
        prog_best, opt_scores = {}, {}
        for j, s in zip(idx, scores):
            p = self.programs[j]
            kind = self.kinds[j]
            if kind == "program":
                prog_best[p] = max(prog_best.get(p, -9.0), float(s))
            else:
                lab = self.refs[j].rsplit("/option/", 1)[-1]
                opt_scores.setdefault(p, {})[lab] = max(opt_scores.get(p, {}).get(lab, -9.0), float(s))
        words = set(re.findall(r"[a-z0-9_.-]+", query.lower()))
        for p, d in opt_scores.items():
            prog_best[p] = max(prog_best.get(p, -9.0), max(d.values()))
        for p in list(prog_best):
            if p.lower() in words or (len(p) > 2 and p.lower() in query.lower().split()):
                prog_best[p] += lexical_boost
            if label_lex_boost > 0:
                qwords = {w for w in words if len(w) > 2}
                best = 0.0
                for l in self.labels.get((host, p), {}):
                    lt = {t for t in re.split(r"[-_]", l.lower()) if t and t != "short"}
                    if lt:
                        best = max(best, len(lt & qwords) / len(lt))
                prog_best[p] += label_lex_boost * best
        order = sorted(prog_best.items(), key=lambda kv: -kv[1])[:k]
        cands = []
        for p, s in order:
            labs = self.labels.get((host, p), {})
            ranked = sorted(labs.keys(), key=lambda l: -(opt_scores.get(p, {}).get(l, -1.0)))
            keep = ranked[:m_labels]
            # never drop labels the user literally typed (e.g. "--reverse" or "-n")
            for l in ranked[m_labels:]:
                forms = labs[l]["forms"]
                if any(f in query.split() or (len(f) > 3 and f in query) for f in forms):
                    keep.append(l)
            cands.append({"program": p, "score": round(s, 4),
                          "labels": [{"label": l, "score": round(opt_scores.get(p, {}).get(l, -1.0), 4),
                                      **labs[l]} for l in keep],
                          "n_labels_total": len(labs),
                          "truncated": len(labs) > len(keep),
                          "synopsis": self.cards.get((host, p), {}).get("synopsis", ""),
                          "description": self.cards.get((host, p), {}).get("description", "")})
        score_ms = (time.perf_counter() - t1) * 1000.0
        return {"candidates": cands, "embed_ms": embed_ms, "score_ms": score_ms,
                "retrieval_ms": embed_ms + score_ms}
