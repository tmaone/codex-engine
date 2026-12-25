#!/usr/bin/env python3
"""Query CLI over the graph (exact queries, host resolver, semantic search).

  query.py stats
  query.py label <label>                      # programs with an option of this label
  query.py options <name> [--host macos-27.3]
  query.py operations <name>                  # operations of one program + resolutions
  query.py resolve <name> <label> [--value V] [--hosts a,b]   # D170 resolver, per host
  query.py caps <name> <label> [--hosts a,b]  # one line per host: argv fragment or ERROR
  query.py seealso <name> [--host macos-27.3]
  query.py pattern --consumes file --provides data --label output-file
  query.py config <path> [--exact]            # which programs read a config file/directory (2-R41)
  query.py env <NAME|PREFIX*> [--prefix]      # which programs use an environment variable (2-R41)
  query.py semantic <text> [-k 5] [--kind program|option] [--no-aggregate]
"""
from __future__ import annotations

import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import graph  # noqa: E402


def short_hosts(h):
    return h.split("-")[0] if h else h


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("stats")
    p = sub.add_parser("label"); p.add_argument("label")
    p = sub.add_parser("options"); p.add_argument("name"); p.add_argument("--host")
    p = sub.add_parser("operations"); p.add_argument("name"); p.add_argument("--hosts")
    p = sub.add_parser("resolve"); p.add_argument("name"); p.add_argument("label")
    p.add_argument("--value"); p.add_argument("--hosts")
    p = sub.add_parser("caps"); p.add_argument("name"); p.add_argument("label"); p.add_argument("--hosts")
    p = sub.add_parser("seealso"); p.add_argument("name"); p.add_argument("--host")
    p = sub.add_parser("pattern"); p.add_argument("--consumes"); p.add_argument("--provides"); p.add_argument("--label")
    p = sub.add_parser("config"); p.add_argument("path"); p.add_argument("--exact", action="store_true")
    p = sub.add_parser("env"); p.add_argument("name"); p.add_argument("--prefix", action="store_true")
    p = sub.add_parser("semantic"); p.add_argument("text"); p.add_argument("-k", type=int, default=5)
    p.add_argument("--kind"); p.add_argument("--no-aggregate", action="store_true")
    p.add_argument("--embedder", default="auto")
    p = sub.add_parser("docs"); p.add_argument("level", nargs="?"); p.add_argument("--family")
    p.add_argument("--limit", type=int, default=20)
    p = sub.add_parser("docs-unattached"); p.add_argument("--family"); p.add_argument("--level")
    p.add_argument("--limit", type=int, default=20)
    p = sub.add_parser("docs-mention"); p.add_argument("term"); p.add_argument("--family")
    p.add_argument("--limit", type=int, default=20)
    args = ap.parse_args()
    g = graph.Graph()
    if args.cmd == "stats":
        m = g.meta()
        print(json.dumps({"build": m.get("calls"), "hosts": g.hosts()}, indent=1))
    elif args.cmd == "label":
        res = g.programs_with_label(args.label)
        print(json.dumps({k: [(x["host"], x["class"], x["forms"]) for x in v] for k, v in res.items()}, indent=1))
        print(f"# {len(res)} programs, {sum(len(v) for v in res.values())} option nodes", file=sys.stderr)
    elif args.cmd == "options":
        for o in g.options(args.name, args.host):
            print(f"{o['host']:14s} {o['class']:9s} {o['label']:28s} {'/'.join(o['forms']):42s} {o['arity']:8s} "
                  f"conf={o['confidence']['score']:.2f} {o['confidence']['bucket']}")
    elif args.cmd == "operations":
        hosts = args.hosts.split(",") if args.hosts else None
        for op in g.operations_of(args.name):
            r = g.resolve(args.name, op["label"], hosts)
            frags = []
            for hk, v in r["hosts"].items():
                frags.append(f"{short_hosts(hk)}:{v['argv_fragment'] if v.get('ok') else 'ERROR(' + v['error'] + ')'}")
            print(f"{op['label']:30s} {' | '.join(frags)}")
    elif args.cmd in ("resolve", "caps"):
        hosts = args.hosts.split(",") if args.hosts else None
        hosts = [h for hh in (hosts or []) for h in (g.hosts() if hh == "all" else [hh])]
        r = g.resolve(args.name, args.label, hosts or None, getattr(args, "value", None))
        if args.cmd == "resolve":
            print(json.dumps(r, indent=1))
        else:
            for hk, v in r["hosts"].items():
                print(f"{hk:16s} " + (v["argv_fragment"] if v.get("ok") else f"ERROR {v['error']}: {v.get('message','')}"))
    elif args.cmd == "seealso":
        for r in g.see_also(args.name, args.host):
            print(f"{r['from']:26s} -> {r['to']:34s} {'resolved' if r['resolved'] else 'stub'}")
    elif args.cmd == "pattern":
        for r in g.pattern(args.consumes, args.provides, args.label):
            print(f"{r['program']:16s} {r['family']}")
    elif args.cmd == "config":
        rows = g.programs_reading_config(args.path, by_prefix=not args.exact)
        for r in rows:
            print(f"{r['program']:20s} {r['host']:14s} {r['path']:44s} {str(r['role']):8s} "
                  f"{str(r['access']):5s} conf={r['confidence']}  {r['description'][:80]}")
        print(f"# {len(rows)} edges, {len({(r['program'], r['host']) for r in rows})} program cards", file=sys.stderr)
    elif args.cmd == "env":
        rows = g.programs_using_env(args.name, by_prefix=args.prefix or args.name.endswith("*"))
        for r in rows:
            print(f"{r['program']:20s} {r['host']:14s} {r['name']:28s} {str(r['kind']):7s} "
                  f"conf={r['confidence']}  {r['description'][:80]}")
        print(f"# {len(rows)} edges, {len({(r['program'], r['host']) for r in rows})} program cards", file=sys.stderr)
    elif args.cmd == "docs":
        if not args.level:
            print(json.dumps(g.doc_counts(args.family), indent=1))
        else:
            rows = g.docs_by_level(args.family, args.level, limit=None)
            for r in rows[:args.limit]:
                print(f"{r['doc_id']:34s} {r['summary'][:90] if r['summary'] else ''}")
            print(f"# {len(rows)} docs", file=sys.stderr)
    elif args.cmd == "docs-unattached":
        res = g.docs_not_attached(args.family, args.level, limit=args.limit)
        for r in res["docs"]:
            print(f"{r['doc_id']:34s} {r['level']:11s} {r['summary'][:80] if r['summary'] else ''}")
        print(f"# {res['count']} docs with no `documents` edge", file=sys.stderr)
    elif args.cmd == "docs-mention":
        res = g.docs_mentioning(args.term, args.family, limit=args.limit or 20)
        for r in res["docs"]:
            print(f"{r['doc_id']:34s} {r['level']:11s} {r['summary'][:80] if r['summary'] else ''}")
        print(f"# {res['count']} docs mention {args.term}", file=sys.stderr)
    elif args.cmd == "semantic":
        sem = graph.Semantic(prefer=args.embedder)
        hits = sem.query(args.text, k=args.k, kind=args.kind, aggregate=not args.no_aggregate)
        print(f"# embedder: {sem.meta.get('embedder')} dim={sem.meta.get('dim')}", file=sys.stderr)
        for h in hits:
            print(f"{h['score']:.3f} {h['program']:16s} {h['host']:14s} {h['kind']:8s} {h['text'][:140]}")


if __name__ == "__main__":
    main()
