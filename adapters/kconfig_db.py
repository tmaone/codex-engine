#!/usr/bin/env python3
"""adapters/kconfig_db.py — T7 adapter: Linux kernel Kconfig symbols → knob:kconfig:* (2-R66c).

Source: the kernel Kconfig tree of a pinned release (linux-6.18.71, longterm), parsed with
kconfiglib (ISC) into a JSON database (`kconfig-db.json`, the phase-3 "kconfiglib JSON DB"):

    {"symbols": [{name, type, prompt, default, defaults, depends_on, select, choice, defined_at,
                  help, help_len}, …]}

fetch: downloads the release tarball, extracts only the `Kconfig*` files into a scratch tree,
parses `Kconfig` with kconfiglib and writes the dump into the staging dir; re-runs reuse the
dump (file + sha recorded in the manifest).  The tarball sha256 is the input anchor.

Mapping — subject `knob:kconfig:<SYMBOL>` (domain `kconfig`, key is the Kconfig symbol name):
  has_type         bool | tristate | int | hex | string      (text, 18k symbols; ~a few have none)
  has_default      first default expression as written (`y`, `n`, `0x1000`, `"str"`), text
  has_description  the Kconfig help text, text
  has_summary      the prompt text, text
  has_field        record {field: "kconfig_record", name, type, prompt, defaults (all),
                   depends_on, select, choice, defined_at, help_len, modules}
Anchors: JSON pointer /symbols/<i>/<field> into kconfig-db.json.

Licence: GPL-2.0 (kernel Kconfig text); kconfiglib ISC.
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tarfile

from common import (Adapter, LICENCES, RELEASE, anchor, build_manifest, load_manifest, rel, save_manifest,
                    sha256_file, source_dir, stage_url, CACHE)

SID = "kconfig-db"
SPEC = LICENCES[SID]
POLICY = {"active_requires_existing": False, "active_prefixes": ["knob:kconfig:"], "proposed_prefixes": []}
KVER = "6.12.123"     # longterm, the kernel series of the Debian 13 snapshot (6.12.x)
ARCH = "arm64"
URL = "https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-%s.tar.xz" % KVER
URL_NOTE = URL + " — Kconfig tree parsed with kconfiglib into kconfig-db.json"
EXTRA = {"kernel_version": KVER, "arch": ARCH, "parser": "kconfiglib", "family_domain": "kconfig"}
KCLIB_DIR = os.path.join(CACHE, "kclib")
SRC_DIR = os.path.join(CACHE, "r66c-linux-src-%s-c" % KVER)


def _kconfiglib():
    if os.path.isdir(KCLIB_DIR) and KCLIB_DIR not in sys.path:
        sys.path.insert(0, KCLIB_DIR)
    try:
        import kconfiglib  # noqa: F401
        return kconfiglib
    except ImportError:
        pass
    subprocess.run([sys.executable, "-m", "pip", "install", "--quiet", "--upgrade", "--target", KCLIB_DIR,
                    "kconfiglib"], check=True)
    if KCLIB_DIR not in sys.path:
        sys.path.insert(0, KCLIB_DIR)
    import kconfiglib  # noqa: F811
    return kconfiglib


def extract_kconfigs(tarball: str, dest: str) -> int:
    """Extract only `*/Kconfig*` files of the tarball (top dir stripped) into dest."""
    marker = os.path.join(dest, ".extracted")
    if os.path.exists(marker):
        txt = open(marker).read().strip()
        if txt.startswith("v3 "):
            return int(txt.split()[1])
    os.makedirs(dest, exist_ok=True)
    n = 0
    with tarfile.open(tarball, "r:xz") as tf:
        for m in tf:
            parts = m.name.split("/", 1)
            if len(parts) < 2:
                continue
            rest = parts[1]
            if m.isfile() and ((os.path.basename(rest).startswith("Kconfig") and not rest.startswith("tools/"))
                               or rest.startswith("scripts/")):
                out = os.path.join(dest, rest)
                os.makedirs(os.path.dirname(out), exist_ok=True)
                with tf.extractfile(m) as fh, open(out, "wb") as w:
                    while True:
                        b = fh.read(1 << 20)
                        if not b:
                            break
                        w.write(b)
                if m.mode & 0o111 or rest.endswith(".sh"):
                    os.chmod(out, 0o755)
                n += 1
    # Keyword shim: kconfiglib 14.1.0 (the current PyPI release, 2023) predates two Kconfig
    # keywords the 6.12 tree uses — `modules` (6.12) and `transitional` (6.17) — as bare modifier
    # lines inside a symbol block.  Neither changes the symbol schema we dump (name, type, prompt,
    # default, depends, help), so the keywords are dropped before parsing and counted here.
    shim = {"modules": 0, "transitional": 0, "files": 0}
    for root, _dirs, fns in os.walk(dest):
        for fn in fns:
            if not fn.startswith("Kconfig"):
                continue
            p = os.path.join(root, fn)
            with open(p, encoding="utf-8", errors="replace") as fh:
                lines = fh.readlines()
            keep, changed = [], False
            for ln in lines:
                key = ln.strip()
                if key in shim and ln[:1] in (" ", "\t"):
                    shim[key] += 1
                    changed = True
                    continue
                keep.append(ln)
            if changed:
                shim["files"] += 1
                with open(p, "w", encoding="utf-8") as fh:
                    fh.writelines(keep)
    with open(os.path.join(dest, "_shim.json"), "w") as fh:
        json.dump(shim, fh)
    with open(marker, "w") as fh:
        fh.write("v3 %d" % n)
    return n


def build_dump(tarball: str, out_path: str) -> dict:
    """Parse the kernel Kconfig tree with kconfiglib and write the JSON dump."""
    kconfiglib = _kconfiglib()
    n_files = extract_kconfigs(tarball, SRC_DIR)
    shim_p = os.path.join(SRC_DIR, "_shim.json")
    shim = json.load(open(shim_p)) if os.path.exists(shim_p) else {}
    os.environ["srctree"] = SRC_DIR
    os.environ["ARCH"] = ARCH
    os.environ["SRCARCH"] = "arm64"     # Makefile maps ARCH=arm64 → SRCARCH=arm64; kconfiglib does not
    os.environ.setdefault("CC", "cc")
    # Kconfig.include runs the kernel's tool-version probes: an integrated-assembler build needs
    # CLANG_FLAGS=-fintegrated-as (as-version.sh) and a linker ld-version.sh understands (LLD).
    os.environ.setdefault("CLANG_FLAGS", "-fintegrated-as")
    ld = shutil.which("ld.lld") or shutil.which("ld64.lld")
    if ld and not os.environ.get("LD"):
        os.environ["LD"] = ld
    kconf = kconfiglib.Kconfig(os.path.join(SRC_DIR, "Kconfig"), warn=False, warn_to_stderr=False)
    tmap = {kconfiglib.BOOL: "bool", kconfiglib.TRISTATE: "tristate", kconfiglib.INT: "int",
            kconfiglib.HEX: "hex", kconfiglib.STRING: "string"}
    syms = []
    for s in kconf.unique_defined_syms:
        nodes = s.nodes
        prompt = None
        help_text = None
        for nd in nodes:
            if prompt is None and nd.prompt:
                prompt = nd.prompt[0]
            if help_text is None and nd.help:
                help_text = nd.help
        defaults = [str(e) for e, _c in s.defaults]
        sel = []
        for e, cond in s.selects:
            sel.append(str(e))
        choice = None
        if s.choice is not None:
            choice = s.choice.name or ("<choice %s>" % s.choice.nodes[0].filename)
        f0 = nodes[0] if nodes else None
        rec = {"name": s.name, "type": tmap.get(s.type), "prompt": prompt,
               "default": defaults[0] if defaults else None, "defaults": defaults,
               "depends_on": str(s.direct_dep) if s.direct_dep is not None else None,
               "select": sel[:20], "choice": choice,
               "defined_at": "%s:%s" % (f0.filename if f0 else None, f0.linenr if f0 else None),
               "help": help_text.strip() if help_text else None,
               "help_len": len(help_text.strip()) if help_text else 0,
               "modules": s.str_value if s.type in (kconfiglib.BOOL, kconfiglib.TRISTATE) else None}
        syms.append(rec)
    syms.sort(key=lambda r: r["name"])
    doc = {"schema": "kconfig-db/v1", "kernel_version": KVER, "kconfiglib": kconfiglib.VERSION,
           "kconfig_files": n_files, "keyword_shim": shim, "symbols": syms}
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(doc, fh, separators=(",", ":"), ensure_ascii=False)
    return doc


def fetch(release: str = RELEASE) -> dict:
    d = source_dir(SID, release)
    rec = stage_url(SID, release, "linux-%s.tar.xz" % KVER, URL, timeout=2400)
    tarball = os.path.join(d, "linux-%s.tar.xz" % KVER)
    dump_path = os.path.join(d, "kconfig-db.json")
    doc = build_dump(tarball, dump_path)
    files = [rec, {"name": "kconfig-db.json", "url": "derived from %s" % URL, "path": rel(dump_path),
                   "sha256": sha256_file(dump_path), "bytes": os.path.getsize(dump_path), "origin": "derived"}]
    man = build_manifest(SPEC, files, URL_NOTE, release=release, subject_policy=POLICY,
                         extra=dict(EXTRA, kconfig_files=doc["kconfig_files"], symbols=len(doc["symbols"]),
                                    kconfiglib=doc["kconfiglib"], kconfig_extract_dir=SRC_DIR))
    save_manifest(SID, release, man)
    return man


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    dp = os.path.join(d, "kconfig-db.json")
    doc = json.load(open(dp, encoding="utf-8"))
    isha = [f["sha256"] for f in man["files"] if f["name"] == "kconfig-db.json"][0]
    irel = rel(dp)
    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "dump": irel, "kernel_version": KVER})
    n_type = n_def = n_help = n_prompt = 0
    for i, s in enumerate(doc["symbols"]):
        subj = "knob:kconfig:%s" % s["name"]
        bq = {"domain": "kconfig", "family_domain": "kconfig", "kernel_version": KVER, "symbol": s["name"]}
        if s["type"]:
            n_type += 1
            r = anchor(irel, isha, pointer="/symbols/%d/type" % i, kind="derived-record", note=s["defined_at"])
            a.emit(subj, "has_type", s["type"], "text", r, "extracted", 0.85, dict(bq, field="type"))
        if s["default"] is not None:
            n_def += 1
            r = anchor(irel, isha, pointer="/symbols/%d/default" % i, kind="derived-record", note=s["defined_at"])
            a.emit(subj, "has_default", s["default"], "text", r, "extracted", 0.85,
                   dict(bq, field="default", depends_on=s["depends_on"], conditional=len(s["defaults"]) > 1))
        if s["help"]:
            n_help += 1
            r = anchor(irel, isha, pointer="/symbols/%d/help" % i, kind="derived-record", note=s["defined_at"])
            a.emit(subj, "has_description", s["help"], "text", r, "extracted", 0.85,
                   dict(bq, field="help", defined_at=s["defined_at"], lang="en", source="Linux kernel Kconfig"))
        if s["prompt"]:
            n_prompt += 1
            r = anchor(irel, isha, pointer="/symbols/%d/prompt" % i, kind="derived-record", note=s["defined_at"])
            a.emit(subj, "has_summary", s["prompt"], "text", r, "extracted", 0.8, dict(bq, field="prompt"))
        r = anchor(irel, isha, pointer="/symbols/%d" % i, kind="derived-record", note="kconfig-db.json symbols[%d]" % i)
        a.emit(subj, "has_field", {"field": "kconfig_record", "name": s["name"], "type": s["type"],
                                   "prompt": s["prompt"], "defaults": s["defaults"], "depends_on": s["depends_on"],
                                   "select": s["select"], "choice": s["choice"], "defined_at": s["defined_at"],
                                   "help_len": s["help_len"], "kernel_version": KVER},
               "record", r, "extracted", 0.85, dict(bq, field="kconfig_record"))
    extra = {"kernel_version": KVER, "kconfiglib": doc["kconfiglib"], "kconfig_files": doc["kconfig_files"],
             "keyword_shim": doc.get("keyword_shim"), "symbols": len(doc["symbols"]), "with_type": n_type,
             "with_default": n_def, "with_help": n_help, "with_prompt": n_prompt,
             "dump": {"file": irel, "sha256": isha, "bytes": os.path.getsize(dp)}}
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
                                                          "by_status", "subjects", "conflicts", "extra", "seconds")},
                     indent=1)[:2500])
