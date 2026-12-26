#!/usr/bin/env python3
"""adapters/arch_files.py — T7 adapter: Arch Linux ARM `.files` databases → ownership (2-R66c).

Sources: `mirror.archlinuxarm.org/aarch64/{core,extra}/{core,extra}.files.tar.gz` — the pacman
file databases of the two official Arch Linux ARM repositories (aarch64, the arch snapshot is
arch-arm64).  A .files database is a tar.gz of one directory per package:

    acl-2.4.0-1/desc      %NAME% %BASE% %VERSION% %DESC% %CSIZE% %ISIZE% %URL% %LICENSE% %ARCH% …
    acl-2.4.0-1/files     %FILES% then one path per line (directories end with '/')

Mapping (same rules as the Debian/Ubuntu Contents adapter, contents_index.py):
  executable path (bin/, sbin/, usr/bin/, usr/sbin/, usr/libexec/, usr/games/) whose basename
  is a program of the arch family (`program:arch:<name>`)
      owned_by_package {"family": "arch", "owner": <package>}   active / conflict vs the T1 card
  basename is a program of another family, not arch
      proposed program:arch:<name> (candidate_match, in_snapshot: false)
  any other basename → counted in `_unmapped.jsonl`
  every package
      package:pacman:<name>  has_field  record {field: "archive_contents", family: arch, name,
      version, desc, license, url, arch, repo, file_count, top_dirs, executables_count,
      executables, truncated}
  Anchors: JSON pointers into the derived `arch-files-index.json` (packages[i], packages[i]/bins[j]).

Licence: the file lists and desc fields are package facts; per-package licence is recorded in the
package record (not re-licensed).  No prose is copied as a claim value.
"""
from __future__ import annotations

import collections
import json
import os
import tarfile

from common import (Adapter, LICENCES, RELEASE, anchor, build_manifest, load_manifest, program_subject, rel,
                    save_manifest, sha256_file, source_dir, stage_url)

SID = "arch-files"
SPEC = LICENCES[SID]
POLICY = {"active_requires_existing": True, "active_prefixes": ["package:pacman:"],
          "proposed_prefixes": ["program:arch:"]}
BASE = "http://mirror.archlinuxarm.org/aarch64"
SPECS = [
    {"name": "core.files.tar.gz", "url": BASE + "/core/core.files.tar.gz", "repo": "core"},
    {"name": "extra.files.tar.gz", "url": BASE + "/extra/extra.files.tar.gz", "repo": "extra"},
]
URL_NOTE = BASE + "/{core,extra}/{core,extra}.files.tar.gz (Arch Linux ARM aarch64, 2026-12-26)"
EXTRA = {"distro": "archlinuxarm", "arch": "aarch64", "repos": ["core", "extra"], "family": "arch"}
EXEC_DIRS = ("bin/", "sbin/", "usr/bin/", "usr/sbin/", "usr/libexec/", "usr/games/")
EXE_CAP = 300
PATH_CAP = 8


def parse_desc(text: str) -> dict:
    out, key, buf = {}, None, []
    for line in text.split("\n"):
        if line.startswith("%") and line.endswith("%") and line.count("%") == 2:
            if key:
                out[key] = "\n".join(buf).strip()
            key, buf = line.strip("%"), []
        elif line == "":
            continue
        else:
            buf.append(line)
    if key:
        out[key] = "\n".join(buf).strip()
    return out


