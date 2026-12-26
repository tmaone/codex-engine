#!/usr/bin/env python3
"""adapters/appstream_dep11.py — T7 adapter: AppStream DEP-11 catalogs → `pkg_desc` (2-R66c).

Sources (arm64, matching the debian-13 / ubuntu-26.04 snapshots):
  Debian trixie   main, contrib, non-free            dists/trixie/<c>/dep11/Components-arm64.yml.gz
  Ubuntu resolute main, universe, multiverse, restricted  dists/resolute/<c>/dep11/Components-arm64.yml.gz

DEP-11 is a multi-document YAML stream: the first document is the header (File: DEP-11, Origin:
debian-trixie-main, …), every following document is one software component:

    Type: desktop-application
    ID: freedv.desktop
    Package: freedv
    Name: {C: FreeDV, …}
    Summary: {C: Digital Voice mode for HF Radio, …}
    Description: {C: '<p>…</p>', de: …, …}

Mapping:
  package:dpkg:<Package>  pkg_desc  <long description of the C locale, tags stripped, entities
                                      unescaped, paragraphs kept>   (vtype text)
      qualifiers: family, manager dpkg, name, component, app_id, app_type, field (description |
      summary), lang, summary (the C one-line summary), appstream_ids (all components of the
      package), catalog
      one claim per (family, package): if several components share a package the longest
      description wins; Summary is used (field: summary) only when no component has a
      Description.  The long description is an *alternate* of the T4 `pkg_desc` (the dpkg
      Status short description): a differing value is recorded `conflict` by the conflict rule
      (the T4 claim stays active).
  Anchors: JSON pointer /docs/<i>/description into the derived `appstream-index.json`
  (deterministic: file order then document order), which also records the source file and the
  document index inside the YAML stream.
"""
from __future__ import annotations

import gzip
import html
import json
import os
import re

import yaml

try:  # libyaml C loader when present (10-20x faster on the 7 MB catalogs)
    from yaml import CSafeLoader as _Loader
except Exception:  # noqa: BLE001
    _Loader = yaml.SafeLoader

from common import (Adapter, LICENCES, RELEASE, anchor, build_manifest, load_manifest, package_subject, rel,
                    save_manifest, sha256_file, source_dir, stage_url)

SID = "appstream-dep11"
SPEC = LICENCES[SID]
POLICY = {"active_requires_existing": False, "active_prefixes": ["package:dpkg:"], "proposed_prefixes": []}

_U = "https://deb.debian.org/debian/dists/trixie/%s/dep11/Components-arm64.yml.gz"
_V = "http://archive.ubuntu.com/ubuntu/dists/resolute/%s/dep11/Components-arm64.yml.gz"
SPECS = [
    {"name": "debian-main-arm64.yml.gz", "url": _U % "main", "family": "debian", "component": "main"},
    {"name": "debian-contrib-arm64.yml.gz", "url": _U % "contrib", "family": "debian", "component": "contrib"},
    {"name": "debian-non-free-arm64.yml.gz", "url": _U % "non-free", "family": "debian", "component": "non-free"},
    {"name": "ubuntu-main-arm64.yml.gz", "url": _V % "main", "family": "ubuntu", "component": "main"},
    {"name": "ubuntu-universe-arm64.yml.gz", "url": _V % "universe", "family": "ubuntu", "component": "universe"},
    {"name": "ubuntu-multiverse-arm64.yml.gz", "url": _V % "multiverse", "family": "ubuntu",
     "component": "multiverse"},
    {"name": "ubuntu-restricted-arm64.yml.gz", "url": _V % "restricted", "family": "ubuntu",
     "component": "restricted"},
]
URL_NOTE = "DEP-11 Components-arm64.yml.gz: Debian trixie main/contrib/non-free + Ubuntu resolute main/universe/multiverse/restricted (2026-12-26)"
EXTRA = {"distros": {"debian": "trixie (13)", "ubuntu": "resolute (26.04)"}, "arch": "arm64",
         "components": ["debian:main", "debian:contrib", "debian:non-free", "ubuntu:main", "ubuntu:universe",
                        "ubuntu:multiverse", "ubuntu:restricted"]}

TAG = re.compile(r"<[^>]+>")
WS = re.compile(r"[ \t]+")
NL = re.compile(r"\n{3,}")


def clean(text: str) -> str:
    """HTML-ish AppStream description → plain text (paragraph breaks kept)."""
    if not text:
        return ""
    t = str(text)
    t = re.sub(r"(?i)</?(p|li|ul|ol|div|br)\b[^>]*>", "\n", t)
    t = TAG.sub("", t)
    t = html.unescape(t)
    t = "\n".join(WS.sub(" ", ln).strip() for ln in t.split("\n"))
    t = NL.sub("\n\n", t).strip()
    return t


