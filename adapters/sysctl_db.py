#!/usr/bin/env python3
"""adapters/sysctl_db.py — T7 adapter: sysctl.guide / sysctl-list kernel sysctl database (2-R66c).

Source: `leommxj/sysctl-list` (the data behind https://sysctl.guide, Unlicense), a static
extraction of the Linux kernel `Documentation/` sysctl sections and of the kernel's sysctls
registration sites:

    data/generated/params/<name>.json   {name, namespace, versions: [{tag, docRefs: [{blob,
                                          heading, path}], sourceRefs: [{api, source_path, table}]}]}
    data/generated/blobs/<hash>.json    {"text": "<kernel doc prose of that heading>"}

1,284 parameters (1,554 doc blobs, kernel tags v2.6.11 … v6.19); 828 parameters have doc text,
456 have only a source registration (sourceRefs).

Mapping — subject `knob:sysctl:<name>` (protocol 28 §8 `<domain>:<key>`, domain `sysctl`):
  has_description  latest kernel version with doc text (blob of the first docRef), text
      qualifiers: kernel_version, doc_path, heading, namespace, lang, documented_in (versions)
  has_default  conservative extraction from the doc prose, when stated:
      `Default: <v>` (313) > `… (default)` line value (56) > `default value is <v>` (67)
      qualifiers: default_from ("doc-default-colon" | "doc-default-paren" | "doc-default-is"),
      evidence (the matched line), kernel_version; method extracted, confidence 0.6
  has_type  NOT emitted: the database carries no type field and the kernel prose does not
      state it structurally (a few stray `name - INTEGER` lines name other parameters).
  has_field record {field: "sysctl_record", namespace, documented, doc_path, heading,
      kernel_version, source_path, api, table, path_segments, versions_first, versions_last,
      has_source}  — one per knob (provenance of the registration site when no doc exists).
  Anchors: JSON pointer into the derived `sysctl-db-index.json`.

Licence: kernel Documentation prose is GPL-2.0 (kernel authors); the sysctl-list extraction is
Unlicense.  Text claims carry the GPL-2.0 claim licence and the doc path.
"""
from __future__ import annotations

import glob
import json
import os
import re
import subprocess
import urllib.request

from common import (Adapter, LICENCES, RELEASE, anchor, build_manifest, load_manifest, rel, save_manifest,
                    sha256_file, source_dir)

SID = "sysctl-db"
SPEC = LICENCES[SID]
POLICY = {"active_requires_existing": False, "active_prefixes": ["knob:sysctl:"], "proposed_prefixes": []}
REPO_URL = "https://github.com/leommxj/sysctl-list"
URL_NOTE = REPO_URL + " @ commit (data/generated: params/*.json, blobs/*.json) — sysctl.guide data"
EXTRA = {"repo": REPO_URL, "site": "https://sysctl.guide", "family_domain": "sysctl",
         "kernel_tags": "v2.6.11 … v6.19"}

DEF_COLON = re.compile(r"(?im)^\s*default(?:\s+value)?\s*:\s*(\S.*)$")
DEF_PAREN = re.compile(r"(?im)^.*?\(default\)")
DEF_IS = re.compile(r"(?i)default(?:\s+value)?\s+is\s+([^\s.,;)]+)")


def _commit() -> dict:
    cj = os.path.join(source_dir(SID), "repo-commit.json")
    if os.path.exists(cj):
        try:
            d = json.load(open(cj, encoding="utf-8"))
            return {"sha": d.get("sha"), "date": (d.get("commit") or {}).get("committer", {}).get("date")}
        except Exception:  # noqa: BLE001
            pass
    return {}


