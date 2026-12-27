#!/usr/bin/env python3
"""claims/claimlib.py — the claim ledger core (protocol 28, 2-R63).

One subject, one predicate, one value, one source.  The ledger is append-only JSONL per
ingestion source (`data/claims/<source_id>/<release>.jsonl`, git-ignored) and a rebuildable
SQLite index (`data/claims/claims.db`) that holds the metadata of every claim plus the byte
offset of its line, so a query reads the value from the ledger file itself.

  claim_id   content-addressed: sha256(subject, predicate, value_hash, source_hash)
  subject    id, protocol 28 §8          (program:<family>:<name>, option:<family>:<program>:<label>,
                                          env:<NAME>, config:<path>, knob:<domain>:<key>,
                                          package:<manager>:<name>, doc:<family>:<section>:<name>,
                                          capability:<kebab>, service:<family>:<name>, ctx:...)
  predicate  ontology, protocol 28 §4.1 (+ protocol 31 §2 + the 2-R63 extensions below)
  value      typed: vtype in VTYPES
  qualifiers unit / when / scope / language / page / family / actor / context
  source     {tier T1–T9, source_id, release, record}  record = file+pointer+line+sha256 (anchor)
  licence    licence of the string (protocol 28 §3)
  method     verbatim | extracted | summarised | generated | observed | mapped | inferred
  confidence 0–1
  status     active | superseded_by | conflict | proposed
"""
from __future__ import annotations

import hashlib
import json
import os
import sqlite3
import re

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
LEDGER_ROOT = os.path.join(REPO, "data", "claims")
DB_PATH = os.path.join(LEDGER_ROOT, "claims.db")
CLAIM_VERSION = "claim-v1"
RETRIEVED_AT = "2026-12-26"

METHODS = ["verbatim", "extracted", "summarised", "generated", "observed", "mapped", "inferred"]
TIERS = ["T1", "T2", "T3", "T4", "T5", "T6", "T7", "T8", "T9"]
STATUSES = ["active", "superseded_by", "conflict", "proposed"]
VTYPES = ["text", "enum", "bool", "number", "path", "list", "ref", "absent", "record"]

# Licence codes used by the 2-R63 migration.  The corpus stores carry no per-page licence
# (2-R14 audits model assets only); the code says which regime governs the string and where
# the licence ledger resolves it.  Validation only requires the field to be present.
LIC = {
    "corpus": "corpus:per-page (T1 man/help/completions; licence of the shipped page, audit 2-R14)",
    "corpus-doc": "corpus:per-page (T1 documentation page; licence of the shipped page, audit 2-R14)",
    "unit": "unit-file (T1 systemd/launchd unit shipped by the distribution; licence per package)",
    "etc-observed": "host-observation (T3 /etc tree; factual state, NOASSERTION)",
    "package": "package-manifest (T4 vendor package DB; per-package licence in the record's `license`)",
    "curated": "MIT OR Apache-2.0 (project-curated T5, codex-engine repository)",
    "surface": "host-observation (T2/T3 system surface probe; factual state, NOASSERTION)",
}

