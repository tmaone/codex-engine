#!/usr/bin/env python3
"""adapters/homebrew.py — T7 adapter: Homebrew API formula.json + cask.json → package claims.

  package:brew:<name>          formula.json  (8,803 formulas)
      pkg_desc        desc                         text
      pkg_caveats     caveats                      text   (only the 545 non-empty)
      has_version     versions.stable              text
      has_licence     license                      text   (SPDX expression of the formula)
      has_homepage    homepage                     text
      requires        dependencies (list of package:brew:<dep> refs)   qualifier kind=runtime
  package:brew-cask:<token>    cask.json     (7,967 casks)
      pkg_desc, pkg_caveats (caveats), has_version (version), has_homepage (homepage),
      requires        depends_on.formula / depends_on.cask refs          qualifier kind=depends_on
      (the cask API has no licence field; count reported as 0)

Anchors: JSON pointer into the staged file (/<index>/<field>), sha256 of the file.
Conflict check: pkg_desc / pkg_caveats already held by the T4 package manifest for the
host-installed brew packages → same value counts as agreement, a different value is kept as
status `conflict` (the 2-R46/Homebrew API desc vs `brew info` desc).
"""
from __future__ import annotations

import json
import os

from common import (Adapter, CACHE, LICENCES, RELEASE, anchor, build_manifest, jptr, load_manifest,
                    package_subject, rel, save_manifest, source_dir, stage_url)

SID = "homebrew"
SPEC = LICENCES[SID]
POLICY = {"active_requires_existing": False,
          "active_prefixes": ["package:brew:", "package:brew-cask:"], "proposed_prefixes": []}
FILES = [
    ("formula.json", "https://formulae.brew.sh/api/formula.json", "formula.json"),
    ("cask.json", "https://formulae.brew.sh/api/cask.json", "cask.json"),
]


def fetch(release: str = RELEASE) -> dict:
    files = []
    for name, url, cname in FILES:
        rec = stage_url(SID, release, name, url, cache_path=os.path.join(CACHE, cname),
                        note="Homebrew API; 2-R46 cache reused when sha identical")
        files.append(rec)
    man = build_manifest(SPEC, files, [f[1] for f in FILES], release=release, subject_policy=POLICY,
                         extra={"api": "https://formulae.brew.sh/api", "cached_from": "2-R46 (~/.hermes/cache/scratch)"})
    save_manifest(SID, release, man)
    return man


def _ptr(rec: dict, *extra):
    return jptr(*rec["_idx"], *extra)


def _add_common(a: Adapter, subj: str, rec: dict, q: dict, rp: str, sha: str):
    """pkg_desc, pkg_caveats, has_version, has_licence, has_homepage for one package record."""
    i = rec["_idx"]
    if rec.get("desc"):
        a.emit(subj, "pkg_desc", rec["desc"], "text", anchor(rp, sha, pointer=_ptr(rec, "desc")),
               "verbatim", 0.9, dict(q, field="desc"))
    if isinstance(rec.get("caveats"), str) and rec["caveats"].strip():
        a.emit(subj, "pkg_caveats", rec["caveats"], "text", anchor(rp, sha, pointer=_ptr(rec, "caveats")),
               "verbatim", 0.9, dict(q, field="caveats"))
    ver = rec.get("version") or (rec.get("versions") or {}).get("stable")
    if ver:
        ptr = _ptr(rec, "version") if rec.get("version") else _ptr(rec, "versions", "stable")
        a.emit(subj, "has_version", str(ver), "text", anchor(rp, sha, pointer=ptr),
               "verbatim", 0.9, dict(q, field="stable_version", ecosystem="homebrew"))
    if isinstance(rec.get("license"), str) and rec["license"].strip():
        a.emit(subj, "has_licence", rec["license"], "text",
               anchor(rp, sha, pointer=_ptr(rec, "license")), "verbatim", 0.9,
               dict(q, field="license", ecosystem="homebrew"))
    if rec.get("homepage"):
        a.emit(subj, "has_homepage", rec["homepage"], "text",
               anchor(rp, sha, pointer=_ptr(rec, "homepage")), "verbatim", 0.9,
               dict(q, field="homepage", ecosystem="homebrew"))


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    fsha = {f["name"]: f["sha256"] for f in man["files"]}
    rp_formula, rp_cask = rel(os.path.join(d, "formula.json")), rel(os.path.join(d, "cask.json"))
    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "files": ["formula.json", "cask.json"]})
    formulas = json.load(open(os.path.join(d, "formula.json"), encoding="utf-8"))
    casks = json.load(open(os.path.join(d, "cask.json"), encoding="utf-8"))

    n_cave, n_dep = 0, 0
    for i, rec in enumerate(formulas):
        rec["_idx"] = (i,)
        name = rec.get("name") or rec.get("full_name")
        subj = package_subject("brew", name)
        q = {"ecosystem": "homebrew", "kind": "formula", "name": name,
             "deprecated": bool(rec.get("deprecated")), "disabled": bool(rec.get("disabled"))}
        _add_common(a, subj, rec, q, rp_formula, fsha["formula.json"])
        deps = rec.get("dependencies") or []
        if deps:
            n_dep += 1
            a.emit(subj, "requires", [package_subject("brew", d) for d in deps], "list",
                   anchor(rp_formula, fsha["formula.json"], pointer=jptr(i, "dependencies")),
                   "mapped", 0.9, dict(q, field="dependencies", kind="runtime"))
    n_cask_cave = 0
    for i, rec in enumerate(casks):
        rec["_idx"] = (i,)
        token = rec.get("token") or rec.get("full_token")
        subj = package_subject("brew-cask", token)
        q = {"ecosystem": "homebrew", "kind": "cask", "name": token,
             "deprecated": bool(rec.get("deprecated")), "disabled": bool(rec.get("disabled"))}
        _add_common(a, subj, rec, q, rp_cask, fsha["cask.json"])
        dep = rec.get("depends_on") or {}
        refs = []
        for k, mgr in (("formula", "brew"), ("cask", "brew-cask")):
            for x in (dep.get(k) or []):
                refs.append(package_subject(mgr, x))
        if refs:
            n_dep += 1
            a.emit(subj, "requires", sorted(set(refs)), "list",
                   anchor(rp_cask, fsha["cask.json"], pointer=jptr(i, "depends_on")),
                   "mapped", 0.9, dict(q, field="depends_on", kind="depends_on"))
    extra = {"formulas": len(formulas), "casks": len(casks),
             "formulas_with_caveats": sum(1 for r in formulas if isinstance(r.get("caveats"), str) and r["caveats"].strip()),
             "casks_with_caveats": sum(1 for r in casks if isinstance(r.get("caveats"), str) and r["caveats"].strip()),
             "requires_claims": n_dep,
             "formulas_with_dependencies": sum(1 for r in formulas if r.get("dependencies")),
             "casks_with_depends_on": sum(1 for r in casks if (r.get("depends_on") or {}).get("formula")
                                          or (r.get("depends_on") or {}).get("cask")),
             "formulas_with_license": sum(1 for r in formulas if r.get("license")),
             "casks_with_license_field": sum(1 for r in casks if r.get("license"))}
    info = a.finish(extra=extra)
    info["manifest"] = man
    info["extra"] = extra
    return info


def run(release: str = RELEASE) -> dict:
    if load_manifest(SID, release) is None:
        fetch(release)
    return ingest(release)


if __name__ == "__main__":
    r = run()
    print(json.dumps({k: v for k, v in r.items() if k in ("claims", "added", "duplicates", "by_predicate",
                                                          "subjects", "conflicts", "agreements")}, indent=1)[:3000])
