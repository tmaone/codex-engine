#!/usr/bin/env python3
"""Fetch the manual, developer-run type-universe source snapshots (ORD-142).

Network happens here and only here; CI and the Rust build never fetch anything.
Usage (developer machine): python3 harvest/seed/fetch.py
Outputs: seed/sources/* and seed/provenance.json (one provenance record per file).
"""
from __future__ import annotations

import csv
import datetime as dt
import hashlib
import io
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SEED = ROOT / "seed"
SOURCES = SEED / "sources"
PINNED_MIME_DB = "1.54.0"
IANA_TOP = ["application", "audio", "font", "image", "message", "model", "multipart", "text", "video"]
IANA_BASE = "https://www.iana.org/assignments/media-types"
DATE = dt.date.today().isoformat()


def fetch(url: str, timeout: int = 60) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "codex-seed-fetch/1"})
    with urllib.request.urlopen(req, timeout=timeout) as response:
        return response.read()


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def write_snapshot(rel: str, data: bytes, provenance: dict, meta: dict) -> None:
    path = SOURCES / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    provenance[rel] = {
        "source": meta["source"],
        "version": meta["version"],
        "date": DATE,
        "sha256": sha256(data),
        "licence": meta["licence"],
        "url": meta["url"],
    }


def iana_snapshot(provenance: dict) -> None:
    rows = []
    for top in IANA_TOP:
        url = f"{IANA_BASE}/{top}.csv"
        raw = fetch(url)
        reader = csv.reader(io.StringIO(raw.decode("utf-8-sig")))
        header = next(reader, None)
        if header is None:
            continue
        for row in reader:
            if not row:
                continue
            # Each top-level CSV has Name,Template,Reference. Keep the Template (full type).
            if len(row) >= 3:
                rows.append((row[1].strip(), row[0].strip(), row[2].strip()))
    rows.sort(key=lambda item: item[0])
    out = io.StringIO()
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow(["Type", "Name", "Reference"])
    for template, name, reference in rows:
        writer.writerow([template, name, reference])
    write_snapshot(
        "application/vnd.iana.media-types.csv",
        out.getvalue().encode("utf-8"),
        provenance,
        {
            "source": "IANA media types registry (" + ", ".join(IANA_TOP) + " CSV exports)",
            "version": "registry fetched " + DATE,
            "licence": "ICANN terms; no licence statement in the registry",
            "url": IANA_BASE + "/",
        },
    )


