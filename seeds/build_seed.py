#!/usr/bin/env python3
"""seeds/build_seed.py — seed pack builder (protocol 35 §3/§7; task 2-R84, A11 first slice).

Given a content selection (JSON: surfaces -> sources) build one seed pack:

  seed-<name>-<revision>.tar.zst          archive: LICENCES.json, BUILD-RECEIPT.json, store/...
  seed-<name>-<revision>.manifest.json    seed-manifest/0.1 (inventory, surfaces, chunks, counts, licences, build)
  seed-<name>-<revision>.manifest.sig     signature placeholder (Q112)

Deterministic: sorted entries, fixed mtime (0) / uid / gid / mode (0644), PAX tar, zstd single
thread, fixed level. The archive digest is in the sidecar manifest (a manifest cannot hash the
archive that contains it); BUILD-RECEIPT.json inside the archive records the inputs, tools and
rules. Two builds of the same selection with the same zstd produce the same archive sha256.

Usage:
  python3 seeds/build_seed.py --selection seeds/selections/capability-lingual.json
  python3 seeds/build_seed.py --selection S.json --out seeds/dist --level 3 --long 27
  python3 seeds/build_seed.py --selection S.json --created 2026-12-27T00:00:00Z --revision 2026-12-27.0
"""

from __future__ import annotations

import argparse
import datetime as _dt
import fnmatch
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import time
from pathlib import Path

BUILDER = "seeds/build_seed.py"
BUILDER_VERSION = "0.1.0"
MANIFEST_SCHEMA = "seed-manifest/0.1"
SEED_SCHEMA = "0.1"
RECEIPT_SCHEMA = "seed-build-receipt/0.1"
DEFAULT_EXCLUDES = ["__pycache__", ".DS_Store", "*.pyc", ".git", ".DS_Store/**"]
CHUNK_TARGET = 4 * 1024 * 1024  # logical chunk target (protocol 35 §3: mean 1-4 MB)
META_MEMBERS = ["BUILD-RECEIPT.json", "LICENCES.json"]  # inside the archive, at the root
LICENCE_LEDGER_SRC = "data/sources/LICENCES.json"


# ----------------------------------------------------------------------------- helpers

