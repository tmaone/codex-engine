#!/usr/bin/env python3
"""harvest/vm/verify_dev.py — 2-R61a verification of a VM-sourced DEV snapshot against the
2-R48 container dev snapshot (the dev-landscape analogue of verify_vm.py).

usage: verify_dev.py <canonical> [<vm-snapshot-dir>] [<container-snapshot-dir>]

Checks (blocking unless noted):
  1 non_empty          source=vm, development=true, frame.kind=development, programs>0, docs>0
  2 superset_programs  VM dev program names ⊇ container dev program names (lost recorded;
                       documented removals in harvest/vm/removals.json are reported separately)
  3 superset_docs      VM dev man pages ⊇ container dev man pages, by (section dir, page key)
  4 frame_aligned      frame.matched_with + frame.docs_packages equal the 2-R48 container frame;
                       dev_packages presence compared (version drift recorded, absent/missing flagged)
  5 as_shipped_added   dev frame record present: added_packages, docs_by_section/diff, frame_installed
  6 structural         programs.jsonl ↔ programs/ dirs, meta drift, man files non-empty,
                       help forms on disk, subcommands/ present (recorded)
  7 help_completions   help captures + completions counts vs container (recorded, non-blocking)
Writes data/vm/verify-dev-<canonical>.json and merges into
docs/2-research/data/program-surface/DEV-verify-2R61a.json. Exit 0 only if blocking checks pass.
"""
from __future__ import annotations

import glob
import json
import os
import re
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
VM = os.path.join(REPO, "data", "vm")
DEV = os.path.join(REPO, "data", "development")
ROUND = os.environ.get("ROUND", "2-R61a")
REPORT = os.path.join(REPO, "docs", "2-research", "data", "program-surface",
                      "DEV-verify-%s.json" % ROUND.replace("-", ""))
FRAMES = os.path.join(HERE, "devframes.json")
SEC_RE = re.compile(r"^man(\d\w*|n)$")


def read_jsonl(p):
    out = []
    if not os.path.exists(p):
        return out
    for line in open(p, encoding="utf-8", errors="replace"):
        if line.strip():
            try:
                out.append(json.loads(line))
            except Exception:
                pass
    return out


def page_key(f):
    for ext in (".gz", ".bz2", ".xz", ".zst", ".lzma"):
        if f.endswith(ext):
            return f[:-len(ext)]
    return f


def pages_of(snap):
    root = os.path.join(snap, "os", "man")
    out = {}
    if not os.path.isdir(root):
        return out
    for sec in sorted(os.listdir(root)):
        d = os.path.join(root, sec)
        if not os.path.isdir(d) or not SEC_RE.match(sec):
            continue
        for f in sorted(os.listdir(d)):
            p = os.path.join(d, f)
            if os.path.isfile(p) and not f.startswith("._") and f != ".DS_Store":
                out.setdefault((sec, page_key(f)), p)
    return out


def section_counts(snap):
    root = os.path.join(snap, "os", "man")
    out = {}
    if not os.path.isdir(root):
        return out
    for sec in sorted(os.listdir(root)):
        d = os.path.join(root, sec)
        if os.path.isdir(d) and SEC_RE.match(sec):
            out[sec] = sum(1 for f in os.listdir(d)
                           if os.path.isfile(os.path.join(d, f)) and not f.startswith("._"))
    return out


