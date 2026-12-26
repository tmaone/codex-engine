#!/usr/bin/env python3
"""adapters/common.py — external T7 adapter framework (protocol 28 §7, 2-R66a).

    source → adapter (fetch + normalise + snapshot hash + licence)
           → mapper   (records → candidate claims, entity resolution to subject ids)
           → validator(schema, anchor resolvable, licence, no invented subject)
           → ledger   (data/claims/<source_id>/<release>.jsonl, append-only)
           → views

One adapter per source (tldr_pages.py, homebrew.py, nix_options.py, ubuntu_cnf.py), run by
`adapters/run.py <source>`.  This module holds what they share:

  licences    LICENCES (the programme's licence ledger, one entry per source: licence, claim
              licence string written on every claim, redistribution, text fields that ship text)
  staging     data/sources/<source_id>/<release>/<file> (git-ignored raw cache) +
              data/sources/<source_id>/<release>/_manifest.json
              (source_id, url, sha256, licence, fetched_at, release, subject policy)
  mapper      subject-id builders of protocol 28 §8, anchors (file + sha256 + line/pointer),
              Adapter.emit → claimlib.Writer (append-only, idempotent on claim_id)
  conflicts   Adapter.emit marks a claim `conflict` (never overwritten) when another tier
              already holds a different value for the same (subject, predicate)
  validator   validate_source: schema, claim_id recompute, anchor (exists + sha + line +
              JSON-pointer / sqlite-row resolvable), licence, no invented subject
  ledger      data/sources/LICENCES.json + docs/2-research/data/program-surface/ADAPT-t7-*.json

Where T7 text is descriptive (has_example, intent_example, has_summary, has_description) the
claim is an *alternate* by definition (protocol 28 §3) and is never flagged conflict; the
conflict check runs on the fact predicates listed in CONFLICT_PREDICATES.
"""
from __future__ import annotations

import collections
import datetime
import hashlib
import json
import os
import re
import shutil
import sqlite3
import sys
import tarfile
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
if os.path.join(REPO, "claims") not in sys.path:
    sys.path.insert(0, os.path.join(REPO, "claims"))
import claimlib as L  # noqa: E402

SOURCES = os.path.join(REPO, "data", "sources")
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
RELEASE = "2026-12-26"
TIER = "T7"
CACHE = os.path.expanduser("~/.hermes/cache/scratch")
UA = "codex-engine-t7/1.0 (+2-R66a)"

