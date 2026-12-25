#!/usr/bin/env python3
"""2-R48 — seed git's full subcommand list into the subcommand candidates.

`git --help`/`git -h` print only the ~20 "most commonly used" commands, so the tolerant candidate
parser (harvest/extract_subcommands.py / subcmd_parse.py) cannot see the rest.  git can enumerate
itself: `git --list-cmds=builtins,main,others` (169 names on git 2.53 / Ubuntu, 176 on Apple git
2.54).  This script merges that list into the candidates, with the enumeration recorded as the
evidence, so the depth-1 probe covers every subcommand git reports.

usage: dev_git_seed.py <snapshot-dir> <git-list-file>
  linux layout  -> appends  git<TAB><sub><TAB>dev-seed  to subcommands/candidates.tsv
  macOS layout  -> patches the {"program": "git"} record of subcommands_candidates.jsonl
"""
import json
import os
import sys


def main():
    snap, listfile = sys.argv[1].rstrip("/"), sys.argv[2]
    subs = sorted({l.strip() for l in open(listfile, encoding="utf-8", errors="replace") if l.strip()})
    cj = os.path.join(snap, "subcommands_candidates.jsonl")
    if os.path.exists(cj):
        recs = [json.loads(l) for l in open(cj, encoding="utf-8") if l.strip()]
        n = 0
        for r in recs:
            if r.get("program") == "git":
                have = set(r.get("candidates") or [])
                add = [s for s in subs if s not in have]
                r["candidates"] = sorted(have | set(subs))
                r.setdefault("evidence", []).append(
                    {"strategy": "list-cmds", "argv": "git --list-cmds=builtins,main,others",
                     "added": len(add)})
                n = len(r["candidates"])
        with open(cj, "w", encoding="utf-8") as f:
            for r in recs:
                f.write(json.dumps(r, ensure_ascii=False) + "\n")
        print(json.dumps({"layout": "macos", "git_candidates": n, "seeded": len(subs)}))
        return
    ts = os.path.join(snap, "subcommands", "candidates.tsv")
    have = set()
    with open(ts, encoding="utf-8") as f:
        for line in f:
            p = line.rstrip("\n").split("\t")
            if len(p) >= 2 and p[0] == "git":
                have.add(p[1])
    with open(ts, "a", encoding="utf-8") as f:
        for s in subs:
            if s not in have:
                f.write(f"git\t{s}\tdev-seed\n")
    print(json.dumps({"layout": "linux", "git_candidates": len(have | set(subs)), "seeded": len(subs)}))


if __name__ == "__main__":
    main()
