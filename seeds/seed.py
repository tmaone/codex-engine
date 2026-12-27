#!/usr/bin/env python3
"""seeds/seed.py — seed pack reader / hook stub (protocol 35 §3, §5, §8; task 2-R84).

Open a pack (sidecar manifest + tar.zst), verify the archive sha256, expose a surface by name.
Minimal on purpose: the consumer hook (protocol 35 §5: capability.resolve, claims.query,
docs.page, routine.resolve, seed.info) reads a surface's paths from here.

  from seeds.seed import Seed
  s = Seed("seeds/dist/seed-capability-lingual-2026-12-27.0.manifest.json")
  s.verify()                       # archive sha256 vs manifest
  s.surfaces()                     # ['cap', 'lex', 'lingual', 'system']
  s.surface("cap").paths()         # relative paths inside the archive
  s.surface("cap").index_paths()   # claims/cards index lanes for the surface
  s.read("cap", "store/lex/...")   # bytes of one member (streams the archive)
  s.extract(surface="cap")         # extract one surface (streams, verifies per-file sha)
  s.iter_jsonl("lingual", "store/lingual/2026-12-26.3/records/card.description.jsonl")

CLI:
  python3 seeds/seed.py info    <manifest.json>
  python3 seeds/seed.py list    <manifest.json>
  python3 seeds/seed.py cat     <manifest.json> <surface> <relpath>
  python3 seeds/seed.py extract <manifest.json> <dest> [--surface NAME] [--verify]
  python3 seeds/seed.py verify  <manifest.json>

Reading streams the archive through `zstd -dc` + tarfile ("r|"); random access is sequential.
v0 has no seekable index (a chunk-offset table / zstd seekable frames is Q111, B8). The reader
is read-only; a mount is the extracted cache dir (protocol 35 §3).
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

MAJOR_SUPPORTED = {"0"}  # seed_schema majors this reader understands (protocol 35 §8)


def sha256_file(path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


class SeedError(RuntimeError):
    pass


class Surface:
    """A named content surface of a pack (e.g. cap, lex, lingual, system, claims, cards)."""

    def __init__(self, seed: "Seed", pack: dict, info: dict):
        self.seed = seed
        self.pack = pack
        self.info = info
        self.name = info["name"]

    # --- inventory -----------------------------------------------------------
    def files(self):
        return [e for e in self.pack["inventory"] if e.get("surface") == self.name]

    def paths(self):
        return [e["path"] for e in self.files()]

    def index_paths(self):
        """Claims / cards index lanes the manifest declares for this surface.

        Manifest surfaces[].index_paths (e.g. index/claims.db for a claims surface, a per-family
        manifest for cards); falls back to the surface's .db / .sqlite / manifest lanes.
        """
        if self.info.get("index_paths"):
            return list(self.info["index_paths"])
        return [p for p in self.paths()
                if p.endswith((".db", ".sqlite", "manifest.json", "index.json"))]

    def counts(self):
        return dict(self.info.get("counts", {}))

    def __repr__(self):
        return f"<Surface {self.name} files={self.info['files']} bytes={self.info['bytes']}>"


class Seed:
    def __init__(self, manifest_path, verify: bool = True):
        self.manifest_path = Path(manifest_path).resolve()
        self.dir = self.manifest_path.parent
        self.manifest = json.loads(self.manifest_path.read_text())
        self._check_compat_declared()
        self.pack = self.manifest["packs"][0] if len(self.manifest["packs"]) == 1 else None
        self._inventory = {}
        for p in self.manifest["packs"]:
            for e in p["inventory"]:
                self._inventory[e["path"]] = (p, e)
        if verify:
            self.verify()

    # --- envelope --------------------------------------------------------------
    def _check_compat_declared(self):
        m = self.manifest
        if m.get("manifest_schema") != "seed-manifest/0.1":
            raise SeedError(f"unsupported manifest_schema {m.get('manifest_schema')!r}")
        major = str(m.get("seed_schema", "")).split(".")[0]
        if major not in MAJOR_SUPPORTED:
            raise SeedError(f"seed_schema major {major!r} not supported by this reader")

    def compat_check(self, daemon_version: str, features) -> dict:
        """Protocol 35 §8 rule: major equal and requires ⊆ daemon features."""
        features = set(features)
        req = set(self.manifest["compat"]["requires"])
        missing = sorted(req - features)
        return {"compatible": not missing, "missing_requires": missing,
                "daemon_version": daemon_version,
                "seed_schema": self.manifest["seed_schema"]}

    def pack_for(self, name: str | None = None) -> dict:
        if name is None:
            if self.pack is None:
                raise SeedError(f"manifest has {len(self.manifest['packs'])} packs; name one")
            return self.pack
        for p in self.manifest["packs"]:
            if p["name"] == name:
                return p
        raise SeedError(f"no pack {name!r}")

    def archive_path(self, pack: dict) -> Path:
        return self.dir / pack["archive"]

    # --- integrity ---------------------------------------------------------------
    def verify(self) -> dict:
        for p in self.manifest["packs"]:
            ap = self.archive_path(p)
            if not ap.exists():
                raise SeedError(f"archive missing: {ap}")
            got = sha256_file(ap)
            if got != p["sha256"]:
                raise SeedError(f"archive sha256 mismatch: manifest {p['sha256']} file {got}")
            if ap.stat().st_size != p["bytes"]:
                raise SeedError(f"archive size mismatch: manifest {p['bytes']} file {ap.stat().st_size}")
        self.verified = True
        return {"verified": True, "packs": [p["name"] for p in self.manifest["packs"]]}

    # --- surfaces ------------------------------------------------------------------
    def surfaces(self) -> list[str]:
        out = []
        for p in self.manifest["packs"]:
            out.extend(s["name"] for s in p["surfaces"])
        return out

    def surface(self, name: str, pack: str | None = None) -> Surface:
        for p in ([self.pack_for(pack)] if pack or self.pack else self.manifest["packs"]):
            for s in p["surfaces"]:
                if s["name"] == name:
                    return Surface(self, p, s)
        raise SeedError(f"no surface {name!r}; have {self.surfaces()}")

    def info(self) -> dict:
        m = self.manifest
        return {"seed_id": m["seed_id"], "scope": m["scope"], "revision": m["revision"],
                "seed_schema": m["seed_schema"], "created": m["created"],
                "compat": m["compat"], "licence": m["licence"]["expression"],
                "packs": [{"name": p["name"], "archive": p["archive"], "sha256": p["sha256"],
                           "bytes": p["bytes"], "ratio": p["ratio"], "files": p["files"]}
                          for p in m["packs"]],
                "surfaces": [{"name": s["name"], "files": s["files"], "bytes": s["bytes"],
                              "counts": s["counts"]} for p in m["packs"] for s in p["surfaces"]],
                "signature": m["signature"]["status"]}

    # --- streaming access ------------------------------------------------------------
    def _stream(self, pack: dict):
        exe = shutil.which("zstd")
        if not exe:
            raise SeedError("zstd not on PATH")
        args = [exe, "-dc"]
        longlog = pack.get("_long")
        if longlog:
            args.append(f"--long={longlog}")
        proc = subprocess.Popen(args + [str(self.archive_path(pack))], stdout=subprocess.PIPE,
                                stderr=subprocess.PIPE)
        tar = tarfile.open(fileobj=proc.stdout, mode="r|")
        return proc, tar

    def _members(self, pack: dict):
        proc, tar = self._stream(pack)
        try:
            for ti in tar:
                if not ti.isfile():
                    continue
                yield ti, tar.extractfile(ti)
        finally:
            try:
                tar.close()
            except Exception:
                pass
            proc.stdout.close()
            proc.wait()

    def read(self, surface: str, path: str) -> bytes:
        """Return the bytes of one member. `path` is the archive path; a surface-relative path
        ('records/x.jsonl') is also accepted when exactly one surface prefix matches."""
        surf = self.surface(surface)
        cand = path if path.startswith(("store/", "index/")) else self._resolve_rel(surf, path)
        for ti, fh in self._members(surf.pack):
            if ti.name == cand:
                return fh.read()
        raise SeedError(f"{cand} not in pack")

    def _resolve_rel(self, surf: Surface, rel: str) -> str:
        hits = [e["path"] for e in surf.files() if e["path"] == rel or e["path"].endswith("/" + rel)]
        if len(hits) == 1:
            return hits[0]
        if not hits:
            raise SeedError(f"{rel!r} not found in surface {surf.name!r}")
        raise SeedError(f"{rel!r} is ambiguous in surface {surf.name!r}: {hits[:3]}")

    def iter_jsonl(self, surface: str, path: str):
        """Yield parsed JSON records from a JSONL member (claims / cards / lingual lanes)."""
        data = self.read(surface, path)
        for i, line in enumerate(data.splitlines()):
            if not line.strip():
                continue
            try:
                yield json.loads(line)
            except json.JSONDecodeError as exc:
                raise SeedError(f"{path}:{i + 1}: {exc}")

    def read_claims(self, surface: str, path: str):
        return self.iter_jsonl(surface, path)

    def extract(self, dest, surface: str | None = None, pack: str | None = None,
                verify_files: bool = True) -> dict:
        """Stream-extract the whole pack (or one surface) into `dest`; verify per-file sha256.

        All-or-nothing: bytes go to a temp sibling dir, then rename into place on success.
        """
        p = self.pack_for(pack)
        dest = Path(dest).resolve()
        if dest.exists():
            raise SeedError(f"extract destination exists: {dest}")
        allowed = None
        if surface is not None:
            allowed = {e["path"] for e in self.surface(surface, pack=p["name"]).files()}
        dest.parent.mkdir(parents=True, exist_ok=True)
        tmp = dest.parent / (dest.name + ".tmp-extract")
        if tmp.exists():
            shutil.rmtree(tmp)
        tmp.mkdir()
        inv = {e["path"]: e for e in p["inventory"]}
        n = total = 0
        meta = 0
        try:
            for ti, fh in self._members(p):
                name = ti.name
                if allowed is not None and name not in allowed:
                    continue
                if name in ("LICENCES.json", "BUILD-RECEIPT.json"):
                    meta += 1
                elif verify_files:
                    e = inv.get(name)
                    if e is None:
                        raise SeedError(f"archive member not in manifest inventory: {name}")
                    if e["bytes"] != ti.size:
                        raise SeedError(f"size mismatch for {name}: manifest {e['bytes']} archive {ti.size}")
                target = tmp / name
                target.parent.mkdir(parents=True, exist_ok=True)
                h = hashlib.sha256()
                size = 0
                with open(target, "wb") as out:
                    while True:
                        b = fh.read(1 << 20)
                        if not b:
                            break
                        out.write(b)
                        h.update(b)
                        size += len(b)
                if verify_files and name in inv and h.hexdigest() != inv[name]["sha256"]:
                    raise SeedError(f"sha256 mismatch for {name}")
                n += 1
                total += size
            if allowed is not None and verify_files:
                missing = sorted(allowed - {str(p.relative_to(tmp)) for p in tmp.rglob("*")
                                            if p.is_file()})
                if missing:
                    raise SeedError(f"surface {surface}: {len(missing)} manifest files missing from archive, e.g. {missing[:3]}")
            os.replace(tmp, dest)  # atomic swap of the extracted dir into place
        except Exception:
            shutil.rmtree(tmp, ignore_errors=True)
            raise
        return {"dest": str(dest), "members": n, "bytes": total, "meta_members": meta,
                "surface": surface, "pack": p["name"]}


def main(argv=None):
    ap = argparse.ArgumentParser(description="codex-engine seed pack reader (v0)")
    sub = ap.add_subparsers(dest="cmd", required=True)
    for c in ("info", "list", "verify"):
        sp = sub.add_parser(c)
        sp.add_argument("manifest")
        if c == "list":
            sp.add_argument("--surface", default=None)
    sp = sub.add_parser("cat")
    sp.add_argument("manifest"); sp.add_argument("surface"); sp.add_argument("path")
    sp = sub.add_parser("extract")
    sp.add_argument("manifest"); sp.add_argument("dest")
    sp.add_argument("--surface", default=None); sp.add_argument("--no-verify-files", action="store_true")
    a = ap.parse_args(argv)

    s = Seed(a.manifest, verify=(a.cmd != "info"))
    if a.cmd == "info":
        print(json.dumps(s.info(), indent=1))
    elif a.cmd == "verify":
        print(json.dumps(s.verify()))
        print(f"OK {s.manifest['seed_id']} rev {s.manifest['revision']} — "
              f"{sum(p['files'] for p in s.manifest['packs'])} files, signature {s.manifest['signature']['status']}")
    elif a.cmd == "list":
        for p in s.manifest["packs"]:
            print(f"{p['name']}  {p['archive']}  {p['bytes']:,} bytes  sha256 {p['sha256'][:16]}…")
            for surf in p["surfaces"]:
                if a.surface and surf["name"] != a.surface:
                    continue
                print(f"  {surf['name']:<10} files {surf['files']:>6}  bytes {surf['bytes']:>12,}  "
                      f"records {surf['counts'].get('jsonl_records', 0):>8}  {surf['formats']}")
                if a.surface:
                    for e in p["inventory"]:
                        if e["surface"] == surf["name"]:
                            print(f"    {e['path']}  {e['bytes']:,}  {e['sha256'][:12]}")
                    ip = surf.get("index_paths") or []
                    if ip:
                        print("    index:", ", ".join(ip))
    elif a.cmd == "cat":
        sys.stdout.buffer.write(s.read(a.surface, a.path))
    elif a.cmd == "extract":
        r = s.extract(a.dest, surface=a.surface, verify_files=not a.no_verify_files)
        print(json.dumps(r))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except SeedError as exc:
        print(f"seed: {exc}", file=sys.stderr)
        sys.exit(2)
