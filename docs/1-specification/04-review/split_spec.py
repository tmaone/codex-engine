#!/usr/bin/env python3
"""Deterministic byte-exact split of the Codex Engine spec v2.1 into 5 review chunks.

Every source byte lands in exactly one output file; reassembling the slices in original
order reproduces the source byte-for-byte (sha256 checked). Run once from anywhere:

    python3 docs/1-specification/04-review/split_spec.py

Writes the five chunk files plus MANIFEST.json beside this script.
"""
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
SRC = REPO / "docs/1-specification/codex-engine-spec-v2.1.md"
OUT = HERE

raw = SRC.read_bytes()
text = raw.decode("utf-8")
lines = text.splitlines(keepends=True)

# byte offset of the start of each 1-indexed line
offsets = [0]
for line in lines:
    offsets.append(offsets[-1] + len(line.encode("utf-8")))

# collect h1/h2 headings outside fenced code blocks
fence = False
headings = []  # (line_no_1based, heading_text)
for i, line in enumerate(lines, 1):
    s = line.rstrip("\n")
    st = s.lstrip()
    if st.startswith("```") or st.startswith("~~~"):
        fence = not fence
        continue
    if not fence and (s.startswith("# ") or s.startswith("## ")):
        headings.append((i, s))

def line_of(prefix: str) -> int:
    hits = [(n, h) for n, h in headings if h.startswith(prefix)]
    if len(hits) != 1:
        raise SystemExit(f"heading prefix {prefix!r}: expected exactly 1 match, got {hits}")
    return hits[0][0]

B = {
    "part2": line_of("# Part II — Architecture"),
    "ch12": line_of("## 12. Domains"),
    "part3": line_of("# Part III — The system end to end"),
    "part4": line_of("# Part IV — Implementation and algorithms"),
    "annexA": line_of("## Annex A — Definitions"),
    "annexB": line_of("## Annex B — Functional requirements"),
    "annexE": line_of("## Annex E — Decisions"),
    "annexF": line_of("## Annex F — Open questions"),
}
END = len(lines) + 1  # exclusive end line number

def off(line_no: int) -> int:
    return len(raw) if line_no >= END else offsets[line_no - 1]

plan = {
    "00_anchor_prefix.md": [
        (1, B["part2"], "front matter + Contents + Part I (Ch 1-5)"),
        (B["annexA"], B["annexB"], "Annex A — Definitions"),
        (B["annexE"], B["annexF"], "Annex E — Decisions"),
    ],
    "01_part2a_arch_core.md": [
        (B["part2"], B["ch12"], "Part II marker + Ch 6-11"),
    ],
    "02_part2b_arch_grounding.md": [
        (B["ch12"], B["part3"], "Part II Ch 12-19"),
    ],
    "03_part3_end_to_end.md": [
        (B["part3"], B["part4"], "Part III marker + Ch 20-23"),
    ],
    "04_part4_impl_and_ledgers.md": [
        (B["part4"], B["annexA"], "Part IV marker + Ch 24-29 + Annexes marker"),
        (B["annexB"], B["annexE"], "Annexes B, C, D"),
        (B["annexF"], END, "Annexes F, G, H, I, J, K, L"),
    ],
}

manifest = {
    "source": str(SRC.relative_to(REPO)),
    "source_bytes": len(raw),
    "source_sha256": hashlib.sha256(raw).hexdigest(),
    "source_lines": len(lines),
    "files": [],
}

covered = []
for name, slices in plan.items():
    parts = []
    file_slices = []
    for s_line, e_line, label in slices:
        s, e = off(s_line), off(e_line)
        covered.append((s, e, name))
        parts.append(raw[s:e])
        file_slices.append({
            "label": label,
            "start_line": s_line,
            "end_line_inclusive": e_line - 1,
            "start_byte": s,
            "end_byte_exclusive": e,
            "bytes": e - s,
            "sha256": hashlib.sha256(raw[s:e]).hexdigest(),
        })
    data = b"".join(parts)
    (OUT / name).write_bytes(data)
    manifest["files"].append({
        "name": name,
        "bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
        "slices": file_slices,
    })

covered.sort()
pos = 0
rebuilt = []
for s, e, name in covered:
    if s != pos:
        raise SystemExit(f"coverage gap/overlap at byte {pos}: next slice starts {s} ({name})")
    rebuilt.append(raw[s:e])
    pos = e
if pos != len(raw):
    raise SystemExit(f"coverage ends at {pos}, source is {len(raw)}")
rebuilt_bytes = b"".join(rebuilt)
assert rebuilt_bytes == raw, "reassembled bytes differ from source"
total = sum(f["bytes"] for f in manifest["files"])
assert total == len(raw), (total, len(raw))

manifest["sum_file_bytes"] = total
manifest["bytes_sum_matches"] = total == len(raw)
manifest["reassembly_sha256"] = hashlib.sha256(rebuilt_bytes).hexdigest()
manifest["reassembly_identical"] = rebuilt_bytes == raw
(OUT / "MANIFEST.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")

print(f"source: {len(raw)} bytes, {len(lines)} lines, sha256={manifest['source_sha256']}")
for f in manifest["files"]:
    print(f"{f['name']:34s} {f['bytes']:>7d} bytes  sha256={f['sha256'][:16]}…")
print(f"SUM file bytes = {total}  matches source: {total == len(raw)}")
print(f"reassembly identical: {rebuilt_bytes == raw}")
