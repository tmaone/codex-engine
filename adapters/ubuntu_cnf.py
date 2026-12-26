#!/usr/bin/env python3
"""adapters/ubuntu_cnf.py — T7 adapter: Ubuntu command-not-found commands.db → ownership.

commands.db (SQLite: `commands(cmdID, pkgID, command)` × `packages(pkgID, name, version,
component, priority)`), copied from the Ubuntu 26.04 (resolute, arm64) VM at
/var/lib/command-not-found/commands.db — the live database `cnf-update-db` builds from the
archive CnF indices.  52,036 command→package rows, 50,136 distinct commands, 16,108 packages.

Mapping (protocol 28 §6.2):
  command == a program of the ubuntu family (pre-ingest program:ubuntu:<cmd>)
      program:ubuntu:<cmd>  owned_by_package  {"family":"ubuntu","owner":<pkg>}   active
      qualifiers: command, package, version, component, priority, db
      value shape is the one the T1 cards already use for owned_by_package, so the conflict
      check compares like with like: same owner = agreement, different owner = status conflict
      (the T1 claim stays; the T7 one records the alternative provider).
  command is a program of ANOTHER family but not of ubuntu
      program:ubuntu:<cmd>  owned_by_package  same value                    proposed
      qualifiers: candidate_match = [families that hold it]
  command in no family snapshot
      no claim; listed in _unmapped.jsonl (command, package), counted.

Licence: GPL-3.0 (Ubuntu command-not-found data); the rows are facts, the DB is not shipped.
"""
from __future__ import annotations

import collections
import json
import os
import sqlite3

from common import (Adapter, LICENCES, RELEASE, anchor, build_manifest, load_manifest, program_subject,
                    rel, save_manifest, sha256_file, source_dir, sqlite_pointer_resolves)

SID = "ubuntu-cnf"
SPEC = LICENCES[SID]
POLICY = {"active_requires_existing": True, "active_prefixes": [], "proposed_prefixes": ["program:ubuntu:"]}
VM = "codex-ubuntu-26.04"
VM_PATH = "/var/lib/command-not-found/commands.db"
URL = "vm:%s:%s (Ubuntu 26.04 resolute arm64 cloud image, lima codex-ubuntu-26.04)" % (VM, VM_PATH)