# Predicate ontology.  value = (group, allowed vtypes, origin)
#   group follows protocol 28 §5 (declared / text / state / packaging / relation / meta)
#   origin: "core" = 28 §4.1 verbatim; "p31" = protocol 31 §2; "ext" = 2-R63 extension
PREDICATES = {
    # --- program surface, declared
    "is_a": ("declared", ["record", "text", "enum"], "core"),
    "has_option": ("declared", ["record"], "core"),
    "has_subcommand": ("declared", ["record"], "core"),
    "has_operand": ("declared", ["record"], "core"),
    "has_env": ("declared", ["record"], "core"),
    "has_config": ("declared", ["record"], "core"),
    "has_knob": ("declared", ["record"], "core"),
    "has_alias": ("declared", ["text", "list"], "core"),
    "has_default": ("declared", ["text", "number", "bool", "enum", "list", "record"], "core"),
    "has_value_domain": ("declared", ["list", "record", "text"], "core"),
    "has_type": ("declared", ["text", "enum"], "core"),
    "has_format": ("declared", ["text", "enum"], "core"),
    "has_usage": ("declared", ["record", "text"], "core"),
    "has_outcome": ("declared", ["record"], "core"),
    "has_example": ("declared", ["record", "text"], "core"),
    "read_when": ("declared", ["text"], "core"),
    "precedence": ("declared", ["list", "record"], "core"),
    "effects": ("declared", ["list", "record"], "core"),
    "requires": ("declared", ["record", "list", "ref"], "core"),
    "provides": ("declared", ["record", "ref", "text"], "p31"),
    "consumes": ("declared", ["record", "list", "ref"], "core"),
    "sees_also": ("relation", ["list", "record"], "core"),
    "equivalent_to": ("relation", ["ref", "record"], "core"),
    "resolves_to": ("declared", ["ref", "text"], "core"),
    "deviates_from": ("relation", ["ref", "record"], "core"),
    "shadowed_by": ("relation", ["ref"], "core"),
    "documents": ("relation", ["ref", "record"], "core"),
    "belongs_to_level": ("declared", ["enum"], "core"),
    "describes_format": ("relation", ["path", "text"], "core"),
    "describes_knob": ("relation", ["text", "path", "record"], "core"),
    "describes_syscall": ("relation", ["text", "ref"], "core"),
    "has_doc": ("declared", ["record"], "core"),
    "has_label": ("text", ["text", "record"], "core"),
    "has_description": ("text", ["text", "record"], "core"),
    "has_summary": ("text", ["text", "record"], "core"),
    "shipped_by_package": ("packaging", ["ref", "text"], "core"),
    "installed_at": ("packaging", ["path", "text"], "core"),
    "owned_by_package": ("packaging", ["ref", "record"], "core"),
    "pkg_desc": ("packaging", ["text"], "core"),
    "pkg_caveats": ("packaging", ["text", "record"], "core"),
    "intent_example": ("text", ["text", "record"], "core"),
    "seed_text": ("text", ["text"], "core"),
    # --- protocol 31 capability satisfaction
    "satisfies": ("state", ["record", "enum"], "p31"),
    "gap": ("state", ["record", "enum"], "p31"),
    "fills_gap": ("state", ["record", "ref"], "p31"),
    "no_equivalent": ("state", ["record", "enum"], "p31"),
    # --- protocol 34 capability accounting (the universal capability layer, 2-R73)
    "provides_op": ("declared", ["record"], "p34"),
    "via_subcommand": ("declared", ["record", "text"], "p34"),
    "uses_option": ("declared", ["record"], "p34"),
    "configured_by": ("declared", ["record"], "p34"),
    "acts_on": ("declared", ["text", "enum"], "p34"),
    "requires_privilege": ("declared", ["enum", "text"], "p34"),
    "has_effect": ("declared", ["record"], "p34"),
    "level_of": ("state", ["record", "enum"], "p34"),
    # --- 2-R63 extensions (registered, documented in the 2-R63 report §3)
    "has_field": ("meta", ["record", "list", "text", "number", "bool", "path", "enum", "absent"], "ext"),
    "card_meta": ("meta", ["record"], "ext"),
    "has_exec": ("declared", ["list", "record"], "ext"),
    "has_enablement": ("state", ["record", "enum"], "ext"),
    "installed": ("state", ["record", "bool"], "ext"),
    # 2-R66a extensions (T7 adapters): package/knob metadata fields with no core predicate
    "has_version": ("declared", ["text"], "ext"),
    "has_licence": ("declared", ["text"], "ext"),
    "has_homepage": ("declared", ["text"], "ext"),
    "see_also": ("relation", ["list", "record", "ref"], "ext"),
    # 2-R86 (protocol 28 §15.4, Q103): a placeholder subject's promotion claim — value
    # {target, kind, class, batch, evidence, claims}; written by claims/migrate_promotions.py
    "promotes_to": ("relation", ["record"], "ext"),
}
PREDICATE_ALIASES = {"sees_also": "sees_also"}  # canonical spelling kept; see_also is the 2-R63 alias

GROUP_OF = {p: v[0] for p, v in PREDICATES.items()}
ALLOWED_VTYPES = {p: set(v[1]) for p, v in PREDICATES.items()}
ORIGIN_OF = {p: v[2] for p, v in PREDICATES.items()}

# ---------------------------------------------------------------- subject ids (protocol 28 §8)
SUBJECT_CLASSES = ["program", "option", "env", "config", "knob", "package", "doc", "capability",
                   "service", "intent", "verb", "err", "edge", "node", "ctx", "system"]
