#!/usr/bin/env python3
"""lingual/store.py — lingual store builder + the §9 coverage queries (protocol 26 §7–§9).

Store layout (data/lingual, build output, rebuilt per release, nothing hand-edited):

  current -> releases/<release_id>
  releases/<release_id>/records/<kind>.jsonl   one asset per line (protocol 26 §2)
  releases/<release_id>/manifest.json          counts, sha256 of each file, versions
  releases/<release_id>/gate-report.json       per rule: total, fail, examples
  releases/<release_id>/floors.snapshot.json   the floors table the release was built with
  releases/<release_id>/release.json           the release record (§7)
  index.sqlite                                 records(...) + FTS5 over text

CLI
  python3 lingual/store.py build --release <id> --records <dir|jsonl...> [--variant ling-gate-v1]
  python3 lingual/store.py query coverage [--release <id>] [--family ubuntu]
  python3 lingual/store.py query renderability --program ls [--host ubuntu-26.04]
  python3 lingual/store.py query missing [--host ubuntu-26.04]
  python3 lingual/store.py query failures [--rule G-L2] [--family ubuntu]
  python3 lingual/store.py query below-floor | literal-risk | system-gaps
  python3 lingual/store.py query diff --a 2026-12-25.1 --b 2026-12-26.1
  python3 lingual/store.py query cases | route --program ls --host ubuntu-26.04 --forms -l,-a
"""
from __future__ import annotations

import argparse
import collections
import glob
import hashlib
import json
import os
import re
import sqlite3
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import gate as G  # noqa: E402

STORE_ROOT = os.path.join(REPO, "data", "lingual")
CARDS = os.path.join(REPO, "data", "cards")
SYSTEM_JSON = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "LINGUAL-system.json")
CASES_JSON = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "LINGUAL-cases.json")
SCHEMA = "lingual-release-v1"
PROMPT_VERSION = "P-*-v1"


def _now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def family_of(rec: dict) -> str:
    subj = rec.get("subject") or {}
    h = subj.get("host") or rec.get("snapshot") or ""
    if isinstance(h, str) and h:
        return h.split("-arm64")[0].split("-")[0]
    return "both"


def record_file_name(kind: str) -> str:
    return re.sub(r"[^A-Za-z0-9_.-]", "_", kind) + ".jsonl"


