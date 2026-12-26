#!/usr/bin/env python3
"""harvest/vm/vmreport.py — assemble the pipeline JSON reports (protocol 32 §4).

usage:
  vmreport.py provision <family> <prov-out-dir>
  vmreport.py capture   <family> <snapshot-dir>
  vmreport.py trim      <family> <before.json>

Writes data/vm/<stage>-<family>.json and merges the same record into
docs/2-research/data/program-surface/VM-<stage>.json (the committed research data).
"""
from __future__ import annotations

import datetime as dt
import glob
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
PINS = os.path.join(HERE, "pins.json")
DATA_VM = os.path.join(REPO, "data", "vm")
REPORT_DIR = os.path.join(REPO, "docs", "2-research", "data", "program-surface")


def now():
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def read(p, default=""):
    try:
        return open(p, encoding="utf-8", errors="replace").read()
    except OSError:
        return default


def tsv(p, n=None):
    rows = []
    for line in read(p).splitlines():
        parts = line.split("\t")
        rows.append(parts[:n] if n else parts)
    return rows


def parse_os_release(txt):
    d = {}
    for line in txt.splitlines():
        if "=" in line and not line.startswith("#"):
            k, v = line.split("=", 1)
            d[k.strip()] = v.strip().strip('"')
    return d


def merge_report(stage, family, entry):
    os.makedirs(DATA_VM, exist_ok=True)
    p = os.path.join(DATA_VM, "%s-%s.json" % (stage, family))
    with open(p, "w") as f:
        json.dump(entry, f, indent=1, sort_keys=True)
        f.write("\n")
    os.makedirs(REPORT_DIR, exist_ok=True)
    rp = os.path.join(REPORT_DIR, "VM-%s.json" % stage)
    d = json.load(open(rp)) if os.path.isfile(rp) else {"protocol": "32", "round": "2-R52", "families": {}}
    d["updated_at"] = now()
    d["families"][family] = entry
    with open(rp, "w") as f:
        json.dump(d, f, indent=1, sort_keys=True)
        f.write("\n")
    return p


