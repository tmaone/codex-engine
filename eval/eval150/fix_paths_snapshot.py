#!/usr/bin/env python3
"""The NixOS family dir was renamed/split mid-run (nixos-26.11 -> nixos-minimal-26.11 +
nixos-system-26.11). Remap the 16 nixos records to the dir that holds the same content, verify
the decoded-text sha256_16, and snapshot all 150 decoded texts so runs/scoring no longer depend on
the moving data tree."""
import hashlib, importlib.util, json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("ec", os.path.join(HERE, "e150_common.py"))
ec = importlib.util.module_from_spec(sp); sp.loader.exec_module(ec)

rows = ec.load_set()
OLD, NEW = "nixos-26.11-arm64-2026-12-23", "nixos-minimal-26.11-arm64-2026-12-23"
snap, bad, remapped = [], 0, 0
for r in rows:
    p = r["path"]
    if not os.path.exists(ec.ROOT + p) and OLD in p:
        p2 = p.replace(OLD, NEW)
        if os.path.exists(ec.ROOT + p2):
            r["path"] = p2
            r["family"] = NEW
            remapped += 1
    if not os.path.exists(ec.ROOT + r["path"]):
        bad += 1
        print("STILL MISSING", r["id"], r["path"])
        continue
    full, src = ec.doc_text(r)
    h = hashlib.sha256(full.encode("utf-8", "replace")).hexdigest()[:16]
    if h != r["sha256_16"]:
        bad += 1
        print("SHA MISMATCH", r["id"], r["program"], r["sha256_16"], h)
    snap.append({"id": r["id"], "path": r["path"], "text_source": src, "text": full, "sha256_16": h})
print("remapped", remapped, "bad", bad, "snapshot", len(snap))
if bad == 0:
    with open(ec.SURF + "EVAL-set-150.jsonl", "w") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    with open(HERE + "/snapshot-texts.jsonl", "w") as f:
        for s in snap:
            f.write(json.dumps(s, ensure_ascii=False) + "\n")
    print("wrote set + snapshot")