SUBJECT_RE = {
    "program": re.compile(r"^program:[a-z0-9][a-z0-9.\-]*:[^:\s]+(#[^:\s]+)?$"),
    "option": re.compile(r"^option:[^:\s]+:[^:\s]+:[^:\s]+$"),
    "env": re.compile(r"^env:[A-Za-z_][A-Za-z0-9_]*$"),
    "config": re.compile(r"^config:/.+$"),
    "knob": re.compile(r"^knob:[^:\s]+:.+$"),
    "package": re.compile(r"^package:[^:\s]+:.+$"),
    "doc": re.compile(r"^doc:[^:\s]+:[^:\s]+:.+$"),
    "capability": re.compile(r"^capability:[a-z0-9][a-z0-9\-]*$"),
    "service": re.compile(r"^service:[^:\s]+:.+$"),
    "system": re.compile(r"^system:[^:\s]+:.+$"),
}
VALUE_KEYS_SKIP = ("value",)


def subject_class(subject: str) -> str:
    return subject.split(":", 1)[0] if isinstance(subject, str) and ":" in subject else ""


def subject_ok(subject: str) -> bool:
    cls = subject_class(subject)
    if cls not in SUBJECT_CLASSES:
        return False
    rx = SUBJECT_RE.get(cls)
    if rx is not None:
        return bool(rx.match(subject))
    # constructs / ctx: only the prefix rule of §8
    return len(subject) > len(cls) + 1 and " " not in subject


def subject_family(subject: str) -> str | None:
    cls = subject_class(subject)
    parts = subject.split(":")
    if cls == "program":
        return parts[1] if len(parts) > 1 else None
    if cls == "option":
        return parts[1] if len(parts) > 1 else None
    if cls == "doc":
        return parts[1] if len(parts) > 1 else None
    if cls == "service":
        return parts[1] if len(parts) > 1 else None
    if cls == "package":
        return parts[1] if len(parts) > 1 else None
    return None


# ---------------------------------------------------------------- hashing / ids
def canon(obj) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def sha(s: str) -> str:
    return hashlib.sha256(s.encode("utf-8")).hexdigest()


def value_hash(value) -> str:
    return sha(canon(value))


def source_hash(tier: str, record: dict) -> str:
    return sha(canon({"tier": tier, "record": record}))


def claim_id(subject: str, predicate: str, vhash: str, shash: str) -> str:
    return "sha256:" + sha(canon([subject, predicate, vhash, shash]))


def conf_float(c) -> float:
    if isinstance(c, (int, float)):
        v = float(c)
    else:
        v = {"high": 0.9, "medium": 0.6, "low": 0.3, "auto-accepted": 0.6}.get(str(c), 0.5)
    return max(0.0, min(1.0, round(v, 4)))


def anchor(file: str, sha256: str | None = None, pointer: str | None = None, line: int | None = None,
           end_line: int | None = None, kind: str = "store-record", note: str | None = None) -> dict:
    """The source record (§3: file:line+hash | path | ...), always a resolvable local pointer."""
    d = {"kind": kind, "file": file}
    if sha256:
        d["sha256"] = sha256
    if line is not None:
        d["line"] = int(line)
    if end_line is not None:
        d["end_line"] = int(end_line)
    if pointer is not None:
        d["pointer"] = pointer
    if note:
        d["note"] = note
    return d


# ---------------------------------------------------------------- index
SCHEMA = """
CREATE TABLE IF NOT EXISTS claims (
  claim_id TEXT PRIMARY KEY,
  subject TEXT NOT NULL,
  predicate TEXT NOT NULL,
  vtype TEXT NOT NULL,
  tier TEXT NOT NULL,
  source_id TEXT NOT NULL,
  release TEXT NOT NULL,
  method TEXT NOT NULL,
  status TEXT NOT NULL,
  confidence REAL,
  licence TEXT,
  value_hash TEXT,
  vkey TEXT,
  file TEXT NOT NULL,
  offset INTEGER NOT NULL,
  length INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_claims_subject ON claims(subject);
CREATE INDEX IF NOT EXISTS idx_claims_predicate ON claims(predicate);
CREATE INDEX IF NOT EXISTS idx_claims_tier ON claims(tier);
CREATE INDEX IF NOT EXISTS idx_claims_source ON claims(source_id, release);
CREATE INDEX IF NOT EXISTS idx_claims_subject_pred ON claims(subject, predicate);
CREATE INDEX IF NOT EXISTS idx_claims_vkey ON claims(predicate, vkey);
CREATE TABLE IF NOT EXISTS releases (
  source_id TEXT NOT NULL,
  release TEXT NOT NULL,
  file TEXT NOT NULL,
  sha256 TEXT,
  claims INTEGER,
  bytes INTEGER,
  tier TEXT,
  licence TEXT,
  inputs TEXT,
  written_at TEXT,
  PRIMARY KEY (source_id, release)
);
CREATE TABLE IF NOT EXISTS subjects (
  subject TEXT PRIMARY KEY,
  cls TEXT NOT NULL
);
"""


