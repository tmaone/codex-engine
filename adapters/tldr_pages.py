#!/usr/bin/env python3
"""adapters/tldr_pages.py — T7 adapter: tldr-pages → has_example / intent_example / has_summary.

Source: tldr-pages/tldr, main at fetch time (tarball of the commit, sha256 in the manifest).
Pages under pages/<platform>/<name>.md.  Mapping rule (protocol 28 §6.2, mapped never merged):

  page name == program name in the pre-ingest ledger → claims on program:<family>:<name>
      for every family that holds the name, with the page the family's platform selects:
      common (any family) < linux (the 8 Linux families) < osx (macos) — the most specific
      page wins, so a family gets one page per name.
  name held by no family → ONE `proposed` claim on program:tldr:<name> (candidate subject,
      has_summary = the page description, example_count/first_example in the qualifiers).
  page on a platform no family of ours uses (windows, *bsd, android, dos, cisco-ios) and
      the name is ours but only that platform has it → skipped, counted.

Claims per (page, family):
  has_summary    text   the page description (first `> ` line that is not a meta line)
  has_example    record {page, platform, index, intent, command, title, language}   per example
  intent_example text   the example's intent sentence (qualifier: command, index)
"""
from __future__ import annotations

import collections
import json
import os
import re
import urllib.request

from common import (Adapter, LICENCES, RELEASE, TIER, anchor, build_manifest, ensure_extract,
                    jptr, load_manifest, now_iso, program_subject, proposed_program_subject, read_lines,
                    rel, save_manifest, sha256_file, source_dir, stage_url)

SID = "tldr"
SPEC = LICENCES[SID]
POLICY = {"active_requires_existing": True, "active_prefixes": [], "proposed_prefixes": ["program:tldr:"]}
MAPPED_PLATFORMS = ("common", "linux", "osx")
LINUX = ("alpine", "arch", "debian", "fedora", "gentoo", "nixos", "opensuse", "ubuntu")
FAMILY_PLATFORM = {f: "linux" for f in LINUX}
FAMILY_PLATFORM["macos"] = "osx"
META = re.compile(r"^(More information:|See also:|Note:|> Part of|Included in|> )")
PLATFORMS_ALL = ("common", "linux", "osx", "windows", "freebsd", "openbsd", "netbsd", "sunos",
                 "android", "dos", "cisco-ios")