# --------------------------------------------------------------------------- provision
def cmd_provision(family, out):
    pins = json.load(open(PINS))["pins"][family]
    meta = os.path.join(out, "meta")
    osr = parse_os_release(read(os.path.join(meta, "os-release")))
    versions = {r[0]: r[1] for r in tsv(os.path.join(meta, "versions.tsv"), 2) if len(r) == 2}
    rcs = {}
    for r in tsv(os.path.join(meta, "apt_rc.tsv")):
        if len(r) >= 2:
            try:
                rcs[int(r[0])] = int(r[1].split("=")[1])
            except Exception:
                pass
    cmds = []
    for r in tsv(os.path.join(meta, "apt_commands.tsv")):
        if len(r) >= 2:
            n = int(r[0])
            cmds.append({"n": n, "command": r[1], "rc": rcs.get(n)})
    def docs_of(p):
        d = {r[0]: int(r[1]) for r in tsv(p, 2) if len(r) == 2 and r[1].isdigit()}
        return d
    before = docs_of(os.path.join(meta, "docs_before.tsv"))
    after = docs_of(os.path.join(meta, "docs_after.tsv"))
    pkg_before = len(tsv(os.path.join(meta, "packages_before.tsv")))
    pkg_after = len(tsv(os.path.join(meta, "packages.tsv")))
    apt_log = read(os.path.join(out, "apt.log"))
    # first apt "Get:" size hint + failures from the log
    fails = re.findall(r"^E: .*$", apt_log, re.M)
    entry = {
        "protocol": "32 §4 (provision)", "round": "2-R52", "family": family,
        "vm": "codex-" + family, "owner": pins.get("owner"),
        "pin": {k: pins.get(k) for k in ("image_url", "sha256", "release", "release_date", "template")},
        "os_release": osr,
        "kernel": read(os.path.join(meta, "uname.txt")).strip(),
        "started": read(os.path.join(meta, "provision_started")).strip(),
        "finished": read(os.path.join(meta, "provision_finished")).strip(),
        "apt_commands": cmds,
        "apt_errors": fails[:20],
        "docs_suppression_file_removed": pins.get("docs_suppression_file"),
        "base_packages": len(tsv(os.path.join(meta, "base_packages.txt"), 1)),
        "packages_before": pkg_before, "packages_after": pkg_after,
        "packages_added": pkg_after - pkg_before,
        "frame_packages": pins.get("frame_packages"), "doc_packages": pins.get("doc_packages"),
        "versions": versions,
        "expected_doc_versions": pins.get("doc_package_versions_expected", {}),
        "apt_cache_pkgnames": int((read(os.path.join(meta, "apt_pkgnames_count.txt")).strip() or "0")),
        "docs_pages_before": int((read(os.path.join(meta, "docs_before_total.txt")).strip() or "0")),
        "docs_pages_after": int((read(os.path.join(meta, "docs_after_total.txt")).strip() or "0")),
        "docs_sections_before": before, "docs_sections_after": after,
        "programs_before": len(tsv(os.path.join(out, "programs_before.tsv"))),
        "programs_after": len(tsv(os.path.join(out, "programs_after.tsv"))),
        "apt_log_bytes": len(apt_log),
        "frame_alignment": {side: json.load(open(os.path.join(os.path.dirname(out.rstrip("/")), "align-%s.json" % side)))
                            for side in ("before", "after")
                            if os.path.isfile(os.path.join(os.path.dirname(out.rstrip("/")), "align-%s.json" % side))},
        "recorded_at": now(),
    }
    p = merge_report("provision", family, entry)
    print("provision: %s %s  pkgs %d -> %d (+%d)  docs pages %d -> %d  apt pkgnames %d  errors %d" % (
        family, osr.get("PRETTY_NAME"), pkg_before, pkg_after, pkg_after - pkg_before,
        entry["docs_pages_before"], entry["docs_pages_after"], entry["apt_cache_pkgnames"], len(fails)))
    print("  apt commands:", "; ".join("%s (rc=%s)" % (c["command"][:60], c["rc"]) for c in cmds))
    print("  doc versions:", {k: versions.get(k) for k in (pins.get("doc_packages") or [])})
    print("->", os.path.relpath(p, REPO))


def tsvkv(p):
    d = {}
    for line in read(p).splitlines():
        parts = line.split("\t")
        if len(parts) >= 2:
            d[parts[0]] = parts[1]
    return d


def dir_stats(root):
    n = b = 0
    for dp, _dn, fn in os.walk(root):
        for f in fn:
            fp = os.path.join(dp, f)
            if os.path.isfile(fp) and not os.path.islink(fp):
                n += 1
                b += os.path.getsize(fp)
    return {"files": n, "bytes": b}


def count_lines(p):
    return len([l for l in read(p).splitlines() if l.strip()])


