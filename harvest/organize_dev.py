#!/usr/bin/env python3
"""Development-landscape organize step (2-R48): annotate a harvested snapshot with its dev frame.

usage: organize_dev.py <snapshot-dir> [--image TAG]

Runs AFTER harvest/organize.py.  It does not move any file; it records the frame and fixes the
two baseline-derived flags that mean something else in a development snapshot:

  added_for_docs   in the baseline = "not present before the doc packages were installed".
                   Here the frame ITSELF is installed by prep, so every frame package would be
                   flagged.  In a development snapshot added_for_docs means: the program is owned
                   by one of the documentation packages (man-db, manpages(-dev), info, groff,
                   bash-completion, ...), i.e. it is doc tooling / doc carrier, not the dev frame.
  frame_installed  new flag: the program was installed by the dev frame (not in the image's
                   pre-prep census, not doc tooling).

_snapshot.json gains:  frame {family, image, matched_with[], docs_packages[], notes, commands},
                       dev_packages {pkg: version}, docs_by_section {as_shipped, after},
                       docs_files {as_shipped, after}, frame_installed, doc_tooling.
_image.txt is written from raw/meta/image.txt + the host's docker image inspect.
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def read_kv(path):
    out = {}
    if not os.path.exists(path):
        return out
    for line in open(path, encoding="utf-8", errors="replace"):
        if "=" in line:
            k, v = line.rstrip("\n").split("=", 1)
            out[k.strip()] = v.strip()
    return out


def main():
    snap = sys.argv[1].rstrip("/")
    image = None
    if "--image" in sys.argv:
        image = sys.argv[sys.argv.index("--image") + 1]
    raw = os.path.join(snap, "raw")
    meta = os.path.join(raw, "meta")
    frame = read_kv(os.path.join(meta, "dev_frame.txt"))
    image = image or frame.get("image") or "unknown"
    docs_pkgs = [p for p in re.split(r"[\s,]+", (frame.get("docs_packages") or "")) if p]
    frame_pkgs = [p for p in re.split(r"[\s,]+", (frame.get("matched_with") or "")) if p]

    dev_packages = {}
    p = os.path.join(meta, "dev_packages.tsv")
    if os.path.exists(p):
        for line in open(p, encoding="utf-8", errors="replace"):
            parts = line.rstrip("\n").split("\t")
            if len(parts) == 2:
                dev_packages[parts[0]] = parts[1]

    # pre-prep census names (the image's own program set)
    before_names = set()
    bp = os.path.join(raw, "programs_before.tsv")
    if os.path.exists(bp):
        for line in open(bp, encoding="utf-8", errors="replace"):
            parts = line.rstrip("\n").split("\t")
            if len(parts) >= 2:
                before_names.add(parts[1])

    # docs by section: as shipped (pre-prep counts written by prep) vs now (os/man)
    as_shipped = {}
    dbt = os.path.join(meta, "docs_before.tsv")
    if os.path.exists(dbt):
        for line in open(dbt, encoding="utf-8", errors="replace"):
            parts = line.rstrip("\n").split("\t")
            if len(parts) == 2:
                as_shipped[parts[0]] = int(parts[1])
    after = {}
    manroot = os.path.join(snap, "os", "man")
    if os.path.isdir(manroot):
        for d in sorted(os.listdir(manroot)):
            dd = os.path.join(manroot, d)
            if os.path.isdir(dd):
                after[d] = sum(1 for f in os.listdir(dd) if os.path.isfile(os.path.join(dd, f)))

    # programs.jsonl + per-program meta.json flags
    pj = os.path.join(snap, "programs.jsonl")
    recs = []
    n_doc_tooling = n_frame = 0
    if os.path.exists(pj):
        for line in open(pj, encoding="utf-8"):
            if not line.strip():
                continue
            r = json.loads(line)
            owner = (r.get("owner") or "").strip()
            pkg = owner.split()[0] if owner else ""
            is_doc = pkg in docs_pkgs
            installed = (r["name"] not in before_names) and not is_doc
            r["added_for_docs"] = bool(is_doc)
            r["frame_installed"] = bool(installed)
            n_doc_tooling += 1 if is_doc else 0
            n_frame += 1 if installed else 0
            recs.append(r)
            mj = os.path.join(snap, "programs", r["name"], "meta.json")
            if os.path.exists(mj):
                m = json.load(open(mj, encoding="utf-8"))
                m["added_for_docs"] = bool(is_doc)
                m["frame_installed"] = bool(installed)
                json.dump(m, open(mj, "w", encoding="utf-8"), indent=1)
        with open(pj, "w", encoding="utf-8") as f:
            for r in recs:
                f.write(json.dumps(r, ensure_ascii=False) + "\n")

    sj = os.path.join(snap, "_snapshot.json")
    snapj = json.load(open(sj, encoding="utf-8")) if os.path.exists(sj) else {}
    snapj["frame"] = {
        "kind": "development",
        "family": frame.get("family", snap.split("-arm64-")[0].split("-")[0]),
        "image": image,
        "matched_with": frame_pkgs,
        "docs_packages": docs_pkgs,
        "notes": frame.get("notes", ""),
        "owner_db": None,
    }
    # the owner DB (dpkg/rpm/pacman/emerge/nix) of the frame
    pm = os.path.join(meta, "pkgmgr")
    if os.path.exists(pm):
        snapj["frame"]["pkgmgr"] = open(pm, encoding="utf-8", errors="replace").read().strip()[:200]
    snapj["dev_packages"] = dev_packages
    snapj["frame_installed"] = n_frame
    snapj["doc_tooling"] = n_doc_tooling
    snapj["docs_by_section"] = {"as_shipped": as_shipped, "after": after}
    snapj["docs_files"] = {
        "as_shipped": int((open(os.path.join(meta, "docs_before_total.txt")).read().strip()
                           if os.path.exists(os.path.join(meta, "docs_before_total.txt")) else 0) or 0),
        "after": sum(after.values()),
    }
    # 2-R61a VM snapshots: docs_before_total.txt is the VM's `find /usr/share/man -type f` count
    # (includes locale sub-trees) while `after` counts section dirs only — compare like with like:
    # as_shipped = the sum of the docs_before.tsv section counts; keep the raw find count aside.
    if frame.get("source") == "vm":
        snapj["docs_files"]["as_shipped_all_man_files"] = snapj["docs_files"]["as_shipped"]
        snapj["docs_files"]["as_shipped"] = sum(as_shipped.values())
    snapj["programs_added_for_docs"] = n_doc_tooling
    snapj["development"] = True

    # 2-R61a: VM-sourced dev snapshot (raw/meta/dev_frame.txt carries source=vm / vm= / canonical=)
    is_vm = frame.get("source") == "vm"
    if is_vm:
        pin = {}
        pp = os.path.join(HERE, "vm", "pins.json")
        canon = frame.get("canonical") or snap.split("-arm64-")[0]
        if os.path.exists(pp):
            try:
                pin = json.load(open(pp, encoding="utf-8"))["pins"].get(canon, {})
            except Exception:
                pin = {}
        vname = frame.get("vm") or ("codex-" + canon)
        mdate = re.search(r"-arm64-(\d{4}-\d{2}-\d{2})$", os.path.basename(snap))
        snapj["source"] = "vm"
        snapj["snapshot"] = os.path.basename(snap)
        snapj["capture_date"] = mdate.group(1) if mdate else None
        snapj["round"] = frame.get("round", "2-R61a")
        snapj["vm"] = {"name": vname, "vmType": "vz", "arch": pin.get("arch") or "aarch64",
                       "instance_dir": "~/.lima/" + vname}
        snapj["pin"] = {k: pin.get(k) for k in ("image_url", "sha256", "release", "release_date",
                                                "template", "pinned_at", "expected_version_id",
                                                "digest_source", "local_path")}
        snapj["added_packages"] = {}
        ap = os.path.join(meta, "added_packages.tsv")
        if os.path.exists(ap):
            for line in open(ap, encoding="utf-8", errors="replace"):
                parts = line.rstrip("\n").split("\t")
                if len(parts) >= 2 and parts[0]:
                    snapj["added_packages"][parts[0]] = parts[1]
        snapj["added_packages_count"] = len(snapj["added_packages"])
        snapj["dev_frame_ref"] = frame.get("prep_ref") or "harvest/vm/devframes.json"
        snapj["frame"]["source"] = "vm"
        snapj["frame"]["vm"] = vname
        snapj["frame"]["container_image_label"] = image
    json.dump(snapj, open(sj, "w", encoding="utf-8"), indent=1)

    # _image.txt
    lines = [f"image: {image}"]
    if is_vm:
        lines = ["source: vm (Lima vz, aarch64)",
                 f"vm: {frame.get('vm', '')}",
                 f"image: {pin.get('image_url', image)}",
                 f"sha256: {pin.get('sha256', '')}",
                 f"release: {pin.get('release')} ({pin.get('release_date')})",
                 f"pin: harvest/vm/pins.json",
                 "platform: linux/arm64 (native vfkit/vz on an arm64 host; no emulation)"]
    else:
        try:
            iid = subprocess.run(["docker", "image", "inspect", image, "--format", "{{.Id}}"],
                                 capture_output=True, text=True, timeout=60).stdout.strip()
            rep = subprocess.run(["docker", "image", "inspect", image, "--format", "{{.RepoDigests}}"],
                                 capture_output=True, text=True, timeout=60).stdout.strip()
            if iid:
                lines.append(f"image id: {iid}")
            if rep and rep != "[]":
                lines.append("repo digest: " + rep.strip('[]"'))
        except Exception:
            pass
        lines.append(f"platform: linux/arm64 (host and container are both arm64; no emulation)")
    lines.append(f"owner db: {frame.get('owner_db', '')}")
    lines.append(f"snapshot: {snap}")
    lines.append("")
    rd = "2-R61a" if is_vm else "2-R48"
    lines.append(f"frame (development, {rd}): {frame.get('matched_with', '')}")
    lines.append(f"doc packages: {frame.get('docs_packages', '')}")
    lines.append(f"notes: {frame.get('notes', '')}")
    lines.append(f"prep: {frame.get('prep_ref') or 'harvest/prep-dev-' + frame.get('family', '') + '.sh'}")
    if is_vm and snapj.get("added_packages"):
        lines.append("")
        lines.append("packages added by the dev frame:")
        for k, v in snapj["added_packages"].items():
            lines.append(f"  {k} {v}")
    lines.append("")
    lines.append("dev packages (resolved):")
    for k, v in dev_packages.items():
        lines.append(f"  {k} {v}")
    open(os.path.join(snap, "_image.txt"), "w", encoding="utf-8").write("\n".join(lines) + "\n")
    print(json.dumps({"snapshot": snap, "programs": len(recs), "frame_installed": n_frame,
                      "doc_tooling": n_doc_tooling, "docs": snapj["docs_files"]}, indent=1))


if __name__ == "__main__":
    main()