def connect(db_path: str = DB_PATH) -> sqlite3.Connection:
    conn = sqlite3.connect(db_path, timeout=60.0)
    conn.execute("PRAGMA journal_mode=WAL")
    conn.execute("PRAGMA synchronous=NORMAL")
    conn.execute("PRAGMA cache_size=20000")
    conn.executescript(SCHEMA)
    return conn


class Ledger:
    """Read side: the SQLite index + the JSONL ledger files."""

    def __init__(self, root: str = LEDGER_ROOT, db_path: str | None = None):
        self.root = root
        self.repo = os.path.dirname(os.path.dirname(root)) if root.rstrip("/").endswith("claims") else REPO
        self.db_path = db_path or os.path.join(root, "claims.db")
        self.conn = connect(self.db_path)

    # -- reading a claim's value from its file
    def _value(self, rel: str, offset: int, length: int) -> dict:
        path = os.path.join(self.repo, rel) if not os.path.isabs(rel) else rel
        with open(path, "rb") as fh:
            fh.seek(offset)
            return json.loads(fh.read(length).decode("utf-8"))

    def query(self, subject: str | None = None, predicate: str | None = None, tier: str | None = None,
              source: str | None = None, status: str | None = None, vtype: str | None = None,
              vkey: str | None = None, regex: bool = False, limit: int | None = None,
              with_value: bool = True) -> list[dict]:
        where, args = [], []
        if subject:
            if regex:
                where.append("subject GLOB ?")
            else:
                where.append("subject = ?")
            args.append(subject)
        if predicate:
            where.append("predicate = ?")
            args.append(predicate)
        if tier:
            where.append("tier = ?")
            args.append(tier)
        if source:
            if "/" in source:
                s, r = source.split("/", 1)
                where.append("source_id = ? AND release = ?")
                args += [s, r]
            else:
                where.append("source_id = ?")
                args.append(source)
        if status:
            where.append("status = ?")
            args.append(status)
        if vtype:
            where.append("vtype = ?")
            args.append(vtype)
        if vkey:
            where.append("vkey = ?")
            args.append(vkey)
        sql = ("SELECT claim_id, subject, predicate, vtype, tier, source_id, release, method, status, "
               "confidence, licence, value_hash, vkey, file, offset, length FROM claims")
        if where:
            sql += " WHERE " + " AND ".join(where)
        sql += " ORDER BY file, offset"
        if limit:
            sql += " LIMIT %d" % int(limit)
        out = []
        for row in self.conn.execute(sql, args):
            (cid, subj, pred, vt, tr, sid, rel, meth, st, conf, lic, vh, vk, frel, off, ln) = row
            d = {"claim_id": cid, "subject": subj, "predicate": pred, "vtype": vt, "tier": tr,
                 "source_id": sid, "release": rel, "method": meth, "status": st, "confidence": conf,
                 "licence": lic, "value_hash": vh, "vkey": vk, "file": frel, "offset": off, "length": ln}
            if with_value:
                d["value"] = self._value(frel, off, ln)["value"]
            out.append(d)
        return out

    def latest(self, subject: str, predicate: str, frame: str | None = None) -> dict | None:
        rows = self.query(subject=subject, predicate=predicate, limit=1)
        return rows[0] if rows else None

    def stats(self) -> dict:
        c = self.conn
        by_source = {}
        for sid, rel, n in c.execute("SELECT source_id, release, COUNT(*) FROM claims GROUP BY source_id, release ORDER BY source_id"):
            by_source.setdefault(sid, {"release": rel, "claims": n})
        by_tier = dict(c.execute("SELECT tier, COUNT(*) FROM claims GROUP BY tier").fetchall())
        by_pred = dict(c.execute("SELECT predicate, COUNT(*) FROM claims GROUP BY predicate ORDER BY 2 DESC").fetchall())
        by_class = {}
        for pred, n in by_pred.items():
            g = GROUP_OF.get(pred, "?")
            by_class[g] = by_class.get(g, 0) + n
        n_subj = c.execute("SELECT COUNT(*) FROM subjects").fetchone()[0]
        n_claims = c.execute("SELECT COUNT(*) FROM claims").fetchone()[0]
        by_subject_class = {}
        for cls, n in c.execute("SELECT cls, COUNT(*) FROM subjects GROUP BY cls ORDER BY 2 DESC").fetchall():
            by_subject_class[cls] = n
        by_status = dict(c.execute("SELECT status, COUNT(*) FROM claims GROUP BY status").fetchall())
        by_vtype = dict(c.execute("SELECT vtype, COUNT(*) FROM claims GROUP BY vtype ORDER BY 2 DESC").fetchall())
        by_method = dict(c.execute("SELECT method, COUNT(*) FROM claims GROUP BY method ORDER BY 2 DESC").fetchall())
        by_licence = dict(c.execute("SELECT licence, COUNT(*) FROM claims GROUP BY licence ORDER BY 2 DESC").fetchall())
        files = {}
        total_bytes = 0
        for sid, rel, claims_n, fbytes, fsha, ts, inputs in c.execute(
                "SELECT source_id, release, claims, bytes, sha256, written_at, inputs FROM releases ORDER BY source_id"):
            files[f"{sid}/{rel}"] = {"claims": claims_n, "bytes": fbytes, "sha256": fsha, "written_at": ts,
                                     "inputs": json.loads(inputs) if inputs else None}
            total_bytes += fbytes or 0
        return {"generated_at": RETRIEVED_AT, "claim_version": CLAIM_VERSION,
                "claims": n_claims, "subjects": n_subj, "by_source": by_source, "by_tier": by_tier,
                "by_predicate_group": by_class, "by_predicate": by_pred, "by_subject_class": by_subject_class,
                "by_status": by_status, "by_vtype": by_vtype, "by_method": by_method, "by_licence": by_licence,
                "releases": files, "ledger_bytes": total_bytes,
                "db_bytes": os.path.getsize(self.db_path) if os.path.exists(self.db_path) else 0}

    def close(self):
        self.conn.close()