def fetch(release: str = RELEASE) -> dict:
    d = source_dir(SID, release)
    repo = os.path.join(d, "repo")
    if not os.path.isdir(os.path.join(repo, ".git")):
        subprocess.run(["git", "clone", "--depth", "1", REPO_URL, repo], check=True)
    files = []
    for name, sub in (("catalog.json", "data/generated/catalog.json"),
                      ("versions.json", "data/generated/versions.json"),
                      ("LICENSE", "LICENSE"), ("README.md", "README.md")):
        p = os.path.join(repo, sub)
        if os.path.exists(p):
            files.append({"name": name, "url": "%s/blob/main/%s" % (REPO_URL, sub), "path": rel(p),
                          "sha256": sha256_file(p), "bytes": os.path.getsize(p), "origin": "git-clone"})
    c = _commit()
    extra = dict(EXTRA, repo_commit=c.get("sha"), repo_commit_date=c.get("date"),
                 params=len(glob.glob(os.path.join(repo, "data/generated/params/*.json"))),
                 blobs=len(glob.glob(os.path.join(repo, "data/generated/blobs/*.json"))))
    man = build_manifest(SPEC, files, URL_NOTE, release=release, subject_policy=POLICY, extra=extra)
    save_manifest(SID, release, man)
    return man


def clean_doc(text: str) -> str:
    lines = [ln.rstrip() for ln in text.replace("\r", "").split("\n")]
    out = []
    for ln in lines:
        if ln.strip() and not ln.startswith("    "):     # kernel rst literal blocks keep 4-space indent
            ln = ln.lstrip()
        else:
            ln = ln.lstrip("\t")
            ln = re.sub(r"^\s{2,}", "  ", ln)
        out.append(ln)
    t = "\n".join(out)
    t = re.sub(r"\n{3,}", "\n\n", t).strip()
    return t


