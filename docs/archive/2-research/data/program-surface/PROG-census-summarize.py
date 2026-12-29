#!/usr/bin/env python3
"""Build R-PROG-1/R-PROG-2 census summary from the probe artifacts (no hand-typed numbers)."""
import collections
import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))


def kv(path):
    d = {}
    for line in open(path):
        if ":" in line:
            k, v = line.rstrip("\n").split(":", 1)
            d[k] = v
    return d


out = {"host": {"os": "macOS 27.3.1 (26C91), arm64", "date": "2026-12-23"}}

m = json.load(open(os.path.join(HERE, "PROG-r1-macos-surface-probe.json")))
out["macos27"] = {
    "dirs": {d: v.get("counts", {}) for d, v in m["dirs"].items() if v.get("exists")},
    "unique_basenames_std4": m["unique_basenames_std4"],
    "unique_basenames_std5_with_libexec": m["unique_basenames_std5_with_libexec"],
    "overlap_homebrew_std4": m["overlap_homebrew_std4"],
    "unique_homebrew_plus_std4": m["unique_homebrew_plus_std4"],
    "loadavg_at_probe": [round(x, 2) for x in m["host"]["loadavg"]],
    "cryptex_dirs": m["cryptex_and_system"]["cryptex_dir_listing"].split("\n"),
    "dsc_files": len(m["cryptex_and_system"]["dsc_arch"].split("\n")),
    "system_applications": m["cryptex_and_system"]["system_applications_count"],
    "system_applications_utilities": m["cryptex_and_system"]["system_applications_util_count"],
}

p = json.load(open(os.path.join(HERE, "PROG-r2-macos-provenance-probe.json")))
out["macos27_provenance"] = {k: p[k] for k in (
    "surface_count", "arch_dist", "sig_dist", "identifier_unique", "shim_count_identifier_dt_xcode_select",
    "platform_dist", "team_dist", "pkg_dist", "hardlink_inode_groups", "hardlink_largest_group",
    "minos_sample_dist", "loadavg")}
out["macos27_provenance"]["identifier_top"] = p["identifier_top"]
out["macos27_provenance"]["identifier_unique_non_null"] = len({r["identifier"] for r in p["rows"] if r["identifier"]})

for label, f in (("ubuntu2604", "PROG-r1-enumerate-ubuntu2604.jsonl"), ("macos27_enumerated", "PROG-r1-enumerate-macos.jsonl")):
    rs = [json.loads(l) for l in open(os.path.join(HERE, f))]
    out[label + "_enumerated"] = {
        "records": len(rs),
        "distinct_inodes": len({r["inode"] for r in rs}),
        "hardlink_aliases": sum(1 for r in rs if r.get("hardlink_of")),
        "kinds": dict(collections.Counter(r["kind"] for r in rs)),
        "owner_db": dict(collections.Counter(str(r.get("owner_db")) for r in rs)),
        "unowned": sum(1 for r in rs if not r.get("owner")),
        "shebang_interpreters_top": collections.Counter(
            (r["shebang"] or "").split()[0] for r in rs if r["shebang"]).most_common(6),
    }

for label, f in (("ubuntu2604", "PROG-r1-ubuntu2604-probe.txt"), ("alpine324", "PROG-r1-alpine324-probe.txt")):
    d = kv(os.path.join(HERE, f))
    out[label] = {k: d.get(k) for k in (
        "os_release", "uname", "loadavg", "bin_is_symlink", "sbin_is_symlink", "bin_count", "usr_bin_count",
        "sbin_count", "usr_sbin_count", "usr_local_bin_count", "usr_libexec_count", "unique_std4",
        "usr_bin_symlinks", "usr_bin_hardlinked", "bin_scripts_shebang", "bin_elf", "man_files", "man_gz",
        "man1", "man8", "usr_share_doc_files", "usr_share_info_files", "bash_completion",
        "dpkg_installed", "has_man")}

json.dump(out, open(os.path.join(HERE, "R-PROG-1-census-summary.json"), "w"), indent=1)
print(json.dumps({k: v for k, v in out.items() if k not in ("macos27",)}, indent=1)[:1500])
