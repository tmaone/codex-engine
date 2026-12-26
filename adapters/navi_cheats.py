#!/usr/bin/env python3
"""adapters/navi_cheats.py — T7 adapter: navi cheats (denisidoro/cheats) → intent_example / has_example (2-R66d).

Source: denisidoro/cheats (master tarball at a pinned commit), the community cheatsheet
repository of navi: 33 `*.cheat` files under topic directories (`code/git.cheat`,
`pkg_mgr/apt.cheat`, `os/osx.cheat`, …).  Sheet syntax: `% tag1, tag2` header, `# description`,
one or more command lines, `$ var: cmd` navi variable definitions (ignored), blank-line blocks.

Licence: **CC0-1.0** (LICENSE = CC0 1.0 Universal).  The navi tool itself is Apache-2.0 and is
not ingested.

Mapping — see cheat_sheet_common.py: the invoked program (command word, else the sheet stem)
→ `program:<family>:<name>` for every family that holds it: `intent_example` (the description)
and `has_example` (record with the sheet path).  `os/osx.cheat` is macOS-only: its entries are
restricted to the macos family.  Unmapped names → `proposed` `program:navi-cheats:<name>`.
"""
from __future__ import annotations

import collections
import json
import os

from common import (Adapter, LICENCES, RELEASE, build_manifest, ensure_extract, load_manifest, rel, save_manifest,
                    sha256_file, source_dir, stage_url)
import cheat_sheet_common as CS
import intent_corpus as IC

SID = "navi-cheats"
SPEC = LICENCES[SID]
POLICY = IC.policy(SID, propose=True)
REPO = "denisidoro/cheats"
PINNED_COMMIT = "1339965e9615ce00174cc308a41279d9c59aa75f"   # master head 2023-04-27 (repo unchanged since)
ONLY_BY_SHEET = {"os/osx.cheat": ("macos",)}


def cheat_files(sheets_dir: str) -> list[str]:
    out = []
    for dp, _dn, fn in os.walk(sheets_dir):
        for f in fn:
            if f.endswith(".cheat"):
                out.append(os.path.relpath(os.path.join(dp, f), sheets_dir))
    return sorted(out)


def fetch(release: str = RELEASE) -> dict:
    d = source_dir(SID, release)
    man0 = load_manifest(SID, release)
    commit = (man0 or {}).get("inputs", {}).get("commit") or IC.github_head(REPO, "master") or PINNED_COMMIT
    url = "https://codeload.github.com/%s/tar.gz/%s" % (REPO, commit)
    name = "navi-cheats-%s.tar.gz" % commit[:12]
    rec = stage_url(SID, release, name, url, note="denisidoro/cheats master tarball")
    rec["url"] = url
    sheets = ensure_extract(os.path.join(d, name), os.path.join(d, "sheets"))
    rec2 = {"name": "sheets", "url": url, "path": rel(sheets), "sha256": rec["sha256"], "bytes": 0,
            "origin": "extracted", "note": "tarball extracted with top dir stripped (%d .cheat files)" % len(cheat_files(sheets))}
    files = [rec, rec2]
    lic = os.path.join(sheets, "LICENSE")
    if os.path.exists(lic):
        files.append({"name": "LICENSE", "url": "https://github.com/%s/blob/%s/LICENSE" % (REPO, commit),
                      "path": rel(lic), "sha256": sha256_file(lic), "bytes": os.path.getsize(lic),
                      "origin": "extracted", "note": "CC0 1.0 Universal (licence text)"})
    manifest = build_manifest(SPEC, files, "https://github.com/%s" % REPO, release=release, subject_policy=POLICY,
                              extra={"commit": commit, "upstream": "https://github.com/%s" % REPO,
                                     "cheat_files": len(cheat_files(sheets)),
                                     "licence_file": "LICENSE (CC0 1.0)"})
    save_manifest(SID, release, manifest)
    return manifest


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    sheets_dir = os.path.join(d, "sheets")

    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "commit": man.get("inputs", {}).get("commit")})
    nf = IC.name_families(a.program_universe())
    items, stats = [], collections.Counter()
    for relsheet in cheat_files(sheets_dir):
        p = os.path.join(sheets_dir, relsheet)
        parsed = CS.parse_sheet(p, navi=True)
        items.append({"sheet": relsheet, "stem": os.path.basename(relsheet)[:-6], "rel": rel(p),
                      "sha": sha256_file(p), "parsed": parsed})
        stats["lines"] += parsed["lines"]
        stats["entries"] += len(parsed["entries"])
        stats["tags"] += 1 if parsed["tags"] else 0
    res = CS.ingest_sheets(a, nf, items, SID, only_by_sheet=ONLY_BY_SHEET)
    st, unmapped, stem_unmapped = res["st"], res["unmapped"], res["stem_unmapped"]

    def anchor_of(u):
        it = next(x for x in items if x["sheet"] == u["sheet"])
        return IC.example_anchor(it["rel"], it["sha"], u["line"], pointer="sheet[%d].command" % u["first_index"])

    n_prop = CS.propose_unmapped(a, SID, stem_unmapped, anchor_of)
    a.unmapped = sorted(unmapped)
    IC.write_unmapped(SID, release, res["unmapped_rows"])

    extra = {"sheets": len(items), "lines": stats["lines"], "entries": stats["entries"],
             "entries_mapped": st["entries_mapped"], "entries_unmapped": st["entries_unmapped"],
             "intent_missing": st["intent_missing"], "entry_family_claims": st["entry_family"],
             "families": dict(res["fam_hits"]), "unmapped_names": len(unmapped),
             "unmapped_by_why": dict(collections.Counter(u["why"] for u in unmapped.values())),
             "proposed_sheets": n_prop, "proposed_names": sorted(stem_unmapped),
             "platform_scoped_sheets": dict(ONLY_BY_SHEET), "sheets_with_tags": stats["tags"]}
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
                                                          "by_status", "subjects", "conflicts", "extra",
                                                          "seconds")}, indent=1)[:3000])