def fetch(release: str = RELEASE) -> dict:
    """commands.db is copied from the VM (`limactl copy`); if it is not staged, try the VM."""
    d = source_dir(SID, release)
    dest = os.path.join(d, "commands.db")
    meta = os.path.join(d, "commands.db.metadata")
    existed = os.path.exists(dest)
    if not existed:
        import subprocess
        subprocess.run(["limactl", "start", VM], check=True)
        subprocess.run(["limactl", "copy", "%s:%s" % (VM, VM_PATH), dest], check=True)
        if not os.path.exists(meta):
            subprocess.run(["limactl", "copy", "%s:%s.metadata" % (VM, VM_PATH), meta], check=False)
    files = [{"name": "commands.db", "url": URL, "path": rel(dest), "sha256": sha256_file(dest),
              "bytes": os.path.getsize(dest), "origin": "staged" if existed else "vm-copy",
              "note": "SQLite command→package database, Ubuntu 26.04 resolute arm64"}]
    if os.path.exists(meta):
        files.append({"name": "commands.db.metadata", "url": URL + ".metadata", "path": rel(meta),
                      "sha256": sha256_file(meta), "bytes": os.path.getsize(meta), "origin": "vm-copy",
                      "note": "CnF index metadata of the archive lists the db was built from"})
    man = build_manifest(SPEC, files, URL, release=release, subject_policy=POLICY,
                         extra={"vm": VM, "vm_path": VM_PATH, "snapshot": "ubuntu-26.04-arm64-2026-12-26",
                                "ubuntu_suite": "resolute", "arch": "arm64"})
    save_manifest(SID, release, man)
    return man


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    dbp = os.path.join(d, "commands.db")
    rp = rel(dbp)
    sha = [f["sha256"] for f in man["files"] if f["name"] == "commands.db"][0]
    cn = sqlite3.connect("file:%s?mode=ro" % dbp, uri=True)
    rows = cn.execute("SELECT c.cmdID, c.command, p.pkgID, p.name, p.version, p.component, p.priority "
                      "FROM commands c JOIN packages p ON p.pkgID=c.pkgID ORDER BY c.cmdID").fetchall()
    n_cmd_rows = cn.execute("SELECT COUNT(*) FROM commands").fetchone()[0]
    n_pkgs = cn.execute("SELECT COUNT(*) FROM packages").fetchone()[0]
    cn.close()

    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "file": "commands.db"})
    progs = a.program_universe()
    ubuntu = progs.get("ubuntu", set())
    other = collections.defaultdict(list)
    for fam, names in progs.items():
        if fam == "ubuntu":
            continue
        for n in names:
            other[n].append(fam)

    n_matched = n_proposed = n_empty = 0
    unmapped = []
    for cmdID, cmd, pkgID, pkg, ver, comp, prio in rows:
        if not cmd or not cmd.strip():
            n_empty += 1          # 2 rows of the db carry an empty command string: no subject
            continue
        val = {"family": "ubuntu", "owner": pkg}
        q = {"family": "ubuntu", "command": cmd, "package": "package:dpkg:%s" % pkg, "version": ver,
             "component": comp, "priority": prio, "db": man["inputs"].get("ubuntu_suite", "resolute")}
        rec = anchor(rp, sha, pointer="commands.cmdID:%d" % cmdID, kind="source-row")
        if cmd in ubuntu:
            n_matched += 1
            a.emit(program_subject("ubuntu", cmd), "owned_by_package", val, "ref", rec, "mapped", 0.75, q)
        elif cmd in other:
            n_proposed += 1
            a.propose(program_subject("ubuntu", cmd), "owned_by_package", val, "ref", rec,
                      qualifiers=dict(q, candidate_match=sorted(other[cmd]),
                                      reason="command of another family; not in the ubuntu snapshot"))
        else:
            unmapped.append((cmd, pkg, ver, comp))
    a.unmapped = sorted({u[0] for u in unmapped})
    with open(os.path.join(d, "_unmapped.jsonl"), "w", encoding="utf-8") as fh:
        for cmd, pkg, ver, comp in unmapped:
            fh.write(json.dumps({"command": cmd, "package": pkg, "version": ver, "component": comp}) + "\n")
    extra = {"command_rows": len(rows), "commands_table": n_cmd_rows, "orphan_command_rows": n_cmd_rows - len(rows),
             "packages_table": n_pkgs, "distinct_commands": len({r[1] for r in rows}),
             "distinct_packages_with_commands": len({r[3] for r in rows}),
             "matched_ubuntu_programs": n_matched,
             "matched_ubuntu_distinct_commands": len({r[1] for r in rows if r[1] in ubuntu}),
             "matched_other_family_commands_proposed": n_proposed,
             "matched_other_family_distinct_commands": len({r[1] for r in rows if r[1] not in ubuntu and r[1] in other}),
             "unmapped_rows": len(unmapped), "unmapped_distinct_commands": len(a.unmapped),
             "empty_command_rows": n_empty,
             "unmapped_file": rel(os.path.join(d, "_unmapped.jsonl")),
             "unmapped_examples": a.unmapped[:25],
             "packages_in_ledger_before": len({s for s in a.existing_subject_set() if s.startswith("package:dpkg:")}),
             "ubuntu_packages_referenced": len({"package:dpkg:%s" % r[3] for r in rows if r[1] in ubuntu})}
    info = a.finish(extra=extra)
    info["manifest"] = man
    info["extra"] = extra
    return info


def run(release: str = RELEASE) -> dict:
    if load_manifest(SID, release) is None:
        fetch(release)
    return ingest(release)


if __name__ == "__main__":
    r = run()
    print(json.dumps({k: v for k, v in r.items() if k in ("claims", "added", "duplicates", "by_predicate",
                                                          "subjects", "conflicts", "agreements")}, indent=1)[:3000])