# ------------------------------------------------------------------ licence ledger
# One entry per source.  `claim_licence` is the string written on every claim of the source
# (protocol 28 §3: the licence of that string); `licence` is the dataset-level statement.
LICENCES = {
    "tldr": {
        "source_id": "tldr", "tier": "T7",
        "licence": "CC-BY-SA-4.0 (page text, tldr-pages contributors); MIT (repository scripts)",
        "claim_licence": "CC-BY-SA-4.0 (tldr-pages page text, attribution: tldr-pages contributors)",
        "licence_url": "https://github.com/tldr-pages/tldr/blob/main/LICENSE.md",
        "redistribution": "allowed with attribution and share-alike on derived text; keep source_id "
                          "+ licence on every claim, carry attribution when text ships",
        "text_fields": ["has_example", "intent_example", "has_summary"],
        "attribution": "tldr-pages contributors (https://github.com/tldr-pages/tldr)",
    },
    "homebrew": {
        "source_id": "homebrew", "tier": "T7",
        "licence": "Homebrew API data (formula.json / cask.json, Homebrew project, BSD-2-Clause); "
                   "per-formula licence in the `has_licence` claim value",
        "claim_licence": "Homebrew API data (BSD-2-Clause); per-formula licence in claim value where present",
        "licence_url": "https://github.com/Homebrew/brew/blob/master/LICENSE.txt",
        "redistribution": "metadata facts clean; caveats are user-facing prose, attribute Homebrew; "
                          "each formula's own licence applies to the software, not to the metadata row",
        "text_fields": ["pkg_desc", "pkg_caveats"],
        "attribution": "Homebrew (https://formulae.brew.sh)",
    },
    "nix": {
        "source_id": "nix", "tier": "T7",
        "licence": "MIT (nixpkgs / nix-darwin / home-manager module options; anotherhadi/nix-json dump MIT)",
        "claim_licence": "MIT (nixpkgs/nix-darwin/home-manager module option metadata)",
        "licence_url": "https://github.com/NixOS/nixpkgs/blob/master/COPYING",
        "redistribution": "MIT: allowed with copyright + permission notice; option descriptions are "
                          "module-author prose, keep source_id + declaration path",
        "text_fields": ["has_description", "has_default", "has_example", "has_type"],
        "attribution": "NixOS/nixpkgs, nix-community/home-manager, LnL7/nix-darwin; dump anotherhadi/nix-json",
    },
    "carapace": {
        "source_id": "carapace", "tier": "T7",
        "licence": "MIT (carapace-sh/carapace-bin)",
        "claim_licence": "MIT (carapace-sh/carapace-bin completion spec, generated Go completer)",
        "licence_url": "https://github.com/carapace-sh/carapace-bin/blob/master/LICENSE",
        "redistribution": "MIT: allowed with copyright + permission notice; flag descriptions are "
                          "upstream prose, keep source_id + file anchor on every claim",
        "text_fields": ["has_description", "has_summary"],
        "attribution": "carapace-sh/carapace-bin (https://github.com/carapace-sh/carapace-bin)",
    },
    "fig": {
        "source_id": "fig", "tier": "T7",
        "licence": "MIT (withfig/autocomplete, archived 2025-05-05)",
        "claim_licence": "MIT (withfig/autocomplete Fig spec, src/*.ts)",
        "licence_url": "https://github.com/withfig/autocomplete/blob/master/LICENSE",
        "redistribution": "MIT: allowed with copyright + permission notice; flag descriptions are "
                          "spec-author prose, keep source_id + file anchor on every claim",
        "text_fields": ["has_description", "has_summary"],
        "attribution": "withfig/autocomplete (https://github.com/withfig/autocomplete)",
    },
    "ubuntu-cnf": {
        "source_id": "ubuntu-cnf", "tier": "T7",
        "licence": "GPL-3.0 (command-not-found tool + data generation, Ubuntu archive); the "
                   "command→package rows are facts",
        "claim_licence": "GPL-3.0 (Ubuntu command-not-found data; factual command→package rows)",
        "licence_url": "https://git.launchpad.net/command-not-found",
        "redistribution": "the database ships with Ubuntu under GPL-3.0; we ingest rows only, as "
                          "claims with pointer into commands.db (no redistribution of the DB)",
        "text_fields": [],
        "attribution": "Ubuntu archive / command-not-found (resolute, arm64)",
    },
    # ---------------------------------------------------------------- 2-R66c phase 3
    "debian-contents": {
        "source_id": "debian-contents", "tier": "T7",
        "licence": "Debian archive Contents index (facts: file path → package; no copyright asserted on the rows); "
                   "apt-file is GPL-2.0 (tool only, not shipped)",
        "claim_licence": "Debian archive Contents index facts (file path → package; no copyright asserted)",
        "licence_url": "https://www.debian.org/legal/licenses/",
        "redistribution": "the rows are facts; no text is copied; keep source_id + file + Contents row in the anchors",
        "text_fields": [],
        "attribution": "Debian archive (trixie main/contrib, Contents-arm64 + Contents-all)",
    },
    "ubuntu-contents": {
        "source_id": "ubuntu-contents", "tier": "T7",
        "licence": "Ubuntu archive Contents index (facts: file path → package; no copyright asserted on the rows)",
        "claim_licence": "Ubuntu archive Contents index facts (file path → package; no copyright asserted)",
        "licence_url": "https://ubuntu.com/legal/intellectual-property-policy",
        "redistribution": "the rows are facts; no text is copied; keep source_id + file + Contents row in the anchors",
        "text_fields": [],
        "attribution": "Ubuntu archive (resolute, Contents-arm64)",
    },
    "arch-files": {
        "source_id": "arch-files", "tier": "T7",
        "licence": "Arch Linux ARM .files databases (package file lists, desc: facts; per-package licence in the "
                   "`note`/record, software licences vary)",
        "claim_licence": "Arch Linux ARM .files database (package file list and desc; facts)",
        "licence_url": "https://archlinuxarm.org/",
        "redistribution": "file lists and package facts; no text is shipped; package licence stays with the package",
        "text_fields": [],
        "attribution": "Arch Linux ARM aarch64 (core, extra .files databases)",
    },
    "appstream-dep11": {
        "source_id": "appstream-dep11", "tier": "T7",
        "licence": "AppStream DEP-11 catalogs published by Debian and Ubuntu; per-component metadata is contributed "
                   "by each package's upstream (usually FSFAP / CC0-1.0 / MIT / permissive); catalog generator "
                   "appstream-generator is LGPL-2.1",
        "claim_licence": "AppStream DEP-11 catalog metadata (Debian/Ubuntu archive; per-package metadata licence)",
        "licence_url": "https://www.freedesktop.org/software/appstream/docs/",
        "redistribution": "long descriptions are upstream prose published in the archive metadata; keep source_id "
                          "+ component + app id on every claim; ship the attribution when text is shown",
        "text_fields": ["pkg_desc"],
        "attribution": "Debian trixie + Ubuntu resolute AppStream DEP-11 catalogs (arm64)",
    },
    "sysctl-db": {
        "source_id": "sysctl-db", "tier": "T7",
        "licence": "Unlicense (leommxj/sysctl-list, the data behind sysctl.guide) over Linux kernel Documentation "
                   "text (GPL-2.0, kernel authors)",
        "claim_licence": "GPL-2.0 (Linux kernel Documentation text via sysctl.guide data; repo Unlicense)",
        "licence_url": "https://github.com/leommxj/sysctl-list/blob/main/LICENSE",
        "redistribution": "kernel doc prose under GPL-2.0: copy with the licence + attribution; the sysctl-list "
                          "extraction is Unlicense; keep source_id + kernel doc path on every claim",
        "text_fields": ["has_description", "has_default"],
        "attribution": "leommxj/sysctl-list (sysctl.guide) over Linux kernel Documentation",
    },
    "kconfig-db": {
        "source_id": "kconfig-db", "tier": "T7",
        "licence": "GPL-2.0 (Linux kernel Kconfig symbols, prompts, defaults, help text); kconfiglib ISC (parser)",
        "claim_licence": "GPL-2.0 (Linux kernel Kconfig symbol metadata: type, default, help text)",
        "licence_url": "https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/tree/COPYING",
        "redistribution": "Kconfig help text is GPL-2.0 kernel source: copy with the licence + attribution; keep "
                          "source_id + symbol in every claim",
        "text_fields": ["has_description", "has_default", "has_type", "has_summary"],
        "attribution": "Linux kernel Kconfig tree (v6.18.71), parsed with kconfiglib",
    },
    "udev-modules": {
        "source_id": "udev-modules", "tier": "T7",
        "licence": "systemd hwdb.d (LGPL-2.1+, systemd contributors) + Linux kernel module metadata (GPL-2.0, "
                   "kernel; per-module licence in the has_licence claim); modules.alias is generated by depmod",
        "claim_licence": "Debian 13 systemd hwdb.d + Linux kernel module metadata (per-module licence in value)",
        "licence_url": "https://github.com/systemd/systemd/blob/main/LICENSE.LGPL2.1",
        "redistribution": "hwdb match lines and module metadata are facts about the distribution; keep source_id "
                          "+ file + line; the kernel's GPL-2.0 applies to module metadata strings",
        "text_fields": ["has_description"],
        "attribution": "Debian 13 (codex-debian-13 VM): /usr/lib/udev/hwdb.d, /lib/modules/*/modules.alias, modinfo",
    },
    # ---------------------------------------------------------------- 2-R66d phase 4
    # Intent / example corpora.  Every claim of these sources is a descriptive alternate
    # (intent_example / has_example, protocol 28 §3) and never a conflict candidate.
    "nl2bash": {
        "source_id": "nl2bash", "tier": "T7",
        "licence": "MIT (NL2Bash dataset, data/bash split: all.nl, all.cm, LICENSE Copyright (c) 2020 NL2Bash "
                   "dataset). The repository code outside data/bash is GPL-3.0 and is NOT ingested",
        "claim_licence": "MIT (NL2Bash dataset, TellinaTool/nl2bash data/bash; NL<->command pairs)",
        "licence_url": "https://github.com/TellinaTool/nl2bash/blob/master/data/bash/LICENSE",
        "redistribution": "MIT: copy with the copyright + permission notice; the NL descriptions and commands ship "
                          "as text fields (intent_example, has_example), keep source_id + all.nl/all.cm line; "
                          "data/bash only - nothing from the GPL-3.0 code tree is used",
        "text_fields": ["intent_example", "has_example"],
        "attribution": "NL2Bash (Lin et al., 2018), TellinaTool/nl2bash data/bash",
    },
    "cheat-sheets": {
        "source_id": "cheat-sheets", "tier": "T7",
        "licence": "CC0-1.0 (cheat/cheatsheets: README 'Cheatsheets are licensed under Creative Commons CC0 1.0' "
                   "and .github/LICENSE.txt = CC0 1.0 Universal). NOTE: the 2-R46 plan listed this repo as MIT; "
                   "the repo is CC0-1.0",
        "claim_licence": "CC0-1.0 (cheat/cheatsheets, cheat community cheatsheets)",
        "licence_url": "https://github.com/cheat/cheatsheets/blob/master/.github/LICENSE.txt",
        "redistribution": "CC0-1.0: public-domain dedication, no conditions; the sheet comments and commands ship "
                          "as text fields, keep source_id + sheet + line",
        "text_fields": ["intent_example", "has_example"],
        "attribution": "cheat/cheatsheets (https://github.com/cheat/cheatsheets)",
    },
    "navi-cheats": {
        "source_id": "navi-cheats", "tier": "T7",
        "licence": "CC0-1.0 (denisidoro/cheats, the community cheatsheet repository of navi; LICENSE = CC0 1.0 "
                   "Universal). The navi tool itself is Apache-2.0 and is not ingested",
        "claim_licence": "CC0-1.0 (denisidoro/cheats, navi community cheatsheets)",
        "licence_url": "https://github.com/denisidoro/cheats/blob/master/LICENSE",
        "redistribution": "CC0-1.0: public-domain dedication, no conditions; the descriptions and commands ship as "
                          "text fields, keep source_id + sheet + line",
        "text_fields": ["intent_example", "has_example"],
        "attribution": "denisidoro/cheats (navi cheatsheets, https://github.com/denisidoro/cheats)",
    },
    "unixman": {
        "source_id": "unixman", "tier": "T7",
        "licence": "NO LICENCE STATED: the UnixMan Corpus (Richardson & Kuhn, LREC 2014) is published as research "
                   "data in yakazimir/Code-Datasets (data/unixman/), which has no LICENSE file; the corpus is mined "
                   "from Unix/Linux/macOS man pages (mixed per-page licences, mostly GFDL/BSD)",
        "claim_licence": "No licence stated (UnixMan Corpus, Richardson & Kuhn 2014; public research data, no LICENSE file)",
        "licence_url": "https://github.com/yakazimir/Code-Datasets/tree/master/data/unixman",
        "licence_status": "unstated - evaluate now, shipping/bundling decision reviewed separately (protocol 28 §6.3)",
        "redistribution": "not stated: protocol 28 §6.3 (licence gates shipping, never evaluation) - the text fields "
                          "are ingested for evaluation; do not bundle the text until a licence is confirmed with the "
                          "authors; keep source_id + line",
        "text_fields": ["intent_example", "has_example"],
        "attribution": "UnixMan Corpus (Kyle Richardson & Jonas Kuhn, LREC 2014); data/unixman in yakazimir/Code-Datasets",
    },
}

