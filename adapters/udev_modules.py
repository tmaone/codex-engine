#!/usr/bin/env python3
"""adapters/udev_modules.py — T7 adapter: udev hwdb + modules.alias + modinfo (2-R66c).

Source: a capture from the `codex-debian-13` VM (Debian 13, kernel 6.12.122+deb13-cloud-arm64),
staged as `udev-capture.tar.gz` and extracted to `udev/`:

     udev/hwdb.d/*.hwdb            34 systemd hwdb text files (match pattern → properties)
     udev/modules.alias             2,634 `alias <pattern> <module>` lines (depmod)
     udev/modules.dep, modules.builtin.modinfo, module-names.txt (1,322 module names)
     udev/modinfo.txt               24,200 lines of `modinfo -k <kernel> <module>` output

Claims (device / module subjects, light best-effort):
  system:debian:module/<name>     has_description  modinfo `description`
                                  has_licence      modinfo `license` (the module's own licence)
                                  has_alias        list: modinfo `alias:` + modules.alias patterns
                                  has_field        record {field: "module_record", name, filename,
                                                   builtin, author, depends, vermagic, parms
                                                   [{name, description, type}], modinfo_aliases}
  system:debian:hwdb/<pattern>    has_field        record {field: "hwdb_record", pattern,
                                                   properties {KEY: VALUE}, file, line, device_class}
      The five vendor-name lookup tables (20-OUI, 20-pci-vendor-model, 20-usb-vendor-model,
      20-acpi-vendor, 20-bluetooth-vendor-product; 121,391 patterns) are *not* claimed — they map
      a vendor id to a display name, not device behaviour; they are counted in the report.
  Anchors: JSON pointers into the derived `udev-modules-index.json`.

Licence: systemd hwdb.d LGPL-2.1+, kernel module metadata GPL-2.0 (per-module licence in
has_licence); facts about the distribution.
"""
from __future__ import annotations

import json
import os
import re
import tarfile

from common import (Adapter, LICENCES, RELEASE, anchor, build_manifest, load_manifest, rel, save_manifest,
                    sha256_file, source_dir)

SID = "udev-modules"
SPEC = LICENCES[SID]
POLICY = {"active_requires_existing": False,
          "active_prefixes": ["system:debian:module/", "system:debian:hwdb/"], "proposed_prefixes": []}
VM = "codex-debian-13"
URL_NOTE = ("vm:%s: /usr/lib/udev/hwdb.d, /lib/modules/<kernel>/modules.alias, modinfo -k <kernel> for "
            "every module (Debian 13, arm64)" % VM)
EXTRA = {"vm": VM, "family": "debian", "snapshot": "debian-13-arm64-2026-12-26"}
VENDOR_TABLES = ("20-OUI.hwdb", "20-pci-vendor-model.hwdb", "20-usb-vendor-model.hwdb",
                 "20-acpi-vendor.hwdb", "20-bluetooth-vendor-product.hwdb")


def fetch(release: str = RELEASE) -> dict:
    d = source_dir(SID, release)
    tgz = os.path.join(d, "udev-capture.tar.gz")
    udev = os.path.join(d, "udev")
    if not os.path.exists(tgz):
        raise RuntimeError("udev-capture.tar.gz is not staged: capture it from the %s VM "
                           "(scripts in 2-R66c §Reproduce: hwdb.d, modules.alias, modinfo dump)" % VM)
    if not os.path.isdir(udev):
        with tarfile.open(tgz, "r:gz") as tf:
            tmp = udev + ".part"
            try:
                tf.extractall(tmp, filter="data")
            except TypeError:  # python < 3.12
                tf.extractall(tmp)
            os.replace(os.path.join(tmp, "r66c_udev"), udev)
            rest = os.listdir(tmp)
            for fn in rest:
                os.remove(os.path.join(tmp, fn))
            if not rest:
                os.rmdir(tmp)
    files = [{"name": "udev-capture.tar.gz", "url": "vm:%s" % VM, "path": rel(tgz), "sha256": sha256_file(tgz),
              "bytes": os.path.getsize(tgz), "origin": "vm-copy"}]
    for root, _dirs, fns in os.walk(udev):
        for fn in sorted(fns):
            p = os.path.join(root, fn)
            r = rel(p)
            files.append({"name": r.split("udev/", 1)[-1], "url": "vm:%s:%s" % (VM, r), "path": r,
                          "sha256": sha256_file(p), "bytes": os.path.getsize(p), "origin": "vm-copy"})
    kv = os.path.join(udev, "kernel-version.txt")
    kernel = open(kv).read().strip().split()[-1] if os.path.exists(kv) else None
    man = build_manifest(SPEC, files, URL_NOTE, release=release, subject_policy=POLICY,
                         extra=dict(EXTRA, kernel=kernel, files_count=len(files) - 1))
    save_manifest(SID, release, man)
    return man


