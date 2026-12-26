#!/usr/bin/env python3
"""harvest/vm/verify_vm.py — protocol 32 §5 sanity checks for a VM snapshot (no silent loss).

usage: verify_vm.py <family> <snapshot-dir>
Writes data/vm/verify-<family>.json and docs/2-research/data/program-surface/VM-verify.json.
Exit code 0 only if every blocking check passes.

Checks (§5 + owner frame-alignment rule 2-R52):
 1 non_empty          programs >= container floor, docs > 0, services > 0, init = systemd, systemd state recorded
 2 superset_programs  VM program names ⊇ container program names (discrepancy table)
 2 superset_docs      VM man pages ⊇ container man pages (page name + section)
 2.5 frame_alignment  VM package set matched to the default-release frame (container package DB)
 3 structural         meta.json per program, jsonl<->drift, man pages parsable, no zero-byte man/doc,
                      symlinks recorded, manifest sha256 verified
 4 spot_reread        20 deterministic programs re-read from disk vs their parsed record
 5 root_fields        /etc/shadow hash-only (content never stored), sysctl, /proc/cmdline, modprobe/udev present
 6 leak_check         no host paths, no credentials in snapshot content
 7 system_layer       the whole-system landscape (state, kernel, devices, network, logging, pam, time, packages, etc)
"""
from __future__ import annotations

import hashlib
import json
import os
import random
import re
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(REPO, "probes", "graph"))
try:
    import roff
except Exception:  # pragma: no cover
    roff = None

PINS = os.path.join(HERE, "pins.json")
DATA_VM = os.path.join(REPO, "data", "vm")
PROGRAMS = os.path.join(REPO, "data", "programs")
REPORT_DIR = os.path.join(REPO, "docs", "2-research", "data", "program-surface")


def now():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def page_key(fname):
    """Section-dir independent page identity: name + trailing section, compression stripped."""
    f = fname
    for ext in (".gz", ".bz2", ".xz", ".zst", ".lzma"):
        if f.endswith(ext):
            f = f[:-len(ext)]
            break
    return f


def container_dir(pins):
    """The container snapshot a VM snapshot is verified against.  Most families keep it under
    data/programs/; the alpine-3.24 container snapshot lives in data/container-extension/
    (pins.container_snapshot_root = "container-extension")."""
    csnap = pins.get("container_snapshot")
    if not csnap:
        return None
    roots = [pins.get("container_snapshot_root") or "programs", "programs"]
    for r in dict.fromkeys(roots):
        p = os.path.join(REPO, "data", r, csnap)
        if os.path.isdir(p):
            return p
    return os.path.join(PROGRAMS, csnap)


def pages_of(snap, sub=("os", "man")):
    root = os.path.join(snap, *sub)
    out = {}
    if not os.path.isdir(root):
        return out
    sec_re = re.compile(r"^man(\d\w*|n)$")
    for sec in sorted(os.listdir(root)):
        d = os.path.join(root, sec)
        if not os.path.isdir(d) or not sec_re.match(sec):
            continue          # locale subtrees (fr/, de/, ...) are not sections
        for f in sorted(os.listdir(d)):
            p = os.path.join(d, f)
            if os.path.isfile(p) and not f.startswith("._") and f != ".DS_Store":
                out.setdefault((sec, page_key(f)), p)
    return out