def extract_default(text: str):
    """Conservative default extraction → (value, source, evidence) or (None, None, None)."""
    m = DEF_COLON.search(text)
    if m:
        v = m.group(1).strip().rstrip(".")
        if 0 < len(v) <= 80:
            return v, "doc-default-colon", m.group(0).strip()[:160]
    for line in text.split("\n"):
        if "(default)" not in line:
            continue
        before = line.split("(default)", 1)[0]
        if " - " in before:
            before = before.split(" - ", 1)[0]
        toks = before.strip().split()
        if not toks or len(toks) > 3:
            continue
        first = toks[0].strip(",")
        if len(first) > 40 or (re.match(r"^[A-Za-z]", first) and len(toks) > 1):
            continue
        return first, "doc-default-paren", line.strip()[:160]
    m = DEF_IS.search(text)
    if m:
        v = m.group(1).strip().strip('"')
        if 0 < len(v) <= 60:
            return v, "doc-default-is", m.group(0)[:160]
    return None, None, None


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    R = os.path.join(d, "repo", "data", "generated")
    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "derived": ["sysctl-db-index.json"]})
    knobs = []
    st = {"params": 0, "with_doc": 0, "with_source": 0, "default": 0, "default_by": {},
          "doc_multi_version_search": 0, "max_doc_version": {}}
    for fn in sorted(glob.glob(os.path.join(R, "params", "*.json"))):
        p = json.load(open(fn, encoding="utf-8"))
        st["params"] += 1
        name, ns = p["name"], p.get("namespace")
        versions = p.get("versions") or []
        first, last = (versions[0]["tag"], versions[-1]["tag"]) if versions else (None, None)
        doc_v = None
        text = None
        for v in reversed(versions):
            if v.get("docRefs"):
                dr = v["docRefs"][0]
                bp = os.path.join(R, "blobs", dr["blob"] + ".json")
                if os.path.exists(bp):
                    text = clean_doc(json.load(open(bp, encoding="utf-8")).get("text") or "")
                    doc_v = v
                    break
        src = None
        for v in reversed(versions):
            if v.get("sourceRefs"):
                src = v["sourceRefs"][0]
                src = {"api": src.get("api"), "source_path": src.get("source_path"), "table": src.get("table"),
                       "path_segments": src.get("path_segments"), "data_symbol": src.get("data_symbol"),
                       "handler_symbol": src.get("handler_symbol")}
                break
        dv, dfrom, dev = extract_default(text) if text else (None, None, None)
        if text:
            st["with_doc"] += 1
            st["max_doc_version"][doc_v["tag"]] = st["max_doc_version"].get(doc_v["tag"], 0) + 1
            if doc_v["tag"] != last:
                st["doc_multi_version_search"] += 1
        if src:
            st["with_source"] += 1
        if dv:
            st["default"] += 1
            st["default_by"][dfrom] = st["default_by"].get(dfrom, 0) + 1
        knobs.append({"name": name, "namespace": ns, "kernel_version": doc_v["tag"] if doc_v else None,
                      "doc_path": doc_v["docRefs"][0].get("path") if doc_v else None,
                      "heading": doc_v["docRefs"][0].get("heading") if doc_v else None,
                      "n_doc_refs": len(doc_v["docRefs"]) if doc_v else 0,
                      "description": text, "default": dv, "default_from": dfrom, "default_evidence": dev,
                      "has_doc": bool(text), "has_source": bool(src), "source": src,
                      "versions_first": first, "versions_last": last, "n_versions": len(versions)})
    index = {"schema": "sysctl-db-index/v1", "source_id": SID, "release": release, "knobs": knobs,
             "repo_commit": man["inputs"].get("repo_commit")}
    ip = os.path.join(d, "sysctl-db-index.json")
    with open(ip, "w", encoding="utf-8") as fh:
        json.dump(index, fh, separators=(",", ":"), ensure_ascii=False)
    isha = sha256_file(ip)
    irel = rel(ip)

    for i, k in enumerate(knobs):
        subj = "knob:sysctl:%s" % k["name"]
        base_q = {"domain": "sysctl", "namespace": k["namespace"], "family_domain": "sysctl"}
        if k["description"]:
            rec = anchor(irel, isha, pointer="/knobs/%d/description" % i, kind="derived-record",
                         note="%s (%s)" % (k["doc_path"], k["kernel_version"]))
            a.emit(subj, "has_description", k["description"], "text", rec, "extracted", 0.8,
                   dict(base_q, kernel_version=k["kernel_version"], doc_path=k["doc_path"],
                        heading=k["heading"], lang="en", field="description",
                        source="Linux kernel Documentation via sysctl.guide"))
            if k["default"]:
                rec2 = anchor(irel, isha, pointer="/knobs/%d/default" % i, kind="derived-record",
                              note=k["default_evidence"])
                a.emit(subj, "has_default", k["default"], "text", rec2, "extracted", 0.6,
                       dict(base_q, kernel_version=k["kernel_version"], default_from=k["default_from"],
                            evidence=k["default_evidence"], field="default",
                            source="Linux kernel Documentation (regex extraction)"))
        rec3 = anchor(irel, isha, pointer="/knobs/%d" % i, kind="derived-record", note="sysctl-db-index.json knobs[%d]" % i)
        s = k["source"] or {}
        a.emit(subj, "has_field", {"field": "sysctl_record", "namespace": k["namespace"], "documented": k["has_doc"],
                                   "doc_path": k["doc_path"], "heading": k["heading"],
                                   "kernel_version": k["kernel_version"],
                                   "source_path": s.get("source_path"), "api": s.get("api"), "table": s.get("table"),
                                   "versions_first": k["versions_first"], "versions_last": k["versions_last"],
                                   "n_versions": k["n_versions"], "has_source": k["has_source"]},
               "record", rec3, "extracted", 0.8, dict(base_q, field="sysctl_record"))
    extra = {"params": st["params"], "with_doc": st["with_doc"], "with_source": st["with_source"],
             "default_extracted": st["default"], "default_by": st["default_by"],
             "doc_version_not_latest": st["doc_multi_version_search"],
             "doc_versions_used": dict(sorted(st["max_doc_version"].items())),
             "index": {"file": irel, "sha256": isha, "knobs": len(knobs)},
             "type_note": "has_type not emitted: the database carries no type field"}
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