# --------------------------------------------------------------------------- finalize (metadata)
def cmd_finalize(family, snap):
    snap = os.path.abspath(snap.rstrip("/"))
    pins = json.load(open(PINS))["pins"].get(family, {})
    sj = os.path.join(snap, "_snapshot.json")
    d = json.load(open(sj)) if os.path.isfile(sj) else {}
    prov = {}
    pp = os.path.join(DATA_VM, "provision-%s.json" % family)
    if os.path.isfile(pp):
        prov = json.load(open(pp))
    sname = os.path.basename(snap)
    m = re.search(r"(\d{4}-\d{2}-\d{2})$", sname)
    capture_date = m.group(1) if m else None

    # docs sections of the VM corpus (os/man)
    manroot = os.path.join(snap, "os", "man")
    secs = {}
    if os.path.isdir(manroot):
        for sec in sorted(os.listdir(manroot)):
            p = os.path.join(manroot, sec)
            if os.path.isdir(p) and re.match(r"^man(\d\w*|n)$", sec):
                secs[sec] = len([f for f in os.listdir(p) if os.path.isfile(os.path.join(p, f))])

    # os layer: services + etc + system
    sv = {}
    svp = os.path.join(snap, "os", "services", "_snapshot.json")
    if os.path.isfile(svp):
        s = json.load(open(svp))
        s["snapshot"] = sname
        s["source"] = "vm"
        json.dump(s, open(svp, "w"), indent=1, sort_keys=True)
        sv = {"services": s.get("services"), "tools": {k: v for k, v in (s.get("tools") or {}).items() if v == "present"},
              "etc": s.get("etc"), "unit_dirs": len(s.get("unit_dirs") or []),
              "units_extract": s.get("units_extract")}
    etc = dir_stats(os.path.join(snap, "os", "etc"))
    sysdir = os.path.join(snap, "os", "system")
    sysfacts = tsvkv(os.path.join(sysdir, "meta", "vm-facts.tsv"))     # init, systemd state, counts
    sysfacts.update(tsvkv(os.path.join(sysdir, "system-facts.tsv")))  # whole-system landscape facts
    if sysfacts:
        json.dump(sysfacts, open(os.path.join(sysdir, "system-facts.json"), "w"), indent=1, sort_keys=True)
    areas = {}
    for a in ("state", "kernel", "devices", "network", "logging", "pam", "time", "packages", "etc-extra"):
        p = os.path.join(sysdir, a)
        if os.path.isdir(p):
            st = dir_stats(p)
            st["entries"] = len(os.listdir(p))
            areas[a] = st

    fa = {}
    for side in ("before", "after"):
        fp = os.path.join(DATA_VM, "prov", family, "align-%s.json" % side)
        if os.path.isfile(fp):
            fa[side] = json.load(open(fp))
    alignment = {"as_shipped_cloud": {
        "packages_installed": prov.get("packages_before"),
        "docs_pages": prov.get("docs_pages_before"),
        "docs_sections": prov.get("docs_sections_before"),
        "note": "the cloud image's own package set + documentation before any frame/doc install"},
        "frame_target": pins.get("container_snapshot"),
        "frame_packages": pins.get("frame_packages"),
        "doc_packages": pins.get("doc_packages"),
        "delta_before_alignment": fa.get("before"),
        "delta_after_alignment": fa.get("after"),
    }

    d.update({
        "source": "vm",
        "snapshot": sname,
        "capture_date": capture_date,
        "vm": {"name": "codex-" + family, "vmType": "vz", "arch": pins.get("arch"),
               "instance_dir": "~/.lima/codex-" + family},
        "pin": {k: pins.get(k) for k in ("image_url", "sha256", "release", "release_date", "template",
                                         "pinned_at", "expected_version_id", "digest_source", "local_path")},
        "capture": {"init": sysfacts.get("init"), "systemd_state": sysfacts.get("systemd_state"),
                    "kernel": sysfacts.get("kernel"), "cmdline": sysfacts.get("cmdline"),
                    "started": d.get("harvest_started"), "finished": d.get("harvest_finished")},
        "docs_completed": {"pages": sum(secs.values()), "sections": secs, "level": "all pages in os/man"},
        "provision": {k: prov.get(k) for k in ("apt_commands", "packages_before", "packages_after",
                                               "versions", "apt_cache_pkgnames", "docs_pages_before",
                                               "docs_pages_after", "docs_sections_before",
                                               "docs_sections_after", "base_packages", "started", "finished")},
        "frame_alignment": alignment,
        "os_layer": {"services": sv, "etc": etc, "system_areas": areas, "system_facts": sysfacts},
    })
    with open(sj, "w") as f:
        json.dump(d, f, indent=1)
        f.write("\n")
    print("finalize: %s source=vm capture_date=%s programs=%s docs_pages=%s services=%s etc_files=%s system_areas=%s"
          % (sname, capture_date, d.get("programs_total"), sum(secs.values()),
             (sv.get("services") or {}).get("total") if isinstance(sv.get("services"), dict) else sv.get("services"),
             etc["files"], len(areas)))

    # update the local snapshot index (data/programs/_index.json) — the VM snapshot is a new entry
    idxp = os.path.join(REPO, "data", "programs", "_index.json")
    idx = json.load(open(idxp)) if os.path.isfile(idxp) else {"generated": None, "snapshots": [], "totals": {}}
    idx["snapshots"] = [s for s in idx.get("snapshots", []) if s.get("snapshot") != sname]
    idx["snapshots"].append({
        "snapshot": sname, "family": d.get("family"), "source": "vm",
        "programs_total": d.get("programs_total"), "programs_added_for_docs": d.get("programs_added_for_docs"),
        "with_man": d.get("with_man"), "with_help_capture": d.get("with_help_capture"),
        "man_files_attached": d.get("man_files"), "os_release": (d.get("os_release") or {}).get("PRETTY_NAME"),
        "bytes": dir_stats(snap)["bytes"], "indexed_at": now()[:10],
        "image": ["source: vm (Lima %s, %s)" % ("vz", pins.get("arch")),
                  "image: %s" % pins.get("image_url"), "sha256: %s" % pins.get("sha256"),
                  "release: %s (%s)" % (pins.get("release"), pins.get("release_date")),
                  "pin: harvest/vm/pins.json"],
    })
    idx["snapshots"].sort(key=lambda s: s.get("snapshot", ""))
    idx["generated"] = now()[:10]
    with open(idxp, "w") as f:
        json.dump(idx, f, indent=1)
        f.write("\n")