def main():
    fam = sys.argv[1]
    snap = os.path.abspath((sys.argv[2] if len(sys.argv) > 2 else
                            os.path.join(DEV, fam + "-arm64-2026-12-26")).rstrip("/"))
    cdir = os.path.abspath((sys.argv[3] if len(sys.argv) > 3 else
                            os.path.join(DEV, fam + "-arm64-2026-12-25")).rstrip("/"))
    entry = json.load(open(os.path.join(snap, "_snapshot.json")))
    devframe0 = json.load(open(FRAMES))["families"].get(fam, {})
    baseline_mode = False
    base_snap = None
    if not os.path.isdir(cdir):
        # 2-R61c: a family that NEVER had a container dev snapshot (alpine-3.24: 2-R48 §8, a
        # container-extension target) is verified against its own devframes.json definition and
        # the VM BASELINE snapshot (dev frame must be a superset of the baseline VM), recorded as
        # comparison: vm-baseline.  For every other family the container dev snapshot is the
        # comparison target and verify MUST run before it is retired (2-R61a order).
        if devframe0.get("container_snapshot") is None:
            cand = sorted(glob.glob(os.path.join(REPO, "data", "programs", fam + "-arm64-*")))
            if not cand:
                print("verify-dev %s: no container dev snapshot and no VM baseline snapshot for %s"
                      % (fam, fam))
                sys.exit(2)
            base_snap = cand[-1]
            baseline_mode = True
            cdir = base_snap  # the superset checks compare against the VM baseline snapshot
            print("verify-dev %s: no container dev snapshot (frame has none) — comparing against the "
                  "VM baseline snapshot %s" % (fam, os.path.basename(base_snap)))
        else:
            # the comparison target is the 2-R48 container dev snapshot: verify MUST run before it is
            # retired (2-R61a order: verify -> trashed the container snapshot).  Refuse rather than
            # overwrite a good record with a frame_aligned failure.
            print("verify-dev %s: cannot compare — container dev snapshot %s is absent "
                  "(retired?); run verify before retiring it" % (fam, cdir))
            sys.exit(2)
    if baseline_mode:
        centry = json.load(open(os.path.join(base_snap, "_snapshot.json")))
    else:
        centry = json.load(open(os.path.join(cdir, "_snapshot.json")))
    devframe = devframe0
    checks, tables = [], {}

    def add(cid, ok, detail, blocking=True, **extra):
        c = {"id": cid, "ok": bool(ok), "blocking": blocking, "detail": detail}
        c.update(extra)
        checks.append(c)
        print("%-22s %s  %s" % (cid, "PASS" if ok else ("FAIL" if blocking else "INFO"), detail))
        return c

    # 1 non_empty
    add("non_empty",
        entry.get("source") == "vm" and entry.get("development") is True
        and (entry.get("frame") or {}).get("kind") == "development"
        and (entry.get("programs_total") or 0) > 0 and len(pages_of(snap)) > 0,
        "source=%s development=%s programs=%s docs_pages=%s frame.kind=%s"
        % (entry.get("source"), entry.get("development"), entry.get("programs_total"),
           len(pages_of(snap)), (entry.get("frame") or {}).get("kind")),
        programs=entry.get("programs_total"), docs_pages=len(pages_of(snap)))

    # 2 superset programs
    v_recs = read_jsonl(os.path.join(snap, "programs.jsonl"))
    c_recs = read_jsonl(os.path.join(cdir, "programs.jsonl"))
    v_names = {r["name"] for r in v_recs}
    c_names = {r["name"] for r in c_recs}
    lost_all = sorted(c_names - v_names)
    added = sorted(v_names - c_names)
    # documented removals (container image-build artifacts, harvest/vm/removals.json); kind=doc entries
    # are documented absent man pages (case-collision aliases, package-version skew).
    # removals.json keys some families by their legacy id (arch -> "archlinux", nixos-26.11 -> "nixos")
    rem = {}
    rp = os.path.join(HERE, "removals.json")
    _remfams = {}
    if os.path.isfile(rp):
        _remfams = json.load(open(rp)).get("families", {})
    for _k in (fam, {"arch": "archlinux", "nixos-26.11": "nixos"}.get(fam), fam.split("-")[0]):
        for r in (_remfams.get(_k) or []):
            if r.get("kind") != "doc":
                rem.setdefault(r["name"], r)
    documented = [{"name": n, "reason": rem[n].get("reason")} for n in lost_all if n in rem]
    lost = [n for n in lost_all if n not in rem]
    add("superset_programs", not lost,
        "VM dev %d vs %s %d names: lost %d (documented removals %d), new %d"
        % (len(v_names), "VM baseline" if baseline_mode else "container dev", len(c_names), len(lost), len(documented), len(added)),
        lost=lost[:80], lost_count=len(lost), documented_removals=documented,
        new_count=len(added), new_sample=added[:40])
    tables["programs"] = {"vm": len(v_names), "container": len(c_names),
                          "vm_only": len(added), "container_only": len(lost_all),
                          "lost": lost, "documented_removals": documented,
                          "vm_only_sample": added[:60]}

    # 3 superset docs
    v_pages, c_pages = pages_of(snap), pages_of(cdir)
    lost_p_all = sorted(set(c_pages) - set(v_pages))
    # documented doc removals (kind=doc in removals.json: case-collision aliases on the
    # case-insensitive host, package-version skew) are subtracted, as verify_vm.py does
    rem_doc_pages = {}
    for _k in (fam, {"arch": "archlinux", "nixos-26.11": "nixos"}.get(fam), fam.split("-")[0]):
        for r in (_remfams.get(_k) or []):
            if r.get("kind") == "doc":
                rem_doc_pages.setdefault(r["name"], r)
    lost_p = ["%s/%s" % k for k in lost_p_all if "%s/%s" % k not in rem_doc_pages]
    documented_p = [{"page": "%s/%s" % k, "reason": rem_doc_pages["%s/%s" % k].get("reason")}
                    for k in lost_p_all if "%s/%s" % k in rem_doc_pages]
    new_p = sorted(set(v_pages) - set(c_pages))
    vsc, csc = section_counts(snap), section_counts(cdir)
    sec_rows = {}
    for sec in sorted(set(vsc) | set(csc)):
        sec_rows[sec] = {"vm": vsc.get(sec, 0), "container": csc.get(sec, 0),
                         "delta": vsc.get(sec, 0) - csc.get(sec, 0)}
    add("superset_docs", not lost_p,
        "VM dev %d vs %s %d pages: lost %d (documented %d), new %d"
        % (len(v_pages), "VM baseline" if baseline_mode else "container dev", len(c_pages), len(lost_p), len(documented_p), len(new_p)),
        lost=lost_p[:80], lost_count=len(lost_p), new_count=len(new_p),
        documented_removals=documented_p)
    tables["docs"] = {"vm": len(v_pages), "container": len(c_pages), "vm_only": len(new_p),
                      "container_only": lost_p, "container_only_all": lost_p[:200],
                      "documented_removals": documented_p,
                      "sections": sec_rows}

    # 4 frame aligned
    vf, cf = entry.get("frame") or {}, centry.get("frame") or {}
    v_mw, c_mw = vf.get("matched_with") or [], cf.get("matched_with") or []
    v_dp, c_dp = vf.get("docs_packages") or [], cf.get("docs_packages") or []
    if baseline_mode:
        # no container frame: the definition in devframes.json is the reference
        c_mw = devframe.get("matched_with") or []
        c_dp = devframe.get("docs_packages") or []
    mw_ok = sorted(v_mw) == sorted(c_mw)
    dp_ok = sorted(v_dp) == sorted(c_dp)
    # also the curated devframes.json definition
    def_ok = sorted(devframe.get("matched_with") or []) == sorted(c_mw) and \
             sorted(devframe.get("docs_packages") or []) == sorted(c_dp)
    v_ver = entry.get("dev_packages") or {}
    c_ver = {} if baseline_mode else (centry.get("dev_packages") or {})
    ver_changed, ver_same, ver_missing, ver_new = {}, [], [], []
    for p, cv in c_ver.items():
        if p not in v_ver:
            ver_missing.append(p)
        elif v_ver[p] != cv:
            ver_changed[p] = {"container": cv, "vm": v_ver[p]}
        else:
            ver_same.append(p)
    for p, vv in v_ver.items():
        if p not in c_ver:
            ver_new.append(p)
    # 2-R61c: a key the container recorded ABSENT because its frame was blocked (gentoo: git,
    # cmake, gdb) and the VM now carries is an improvement, not an absence-parity failure;
    # only a VM-absent key the container had is a regression (blocking).
    resolved_in_vm = sorted(p for p in set(v_ver) & set(c_ver)
                            if c_ver[p] == "absent" and v_ver.get(p) not in (None, "absent"))
    regressed = sorted(p for p in set(v_ver) & set(c_ver)
                       if c_ver[p] != "absent" and v_ver.get(p) == "absent")
    absent_ok = not regressed
    add("frame_aligned", mw_ok and dp_ok and def_ok and not ver_missing and absent_ok,
        "matched_with %s (%d), docs_packages %s (%d), devframes.json %s; versions: %d same, %d changed, %d missing, %d new; absent parity %s (container-blocked keys now present: %d%s)"
        % ("==" if mw_ok else "!=", len(v_mw), "==" if dp_ok else "!=", len(v_dp),
           "==" if def_ok else "!=", len(ver_same), len(ver_changed), len(ver_missing),
           len(ver_new), absent_ok, len(resolved_in_vm),
           (": " + ", ".join(resolved_in_vm)) if resolved_in_vm else ""),
        matched_with={"vm": v_mw, "container": c_mw, "equal": mw_ok},
        docs_packages={"vm": v_dp, "container": c_dp, "equal": dp_ok},
        versions_changed=ver_changed, versions_missing=ver_missing, versions_new=ver_new,
        versions_same=len(ver_same), absent_parity_ok=absent_ok,
        blocked_in_container_resolved=resolved_in_vm, regressed=regressed)
    tables["frame"] = {"matched_with_vm": v_mw, "matched_with_container": c_mw, "matched_with_equal": mw_ok,
                       "docs_packages_vm": v_dp, "docs_packages_container": c_dp, "docs_packages_equal": dp_ok,
                       "devframes_json_equal": def_ok, "versions_same": len(ver_same),
                       "versions_changed": ver_changed, "versions_missing": ver_missing,
                       "versions_new": ver_new, "blocked_in_container_resolved": resolved_in_vm,
                       "regressed": regressed,
                       "docs_files_vm": entry.get("docs_files"),
                       "docs_files_container": centry.get("docs_files")}

    # 5 as shipped vs added
    added_pkgs = entry.get("added_packages") or {}
    n_frame = sum(1 for r in v_recs if r.get("frame_installed"))
    n_doc = sum(1 for r in v_recs if r.get("added_for_docs"))
    add("as_shipped_added",
        bool(added_pkgs) and bool((entry.get("docs_by_section") or {}).get("after"))
        and (entry.get("frame_installed") is not None),
        "dev frame added %d packages (%d from devframes install list), %d frame_installed programs, %d doc-tooling programs, docs files %s -> %s"
        % (len(added_pkgs), len(devframe.get("install") or []), n_frame, n_doc,
           (entry.get("docs_files") or {}).get("as_shipped"),
           (entry.get("docs_files") or {}).get("after")),
        added_packages_count=len(added_pkgs), frame_installed=n_frame, doc_tooling=n_doc,
        docs_files=entry.get("docs_files"))
    tables["as_shipped_added"] = {
        "added_packages": added_pkgs, "frame_installed_programs": n_frame,
        "doc_tooling_programs": n_doc, "docs_files": entry.get("docs_files"),
        "container_frame_installed": centry.get("frame_installed"),
        "container_doc_tooling": centry.get("doc_tooling"),
        "container_docs_files": centry.get("docs_files"),
        "container_added_packages_note": "2-R48 recorded frame-installed counts by pre-prep census, not the package diff"}

    # 6 structural
    pdir = os.path.join(snap, "programs")
    dirs = sorted(x for x in os.listdir(pdir) if os.path.isdir(os.path.join(pdir, x)))
    no_meta = [x for x in dirs if not os.path.isfile(os.path.join(pdir, x, "meta.json"))]
    drift = []
    rec_map = {r["name"]: r for r in v_recs}
    for name in dirs:
        if name in no_meta:
            continue
        m = json.load(open(os.path.join(pdir, name, "meta.json")))
        r = rec_map.get(name)
        if r is None:
            drift.append(name + ": no jsonl record")
        elif m.get("sha256") != r.get("sha256") or m.get("size") != r.get("size") or m.get("owner") != r.get("owner"):
            drift.append(name + ": meta != jsonl")
    zero_man, missing_man, miss_help = [], [], []
    for r in v_recs:
        pd = os.path.join(pdir, r["name"])
        for rel in (r.get("docs") or {}).get("man") or []:
            fp = os.path.join(pd, "man", rel)
            if not os.path.isfile(fp):
                missing_man.append(r["name"] + "/" + rel)
            elif os.path.getsize(fp) == 0:
                zero_man.append(r["name"] + "/" + rel)
        hd = os.path.join(pd, "help")
        nrc = len([f for f in os.listdir(hd) if f.endswith(".rc")]) if os.path.isdir(hd) else 0
        if nrc != (r.get("help") or {}).get("forms", 0):
            miss_help.append(r["name"])
    add("structural", not no_meta and not drift and not zero_man and not missing_man and not miss_help
        and len(dirs) == len(v_recs),
        "program dirs %d, jsonl %d, no meta %d, meta drift %d, missing man %d, zero man %d, help form mismatch %d"
        % (len(dirs), len(v_recs), len(no_meta), len(drift), len(missing_man), len(zero_man), len(miss_help)),
        no_meta=no_meta[:20], drift=drift[:20], missing_man=missing_man[:20],
        zero_man=zero_man[:20], help_mismatch=miss_help[:20])

    # 7 help / completions / subcommands (recorded)
    def counts(recs):
        return {"with_help": sum(1 for r in recs if (r.get("help") or {}).get("forms")),
                "with_man": sum(1 for r in recs if (r.get("docs") or {}).get("man")),
                "with_completions": sum(1 for r in recs if (r.get("docs") or {}).get("completions")),
                "help_forms": sum((r.get("help") or {}).get("forms", 0) for r in recs),
                "completion_files": sum(len((r.get("docs") or {}).get("completions") or []) for r in recs),
                "doc_dirs": sum(1 for r in recs if (r.get("docs") or {}).get("doc_dir"))}
    vc, cc = counts(v_recs), counts(c_recs)
    subs_ok = os.path.isdir(os.path.join(snap, "subcommands"))
    subj = os.path.join(snap, "subcommands", "subcommands.jsonl")
    n_sub = sum(1 for _ in open(subj, encoding="utf-8")) if os.path.isfile(subj) else 0
    csub = 0
    cj = os.path.join(cdir, "subcommands", "subcommands.jsonl")
    if os.path.isfile(cj):
        csub = sum(1 for _ in open(cj, encoding="utf-8"))
    add("help_completions_subcommands",
        vc["with_help"] >= cc["with_help"] and vc["with_completions"] >= cc["with_completions"] and subs_ok,
        "help %d/%d programs, completions %d/%d, doc_dir %d/%d, subcommand records %d (container %d)"
        % (vc["with_help"], cc["with_help"], vc["with_completions"], cc["with_completions"],
           vc["doc_dirs"], cc["doc_dirs"], n_sub, csub),
        blocking=False, vm=vc, container=cc, subcommand_records=n_sub, container_subcommand_records=csub)
    tables["help_completions_subcommands"] = {"vm": vc, "container": cc,
                                              "subcommand_records": n_sub, "container_subcommand_records": csub}

    blocking_fail = [c["id"] for c in checks if c["blocking"] and not c["ok"]]
    rec = {
        "protocol": "32 §5 (adapted to the development landscape, 2-R61a/b/c)",
        "round": ROUND, "family": fam, "vm": "codex-" + fam,
        "snapshot": os.path.basename(snap),
        "comparison": "vm-baseline" if baseline_mode else "container-dev",
        "container_snapshot": None if baseline_mode else os.path.basename(cdir),
        "baseline_snapshot": os.path.basename(base_snap) if baseline_mode else None,
        "no_container_dev_snapshot": baseline_mode,
        "recorded_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "ok": not blocking_fail, "blocking_failures": blocking_fail,
        "checks": checks, "tables": tables,
    }
    os.makedirs(VM, exist_ok=True)
    json.dump(rec, open(os.path.join(VM, "verify-dev-%s.json" % fam), "w"), indent=1, sort_keys=True)
    os.makedirs(os.path.dirname(REPORT), exist_ok=True)
    d = json.load(open(REPORT)) if os.path.isfile(REPORT) else {"round": ROUND, "families": {}}
    d["updated_at"] = rec["recorded_at"]
    d["families"][fam] = rec
    json.dump(d, open(REPORT, "w"), indent=1, sort_keys=True)
    print("verify-dev %s: %s (blocking failures: %s)" % (fam, "PASS" if rec["ok"] else "FAIL", blocking_fail))
    sys.exit(0 if rec["ok"] else 1)


if __name__ == "__main__":
    main()
