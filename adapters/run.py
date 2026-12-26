#!/usr/bin/env python3
"""adapters/run.py — run the external T7 adapters (2-R66a).

  python3 adapters/run.py all                 # every phase-0 source (tldr, homebrew, nix, ubuntu-cnf)
  python3 adapters/run.py tldr|homebrew|nix|ubuntu-cnf
  options: --no-idempotence   skip the second pass that proves re-ingest adds 0
           --no-validate     skip the source validator

Per source: fetch/stage (manifest) → ingest (mapper → claimlib.Writer) → validate_source →
second ingest (idempotence: added must be 0) → docs/2-research/data/program-surface/
ADAPT-t7-<source>.json, then the aggregate ADAPT-t7-summary.json, ADAPT-t7-licences.json and
data/sources/LICENCES.json.
"""
from __future__ import annotations

import argparse
import collections
import importlib
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import common as C  # noqa: E402
from common import L, OUT, RELEASE, TIER, validate_source  # noqa: E402

MODULES = {"tldr": "tldr_pages", "homebrew": "homebrew", "nix": "nix_options", "ubuntu-cnf": "ubuntu_cnf",
           "carapace": "carapace", "fig": "fig", "debian-contents": "debian_contents",
           "ubuntu-contents": "ubuntu_contents", "arch-files": "arch_files", "appstream-dep11": "appstream_dep11",
           "sysctl-db": "sysctl_db", "kconfig-db": "kconfig_db", "udev-modules": "udev_modules",
           "nl2bash": "nl2bash", "cheat-sheets": "cheat_sheets", "navi-cheats": "navi_cheats",
           "unixman": "unixman_corpus"}
ORDER = ["tldr", "homebrew", "nix", "ubuntu-cnf", "carapace", "fig", "debian-contents", "ubuntu-contents",
         "arch-files", "appstream-dep11", "sysctl-db", "kconfig-db", "udev-modules",
         "nl2bash", "cheat-sheets", "navi-cheats", "unixman"]
TASKS = {"carapace": "2-R66b", "fig": "2-R66b"}
TASKS.update({s: "2-R66c" for s in ("debian-contents", "ubuntu-contents", "arch-files", "appstream-dep11",
                                    "sysctl-db", "kconfig-db", "udev-modules")})
TASKS.update({s: "2-R66d" for s in ("nl2bash", "cheat-sheets", "navi-cheats", "unixman")})


def run_one(sid: str, idempotence: bool = True, validate: bool = True) -> dict:
    mod = importlib.import_module(MODULES[sid])
    print("[%s] fetch + ingest" % sid, flush=True)
    t0 = time.time()
    res = mod.run()
    print("  claims %d added %d dup %d (%.1fs)" % (res["claims"], res["added"], res["duplicates"],
                                                    time.time() - t0), flush=True)
    val = validate_source(sid) if validate else None
    if val:
        print("  validate: ok=%s errors=%d anchors=%s pointers=%d/%d subjects invented=%d (%.1fs)" % (
            val["ok"], val["schema_errors"], val["anchors"]["sha_ok"], val["anchors"]["pointer_ok"],
            val["anchors"]["pointer_checked"], val["subjects"]["invented"], val["seconds"]), flush=True)
    idem = None
    if idempotence:
        r2 = mod.run()
        idem = {"re_run_added": r2["added"], "re_run_duplicates": r2["duplicates"],
                "re_run_claims": r2["claims"], "ok": r2["added"] == 0}
        print("  idempotence: added %d dup %d ok=%s" % (r2["added"], r2["duplicates"], idem["ok"]), flush=True)
    led_path = os.path.join(L.LEDGER_ROOT, sid, RELEASE + ".jsonl")
    summary = {
        "schema": "ADAPT-t7/v1", "task": TASKS.get(sid, "2-R66a"),
        "generated_at": C.now_iso(),
        "source_id": sid, "tier": TIER, "release": RELEASE,
        "manifest": res["manifest"],
        "licence": {k: C.LICENCES[sid].get(k) for k in ("licence", "claim_licence", "licence_url",
                                                        "redistribution", "text_fields", "attribution")},
        "ledger": {"file": res["file"], "sha256": res["sha256"], "bytes": res["bytes"], "claims": res["claims"]},
        "claims": res["claims"], "added": res["added"], "duplicates": res["duplicates"],
        "by_predicate": res["by_predicate"], "by_status": res["by_status"],
        "subjects": res["subjects"], "unmapped": {"count": res["unmapped_count"],
                                                  "samples": res["unmapped_samples"]},
        "conflicts": res["conflicts"],
        "extra": res.get("extra", {}), "hits": res.get("hits", {}),
        "validation": val,
        "idempotence": idem, "seconds": round(time.time() - t0, 1),
    }
    # licence coverage: every claim carries the source licence string
    summary["licence"]["claims_all_carry_claim_licence"] = bool(
        val and all(k == C.LICENCES[sid]["claim_licence"] for k in (val.get("licence") or {})))
    p = os.path.join(OUT, "ADAPT-t7-%s.json" % sid)
    os.makedirs(OUT, exist_ok=True)
    with open(p, "w", encoding="utf-8") as fh:
        json.dump(summary, fh, indent=1, ensure_ascii=False)
    print("  wrote %s" % os.path.relpath(p, C.REPO), flush=True)
    return summary