# Predicates whose value is a single fact about the subject: a different value held by another
# tier is recorded as a `conflict` claim (protocol 28 §6.4) instead of replacing anything.
CONFLICT_PREDICATES = {
    "pkg_desc", "pkg_caveats", "has_version", "has_licence", "has_homepage",
    "owned_by_package", "shipped_by_package", "has_type", "has_default",
}

FNV = None


# ------------------------------------------------------------------ small helpers
def now_iso() -> str:
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256_bytes(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


def rel(path: str) -> str:
    return os.path.relpath(path, REPO)


def source_dir(sid: str, release: str = RELEASE, create: bool = True) -> str:
    p = os.path.join(SOURCES, sid, release)
    if create:
        os.makedirs(p, exist_ok=True)
    return p


def manifest_path(sid: str, release: str = RELEASE) -> str:
    return os.path.join(source_dir(sid, release), "_manifest.json")


def load_manifest(sid: str, release: str = RELEASE) -> dict | None:
    p = manifest_path(sid, release)
    if not os.path.exists(p):
        return None
    with open(p, encoding="utf-8") as fh:
        return json.load(fh)


def save_manifest(sid: str, release: str, manifest: dict) -> str:
    p = manifest_path(sid, release)
    with open(p, "w", encoding="utf-8") as fh:
        json.dump(manifest, fh, indent=1, ensure_ascii=False)
    return p


# ------------------------------------------------------------------ staging (fetch + hash)
def stage_url(sid: str, release: str, name: str, url: str, cache_path: str | None = None,
              force: bool = False, timeout: int = 1800, note: str | None = None) -> dict:
    """Ensure data/sources/<sid>/<release>/<name> holds the file for `url`.

    The 2-R46 cache (cache_path) is reused when its sha256 equals a fresh fetch (the API may
    change between days: then the fresh file is staged and both hashes are recorded) or when
    the download fails.  A re-run finds the staged file and does not download again.
    """
    d = source_dir(sid, release)
    dest = os.path.join(d, name)
    rec = {"name": name, "url": url, "path": rel(dest)}
    if os.path.exists(dest) and not force:
        rec.update({"sha256": sha256_file(dest), "bytes": os.path.getsize(dest), "origin": "staged"})
        if note:
            rec["note"] = note
        return rec
    cache_sha = sha256_file(cache_path) if cache_path and os.path.exists(cache_path) else None
    tmp = dest + ".part"
    fresh, err = None, None
    try:
        req = urllib.request.Request(url, headers={"User-Agent": UA})
        with urllib.request.urlopen(req, timeout=timeout) as r, open(tmp, "wb") as fh:
            shutil.copyfileobj(r, fh, 1 << 20)
        fresh = sha256_file(tmp)
    except Exception as e:  # noqa: BLE001
        err = "%s: %s" % (type(e).__name__, e)
    if fresh is None:
        if os.path.exists(tmp):
            os.remove(tmp)
        if cache_sha:
            shutil.copyfile(cache_path, dest)
            rec.update({"sha256": cache_sha, "bytes": os.path.getsize(dest), "origin": "cache-fallback",
                        "cache_path": cache_path, "note": "download failed (%s); cached copy used" % err})
            return rec
        raise RuntimeError("cannot fetch %s (%s) and no cache at %s" % (url, err, cache_path))
    if cache_sha and cache_sha == fresh:
        os.remove(tmp)
        shutil.copyfile(cache_path, dest)
        rec.update({"sha256": fresh, "bytes": os.path.getsize(dest), "origin": "cache-reuse",
                    "cache_path": cache_path, "cache_sha256": cache_sha,
                    "note": "2-R46 cache sha256 == fresh fetch sha256 (unchanged)"})
    else:
        os.replace(tmp, dest)
        rec.update({"sha256": fresh, "bytes": os.path.getsize(dest),
                    "origin": "refetched" if (cache_sha and cache_sha != fresh) else "fresh",
                    "cache_path": cache_path,
                    "cache_sha256": cache_sha,
                    "cache_changed": bool(cache_sha and cache_sha != fresh)})
    if note:
        rec["note"] = note
    return rec


def stage_local(sid: str, release: str, name: str, src_path: str, url: str, note: str = "") -> dict:
    """Stage a file copied from a local source (e.g. the Ubuntu VM via limactl copy)."""
    d = source_dir(sid, release)
    dest = os.path.join(d, name)
    if os.path.exists(dest):
        return {"name": name, "url": url, "path": rel(dest), "sha256": sha256_file(dest),
                "bytes": os.path.getsize(dest), "origin": "staged", "note": note}
    shutil.copyfile(src_path, dest)
    return {"name": name, "url": url, "path": rel(dest), "sha256": sha256_file(dest),
            "bytes": os.path.getsize(dest), "origin": "copied", "source_path": src_path, "note": note}


def ensure_extract(tarball: str, dest_dir: str, subdir: str | None = None) -> str:
    """Extract a .tar.gz (top directory stripped) and take `subdir` (or all) as dest_dir.

    Idempotent: a `.extracted` marker holding the tarball sha256 short-circuits a second call.
    """
    marker = os.path.join(dest_dir, ".extracted")
    if os.path.exists(marker):
        return dest_dir
    os.makedirs(os.path.dirname(dest_dir) or ".", exist_ok=True)
    tmp = dest_dir + ".part"
    if os.path.exists(tmp):
        shutil.rmtree(tmp)
    os.makedirs(tmp)
    with tarfile.open(tarball, "r:gz") as tf:
        members = []
        for m in tf.getmembers():
            parts = m.name.split("/", 1)
            if len(parts) < 2 or not parts[1]:
                continue
            m.name = parts[1]
            members.append(m)
        try:
            tf.extractall(tmp, members=members, filter="data")
        except TypeError:  # python < 3.12
            tf.extractall(tmp, members=members)
    src = os.path.join(tmp, subdir) if subdir else tmp
    if not os.path.isdir(src):
        shutil.rmtree(tmp)
        raise RuntimeError("%s: no subdirectory %r in %s" % (dest_dir, subdir, tarball))
    if os.path.exists(dest_dir):
        shutil.rmtree(dest_dir)
    os.replace(src, dest_dir)
    shutil.rmtree(tmp, ignore_errors=True)
    with open(os.path.join(dest_dir, ".extracted"), "w") as fh:
        fh.write(sha256_file(tarball) + "\n")
    return dest_dir


# ------------------------------------------------------------------ mapper helpers
def program_subject(family: str, name: str) -> str:
    return "program:%s:%s" % (family, name)


def knob_nix_subject(option: str) -> str:
    return "knob:nix:%s" % option


def package_subject(manager: str, name: str) -> str:
    return "package:%s:%s" % (manager, name)


def proposed_program_subject(namespace: str, name: str) -> str:
    """A candidate program subject for an external name no family holds (status proposed)."""
    return "program:%s:%s" % (namespace, name)


def jptr(*parts) -> str:
    """JSON pointer from path segments (RFC 6901 escaping)."""
    out = []
    for p in parts:
        out.append(str(p).replace("~", "~0").replace("/", "~1"))
    return "/" + "/".join(out)


def anchor(path: str, sha256: str, line: int | None = None, end_line: int | None = None,
           pointer: str | None = None, kind: str = "source-record", note: str | None = None) -> dict:
    return L.anchor(path, sha256, pointer=pointer, line=line, end_line=end_line, kind=kind, note=note)


def read_lines(path: str) -> list[str]:
    with open(path, encoding="utf-8", errors="replace") as fh:
        return fh.read().split("\n")


def json_pointer_resolves(doc, pointer: str) -> bool:
    if pointer in ("", "/"):
        return True
    cur = doc
    for tok in pointer.lstrip("/").split("/"):
        tok = tok.replace("~1", "/").replace("~0", "~")
        if isinstance(cur, list):
            if not tok.isdigit():
                return False
            i = int(tok)
            if i >= len(cur):
                return False
            cur = cur[i]
        elif isinstance(cur, dict):
            if tok not in cur:
                return False
            cur = cur[tok]
        else:
            return False
    return True


SQLITE_POINTER = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*)\.([A-Za-z_][A-Za-z0-9_]*):(-?\d+)$")