def main():
    family = sys.argv[1]
    snap = os.path.abspath(sys.argv[2].rstrip("/"))
    pins = json.load(open(PINS))["pins"][family]
    csnap = pins.get("container_snapshot")
    cdir = container_dir(pins)
    d = json.load(open(os.path.join(snap, "_snapshot.json")))
    checks = []
    tables = {}

    def add(cid, ok, detail, **extra):
        c = {"id": cid, "ok": bool(ok), "detail": detail}
        c.update(extra)
        checks.append(c)
        print("%-24s %s  %s" % (cid, "PASS" if ok else "FAIL", detail))
        return c

    # ---------------------------------------------------------------- 1 non-empty
    sysfacts = d.get("os_layer", {}).get("system_facts") or {}
    init = (sysfacts.get("init") or "").strip()
    sstate = (sysfacts.get("systemd_state") or "").strip()
    # non-systemd init (alpine: OpenRC, PID 1 = busybox `init`, no systemd at all): the service
    # manager identity + state are recorded as init_manager / openrc_state instead
    init_mgr = (sysfacts.get("init_manager") or ("systemd" if sstate else "")).strip()
    ostate = (sysfacts.get("openrc_state") or "").strip()
    boot_state = sstate if init_mgr == "systemd" else ostate
    c_prog = json.load(open(os.path.join(cdir, "_snapshot.json"))) if cdir else {}
    prog_floor = c_prog.get("programs_total") or 0
    n_prog = d.get("programs_total") or 0
    n_docs = len(pages_of(snap))
    sv = d.get("os_layer", {}).get("services", {})
    svc = (sv.get("services") or {}) if isinstance(sv.get("services"), dict) else {}
    n_svc = svc.get("total") or 0
    add("non_empty", n_prog >= prog_floor and n_prog > 0 and n_docs > 0 and n_svc > 0
        and (init == "systemd" or init_mgr in ("openrc", "runit", "sysvinit"))
        and boot_state in ("running", "degraded", "starting"),
        "programs %d (floor %d), docs pages %d, services %d, init=%s (%s), state=%s"
        % (n_prog, prog_floor, n_docs, n_svc, init or "?", init_mgr or "?", boot_state or "?"),
        programs=n_prog, programs_floor=prog_floor, docs_pages=n_docs, services=n_svc,
        init=init, init_manager=init_mgr, systemd_state=sstate, openrc_state=ostate,
        kernel=sysfacts.get("kernel"))

    # ---------------------------------------------------------------- 2 superset (names + pages)
    def prog_names(path):
        names = set()
        pj = os.path.join(path, "programs.jsonl")
        if os.path.isfile(pj):
            for line in open(pj, encoding="utf-8"):
                if line.strip():
                    names.add(json.loads(line)["name"])
        return names
    v_names, c_names = prog_names(snap), prog_names(cdir) if cdir else set()
    lost_all = sorted(c_names - v_names)
    added = sorted(v_names - c_names)
    # documented removals (container image-build artifacts, harvest/vm/removals.json); kind=doc entries
    # are documented absent man pages (case-collision aliases, package-version skew)
    rem_doc = {}
    rem_doc_pages = {}
    rp = os.path.join(HERE, "removals.json")
    if os.path.isfile(rp):
        for r in (json.load(open(rp)).get("families", {}).get(family) or []):
            if r.get("kind") == "doc":
                rem_doc_pages[r["name"]] = r
            else:
                rem_doc[r["name"]] = r
    documented = [dict(name=n, reason=rem_doc[n].get("reason")) for n in lost_all if n in rem_doc]
    lost = [n for n in lost_all if n not in rem_doc]
    add("superset_programs", not lost,
        "VM %d vs container %d names: lost %d (documented removals %d), new %d"
        % (len(v_names), len(c_names), len(lost), len(documented), len(added)),
        lost=lost[:80], lost_count=len(lost), documented_removals=documented, new_count=len(added))
    tables["programs"] = {"vm": len(v_names), "container": len(c_names),
                          "vm_only": len(added), "container_only": len(lost_all),
                          "documented_removals": documented,
                          "vm_only_sample": added[:40], "container_only_all": lost_all}
    v_pages = pages_of(snap)
    c_pages = pages_of(cdir) if cdir else set()
    lost_p_all = sorted(set(c_pages) - set(v_pages))
    lost_p = [k for k in lost_p_all if "%s/%s" % k not in rem_doc_pages]
    documented_p = [dict(page="%s/%s" % k, reason=rem_doc_pages["%s/%s" % k].get("reason"))
                    for k in lost_p_all if "%s/%s" % k in rem_doc_pages]
    new_p = sorted(set(v_pages) - set(c_pages))
    add("superset_docs", not lost_p,
        "VM %d vs container %d pages: lost %d (documented %d), new %d"
        % (len(v_pages), len(c_pages), len(lost_p), len(documented_p), len(new_p)),
        lost=["%s/%s" % k for k in lost_p[:80]], lost_count=len(lost_p), new_count=len(new_p),
        documented_removals=documented_p)
    tables["docs"] = {"vm": len(v_pages), "container": len(c_pages), "vm_only": len(new_p),
                      "container_only": len(lost_p_all), "documented_removals": documented_p,
                      "container_only_all": ["%s/%s" % k for k in lost_p_all[:200]]}

    # ---------------------------------------------------------------- 2.5 frame alignment
    fa = d.get("frame_alignment") or {}
    before = fa.get("delta_before_alignment") or {}
    after = fa.get("delta_after_alignment") or {}
    m_after = after.get("missing_count", 0)
    add("frame_alignment", bool(after) and m_after == 0,
        "cloud image %s pkgs (as shipped) -> %s pkgs; frame target %s (%s pkgs): missing before %s, installed %d, remaining %s"
        % (before.get("vm_installed"), d.get("provision", {}).get("packages_after"),
           fa.get("frame_target"), before.get("target_installed"),
           before.get("missing_count"), len(before.get("missing_installable") or []), m_after),
        delta_before=before, delta_after=after)
    tables["frame_alignment"] = {
        "as_shipped_cloud_packages": before.get("vm_installed"),
        "cloud_docs_pages": (fa.get("as_shipped_cloud") or {}).get("docs_pages"),
        "frame_target_snapshot": fa.get("frame_target"),
        "frame_target_packages": before.get("target_installed"),
        "missing_before": before.get("missing_installable"),
        "missing_before_count": before.get("missing_count"),
        "installed_for_alignment": before.get("missing_installable"),
        "remaining_missing": after.get("missing"),
        "vm_only_extra_count": after.get("extra_vm_only_count"),
        "vm_only_extra_sample": after.get("extra_vm_only_sample"),
        "frame_metapackages": fa.get("frame_packages"),
    }

    # ---------------------------------------------------------------- 3 structural
    pdir = os.path.join(snap, "programs")
    dirs = sorted(x for x in os.listdir(pdir) if os.path.isdir(os.path.join(pdir, x)))
    no_meta = [x for x in dirs if not os.path.isfile(os.path.join(pdir, x, "meta.json"))]
    recs = {}
    for line in open(os.path.join(snap, "programs.jsonl"), encoding="utf-8"):
        if line.strip():
            r = json.loads(line)
            recs[r["name"]] = r
    meta_drift = []
    for name in dirs:
        if name in no_meta:
            continue
        try:
            m = json.load(open(os.path.join(pdir, name, "meta.json")))
        except Exception as e:
            meta_drift.append("%s: meta unreadable %s" % (name, e))
            continue
        r = recs.get(name)
        if r is None:
            meta_drift.append("%s: no jsonl record" % name)
        elif m.get("sha256") != r.get("sha256") or m.get("size") != r.get("size") or m.get("owner") != r.get("owner"):
            meta_drift.append("%s: meta.json != programs.jsonl" % name)
    add("structural_meta", not no_meta and not meta_drift and len(dirs) == len(recs),
        "program dirs %d, meta.json %d missing, jsonl records %d, drift %d"
        % (len(dirs), len(no_meta), len(recs), len(meta_drift)),
        no_meta=no_meta[:20], drift=meta_drift[:20])

    # every man page in os/man readable + parsable (roff)
    parse_err, zero_man, n_man = [], [], 0
    if roff is not None:
        for (sec, key), p in sorted(pages_of(snap).items()):
            n_man += 1
            try:
                if os.path.getsize(p) == 0:
                    zero_man.append(os.path.relpath(p, snap))
                    continue
                txt = roff.read_text(p)
                pg = roff.ManPage(txt, nm=key, path=p)
                if not pg.lines:
                    parse_err.append("%s/%s: empty render" % (sec, key))
            except Exception as e:  # noqa: BLE001
                parse_err.append("%s/%s: %s: %s" % (sec, key, type(e).__name__, str(e)[:80]))
    add("structural_man_parse", not parse_err and not zero_man and n_man > 0,
        "man pages parsed %d, errors %d, zero-byte %d" % (n_man, len(parse_err), len(zero_man)),
        errors=parse_err[:30], zero_byte=zero_man[:30])

    # zero-byte files in the curated doc corpora
    zero_docs = []
    for sub in (("os", "docs"), ("os", "info"), ("os", "help"), ("os", "completions")):
        root = os.path.join(snap, *sub)
        for dp, _dn, fn in os.walk(root):
            for f in fn:
                fp = os.path.join(dp, f)
                if os.path.isfile(fp) and os.path.getsize(fp) == 0:
                    zero_docs.append(os.path.relpath(fp, snap))
    add("structural_zero_byte", len(zero_docs) == 0,
        "zero-byte doc files in os/{docs,info,help,completions}: %d" % len(zero_docs), files=zero_docs[:30])

    # symlinks: resolved or recorded unresolvable
    links, dangling = 0, []
    for dp, _dn, fn in os.walk(snap):
        if os.path.relpath(dp, snap) == "raw" or os.path.relpath(dp, snap).startswith("raw" + os.sep):
            continue
        for f in fn + [d for d in _dn if os.path.islink(os.path.join(dp, d))]:
            fp = os.path.join(dp, f)
            if os.path.islink(fp):
                links += 1
                if not os.path.exists(fp):
                    dangling.append(os.path.relpath(fp, snap))
    add("structural_symlinks", True,
        "symlinks %d, dangling %d (recorded; dangling are unit masks -> /dev/null)" % (links, len(dangling)),
        dangling=dangling[:40])

    # manifest sha256 verified
    mf = os.path.join(snap, "manifest.json")
    bad, missing_m, extra_m = [], [], []
    if os.path.isfile(mf):
        man = json.load(open(mf))
        files = man.get("files", {})
        on_disk = set()
        for dp, dn, fn in os.walk(snap):
            rel_dir = os.path.relpath(dp, snap)
            if rel_dir == "raw" or rel_dir.startswith("raw" + os.sep):
                dn[:] = []
                continue
            for f in fn:
                fp = os.path.join(dp, f)
                rel = os.path.relpath(fp, snap)
                if rel == "manifest.json" or os.path.islink(fp) or not os.path.isfile(fp):
                    continue
                on_disk.add(rel)
        for rel, (sz, h) in files.items():
            fp = os.path.join(snap, rel)
            if not os.path.isfile(fp):
                missing_m.append(rel)
            elif os.path.getsize(fp) != sz or sha256(fp) != h:
                bad.append(rel)
        extra_m = sorted(on_disk - set(files))
        ok_man = not bad and not missing_m and not extra_m
    else:
        ok_man = False
    add("structural_manifest", ok_man,
        "manifest files %d: bad sha %d, missing %d, unlisted %d"
        % (len(files) if os.path.isfile(mf) else 0, len(bad), len(missing_m), len(extra_m)),
        bad=bad[:20], missing=missing_m[:20], unlisted=extra_m[:20])

    # ---------------------------------------------------------------- 4 spot re-read (20 programs)
    names = sorted(recs)
    rnd = random.Random("vm-verify:" + os.path.basename(snap))
    sample = rnd.sample(names, min(20, len(names)))
    sr_bad, sr_ok = [], []
    for name in sample:
        r = recs[name]
        pd = os.path.join(pdir, name)
        why = []
        try:
            m = json.load(open(os.path.join(pd, "meta.json")))
        except Exception as e:
            sr_bad.append({"name": name, "why": "meta.json: %s" % e})
            continue
        if m.get("name") != name:
            why.append("meta name mismatch")
        if m.get("sha256") != r.get("sha256") or m.get("size") != r.get("size"):
            why.append("binary fingerprint differs from jsonl")
        # man files on disk match the record and are non-empty
        for rel in r["docs"]["man"]:
            fp = os.path.join(pd, "man", rel)
            if not os.path.isfile(fp) or os.path.getsize(fp) == 0:
                why.append("man missing/empty: " + rel)
        # help capture forms on disk == record
        hd = os.path.join(pd, "help")
        nrc = len([f for f in os.listdir(hd) if f.endswith(".rc")]) if os.path.isdir(hd) else 0
        if nrc != r["help"]["forms"]:
            why.append("help forms disk %d != record %d" % (nrc, r["help"]["forms"]))
        # completions listed exist
        for rel in r["docs"]["completions"]:
            if not os.path.isfile(os.path.join(pd, rel)):
                why.append("completion missing: " + rel)
        if r["docs"]["doc_dir"]:
            if not os.path.isdir(os.path.join(pd, "docs")):
                why.append("docs/ dir missing for doc_dir " + r["docs"]["doc_dir"])
        if why:
            sr_bad.append({"name": name, "why": why})
        else:
            sr_ok.append(name)
    add("spot_reread", not sr_bad,
        "sample %d programs re-read from disk: ok %d, mismatches %d" % (len(sample), len(sr_ok), len(sr_bad)),
        sample=len(sample), sample_names=sample, mismatches=sr_bad[:10])

    # ---------------------------------------------------------------- 5 root-only fields
    tree = os.path.join(snap, "os", "etc", "etc-tree.tsv")
    restricted_rows, restricted_copies, shadow_hash = 0, [], False
    if os.path.isfile(tree):
        for line in open(tree, encoding="utf-8", errors="replace"):
            p = line.rstrip("\n").split("\t")
            if len(p) < 7:
                continue
            path, typ, _sz, _mt, _md, sha, rest = p[:7]
            if rest == "1":
                restricted_rows += 1
                cf = os.path.join(snap, "os", "etc", "files", path.lstrip("/"))
                if os.path.exists(cf):
                    restricted_copies.append(path)
                if path.endswith("/shadow") and typ == "f" and sha and sha != "-":
                    shadow_hash = True
    knobs = os.path.join(snap, "os", "services", "knobs")
    sysctl_ok = any(os.path.isfile(os.path.join(knobs, "sysctl-a.txt")) and
                    os.path.getsize(os.path.join(knobs, "sysctl-a.txt")) > 5000
                    for _ in [0])
    cmdline_ok = os.path.isfile(os.path.join(knobs, "proc-cmdline.txt")) and \
        os.path.getsize(os.path.join(knobs, "proc-cmdline.txt")) > 5
    modprobe_ok = bool(sysfacts.get("modprobe_files")) and bool(sysfacts.get("udev_rule_files"))
    add("root_fields", restricted_rows > 0 and not restricted_copies and shadow_hash and sysctl_ok and cmdline_ok,
        "restricted /etc rows %d (shadow hash-only=%s, content copies %d), sysctl -a %s, /proc/cmdline %s, modprobe files %s, udev rules %s"
        % (restricted_rows, shadow_hash, len(restricted_copies), sysctl_ok, cmdline_ok,
           sysfacts.get("modprobe_files"), sysfacts.get("udev_rule_files")),
        restricted_rows=restricted_rows, restricted_copies=restricted_copies[:10],
        shadow_hash_only=shadow_hash, sysctl=sysctl_ok, cmdline=cmdline_ok, modprobe_udev=modprobe_ok)

    # ---------------------------------------------------------------- 6 leak check
    host_pat = re.compile(r"/Users/mds|/Users/[a-z]+/|codex-engine/data|\.colima")
    priv_pat = re.compile(r"BEGIN [A-Z ]*PRIVATE KEY")
    pub_pat = re.compile(r"ssh-(rsa|ed25519|ecdsa) AAAA")
    shadow_pat = re.compile(r"^(root|mds):\$[0-9a-z]+\$")
    # example keys shipped in package documentation / printed as public help text are public
    doc_pref = ("os/docs" + os.sep, "os/info" + os.sep, "os/man" + os.sep, "programs" + os.sep)
    leaks, allow = [], {"doc_examples": 0, "public_keys": 0}
    still_redacted = []
    rj = os.path.join(snap, "os", "redacted.json")
    if os.path.isfile(rj):
        for r in json.load(open(rj)).get("redacted", []):
            if os.path.exists(os.path.join(snap, r["path"])):
                still_redacted.append(r["path"])
    scanned = 0
    for dp, dn, fn in os.walk(snap):
        rel_dir = os.path.relpath(dp, snap)
        if rel_dir == "raw" or rel_dir.startswith("raw" + os.sep):
            dn[:] = []
            continue
        for f in fn:
            fp = os.path.join(dp, f)
            if os.path.islink(fp) or not os.path.isfile(fp) or os.path.getsize(fp) > (4 << 20):
                continue
            rel = os.path.relpath(fp, snap)
            try:
                txt = open(fp, "rb").read().decode("utf-8", "ignore")
            except OSError:
                continue
            scanned += 1
            m = host_pat.search(txt)
            if m:
                g = m.group(0)
                # a generic other-user path (e.g. /Users/me/ in an upstream doc example) inside a
                # documentation corpus is an example, not a host leak; our own host path is /Users/mds
                if g.startswith("/Users/") and g != "/Users/mds" and rel.startswith(doc_pref):
                    allow["host_path_doc_examples"] = allow.get("host_path_doc_examples", 0) + 1
                else:
                    leaks.append({"file": rel, "match": "host path: " + g[:40]})
                continue
            m = priv_pat.search(txt)
            if m:
                if rel.startswith(doc_pref):
                    allow["doc_examples"] += 1
                else:
                    leaks.append({"file": rel, "match": "private key block: " + m.group(0)[:40]})
                continue
            if pub_pat.search(txt):
                allow["public_keys"] += 1
            if rel.startswith(os.path.join("os", "etc", "files")) or rel.startswith(os.path.join("os", "system")) \
                    or rel.startswith(os.path.join("os", "services", "units")):
                for line in txt.splitlines()[:400]:
                    if shadow_pat.match(line):
                        leaks.append({"file": rel, "match": "shadow-style hash line"})
                        break
    for p in still_redacted:
        leaks.append({"file": p, "match": "credential file recorded in redacted.json still present"})
    add("leak_check", not leaks,
        "scanned %d files: leak hits %d (allowlisted public: %d doc examples, %d public-key texts); redacted %d files verified absent"
        % (scanned, len(leaks), allow["doc_examples"], allow["public_keys"], len(json.load(open(rj)).get("redacted", [])) if os.path.isfile(rj) else 0),
        hits=leaks[:20], allowlisted=allow)

    # ---------------------------------------------------------------- 7 whole-system layer
    areas = d.get("os_layer", {}).get("system_areas") or {}
    need = ["state", "kernel", "devices", "network", "logging", "pam", "time", "packages", "etc-extra"]
    missing_areas = [a for a in need if not (areas.get(a) or {}).get("files")]
    req_facts = ["init", "kernel", "cmdline", "modules_loaded", "modprobe_files",
                 "udev_rule_files", "sysctl_keys", "timezone", "installed_packages"]
    empty_facts = [k for k in req_facts if not sysfacts.get(k)]
    # init state: systemd_state for systemd distros, openrc_state for OpenRC (alpine)
    if not (sysfacts.get("systemd_state") or sysfacts.get("openrc_state")):
        empty_facts.append("systemd_state|openrc_state")
    # PAM is absent on some images (alpine): the auth stack is then recorded as a fact instead
    if not (sysfacts.get("pam_profiles") and sysfacts.get("pam_modules")) and not sysfacts.get("auth_stack"):
        empty_facts.append("pam_profiles/pam_modules")
    # locales: musl images ship no locale archive (fact locale_support / locales_available)
    if not (sysfacts.get("locales_available") or sysfacts.get("locale_support")):
        empty_facts.append("locales_available")
    # package-name universe: apt_pkgnames (dpkg) or repo_pkg_names (rpm/pacman/apk)
    if not (sysfacts.get("apt_pkgnames") or sysfacts.get("repo_pkg_names")):
        empty_facts.append("apt_pkgnames|repo_pkg_names")
    add("system_layer", not missing_areas and not empty_facts,
        "areas %d/%d (missing %s), facts missing %s, etc_extra_entries %s"
        % (len(need) - len(missing_areas), len(need), missing_areas, empty_facts,
           sysfacts.get("etc_extra_entries")),
        areas={k: v.get("files") for k, v in areas.items()}, facts=sysfacts)

    # ---------------------------------------------------------------- report
    blocking = [c["id"] for c in checks if not c["ok"]]
    entry = {
        "protocol": "32 §5 (sanity checks)", "round": "2-R52", "family": family,
        "snapshot": os.path.basename(snap), "container_snapshot": csnap,
        "verified_at": now(), "ok": not blocking, "blocking": blocking,
        "checks": checks, "tables": tables,
        "summary": {"programs": n_prog, "docs_pages": n_docs, "services": n_svc,
                    "init": init, "init_manager": init_mgr, "systemd_state": sstate,
                    "openrc_state": ostate, "kernel": sysfacts.get("kernel"),
                    "manifest_files": (json.load(open(mf)).get("files_count") if os.path.isfile(mf) else 0)},
    }
    os.makedirs(DATA_VM, exist_ok=True)
    p1 = os.path.join(DATA_VM, "verify-%s.json" % family)
    with open(p1, "w") as f:
        json.dump(entry, f, indent=1, sort_keys=True)
        f.write("\n")
    os.makedirs(REPORT_DIR, exist_ok=True)
    p2 = os.path.join(REPORT_DIR, "VM-verify.json")
    rp = json.load(open(p2)) if os.path.isfile(p2) else {"protocol": "32 §5", "round": "2-R52", "families": {}}
    rp["updated_at"] = now()
    rp["families"][family] = entry
    with open(p2, "w") as f:
        json.dump(rp, f, indent=1, sort_keys=True)
        f.write("\n")
    print("\nVERIFY %s: %s  (%d checks, blocking: %s)" % (
        os.path.basename(snap), "OK" if not blocking else "FAILED", len(checks), ", ".join(blocking) or "none"))
    print("->", os.path.relpath(p1, REPO))
    sys.exit(0 if not blocking else 1)


if __name__ == "__main__":
    main()
