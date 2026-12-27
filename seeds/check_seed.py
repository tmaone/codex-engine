#!/usr/bin/env python3
"""seeds/check_seed.py — validator for a seed pack (protocol 35 §3, §7, §9; task 2-R84).

Validates one seed manifest + its archive:
  - the manifest against seeds/seed-manifest.schema.json (seed-manifest/0.1)
  - archive sha256 + size against the manifest
  - every archive member against the manifest inventory (sha256, bytes; no extras, no gaps)
  - deterministic tar rules (mtime 0, uid/gid 0, mode 0644, uname/gname empty, sorted entries)
  - surfaces: files/bytes/counts recomputed, surface merkle sha, every file in exactly one surface
  - chunks: cover every file once, chunk sha and bytes recomputed
  - licence ledger: LICENCES.json travels and its sha matches, licence_summary rows carry
    attribution and licence; verbatim text under store/text/<sid> needs a permitting ledger row
  - BUILD-RECEIPT.json: tools, inputs merkle and file count match the manifest
  - compat / revision / core counts (expected file/record floors from the selection)
  - optional --rebuild: rebuild into a temp dir from the selection and compare archive sha256

Exit 0 = all checks pass, 1 = a check failed, 2 = usage/IO error.

  python3 seeds/check_seed.py --manifest seeds/dist/seed-capability-lingual-2026-12-27.0.manifest.json
  python3 seeds/check_seed.py --manifest M.json --rebuild
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
sys.path.insert(0, str(HERE))
import build_seed as B  # noqa: E402

META = {"LICENCES.json", "BUILD-RECEIPT.json"}
POINTER_HINTS = ("pointer only", "not allowed", "unstated", "no redistribution", "pointer-only")


class Report:
    def __init__(self):
        self.rows = []
        self.failed = 0
        self.warned = 0

    def ok(self, name, detail=""):
        self.rows.append(("PASS", name, detail))

    def fail(self, name, detail=""):
        self.rows.append(("FAIL", name, detail))
        self.failed += 1

    def warn(self, name, detail=""):
        self.rows.append(("WARN", name, detail))
        self.warned += 1

    def check(self, cond, name, detail=""):
        if cond:
            self.ok(name, detail)
        else:
            self.fail(name, detail)
        return bool(cond)


def validate_schema(manifest, rep: Report):
    schema = json.loads((HERE / "seed-manifest.schema.json").read_text())
    try:
        import jsonschema  # type: ignore
        v = jsonschema.Draft202012Validator(schema)
        errs = sorted(v.iter_errors(manifest), key=lambda e: list(e.absolute_path))
        if errs:
            for e in errs[:8]:
                rep.fail("schema", f"{'/'.join(map(str, e.absolute_path)) or '<root>'}: {e.message[:160]}")
        else:
            rep.ok("schema", "seed-manifest/0.1 valid")
    except ImportError:
        missing = [k for k in schema["required"] if k not in manifest]
        rep.check(not missing, "schema", "jsonschema unavailable; required keys checked"
                  + (f" missing={missing}" if missing else ""))


def classify_counts(entries, jsonl_records=None):
    c = {"files": 0, "bytes": 0, "jsonl_files": 0, "jsonl_records": 0, "json_files": 0,
         "sqlite_files": 0, "other_files": 0}
    for e in entries:
        k = B.classify(e["path"])
        c["files"] += 1
        c["bytes"] += e["bytes"]
        if k == "jsonl":
            c["jsonl_files"] += 1
            if jsonl_records is not None:
                c["jsonl_records"] += jsonl_records.get(e["path"], 0)
        elif k == "json":
            c["json_files"] += 1
        elif k == "sqlite":
            c["sqlite_files"] += 1
        else:
            c["other_files"] += 1
    return c


def scan_archive(manifest_path: Path, rep: Report):
    """Stream every archive once: member sha/size vs inventory, tar rules, order, meta digests,
    and jsonl record counts recounted from the stream."""
    m = json.loads(manifest_path.read_text())
    out = {}
    for pack in m["packs"]:
        inv = {e["path"]: e for e in pack["inventory"]}
        ap = manifest_path.parent / pack["archive"]
        if not rep.check(ap.exists(), f"{pack['name']}: archive exists", str(ap)):
            continue
        sha = B.sha256_file(ap)
        rep.check(sha == pack["sha256"], f"{pack['name']}: archive sha256", sha[:16] + "…")
        rep.check(ap.stat().st_size == pack["bytes"], f"{pack['name']}: archive bytes", f"{ap.stat().st_size:,}")
        proc = subprocess.Popen(["zstd", "-dc", str(ap)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        tar = tarfile.open(fileobj=proc.stdout, mode="r|")
        seen = []
        problems = {"sha": [], "size": [], "tar": [], "extra": [], "dup": []}
        jsonl_records = {}
        meta_sha, meta_raw = {}, {}
        last_store = None
        order_ok = True
        for ti in tar:
            if not ti.isfile():
                problems["extra"].append(f"non-file member {ti.name}")
                continue
            name = ti.name
            if name in seen:
                problems["dup"].append(name)
            seen.append(name)
            if name.startswith("store/"):
                if last_store is not None and name < last_store:
                    order_ok = False
                last_store = name
            if ti.mtime != 0 or ti.uid != 0 or ti.gid != 0 or ti.mode != 0o644 \
                    or ti.uname or ti.gname:
                problems["tar"].append(f"{name} mtime={ti.mtime} uid={ti.uid} gid={ti.gid} "
                                       f"mode={oct(ti.mode)} uname={ti.uname!r}")
            fh = tar.extractfile(ti)
            h = hashlib.sha256()
            size = 0
            nl = 0
            last = b"\n"
            pieces = []
            while True:
                b = fh.read(1 << 20)
                if not b:
                    break
                h.update(b)
                size += len(b)
                if name.endswith(".jsonl"):
                    nl += b.count(b"\n")
                    last = b[-1:]
                if name in META:
                    pieces.append(b)
            digest = h.hexdigest()
            e = inv.get(name)
            if e is None:
                if name not in META:
                    problems["extra"].append(name)
                else:
                    meta_sha[name] = digest
                    meta_raw[name] = b"".join(pieces)
                continue
            if size != e["bytes"]:
                problems["size"].append(f"{name}: manifest {e['bytes']} archive {size}")
            if digest != e["sha256"]:
                problems["sha"].append(name)
            if name.endswith(".jsonl"):
                recs = nl if last == b"\n" else nl + 1
                jsonl_records[name] = recs
        try:
            tar.close()
        except Exception:
            pass
        proc.stdout.close()
        rc = proc.wait()
        rep.check(rc == 0, f"{pack['name']}: zstd stream", f"rc={rc}")
        for k in ("dup", "extra", "size", "sha"):
            rep.check(not problems[k], f"{pack['name']}: members {k}",
                      f"{len(problems[k])} problem(s): {problems[k][:3]}" if problems[k] else "")
        rep.check(not problems["tar"], f"{pack['name']}: tar deterministic rules",
                  f"{len(problems['tar'])} bad: {problems['tar'][:2]}" if problems["tar"] else
                  "mtime 0, uid/gid 0, mode 0644, no uname/gname")
        rep.check(order_ok, f"{pack['name']}: tar entries sorted")
        missing = sorted(set(inv) - set(seen))
        rep.check(not missing, f"{pack['name']}: every manifest file in archive",
                  f"missing {len(missing)}: {missing[:3]}" if missing else f"{len(inv)} files")
        out[pack["name"]] = {"members": len(seen), "jsonl_records": jsonl_records,
                             "seen": set(seen), "meta_sha": meta_sha, "meta_raw": meta_raw}
    return out


def check_manifest(manifest_path: Path, scan: dict, rep: Report):
    m = json.loads(manifest_path.read_text())
    validate_schema(m, rep)
    rep.check(m["scope"] in ("family", "host", "all", "delta"), "scope", m["scope"])
    if m["scope"] in ("family", "host"):
        rep.check(bool(m.get("family")), "family set for family/host scope", str(m.get("family")))
    if m["scope"] == "host":
        rep.check(bool(m.get("host")), "host set for host scope", str(m.get("host")))
    rep.check(bool(re.match(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}(\.[0-9]+)?$", m["revision"])),
              "revision format", m["revision"])
    rep.check(bool(re.match(r"^\d+\.\d+$", m["seed_schema"])), "seed_schema semver", m["seed_schema"])
    rep.check(bool(m["compat"]["requires"]), "compat.requires non-empty", str(m["compat"]["requires"]))
    rep.check(bool(re.match(r"^[<>=!~^ ]*[0-9]+\.[0-9]+\.[0-9]+", str(m["compat"].get("codex_engine", "")))),
              "compat.codex_engine range", str(m["compat"].get("codex_engine")))
    sig = m["signature"]
    if sig["status"] == "placeholder":
        rep.warn("signature", "placeholder (unsigned) — key custody is Q112 (B8)")
    else:
        rep.check(bool(sig.get("sig")) and bool(sig.get("key_id")), "signature fields", str(sig.get("key_id")))

    for pack in m["packs"]:
        nm = pack["name"]
        inv = pack["inventory"]
        by_path = {e["path"]: e for e in inv}
        paths = [e["path"] for e in inv]
        sc = scan.get(nm, {})
        rep.check(paths == sorted(paths), f"{nm}: inventory sorted")
        rep.check(len(paths) == len(set(paths)), f"{nm}: inventory unique", f"{len(paths)} paths")
        rep.check(pack["files"] == len(inv), f"{nm}: pack.files", f"{pack['files']}")
        store_bytes = sum(e["bytes"] for e in inv)
        rep.check(pack["uncompressed_bytes"] == store_bytes, f"{nm}: uncompressed_bytes", f"{store_bytes:,}")
        rep.check(pack["tar_bytes"] >= store_bytes, f"{nm}: tar_bytes >= store bytes",
                  f"tar {pack['tar_bytes']:,} store {store_bytes:,}")
        exp_ratio = round(pack["tar_bytes"] / pack["bytes"], 3) if pack["bytes"] else 0
        rep.check(abs(pack["ratio"] - exp_ratio) < 0.01, f"{nm}: ratio",
                  f"{pack['ratio']} (recomputed {exp_ratio})")

        # surfaces
        names = [s["name"] for s in pack["surfaces"]]
        rep.check(len(names) == len(set(names)), f"{nm}: surface names unique", str(names))
        covered = {}
        for s in pack["surfaces"]:
            ents = [e for e in inv if e["surface"] == s["name"]]
            for e in ents:
                covered[e["path"]] = covered.get(e["path"], 0) + 1
            rep.check(s["files"] == len(ents), f"{nm}/{s['name']}: files", f"{s['files']}")
            rep.check(s["bytes"] == sum(e["bytes"] for e in ents), f"{nm}/{s['name']}: bytes")
            rep.check(s["sha256"] == B.merkle([(e["path"], e["sha256"], e["bytes"]) for e in ents]),
                      f"{nm}/{s['name']}: surface sha256")
            rep.check(bool(s["description"]), f"{nm}/{s['name']}: description")
            rep.check(s["formats"] == sorted({B.classify(e["path"]) for e in ents}),
                      f"{nm}/{s['name']}: formats", str(s["formats"]))
            c = classify_counts(ents, sc.get("jsonl_records"))
            rep.check(s["counts"] == c, f"{nm}/{s['name']}: counts recomputed",
                      f"files {c['files']} records {c['jsonl_records']}")
        bad = [p for p in paths if p not in covered]
        rep.check(not bad, f"{nm}: every file in exactly one surface", f"{len(bad)} uncovered")
        rep.check(all(v == 1 for v in covered.values()), f"{nm}: no file in two surfaces")
        pcounts = classify_counts(inv, sc.get("jsonl_records"))
        rep.check(pack["counts"] == pcounts, f"{nm}: pack counts recomputed")
        rep.check(m["counts"] == pcounts, f"{nm}: root counts == pack counts")

        # chunks: cover once; bytes recomputed; sha recomputed
        seen_chunks = {}
        for ch in pack["chunks"]:
            for p in ch["paths"]:
                seen_chunks[p] = seen_chunks.get(p, 0) + 1
            rep.check(ch["files"] == len(ch["paths"]), f"{nm}: chunk {ch['id'][7:23]}: files")
            rep.check(ch["bytes"] == sum(by_path[p]["bytes"] for p in ch["paths"]),
                      f"{nm}: chunk {ch['id'][7:23]}: bytes")
            digest = B.merkle([(p, by_path[p]["sha256"], by_path[p]["bytes"]) for p in ch["paths"]])
            rep.check(ch["sha256"] == digest, f"{nm}: chunk {ch['id'][7:23]}: sha256")
        rep.check(set(seen_chunks) == set(paths) and all(v == 1 for v in seen_chunks.values()),
                  f"{nm}: chunks cover every file once", f"{len(pack['chunks'])} chunks")

        # licence ledger (data/sources/LICENCES.json travels as LICENCES.json)
        led = m["licence"]
        rep.check("LICENCES.json" in sc.get("meta_sha", {}), f"{nm}: LICENCES.json travels in archive")
        rep.check(sc.get("meta_sha", {}).get("LICENCES.json") == led["ledger"]["sha256"],
                  f"{nm}: LICENCES.json sha == manifest.licence.ledger.sha256")
        ledger = {"sources": {}}
        if "LICENCES.json" in sc.get("meta_raw", {}):
            try:
                ledger = json.loads(sc["meta_raw"]["LICENCES.json"])
            except Exception:
                rep.fail(f"{nm}: LICENCES.json parses")
        rep.check(ledger.get("schema", "").startswith("source-licences"), f"{nm}: ledger schema",
                  str(ledger.get("schema")))
        for row in led["summary"].get("sources_included", []):
            sid = row["source_id"]
            if row.get("ledger") == "missing":
                rep.warn(f"{nm}: licence row {sid}", "no ledger row (internal T5/T6 lane) — allowed")
            else:
                rep.check(bool(row.get("attribution")), f"{nm}: attribution for {sid}")
                rep.check(bool(row.get("licence")), f"{nm}: licence for {sid}")
        for p in paths:
            if p.startswith("store/text/"):
                sid = p.split("/")[2]
                row = ledger.get("sources", {}).get(sid, {})
                red = (row.get("redistribution") or "").lower()
                rep.check(bool(row) and not any(h in red for h in POINTER_HINTS),
                          f"{nm}: verbatim text allowed for {sid}", f"redistribution={red[:60]}")
                rep.check(bool(row.get("attribution")), f"{nm}: attribution travels for {sid}")

        # BUILD-RECEIPT.json
        raw = sc.get("meta_raw", {}).get("BUILD-RECEIPT.json")
        if raw is None:
            rep.fail(f"{nm}: BUILD-RECEIPT.json travels in archive")
        else:
            try:
                rc = json.loads(raw)
            except Exception:
                rep.fail(f"{nm}: BUILD-RECEIPT.json parses"); rc = {}
            rep.check(rc.get("schema") == "seed-build-receipt/0.1", f"{nm}: receipt schema", str(rc.get("schema")))
            rep.check(rc.get("builder_sha256") == m["build"]["builder_sha256"], f"{nm}: receipt builder sha")
            rep.check(rc.get("inputs", {}).get("files") == len(inv), f"{nm}: receipt input file count")
            rep.check(rc.get("inputs", {}).get("inventory_merkle_sha256")
                      == B.merkle([(e["path"], e["sha256"], e["bytes"]) for e in inv]),
                      f"{nm}: receipt input merkle")
            rep.check(rc.get("inputs", {}).get("licence_ledger_sha256") == led["ledger"]["sha256"],
                      f"{nm}: receipt ledger sha")
            rep.check(rc.get("tools", {}).get("zstd") == m["build"]["zstd"], f"{nm}: receipt zstd version",
                      str(rc.get("tools", {}).get("zstd")))
            rep.check(rc.get("seed_id") == m["seed_id"] and rc.get("revision") == m["revision"],
                      f"{nm}: receipt seed_id/revision")
    return m


def check_expected(m: dict, expected: dict, rep: Report):
    for surf, exp in expected.items():
        for pack in m["packs"]:
            s = next((x for x in pack["surfaces"] if x["name"] == surf), None)
            if s is None:
                rep.fail(f"expected/{surf}", "surface not in pack")
                continue
            if "files_min" in exp:
                rep.check(s["files"] >= exp["files_min"], f"expected/{surf}: files >= {exp['files_min']}",
                          f"{s['files']}")
            if "records_min" in exp:
                rep.check(s["counts"].get("jsonl_records", 0) >= exp["records_min"],
                          f"expected/{surf}: records >= {exp['records_min']}",
                          f"{s['counts'].get('jsonl_records', 0)}")


def rebuild_check(manifest_path: Path, rep: Report):
    m = json.loads(manifest_path.read_text())
    sel_path = REPO / m["build"]["selection"]["path"]
    if not sel_path.exists():
        rep.fail("rebuild", f"selection not found: {sel_path}")
        return
    lvl = m["build"]["compression"]["level"]
    lng = m["build"]["compression"]["long"]
    base = HERE / "dist" if (HERE / "dist").exists() else None
    tmp = Path(tempfile.mkdtemp(prefix="seed-rebuild-", dir=str(base) if base else None))
    src_root = (REPO / m["build"].get("source_root", ".")).resolve()
    try:
        m2, _, _ = B.build(sel_path, REPO, tmp, lvl, lng, m["revision"], m["created"], quiet=True,
                           source_root=src_root)
        rep.check(m2["packs"][0]["sha256"] == m["packs"][0]["sha256"], "rebuild: same archive sha256",
                  f"{m2['packs'][0]['sha256'][:16]}…")
        rep.check(m2 == m, "rebuild: identical manifest")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main(argv=None):
    ap = argparse.ArgumentParser(description="Validate a codex-engine seed pack")
    ap.add_argument("--manifest", required=True)
    ap.add_argument("--expected", default=None,
                    help="expected-floors JSON ({surface:{files_min,records_min}}); default: selection 'expect'")
    ap.add_argument("--rebuild", action="store_true",
                    help="rebuild from the selection and compare the archive sha256")
    ap.add_argument("--json", action="store_true", help="print the report as JSON")
    a = ap.parse_args(argv)

    manifest_path = Path(a.manifest).resolve()
    if not manifest_path.exists():
        print(f"manifest not found: {manifest_path}", file=sys.stderr)
        return 2
    rep = Report()
    scan = scan_archive(manifest_path, rep)
    m = check_manifest(manifest_path, scan, rep)
    expected = None
    if a.expected:
        expected = json.loads(Path(a.expected).read_text())
    else:
        sel = REPO / m["build"]["selection"]["path"]
        if sel.exists():
            s = json.loads(sel.read_text())
            expected = {x["name"]: x["expect"] for x in s["surfaces"] if x.get("expect")}
    if expected:
        check_expected(m, expected, rep)
    if a.rebuild:
        rebuild_check(manifest_path, rep)

    if a.json:
        print(json.dumps({"rows": rep.rows, "failed": rep.failed, "warned": rep.warned}, indent=1))
    else:
        for status, name, detail in rep.rows:
            print(f"{status}  {name}" + (f" — {detail}" if detail else ""))
        npass = sum(1 for r in rep.rows if r[0] == "PASS")
        print(f"\n{'OK' if rep.failed == 0 else 'FAILED'}: {npass} pass, {rep.failed} fail, "
              f"{rep.warned} warn — {manifest_path.name}")
    return 0 if rep.failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