def sqlite_pointer_resolves(conn: sqlite3.Connection, pointer: str) -> bool:
    m = SQLITE_POINTER.match(pointer or "")
    if not m:
        return False
    table, col, val = m.groups()
    try:
        row = conn.execute("SELECT 1 FROM %s WHERE %s=?" % (table, col), (int(val),)).fetchone()
    except sqlite3.Error:
        return False
    return row is not None


# ------------------------------------------------------------------ adapter base
class Adapter:
    """Collects claims for one source into claimlib.Writer; the subclass supplies records."""

    def __init__(self, spec: dict, release: str = RELEASE, subject_policy: dict | None = None,
                 inputs: dict | None = None):
        self.spec = spec
        self.sid = spec["source_id"]
        self.release = release
        self.dir = source_dir(self.sid, release)
        self.policy = subject_policy or {"active_prefixes": [], "proposed_prefixes": [],
                                         "active_requires_existing": False}
        self.w = L.Writer(self.sid, release, tier=TIER, licence=spec["claim_licence"],
                          inputs=dict(inputs or {}, protocol="28 §7 T7 adapter (2-R66a)"))
        self.conn = L.connect()
        self.counts = collections.Counter()      # predicate -> emitted
        self.status_counts = collections.Counter()
        self.agree = collections.Counter()       # predicate -> same value as another tier
        self.conflict_n = collections.Counter()
        self.conflicts = []
        self._other = {}
        self._pre = {}
        self.mapped_subjects = set()
        self.proposed_subjects = set()
        self.unmapped = []
        self.notes: list[str] = []
        self.t0 = time.time()

    # -- ledger lookups (against the pre-ingest state: this source's own rows are ignored)
    def other_claims(self, subject: str, predicate: str) -> list[dict]:
        key = (subject, predicate)
        if key in self._other:
            return self._other[key]
        rows = self.conn.execute(
            "SELECT claim_id, tier, source_id, value_hash, file, offset, length FROM claims "
            "WHERE subject=? AND predicate=? AND status='active' AND NOT (source_id=? AND release=?)",
            (subject, predicate, self.sid, self.release)).fetchall()
        out = []
        for cid, tier, sid, vh, f, off, ln in rows:
            out.append({"claim_id": cid, "tier": tier, "source_id": sid, "value_hash": vh,
                        "file": f, "offset": off, "length": ln})
        self._other[key] = out
        return out

    def pre_exists(self, subject: str) -> bool:
        """A subject grounded by another *tier* before this source (a T7 adapter's own tier does not
        count: one adapter's claims must not make another T7 adapter's subject 'pre-existing', so the
        existing/new split is order-independent — 2-R66b)."""
        if subject in self._pre:
            return self._pre[subject]
        r = self.conn.execute(
            "SELECT 1 FROM subjects s WHERE s.subject=? AND EXISTS (SELECT 1 FROM claims c "
            "WHERE c.subject=s.subject AND c.tier<>? AND NOT (c.source_id=? AND c.release=?) "
            "AND c.status!='proposed')",
            (subject, TIER, self.sid, self.release)).fetchone()
        self._pre[subject] = bool(r)
        return self._pre[subject]

    def program_universe(self) -> dict[str, set]:
        """family -> set(program names) as it stood before this source (subjects table)."""
        fams: dict[str, set] = collections.defaultdict(set)
        for (s,) in self.conn.execute(
                "SELECT DISTINCT s.subject FROM subjects s WHERE s.cls='program' AND EXISTS "
                "(SELECT 1 FROM claims c WHERE c.subject=s.subject AND NOT (c.source_id=? AND c.release=?) "
                "AND c.status!='proposed')",
                (self.sid, self.release)):
            p = s.split(":")
            if len(p) == 3:
                fams[p[1]].add(p[2])
        return fams

    def existing_subject_set(self) -> set:
        return {s for (s,) in self.conn.execute(
            "SELECT DISTINCT s.subject FROM subjects s WHERE EXISTS (SELECT 1 FROM claims c "
            "WHERE c.subject=s.subject AND NOT (c.source_id=? AND c.release=?) AND c.status!='proposed')",
            (self.sid, self.release))}

    # -- emit
    def emit(self, subject: str, predicate: str, value, vtype: str, record: dict,
             method: str = "extracted", confidence: float = 0.85, qualifiers: dict | None = None,
             status: str = "active", check_conflict: bool = True,
             licence: str | None = None) -> str | None:
        if not L.subject_ok(subject):
            raise ValueError("bad subject id %r" % subject)
        if predicate not in L.PREDICATES:
            raise ValueError("predicate not in ontology: %r" % predicate)
        if vtype not in L.ALLOWED_VTYPES[predicate]:
            raise ValueError("vtype %r not allowed for %s" % (vtype, predicate))
        q = dict(qualifiers or {})
        if status == "active" and check_conflict and predicate in CONFLICT_PREDICATES:
            mine = L.value_hash(value)
            others = self.other_claims(subject, predicate)
            diff = [o for o in others if o["value_hash"] != mine]
            if diff:
                status = "conflict"
                q["conflict_with"] = [o["claim_id"] for o in diff][:8]
                q["conflict_tiers"] = sorted({o["tier"] for o in diff})
                q["conflict_sources"] = sorted({o["source_id"] for o in diff})
                self.conflict_n[predicate] += 1
                if len(self.conflicts) < 300:
                    self.conflicts.append({
                        "subject": subject, "predicate": predicate,
                        "t7_value": value if isinstance(value, str) and len(value) < 300 else
                        (value[:280] + "…" if isinstance(value, str) else value),
                        "other_claims": [o["claim_id"] for o in diff][:4],
                        "other_tiers": sorted({o["tier"] for o in diff}),
                        "other_sources": sorted({o["source_id"] for o in diff})})
            elif others:
                self.agree[predicate] += 1
        cid = self.w.add(subject, predicate, value, vtype, record, method, confidence, q, status,
                         licence=licence)
        self.counts[predicate] += 1
        self.status_counts[status.split(":")[0]] += 1
        (self.proposed_subjects if status == "proposed" else self.mapped_subjects).add(subject)
        return cid

    def propose(self, subject: str, predicate: str, value, vtype: str, record: dict,
                method: str = "mapped", confidence: float = 0.3, qualifiers: dict | None = None):
        q = dict(qualifiers or {})
        q.setdefault("candidate_match", None)
        return self.emit(subject, predicate, value, vtype, record, method, confidence, q,
                         status="proposed", check_conflict=False)

    # -- manifest hits recorded for the summary
    def hit(self, kind: str, key: str, n: int = 1):
        setattr(self, "_hits", getattr(self, "_hits", collections.Counter()))
        self._hits[(kind, key)] += n

    # -- close
    def finish(self, extra: dict | None = None) -> dict:
        info = self.w.finalize()
        ex_set = {s for s in self.mapped_subjects if self.pre_exists(s)}
        existing = sorted(ex_set)
        new = sorted(self.mapped_subjects - ex_set)
        mapping = {"schema": "adapter-mapping/v1", "source_id": self.sid, "release": self.release,
                   "generated_at": now_iso(),
                   "existing_subjects": existing,
                   "new_subjects": {"count": len(new), "prefixes":
                                    dict(collections.Counter(prefix_of(s) for s in new))},
                   "proposed_subjects": {"count": len(self.proposed_subjects),
                                         "samples": sorted(self.proposed_subjects)[:50]},
                   "unmapped": {"count": len(self.unmapped), "samples": self.unmapped[:50]}}
        if extra:
            mapping.update(extra)
        with open(os.path.join(self.dir, "_mapping.json"), "w", encoding="utf-8") as fh:
            json.dump(mapping, fh, indent=1, ensure_ascii=False)
        self.conn.close()
        info.update({
            "by_predicate": dict(self.counts), "by_status": dict(self.status_counts),
            "subjects": {"mapped": len(self.mapped_subjects), "existing": len(existing),
                         "new": len(new), "proposed": len(self.proposed_subjects)},
            "unmapped_count": len(self.unmapped), "unmapped_samples": self.unmapped[:25],
            "conflicts": {"by_predicate": dict(self.conflict_n), "count": sum(self.conflict_n.values()),
                          "agreements": dict(self.agree), "samples": self.conflicts[:25]},
            "hits": {"%s|%s" % k: v for k, v in sorted(getattr(self, "_hits", {}).items())},
            "seconds": round(time.time() - self.t0, 1),
        })
        return info


