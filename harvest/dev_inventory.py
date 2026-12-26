#!/usr/bin/env python3
"""2-R48 — development-landscape inventory (per-family counts) + frame record.

usage: dev_inventory.py [--root data/development]
Writes docs/2-research/data/program-surface/DEV-inventory.json
       docs/2-research/data/program-surface/DEV-frame.json

DEV-inventory.json: one block per family snapshot under data/development/ (programs, man/help
coverage, documentation by section, subcommand counts, the top subcommand programs, git's own
subcommand coverage) + a totals block.
DEV-frame.json: the frame definition per family exactly as recorded in the snapshot
(_snapshot.json frame + dev_packages + docs_sources), plus the doc level added.
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
OUTDIR = os.path.join(REPO, "docs", "2-research", "data", "program-surface")


def read_jsonl(path):
    out = []
    if not os.path.exists(path):
        return out
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if not line:
            continue
        try:
            out.append(json.loads(line))
        except Exception:
            pass
    return out


def read_tsv(path):
    rows = []
    if not os.path.exists(path):
        return rows
    for line in open(path, encoding="utf-8", errors="replace"):
        rows.append(line.rstrip("\n").split("\t"))
    return rows


def section_of(fn: str) -> str:
    """foo.3.gz -> 3 ; foo.1posix -> 1p ; foo.3pm -> 3pm ; mann dir handled by caller."""
    parts = fn.split(".")
    for p in reversed(parts[1:]):
        if p in ("gz", "bz2", "xz", "zst", "lzma"):
            continue
        return p
    return ""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=os.path.join(REPO, "data", "development"))
    ap.add_argument("--round", default="2-R48")
    a = ap.parse_args()

    inv = {"round": a.round, "root": os.path.relpath(a.root, REPO), "families": {}, "totals": {}}
    frame = {"round": a.round, "families": {}}
    tot = collections.Counter()
    lvl_tot = collections.Counter()

    for snap in sorted(os.listdir(a.root)):
        sd = os.path.join(a.root, snap)
        sj = os.path.join(sd, "_snapshot.json")
        if not os.path.isdir(sd) or not os.path.exists(sj):
            continue
        s = json.load(open(sj, encoding="utf-8"))
        fam = s.get("frame", {}).get("family") or snap.split("-arm64-")[0].split("-")[0]
        recs = read_jsonl(os.path.join(sd, "programs.jsonl"))
        programs = len(recs)
        with_man = sum(1 for r in recs if (r.get("docs") or {}).get("man"))
        with_help = sum(1 for r in recs if (r.get("help") or {}).get("forms"))
        n_man_prog = sum(len((r.get("docs") or {}).get("man") or []) for r in recs)
        # os/man sections from the stored tree (authoritative; includes section-suffixed names)
        sec = collections.Counter()
        manroot = os.path.join(sd, "os", "man")
        if os.path.isdir(manroot):
            for d in sorted(os.listdir(manroot)):
                dd = os.path.join(manroot, d)
                if not os.path.isdir(dd):
                    continue
                for f in os.listdir(dd):
                    if not os.path.isfile(os.path.join(dd, f)):
                        continue
                    sec[section_of(f) or d] += 1
        def level(sect):
            if sect in ("n", "3p", "3pm", "ntcl"):
                return "development"
            b = sect[:1]
            if b in "16":
                return "program"
            if b in "0239":
                return "development"
            if b in "4578":
                return "system"
            return "other"
        lvl = collections.Counter()
        for k, v in sec.items():
            lvl[level(k)] += v
        # subcommands
        subs = []
        for p in (os.path.join(sd, "subcommands", "subcommands.jsonl"),
                  os.path.join(sd, "subcommands.jsonl")):
            subs += read_jsonl(p)
        subprog = collections.Counter()
        for r in subs:
            nm = r.get("program") or r.get("name")
            if nm:
                subprog[nm] += 1
        nodes = {}
        pdir = os.path.join(sd, "programs")
        if os.path.isdir(pdir):
            for n in sorted(os.listdir(pdir)):
                sd_ = os.path.join(pdir, n, "sub")
                if os.path.isdir(sd_):
                    nodes[n] = sum(1 for x in os.listdir(sd_) if os.path.isdir(os.path.join(sd_, x)))
        props = s.get("subcommands") or {}
        if not props:
            sp = os.path.join(sd, "subcommands_summary.json")
            if os.path.exists(sp):
                sm = json.load(open(sp, encoding="utf-8"))
                props = {
                    "candidates": None,
                    "programs_with_command_list": sm.get("programs_with_subprobes"),
                    "nodes_depth1": None,
                    "nodes_depth2": None,
                    "probes_total": sm.get("probe_lines"),
                    "help_like_depth1": sm.get("subcommands_with_help_like"),
                    "timeouts": (sm.get("failures") or {}).get("timeout"),
                }
        props = dict(props)
        if props.get("nodes_depth1") is None:
            props["nodes_depth1"] = sum(nodes.values())
            d2 = 0
            for n in nodes:
                for x in os.listdir(os.path.join(pdir, n, "sub")):
                    xp = os.path.join(pdir, n, "sub", x)
                    if os.path.isdir(xp):
                        d2 += sum(1 for y in os.listdir(xp) if os.path.isdir(os.path.join(xp, y)))
            props["nodes_depth2"] = d2
        git_info = {"subcommand_nodes": nodes.get("git", 0),
                    "probed_records": subprog.get("git", 0)}
        if "git" in nodes:
            git_info["forms_per_sub"] = sorted({
                f for sub in os.listdir(os.path.join(pdir, "git", "sub"))
                if os.path.isdir(os.path.join(pdir, "git", "sub", sub))
                for f in os.listdir(os.path.join(pdir, "git", "sub", sub))
                if f.endswith(".rc")})
        block = {
            "snapshot": snap,
            "family": fam,
            "source": s.get("source", "container"),
            "vm": s.get("vm"),
            "added_packages_count": s.get("added_packages_count"),
            "programs": programs,
            "frame_installed": s.get("frame_installed"),
            "doc_tooling": s.get("doc_tooling"),
            "with_man": with_man,
            "man_files_attached": n_man_prog,
            "with_help_capture": with_help,
            "docs_files": s.get("docs_files"),
            "docs_by_section": dict(sorted(sec.items())),
            "docs_by_level": dict(lvl),
            "subcommands": {
                "candidates": props.get("candidates"),
                "programs_with_command_list": props.get("programs_with_command_list"),
                "nodes_depth1": props.get("nodes_depth1"),
                "nodes_depth2": props.get("nodes_depth2"),
                "probes": props.get("probes_total"),
                "help_like_depth1": props.get("help_like_depth1"),
                "timeouts": props.get("timeouts"),
                "programs_with_sub_nodes": len(nodes),
                "top_programs": subprog.most_common(8),
            },
            "git": git_info,
        }
        inv["families"][fam] = block
        tot["programs"] += programs
        tot["with_man"] += with_man
        tot["with_help_capture"] += with_help
        tot["dev_doc_files"] += sum(sec.values())
        tot["subcommand_nodes"] += len(nodes)
        for k, v in lvl.items():
            lvl_tot[k] += v

        fr = s.get("frame", {})
        frame["families"][fam] = {
            "snapshot": snap,
            "source": s.get("source", "container"),
            "vm": s.get("vm"),
            "added_packages_count": s.get("added_packages_count"),
            "image": fr.get("image"),
            "matched_with": fr.get("matched_with"),
            "docs_packages": fr.get("docs_packages"),
            "notes": fr.get("notes"),
            "dev_packages": s.get("dev_packages"),
            "docs": {
                "sections": s.get("docs_by_section"),
                "files": s.get("docs_files"),
                "sources": (read_tsv(os.path.join(sd, "raw", "meta", "docs_sources.tsv"))[1:]
                            if os.path.exists(os.path.join(sd, "raw", "meta", "docs_sources.tsv")) else None),
            },
            "pkgmgr": (open(os.path.join(sd, "raw", "meta", "pkgmgr"), encoding="utf-8",
                            errors="replace").read().strip()[:300]
                       if os.path.exists(os.path.join(sd, "raw", "meta", "pkgmgr")) else None),
        }

    inv["totals"] = dict(tot)
    inv["docs_by_level_total"] = dict(lvl_tot)
    os.makedirs(OUTDIR, exist_ok=True)
    json.dump(inv, open(os.path.join(OUTDIR, "DEV-inventory.json"), "w"), indent=1)
    json.dump(frame, open(os.path.join(OUTDIR, "DEV-frame.json"), "w"), indent=1)
    print(json.dumps({"families": {k: {"programs": v["programs"], "docs": v["docs_by_level"],
                                       "git_subs": v["git"]["subcommand_nodes"]}
                                  for k, v in inv["families"].items()},
                      "totals": inv["totals"], "levels": inv["docs_by_level_total"]}, indent=1))


if __name__ == "__main__":
    main()