# --------------------------------------------------------------------------- build
def build_release(records: list[dict], release_id: str, out_root: str | None = None,
                  floors: dict | None = None, variant: str = G.GATE_VERSION,
                  producer: dict | None = None, built_at: str | None = None,
                  supersedes: str | None = None, prompt_versions: dict | None = None,
                  update_current: bool = True, floors_path: str | None = None) -> dict:
    """Gate every record and write a release directory + index.sqlite (protocol 26 §7–§8)."""
    out_root = out_root or STORE_ROOT
    floors = floors or G.load_floors(floors_path)
    built_at = built_at or _now()
    rdir = os.path.join(out_root, "releases", release_id)
    os.makedirs(os.path.join(rdir, "records"), exist_ok=True)

    # pass 1: duplicate index over the whole candidate set (G-L5 between records)
    idx = G.DuplicateIndex()
    for r in records:
        idx.add(r.get("record_id") or "", r.get("text"))

    # pass 2: gate each asset, normalise the §2 envelope
    gate_cfg = floors.get("global_gate") or {}
    out = []
    for r in records:
        res = G.apply_gate(r, floors=floors, peers=idx, variant=variant)
        rec = dict(res)
        rec.setdefault("lang", "en")
        rec["release"] = {"id": release_id, "built_at": built_at, "supersedes": supersedes}
        rec["family"] = family_of(rec)
        rec.setdefault("record_id", f"ling:{rec.get('snapshot', 'both')}/{rec.get('subject', {}).get('id')}/{rec.get('kind')}/r1")
        rec.setdefault("review", {"status": "auto-accepted", "by": f"lingual/gate.py:{variant}", "at": built_at[:10]})
        rec["review"]["by"] = f"lingual/gate.py:{variant}"
        out.append(rec)
    out.sort(key=lambda x: (x.get("kind") or "", x.get("record_id") or ""))

    # records/<kind>.jsonl
    by_kind = collections.OrderedDict()
    for rec in out:
        by_kind.setdefault(rec["kind"], []).append(rec)
    files = {}
    for kind, recs in sorted(by_kind.items()):
        fn = record_file_name(kind)
        path = os.path.join(rdir, "records", fn)
        with open(path, "w") as f:
            for rec in recs:
                f.write(json.dumps(rec, ensure_ascii=False) + "\n")
        files[f"records/{fn}"] = {"records": len(recs), "sha256": sha256_file(path),
                                  "bytes": os.path.getsize(path)}

    # floors.snapshot.json (the table this release was gated with)
    with open(os.path.join(rdir, "floors.snapshot.json"), "w") as f:
        json.dump(floors, f, indent=1, sort_keys=False)

    # release-level counts
    counts_by_kind = {}
    for kind, recs in sorted(by_kind.items()):
        st = collections.Counter(r["gate"]["status"] for r in recs)
        counts_by_kind[kind] = {"n": len(recs), "pass": st.get("pass", 0),
                                "below_floor": st.get("below_floor", 0), "rejected": st.get("rejected", 0)}
    st_all = collections.Counter(r["gate"]["status"] for r in out)
    counts = {"total": len(out), "by_kind": counts_by_kind, "by_status": dict(st_all),
              "pass": st_all.get("pass", 0), "below_floor": st_all.get("below_floor", 0),
              "rejected": st_all.get("rejected", 0)}

    # gate-report.json: per rule: total, fail, examples
    rule_names = ["G-L1", "G-L2", "G-L3", "G-L4", "G-L5", "G-L6", "G-L7"]
    rep_rules = {rn: {"total": len(out), "fail": 0, "examples": []} for rn in rule_names}
    by_kind_rule = collections.defaultdict(lambda: collections.Counter())
    for rec in out:
        for f in rec["gate"]["failures"]:
            rn = f.split()[0]
            d = rep_rules.setdefault(rn, {"total": len(out), "fail": 0, "examples": []})
            d["fail"] += 1
            by_kind_rule[rec["kind"]][rn] += 1
            if len(d["examples"]) < 8:
                d["examples"].append({"record_id": rec["record_id"], "kind": rec["kind"],
                                      "failure": f, "text": (rec.get("text") or "")[:300]})
    gate_report = {
        "release_id": release_id, "rule_version": variant, "generated": built_at,
        "thresholds": {"support_mean_min": (gate_cfg.get("sentence_support") or {}).get("mean_min", 0.80),
                       "support_drop_below": (gate_cfg.get("sentence_support") or {}).get("per_sentence_drop_below", 0.6),
                       "invented_terms_max": (gate_cfg.get("invented_terms") or {}).get("max", 0)},
        "counts": counts,
        "rules": rep_rules,
        "by_kind": {k: {"n": counts_by_kind[k]["n"], "fail_by_rule": dict(by_kind_rule[k]),
                        "status": {s: counts_by_kind[k][s] for s in ("pass", "below_floor", "rejected")}}
                    for k in sorted(by_kind)},
    }
    with open(os.path.join(rdir, "gate-report.json"), "w") as f:
        json.dump(gate_report, f, indent=1)

    manifest = {
        "schema": SCHEMA, "release_id": release_id, "built_at": built_at,
        "supersedes": supersedes, "gate_version": variant, "floors_version": "floors v1",
        "floors_sha256": sha256_file(os.path.join(rdir, "floors.snapshot.json")),
        "prompt_versions": prompt_versions or {k: PROMPT_VERSION for k in by_kind},
        "producer": producer or {"method": "mixed", "model": None, "recipe": None},
        "counts": counts, "files": files,
    }
    with open(os.path.join(rdir, "manifest.json"), "w") as f:
        json.dump(manifest, f, indent=1)
    manifest_sha = sha256_file(os.path.join(rdir, "manifest.json"))

    release_record = {
        "release_id": release_id, "built_at": built_at,
        "producer": manifest["producer"], "floors_version": "floors v1", "gate_version": variant,
        "prompt_versions": manifest["prompt_versions"],
        "counts": {"by_kind": counts_by_kind, "pass": counts["pass"], "below_floor": counts["below_floor"],
                   "rejected": counts["rejected"], "total": counts["total"]},
        "manifest_sha256": manifest_sha,
    }
    with open(os.path.join(rdir, "release.json"), "w") as f:
        json.dump(release_record, f, indent=1)

    # index.sqlite (records + FTS5 over text) — one index for all releases
    build_index(out_root, release_id, out)
    if update_current:
        with open(os.path.join(out_root, "current"), "w") as f:
            f.write(release_id + "\n")
    return {"release": release_record, "dir": rdir, "gate_report": gate_report}