def prefix_of(subject: str) -> str:
    cls = L.subject_class(subject)
    if cls == "program":
        return "program:" + subject.split(":")[1] + ":"
    if cls == "package":
        return "package:" + subject.split(":")[1] + ":"
    if cls == "knob":
        return "knob:" + subject.split(":")[1] + ":"
    return cls + ":"


# ------------------------------------------------------------------ manifest
def build_manifest(spec: dict, files: list[dict], url, release: str = RELEASE,
                   subject_policy: dict | None = None, extra: dict | None = None,
                   fetched_at: str | None = None) -> dict:
    snap = sha256_bytes(L.canon([{"name": f["name"], "sha256": f["sha256"]} for f in files]).encode())
    m = {"schema": "source-manifest/v1", "source_id": spec["source_id"], "tier": TIER,
         "release": release, "url": url, "fetched_at": fetched_at or now_iso(),
         "retrieved_at": L.RETRIEVED_AT, "licence": spec["licence"],
         "licence_id": spec["source_id"], "sha256": snap,
         "files": [{k: f.get(k) for k in ("name", "url", "path", "sha256", "bytes", "origin",
                                          "cache_path", "cache_sha256", "cache_changed", "note")}
                   for f in files],
         "subject_policy": subject_policy or {}, "inputs": extra or {}}
    return m