# ------------------------------------------------------------------ parsers
def parse_modinfo(text: str):
    """modinfo output → list of records {name, filename, fields{...}, parms[], aliases[]}."""
    records = []
    cur = None
    last_key = None
    for line in text.split("\n"):
        if not line.strip() or line.startswith("==="):
            if line.startswith("===") and cur and cur.get("name"):
                records.append(cur)
                cur = None
            continue
        if ":" not in line or line[0].isspace():
            continue
        key, val = line.split(":", 1)
        key, val = key.strip(), val.strip()
        if key == "filename":
            if cur and cur.get("name"):
                records.append(cur)
            cur = {"name": None, "filename": val, "fields": {}, "parms": [], "aliases": []}
            last_key = key
            continue
        if cur is None:
            continue
        if key == "name":
            if cur.get("name") and cur["name"] != val:
                records.append(cur)
                cur = {"name": None, "filename": cur["filename"], "fields": {}, "parms": [], "aliases": []}
            cur["name"] = val
        elif key == "alias":
            if val not in cur["aliases"]:
                cur["aliases"].append(val)
        elif key == "parm":
            m = re.match(r"^([^:]+):(.*?)(?:\s+\(([^)]*)\))?$", val)
            if m:
                cur["parms"].append({"name": m.group(1).strip(), "description": (m.group(2) or "").strip(),
                                     "type": (m.group(3) or "").strip() or None})
            last_key = key
            continue
        else:
            if key in cur["fields"]:
                if isinstance(cur["fields"][key], list):
                    cur["fields"][key].append(val)
                else:
                    cur["fields"][key] = [cur["fields"][key], val]
            else:
                cur["fields"][key] = val
        last_key = key
    if cur and cur.get("name"):
        records.append(cur)
    return records


def parse_hwdb(path: str):
    """hwdb text → list of (pattern, properties, line_no); pending match lines share the block."""
    out = []
    pending = []          # [(pattern, line_no)]
    block = {}
    with open(path, encoding="utf-8", errors="replace") as fh:
        for ln, raw in enumerate(fh, 1):
            line = raw.rstrip("\n")
            if not line.strip():
                for p, l0 in pending:
                    if block:
                        out.append((p, dict(block), l0))
                pending, block = [], {}
                continue
            if line.lstrip().startswith("#"):
                continue
            if line[0] in " \t":
                s = line.strip()
                if "=" in s and pending:
                    k, v = s.split("=", 1)
                    block[k.strip()] = v.strip()
            else:
                if pending and block:
                    for p, l0 in pending:
                        out.append((p, dict(block), l0))
                    pending, block = [], {}
                pending.append((line.strip(), ln))
    for p, l0 in pending:
        if block:
            out.append((p, dict(block), l0))
    return out


def _sanitize(pattern: str) -> str:
    return re.sub(r"\s+", "_", pattern.strip())


