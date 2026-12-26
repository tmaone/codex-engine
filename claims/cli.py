#!/usr/bin/env python3
"""claims/cli.py — ledger subcommands: add | query | stats | validate.

  python3 claims/cli.py add --source <source_id> --release <release> --tier T5 --licence ... file.jsonl
      append the claim records in file.jsonl (- for stdin) to data/claims/<source>/<release>.jsonl,
      idempotent on claim_id
  python3 claims/cli.py query [--subject S] [--predicate P] [--tier T1] [--source cards] [--status active]
                              [--vtype record] [--vkey K] [--with-value] [--limit N] [--json]
  python3 claims/cli.py stats [--json]
  python3 claims/cli.py validate [--sha-sample N] [--json]
"""
from __future__ import annotations

import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import claimlib as L  # noqa: E402


def cmd_add(a) -> int:
    path = a.file
    fh = sys.stdin if path == "-" else open(path, "r", encoding="utf-8")
    w = L.Writer(a.source, a.release, tier=a.tier, licence=a.licence, inputs={"manual": True})
    n = 0
    for line in fh:
        line = line.strip()
        if not line:
            continue
        c = json.loads(line)
        if "claims" in c:
            items = c["claims"]
        else:
            items = [c]
        for it in items:
            w.add(it["subject"], it["predicate"], it["value"], it.get("vtype", "record"), it["record"],
                  it.get("method", "extracted"), it.get("confidence", 0.6), it.get("qualifiers"),
                  it.get("status", "active"), it.get("tier"), it.get("licence"), it.get("vkey"))
            n += 1
    info = w.finalize()
    print(json.dumps({"input": n, **info}, indent=1))
    return 0


def cmd_query(a) -> int:
    led = L.Ledger()
    rows = led.query(subject=a.subject, predicate=a.predicate, tier=a.tier, source=a.source,
                     status=a.status, vtype=a.vtype, vkey=a.vkey, regex=a.regex, limit=a.limit,
                     with_value=True)
    if a.json:
        print(json.dumps(rows, indent=1, ensure_ascii=False))
        return 0
    for r in rows:
        v = r.get("value")
        vs = json.dumps(v, ensure_ascii=False)
        if len(vs) > a.width:
            vs = vs[:a.width] + " …"
        print(f"{r['tier']} {r['source_id']}/{r['release']}  {r['subject']}  {r['predicate']}  [{r['vtype']}]  {vs}")
    print(f"-- {len(rows)} claim(s)", file=sys.stderr if a.quiet else sys.stdout)
    return 0


def cmd_stats(a) -> int:
    led = L.Ledger()
    s = led.stats()
    if a.json:
        print(json.dumps(s, indent=1, ensure_ascii=False))
        return 0
    print(f"claims {s['claims']:,}  subjects {s['subjects']:,}  ledger {s['ledger_bytes']/1e9:.2f} GB  db {s['db_bytes']/1e9:.2f} GB")
    print("by source:")
    for sid, v in s["by_source"].items():
        print(f"  {sid:22s} {v['release']}  {v['claims']:>9,}")
    print("by tier:", s["by_tier"])
    print("by predicate group:", s["by_predicate_group"])
    print("by subject class:", s["by_subject_class"])
    print("top predicates:")
    for p, n in list(s["by_predicate"].items())[:25]:
        print(f"  {p:22s} {n:>9,}")
    return 0


def cmd_validate(a) -> int:
    import validate as V
    rep = V.validate(sha_sample=a.sha_sample, full=a.full)
    if a.json:
        print(json.dumps(rep, indent=1, ensure_ascii=False))
    else:
        print(json.dumps({k: v for k, v in rep.items() if k not in ("errors", "samples")}, indent=1)[:4000])
        if rep.get("errors"):
            print("errors:", len(rep["errors"]))
            for e in rep["errors"][:20]:
                print(" ", e)
    return 0 if not rep.get("errors") else 1


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="claims/cli.py")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("add")
    p.add_argument("file")
    p.add_argument("--source", required=True)
    p.add_argument("--release", default="2026-12-26")
    p.add_argument("--tier", default="T5")
    p.add_argument("--licence", default=L.LIC["curated"])
    p.set_defaults(fn=cmd_add)

    p = sub.add_parser("query")
    p.add_argument("--subject")
    p.add_argument("--predicate")
    p.add_argument("--tier")
    p.add_argument("--source")
    p.add_argument("--status")
    p.add_argument("--vtype")
    p.add_argument("--vkey")
    p.add_argument("--regex", action="store_true")
    p.add_argument("--limit", type=int, default=40)
    p.add_argument("--width", type=int, default=160)
    p.add_argument("--json", action="store_true")
    p.add_argument("--quiet", action="store_true")
    p.set_defaults(fn=cmd_query)

    p = sub.add_parser("stats")
    p.add_argument("--json", action="store_true")
    p.set_defaults(fn=cmd_stats)

    p = sub.add_parser("validate")
    p.add_argument("--sha-sample", type=int, default=0)
    p.add_argument("--full", action="store_true")
    p.add_argument("--json", action="store_true")
    p.set_defaults(fn=cmd_validate)

    a = ap.parse_args(argv)
    return a.fn(a)


if __name__ == "__main__":
    raise SystemExit(main())
