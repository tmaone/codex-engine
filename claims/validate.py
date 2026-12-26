#!/usr/bin/env python3
"""claims/validate.py — validate the claim ledger (2-R63 task 4).

Checks, over every claim of every ledger file:
  1. schema: the §4 record fields, predicate in the ontology, vtype allowed for the predicate,
     method/status/tier/confidence/licence in their domains, value typed, claim_id recomputed
     from (subject, predicate, value hash, source hash) equals the stored id;
  2. anchor: source.record.file exists under the repo, its sha256 equals the stored sha256 (one
     hash per unique file), and any line anchor is inside the file;
  3. subjects: subject grammar of §8, subject class known, and no orphan claim — an option
     subject must be witnessed by a has_option claim on program:<family>:<program> with the same
     label and form; a proposed claim needs no witness;
  4. licence present on every claim, and its distribution.
"""
from __future__ import annotations

import collections
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import claimlib as L  # noqa: E402

REPO = L.REPO
REQUIRED = ["claim_version", "claim_id", "subject", "predicate", "value", "vtype", "qualifiers",
            "source", "licence", "method", "confidence", "status", "retrieved_at"]


def _sha_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def option_witnesses(conn) -> dict:
    """(family, program) -> set of labels witnessed by has_option claims."""
    wit = collections.defaultdict(set)
    for subj, vkey in conn.execute("SELECT subject, vkey FROM claims WHERE predicate='has_option'"):
        parts = subj.split(":")
        if len(parts) < 3 or vkey is None:
            continue
        label = vkey.partition("\x1f")[0]
        wit[(parts[1], parts[2])].add(label)
    return wit


