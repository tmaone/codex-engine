#!/usr/bin/env python3
"""adapters/contents_index.py — shared mapper for Debian/Ubuntu `Contents-<arch>.gz` indexes (2-R66c).

A Contents index is a flat text table, one line per file path:

    usr/bin/ls                                          utils/coreutils
    usr/bin/geoipupdate                                 contrib/net/geoipupdate   (Debian contrib)
    bin/cgroups-mount                                   universe/admin/cgroup-lite (Ubuntu)

The package column is `[<component>/]<section>/<package>[,<section>/<package>…]` (a file can
be shipped by several packages: `kernel/linux-image-…,kernel/linux-image-…-unsigned`).

What the mapper emits (protocol 28 §6.2: mapped, never merged; T7 alternate):

  executable path (bin/, sbin/, usr/bin/, usr/sbin/, usr/libexec/, usr/games/) whose basename
  is a program of the family (pre-ingest `program:<family>:<name>`)
      program:<family>:<name>  owned_by_package  {"family": <family>, "owner": <package>}
          one claim per (program, package) pair (the archive lists every provider; the T1 card
          holds the one installed in the snapshot → same owner = agreement, different = status
          conflict, recorded with conflict_with; the T1 claim is untouched)
          qualifiers: files (paths, capped), file_count, section, component,
                      package: package:dpkg:<pkg>, source_file, contents_row
  basename is a program of ANOTHER family (not this one)
      proposed `program:<family>:<name>` owned_by_package, qualifiers candidate_match=[families],
      in_snapshot: false   (same rule as ubuntu-cnf)
  basename is no program of any family → listed in `_unmapped.jsonl` (command, package, path),
      counted, and present in the package's `executables` list (below)
  every package of the index (else branch: the non-program files)
      package:dpkg:<package>  has_field  record {field: "archive_contents", family, name,
          component, section, files (per-file counts), file_count, executables,
          executables_count, truncated}
      one claim per package: the aggregated file list of a package in the archive, anchored by
      JSON pointer into the derived `package-index.json`; the package subject is created under
      the declared prefix `package:dpkg:`.

Anchors: the gz indexes are not line-anchorable, so the adapter writes two derived staging
files next to them (deterministic, regenerated on every run, sha-recorded in the manifest):

  exec-index.tsv     one line per executable-path row: file, row, path, component, section, package
  package-index.json {"generated_from": …, "packages": [{name, component, section, file_count,
                      files: {<index>: n}, executables: [...], edge_files: {dirlen: n}}]}

Execution rows are line-anchored in exec-index.tsv (pointer = "contents-row:<n>"), package
claims JSON-pointer-anchored in package-index.json.  Memory: the gz files are streamed line by
line; only executable-path rows (tens of thousands) are held.
"""
from __future__ import annotations

import collections
import gzip
import json
import os

from common import (Adapter, LICENCES, RELEASE, anchor, build_manifest, load_manifest, program_subject, rel,
                    save_manifest, sha256_file, source_dir, stage_url)

EXEC_DIRS = ("bin/", "sbin/", "usr/bin/", "usr/sbin/", "usr/libexec/", "usr/games/")
EXE_CAP = 300
PATH_CAP = 20


# ------------------------------------------------------------------ fetch
def fetch(sid: str, release: str, specs: list[dict], url_note: str, policy: dict, extra: dict) -> dict:
    d = source_dir(sid, release)
    files = []
    for sp in specs:
        rec = stage_url(sid, release, sp["name"], sp["url"], timeout=2400)
        rec.update({"component": sp["component"], "arch": sp["arch"]})
        files.append(rec)
    man = build_manifest(LICENCES[sid], files, url_note, release=release, subject_policy=policy,
                         extra=dict(extra, files={sp["name"]: {"component": sp["component"], "arch": sp["arch"]}
                                                  for sp in specs}))
    save_manifest(sid, release, man)
    return man


# ------------------------------------------------------------------ parse
def parse_token(tok: str, default_component: str):
    """`[component/]section/package` → (component, section, package)."""
    parts = tok.split("/")
    if len(parts) == 2:
        return default_component, parts[0], parts[1]
    if len(parts) >= 3:
        return parts[0], parts[1], parts[-1]
    return default_component, "", parts[-1]


