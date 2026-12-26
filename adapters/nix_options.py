#!/usr/bin/env python3
"""adapters/nix_options.py — T7 adapter: NixOS / home-manager / nix-darwin options JSON.

Three option sets, one subject per option name (protocol 28 §8 `knob:<domain>:<key>`,
domain `nix`), the declaring module in the qualifiers:

  knob:nix:<option>
      has_type         option type (e.g. boolean, string, list of ...)      text
      has_default      rendered default (literalExpression/literalMD text)  text
      has_description  the module author's description                      text
      has_example      rendered example (when present)                     text
      read_when        NOT in the source (0 claims — reported as absent)
      qualifiers       module: nixos | home-manager | nix-darwin, declared_in (first declaration),
                       read_only, diverges_from (other modules whose default/type differs)

Sources: anotherhadi/nix-json release `latest` (published 2025-04-04, MIT): nixos.json 22,628
options, home-manager.json 4,561, darwin.json 1,080 (under "packages").  nix-json is an archived
snapshot; the manifest records that, and the route for a refresh is nixosOptionsDoc on a pinned
nixpkgs (2-R46 E05/E08).
"""
from __future__ import annotations

import collections
import json
import os

from common import (Adapter, CACHE, LICENCES, RELEASE, anchor, build_manifest, jptr, knob_nix_subject,
                    load_manifest, rel, save_manifest, source_dir, stage_url)

SID = "nix"
SPEC = LICENCES[SID]
POLICY = {"active_requires_existing": False, "active_prefixes": ["knob:nix:"], "proposed_prefixes": []}
NIX_JSON_TAG = "latest"
FILES = [
    ("nixos.json", "https://github.com/anotherhadi/nix-json/releases/download/%s/nixos.json" % NIX_JSON_TAG, "nixos.json", "nixos"),
    ("home-manager.json", "https://github.com/anotherhadi/nix-json/releases/download/%s/home-manager.json" % NIX_JSON_TAG, "home-manager.json", "home-manager"),
    ("darwin.json", "https://github.com/anotherhadi/nix-json/releases/download/%s/darwin.json" % NIX_JSON_TAG, "darwin.json", "nix-darwin"),
]


def fetch(release: str = RELEASE) -> dict:
    files = []
    for name, url, cname, _mod in FILES:
        rec = stage_url(SID, release, name, url, cache_path=os.path.join(CACHE, cname),
                        note="anotherhadi/nix-json release %s; 2-R46 cache reused when sha identical" % NIX_JSON_TAG)
        files.append(rec)
    man = build_manifest(SPEC, files, [f[1] for f in FILES], release=release, subject_policy=POLICY,
                         extra={"upstream": "https://github.com/anotherhadi/nix-json",
                                "release_tag": NIX_JSON_TAG, "published": "2025-04-04T22:38:00Z",
                                "archived_note": "nix-json is an archived snapshot; refresh route is "
                                                 "nixosOptionsDoc on a pinned nixpkgs (2-R46 E05)",
                                "cached_from": "2-R46 (~/.hermes/cache/scratch)"})
    save_manifest(SID, release, man)
    return man


def _txt(v) -> str | None:
    """Render a nix-json default/example value (literalExpression {_type,text} or plain)."""
    if v is None:
        return None
    if isinstance(v, dict):
        if "text" in v:
            t = v["text"]
            return t if isinstance(t, str) and t.strip() else None
        return json.dumps(v, sort_keys=True) if v else None
    if isinstance(v, list):
        return json.dumps(v) if v else None
    s = str(v)
    return s if s.strip() else None


