#!/usr/bin/env python3
"""claims/migrate_promotions.py — Q103 promotion batch migrator (protocol 28 §15; 2-R86).

Promotes the owner-approved placeholder claims of the Q103 inventory onto the real subjects they
apply to.  Never automatic: the batch list is the approved artifact — the 2-R83 inventory's
confident class (batch **P103-1**) plus the adjudicated approvals of the ambiguous class (batch
**P103-2**, `Q103-promotion-decisions.json`).  Inputs, all under `docs/2-research/data/`:

  Q103-promotion-inventory.json   pairs[class in confident_name|confident_node]  → P103-1
  Q103-promotion-decisions.json   decisions[decision == "promote"]               → P103-2

What it writes (source `q103-promotions`, release `2026-12-27`, one ledger file, tier T5 curated
for its own statements; the re-anchored claims keep the tier and licence of the placeholder claim):

  1. promotion claim — predicate `promotes_to` on the placeholder subject (§15.4): value
     {target, kind, class, batch, evidence, claims, claims_n}; status active; method mapped;
     T5 curated; anchored (`docs/2-research/data/Q103-promotion-inventory.json` pointer
     `/pairs/<i>` for P103-1, `Q103-promotion-decisions.json` pointer `/decisions/<i>` for P103-2).
  2. re-anchored claim — per placeholder claim: subject = target, same predicate/value/vtype,
     tier unchanged (T7 for tldr/carapace, T1 for the subcommands records), method `mapped`,
     licence kept, qualifiers kept + `promoted_from` (placeholder claim id) + `promotion_batch` +
     `promotion_target`, source record = the placeholder's own anchor (file/sha/line/pointer
     copied) plus `promoted_from`/`promotion_batch` in the record, which is what gives the
     re-anchored claim its own content address (a node promotion has target == placeholder
     subject; without the record addition the id would collide with the claim it replaces).
  3. tombstone — per placeholder claim, a ledger row carrying the *same* claim_id with
     `status: superseded_by(<re-anchored id>)` and qualifiers `superseded_by`, `promotion_batch`,
     `promoted_to`.  Append-only: the placeholder's own line in its source file is untouched; the
     index row (status + file/offset/length) points at the tombstone row in the promotion ledger.
     The promotion claim with `placeholder_resolution: superseded` is the tombstone of the
     placeholder subject (subject row and claims stay; nothing is deleted, §15.4/§15.5).

Never promoted here (closures are recorded in the outcome ledger, no claim written — 2-R83 §3.5):
the rejected class (5), the adjudicated keep-proposed items (2), the orphan class (12,354
subjects / 14,134 claims), and the in-place proposed claims (44,933, pending produce A1/A8).

Outputs: `docs/2-research/data/Q103-promotion-outcomes.json` (one outcome per proposed claim of
the 59,435) and `docs/2-research/data/Q103-promotion-run.json` (numbers before/after, runs log).

Idempotent on claim_id: a re-run adds nothing (the promotion claims and the re-anchored claims
dedupe on their content address; a placeholder claim already `superseded_by` is skipped).

Usage:  python3 claims/migrate_promotions.py [--dry-run] [--validate] [--no-outcomes]
        (run after `claims/migrate_labels.py`; see claims/README.md)
"""
from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import claimlib as L  # noqa: E402

REPO = L.REPO
DATA = os.path.join(REPO, "docs", "2-research", "data")
INVENTORY = os.path.join(DATA, "Q103-promotion-inventory.json")
DECISIONS = os.path.join(DATA, "Q103-promotion-decisions.json")
OUTCOMES = os.path.join(DATA, "Q103-promotion-outcomes.json")
RUNJSON = os.path.join(DATA, "Q103-promotion-run.json")

SOURCE = "q103-promotions"
RELEASE = "2026-12-27"
BATCH_CLASSES = {"P103-1": ("confident_name", "confident_node")}
PROMOTION_CLASS = {"confident_name": "confident", "confident_node": "confident",
                   "ambiguous": "ambiguous_adjudicated", "ambiguous_node": "ambiguous_adjudicated"}
CLOSURE_KEEP = "closure:not_applicable"        # rejected + adjudicated keep-proposed
CLOSURE_ORPHAN = "closure:no_real_subject"     # orphan
IN_PLACE = "in_place_pending_produce"          # A1/A8 — no promotion