# --------------------------------------------------------------------------- manifest
def cmd_manifest(family, snap):
    snap = os.path.abspath(snap.rstrip("/"))
    files = {}
    total = 0
    import hashlib
    for dp, dn, fn in os.walk(snap):
        rel_dir = os.path.relpath(dp, snap)
        if rel_dir == "raw" or rel_dir.startswith("raw" + os.sep):
            dn[:] = []
            continue
        dn.sort()
        for f in sorted(fn):
            fp = os.path.join(dp, f)
            rel = os.path.relpath(fp, snap)
            if rel == "manifest.json" or os.path.islink(fp) or not os.path.isfile(fp):
                continue
            h = hashlib.sha256()
            with open(fp, "rb") as fh:
                for b in iter(lambda: fh.read(1 << 20), b""):
                    h.update(b)
            sz = os.path.getsize(fp)
            files[rel] = [sz, h.hexdigest()]
            total += sz
    man = {"snapshot": os.path.basename(snap), "generated_at": now(), "algorithm": "sha256",
           "root": "snapshot dir, excluding raw/ (inputs) and manifest.json itself",
           "files_count": len(files), "bytes_total": total, "files": files}
    with open(os.path.join(snap, "manifest.json"), "w") as f:
        json.dump(man, f, separators=(",", ":"), sort_keys=True)
        f.write("\n")
    print("manifest: %d files, %.1f MiB hashed" % (len(files), total / 1048576.0))