class Writer:
    """Append side: one (source_id, release) ledger file + index rows.  Idempotent on claim_id."""

    def __init__(self, source_id: str, release: str = "2026-12-26", tier: str = "T1",
                 licence: str = LIC["corpus"], inputs: dict | None = None,
                 root: str = LEDGER_ROOT, batch: int = 20000):
        self.source_id, self.release, self.tier, self.licence = source_id, release, tier, licence
        self.root = root
        self.repo = os.path.dirname(os.path.dirname(root)) if root.rstrip("/").endswith("claims") else REPO
        self.dir = os.path.join(root, source_id)
        os.makedirs(self.dir, exist_ok=True)
        self.abs = os.path.join(self.dir, f"{release}.jsonl")
        self.rel = os.path.relpath(self.abs, self.repo)
        self.batch = batch
        self.conn = connect(os.path.join(root, "claims.db"))
        self.seen = set(r[0] for r in self.conn.execute(
            "SELECT claim_id FROM claims WHERE source_id=? AND release=?", (source_id, release)))
        self.fh = open(self.abs, "ab")
        self.size = os.path.getsize(self.abs)
        self.rows, self.subjects = [], []
        self.added = self.dup = 0
        self.inputs = inputs or {}
        self._t0 = None

    def add(self, subject: str, predicate: str, value, vtype: str, record: dict, method: str,
            confidence, qualifiers: dict | None = None, status: str = "active", tier: str | None = None,
            licence: str | None = None, vkey: str | None = None, retrieved_at: str | None = None) -> str | None:
        if predicate not in PREDICATES:
            raise ValueError("predicate not in ontology: %r" % predicate)
        tier = tier or self.tier
        licence = licence or self.licence
        vh = value_hash(value)
        sh = source_hash(tier, record)
        cid = claim_id(subject, predicate, vh, sh)
        if cid in self.seen:
            self.dup += 1
            return None
        self.seen.add(cid)
        rec = {"claim_version": CLAIM_VERSION, "claim_id": cid, "subject": subject, "predicate": predicate,
               "value": value, "vtype": vtype, "qualifiers": qualifiers or {},
               "source": {"tier": tier, "source_id": self.source_id, "release": self.release, "record": record},
               "licence": licence, "method": method, "confidence": conf_float(confidence),
               "status": status, "retrieved_at": retrieved_at or RETRIEVED_AT}
        line = json.dumps(rec, separators=(",", ":"), ensure_ascii=False) + "\n"
        b = line.encode("utf-8")
        off = self.size
        self.fh.write(b)
        self.size += len(b)
        self.rows.append((cid, subject, predicate, vtype, tier, self.source_id, self.release, method,
                          status, rec["confidence"], licence, vh, vkey, self.rel, off, len(b)))
        self.added += 1
        if len(self.rows) >= self.batch:
            self._flush()
        return cid

    def _flush(self):
        if self.rows:
            self.conn.executemany(
                "INSERT OR IGNORE INTO claims (claim_id, subject, predicate, vtype, tier, source_id, release, "
                "method, status, confidence, licence, value_hash, vkey, file, offset, length) "
                "VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", self.rows)
            self.rows = []
            self.conn.commit()
        if self.size and not self.inputs.get("_write_started"):
            self.inputs["_write_started"] = True

    def close(self) -> dict:
        self._flush()
        self.fh.flush()
        os.fsync(self.fh.fileno())
        self.fh.close()
        # subjects table
        self.conn.execute(
            "INSERT OR IGNORE INTO subjects (subject, cls) SELECT DISTINCT subject, "
            "substr(subject, 1, instr(subject, ':') - 1) FROM claims WHERE source_id=? AND release=?",
            (self.source_id, self.release))
        inputs = {k: v for k, v in self.inputs.items() if not k.startswith("_")}
        n = self.conn.execute("SELECT COUNT(*) FROM claims WHERE file=?", (self.rel,)).fetchone()[0]
        self.conn.execute(
            "INSERT INTO releases (source_id, release, file, sha256, claims, bytes, tier, licence, inputs, written_at) "
            "VALUES (?,?,?,?,?,?,?,?,?,datetime('now')) ON CONFLICT(source_id, release) DO UPDATE SET "
            "sha256=excluded.sha256, claims=excluded.claims, bytes=excluded.bytes, inputs=excluded.inputs, "
            "written_at=excluded.written_at",
            (self.source_id, self.release, self.rel, None, n, self.size, self.tier, self.licence,
             json.dumps(inputs, sort_keys=True)))
        self.conn.commit()
        self.conn.close()
        return {"source_id": self.source_id, "release": self.release, "file": self.rel,
                "claims": n, "added": self.added, "duplicates": self.dup, "bytes": self.size}

    # convenience: close + hash the ledger file into the releases row
    def finalize(self) -> dict:
        info = self.close()
        h = hashlib.sha256()
        with open(self.abs, "rb") as fh:
            for chunk in iter(lambda: fh.read(1 << 20), b""):
                h.update(chunk)
        info["sha256"] = h.hexdigest()
        conn = connect(os.path.join(self.root, "claims.db"))
        conn.execute("UPDATE releases SET sha256=? WHERE source_id=? AND release=?",
                     (info["sha256"], self.source_id, self.release))
        conn.commit()
        conn.close()
        return info


def read_ledger(rel_file: str, repo: str = REPO):
    """Stream claims of one ledger file."""
    path = rel_file if os.path.isabs(rel_file) else os.path.join(repo, rel_file)
    with open(path, "r", encoding="utf-8") as fh:
        for line in fh:
            if line.strip():
                yield json.loads(line)


def read_all(root: str = LEDGER_ROOT, repo: str | None = None):
    repo = repo or os.path.dirname(os.path.dirname(root))
    for sid in sorted(os.listdir(root)):
        d = os.path.join(root, sid)
        if not os.path.isdir(d):
            continue
        for fn in sorted(os.listdir(d)):
            if fn.endswith(".jsonl"):
                rel = os.path.relpath(os.path.join(d, fn), repo)
                for c in read_ledger(rel, repo):
                    yield c