def _load(path: str, mod: str) -> dict:
    doc = json.load(open(path, encoding="utf-8"))
    if mod == "nix-darwin" and isinstance(doc, dict) and "packages" in doc and isinstance(doc["packages"], dict):
        return doc, doc["packages"]
    return doc, doc


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    fsha = {f["name"]: f["sha256"] for f in man["files"]}
    a = Adapter(SPEC, release, subject_policy=POLICY,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (SID, release),
                        "files": [f[0] for f in FILES]})

    sets = {}
    for name, _url, _cname, mod in FILES:
        _doc, opts = _load(os.path.join(d, name), mod)
        sets[mod] = {"file": name, "opts": opts, "root": "packages" if mod == "nix-darwin" else None}

    # cross-module divergences (same knob id, different default/type): qualifier only, all kept
    facts = {}
    for mod, s in sets.items():
        facts[mod] = {k: (v.get("type") or "", _txt(v.get("default")) or "") for k, v in s["opts"].items()}
    divergent = collections.defaultdict(list)
    mods = list(sets)
    for i, m1 in enumerate(mods):
        for m2 in mods[i + 1:]:
            shared = set(facts[m1]) & set(facts[m2])
            for k in shared:
                if facts[m1][k] != facts[m2][k]:
                    divergent[k].append((m1, m2))

    extra = {"modules": {}, "option_names": collections.Counter()}
    for mod, s in sets.items():
        opts = s["opts"]
        rp = rel(os.path.join(d, s["file"]))
        sha = fsha[s["file"]]
        root = ["packages"] if s["root"] else []
        c = collections.Counter()
        irregular = 0
        for key in sorted(opts):
            v = opts[key]
            if not isinstance(v, dict):
                continue
            subj = knob_nix_subject(key)
            decl = v.get("declarations") or []
            q = {"module": mod, "family": "nix-darwin" if mod == "nix-darwin" else mod,
                 "read_only": bool(v.get("readOnly")), "declared_in": (decl[0] if decl else None)}
            if "." not in key:
                irregular += 1
                q["irregular_name"] = True
            if divergent.get(key):
                q["diverges_from"] = sorted({m for pair in divergent[key] for m in pair if m != mod})
            base = root + [key]
            t = (v.get("type") or "").strip()
            if t:
                a.emit(subj, "has_type", t, "text", anchor(rp, sha, pointer=jptr(*base, "type")),
                       "verbatim", 0.85, dict(q, field="type"))
                c["has_type"] += 1
            dflt = _txt(v.get("default"))
            if dflt is not None:
                a.emit(subj, "has_default", dflt, "text", anchor(rp, sha, pointer=jptr(*base, "default")),
                       "verbatim", 0.8, dict(q, field="default", alternate=True))
                c["has_default"] += 1
            desc = (v.get("description") or "").strip()
            if desc:
                a.emit(subj, "has_description", desc, "text",
                       anchor(rp, sha, pointer=jptr(*base, "description")), "verbatim", 0.8,
                       dict(q, field="description", alternate=True))
                c["has_description"] += 1
            ex = _txt(v.get("example"))
            if ex is not None:
                a.emit(subj, "has_example", ex, "text", anchor(rp, sha, pointer=jptr(*base, "example")),
                       "verbatim", 0.8, dict(q, field="example", alternate=True))
                c["has_example"] += 1
            extra["option_names"][key] += 1
        extra["modules"][mod] = {"file": s["file"], "options": len(opts), "claims": dict(c),
                                 "irregular_names": irregular,
                                 "with_type": sum(1 for v in opts.values() if (v.get("type") or "").strip()),
                                 "with_default": sum(1 for v in opts.values() if _txt(v.get("default")) is not None),
                                 "with_description": sum(1 for v in opts.values() if (v.get("description") or "").strip()),
                                 "with_example": sum(1 for v in opts.values() if _txt(v.get("example")) is not None)}
    shared_names = {k: n for k, n in extra["option_names"].items() if n > 1}
    extra["option_names"] = {"total": len(extra["option_names"]), "shared_across_modules": len(shared_names),
                             "shared_samples": sorted(shared_names)[:20]}
    extra["scope_divergent_knobs"] = {"count": len(divergent),
                                      "default_or_type": sorted(divergent)[:40],
                                      "by_pair": dict(collections.Counter(
                                          "%s|%s" % pair for pairs in divergent.values() for pair in pairs))}
    extra["read_when"] = 0
    extra["read_when_note"] = "the nix-json option record has no read_when field (keys: type, default, description, example, declarations, loc, readOnly)"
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
                                                          "subjects", "conflicts")}, indent=1)[:3000])