def tldr_commit() -> str:
    req = urllib.request.Request("https://api.github.com/repos/tldr-pages/tldr/commits/main",
                                 headers={"User-Agent": "codex-engine-t7/1.0"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.load(r)["sha"]


def fetch(release: str = RELEASE) -> dict:
    """Stage the tarball of main (pinned by commit sha) and extract pages/."""
    d = source_dir(SID, release)
    man0 = load_manifest(SID, release)
    commit = (man0 or {}).get("inputs", {}).get("commit") or tldr_commit()
    url = "https://codeload.github.com/tldr-pages/tldr/tar.gz/%s" % commit
    name = "tldr-%s.tar.gz" % commit[:12]
    rec = stage_url(SID, release, name, url, cache_path=os.path.join(
        "/Users/mds/.hermes/cache/scratch", "tldr-pages-main-%s.tar.gz" % commit[:12]), note="tldr-pages main")
    rec["url"] = url
    pages_dir = ensure_extract(os.path.join(d, name), os.path.join(d, "pages"), subdir="pages")
    rec2 = {"name": "pages", "url": url, "path": rel(pages_dir), "sha256": rec["sha256"],
            "bytes": 0, "origin": "extracted", "note": "tarball extracted with top dir stripped"}
    files = [rec, rec2]
    manifest = build_manifest(SPEC, files, url, release=release, subject_policy=POLICY,
                              extra={"commit": commit, "upstream": "https://github.com/tldr-pages/tldr",
                                     "page_count": count_pages(pages_dir)})
    save_manifest(SID, release, manifest)
    return manifest


def count_pages(pages_dir: str) -> int:
    n = 0
    for p in PLATFORMS_ALL:
        pd = os.path.join(pages_dir, p)
        if os.path.isdir(pd):
            n += sum(1 for f in os.listdir(pd) if f.endswith(".md"))
    return n


def parse_page(path: str) -> dict:
    """Title, description (`> ` lines before the first example, meta lines excluded), examples."""
    lines = read_lines(path)
    title, summary_lines, examples, cur = None, [], [], None
    for i, l in enumerate(lines, 1):
        if l.startswith("# ") and title is None:
            title = l[2:].strip()
        elif l.startswith("> ") and not examples and cur is None:
            t = l[2:].strip()
            if t.startswith(("More information:", "See also:", "Note:", "Part of", "Included in")):
                continue
            summary_lines.append((i, t))
        elif l.startswith("- "):
            cur = {"index": len(examples), "line": i, "intent": l[2:].strip().rstrip(":").strip()}
        elif l.startswith("`") and cur is not None:
            cur["command"] = l.strip().strip("`")
            cur["command_line"] = i
            examples.append(cur)
            cur = None
    text = " ".join(t for _, t in summary_lines).strip() or (title or "")
    return {"title": title, "summary": text, "summary_line": summary_lines[0][0] if summary_lines else 1,
            "examples": examples, "lines": len(lines)}


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    tar_name = [f["name"] for f in man["files"] if f["name"].endswith(".tar.gz")][0]
    tar_sha = [f["sha256"] for f in man["files"] if f["name"].endswith(".tar.gz")][0]
    pages_dir = os.path.join(d, "pages")
    if not os.path.exists(pages_dir):
        ensure_extract(os.path.join(d, tar_name), pages_dir, subdir="pages")

    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "commit": man["inputs"].get("commit")})
    progs = a.program_universe()
    name_fams = collections.defaultdict(set)
    for fam, names in progs.items():
        for n in names:
            name_fams[n].add(fam)

    # parse every applicable page once; other platforms only for the proposed names
    pages = {"common": {}, "linux": {}, "osx": {}}
    other_pages = {}
    n_files = 0
    platform_files = collections.Counter()
    for plat in PLATFORMS_ALL:
        pd = os.path.join(pages_dir, plat)
        if not os.path.isdir(pd):
            continue
        for fn in sorted(os.listdir(pd)):
            if not fn.endswith(".md"):
                continue
            n_files += 1
            platform_files[plat] += 1
            name = fn[:-3]
            if plat in pages:
                pages[plat][name] = fn
            elif name not in other_pages:
                other_pages[name] = (plat, fn)

    n_pages_mapped = 0
    n_platform_skipped = 0
    fam_hits = collections.Counter()
    used_pages = set()
    for plat, table in pages.items():
        for name in sorted(table):
            fams = name_fams.get(name)
            if not fams:
                continue
            fn = table[name]
            path = os.path.join(pages_dir, plat, fn)
            rp = rel(path)
            sha = sha256_file(path)
            pg = parse_page(path)
            targets = []
            for fam in sorted(fams):
                fp = FAMILY_PLATFORM.get(fam, "linux")
                # most specific page for this family: platform page if it exists, else common
                if plat == "common" and fp in pages and name in pages[fp]:
                    continue  # a platform-specific page exists for this family → it wins
                if plat != "common" and fp != plat:
                    continue
                targets.append(fam)
            if not targets:
                n_platform_skipped += 1
                continue
            used_pages.add((plat, name))
            n_pages_mapped += 1
            for fam in targets:
                fam_hits[fam] += 1
                subj = program_subject(fam, name)
                q = {"family": fam, "page": name, "platform": plat, "language": "en"}
                if pg["summary"]:
                    a.emit(subj, "has_summary", pg["summary"], "text",
                           anchor(rp, sha, line=pg["summary_line"], pointer="summary"),
                           "extracted", 0.8, dict(q, field="summary", alternate=True))
                for ex in pg["examples"]:
                    eq = dict(q, index=ex["index"])
                    a.emit(subj, "has_example",
                           {"page": name, "platform": plat, "index": ex["index"], "intent": ex["intent"],
                            "command": ex["command"], "title": pg["title"], "language": "en"},
                           "record", anchor(rp, sha, line=ex["line"], end_line=ex["command_line"],
                                            pointer="examples[%d]" % ex["index"]),
                           "extracted", 0.8, eq)
                    a.emit(subj, "intent_example", ex["intent"], "text",
                           anchor(rp, sha, line=ex["line"], pointer="examples[%d].intent" % ex["index"]),
                           "extracted", 0.8, dict(eq, command=ex["command"]))

    # names no family holds → proposed (one claim per name, the page with the best platform)
    n_unmapped_names = 0
    pref_order = {"common": 0, "linux": 1, "osx": 2}
    names_all = set()
    for table in pages.values():
        names_all.update(table)
    for name in sorted(names_all):
        if name_fams.get(name):
            continue
        n_unmapped_names += 1
        cands = [(0 if plat in pref_order else 1, plat, table[name]) for plat, table in pages.items()
                 if name in table]
        if not cands:
            cands = [(2, other_pages[name][0], other_pages[name][1])]
        _, plat, fn = sorted(cands)[0]
        path = os.path.join(pages_dir, plat, fn)
        pg = parse_page(path)
        rp = rel(path)
        sha = sha256_file(path)
        a.unmapped.append(name)
        a.propose(proposed_program_subject("tldr", name), "has_summary", pg["summary"] or name, "text",
                  anchor(rp, sha, line=pg["summary_line"], pointer="summary"),
                  qualifiers={"namespace": "tldr", "page": name, "platform": plat, "language": "en",
                              "example_count": len(pg["examples"]),
                              "first_example": (pg["examples"][0]["command"] if pg["examples"] else None),
                              "candidate_match": [], "reason": "no family holds a program of this name"})

    extra = {"pages_total": n_files, "pages_mapped": n_pages_mapped,
             "page_family_pairs": sum(fam_hits.values()), "platform_skipped": n_platform_skipped,
             "names_total": len(names_all), "names_unmapped": n_unmapped_names,
             "names_mapped": len(names_all) - n_unmapped_names,
             "families": dict(fam_hits),
             "platform_files": dict(platform_files)}
    a.unmapped = sorted(a.unmapped)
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
                                                          "subjects", "unmapped_count", "conflicts")}, indent=1))