def scan(path: str, default_component: str):
    """Stream one Contents gz → (exec_rows, packages).

    exec_rows: list of dicts {file, row, path, base, component, section, package}
    packages:  dict (component, package) -> {section, file_count, files: Counter(index_name), exec: [bases]}
    The package scan covers every row (not only executables) so the package claim holds the whole
    file count; `files` per index name is filled by the caller.
    """
    exec_rows = []
    pkgs: dict = {}
    fname = os.path.basename(path)
    n_rows = 0
    with gzip.open(path, "rt", encoding="utf-8", errors="replace") as fh:
        for ln, line in enumerate(fh, 1):
            if not line or line[0] == "F" and line.startswith("FILE"):
                continue
            parts = line.rstrip("\n").split(None, 1)
            if len(parts) < 2:
                continue
            p, col = parts[0], parts[1].strip()
            n_rows += 1
            base = p.rsplit("/", 1)[-1]
            d = p.rsplit("/", 1)[0] + "/" if "/" in p else ""
            is_exec = d in EXEC_DIRS and base
            for tok in col.split(","):
                tok = tok.strip()
                if not tok:
                    continue
                comp, sec, pkg = parse_token(tok, default_component)
                key = (comp, pkg)
                pk = pkgs.get(key)
                if pk is None:
                    pk = pkgs[key] = {"section": sec, "file_count": 0, "files": collections.Counter(),
                                      "exec": [], "exec_set": set(), "index": {}}
                pk["file_count"] += 1
                pk["files"][fname] += 1
                pk["index"].setdefault(fname, {}).setdefault("first_row", ln)
                if is_exec:
                    exec_rows.append({"file": fname, "row": ln, "path": p, "base": base, "component": comp,
                                      "section": sec, "package": pkg})
                    if base not in pk["exec_set"]:
                        pk["exec_set"].add(base)
                        pk["exec"].append(base)
    return n_rows, exec_rows, pkgs