def write_summary() -> dict:
    sids = [s for s in ORDER if os.path.exists(os.path.join(OUT, "ADAPT-t7-%s.json" % s))]
    per = {}
    for s in sids:
        d = json.load(open(os.path.join(OUT, "ADAPT-t7-%s.json" % s), encoding="utf-8"))
        per[s] = {k: d.get(k) for k in ("claims", "added", "by_predicate", "by_status", "subjects",
                                        "conflicts")}
        per[s]["licence"] = d["licence"]["licence"]
        per[s]["ledger"] = d["ledger"]
        per[s]["validation_ok"] = (d.get("validation") or {}).get("ok")
        per[s]["idempotence_ok"] = (d.get("idempotence") or {}).get("ok")
        per[s]["unmapped"] = d["unmapped"]["count"]
    led = L.Ledger()
    conn = led.conn
    t7 = conn.execute("SELECT COUNT(*) FROM claims WHERE tier='T7'").fetchone()[0]
    by_pred = dict(conn.execute("SELECT predicate, COUNT(*) FROM claims WHERE tier='T7' GROUP BY 1 "
                                "ORDER BY 2 DESC").fetchall())
    by_status = dict(conn.execute("SELECT status, COUNT(*) FROM claims WHERE tier='T7' GROUP BY 1").fetchall())
    by_src = {s: n for s, n in conn.execute(
        "SELECT source_id, COUNT(*) FROM claims WHERE tier='T7' GROUP BY 1").fetchall()}
    total = conn.execute("SELECT COUNT(*) FROM claims").fetchone()[0]
    out = {"schema": "ADAPT-t7-summary/v1", "task": "2-R66b", "generated_at": C.now_iso(),
           "release": RELEASE, "tier": TIER, "sources": per,
           "ledger_t7": {"claims": t7, "by_source": by_src, "by_predicate": by_pred, "by_status": by_status,
                         "share_of_ledger": round(t7 / total, 5) if total else None},
           "ledger_total_claims": total,
           "checks": {"all_validations_ok": all(per[s]["validation_ok"] for s in per),
                      "all_idempotent": all(per[s]["idempotence_ok"] for s in per)}}
    with open(os.path.join(OUT, "ADAPT-t7-summary.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, indent=1, ensure_ascii=False)
    C.update_licence_ledger({s: json.load(open(os.path.join(OUT, "ADAPT-t7-%s.json" % s), encoding="utf-8"))
                             for s in sids})
    led.close()
    return out


def update_ledger_docs() -> dict:
    """Refresh docs/2-research/data/claims/CLAIMS-{stats,validation}.json after an ingest."""
    led = L.Ledger()
    st = led.stats()
    led.close()
    p = os.path.join(L.REPO, "docs", "2-research", "data", "claims", "CLAIMS-stats.json")
    old = json.load(open(p, encoding="utf-8")) if os.path.exists(p) else {}
    old.update(st)
    old["t7"] = json.load(open(os.path.join(OUT, "ADAPT-t7-summary.json"), encoding="utf-8"))["ledger_t7"]
    with open(p, "w", encoding="utf-8") as fh:
        json.dump(old, fh, indent=1, ensure_ascii=False)
    import validate as VAL  # claims/validate.py (claims/ is first on sys.path)
    v = VAL.validate()
    pv = os.path.join(L.REPO, "docs", "2-research", "data", "claims", "CLAIMS-validation.json")
    with open(pv, "w", encoding="utf-8") as fh:
        json.dump(v, fh, indent=1, ensure_ascii=False)
    print("ledger docs: claims %d, validated %d, schema_errors %d" % (
        st["claims"], v["claims_validated"], v["schema_errors"]), flush=True)
    return {"claims": st["claims"], "schema_errors": v["schema_errors"], "ok": v["schema_errors"] == 0}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("source", help="all | " + " | ".join(ORDER))
    ap.add_argument("--no-idempotence", action="store_true")
    ap.add_argument("--no-validate", action="store_true")
    ap.add_argument("--ledger-docs", action="store_true",
                    help="also refresh docs/2-research/data/claims/CLAIMS-{stats,validation}.json "
                         "(runs the full ledger validation, ~2 min)")
    a = ap.parse_args()
    todo = ORDER if a.source == "all" else [a.source]
    for sid in todo:
        if sid not in MODULES:
            ap.error("unknown source %r" % sid)
        run_one(sid, idempotence=not a.no_idempotence, validate=not a.no_validate)
    s = write_summary()
    if any(x in ("carapace", "fig") for x in todo):
        import completion_specs as CS  # noqa: E402
        mm = CS.write_mismatch_report()
        if mm:
            print("mismatch report: %s" % json.dumps(mm.get("totals", {})), flush=True)
    if a.ledger_docs:
        update_ledger_docs()
    print(json.dumps({"ledger_t7": s["ledger_t7"], "checks": s["checks"]}, indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