def fetch(release: str = RELEASE) -> dict:
    files = []
    for sp in SPECS:
        rec = stage_url(SID, release, sp["name"], sp["url"], timeout=2400)
        rec["repo"] = sp["repo"]
        files.append(rec)
    man = build_manifest(SPEC, files, URL_NOTE, release=release, subject_policy=POLICY, extra=EXTRA)
    save_manifest(SID, release, man)
    return man


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "derived": ["arch-files-index.json"]})
    progs = a.program_universe()
    own = progs.get("arch", set())
    other = collections.defaultdict(list)
    for fam, names in progs.items():
        if fam == "arch":
            continue
        for n in names:
            other[n].append(fam)

    packages = []
    exec_rows = []            # (pkg_idx, base, path)
    per_repo = {}
    for f in man["files"]:
        repo = f.get("repo") or f["name"].split(".")[0]
        p = os.path.join(d, f["name"])
        cur = None          # {"dir": <pkg-ver dir>, "desc": {...}|None, "files": str|None}
        n_pkg = 0
        n_paths = 0

        def flush(cur):
            """Emit one package from (desc, files) once both are present, in either tar order."""
            nonlocal n_pkg, n_paths
            if not cur or not cur["desc"] or cur["files"] is None or not cur["desc"].get("NAME"):
                return
            data = cur["files"]
            lines = data.split("\n")
            top = collections.Counter()
            bins = collections.OrderedDict()
            n_files = 0
            for ln in lines[1:]:
                if not ln or ln.endswith("/"):
                    continue
                n_files += 1
                n_paths += 1
                seg = ln.split("/")
                top["/".join(seg[:2]) if len(seg) > 2 else seg[0]] += 1
                dr = ln.rsplit("/", 1)[0] + "/" if "/" in ln else ""
                if dr in EXEC_DIRS:
                    base = ln.rsplit("/", 1)[-1]
                    bins.setdefault(base, [])
                    if len(bins[base]) < PATH_CAP:
                        bins[base].append(ln)
            ds = cur["desc"]
            idx = len(packages)
            packages.append({
                "name": ds.get("NAME"), "repo": repo, "version": ds.get("VERSION"), "base": ds.get("BASE"),
                "desc": ds.get("DESC"), "license": ds.get("LICENSE"), "url": ds.get("URL"),
                "arch": ds.get("ARCH"), "packager": ds.get("PACKAGER"), "file_count": n_files,
                "top_dirs": dict(top.most_common(12)),
                "bins": [{"name": b, "paths": ps} for b, ps in bins.items()],
                "executables_count": len(bins), "executables": list(bins), "source_db": f["name"]})
            for b in bins:
                exec_rows.append((idx, b))
            n_pkg += 1
            cur["files"] = None

        with tarfile.open(p, "r|gz") as tf:
            for m in tf:
                parts = m.name.split("/")
                if m.isdir() and len(parts) == 2:
                    if cur and cur["dir"] != parts[0]:
                        cur = {"dir": parts[0], "desc": None, "files": None}
                    elif cur is None:
                        cur = {"dir": parts[0], "desc": None, "files": None}
                    continue
                if not m.isfile() or len(parts) != 2:
                    continue
                pkgdir, kind = parts
                if cur is None or cur["dir"] != pkgdir:
                    cur = {"dir": pkgdir, "desc": None, "files": None}
                if kind == "desc":
                    cur["desc"] = parse_desc(tf.extractfile(m).read().decode("utf-8", "replace"))
                elif kind == "files":
                    cur["files"] = tf.extractfile(m).read().decode("utf-8", "replace")
                else:
                    continue
                flush(cur)
            flush(cur)
        per_repo[f["name"]] = {"repo": repo, "packages": n_pkg, "paths": n_paths, "sha256": f["sha256"],
                               "bytes": f["bytes"]}

    index = {"schema": "arch-files-index/v1", "source_id": SID, "release": release, "repos": per_repo,
             "packages": packages}
    ip = os.path.join(d, "arch-files-index.json")
    with open(ip, "w", encoding="utf-8") as fh:
        json.dump(index, fh, separators=(",", ":"), ensure_ascii=False)
    isha = sha256_file(ip)
    irel = rel(ip)

    # ---- ownership claims
    n_act = n_prop = 0
    unmatched = collections.Counter()
    for idx, base in exec_rows:
        pk = packages[idx]
        b = next(x for x in pk["bins"] if x["name"] == base)
        rec = anchor(irel, isha, pointer="/packages/%d/bins/%d" % (idx, pk["executables"].index(base)),
                     kind="derived-record", note="%s %s" % (pk["name"], base))
        q = {"family": "arch", "command": base, "package": "package:pacman:%s" % pk["name"],
             "repo": pk["repo"], "version": pk["version"], "files": b["paths"], "source_db": pk["source_db"],
             "index": ".files"}
        val = {"family": "arch", "owner": pk["name"]}
        if base in own:
            n_act += 1
            a.emit(program_subject("arch", base), "owned_by_package", val, "ref", rec, "mapped", 0.8, q)
        elif base in other:
            n_prop += 1
            a.propose(program_subject("arch", base), "owned_by_package", val, "ref", rec, "mapped", 0.3,
                      qualifiers=dict(q, candidate_match=sorted(other[base]), in_snapshot=False,
                                      reason="command of another family; not in the arch snapshot"))
        else:
            unmatched[base] += 1
    up = os.path.join(d, "_unmapped.jsonl")
    with open(up, "w", encoding="utf-8") as fh:
        for base in sorted(unmatched):
            fh.write(json.dumps({"command": base}) + "\n")

    # ---- package-level contents record
    for i, pk in enumerate(packages):
        rec = anchor(irel, isha, pointer="/packages/%d" % i, kind="derived-record", note="packages[%d] %s" % (i, pk["name"]))
        val = {"field": "archive_contents", "family": "arch", "name": pk["name"], "version": pk["version"],
               "desc": pk["desc"], "license": pk["license"], "url": pk["url"], "arch": pk["arch"],
               "repo": pk["repo"], "file_count": pk["file_count"], "top_dirs": pk["top_dirs"],
               "executables_count": pk["executables_count"], "executables": pk["executables"][:EXE_CAP],
               "truncated": len(pk["executables"]) > EXE_CAP, "index": ".files"}
        a.emit("package:pacman:%s" % pk["name"], "has_field", val, "record", rec, "extracted", 0.8,
               {"family": "arch", "manager": "pacman", "name": pk["name"], "repo": pk["repo"],
                "field": "archive_contents", "source": ".files database"})

    extra = {"repos": per_repo, "packages": len(packages), "exec_rows": len(exec_rows),
             "distinct_exec_basenames": len({b for _i, b in exec_rows}),
             "programs_matched": len({b for _i, b in exec_rows if b in own}), "programs_of_family": len(own),
             "program_pairs": n_act, "program_pairs_proposed": n_prop,
             "unmapped_commands": len(unmatched), "unmapped_file": rel(up), "unmapped_examples": sorted(unmatched)[:25],
             "index": {"file": irel, "sha256": isha, "packages": len(packages)},
             "packages_with_executables": sum(1 for p in packages if p["executables"])}
    info = a.finish(extra=extra)
    info["manifest"] = man
    info["extra"] = extra
    return info


def run(release: str = RELEASE) -> dict:
    if load_manifest(SID, release) is None:
        fetch(release)
    return ingest(release)


if __name__ == "__main__":
    import json
    r = run()
    print(json.dumps({k: v for k, v in r.items() if k in ("claims", "added", "duplicates", "by_predicate",
                                                          "by_status", "subjects", "conflicts", "seconds")},
                     indent=1)[:2500])