# ------------------------------------------------------------------ ingest
def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    udev = os.path.join(d, "udev")
    kv = os.path.join(udev, "kernel-version.txt")
    kernel = open(kv).read().strip().split()[-1] if os.path.exists(kv) else None
    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "derived": ["udev-modules-index.json"], "kernel": kernel})
    modinfo_p = os.path.join(udev, "modinfo.txt")
    recs = parse_modinfo(open(modinfo_p, encoding="utf-8", errors="replace").read())

    # modules.alias: pattern → module
    alias_by_mod: dict = {}
    n_alias_lines = 0
    ap = os.path.join(udev, "modules.alias")
    if os.path.exists(ap):
        for line in open(ap, encoding="utf-8", errors="replace"):
            if not line.startswith("alias "):
                continue
            parts = line.split()
            if len(parts) >= 3:
                n_alias_lines += 1
                alias_by_mod.setdefault(parts[2], []).append(parts[1])

    modules = {}
    for r in recs:
        name = r["name"]
        f = r["fields"]
        desc = f.get("description")
        if isinstance(desc, list):
            desc = desc[0]
        lic = f.get("license")
        if isinstance(lic, list):
            lic = lic[0]
        author = f.get("author")
        if isinstance(author, list):
            author = author[0]
        builtin = (r["filename"] == "(builtin)")
        m = {"name": name, "filename": r["filename"], "builtin": builtin, "description": desc,
             "license": lic, "author": author, "depends": f.get("depends") or "",
             "vermagic": f.get("vermagic"), "parms": r["parms"], "modinfo_aliases": r["aliases"],
             "alias_count": len(r["aliases"]) + len(alias_by_mod.get(name, [])),
             "depmod_aliases": alias_by_mod.get(name, [])}
        prev = modules.get(name)
        if prev is None or (not prev.get("description") and desc):
            modules[name] = m

    # hwdb
    hwdb = []
    excluded = {}
    hwdb_dir = os.path.join(udev, "hwdb.d")
    for fn in sorted(os.listdir(hwdb_dir)):
        if not fn.endswith(".hwdb"):
            continue
        p = os.path.join(hwdb_dir, fn)
        entries = parse_hwdb(p)
        if fn in VENDOR_TABLES:
            excluded[fn] = {"patterns": len(entries), "sha256": sha256_file(p)}
            continue
        for pat, props, line in entries:
            hwdb.append({"pattern": pat, "subject_key": _sanitize(pat), "properties": props, "file": fn,
                         "line": line, "device_class": pat.split(":", 1)[0] if ":" in pat else None})

    index = {"schema": "udev-modules-index/v1", "source_id": SID, "release": release, "kernel": kernel,
             "modules": [modules[k] for k in sorted(modules)], "hwdb": hwdb,
             "excluded_vendor_tables": excluded}
    ip = os.path.join(d, "udev-modules-index.json")
    with open(ip, "w", encoding="utf-8") as fh:
        json.dump(index, fh, separators=(",", ":"), ensure_ascii=False)
    isha = sha256_file(ip)
    irel = rel(ip)

    mods = index["modules"]
    for i, m in enumerate(mods):
        subj = "system:debian:module/%s" % m["name"]
        bq = {"family": "debian", "module": m["name"], "kernel": kernel, "builtin": m["builtin"]}
        if m["description"]:
            r = anchor(irel, isha, pointer="/modules/%d/description" % i, kind="derived-record", note=m["filename"])
            a.emit(subj, "has_description", m["description"], "text", r, "extracted", 0.8,
                   dict(bq, field="description", source="modinfo", lang="en"))
        if m["license"]:
            r = anchor(irel, isha, pointer="/modules/%d/license" % i, kind="derived-record", note=m["filename"])
            a.emit(subj, "has_licence", m["license"], "text", r, "extracted", 0.85, dict(bq, field="license"))
        aliases = sorted(set(m["modinfo_aliases"]) | set(m["depmod_aliases"]))
        if aliases:
            r = anchor(irel, isha, pointer="/modules/%d/alias_count" % i, kind="derived-record", note=m["filename"])
            a.emit(subj, "has_alias", aliases, "list", r, "extracted", 0.8,
                   dict(bq, field="alias", alias_count=len(aliases), modinfo=len(m["modinfo_aliases"]),
                        depmod=len(m["depmod_aliases"])))
        r = anchor(irel, isha, pointer="/modules/%d" % i, kind="derived-record", note="udev-modules-index.json modules[%d]" % i)
        a.emit(subj, "has_field", {"field": "module_record", "name": m["name"], "filename": m["filename"],
                                   "builtin": m["builtin"], "author": m["author"], "depends": m["depends"],
                                   "vermagic": m["vermagic"], "parms": m["parms"],
                                   "modinfo_aliases": m["modinfo_aliases"], "depmod_alias_count": len(m["depmod_aliases"]),
                                   "kernel": kernel},
               "record", r, "extracted", 0.8, dict(bq, field="module_record"))
    for j, h in enumerate(hwdb):
        subj = "system:debian:hwdb/%s" % h["subject_key"]
        r = anchor(irel, isha, pointer="/hwdb/%d" % j, kind="derived-record", note="%s:%d" % (h["file"], h["line"]))
        a.emit(subj, "has_field", {"field": "hwdb_record", "pattern": h["pattern"], "properties": h["properties"],
                                   "file": h["file"], "line": h["line"], "device_class": h["device_class"]},
               "record", r, "extracted", 0.8,
               {"family": "debian", "field": "hwdb_record", "file": h["file"], "line": h["line"],
                "device_class": h["device_class"], "property_count": len(h["properties"]), "source": "systemd hwdb.d"})
    extra = {"kernel": kernel, "modules": len(mods), "modules_builtin": sum(1 for m in mods if m["builtin"]),
             "modules_with_description": sum(1 for m in mods if m["description"]),
             "modules_with_license": sum(1 for m in mods if m["license"]),
             "modules_with_aliases": sum(1 for m in mods if m["alias_count"]),
             "module_aliases_total": sum(m["alias_count"] for m in mods),
             "modules_alias_lines": n_alias_lines, "modinfo_lines": sum(1 for _ in open(modinfo_p, encoding="utf-8", errors="replace")),
             "hwdb_records": len(hwdb), "hwdb_files": len(set(h["file"] for h in hwdb)),
             "hwdb_device_classes": dict(sorted(__import__("collections").Counter(h["device_class"] or "?"
                                                              for h in hwdb).items())),
             "hwdb_excluded_vendor_tables": excluded,
             "index": {"file": irel, "sha256": isha, "modules": len(mods), "hwdb": len(hwdb)}}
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
