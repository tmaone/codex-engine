#!/usr/bin/env python3
"""seeds/measure_compression.py — compression measurements on SAMPLES (task 2-R84, Q111 input).

Builds the same deterministic tar stream the packer writes (build_seed.write_tar_stream) and
pushes it through `zstd` at several settings, timing each run. Samples, not the full stores:
the lingual release, the capability claims, the lexicon, the system surface (303 MB), a
200,000-claim JSONL slice, the claims SQLite index, a graph SQLite DB, 3,000 cards (file layout
vs sharded JSONL), an embedding .npz and a docs-corpus slice. Results append to
seeds/measurements/compression-samples.json (resumable; --force re-measures).

  python3 seeds/measure_compression.py                 # measure missing samples
  python3 seeds/measure_compression.py --only lingual,lex --force
  python3 seeds/measure_compression.py --estimate --sizes   # print the size estimate table
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
sys.path.insert(0, str(HERE))
import build_seed as B  # noqa: E402

WORK = Path("/Users/mds/.hermes/cache/scratch/seed-measure")
OUT = HERE / "measurements" / "compression-samples.json"
MODES = {
    "-3": (3, 0),
    "-9": (9, 0),
    "-9L": (9, 27),
    "-19L": (19, 27),
}
CLAIMS_LANE = "data/claims/cards/2026-12-26.jsonl"
SLICE_CLAIMS = 200_000
CARD_SAMPLE = 3000
DOCS_SAMPLE_BYTES = 40 * 1024 * 1024


def walk_files(root: Path, skip_names=("__pycache__", ".DS_Store"), skip_suffix=(".pyc",)):
    out = []
    for dp, dns, fns in os.walk(root):
        dns[:] = sorted(d for d in dns if d not in skip_names)
        for fn in sorted(fns):
            p = Path(dp) / fn
            if p.is_symlink() or not p.is_file():
                continue
            if fn in skip_names or fn.endswith(skip_suffix):
                continue
            out.append(p)
    return out


def as_entries(pairs):
    return [{"path": arc, "src": str(src), "bytes": os.path.getsize(src)} for arc, src in pairs]


def measure(name, pairs, modes, results, force=False):
    rec = results["samples"].get(name)
    if rec and not force and all(m in rec["modes"] for m in modes):
        print(f"skip {name} (cached)")
        return rec
    ents = as_entries(pairs)
    payload = sum(e["bytes"] for e in ents)
    rec = {"name": name, "files": len(ents), "payload_bytes": payload, "modes": {}}
    for mode in modes:
        level, long_ = MODES[mode]
        args = B.zstd_args(level, long_)
        out_path = WORK / f"{name}{mode}.zst"
        t0 = time.time()
        proc = subprocess.Popen(["zstd"] + args + ["-o", str(out_path), "-f"], stdin=subprocess.PIPE,
                                stderr=subprocess.PIPE)
        cw = B.CountingWriter(proc.stdin)
        try:
            B.write_tar_stream(ents, [], cw)
        finally:
            proc.stdin.close()
        err = proc.stderr.read().decode()
        rc = proc.wait()
        if rc != 0:
            raise SystemExit(f"zstd failed for {name} {mode}: {err}")
        secs = time.time() - t0
        size = out_path.stat().st_size
        out_path.unlink()  # keep disk light
        rec["modes"][mode] = {
            "level": level, "long": long_, "archive_bytes": size, "tar_bytes": cw.n,
            "seconds": round(secs, 3), "ratio": round(cw.n / size, 3),
            "bytes_per_s": int(cw.n / secs) if secs else None,
        }
        print(f"{name:<18} {mode:<5} payload {payload/1e6:8.2f} MB  tar {cw.n/1e6:8.2f} MB  "
              f"zst {size/1e6:8.2f} MB  ratio {cw.n/size:5.2f}x  {secs:6.2f} s")
        results["samples"][name] = rec
        save(results)
    return rec


def save(results):
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(results, indent=1) + "\n")


def build_slice_claims():
    WORK.mkdir(parents=True, exist_ok=True)
    dst = WORK / f"claims-cards-head{SLICE_CLAIMS}.jsonl"
    if dst.exists():
        return dst
    with open(REPO / CLAIMS_LANE, "rb") as src, open(dst, "wb") as out:
        for i, line in enumerate(src):
            if i >= SLICE_CLAIMS:
                break
            out.write(line)
    return dst


def pick_cards():
    cards_root = REPO / "data" / "cards"
    fams = sorted(d for d in cards_root.iterdir() if d.is_dir() and not d.name.startswith("_"))
    picked = []
    for fam in fams:
        names = sorted(d for d in fam.iterdir() if d.is_dir() and (d / "card.json").exists())
        picked.extend(names)
    # take evenly across families so the sample is not one distro
    if len(picked) > CARD_SAMPLE:
        step = len(picked) / CARD_SAMPLE
        picked = [picked[int(i * step)] for i in range(CARD_SAMPLE)]
    return picked


def build_cards_jsonl(card_dirs):
    WORK.mkdir(parents=True, exist_ok=True)
    dst = WORK / f"cards-shard-{len(card_dirs)}.jsonl"
    if dst.exists():
        return dst
    with open(dst, "w") as out:
        for d in card_dirs:
            rec = {"path": d.relative_to(REPO / "data" / "cards").as_posix(),
                   "card": json.loads((d / "card.json").read_text())}
            fields = {}
            fdir = d / "fields"
            if fdir.is_dir():
                for f in sorted(fdir.iterdir()):
                    if f.suffix == ".json":
                        fields[f.name] = json.loads(f.read_text())
            if fields:
                rec["fields"] = fields
            prov = d / "provenance.jsonl"
            if prov.exists():
                rec["provenance"] = [json.loads(l) for l in prov.read_text().splitlines() if l.strip()]
            out.write(json.dumps(rec, separators=(",", ":")) + "\n")
    return dst


def head_slice(relpath, nbytes=256 * 1024 * 1024):
    """First nbytes of a large file (SQLite DBs: 256 MiB slices for a ratio estimate)."""
    WORK.mkdir(parents=True, exist_ok=True)
    tag = relpath.replace("/", "_").replace(".", "_")
    dst = WORK / f"{tag}.head{nbytes}.slice"
    if not (dst.exists() and dst.stat().st_size == nbytes):
        with open(REPO / relpath, "rb") as src, open(dst, "wb") as out:
            out.write(src.read(nbytes))
    return dst


def docs_slice():
    WORK.mkdir(parents=True, exist_ok=True)
    dst = WORK / "docs-slice.tar"
    files = walk_files(REPO / "data" / "docs" / "ubuntu")
    picked, total = [], 0
    for f in files:
        if total >= DOCS_SAMPLE_BYTES:
            break
        picked.append(f)
        total += f.stat().st_size
    return picked, total


DU_CACHE: dict = {}


def du_gib(rel):
    if rel not in DU_CACHE:
        out = subprocess.check_output(["du", "-sk", str(REPO / rel)]).decode().split()[0]
        DU_CACHE[rel] = int(out) * 1024
    return DU_CACHE[rel]


# --------------------------------------------------------------------------- estimate

# Measured ratio per store class (filled from the samples JSON at runtime).
STORE_MAP = [
    # (store label, path, ratio class, note, in_core)
    ("cards (baseline)", "data/cards", "cards", "store/cards/<family> sharded JSONL", True),
    ("cards-development", "data/cards-development", "cards", "store/cards/<family> sharded JSONL", True),
    ("claims ledger JSONL lanes", "data/claims", "claims-jsonl", "excl. claims.db (see next row)", True),
    ("claims.db (SQLite index)", "data/claims/claims.db", "sqlite-claims", "shipped or rebuilt at extract", True),
    ("graph/cards-full.db", "data/graph/cards-full.db", "graph-full", "SQLite, 256 MiB slice sample", True),
    ("graph/dev.db", "data/graph/dev.db", "graph-dev", "SQLite, 256 MiB slice sample", True),
    ("graph/graph.db", "data/graph/graph.db", "graph-small", "SQLite, measured whole", True),
    ("graph json (cards graph)", "data/graph/cards", "claims-jsonl", "JSON graph lane", True),
    ("docs corpus", "data/docs", "docs", "docs store", True),
    ("docs-development", "data/docs-development", "docs", "docs store (dev)", True),
    ("system surface", "data/system", "system", "measured directly", True),
    ("embeddings idx (.npz vectors)", "data/emb/idx", "npz", "vectors; weights excluded", True),
    ("adapters / mechanics", "data/adapters", "json-text", "scripts + templates", True),
    ("adapt-rt", "data/adapt-rt", "json-text", "runtime adaptation records", True),
    ("lingual", "data/lingual", "lingual", "accepted release only", True),
    ("knobs", "data/knobs", "json-text", "raw 20M + bin 40M + state 42M", True),
    ("packages", "data/packages", "system", "small text snapshots", True),
    ("capability + lexicon", "data/claims/capabilities", "cap", "with census/ops lanes", True),
    ("development (raw dev captures)", "data/development", "claims-jsonl", "raw-ish; extended scope only", False),
    ("programs (raw captures)", "data/programs", "excluded", "protocol 35 §10: not in the seed", False),
    ("sources (raw source snapshots)", "data/sources", "excluded", "protocol 35 §10: not in the seed", False),
    ("vm (VM images/pins)", "data/vm", "excluded", "protocol 35 §10: not in the seed", False),
    ("models (weights)", "data/models", "excluded", "protocol 35 §10: weights fetched separately", False),
]


def estimate(results, sizes):
    s = results["samples"]

    def ratio(sample, mode="-9L"):
        modes = s[sample]["modes"]
        return (modes[mode] if mode in modes else list(modes.values())[-1])["ratio"]

    cls = {
        "cards": ratio("cards-jsonl-3000"),
        "claims-jsonl": ratio("claims-200k"),
        "sqlite-claims": ratio("claims-db"),
        "graph-full": ratio("graph-cards-full-slice"),
        "graph-dev": ratio("graph-dev-slice"),
        "graph-small": ratio("graph-db"),
        "docs": ratio("docs-slice"),
        "system": ratio("system"),
        "npz": ratio("emb-npz"),
        "json-text": ratio("cap"),
        "lingual": ratio("lingual"),
        "cap": ratio("cap"),
    }
    rows = []
    core = 0
    ext = 0
    for label, path, k, note, in_core in STORE_MAP:
        raw = du_gib(path)
        if k == "excluded":
            rows.append({"store": label, "path": path, "raw_gib": round(raw / 2**30, 3),
                         "ratio_class": k, "ratio": None, "est_gib": 0.0, "in_core": False, "note": note})
            continue
        if path == "data/claims":
            raw = raw - du_gib("data/claims/claims.db")
        est = raw / cls[k]
        rows.append({"store": label, "path": path, "raw_gib": round(raw / 2**30, 3),
                     "ratio_class": k, "ratio": cls[k], "est_gib": round(est / 2**30, 3),
                     "in_core": in_core, "note": note})
        if in_core:
            core += est
        else:
            ext += est
    # cap row: data/claims/capabilities only 1.4MB; add census + ops + lexicon measured in the pack
    return {
        "ratio_classes": {k: v for k, v in cls.items()},
        "rows": rows,
        "core_est_gib": round(core / 2**30, 2),
        "core_plus_development_est_gib": round((core + ext) / 2**30, 2),
        "raw_core_gib": round(sum(r["raw_gib"] for r in rows if r["in_core"]), 2),
        "sizes_gib": {r["path"]: r["raw_gib"] for r in rows},
        "basis": "est = raw bytes / median measured ratio of the store's class (-9 --long=27); "
                 "samples, not the full stores; cards ratio from the sharded JSONL sample",
    }


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", default=None)
    ap.add_argument("--force", action="store_true")
    ap.add_argument("--estimate", action="store_true")
    ap.add_argument("--estimate-only", action="store_true", help="skip samples; compute the estimate from cached results")
    a = ap.parse_args(argv)
    WORK.mkdir(parents=True, exist_ok=True)
    results = json.loads(OUT.read_text()) if OUT.exists() else {"samples": {}}
    DU_CACHE.update(results.get("du_kib", {}))

    if a.estimate_only:
        est = estimate(results, None)
        results["du_kib"] = DU_CACHE
        results["estimate"] = est
        save(results)
        print(json.dumps({k: est[k] for k in ("ratio_classes", "core_est_gib",
                                              "core_plus_development_est_gib", "raw_core_gib")}, indent=1))
        for r in est["rows"]:
            print(f"{r['store']:<38} {r['raw_gib']:7.2f} GiB  x{r['ratio'] or 0:<6}  -> {r['est_gib']:7.2f} GiB  "
                  f"{'core' if r['in_core'] else 'out'}")
        return 0

    slice_path = build_slice_claims()
    card_dirs = pick_cards()
    card_files = []
    for d in card_dirs:
        for f in walk_files(d):
            card_files.append((f"store/cards/{d.parent.name}/{d.name}/{f.relative_to(d).as_posix()}", f))
    cards_jsonl = build_cards_jsonl(card_dirs)
    doc_files, doc_bytes = docs_slice()

    samples = {
        "lingual": ([("store/lingual/2026-12-26.3/" + f.relative_to(REPO / "data/lingual/releases/2026-12-26.3").as_posix(), f)
                     for f in walk_files(REPO / "data/lingual/releases/2026-12-26.3")]
                    + [("store/lingual/index.sqlite", REPO / "data/lingual/index.sqlite"),
                       ("store/lingual/subjects.json", REPO / "data/lingual/subjects.json")],
                    ["-3", "-9", "-9L", "-19L"]),
        "cap": ([("store/cap/probes/" + f.relative_to(REPO / "probes/capabilities").as_posix(), f)
                 for f in walk_files(REPO / "probes/capabilities")]
                + [(f"store/cap/claims/{sid}/" + f.name, f)
                   for sid in ("capabilities", "capability-census", "capability-ops")
                   for f in walk_files(REPO / "data/claims" / sid)],
                ["-3", "-9", "-9L", "-19L"]),
        "lex": ([("store/lex/capability_lexicon.json", REPO / "probes/runtime/capability_lexicon.json")],
                ["-3", "-9", "-9L", "-19L"]),
        "system": ([("store/surface/system/" + f.relative_to(REPO / "data/system").as_posix(), f)
                    for f in walk_files(REPO / "data/system")
                    if f.name != "_vm_store.json" and not f.name.endswith(".DS_Store")],
                   ["-3", "-9", "-9L"]),
        "claims-200k": ([("store/claims/cards/2026-12-26.jsonl", slice_path)], ["-3", "-9", "-9L"]),
        "graph-cards-full-slice": ([("store/graph/cards-full.db:head256", head_slice("data/graph/cards-full.db"))], ["-3", "-9L"]),
        "graph-dev-slice": ([("store/graph/dev.db:head256", head_slice("data/graph/dev.db"))], ["-3", "-9L"]),
        "claims-db-slice": ([("index/claims.db:head256", head_slice("data/claims/claims.db"))], ["-3", "-9L"]),
        "claims-db": ([("index/claims.db", REPO / "data/claims/claims.db")], ["-3", "-9L"]),
        "graph-db": ([("store/graph/graph.db", REPO / "data/graph/graph.db")], ["-3", "-9L"]),
        "cards-files-3000": (card_files, ["-3", "-9L"]),
        "cards-jsonl-3000": ([("store/cards/cards.jsonl", cards_jsonl)], ["-3", "-9", "-9L"]),
        "emb-npz": ([("index/emb/bge-small__main.npz", REPO / "data/emb/idx/bge-small__main.npz")], ["-3", "-9"]),
        "docs-slice": ([("store/docs/ubuntu/" + f.relative_to(REPO / "data/docs/ubuntu").as_posix(), f) for f in doc_files],
                       ["-9L"]),
    }
    only = set(a.only.split(",")) if a.only else None
    for name, (pairs, modes) in samples.items():
        if only and name not in only:
            continue
        print(f"== {name}: {len(pairs)} files, {sum(os.path.getsize(s) for _, s in pairs)/1e6:.2f} MB")
        measure(name, pairs, modes, results, force=a.force)

    if a.estimate:
        sizes = {p: du_gib(p) for _, p, _, _, _ in STORE_MAP}
        est = estimate(results, sizes)
        results["du_kib"] = DU_CACHE
        results["estimate"] = est
        save(results)
        print(json.dumps({k: est[k] for k in ("ratio_classes", "core_est_gib",
                                              "core_plus_development_est_gib", "raw_core_gib")}, indent=1))
        for r in est["rows"]:
            print(f"{r['store']:<38} {r['raw_gib']:7.2f} GiB  x{r['ratio'] or 0:<6}  -> {r['est_gib']:7.2f} GiB  "
                  f"{'core' if r['in_core'] else 'out'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
