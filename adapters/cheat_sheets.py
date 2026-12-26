#!/usr/bin/env python3
"""adapters/cheat_sheets.py — T7 adapter: cheat/cheatsheets → intent_example / has_example (2-R66d).

Source: cheat/cheatsheets (master tarball at a pinned commit), the community cheatsheet
repository of the `cheat` tool: one plain-text sheet per program at the repository root
(`git`, `tar`, `curl`, …; 275 sheets), optional YAML front matter (`tags:`, `syntax:`), then
`# description` blocks each followed by one or more command lines, with `# or:` alternatives.

Licence: **CC0-1.0** (`README.md` "Cheatsheets are licensed under Creative Commons CC0 1.0" and
`.github/LICENSE.txt`).  The 2-R46 plan listed this repository as MIT; the repository is CC0.

Mapping — see cheat_sheet_common.py: the invoked program (command word, else the sheet stem)
→ `program:<family>:<name>` for every family holding it: `intent_example` (the comment text)
and `has_example` (record).  Unmapped names → `proposed` `program:cheat-sheets:<name>`.
"""
from __future__ import annotations

import collections
import json
import os
import re

from common import (Adapter, LICENCES, RELEASE, build_manifest, ensure_extract, load_manifest, now_iso, rel,
                    save_manifest, sha256_file, source_dir, stage_url)
import cheat_sheet_common as CS
import intent_corpus as IC

SID = "cheat-sheets"
SPEC = LICENCES[SID]
POLICY = IC.policy(SID, propose=True)
REPO = "cheat/cheatsheets"
PINNED_COMMIT = "36bdb99dcfadde210503d8c2dcf94b34ee950e1d"   # master head 2022-12-17 (repo unchanged since)
MAC_SHEET = re.compile(r"(^|[-_])(osx|macos|darwin|mac)([-_]|$)", re.I)


def fetch(release: str = RELEASE) -> dict:
    d = source_dir(SID, release)
    man0 = load_manifest(SID, release)
    commit = (man0 or {}).get("inputs", {}).get("commit") or IC.github_head(REPO, "master") or PINNED_COMMIT
    url = "https://codeload.github.com/%s/tar.gz/%s" % (REPO, commit)
    name = "cheatsheets-%s.tar.gz" % commit[:12]
    rec = stage_url(SID, release, name, url, note="cheat/cheatsheets master tarball")
    rec["url"] = url
    sheets = ensure_extract(os.path.join(d, name), os.path.join(d, "sheets"))
    rec2 = {"name": "sheets", "url": url, "path": rel(sheets), "sha256": rec["sha256"], "bytes": 0,
            "origin": "extracted", "note": "tarball extracted with top dir stripped (%d files)" % count_sheets(sheets)}
    lic = os.path.join(sheets, ".github", "LICENSE.txt")
    files = [rec, rec2]
    if os.path.exists(lic):
        files.append({"name": "LICENSE.txt", "url": "https://github.com/%s/blob/%s/.github/LICENSE.txt" % (REPO, commit),
                      "path": rel(lic), "sha256": sha256_file(lic), "bytes": os.path.getsize(lic),
                      "origin": "extracted", "note": "CC0 1.0 Universal (licence text)"})
    manifest = build_manifest(SPEC, files, "https://github.com/%s" % REPO, release=release,
                              subject_policy=POLICY,
                              extra={"commit": commit, "upstream": "https://github.com/%s" % REPO,
                                     "sheets": count_sheets(sheets), "licence_file": ".github/LICENSE.txt (CC0 1.0)",
                                     "licence_note": "2-R46 plan said MIT; the repo README + LICENSE.txt say CC0-1.0"})
    save_manifest(SID, release, manifest)
    return manifest


def list_sheets(sheets_dir: str) -> tuple[list[str], list[str]]:
    """Top-level sheet files (no dirs, no dotfiles) and the skipped directory names."""
    names, skipped = [], []
    for fn in sorted(os.listdir(sheets_dir)):
        p = os.path.join(sheets_dir, fn)
        if os.path.isdir(p):
            skipped.append(fn)
        elif not fn.startswith("."):
            names.append(fn)
    return names, skipped


def count_sheets(sheets_dir: str) -> int:
    return len(list_sheets(sheets_dir)[0]) if os.path.isdir(sheets_dir) else 0


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    sheets_dir = os.path.join(d, "sheets")
    names, skipped_dirs = list_sheets(sheets_dir)

    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "commit": man.get("inputs", {}).get("commit")})
    nf = IC.name_families(a.program_universe())
    items, only, n_entries_lines = [], {}, collections.Counter()
    for name in names:
        p = os.path.join(sheets_dir, name)
        parsed = CS.parse_sheet(p, navi=False)
        items.append({"sheet": name, "stem": name, "rel": rel(p), "sha": sha256_file(p), "parsed": parsed})
        if MAC_SHEET.search(name):
            only[name] = ("macos",)
        n_entries_lines["lines"] += parsed["lines"]
        n_entries_lines["entries"] += len(parsed["entries"])
    res = CS.ingest_sheets(a, nf, items, SID, only_by_sheet=only)
    st, unmapped, stem_unmapped = res["st"], res["unmapped"], res["stem_unmapped"]

    def anchor_of(u):
        it = next(x for x in items if x["sheet"] == u["sheet"])
        return IC.example_anchor(it["rel"], it["sha"], u["line"], pointer="sheet[%d].command" % u["first_index"])

    n_prop = CS.propose_unmapped(a, SID, stem_unmapped, anchor_of)
    a.unmapped = sorted(unmapped)
    IC.write_unmapped(SID, release, res["unmapped_rows"])

    extra = {"sheets": len(items), "skipped_dirs": skipped_dirs, "lines": n_entries_lines["lines"],
             "entries": n_entries_lines["entries"], "entries_mapped": st["entries_mapped"],
             "entries_unmapped": st["entries_unmapped"], "intent_missing": st["intent_missing"],
             "entry_family_claims": st["entry_family"], "families": dict(res["fam_hits"]),
             "unmapped_names": len(unmapped),
             "unmapped_by_why": dict(collections.Counter(u["why"] for u in unmapped.values())),
             "proposed_sheets": n_prop, "proposed_names": sorted(stem_unmapped),
             "platform_scoped_sheets": sorted(only),
             "tags_seen": sum(1 for x in items if x["parsed"]["tags"])}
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