def mime_db_snapshot(provenance: dict) -> None:
    url = f"https://cdn.jsdelivr.net/npm/mime-db@{PINNED_MIME_DB}/db.json"
    raw = fetch(url)
    # Compact stable JSON so the snapshot is deterministic and small.
    data = json.loads(raw.decode("utf-8"))
    encoded = json.dumps(data, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    write_snapshot(
        "mime-db.json",
        encoded,
        provenance,
        {
            "source": "mime-db (jshttp/mime-db)",
            "version": PINNED_MIME_DB,
            "licence": "MIT",
            "url": url,
        },
    )


def linguist_snapshot(provenance: dict) -> None:
    url = "https://raw.githubusercontent.com/github-linguist/linguist/main/lib/linguist/languages.yml"
    raw = fetch(url)
    write_snapshot(
        "linguist-languages.yml",
        raw,
        provenance,
        {
            "source": "GitHub Linguist languages.yml",
            "version": "main@" + DATE,
            "licence": "MIT",
            "url": url,
        },
    )


def shared_mime_info_snapshot(provenance: dict) -> None:
    url = "https://gitlab.freedesktop.org/xdg/shared-mime-info/-/raw/2.4/data/freedesktop.org.xml.in"
    raw = fetch(url)
    write_snapshot(
        "shared-mime-info.xml",
        raw,
        provenance,
        {
            "source": "shared-mime-info freedesktop.org.xml.in",
            "version": "2.4",
            "licence": "GPL-2.0-or-later",
            "url": url,
        },
    )


def mime_types_snapshot(provenance: dict) -> None:
    candidates = [Path("/etc/mime.types"), Path("/etc/apache2/mime.types")]
    chosen = next((path for path in candidates if path.is_file()), None)
    if chosen is None:
        print("warning: no system mime.types found; skipping", file=sys.stderr)
        return
    data = chosen.read_bytes()
    write_snapshot(
        "mime.types",
        data,
        provenance,
        {
            "source": f"system {chosen}",
            "version": f"{platform.system()} {platform.release()}",
            "licence": "public domain (Apache httpd mime.types header)",
            "url": "file://" + str(chosen),
        },
    )
    # Python's stdlib table is a small additional extension source if present.
    try:
        import mimetypes

        lines = []
        for mime, ext in sorted(mimetypes.types_map.items()):
            if ext.startswith("."):
                lines.append(f"{mime}\t{ext[1:]}")
        if lines:
            write_snapshot(
                "python-mime.types",
                ("\n".join(lines) + "\n").encode("utf-8"),
                provenance,
                {
                    "source": "Python stdlib mimetypes.types_map",
                    "version": platform.python_version(),
                    "licence": "PSF-2.0",
                    "url": "python:stdlib:mimetypes",
                },
            )
    except Exception as error:  # pragma: no cover - manual helper
        print("warning: python mimetypes not captured:", error, file=sys.stderr)


def macos_uti_snapshot(provenance: dict) -> None:
    if sys.platform != "darwin":
        print("warning: not macOS; skipping compact UTI snapshot", file=sys.stderr)
        return
    lsregister = (
        "/System/Library/Frameworks/CoreServices.framework/Frameworks/"
        "LaunchServices.framework/Support/lsregister"
    )
    if not Path(lsregister).is_file():
        print("warning: lsregister missing; skipping compact UTI snapshot", file=sys.stderr)
        return
    proc = subprocess.run([lsregister, "-dump"], capture_output=True, text=True, check=False)
    entries: dict[str, dict[str, set[str]]] = {}
    current: dict[str, object] = {}

    def flush() -> None:
        uti = current.get("uti")
        if not uti:
            return
        entry = entries.setdefault(str(uti), {"extensions": set(), "conforms_to": set()})
        entry["extensions"].update(current.get("extensions", set()))  # type: ignore[arg-type]
        entry["conforms_to"].update(current.get("conforms_to", set()))  # type: ignore[arg-type]

    for line in proc.stdout.splitlines():
        if line.startswith("uti:"):
            if current.get("uti") and current.get("uti") != line.split(":", 1)[1].strip():
                flush()
                current = {}
            current["uti"] = line.split(":", 1)[1].strip()
        elif line.startswith("type id:") and "uti" not in current:
            token = line.split(":", 1)[1].strip().split(" ", 1)[0]
            if token:
                current["uti"] = token
        elif line.startswith("conforms to:"):
            values = [v.strip() for v in line.split(":", 1)[1].split(",") if v.strip()]
            current.setdefault("conforms_to", set()).update(values)
        elif line.startswith("tags:"):
            tags = line.split(":", 1)[1]
            # Tags are comma separated; extension tags begin with a dot and are unquoted.
            for match in re.finditer(r"(?:^|,\s*)(\.[A-Za-z0-9][A-Za-z0-9.+-]*)", tags):
                ext = match.group(1)[1:].lower()
                if ext and all(ch.isalnum() or ch in "._+-" for ch in ext):
                    current.setdefault("extensions", set()).add(ext)
        elif line.startswith("---"):
            flush()
            current = {}
    flush()
    compact = [
        {
            "uti": uti,
            "extensions": sorted(entries[uti]["extensions"]),
            "conforms_to": sorted(entries[uti]["conforms_to"]),
        }
        for uti in sorted(entries)
        if entries[uti]["extensions"] or entries[uti]["conforms_to"]
    ]
    data = json.dumps(
        {"platform": f"macOS {platform.mac_ver()[0]}", "utis": compact},
        sort_keys=True,
        separators=(",", ":"),
        ensure_ascii=False,
    ).encode("utf-8")
    write_snapshot(
        "macos-uti.json",
        data,
        provenance,
        {
            "source": "macOS LaunchServices lsregister -dump compacted to {uti, extensions[], conforms_to[]}",
            "version": "macOS " + platform.mac_ver()[0],
            "licence": "system data (Apple)",
            "url": "lsregister -dump",
        },
    )


def libmagic_snapshot(provenance: dict) -> None:
    magic_dir = Path("/usr/share/file/magic")
    mgc = Path("/usr/share/file/magic.mgc")
    version = "libmagic (unavailable)"
    try:
        out = subprocess.run(["file", "--version"], capture_output=True, text=True, check=False)
        version = (out.stdout.splitlines() or [version])[0].strip()
    except OSError:
        pass
    rule_names = sorted(p.name for p in magic_dir.iterdir() if p.is_file()) if magic_dir.is_dir() else []
    rules = [
        {"id": "jpeg", "label": "JPEG", "magic": "ffd8ff", "encoding": "hex", "offset": 0, "mime": "image/jpeg"},
        {"id": "png", "label": "PNG", "magic": "89504e470d0a1a0a", "encoding": "hex", "offset": 0, "mime": "image/png"},
        {"id": "gif", "label": "GIF", "magic": "47494638", "encoding": "hex", "offset": 0, "mime": "image/gif"},
        {"id": "pdf", "label": "PDF", "magic": "255044462d", "encoding": "hex", "offset": 0, "mime": "application/pdf"},
        {"id": "zip", "label": "ZIP", "magic": "504b0304", "encoding": "hex", "offset": 0, "mime": "application/zip"},
        {"id": "gzip", "label": "GZIP", "magic": "1f8b", "encoding": "hex", "offset": 0, "mime": "application/gzip"},
        {"id": "sqlite", "label": "SQLite", "magic": "53514c69746520666f726d6174203300", "encoding": "hex", "offset": 0, "mime": "application/vnd.sqlite3"},
        {"id": "elf", "label": "ELF", "magic": "7f454c46", "encoding": "hex", "offset": 0, "mime": "application/x-executable"},
        {"id": "macho64", "label": "Mach-O 64", "magic": "feedfacf", "encoding": "hex", "offset": 0, "mime": "application/x-mach-binary"},
        {"id": "rtf", "label": "RTF", "magic": "7b5c727466", "encoding": "hex", "offset": 0, "mime": "text/rtf"},
        {"id": "webp", "label": "WebP", "magic": "52494646", "encoding": "hex", "offset": 0, "mime": "image/webp"},
        {"id": "ogg", "label": "Ogg", "magic": "4f676753", "encoding": "hex", "offset": 0, "mime": "application/ogg"},
    ]
    data = {
        "file_version": version,
        "magic_mgc_sha256": sha256(mgc.read_bytes()) if mgc.is_file() else None,
        "rule_names": rule_names,
        "rules": rules,
        "note": "Compact digest: libmagic rule-file names plus the common signatures used by recognition; codex-ground adds its own gap rules (PAR1, Dockerfile, 377f0682).",
    }
    encoded = json.dumps(data, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    write_snapshot(
        "libmagic-digest.json",
        encoded,
        provenance,
        {
            "source": "libmagic rule names + common magic signatures from the local file(1) database",
            "version": version,
            "licence": "BSD-2-clause-like (file/libmagic)",
            "url": "file:///usr/share/file/magic",
        },
    )


def main() -> int:
    SEED.mkdir(parents=True, exist_ok=True)
    SOURCES.mkdir(parents=True, exist_ok=True)
    provenance: dict[str, dict] = {}
    iana_snapshot(provenance)
    mime_db_snapshot(provenance)
    linguist_snapshot(provenance)
    shared_mime_info_snapshot(provenance)
    mime_types_snapshot(provenance)
    macos_uti_snapshot(provenance)
    libmagic_snapshot(provenance)
    payload = {"date": DATE, "files": provenance}
    (SEED / "provenance.json").write_text(
        json.dumps(payload, sort_keys=True, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    total = 0
    for rel, meta in sorted(provenance.items()):
        size = (SOURCES / rel).stat().st_size
        total += size
        print(f"{rel:50s} {size:9d} bytes  {meta['sha256'][:16]}")
    print(f"sources total: {total} bytes")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