# ------------------------------------------------------------------ validator
REQUIRED = ["claim_version", "claim_id", "subject", "predicate", "value", "vtype", "qualifiers",
            "source", "licence", "method", "confidence", "status", "retrieved_at"]


def validate_source(sid: str, release: str = RELEASE) -> dict:
    """Validate one source's ledger file: schema, claim_id, anchors, licence, subject policy."""
    t0 = time.time()
    man = load_manifest(sid, release)
    if man is None:
        raise RuntimeError("no manifest for %s/%s" % (sid, release))
    policy = man.get("subject_policy") or {}
    ledger = os.path.join(L.LEDGER_ROOT, sid, release + ".jsonl")
    mapping_p = os.path.join(source_dir(sid, release), "_mapping.json")
    mapping = json.load(open(mapping_p, encoding="utf-8")) if os.path.exists(mapping_p) else {}
    existing = set(mapping.get("existing_subjects") or [])
    active_prefixes = tuple(policy.get("active_prefixes") or ())
    proposed_prefixes = tuple(policy.get("proposed_prefixes") or ())
    require_existing = bool(policy.get("active_requires_existing"))
    errors: list[str] = []
    n = 0
    by_pred = collections.Counter()
    by_status = collections.Counter()
    by_vtype = collections.Counter()
    lic = collections.Counter()
    recompute_ok = 0
    anchors: dict[str, set] = collections.defaultdict(set)   # file -> shas
    pointers: dict[str, list] = collections.defaultdict(list)  # file -> [(pointer, line)]
    line_max: dict[str, int] = {}
    n_existing_claims = n_new_claims = n_proposed_claims = 0
    invented = []
    with open(ledger, encoding="utf-8") as fh:
        for ln, line in enumerate(fh, 1):
            if not line.strip():
                errors.append("blank line %d" % ln)
                continue
            n += 1
            c = json.loads(line)
            miss = [k for k in REQUIRED if k not in c]
            if miss:
                errors.append("%d missing fields %s" % (ln, miss))
                continue
            pred = c["predicate"]
            if pred not in L.PREDICATES:
                errors.append("%d predicate not in ontology: %s" % (ln, pred))
                continue
            if c["vtype"] not in L.ALLOWED_VTYPES[pred] or c["vtype"] not in L.VTYPES:
                errors.append("%d vtype %s not allowed for %s" % (ln, c["vtype"], pred))
            if c["method"] not in L.METHODS:
                errors.append("%d bad method %s" % (ln, c["method"]))
            st = str(c["status"])
            if not (st in ("active", "proposed") or st.startswith(("superseded_by", "conflict"))):
                errors.append("%d bad status %s" % (ln, st))
            if not isinstance(c["confidence"], (int, float)) or not (0.0 <= c["confidence"] <= 1.0):
                errors.append("%d bad confidence" % ln)
            if not isinstance(c["licence"], str) or not c["licence"].strip():
                errors.append("%d licence missing" % ln)
            elif c["licence"] != LICENCES[sid]["claim_licence"]:
                errors.append("%d licence is not the source licence: %r" % (ln, c["licence"][:60]))
            src = c["source"]
            if src.get("tier") != TIER or src.get("source_id") != sid or src.get("release") != release:
                errors.append("%d bad source envelope" % ln)
            if not L.subject_ok(c["subject"]):
                errors.append("%d bad subject id %r" % (ln, c["subject"]))
            by_pred[pred] += 1
            by_status[st.split(":")[0]] += 1
            by_vtype[c["vtype"]] += 1
            lic[c["licence"]] += 1
            vh = L.value_hash(c["value"])
            sh = L.source_hash(src["tier"], src["record"])
            if L.claim_id(c["subject"], pred, vh, sh) != c["claim_id"]:
                errors.append("%d claim_id does not recompute" % ln)
            else:
                recompute_ok += 1
            # subject policy: no invented subject
            subj = c["subject"]
            if st == "proposed":
                n_proposed_claims += 1
                if proposed_prefixes and not subj.startswith(proposed_prefixes):
                    invented.append((ln, subj, "proposed outside proposed_prefixes"))
            elif subj in existing:
                n_existing_claims += 1
            elif active_prefixes and subj.startswith(active_prefixes):
                n_new_claims += 1
            elif require_existing:
                invented.append((ln, subj, "active claim on a subject that did not exist before ingest"))
            else:
                n_new_claims += 1
            rec = src["record"]
            af = rec.get("file")
            if not af:
                errors.append("%d anchor without file" % ln)
                continue
            anchors[af].add(rec.get("sha256"))
            if rec.get("line"):
                line_max[af] = max(line_max.get(af, 0), int(rec["line"]))
                line_max[af + "#end"] = max(line_max.get(af + "#end", 0), int(rec.get("end_line") or rec["line"]))
            if rec.get("pointer"):
                pointers[af].append((rec["pointer"], ln))
    a = {"unique_files": len(anchors), "missing": 0, "sha_checked": 0, "sha_ok": 0, "sha_bad": 0,
         "line_checked": 0, "line_bad": 0, "pointer_checked": 0, "pointer_ok": 0, "pointer_bad": 0,
         "pointer_unchecked": 0,
         "missing_files": [], "sha_bad_files": [], "bad_pointers": []}
    docs: dict[str, object] = {}
    sqlconn: dict[str, sqlite3.Connection] = {}
    for af, shas in sorted(anchors.items()):
        ap = af if os.path.isabs(af) else os.path.join(REPO, af)
        if not os.path.exists(ap):
            a["missing"] += 1
            a["missing_files"].append(af)
            continue
        want = {s for s in shas if s}
        if want:
            a["sha_checked"] += 1
            if sha256_file(ap) in want:
                a["sha_ok"] += 1
            else:
                a["sha_bad"] += 1
                a["sha_bad_files"].append(af)
        if af in line_max:
            a["line_checked"] += 1
            nl = len(read_lines(ap))
            if line_max[af] > nl or line_max.get(af + "#end", 0) > nl:
                a["line_bad"] += 1
                errors.append("line anchor beyond EOF: %s (%d > %d)" % (af, line_max[af], nl))
        if af in pointers:
            ptrs = pointers[af]
            if af.endswith(".json"):
                a["pointer_checked"] += len(ptrs)
                doc = docs.get(af)
                if doc is None:
                    doc = json.load(open(ap, encoding="utf-8")); docs[af] = doc
                bad = [p for p, _ in ptrs if not json_pointer_resolves(doc, p)]
            elif af.endswith((".db", ".sqlite")):
                a["pointer_checked"] += len(ptrs)
                cn = sqlconn.get(af)
                if cn is None:
                    cn = sqlite3.connect("file:%s?mode=ro" % ap, uri=True); sqlconn[af] = cn
                bad = [p for p, _ in ptrs if not sqlite_pointer_resolves(cn, p)]
            else:
                # text page: the line anchor is the resolvable anchor; pointer is a label
                a["pointer_unchecked"] += len(ptrs)
                bad = None
            if bad is None:
                pass
            elif bad:
                a["pointer_bad"] += len(bad)
                a["bad_pointers"] += bad[:10]
                errors.append("unresolvable pointers in %s: %d (e.g. %r)" % (af, len(bad), bad[0]))
            else:
                a["pointer_ok"] += len(ptrs)
    for cn in sqlconn.values():
        cn.close()
    for ln, subj, why in invented[:5]:
        errors.append("%d invented subject %s: %s" % (ln, subj, why))
    if len(invented) > 5:
        errors.append("... %d invented-subject claims in total" % len(invented))
    ok = (not errors) and a["missing"] == 0 and a["sha_bad"] == 0 and a["line_bad"] == 0 \
        and a["pointer_bad"] == 0 and not invented
    return {"source_id": sid, "release": release, "claims_validated": n, "schema_errors": len(errors),
            "errors": errors[:25], "claim_id_recomputed_ok": recompute_ok,
            "anchors": a, "licence": dict(lic), "licence_missing": sum(1 for k in lic if not k),
            "subjects": {"claims_on_preexisting": n_existing_claims, "claims_on_new_allowed": n_new_claims,
                         "proposed_claims": n_proposed_claims, "invented": len(invented),
                         "invented_samples": [s for _, s, _ in invented[:10]],
                         "existing_subjects": len(existing)},
            "by_predicate": dict(by_pred), "by_status": dict(by_status), "by_vtype": dict(by_vtype),
            "ok": ok, "seconds": round(time.time() - t0, 1)}