def sha256_file(path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def sha256_bytes(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


def merkle(entries) -> str:
    """Order-independent-of-mtime digest over (path, sha256, bytes) rows, sorted by path."""
    h = hashlib.sha256()
    for path, digest, size in sorted(entries, key=lambda e: e[0]):
        h.update(f"{path}\0{digest}\0{size}\n".encode())
    return h.hexdigest()


BUILDER_REPO = Path(__file__).resolve().parent.parent


def git_state(repo: Path):
    try:
        commit = subprocess.check_output(["git", "-C", str(repo), "rev-parse", "HEAD"],
                                         stderr=subprocess.DEVNULL).decode().strip()
        dirty = bool(subprocess.check_output(["git", "-C", str(repo), "status", "--porcelain"],
                                             stderr=subprocess.DEVNULL).decode().strip())
        return commit, dirty
    except Exception:
        return None, None


def zstd_version() -> str:
    exe = shutil.which("zstd")
    if not exe:
        raise SystemExit("zstd not found on PATH (install zstd; the builder shells out to it for --long)")
    out = subprocess.check_output([exe, "--version"]).decode().strip()
    m = re.search(r"v?(\d+\.\d+\.\d+)", out)
    return m.group(1) if m else (out or "unknown")


def _excluded(rel: str, extra_globs) -> bool:
    parts = rel.split("/")
    if any(p == "__pycache__" or p == ".git" for p in parts):
        return True
    name = parts[-1]
    for g in list(DEFAULT_EXCLUDES) + list(extra_globs or []):
        if fnmatch.fnmatch(name, g) or fnmatch.fnmatch(rel, g):
            return True
        if g.endswith("/**") and (rel == g[:-3] or rel.startswith(g[:-2])):
            return True
    return False


def collect(selection: dict, repo: Path):
    """Resolve a selection into a sorted inventory.

    include entry: {"src": repo-relative path (file or dir), "dst": archive path
    (exact target when src is a file, target directory when src is a directory)}.
    Returns (inventory, skipped): inventory rows {surface, path, src, bytes}; skipped = symlinks /
    non-regular files left out (broken symlinks exist in data/system snapshots).
    """
    inv = []
    skipped = []
    seen = set()
    for surf in selection["surfaces"]:
        name = surf["name"]
        for inc in surf["include"]:
            src = repo / inc["src"]
            dst = inc["dst"].strip("/")
            if not src.exists():
                raise SystemExit(f"selection surface {name!r}: source missing: {inc['src']}")
            if src.is_symlink():
                skipped.append(inc["src"])
                continue
            if src.is_file():
                pairs = [(dst, src)]
            elif src.is_dir():
                pairs = []
                for root, dirs, files in os.walk(src):
                    dirs[:] = sorted(d for d in dirs if d not in ("__pycache__", ".git"))
                    for fn in sorted(files):
                        p = Path(root) / fn
                        rel = p.relative_to(src).as_posix()
                        if _excluded(rel, surf.get("exclude")):
                            continue
                        if p.is_symlink() or not p.is_file():
                            skipped.append(p.relative_to(repo).as_posix())
                            continue
                        pairs.append((f"{dst}/{rel}", p))
            else:
                raise SystemExit(f"unsupported source type: {src}")
            for arcpath, p in pairs:
                rel_check = arcpath
                if _excluded(rel_check, surf.get("exclude")):
                    continue
                if arcpath in seen:
                    raise SystemExit(f"duplicate archive path {arcpath} (surface {name})")
                if arcpath in META_MEMBERS:
                    raise SystemExit(f"reserved archive path: {arcpath}")
                seen.add(arcpath)
                inv.append({"surface": name, "path": arcpath, "src": str(p), "bytes": p.stat().st_size})
    inv.sort(key=lambda e: e["path"])
    return inv, skipped


def freeze_snapshot(selection: dict, repo: Path, snap_root: Path):
    """Pin the selection's inputs: copy every collected file, preserving its repo-relative path.

    A live lane (e.g. a lingual release being appended by a produce) is not reproducible; a build
    reads the frozen snapshot instead (protocol 35 §7: pinned inputs). Returns (files, merkle).
    """
    inv, _ = collect(selection, repo)
    copied = 0
    for e in inv:
        rel = Path(e["src"]).resolve().relative_to(repo.resolve()).as_posix()
        dst = snap_root / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(e["src"], dst)
        copied += 1
    led = snap_root / LICENCE_LEDGER_SRC
    led.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(repo / LICENCE_LEDGER_SRC, led)
    return copied


def classify(path: str) -> str:
    low = path.lower()
    if low.endswith(".jsonl"):
        return "jsonl"
    if low.endswith(".json"):
        return "json"
    if low.endswith(".sqlite") or low.endswith(".db"):
        return "sqlite"
    return "other"


def count_jsonl_lines(path: str) -> int:
    n = 0
    with open(path, "rb") as f:
        for _ in f:
            n += 1
    return n


def surface_counts(entries) -> dict:
    c = {"files": 0, "bytes": 0, "jsonl_files": 0, "jsonl_records": 0, "json_files": 0,
         "sqlite_files": 0, "other_files": 0}
    for e in entries:
        k = classify(e["path"])
        c["files"] += 1
        c["bytes"] += e["bytes"]
        if k == "jsonl":
            c["jsonl_files"] += 1
            c["jsonl_records"] += e.get("records", 0)
        elif k == "json":
            c["json_files"] += 1
        elif k == "sqlite":
            c["sqlite_files"] += 1
        else:
            c["other_files"] += 1
    return c


def logical_chunks(entries, target=CHUNK_TARGET):
    """Content-addressed logical chunks: consecutive files of one surface grouped to >= target.

    chunk.sha256 = sha256 over the sorted "path\\0sha256\\0bytes" rows of its files, so a chunk id
    is independent of archive position and a changed file changes exactly one chunk (delta packs,
    cross-pack dedupe). Byte-range CDC inside files is Q111 (B8); the stores are append-only
    per-release files so file-granular chunks already dedupe across revisions.
    """
    chunks = []
    by_surface = {}
    for e in sorted(entries, key=lambda x: x["path"]):
        by_surface.setdefault(e["surface"], []).append(e)
    for surf, ents in by_surface.items():
        cur, acc = [], 0
        for e in ents:
            cur.append(e)
            acc += e["bytes"]
            if acc >= target:
                chunks.append(_chunk(surf, cur))
                cur, acc = [], 0
        if cur:
            chunks.append(_chunk(surf, cur))
    chunks.sort(key=lambda c: c["id"])
    return chunks


def _chunk(surf, ents):
    digest = merkle([(e["path"], e["sha256"], e["bytes"]) for e in ents])
    return {"id": f"chunk:sha256:{digest}", "sha256": digest, "surface": surf,
            "files": len(ents), "bytes": sum(e["bytes"] for e in ents),
            "paths": [e["path"] for e in ents]}


# ----------------------------------------------------------------------------- tar + zstd

class CountingWriter:
    """File-like sink: forwards to the zstd stdin pipe and counts bytes written."""

    def __init__(self, fh):
        self.fh = fh
        self.n = 0

    def write(self, b):
        self.fh.write(b)
        self.n += len(b)
        return len(b)

    def flush(self):
        self.fh.flush()


def write_tar_stream(entries, meta_files, fileobj):
    """Write a deterministic PAX tar stream (sorted, mtime 0, uid/gid 0, mode 0644).

    entries: inventory with 'src' resolved; meta_files: list of (arcname, bytes).
    Order: META_MEMBERS (sorted) then store files sorted by path.
    """
    with tarfile.open(fileobj=fileobj, mode="w|", format=tarfile.PAX_FORMAT) as tar:
        for arcname, data in sorted(meta_files, key=lambda x: x[0]):
            ti = _ti(arcname, len(data))
            tar.addfile(ti, _BytesReader(data))
        for e in sorted(entries, key=lambda x: x["path"]):
            ti = _ti(e["path"], e["bytes"])
            with open(e["src"], "rb") as f:
                tar.addfile(ti, f)


def _ti(arcname: str, size: int) -> tarfile.TarInfo:
    ti = tarfile.TarInfo(arcname)
    ti.size = size
    ti.mtime = 0
    ti.mode = 0o644
    ti.uid = ti.gid = 0
    ti.uname = ti.gname = ""
    ti.type = tarfile.REGTYPE
    return ti


class _BytesReader:
    def __init__(self, data: bytes):
        self.data = data
        self.pos = 0

    def read(self, n=-1):
        if n is None or n < 0:
            n = len(self.data) - self.pos
        chunk = self.data[self.pos:self.pos + n]
        self.pos += len(chunk)
        return chunk


def zstd_args(level: int, long: int) -> list[str]:
    args = ["-q", "-c", f"-{level}", "-T1", "--no-progress"]
    if long:
        args.append(f"--long={long}")
    return args


def compress_stream(entries, meta_files, out_path: Path, level: int, long: int):
    """Stream tar -> zstd -> out_path. Returns (uncompressed_tar_bytes, elapsed)."""
    zargs = zstd_args(level, long)
    t0 = time.time()
    proc = subprocess.Popen(["zstd"] + zargs, stdin=subprocess.PIPE, stdout=open(out_path, "wb"),
                            stderr=subprocess.PIPE)
    cw = CountingWriter(proc.stdin)
    try:
        write_tar_stream(entries, meta_files, cw)
    finally:
        proc.stdin.close()
    err = proc.stderr.read().decode()
    rc = proc.wait()
    if rc != 0:
        raise SystemExit(f"zstd failed ({rc}): {err}")
    return cw.n, time.time() - t0


# ----------------------------------------------------------------------------- manifest

def licence_summary(selection: dict, ledger: dict) -> dict:
    """Sources whose claim files this pack carries, per the ledger (v0: source-level)."""
    included = sorted({inc["src"].split("/")[2] for s in selection["surfaces"] for inc in s["include"]
                       if inc["src"].startswith("data/claims/") and len(inc["src"].split("/")) > 2})
    rows = []
    for sid in included:
        row = ledger.get("sources", {}).get(sid)
        if row is None:
            rows.append({"source_id": sid, "ledger": "missing"})
            continue
        rows.append({"source_id": sid, "tier": row.get("tier"), "licence": row.get("licence"),
                     "claims": row.get("claims"), "attribution": row.get("attribution", ""),
                     "redistribution": row.get("redistribution")})
    return {"mode": "source-level",
            "note": "v0 summary is over the sources whose claim files the pack carries; per-claim "
                    "text_mode counts (verbatim|pointer) are computed by the full builder (A11)",
            "sources_included": rows}


def build(selection_path: Path, repo: Path, out_dir: Path, level: int, long: int,
          revision: str | None, created: str | None, quiet: bool = False,
          freeze_to: Path | None = None, source_root: Path | None = None):
    selection = json.loads(selection_path.read_text())
    build_repo_orig = repo
    if source_root is not None:
        repo = source_root
    if freeze_to is not None:
        n = freeze_snapshot(selection, repo, freeze_to)
        if not quiet:
            print(f"frozen {n} input files -> {freeze_to}")
        source_root = repo = freeze_to
    name = selection["name"]
    revision = revision or selection.get("revision") or _dt.date.today().strftime("%Y-%m-%d") + ".0"
    created = created or _dt.datetime.now(_dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    out_dir.mkdir(parents=True, exist_ok=True)

    inv, skipped = collect(selection, repo)
    if not inv:
        raise SystemExit("selection resolved to zero files")
    # per-file sha256 + jsonl record counts
    for e in inv:
        e["sha256"] = sha256_file(e["src"])
        if classify(e["path"]) == "jsonl":
            e["records"] = count_jsonl_lines(e["src"])

    ledger_path = repo / LICENCE_LEDGER_SRC
    ledger_bytes = ledger_path.read_bytes()
    ledger = json.loads(ledger_bytes)
    ledger_sha = sha256_bytes(ledger_bytes)

    builder_sha = sha256_file(Path(__file__).resolve())
    commit, dirty = git_state(BUILDER_REPO)  # the engine commit that built the pack
    zver = zstd_version()

    totals = {"files": len(inv), "bytes": sum(e["bytes"] for e in inv)}
    counts = surface_counts(inv)
    counts["files"] = len(inv)
    counts["bytes"] = totals["bytes"]

    receipt = {
        "schema": RECEIPT_SCHEMA,
        "builder": BUILDER,
        "builder_version": BUILDER_VERSION,
        "builder_sha256": builder_sha,
        "codex_engine_commit": commit,
        "codex_engine_dirty": dirty,
        "seed_id": name,
        "revision": revision,
        "scope": selection.get("scope", "all"),
        "created": created,
        "selection": {"path": _rel(selection_path, repo), "sha256": sha256_file(selection_path)},
        "inputs": {"files": len(inv), "bytes": totals["bytes"], "inventory_merkle_sha256":
                   merkle([(e["path"], e["sha256"], e["bytes"]) for e in inv]),
                   "licence_ledger_sha256": ledger_sha},
        "tools": {"python": platform.python_version(), "platform": platform.platform(),
                  "zstd": zver},
        "rules": {
            "tar_format": "pax", "sorted_entries": True, "mtime": 0, "uid": 0, "gid": 0,
            "mode": "0644", "uname": "", "gname": "",
            "compression": {"codec": "zstd", "level": level, "long": long, "threads": 1,
                            "args": " ".join(zstd_args(level, long))},
            "archive_digest": "in the sidecar manifest (a manifest cannot hash its own archive)",
        },
        "output": {"archive": f"seed-{name}-{revision}.tar.zst"},
    }
    meta = [
        ("BUILD-RECEIPT.json", (json.dumps(receipt, indent=1, sort_keys=True) + "\n").encode()),
        ("LICENCES.json", ledger_bytes),
    ]

    archive_name = f"seed-{name}-{revision}.tar.zst"
    archive_path = out_dir / archive_name
    uncompressed, elapsed = compress_stream(inv, meta, archive_path, level, long)
    arc_sha = sha256_file(archive_path)
    arc_bytes = archive_path.stat().st_size

    surfaces = []
    for surf in selection["surfaces"]:
        ents = [e for e in inv if e["surface"] == surf["name"]]
        sc = surface_counts(ents)
        surfaces.append({
            "name": surf["name"],
            "description": surf.get("description", ""),
            "prefixes": sorted({e["path"].rsplit("/", 1)[0] if "/" in e["path"] else e["path"]
                                for e in ents}),
            "index_paths": surf.get("index", []),
            "files": sc["files"],
            "bytes": sc["bytes"],
            "sha256": merkle([(e["path"], e["sha256"], e["bytes"]) for e in ents]),
            "counts": sc,
            "formats": sorted({classify(e["path"]) for e in ents}),
            "covers": surf.get("covers", []),
        })

    chunks = logical_chunks(inv)
    pack = {
        "name": name,
        "scope": selection.get("scope", "all"),
        "format": "tar+zstd",
        "archive": archive_name,
        "sha256": arc_sha,
        "bytes": arc_bytes,
        "uncompressed_bytes": sum(e["bytes"] for e in inv),  # store bytes (payload)
        "tar_bytes": uncompressed,  # full uncompressed tar stream (payload + headers + meta)
        "ratio": round((uncompressed) / arc_bytes, 3) if arc_bytes else 0.0,
        "files": len(inv),
        "formats": sorted({classify(e["path"]) for e in inv}),
        "counts": counts,
        "surfaces": surfaces,
        "inventory": [{"path": e["path"], "sha256": e["sha256"], "bytes": e["bytes"],
                       "surface": e["surface"]} for e in inv],
        "chunks": chunks,
    }

    manifest = {
        "manifest_schema": MANIFEST_SCHEMA,
        "seed_schema": SEED_SCHEMA,
        "seed_id": name,
        "title": selection.get("title", name),
        "scope": selection.get("scope", "all"),
        "family": selection.get("family"),
        "host": selection.get("host"),
        "revision": revision,
        "created": created,
        "compat": {
            "codex_engine": selection.get("compat", {}).get("codex_engine", ">=3.7.1 <4.0.0"),
            "requires": selection.get("compat", {}).get("requires", [
                "claims-v1", "lingual-kinds-17", "capability-layer-v2", "outcome-v1", "routine-v1"]),
            "optional": selection.get("compat", {}).get("optional", []),
            "grammar_revision": selection.get("compat", {}).get("grammar_revision"),
        },
        "formats": {
            "archive": "tar+zstd",
            "manifest": MANIFEST_SCHEMA,
            "licence_ledger": ledger.get("schema", "source-licences/v1"),
            "build_receipt": RECEIPT_SCHEMA,
        },
        "licence": {
            "expression": selection.get("licence_expression", "per-part"),
            "ledger": {"path": "LICENCES.json", "schema": ledger.get("schema", "source-licences/v1"),
                       "sha256": ledger_sha},
            "summary": licence_summary(selection, ledger),
        },
        "build": {
            "builder": BUILDER,
            "builder_version": BUILDER_VERSION,
            "builder_sha256": builder_sha,
            "source_root": _rel(repo, build_repo_orig) if source_root is not None and source_root == repo else ".",
            "codex_engine_commit": commit,
            "codex_engine_dirty": dirty,
            "selection": {"path": _rel(selection_path, build_repo_orig), "sha256": sha256_file(selection_path)},
            "created": created,
            "python": platform.python_version(),
            "platform": platform.platform(),
            "zstd": zver,
            "compression": {"codec": "zstd", "level": level, "long": long, "threads": 1,
                            "args": " ".join(zstd_args(level, long))},
            "tar": {"format": "pax", "mtime": 0, "uid": 0, "gid": 0, "mode": "0644",
                    "sorted": True, "uname": "", "gname": ""},
            "deterministic": True,
            "chunking": {"mode": "logical-files", "target_bytes": CHUNK_TARGET,
                         "digest": "sha256 over sorted path\\0sha256\\0bytes rows",
                         "note": "byte-range CDC inside files is Q111 (B8); file-granular chunks dedupe revisions"},
            "reproducibility": {
                "rule": "same selection + same zstd version/args -> same archive sha256",
                "verified_by": "python3 seeds/check_seed.py --rebuild-sha (two builds, one digest)",
                "pinned": ["file contents (inventory sha256)", "tar rules", "zstd args", "builder sha256"],
                "free": ["created", "revision", "manifest sidecars"],
            },
            "skipped": {"count": len(skipped), "reason": "symlinks and non-regular files",
                        "examples": skipped[:5]},
        },
        "packs": [pack],
        "counts": counts,
        "signature": {
            "status": "placeholder",
            "alg": "ed25519",
            "signed": False,
            "file": f"seed-{name}-{revision}.manifest.sig",
            "key_id": None,
            "sig": None,
            "note": "unsigned placeholder file; key custody and the signing tool are Q112 (B8)",
        },
        "layers": selection.get("layers", []),
        "notes": selection.get("notes", []),
    }

    manifest_path = out_dir / f"seed-{name}-{revision}.manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=1, sort_keys=False) + "\n")
    sig_path = out_dir / manifest["signature"]["file"]
    sig_path.write_text(json.dumps({
        "placeholder": True, "alg": "ed25519", "signed": False,
        "note": "unsigned: signing is Q112 (B8); replace with a detached ed25519 sig over the "
                "manifest.json bytes",
    }, indent=1) + "\n")

    if not quiet:
        print(f"built {archive_path}")
        print(f"  sha256            {arc_sha}")
        print(f"  archive           {arc_bytes:,} bytes  ({arc_bytes/1e6:.2f} MB)")
        print(f"  tar stream        {uncompressed:,} bytes  ratio {pack['ratio']}x")
        print(f"  files             {len(inv):,}  surfaces {len(surfaces)}  chunks {len(chunks)}")
        print(f"  build time        {elapsed:.1f} s")
        print(f"  manifest          {manifest_path} ({manifest_path.stat().st_size:,} bytes)")
    return manifest, manifest_path, archive_path


def _rel(p: Path, repo: Path) -> str:
    try:
        return p.resolve().relative_to(repo.resolve()).as_posix()
    except ValueError:
        return str(p)


def main(argv=None):
    ap = argparse.ArgumentParser(description="Build a codex-engine seed pack from a content selection")
    ap.add_argument("--selection", required=True, help="selection JSON (seeds/selections/*.json)")
    ap.add_argument("--repo", default=str(Path(__file__).resolve().parent.parent))
    ap.add_argument("--out", default=None, help="output dir (default: <repo>/seeds/dist)")
    ap.add_argument("--level", type=int, default=9, help="zstd level (default 9)")
    ap.add_argument("--long", type=int, default=27, help="zstd --long window log (0 = off; default 27)")
    ap.add_argument("--revision", default=None, help="seed revision (default <today>.0)")
    ap.add_argument("--created", default=None, help="created timestamp (default now UTC)")
    ap.add_argument("--quiet", action="store_true")
    ap.add_argument("--freeze-to", default=None,
                    help="copy the selected inputs to this snapshot dir and build from the snapshot")
    ap.add_argument("--source-root", default=None,
                    help="read inputs from this snapshot dir instead of the repo")
    a = ap.parse_args(argv)
    repo = Path(a.repo).resolve()
    out = Path(a.out).resolve() if a.out else repo / "seeds" / "dist"
    build(Path(a.selection).resolve(), repo, out, a.level, a.long, a.revision, a.created, quiet=a.quiet,
          freeze_to=Path(a.freeze_to).resolve() if a.freeze_to else None,
          source_root=Path(a.source_root).resolve() if a.source_root else None)
    return 0


if __name__ == "__main__":
    sys.exit(main())