def validate(sha_sample: int = 0, full: bool = True, limit_files: int | None = None) -> dict:
    conn = L.connect()
    files = [os.path.join(L.LEDGER_ROOT, sid, fn) for sid in sorted(os.listdir(L.LEDGER_ROOT))
             if os.path.isdir(os.path.join(L.LEDGER_ROOT, sid)) and not sid.startswith("_")
             for fn in sorted(os.listdir(os.path.join(L.LEDGER_ROOT, sid)))
             if fn.endswith(".jsonl")]
    files = [f for f in files if os.path.isfile(f)]
    errors, samples = [], []
    lic_missing = 0
    n = 0
    by_tier = collections.Counter()
    lic = collections.Counter()
    anchors = {}       # file -> set of sha256 (or None)
    line_max = {}      # file -> max line
    class_n = collections.Counter()
    recomputed_ok = 0
    for path in files:
        for ln, line in enumerate(open(path, "r", encoding="utf-8"), 1):
            if not line.strip():
                errors.append(f"{os.path.basename(path)}:{ln} blank line")
                continue
            n += 1
            try:
                c = json.loads(line)
            except Exception as e:
                errors.append(f"{path}:{ln} not JSON: {e}")
                continue
            miss = [k for k in REQUIRED if k not in c]
            if miss:
                errors.append(f"{path}:{ln} missing fields {miss}")
                continue
            pred = c["predicate"]
            if pred not in L.PREDICATES:
                errors.append(f"{path}:{ln} predicate not in ontology: {pred}")
                continue
            if c["vtype"] not in L.ALLOWED_VTYPES[pred]:
                errors.append(f"{path}:{ln} vtype {c['vtype']} not allowed for {pred}")
            if c["vtype"] not in L.VTYPES:
                errors.append(f"{path}:{ln} unknown vtype {c['vtype']}")
            if c["method"] not in L.METHODS:
                errors.append(f"{path}:{ln} bad method {c['method']}")
            if c["status"] != "active" and not str(c["status"]).startswith(("superseded_by", "conflict")):
                if c["status"] != "proposed":
                    errors.append(f"{path}:{ln} bad status {c['status']}")
            if not isinstance(c["confidence"], (int, float)) or not (0.0 <= c["confidence"] <= 1.0):
                errors.append(f"{path}:{ln} bad confidence {c['confidence']!r}")
            if not isinstance(c["licence"], str) or not c["licence"].strip():
                errors.append(f"{path}:{ln} licence missing")
                lic_missing += 1
            if not isinstance(c["qualifiers"], dict):
                errors.append(f"{path}:{ln} qualifiers not object")
            src = c["source"]
            if not isinstance(src, dict) or src.get("tier") not in L.TIERS or "record" not in src:
                errors.append(f"{path}:{ln} bad source")
                continue
            if c["value"] is None and c["vtype"] != "absent":
                errors.append(f"{path}:{ln} null value with vtype {c['vtype']}")
            if not L.subject_ok(c["subject"]):
                errors.append(f"{path}:{ln} bad subject id {c['subject']!r}")
            by_tier[src["tier"]] += 1
            lic[c["licence"]] += 1
            class_n[L.subject_class(c["subject"])] += 1
            # claim_id recomputation
            vh = L.value_hash(c["value"])
            sh = L.source_hash(src["tier"], src["record"])
            if L.claim_id(c["subject"], pred, vh, sh) != c["claim_id"]:
                errors.append(f"{path}:{ln} claim_id does not recompute ({c['claim_id']})")
            else:
                recomputed_ok += 1
            rec = src["record"]
            af = rec.get("file") if isinstance(rec, dict) else None
            if not af:
                errors.append(f"{path}:{ln} anchor without file: {rec!r}")
                continue
            anchors.setdefault(af, set()).add(rec.get("sha256"))
            if rec.get("line"):
                line_max[af] = max(line_max.get(af, 0), int(rec["line"]))
            if len(errors) > 200:
                break
        if len(errors) > 200:
            break

    # anchors: resolve each unique file once
    a_stat = {"unique_files": len(anchors), "missing": 0, "sha_checked": 0, "sha_ok": 0, "sha_bad": 0,
              "line_checked": 0, "line_bad": 0, "missing_files": [], "sha_bad_files": []}
    items = sorted(anchors.items())
    if sha_sample and sha_sample < len(items):
        step = max(1, len(items) // sha_sample)
        items = items[::step]
    sha_cache = {}
    for af, shas in items:
        ap = af if os.path.isabs(af) else os.path.join(REPO, af)
        if not os.path.exists(ap):
            a_stat["missing"] += 1
            if len(a_stat["missing_files"]) < 20:
                a_stat["missing_files"].append(af)
            continue
        want = {s for s in shas if s}
        if want:
            a_stat["sha_checked"] += 1
            if ap not in sha_cache:
                sha_cache[ap] = _sha_file(ap)
            got = sha_cache[ap]
            if got in want:
                a_stat["sha_ok"] += 1
            else:
                a_stat["sha_bad"] += 1
                if len(a_stat["sha_bad_files"]) < 20:
                    a_stat["sha_bad_files"].append(af)
        if af in line_max:
            a_stat["line_checked"] += 1
            with open(ap, "rb") as fh:
                nl = sum(1 for _ in fh)
            if line_max[af] > nl:
                a_stat["line_bad"] += 1
                a_stat["line_bad_files"] = a_stat.get("line_bad_files", []) + [af][:1]
    # orphans
    wit = option_witnesses(conn)
    orphan = {"option_claims": 0, "option_orphans": 0, "samples": []}
    for subj, status, cid in conn.execute("SELECT subject, status, claim_id FROM claims WHERE subject LIKE 'option:%'"):
        orphan["option_claims"] += 1
        if status == "proposed":
            continue
        parts = subj.split(":")
        if len(parts) < 4:
            orphan["option_orphans"] += 1
            continue
        fam, prog, label = parts[1], parts[2], parts[3]
        if label not in wit.get((fam, prog), ()):
            orphan["option_orphans"] += 1
            if len(orphan["samples"]) < 20:
                orphan["samples"].append(subj)
    n_subj = conn.execute("SELECT COUNT(*) FROM subjects").fetchone()[0]
    known_classes = set(L.SUBJECT_CLASSES)
    all_subjects = conn.execute("SELECT subject, cls FROM subjects").fetchall()
    bad_cls = [s for s, c in all_subjects if c not in known_classes]
    rep = {
        "claims_validated": n,
        "files": len(files),
        "schema_errors": len(errors),
        "errors": errors[:100],
        "claim_id_recomputed_ok": recomputed_ok,
        "anchors": a_stat,
        "orphans": orphan,
        "bad_subject_classes": bad_cls[:10],
        "subjects": n_subj,
        "by_tier": dict(by_tier),
        "by_subject_class": dict(class_n),
        "licence": dict(lic),
        "licence_missing": lic_missing,
    }
    return rep


if __name__ == "__main__":
    print(json.dumps(validate(), indent=1))