# ------------------------------------------------------------------ licence ledger file
def update_licence_ledger(results: dict) -> dict:
    """data/sources/LICENCES.json (working) + ADAPT-t7-licences.json (committed)."""
    path = os.path.join(SOURCES, "LICENCES.json")
    led = {"schema": "source-licences/v1", "generated_at": now_iso(), "sources": {}}
    if os.path.exists(path):
        try:
            led = json.load(open(path, encoding="utf-8"))
        except Exception:  # noqa: BLE001
            pass
    led["generated_at"] = now_iso()
    for sid, res in results.items():
        e = dict(LICENCES[sid])
        e.update({"release": res["release"], "claims": res["claims"], "file": res["ledger"]["file"],
                  "ledger_sha256": res["ledger"].get("sha256"),
                  "snapshot_sha256": res["manifest"]["sha256"],
                  "sources_files": [{"name": f["name"], "sha256": f["sha256"], "url": f["url"]}
                                    for f in res["manifest"]["files"]],
                  "text_claims_by_predicate": {p: n for p, n in res["by_predicate"].items()
                                               if p in (LICENCES[sid].get("text_fields") or [])}})
        led["sources"][sid] = e
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(led, fh, indent=1, ensure_ascii=False)
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, "ADAPT-t7-licences.json"), "w", encoding="utf-8") as fh:
        json.dump(led, fh, indent=1, ensure_ascii=False)
    return led