def build_index(out_root: str, release_id: str, records: list[dict]) -> str:
    """Rebuild data/lingual/index.sqlite from every release on disk (+ the FTS5 table)."""
    db = os.path.join(out_root, "index.sqlite")
    if os.path.exists(db):
        os.remove(db)
    con = sqlite3.connect(db)
    con.executescript("""
        create table records(
          rowid integer primary key,
          record_id text, kind text, subject_type text, subject_id text, program text,
          family text, snapshot text, status text, pass int, below_floor int, above_cap int,
          short_of_target int, words int, support real, support_mode text, literal_support real,
          invented int, invented_terms text, failures text, dup_hash text, text_sha256 text,
          producer_method text, model text, prompt_id text, release text, file text, text text);
        create table meta(key text primary key, value text);
        create virtual table records_fts using fts5(text, content='records', content_rowid='rowid',
                                                    tokenize='unicode61');
    """)
    rroot = os.path.join(out_root, "releases")
    n = 0
    for rel in sorted(os.listdir(rroot)) if os.path.isdir(rroot) else []:
        d = os.path.join(rroot, rel, "records")
        if not os.path.isdir(d):
            continue
        for fn in sorted(os.listdir(d)):
            if not fn.endswith(".jsonl"):
                continue
            for line in open(os.path.join(d, fn)):
                if not line.strip():
                    continue
                r = json.loads(line)
                subj = r.get("subject") or {}
                g = r.get("gate") or {}
                status = g.get("status") or ("pass" if g.get("pass") else "rejected")
                m = r.get("metrics") or {}
                p = r.get("producer") or {}
                con.execute(
                    "insert into records(record_id,kind,subject_type,subject_id,program,family,snapshot,status,"
                    "pass,below_floor,above_cap,short_of_target,words,support,support_mode,literal_support,"
                    "invented,invented_terms,failures,dup_hash,text_sha256,producer_method,model,prompt_id,"
                    "release,file,text) values(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                    (r.get("record_id"), r.get("kind"), subj.get("type"), subj.get("id"),
                     subj.get("program") or (subj.get("id", "").split(":")[1] if str(subj.get("id", "")).startswith("opt:") else None),
                     r.get("family") or family_of(r), r.get("snapshot"), status,
                     int(bool(g.get("pass"))), int(bool((r.get("floor") or {}).get("below_floor"))),
                     int(bool((r.get("floor") or {}).get("above_cap"))),
                     int(bool((r.get("floor") or {}).get("short_of_target"))),
                     m.get("words"), m.get("mean_sentence_support"), m.get("support_mode"),
                     m.get("literal_support"), len(m.get("invented_terms") or []),
                     json.dumps(m.get("invented_terms") or []), json.dumps(g.get("failures") or []),
                     m.get("dup_hash"), r.get("text_sha256"), p.get("method"), p.get("model"),
                     p.get("prompt_id"), rel, f"releases/{rel}/records/{fn}", r.get("text") or ""))
                n += 1
    con.execute("insert into records_fts(rowid, text) select rowid, text from records")
    con.execute("insert into meta values('releases', ?)", (",".join(sorted(os.listdir(rroot) if os.path.isdir(rroot) else [])),))
    con.execute("insert into meta values('records', ?)", (str(n),))
    con.execute("insert into meta values('built_at', ?)", (_now(),))
    con.commit()
    con.execute("insert into records_fts(records_fts) values('optimize')")
    con.commit()
    con.close()
    return db