# --------------------------------------------------------------------------- capture report
def cmd_capture(family, snap):
    snap = os.path.abspath(snap.rstrip("/"))
    pins = json.load(open(PINS))["pins"].get(family, {})
    d = json.load(open(os.path.join(snap, "_snapshot.json")))
    rawm = os.path.join(snap, "raw", "meta")
    sub = {}
    sp = os.path.join(snap, "subcommands", "probe_stats.json")
    if os.path.isfile(sp):
        sub = json.load(open(sp))
    sv = d.get("os_layer", {}).get("services", {})
    sysfacts = d.get("os_layer", {}).get("system_facts", {})
    manroot = os.path.join(snap, "os", "man")
    secs = {}
    if os.path.isdir(manroot):
        for sec in sorted(os.listdir(manroot)):
            p = os.path.join(manroot, sec)
            if os.path.isdir(p) and re.match(r"^man(\d\w*|n)$", sec):
                secs[sec] = len([f for f in os.listdir(p) if os.path.isfile(os.path.join(p, f))])
    forms = len([l for l in read(os.path.join(rawm, "forms.txt")).splitlines() if l])
    entry = {
        "protocol": "32 §4 (capture)", "round": "2-R52", "family": family,
        "vm": "codex-" + family, "snapshot": os.path.basename(snap), "source": "vm",
        "capture_date": d.get("capture_date"),
        "pin": {k: pins.get(k) for k in ("image_url", "sha256", "release", "release_date", "template")},
        "started": read(os.path.join(rawm, "started")).strip(),
        "finished": read(os.path.join(rawm, "vm_capture_finished")).strip(),
        "programs": {"total": d.get("programs_total"), "unique_names": d.get("programs_unique_names"),
                     "added_for_docs": d.get("programs_added_for_docs"),
                     "system_internal": d.get("programs_system_internal"),
                     "with_man": d.get("with_man"), "with_help_capture": d.get("with_help_capture"),
                     "help_forms": forms, "owner_db": pins.get("owner") or "dpkg"},
        "docs": {"os_man_pages": sum(secs.values()), "sections": secs,
                 "info": dir_stats(os.path.join(snap, "os", "info"))["files"],
                 "doc_files": dir_stats(os.path.join(snap, "os", "docs"))["files"],
                 "completions_attached": sum(len((json.loads(l).get("docs") or {}).get("completions") or [])
                                             for l in open(os.path.join(snap, "programs.jsonl"), encoding="utf-8") if l.strip()),
                 "parse_ready": True},
        "subcommands": sub,
        "services": {"recorded": (sv.get("services") or {}).get("total") if isinstance(sv.get("services"), dict) else None,
                     "by_manager": (sv.get("services") or {}).get("by_manager") if isinstance(sv.get("services"), dict) else None,
                     "units_extract": sv.get("units_extract"), "etc": sv.get("etc")},
        "system": {"init": sysfacts.get("init"), "systemd_state": sysfacts.get("systemd_state"),
                   "kernel": sysfacts.get("kernel"), "cmdline": sysfacts.get("cmdline"),
                   "modules_loaded": sysfacts.get("modules_loaded"),
                   "modprobe_files": sysfacts.get("modprobe_files"),
                   "udev_rule_files": sysfacts.get("udev_rule_files"),
                   "sysctl_keys": sysfacts.get("sysctl_keys"),
                   "sys_class_count": sysfacts.get("sys_class_count"),
                   "pam_profiles": sysfacts.get("pam_profiles"), "pam_modules": sysfacts.get("pam_modules"),
                   "timezone": sysfacts.get("timezone"), "locale": sysfacts.get("locale"),
                   "locales_available": sysfacts.get("locales_available"),
                   "net_interfaces": sysfacts.get("net_interfaces"),
                   "etc_extra_entries": sysfacts.get("etc_extra_entries"),
                   "areas": d.get("os_layer", {}).get("system_areas")},
        "packages": {"installed": sysfacts.get("installed_packages"), "apt_manual": sysfacts.get("apt_manual"),
                     "apt_pkgnames": sysfacts.get("apt_pkgnames"),
                     "repo_pkg_names": sysfacts.get("repo_pkg_names")},
        "raw_bytes": dir_stats(os.path.join(snap, "raw"))["bytes"],
        "curated_bytes": dir_stats(snap)["bytes"],
        "recorded_at": now(),
    }
    p = merge_report("capture", family, entry)
    print("capture: %s programs=%s docs_pages=%s services=%s init=%s kernel=%s raw=%.0f MiB curated=%.0f MiB"
          % (entry["snapshot"], entry["programs"]["total"], entry["docs"]["os_man_pages"],
             entry["services"]["recorded"], entry["system"]["init"], entry["system"]["kernel"],
             entry["raw_bytes"] / 1048576.0, entry["curated_bytes"] / 1048576.0))
    print("->", os.path.relpath(p, REPO))


def main():
    cmd = sys.argv[1]
    if cmd == "provision":
        cmd_provision(sys.argv[2], sys.argv[3])
    elif cmd == "finalize":
        cmd_finalize(sys.argv[2], sys.argv[3])
    elif cmd == "manifest":
        cmd_manifest(sys.argv[2], sys.argv[3])
    elif cmd == "capture":
        cmd_capture(sys.argv[2], sys.argv[3])
    else:
        raise SystemExit("unknown stage " + cmd)


if __name__ == "__main__":
    main()