def sha_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def rel(path: str) -> str:
    return os.path.relpath(path, REPO)


def _read_at(fh, off, ln):
    fh.seek(off)
    return json.loads(fh.read(ln))


class _Files:
    """cached read handles for the ledger JSONL files the index points at"""

    def __init__(self):
        self.fh = {}

    def claim(self, row):
        (cid, subject, predicate, vtype, tier, source_id, release, method, status, confidence,
         licence, value_hash, vkey, file, offset, length) = row
        fh = self.fh.get(file)
        if fh is None:
            fh = self.fh[file] = open(os.path.join(REPO, file), "rb")
        return _read_at(fh, offset, length)

    def close(self):
        for fh in self.fh.values():
            fh.close()


# --------------------------------------------------------------------------- approved batch list
def approved_pairs() -> tuple[list, dict]:
    """The approved batch list: P103-1 (inventory confident class) + P103-2 (adjudicated promotes)."""
    inv = json.load(open(INVENTORY))
    dec = json.load(open(DECISIONS))
    inv_rel, inv_sha = rel(INVENTORY), sha_file(INVENTORY)
    dec_rel, dec_sha = rel(DECISIONS), sha_file(DECISIONS)
    pairs, seen = [], set()
    for i, p in enumerate(inv["pairs"]):
        if p["class"] in BATCH_CLASSES["P103-1"]:
            pairs.append({
                "batch": "P103-1", "placeholder": p["placeholder"], "target": p["target"],
                "kind": p["kind"], "class": p["class"], "evidence": p["evidence"],
                "claims_n": p["claims"],
                "anchor": {"file": inv_rel, "sha256": inv_sha, "pointer": "/pairs/%d" % i},
            })
            seen.add((p["placeholder"], p["target"]))
    for i, d in enumerate(dec["decisions"]):
        if d["decision"] != "promote":
            continue
        key = (d["placeholder"], d["target"])
        if key in seen:
            raise SystemExit("decision duplicates an inventory pair: %s" % (key,))
        pairs.append({
            "batch": "P103-2", "placeholder": d["placeholder"], "target": d["target"],
            "kind": d["kind"], "class": d["class"], "evidence": d["evidence"],
            "claims_n": d["claims_n"],
            "anchor": {"file": dec_rel, "sha256": dec_sha, "pointer": "/decisions/%d" % i},
            "adjudication": {"decision": d["decision"], "basis": d["basis"], "reason": d["reason"],
                             "adjudicator": dec["adjudicator"]["who"]},
        })
        seen.add(key)
    pairs.sort(key=lambda p: (p["batch"], p["placeholder"], p["target"]))
    return pairs, {"inventory": {"file": inv_rel, "sha256": inv_sha},
                   "decisions": {"file": dec_rel, "sha256": dec_sha},
                   "P103-1": {"pairs": sum(1 for p in pairs if p["batch"] == "P103-1"),
                              "claims": sum(p["claims_n"] for p in pairs if p["batch"] == "P103-1")},
                   "P103-2": {"pairs": sum(1 for p in pairs if p["batch"] == "P103-2"),
                              "claims": sum(p["claims_n"] for p in pairs if p["batch"] == "P103-2")}}