# --------------------------------------------------------------------------- queries
class Store:
    """Read side of the store: the §9 coverage queries over index.sqlite + the release JSONL."""

    def __init__(self, root: str | None = None, release: str | None = None):
        self.root = root or STORE_ROOT
        self.db = os.path.join(self.root, "index.sqlite")
        self.con = sqlite3.connect(self.db)
        self.con.row_factory = sqlite3.Row
        if release is None:
            cur = os.path.join(self.root, "current")
            release = open(cur).read().strip() if os.path.exists(cur) else None
        self.release = release

    def close(self):
        self.con.close()

    # 1
    def coverage_by_kind(self, family: str | None = None, release: str | None = None) -> list[dict]:
        q = ("select kind, status, count(*) n from records where release = ?"
             + (" and family = ?" if family else "") + " group by kind, status order by kind, status")
        args = [release or self.release]
        if family:
            args.append(family)
        rows = self.con.execute(q, args).fetchall()
        agg = collections.OrderedDict()
        for r in rows:
            d = agg.setdefault(r["kind"], {"kind": r["kind"], "total": 0, "pass": 0, "below_floor": 0,
                                           "rejected": 0, "missing": 0})
            d[r["status"]] = r["n"]
            d["total"] += r["n"]
        return list(agg.values())

    # 2
    def card_renderability(self, program: str, host: str | None = None, release: str | None = None) -> dict:
        q = ("select kind, count(*) n, sum(pass) np from records where release = ? and status is not null"
             " and (program = ? or subject_id = ?)" + (" and family = ?" if host else "") + " group by kind")
        args = [release or self.release, program, f"prog:{program}"]
        if host:
            args.append(host.split("-")[0])
        rows = self.con.execute(q, args).fetchall()
        have = {r["kind"]: {"n": r["n"], "pass": r["np"] or 0} for r in rows}
        expected = ["card.description", "card.synopsis", "card.usage", "card.outcome",
                    "option.description", "option.label", "option.value_description", "env_var", "config_path"]
        return {"program": program, "host": host,
                "passing": {k: v for k, v in have.items() if v["pass"]},
                "failing": {k: v for k, v in have.items() if not v["pass"]},
                "missing": [k for k in expected if k not in have]}

    # 3
    def missing_assets(self, cards_dir: str | None = None, host: str | None = None, limit: int = 20) -> dict:
        """Records that exist in the card store and have no asset of their kind in this release."""
        cards_dir = cards_dir or CARDS
        have = {(r["kind"], r["subject_id"]) for r in self.con.execute(
            "select kind, subject_id from records where release = ?", (self.release,)).fetchall()}
        snaps = sorted(d for d in os.listdir(cards_dir) if os.path.isdir(os.path.join(cards_dir, d))
                       and not d.startswith("_"))
        if host:
            snaps = [s for s in snaps if s.startswith(host)]
        miss = collections.Counter()
        samples = collections.defaultdict(list)
        for snap in snaps:
            for p in glob.glob(os.path.join(cards_dir, snap, "*", "card.json")):
                c = json.load(open(p))
                prog = (c.get("program", {}).get("value", {}) or {}).get("name") or os.path.basename(os.path.dirname(p))
                exp = [("card.description", f"prog:{prog}"), ("card.synopsis", f"prog:{prog}"),
                       ("card.usage", f"prog:{prog}"), ("card.outcome", f"prog:{prog}")]
                for o in (c.get("options", {}).get("value") or []):
                    exp.append(("option.description", o["id"]))
                    exp.append(("option.label", o["id"]))
                    if isinstance(o.get("value"), dict) and (o.get("arity") or "nullary") != "nullary":
                        exp.append(("option.value_description", o["id"]))
                for e in (c.get("env_vars", {}).get("value") or []):
                    exp.append(("env_var", f"env:{e.get('name')}"))
                for g in (c.get("config_files", {}).get("value") or []):
                    exp.append(("config_path", f"cfg:{g.get('path')}"))
                for kind, sid in exp:
                    if (kind, sid) not in have:
                        miss[kind] += 1
                        if len(samples[kind]) < limit:
                            samples[kind].append({"subject_id": sid, "program": prog, "snapshot": snap})
        return {"release": self.release, "snapshots": len(snaps), "missing_by_kind": dict(miss),
                "total_missing": sum(miss.values()), "samples": dict(samples)}

    # 4
    def gate_failures_by_rule(self, rule: str | None = None, family: str | None = None) -> dict:
        q = "select record_id, kind, family, failures, text from records where release = ?"
        args = [self.release]
        if family:
            q += " and family = ?"
            args.append(family)
        out = collections.Counter()
        examples = collections.defaultdict(list)
        for r in self.con.execute(q, args):
            for f in json.loads(r["failures"] or "[]"):
                rn = f.split()[0]
                if rule and rn != rule:
                    continue
                out[rn] += 1
                if len(examples[rn]) < 5:
                    examples[rn].append({"record_id": r["record_id"], "kind": r["kind"],
                                         "failure": f, "text": (r["text"] or "")[:200]})
        return {"by_rule": dict(out), "examples": dict(examples)}

    # 5
    def below_floor(self) -> list[dict]:
        q = ("select record_id, kind, family, words, status, failures from records where release = ? "
             "and (below_floor = 1 or short_of_target = 1) order by kind, words")
        return [dict(r) for r in self.con.execute(q, (self.release,)).fetchall()]

    # 6
    def literal_risk(self) -> list[dict]:
        q = "select record_id, kind, family, invented, invented_terms, text from records where release = ? and invented > 0"
        return [dict(r) for r in self.con.execute(q, (self.release,)).fetchall()]

    # 7
    def system_gaps(self, system_json: str | None = None) -> dict:
        d = json.load(open(system_json or SYSTEM_JSON))
        gaps = [k["knob"] for k in d["knobs"] if not k.get("documented")]
        have = {}
        for r in self.con.execute("select record_id, subject_id, status, pass from records where release = ? and kind = 'system_knob'",
                                  (self.release,)):
            have[r["subject_id"]] = {"record_id": r["record_id"], "status": r["status"], "pass": r["pass"]}
        knobs = ["knob:" + k for k in gaps]
        return {"knobs_total": len(d["knobs"]), "undocumented": len(gaps), "undocumented_knobs": gaps,
                "documented": len(d["knobs"]) - len(gaps), "gaps_with_asset": [k for k in knobs if k in have],
                "undocumented_with_no_asset": [k for k in knobs if k not in have],
                "assets_total": sum(1 for k in have if k.startswith("knob:"))}

    # 8
    def release_diff(self, a: str, b: str) -> dict:
        def load(rel):
            out = {}
            d = os.path.join(self.root, "releases", rel, "records")
            for fn in glob.glob(os.path.join(d, "*.jsonl")):
                for l in open(fn):
                    r = json.loads(l)
                    out[r["record_id"]] = r.get("text_sha256") or G.text_hash(r.get("text"))
            return out
        ra, rb = load(a), load(b)
        added = sorted(set(rb) - set(ra))
        withdrawn = sorted(set(ra) - set(rb))
        changed = sorted(k for k in set(ra) & set(rb) if ra[k] != rb[k])
        return {"a": a, "b": b, "n_a": len(ra), "n_b": len(rb), "added": added, "withdrawn": withdrawn,
                "changed": changed, "unchanged": len(set(ra) & set(rb)) - len(changed)}

    # 9
    def case_coverage(self, cases_json: str | None = None, release: str | None = None) -> dict:
        d = json.load(open(cases_json or CASES_JSON))
        release = release or self.release
        rows = self.con.execute("select record_id, kind, subject_id, program, family, status, pass "
                                "from records where release = ?", (release,)).fetchall()
        opt = {}
        knobs = {}
        for r in rows:
            subj = r["subject_id"] or ""
            if r["kind"] == "option.description" and subj.startswith("opt:") and "@" in subj:
                try:
                    base, host = subj[4:].rsplit("@", 1)
                    prog, form = base.split(":", 1)
                except Exception:
                    continue
                opt[(host.split("-")[0], prog, form)] = r["status"]
            elif r["kind"] == "system_knob":
                knobs[subj] = r["status"]
        fams = ["macos", "ubuntu"]
        out_cases = []
        for c in d["cases"]:
            exp = c.get("expected") or {}
            prog = exp.get("program")
            forms = exp.get("option_forms") or []
            hosts = fams if c.get("host") == "both" else [c["host"].split("-")[0]]
            checks = []
            for f in forms:
                st = {h: opt.get((h, prog, f)) for h in hosts}
                checks.append({"form": f, "status_by_host": st,
                               "pass": any(v == "pass" for v in st.values())})
            kn = c.get("system_knob")
            if kn:
                checks.append({"knob": kn, "status_by_host": {"all": knobs.get("knob:" + kn)},
                               "pass": knobs.get("knob:" + kn) == "pass"})
            out_cases.append({"id": c["id"], "group": c.get("group"), "program": prog, "checks": checks,
                              "all_pass": bool(checks) and all(x["pass"] for x in checks)})
        n = len(out_cases)
        return {"release": release, "cases": n,
                "cases_with_checks": sum(1 for c in out_cases if c["checks"]),
                "cases_all_pass": sum(1 for c in out_cases if c["all_pass"]),
                "checks_total": sum(len(c["checks"]) for c in out_cases),
                "checks_pass": sum(1 for c in out_cases for x in c["checks"] if x["pass"]),
                "detail": out_cases}

    # 10
    def route_coverage(self, program: str | None = None, host: str | None = None,
                       forms: list[str] | None = None, knob: str | None = None) -> dict:
        """The asset text an agent would read for a resolved route (program / option forms / knob)."""
        out = {"program": program, "host": host, "assets": []}
        fam = host.split("-")[0] if host else None
        if program:
            q = ("select record_id, kind, subject_id, status, pass, text, words, support from records "
                 "where release = ? and (program = ? or subject_id = ?)")
            args = [self.release, program, f"prog:{program}"]
            if fam:
                q += " and family = ?"
                args.append(fam)
            for r in self.con.execute(q + " order by pass desc, kind", args):
                if r["kind"] in ("option.description", "card.description", "card.synopsis", "card.usage",
                                 "card.outcome", "env_var", "config_path"):
                    out["assets"].append(dict(r))
        for f in forms or []:
            if not program:
                continue
            for r in self.con.execute(
                    "select record_id, kind, subject_id, status, pass, text, words, support from records "
                    "where release = ? and kind = 'option.description' and subject_id like ?",
                    (self.release, f"opt:{program}:{f}@%")):
                out["assets"].append(dict(r))
        if knob:
            for r in self.con.execute(
                    "select record_id, kind, subject_id, status, pass, text, words, support from records "
                    "where release = ? and subject_id = ?", (self.release, "knob:" + knob)):
                out["assets"].append(dict(r))
        return out

    # FTS (the store's text search, §8 index)
    def search(self, q: str, limit: int = 20) -> list[dict]:
        rows = self.con.execute(
            "select r.record_id, r.kind, r.status, snippet(records_fts, 0, '[', ']', '…', 12) s "
            "from records_fts f join records r on r.rowid = f.rowid where records_fts match ? "
            "and r.release = ? order by rank limit ?", (q, self.release, limit)).fetchall()
        return [dict(r) for r in rows]