def pick_loc(d, prefer=("C", "en", "en_US", "en-GB")):
    if not d:
        return None, None
    if isinstance(d, str):
        return "C", d
    for k in prefer:
        if k in d and d[k]:
            return k, d[k]
    for k in d:
        if d[k]:
            return k, d[k]
    return None, None


def fetch(release: str = RELEASE) -> dict:
    files = []
    for sp in SPECS:
        rec = stage_url(SID, release, sp["name"], sp["url"], timeout=2400)
        rec.update({"family": sp["family"], "component": sp["component"]})
        files.append(rec)
    man = build_manifest(SPEC, files, URL_NOTE, release=release, subject_policy=POLICY, extra=EXTRA)
    save_manifest(SID, release, man)
    return man


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    meta = {sp["name"]: sp for sp in SPECS}
    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "derived": ["appstream-index.json"]})
    docs = []
    per_file = {}
    best = {}          # (family, package) -> {"idx": i, "len": n, "ids": [...], "types": [...]}
    n_header = n_nopkg = n_notext = 0
    for f in man["files"]:
        fn = f["name"]
        if fn not in meta:
            continue
        sp = meta[fn]
        p = os.path.join(d, fn)
        n_docs = 0
        with gzip.open(p, "rt", encoding="utf-8", errors="replace") as fh:
            for j, doc in enumerate(yaml.load_all(fh, Loader=_Loader)):
                if not isinstance(doc, dict):
                    continue
                if j == 0 and ("File" in doc or "Origin" in doc):
                    n_header += 1
                    continue
                pkg = doc.get("Package") or doc.get("Name_pkg")
                n_docs += 1
                langd, desc = pick_loc(doc.get("Description"))
                langs, summ = pick_loc(doc.get("Summary"))
                if not pkg:
                    n_nopkg += 1
                    continue
                descp = clean(desc) if desc else ""
                if not descp and not summ:
                    n_notext += 1
                rec = {"family": sp["family"], "component": sp["component"], "package": pkg,
                       "app_id": doc.get("ID"), "app_type": doc.get("Type"),
                       "name": pick_loc(doc.get("Name"))[1], "summary": summ,
                       "description": descp, "description_lang": langd, "summary_lang": langs,
                       "description_len": len(descp), "catalog_file": fn, "catalog_doc": j}
                docs.append(rec)
                key = (sp["family"], pkg)
                b = best.get(key)
                score = len(descp)
                if b is None:
                    best[key] = {"idx": len(docs) - 1, "score": score, "ids": [doc.get("ID")],
                                 "types": [doc.get("Type")]}
                else:
                    if doc.get("ID") not in b["ids"]:
                        b["ids"].append(doc.get("ID"))
                        b["types"].append(doc.get("Type"))
                    if score > b["score"]:
                        b.update({"idx": len(docs) - 1, "score": score})
        per_file[fn] = {"docs": n_docs, "family": sp["family"], "component": sp["component"],
                        "sha256": f["sha256"], "bytes": f["bytes"]}
    index = {"schema": "appstream-index/v1", "source_id": SID, "release": release, "docs": docs}
    ip = os.path.join(d, "appstream-index.json")
    with open(ip, "w", encoding="utf-8") as fh:
        json.dump(index, fh, separators=(",", ":"), ensure_ascii=False)
    isha = sha256_file(ip)
    irel = rel(ip)

    n_desc = n_summ = 0
    for (fam, pkg), b in sorted(best.items()):
        rec0 = docs[b["idx"]]
        val = rec0["description"] or rec0["summary"] or ""
        if not val:
            continue
        field = "description" if rec0["description"] else "summary"
        if field == "description":
            n_desc += 1
        else:
            n_summ += 1
        anch = anchor(irel, isha, pointer="/docs/%d/%s" % (b["idx"], field), kind="derived-record",
                      note="%s doc %d" % (rec0["catalog_file"], rec0["catalog_doc"]))
        q = {"family": fam, "manager": "dpkg", "name": pkg, "component": rec0["component"], "field": field,
             "app_id": rec0["app_id"], "app_type": rec0["app_type"], "app_name": rec0["name"],
             "summary": rec0["summary"], "lang": rec0["description_lang"] or rec0["summary_lang"],
             "appstream_ids": b["ids"], "appstream_types": b["types"], "catalog": rec0["catalog_file"],
             "catalog_doc": rec0["catalog_doc"], "source": "AppStream DEP-11"}
        a.emit(package_subject("dpkg", pkg), "pkg_desc", val, "text", anch, "extracted", 0.8, q)
    extra = {"files": per_file, "docs_total": len(docs), "headers": n_header, "docs_without_package": n_nopkg,
             "docs_without_text": n_notext, "packages": len(best), "packages_description": n_desc,
             "packages_summary_only": n_summ,
             "packages_by_family": dict(sorted(__import__("collections").Counter(k[0] for k in best).items())),
             "index": {"file": irel, "sha256": isha, "docs": len(docs)},
             "subjects": {"package_dpkg_new_allowed_by_prefix": True}}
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
