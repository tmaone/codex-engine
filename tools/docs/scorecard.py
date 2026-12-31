#!/usr/bin/env python3
"""Refresh the measured numbers in docs/implementation/plans/SCORECARD.md.

Computes what can be counted from the tree (spec size, records, crates, lines, tests, orders,
carried items) and rewrites the block between the scorecard markers. Run after each sign-off:

    python3 tools/docs/scorecard.py
"""
from __future__ import annotations

import re
import subprocess
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCORECARD = ROOT / "docs/implementation/plans/SCORECARD.md"
BEGIN, END = "<!-- scorecard:begin -->", "<!-- scorecard:end -->"


def git(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True).stdout.strip()


def count(pattern: str, path: Path, flags: int = 0) -> int:
    rx = re.compile(pattern, flags)
    total = 0
    for p in path.rglob("*.rs") if path.is_dir() else [path]:
        try:
            total += len(rx.findall(p.read_text(errors="ignore")))
        except OSError:
            pass
    return total


def main() -> int:
    index = (ROOT / "docs/implementation/index/INDEX.md").read_text()
    m = re.search(r"Records: \*\*(\d+)\*\* — (.+)", index)
    records, breakdown = (m.group(1), m.group(2)) if m else ("?", "")
    m = re.search(r"Sections: \*\*(\d+)\*\* chunks", index)
    sections = m.group(1) if m else "?"
    chapters = len(re.findall(r"^\| \d+ \|", index, re.M))

    edition = (ROOT / "docs/implementation/spec/edition.md").read_text().splitlines()
    ed_line = next((l for l in edition[:8] if "consolidated" in l), "")
    ed_from = re.search(r"from ([^)]+)\)", ed_line)
    ed_version = "v3.14" if "SR-14" in ed_line or "v3.14" in ed_line else "?"

    crates = sorted(p.name for p in (ROOT / "crates").iterdir() if p.is_dir())
    rs = list((ROOT / "crates").rglob("*.rs"))
    lines = sum(len(p.read_text(errors="ignore").splitlines()) for p in rs)
    tests = count(r"#\[test\]", ROOT / "crates") + count(r"#\[tokio::test", ROOT / "crates")
    ignored = count(r"#\[ignore", ROOT / "crates")

    orders = sorted((ROOT / "docs/implementation/plans/dispatch").glob("ORD-*.md"))
    results_text = "\n".join(f.read_text() for f in (ROOT / "docs/implementation/plans").glob("*RESULTS*.md"))
    done, open_orders = 0, []
    for f in orders:
        num = f.name.split("-")[1]
        if "CONTINUE" in f.name or "config-secrets-vault" in f.name:
            continue  # a continuation prompt; a research order whose implementation is ORD-150
        body = ""
        m = re.search(r"(?m)^## RESULT\s*\n(.*)", f.read_text(), re.S)
        if m:
            body = m.group(1).strip()
        delivered = (body and "pending final" not in body.lower()) or f"ORD-{num}" in results_text
        if delivered:
            done += 1
        else:
            open_orders.append(num)
    queued = len(open_orders)

    carried = 0
    carried_files = 0
    for f in sorted((ROOT / "docs/implementation/plans").glob("*RESULTS*.md")):
        t = f.read_text()
        m = re.search(r"(?im)^##+\s*carried[^\n]*\n(.*?)(?=^## |\Z)", t, re.S)
        if m:
            bullets = [l for l in m.group(1).splitlines() if l.strip().startswith(("- ", "* "))]
            if bullets:
                carried += len(bullets)
                carried_files += 1

    check = subprocess.run(["python3", "tools/docs/check.py"], cwd=ROOT, capture_output=True, text=True)
    status = next((l for l in check.stdout.splitlines() if l.startswith("status:")), "")
    opens = re.search(r"q/open=(\d+)", status)
    openq = opens.group(1) if opens else "?"
    opens_d = re.search(r"dec/open=(\d+)", status)
    opend = opens_d.group(1) if opens_d else "?"

    head = git("log", "-1", "--format=%h %s")
    when = git("log", "-1", "--format=%cs")
    dirty = "dirty" if git("status", "--porcelain") else "clean"

    block = f"""{BEGIN}
*Refreshed by `python3 tools/docs/scorecard.py` on {date.today().isoformat()} — HEAD `{head}` ({when}, tree {dirty}).*

| measure | value |
|---|---|
| specification | {ed_version} — consolidated from {ed_from.group(1) if ed_from else "?"} |
| chapters · section chunks | {chapters} · {sections} |
| records | {records} ({breakdown}) |
| open records | {opend} decisions · {openq} questions (tracked, mostly forward-looking) |
| crates | {len(crates)} ({", ".join(crates)}) |
| Rust lines (crates/) | {lines:,} |
| test functions | {tests} `#[test]`/`#[tokio::test]` attributes, {ignored} ignored (last verified full run: see the newest RESULTS sign-off) |
| orders | {done} delivered (RESULT present) · {queued} open ({", ".join(open_orders) or "none"}) |
| carried items | {carried} bullets across {carried_files} results docs (the deferred ledger) |
{END}"""
    if SCORECARD.exists():
        text = SCORECARD.read_text()
        if BEGIN in text and END in text:
            text = re.sub(re.escape(BEGIN) + r".*?" + re.escape(END), lambda _: block, text, flags=re.S)
            SCORECARD.write_text(text)
    print(block)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