# --------------------------------------------------------------------------- CLI
def _load_records_from(paths: list[str]) -> list[dict]:
    recs = []
    for p in paths:
        files = []
        if os.path.isdir(p):
            files = sorted(glob.glob(os.path.join(p, "*.jsonl")) + glob.glob(os.path.join(p, "records", "*.jsonl")))
        else:
            files = [p]
        for fn in files:
            for l in open(fn):
                if l.strip():
                    recs.append(json.loads(l))
    return recs


def main():
    ap = argparse.ArgumentParser(description="lingual store (protocol 26 §8–§9)")
    sub = ap.add_subparsers(dest="cmd", required=True)
    b = sub.add_parser("build")
    b.add_argument("--records", nargs="+", required=True)
    b.add_argument("--release", required=True)
    b.add_argument("--variant", default=G.GATE_VERSION)
    b.add_argument("--supersedes", default=None)
    b.add_argument("--no-current", action="store_true")
    q = sub.add_parser("query")
    q.add_argument("what", choices=["coverage", "renderability", "missing", "failures", "below-floor",
                                    "literal-risk", "system-gaps", "diff", "cases", "route", "search"])
    q.add_argument("--release", default=None)
    q.add_argument("--variant", default=None)
    q.add_argument("--family", default=None)
    q.add_argument("--host", default=None)
    q.add_argument("--program", default=None)
    q.add_argument("--forms", default="")
    q.add_argument("--knob", default=None)
    q.add_argument("--rule", default=None)
    q.add_argument("--a", default=None)
    q.add_argument("--b", default=None)
    q.add_argument("--q", default=None)
    a = ap.parse_args()
    if a.cmd == "build":
        records = _load_records_from(a.records)
        res = build_release(records, a.release, variant=a.variant, supersedes=a.supersedes,
                            update_current=not a.no_current)
        print(json.dumps({"release": res["release"], "dir": res["dir"]}, indent=1))
        return
    s = Store(release=a.release)
    try:
        if a.what == "coverage":
            out = s.coverage_by_kind(family=a.family)
        elif a.what == "renderability":
            out = s.card_renderability(a.program, a.host)
        elif a.what == "missing":
            out = s.missing_assets(host=a.host)
        elif a.what == "failures":
            out = s.gate_failures_by_rule(rule=a.rule, family=a.family)
        elif a.what == "below-floor":
            out = s.below_floor()
        elif a.what == "literal-risk":
            out = s.literal_risk()
        elif a.what == "system-gaps":
            out = s.system_gaps()
        elif a.what == "diff":
            out = s.release_diff(a.a, a.b)
        elif a.what == "cases":
            out = s.case_coverage()
        elif a.what == "route":
            out = s.route_coverage(program=a.program, host=a.host,
                                   forms=[x for x in a.forms.split(",") if x], knob=a.knob)
        else:
            out = s.search(a.q or "")
        print(json.dumps(out, indent=1)[:20000])
    finally:
        s.close()


if __name__ == "__main__":
    main()