# --------------------------------------------------------------------------- the migrator
def run(dry_run: bool = False, outcomes: bool = True) -> dict:
    led = L.Ledger()
    conn = led.conn
    files = _Files()
    pairs, batch_info = approved_pairs()
    now = datetime.datetime.now().astimezone().isoformat(timespec="seconds")

    before = _numbers(conn)

    def status_of(cid):
        r = conn.execute("SELECT status FROM claims WHERE claim_id=?", (cid,)).fetchone()
        return r[0] if r else None

    # ---- plan: re-anchored claims + tombstones per accepted pair
    plan, stats = [], {"pairs": len(pairs), "reanchored": 0, "tombstones": 0, "promotion_claims": 0,
                       "already_superseded": 0, "missing_placeholder_claims": 0}
    for p in pairs:
        ph, target, batch = p["placeholder"], p["target"], p["batch"]
        rows = conn.execute(
            "select claim_id, subject, predicate, vtype, tier, source_id, release, method, status, "
            "confidence, licence, value_hash, vkey, file, offset, length from claims where subject=? "
            "and predicate!='promotes_to' and source_id!=? order by claim_id", (ph, SOURCE)).fetchall()
        if len(rows) != p["claims_n"]:
            raise SystemExit("placeholder %s: %d claims in the ledger, %d expected" %
                             (ph, len(rows), p["claims_n"]))
        claims, anchors = [], []
        for r in rows:
            orig = files.claim(r)
            claim_id, pred, vtype, tier, licence = r[0], r[2], r[3], r[4], r[10]
            record = dict(orig["source"]["record"])
            record["promoted_from"] = claim_id                      # own content address (see docstring)
            record["promotion_batch"] = batch
            q = dict(orig.get("qualifiers") or {})
            q.update({"promoted_from": claim_id, "promotion_target": target,
                      "promotion_batch": batch, "promotion_class": PROMOTION_CLASS[p["class"]]})
            new_id = L.claim_id(target, pred, L.value_hash(orig["value"]), L.source_hash(tier, record))
            claims.append({"orig_claim_id": claim_id, "orig": orig, "new_id": new_id, "record": record,
                           "qualifiers": q})
            anchors.append(claim_id)
        # the promotion claim (placeholder subject → target), §15.4
        value = {"target": target, "kind": p["kind"], "class": p["class"], "batch": batch,
                 "evidence": p["evidence"], "claims": anchors, "claims_n": len(anchors)}
        if p.get("adjudication"):
            value["adjudication"] = p["adjudication"]
        record = {"kind": "promotion-batch-record", "file": p["anchor"]["file"],
                  "sha256": p["anchor"]["sha256"], "pointer": p["anchor"]["pointer"]}
        pq = {"batch": batch, "promotion_state": "promoted", "placeholder_resolution": "superseded",
              "target": target, "kind": p["kind"], "class": p["class"], "claims_n": len(anchors)}
        pid = L.claim_id(ph, "promotes_to", L.value_hash(value), L.source_hash("T5", record))
        plan.append({"pair": p, "value": value, "record": record, "qualifiers": pq, "promotion_id": pid,
                     "claims": claims})

    # ---- what is still to write (idempotent: present ids are skipped, nothing is rewritten)
    stats["promotion_claims"] = sum(1 for e in plan if status_of(e["promotion_id"]) is None)
    stats["reanchored"] = sum(1 for e in plan for c in e["claims"] if status_of(c["new_id"]) is None)
    stats["tombstones"] = sum(1 for e in plan for c in e["claims"]
                              if not str(status_of(c["orig_claim_id"]) or "").startswith("superseded_by"))
    if dry_run:
        return {"dry_run": True, **stats}

    # ---- write the new claims (idempotent on claim_id: Writer dedupes this source/release)
    writer = L.Writer(SOURCE, RELEASE, tier="T5", licence=L.LIC["curated"], inputs={
        "protocol": "28 §15 (Q103 promotion procedure, owner-approved 2026-12-27)",
        "batch_files": batch_info, "batches": ["P103-1", "P103-2"],
        "predicate": "promotes_to (re-anchored claims keep their own tier: T7 tldr/carapace, T1 subcommands)",
    })
    for e in plan:
        p = e["pair"]
        cid = writer.add(p["placeholder"], "promotes_to", e["value"], "record", e["record"], "mapped",
                         0.9 if p["batch"] == "P103-1" else 0.75, e["qualifiers"], "active", "T5",
                         L.LIC["curated"])
        if cid is not None and cid != e["promotion_id"]:
            raise SystemExit("promotion claim id mismatch %s != %s" % (cid, e["promotion_id"]))
        for c in e["claims"]:
            orig = c["orig"]
            nid = writer.add(p["target"], orig["predicate"], orig["value"], orig["vtype"], c["record"],
                             "mapped", orig.get("confidence", 0.3), c["qualifiers"], "active",
                             orig["source"]["tier"], orig.get("licence"), None)
            if nid is not None and nid != c["new_id"]:
                raise SystemExit("re-anchored claim id mismatch %s != %s" % (nid, c["new_id"]))
    writer.close()

    # ---- tombstones: status change rows in the same ledger file (same claim_id, new status)
    rows_to_write, index_updates = [], []
    for e in plan:
        for c in e["claims"]:
            old_id, new_id, batch = c["orig_claim_id"], c["new_id"], e["pair"]["batch"]
            cur = status_of(old_id)
            if cur and str(cur).startswith("superseded_by"):
                stats["already_superseded"] += 1
                continue
            if cur != "proposed":
                raise SystemExit("placeholder claim %s is %r, expected proposed" % (old_id, cur))
            rec = dict(c["orig"])
            rec["status"] = "superseded_by:" + new_id
            q = dict(rec.get("qualifiers") or {})
            q["superseded_by"] = new_id
            q["promotion_batch"] = batch
            q["promoted_to"] = e["pair"]["target"]
            rec["qualifiers"] = q
            # the id must recompute (the tombstone is the same claim, status changed)
            chk = L.claim_id(rec["subject"], rec["predicate"], L.value_hash(rec["value"]),
                             L.source_hash(rec["source"]["tier"], rec["source"]["record"]))
            if chk != old_id:
                raise SystemExit("tombstone id mismatch for %s (%s != %s)" % (old_id, chk, old_id))
            line = json.dumps(rec, separators=(",", ":"), ensure_ascii=False) + "\n"
            rows_to_write.append((old_id, line, new_id, e["pair"]["placeholder"]))
    abs_path = os.path.join(L.LEDGER_ROOT, SOURCE, "%s.jsonl" % RELEASE)
    if rows_to_write:
        size = os.path.getsize(abs_path)
        with open(abs_path, "ab") as fh:
            for old_id, line, new_id, subj in rows_to_write:
                b = line.encode("utf-8")
                off = size
                fh.write(b)
                size += len(b)
                index_updates.append(("superseded_by:" + new_id, writer_rel(), old_id, off, len(b)))
            fh.flush()
            os.fsync(fh.fileno())
        conn.executemany("UPDATE claims SET status=?, file=?, offset=?, length=? WHERE claim_id=?",
                         [(st, frel, o, ln, cid) for (st, frel, cid, o, ln) in index_updates])
        conn.commit()
        stats["tombstones"] = len(rows_to_write)

    # ---- release row: recompute over the finished file (tombstones added after Writer.close)
    file_sha = sha_file(abs_path)
    n_file = conn.execute("SELECT COUNT(*) FROM claims WHERE file=?", (writer_rel(),)).fetchone()[0]
    conn.execute("UPDATE releases SET sha256=?, claims=?, bytes=? WHERE source_id=? AND release=?",
                 (file_sha, n_file, os.path.getsize(abs_path), SOURCE, RELEASE))
    conn.commit()
    after = _numbers(conn)

    out = {"round": "2-R86", "source": {"id": SOURCE, "release": RELEASE, "file": writer_rel(),
                                        "sha256": file_sha, "bytes": os.path.getsize(abs_path),
                                        "claims_in_file": n_file},
           "stats": stats, "before": before, "after": after}
    if outcomes:
        out["outcomes"] = write_outcomes(conn, files, stats)
    rows = dict(conn.execute(
        "SELECT CASE WHEN status LIKE 'superseded_by%' THEN 'tombstone' ELSE predicate END k, COUNT(*) "
        "FROM claims WHERE file=? GROUP BY k", (writer_rel(),)).fetchall())
    out["summary"] = {
        "batches": {k: batch_info[k] for k in ("P103-1", "P103-2")},
        "promotion_source_rows": rows,
        "proposed_residual": {
            "claims": conn.execute("SELECT COUNT(*) FROM claims WHERE status='proposed'").fetchone()[0],
            "subjects": conn.execute("SELECT COUNT(DISTINCT subject) FROM claims "
                                     "WHERE status='proposed'").fetchone()[0]},
        "outcomes": (out.get("outcomes") or {}).get("totals"),
        "ledger_after": after,
        "note": "rows of the promotion ledger: promotes_to = promotion claims, has_* = re-anchored "
                "claims, tombstone = status-change rows (same claim_id as the placeholder claim; the "
                "index row keeps the claim's own source_id/release/tier)",
    }
    files.close()
    led.close()
    return out