# ------------------------------------------------------------------ ingest
def ingest(sid: str, family: str, release: str, policy: dict, extra_in: dict | None = None) -> dict:
    man = load_manifest(sid, release)
    if man is None:
        raise RuntimeError("no manifest for %s/%s (run fetch)" % (sid, release))
    d = source_dir(sid, release, create=False)
    file_meta = man["inputs"].get("files") or {}
    spec_files = [f for f in man["files"] if f["name"] in file_meta]
    a = Adapter(LICENCES[sid], release, subject_policy=policy,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (sid, release),
                        "derived": ["exec-index.tsv", "package-index.json"]})
    progs = a.program_universe()
    own = progs.get(family, set())
    other = collections.defaultdict(list)
    for fam, names in progs.items():
        if fam == family:
            continue
        for n in names:
            other[n].append(fam)

    # ---- pass 1: scan every index file
    exec_rows = []
    pkgs: dict = {}
    per_file = {}
    for f in spec_files:
        comp0 = file_meta[f["name"]]["component"]
        p = os.path.join(d, f["name"])
        n_rows, er, pk = scan(p, comp0)
        per_file[f["name"]] = {"rows": n_rows, "exec_rows": len(er), "component": comp0,
                               "arch": file_meta[f["name"]]["arch"], "sha256": f["sha256"]}
        exec_rows.extend(er)
        for key, v in pk.items():
            dst = pkgs.get(key)
            if dst is None:
                pkgs[key] = v
            else:
                dst["file_count"] += v["file_count"]
                dst["files"].update(v["files"])
                for b in v["exec"]:
                    if b not in dst["exec_set"]:
                        dst["exec_set"].add(b)
                        dst["exec"].append(b)

    # ---- derived exec index (deterministic: scan order)
    exec_index_path = os.path.join(d, "exec-index.tsv")
    with open(exec_index_path, "w", encoding="utf-8") as fh:
        for i, r in enumerate(exec_rows, 1):
            r["line"] = i
            fh.write("%s\t%d\t%s\t%s\t%s\t%s\n" % (r["file"], r["row"], r["path"], r["component"],
                                                   r["section"], r["package"]))
    exec_sha = sha256_file(exec_index_path)
    exec_rel = rel(exec_index_path)

    # ---- derived package index (deterministic: sorted by (component, package))
    pkg_list = []
    for (comp, pkg) in sorted(pkgs):
        v = pkgs[(comp, pkg)]
        pkg_list.append({"name": pkg, "component": comp, "section": v["section"],
                         "file_count": v["file_count"], "files": dict(sorted(v["files"].items())),
                         "executables_count": len(v["exec"]), "executables": sorted(v["exec"]),
                         "first_rows": {k: d0.get("first_row") for k, d0 in sorted(v["index"].items())}})
    pkg_index = {"schema": "contents-package-index/v1", "family": family, "source_id": sid,
                 "release": release, "packages": pkg_list}
    pkg_index_path = os.path.join(d, "package-index.json")
    with open(pkg_index_path, "w", encoding="utf-8") as fh:
        json.dump(pkg_index, fh, indent=0, ensure_ascii=False)
    pkg_sha = sha256_file(pkg_index_path)
    pkg_rel = rel(pkg_index_path)

    # ---- pass 2: ownership claims on program subjects
    by_pair: dict = {}
    for r in exec_rows:
        key = (r["base"], r["package"])
        e = by_pair.get(key)
        if e is None:
            e = by_pair[key] = {"paths": [], "line": r["line"], "component": r["component"],
                                "section": r["section"], "file": r["file"], "row": r["row"]}
        if len(e["paths"]) < PATH_CAP and r["path"] not in e["paths"]:
            e["paths"].append(r["path"])
    pairs_prog = pairs_prop = 0
    unmapped: dict = {}
    for (base, pkg), e in sorted(by_pair.items()):
        rec = anchor(exec_rel, exec_sha, line=e["line"], pointer="contents-row:%d" % e["row"], kind="derived-row",
                     note="%s row %d" % (e["file"], e["row"]))
        q = {"family": family, "command": base, "package": "package:dpkg:%s" % pkg, "section": e["section"],
             "component": e["component"], "files": e["paths"], "file_count": len(e["paths"]),
             "source_file": e["file"], "contents_row": e["row"], "index": "Contents"}
        val = {"family": family, "owner": pkg}
        if base in own:
            pairs_prog += 1
            a.emit(program_subject(family, base), "owned_by_package", val, "ref", rec, "mapped", 0.8, q)
        elif base in other:
            pairs_prop += 1
            a.propose(program_subject(family, base), "owned_by_package", val, "ref", rec, "mapped", 0.3,
                      qualifiers=dict(q, candidate_match=sorted(other[base]), in_snapshot=False,
                                      reason="command of another family; not in the %s snapshot" % family))
        else:
            u = unmapped.get(base)
            if u is None:
                u = unmapped[base] = {"command": base, "packages": [], "path": e["paths"][0] if e["paths"] else None}
            if pkg not in u["packages"] and len(u["packages"]) < 8:
                u["packages"].append(pkg)
    up = os.path.join(d, "_unmapped.jsonl")
    with open(up, "w", encoding="utf-8") as fh:
        for base in sorted(unmapped):
            fh.write(json.dumps(unmapped[base], ensure_ascii=False) + "\n")

    # ---- pass 3: package-level contents record (the non-program files, aggregated)
    for i, pk in enumerate(pkg_list):
        rec = anchor(pkg_rel, pkg_sha, pointer="/packages/%d" % i, kind="derived-record",
                     note="package-index.json packages[%d]" % i)
        exe = pk["executables"]
        rec_val = {"field": "archive_contents", "family": family, "name": pk["name"],
                   "component": pk["component"], "section": pk["section"], "file_count": pk["file_count"],
                   "files": pk["files"], "executables_count": pk["executables_count"],
                   "executables": exe[:EXE_CAP], "truncated": len(exe) > EXE_CAP, "index": "Contents"}
        a.emit("package:dpkg:%s" % pk["name"], "has_field", rec_val, "record", rec, "extracted", 0.8,
               {"family": family, "manager": "dpkg", "name": pk["name"], "component": pk["component"],
                "section": pk["section"], "field": "archive_contents", "source": "Contents index"})

    extra = {"family": family, "files": per_file, "rows_total": sum(v["rows"] for v in per_file.values()),
             "exec_rows": len(exec_rows), "distinct_exec_basenames": len({r["base"] for r in exec_rows}),
             "packages": len(pkg_list), "packages_with_executables": sum(1 for p in pkg_list if p["executables"]),
             "program_pairs": pairs_prog, "program_pairs_proposed": pairs_prop,
             "programs_matched": len({b for (b, _p) in by_pair if b in own}),
             "programs_of_family": len(own),
             "unmapped_commands": len(unmapped), "unmapped_file": rel(up),
             "unmapped_examples": sorted(unmapped)[:25],
             "exec_index": {"file": exec_rel, "sha256": exec_sha, "rows": len(exec_rows)},
             "package_index": {"file": pkg_rel, "sha256": pkg_sha, "packages": len(pkg_list)},
             "subjects": {"package_dpkg_existing_before": len({s for s in a.existing_subject_set()
                                                               if s.startswith("package:dpkg:")})}}
    if extra_in:
        extra.update(extra_in)
    info = a.finish(extra=extra)
    info["manifest"] = man
    info["extra"] = extra
    return info


def run(sid: str, family: str, release: str, specs: list[dict], url_note: str, policy: dict,
        extra: dict) -> dict:
    man = load_manifest(sid, release)
    if man is None or any(not os.path.exists(os.path.join(source_dir(sid, release), sp["name"])) for sp in specs):
        man = fetch(sid, release, specs, url_note, policy, extra)
    return ingest(sid, family, release, policy, extra)
