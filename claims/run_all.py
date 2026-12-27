#!/usr/bin/env python3
"""claims/run_all.py — the 2-R63 pipeline: migrate all six stores, re-run for idempotence,
parity, validate, write CLAIMS-{stats,parity,validation}.json.

  python3 claims/run_all.py [--no-idempotence] [--no-parity] [--no-validate]

Outputs (committed, docs/2-research/data/claims/):
  CLAIMS-stats.json       ledger counts by source / tier / predicate / subject class, sizes,
                          the migration inputs, and the idempotence re-run result
  CLAIMS-parity.json      loss parity per store (full reconstruction + counts)
  CLAIMS-validation.json  schema / anchor / orphan / licence validation
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import claimlib as L  # noqa: E402
import migrate_cards as MC  # noqa: E402
import migrate_subcommands as MSUB  # noqa: E402
import migrate_docs as MD  # noqa: E402
import migrate_labels as ML  # noqa: E402
import migrate_packages as MP  # noqa: E402
import migrate_surface as MSURF  # noqa: E402
import migrate_system as MS  # noqa: E402
import migrate_capabilities as MCAP  # noqa: E402
import parity as PAR  # noqa: E402
import validate as VAL  # noqa: E402

OUT = os.path.join(L.REPO, "docs", "2-research", "data", "claims")


def migrate_all():
    res = {}
    for name, fn in [
        ("cards", lambda: MC.run("cards")),
        ("cards-development", lambda: MC.run("cards-development")),
        ("subcommands", lambda: MSUB.run("all")),
        ("docs", lambda: MD.run("docs")),
        ("docs-development", lambda: MD.run("docs-development")),
        ("system", MS.run),
        ("surface", MSURF.run),
        ("packages", MP.run),
        ("capabilities", MCAP.run),
        ("labels", ML.run),
    ]:
        t0 = time.time()
        r = fn()
        res[name] = {"claims": r.get("claims"), "added": r.get("added"), "duplicates": r.get("duplicates"),
                     "bytes": r.get("bytes"), "seconds": round(time.time() - t0, 1)}
        print(f"  {name:20s} claims {r.get('claims'):>9,}  added {r.get('added'):>8,}  dup {r.get('duplicates'):>8,}  ({res[name]['seconds']}s)",
              flush=True)
    return res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--no-idempotence", action="store_true")
    ap.add_argument("--no-parity", action="store_true")
    ap.add_argument("--no-validate", action="store_true")
    a = ap.parse_args()
    os.makedirs(OUT, exist_ok=True)
    print("migrate:", flush=True)
    first = migrate_all()
    second = None
    if not a.no_idempotence:
        print("re-ingest (idempotence):", flush=True)
        second = migrate_all()
    led = L.Ledger()
    stats = led.stats()
    stats["migration"] = first
    stats["idempotence"] = {
        "re_run_added": sum(v["added"] for v in second.values()) if second else None,
        "re_run_duplicates": sum(v["duplicates"] for v in second.values()) if second else None,
        "by_source": second,
        "ok": (sum(v["added"] for v in second.values()) == 0) if second else None,
    }
    stats["storage"] = {"ledger_bytes": stats["ledger_bytes"], "db_bytes": stats["db_bytes"],
                        "total_bytes": stats["ledger_bytes"] + stats["db_bytes"]}
    with open(os.path.join(OUT, "CLAIMS-stats.json"), "w", encoding="utf-8") as fh:
        json.dump(stats, fh, indent=1, ensure_ascii=False)
    print("stats done; claims", stats["claims"], "idempotence", stats["idempotence"]["ok"], flush=True)
    if not a.no_parity:
        print("parity:", flush=True)
        rep = {}
        rep["subcommands"] = PAR.parity_subcommands()
        print("  ", "subcommands", rep["subcommands"]["subjects"], rep["subcommands"]["counts_ok"], flush=True)
        for s in ("cards", "cards-development"):
            rep[s] = PAR.parity_cards(s)
            print("  ", s, rep[s]["cards"], rep[s]["reconstructed_ok"], rep[s]["mismatch"], rep[s]["counts_ok"], flush=True)
        for s in ("docs", "docs-development"):
            rep[s] = PAR.parity_docs(s)
            print("  ", s, rep[s]["records"], rep[s]["reconstructed_ok"], rep[s]["mismatch"], rep[s]["counts_ok"], flush=True)
        rep["system"] = PAR.parity_system()
        rep["packages"] = PAR.parity_packages()
        rep["capabilities"] = PAR.parity_capabilities()
        rep["labels"] = PAR.parity_labels()
        rep["surface"] = PAR.parity_surface()
        rep["summary"] = {
            "stores": 7, "sources": 9,
            "all_counts_ok": all(rep[k].get("counts_ok") for k in ("cards", "cards-development", "docs",
                                                                   "docs-development", "system", "packages",
                                                                   "capabilities", "surface")),
            "mismatches": sum(rep[k].get("mismatch", 0) for k in rep if isinstance(rep[k], dict)),
        }
        with open(os.path.join(OUT, "CLAIMS-parity.json"), "w", encoding="utf-8") as fh:
            json.dump(rep, fh, indent=1, ensure_ascii=False)
        print("  summary", rep["summary"], flush=True)
    if not a.no_validate:
        print("validate:", flush=True)
        v = VAL.validate()
        with open(os.path.join(OUT, "CLAIMS-validation.json"), "w", encoding="utf-8") as fh:
            json.dump(v, fh, indent=1, ensure_ascii=False)
        print("  claims", v["claims_validated"], "errors", v["schema_errors"], "orphans", v["orphans"]["option_orphans"],
              "anchors", v["anchors"]["unique_files"], "sha_ok", v["anchors"]["sha_ok"], flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