def writer_rel() -> str:
    return os.path.join("data", "claims", SOURCE, "%s.jsonl" % RELEASE)


def _numbers(conn) -> dict:
    by_status = dict(conn.execute("SELECT status, COUNT(*) FROM claims GROUP BY status").fetchall())
    return {"claims": conn.execute("SELECT COUNT(*) FROM claims").fetchone()[0],
            "subjects": conn.execute("SELECT COUNT(*) FROM subjects").fetchone()[0],
            "by_status": {"active": by_status.get("active", 0), "conflict": by_status.get("conflict", 0),
                          "proposed": by_status.get("proposed", 0),
                          "superseded_by": sum(v for k, v in by_status.items()
                                                if str(k).startswith("superseded_by"))},
            "by_tier": dict(conn.execute("SELECT tier, COUNT(*) FROM claims GROUP BY tier").fetchall())}


# --------------------------------------------------------------------------- outcome ledger
def write_outcomes(conn, files, stats) -> dict:
    """One outcome for every proposed claim of the 2-R83 inventory (the convergence of §15.1)."""
    inv = json.load(open(INVENTORY))
    dec = json.load(open(DECISIONS))
    prel = writer_rel()
    # placeholder subjects whose claims stay proposed by decision: rejected + adjudicated keep-proposed
    keep_subjects = {d["placeholder"] for d in dec["decisions"] if d["decision"] == "keep_proposed"}
    keep_subjects |= {r["placeholder"] for r in dec["rejected"]}
    # promoted: the placeholder claims this source tombstoned (status superseded_by)
    promoted_ids = sorted(r[0] for r in conn.execute(
        "SELECT claim_id FROM claims WHERE file=? AND status LIKE 'superseded_by%'", (prel,)))
    # remaining proposed claims: in-place (subject real) / keep-proposed / orphan (no real subject)
    real = {r[0] for r in conn.execute(
        "SELECT DISTINCT subject FROM claims WHERE status!='proposed' AND predicate!='promotes_to'")}
    keep_ids, orphan_ids, inplace_ids = [], [], []
    for cid, subject in conn.execute("SELECT claim_id, subject FROM claims WHERE status='proposed'"):
        if subject in keep_subjects:
            keep_ids.append(cid)
        elif subject in real:
            inplace_ids.append(cid)
        else:
            orphan_ids.append(cid)
    # promoted detail: target subject, re-anchored id, batch (from the promotion claims' value)
    fm = open(os.path.join(REPO, prel), "rb")
    detail, batch_of = {}, {}
    for cid, subject, status in conn.execute(
            "SELECT claim_id, subject, status FROM claims WHERE file=? AND status LIKE 'superseded_by%'",
            (prel,)).fetchall():
        detail[cid] = {"placeholder": subject, "new_claim": str(status).split(":", 1)[1], "batch": None}
    for cid, off, ln in conn.execute("SELECT claim_id, offset, length FROM claims WHERE file=? AND "
                                     "predicate='promotes_to'", (prel,)).fetchall():
        c = _read_at(fm, off, ln)
        for ph_cid in c["value"].get("claims", []):
            batch_of[ph_cid] = c["value"].get("batch")
            if ph_cid in detail:
                detail[ph_cid]["batch"] = c["value"].get("batch")
                detail[ph_cid]["target"] = c["value"].get("target")
    fm.close()

    out = {
        "round": "2-R86", "generated_at": datetime.datetime.now().astimezone().isoformat(timespec="seconds"),
        "protocol": "28 §15.1 (every proposed claim converged to one outcome) and §15.3 P3/P5.4",
        "source": {"id": SOURCE, "release": RELEASE, "file": prel,
                   "sha256": sha_file(os.path.join(REPO, prel))},
        "proposed_at_inventory": {"claims": inv["ledger"]["proposed_claims"],
                                  "subjects": inv["ledger"]["proposed_subjects"]},
        "outcomes": {
            "promoted": {"claims": len(promoted_ids),
                         "subjects": len({detail[c]["placeholder"] for c in promoted_ids}),
                         "batches": {b: sum(1 for c in promoted_ids if batch_of.get(c) == b)
                                     for b in ("P103-1", "P103-2")},
                         "note": "placeholder claim superseded_by the re-anchored claim; promotes_to on the placeholder",
                         "claim_ids": promoted_ids},
            "closure_not_applicable": {"claims": len(keep_ids), "claim_ids": sorted(keep_ids),
                                       "note": "rejected class + adjudicated keep-proposed: resolution proposed, "
                                               "promotion_state not_applicable (no claim written)"},
            "closure_no_real_subject": {"claims": len(orphan_ids), "claim_ids": sorted(orphan_ids),
                                        "note": "orphan class: resolution proposed, promotion_state no_real_subject "
                                                "(no claim written)"},
            "in_place_pending_produce": {"claims": len(inplace_ids), "claim_ids": sorted(inplace_ids),
                                         "note": "subject already real; pending field closed by produce (A1/A8) — no action"},
        },
        "totals": {"promoted": len(promoted_ids), "closure_not_applicable": len(keep_ids),
                   "closure_no_real_subject": len(orphan_ids), "in_place_pending_produce": len(inplace_ids),
                   "sum": len(promoted_ids) + len(keep_ids) + len(orphan_ids) + len(inplace_ids)},
        "promoted_detail": detail,
    }
    if out["totals"]["sum"] != inv["ledger"]["proposed_claims"]:
        raise SystemExit("outcome ledger does not cover the 59,435 proposed claims: %r" % out["totals"])
    with open(OUTCOMES, "w") as fh:
        json.dump(out, fh, indent=1, ensure_ascii=False)
        fh.write("\n")
    return {"file": rel(OUTCOMES), "totals": out["totals"]}


def update_run_json(res: dict, validate: bool = False) -> dict:
    """Accumulate one run log entry in Q103-promotion-run.json (idempotence evidence)."""
    doc = {}
    if os.path.exists(RUNJSON):
        doc = json.load(open(RUNJSON))
    doc.setdefault("round", "2-R86")
    doc.setdefault("generated_at", datetime.datetime.now().astimezone().isoformat(timespec="seconds"))
    doc["protocol"] = "28 §15 (Q103 promotion procedure, owner-approved 2026-12-27); R83 §3.5 batches"
    doc["migrator"] = "claims/migrate_promotions.py"
    doc["source"] = res["source"]
    doc.setdefault("before", res["before"])
    doc["after"] = res["after"]
    if res.get("outcomes"):
        doc["outcomes"] = res["outcomes"]
    if res.get("summary"):
        doc["summary"] = res["summary"]
    if validate:
        import validate as V
        v = V.validate()
        doc["validation"] = {k: v[k] for k in ("claims_validated", "files", "schema_errors", "errors",
                                               "claim_id_recomputed_ok", "anchors", "orphans", "subjects",
                                               "licence_missing", "by_tier")}
    runs = doc.setdefault("runs", [])
    runs.append({"at": datetime.datetime.now().astimezone().isoformat(timespec="seconds"),
                 "stats": res["stats"], "source": res["source"],
                 "claims": res["after"]["claims"], "subjects": res["after"]["subjects"],
                 "proposed_remaining": res["after"]["by_status"]["proposed"]})
    doc["idempotent"] = (len(runs) > 1 and runs[-1]["stats"]["reanchored"] == 0
                         and runs[-1]["stats"]["tombstones"] == 0
                         and runs[-1]["stats"]["promotion_claims"] == 0)
    with open(RUNJSON, "w") as fh:
        json.dump(doc, fh, indent=1, ensure_ascii=False)
        fh.write("\n")
    return doc


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="claims/migrate_promotions.py")
    ap.add_argument("--dry-run", action="store_true", help="plan only, no writes")
    ap.add_argument("--validate", action="store_true", help="run claims/validate.py and record the summary")
    ap.add_argument("--no-outcomes", action="store_true", help="skip the outcome ledger")
    a = ap.parse_args(argv)
    res = run(dry_run=a.dry_run, outcomes=not a.no_outcomes)
    if a.dry_run:
        print(json.dumps(res, indent=1))
        return 0
    doc = update_run_json(res, validate=a.validate)
    print(json.dumps({"source": res["source"], "stats": res["stats"], "before": res["before"],
                      "after": res["after"], "outcomes": res.get("outcomes"),
                      "runs": len(doc.get("runs", [])), "idempotent": doc.get("idempotent"),
                      "validation": (doc.get("validation") or {}).get("schema_errors")}, indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
