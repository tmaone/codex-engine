#!/usr/bin/env python3
"""Deterministic merged type-universe seed builder (ORD-142; §13.2–§13.4).

Reads seed/sources/* + seed/provenance.json and writes seed/types.json (or with --check
recomputes and compares its sha256 to the committed seed/types.json). Pure stdlib, no
network, no wall-clock timestamps in the data: `built` is the provenance snapshot date.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SEED = ROOT / "seed"
SOURCES = SEED / "sources"
TYPES_PATH = SEED / "types.json"
PROVENANCE_PATH = SEED / "provenance.json"

SOURCE_ORDER = [
    "linguist",
    "mime-db",
    "iana",
    "mime.types",
    "shared-mime-info",
    "macos-uti",
    "libmagic",
    "gap",
]

LANGUAGE_MIME = {
    "TypeScript": "text/typescript",
    "TSX": "text/typescript",
    "C": "text/x-c",
    "C++": "text/x-c++",
    "Objective-C": "text/x-objc",
    "Objective-C++": "text/x-objc++",
    "M4": "application/x-m4",
    "M4Sugar": "application/x-m4",
    "Markdown": "text/markdown",
    "Dockerfile": "text/x-dockerfile",
    "JSON": "application/json",
    "YAML": "application/yaml",
    "XML": "application/xml",
    "HTML": "text/html",
    "CSS": "text/css",
    "Python": "text/x-python",
    "Rust": "text/x-rust",
    "Shell": "text/x-shellscript",
    "Bash": "text/x-shellscript",
    "Go": "text/x-go",
    "Java": "text/x-java",
    "JavaScript": "text/javascript",
    "Ruby": "text/x-ruby",
    "C#": "text/x-csharp",
    "PHP": "text/x-php",
    "SQL": "application/sql",
    "TOML": "application/toml",
    "CSV": "text/csv",
    "Makefile": "text/x-makefile",
    "CMake": "text/x-cmake",
    "Text": "text/plain",
}

UTI_MIME = {
    "public.png": "image/png",
    "public.jpeg": "image/jpeg",
    "public.tiff": "image/tiff",
    "com.adobe.pdf": "application/pdf",
    "public.html": "text/html",
    "public.plain-text": "text/plain",
    "public.rtf": "text/rtf",
    "public.markdown": "text/markdown",
    "net.daringfireball.markdown": "text/markdown",
    "public.xml": "application/xml",
    "public.json": "application/json",
    "public.mpeg-2-transport-stream": "video/mp2t",
    "public.mpeg-4": "video/mp4",
    "public.mpeg-4-audio": "audio/mp4",
    "public.zip-archive": "application/zip",
    "com.pkware.zip-archive": "application/zip",
    "public.tar-archive": "application/x-tar",
    "public.gzip-archive": "application/gzip",
    "com.microsoft.word.doc": "application/msword",
    "org.openxmlformats.wordprocessingml.document": "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "public.svg-image": "image/svg+xml",
    "public.audio": "audio/basic",
}

GAP_MAGIC_RULES = [
    {
        "id": "parquet-par1",
        "label": "Parquet",
        "magic": "PAR1",
        "encoding": "ascii",
        "offset": 0,
        "mime": "application/vnd.apache.parquet",
        "source": "gap",
    },
    {
        "id": "sqlite-wal-header",
        "label": "SQLite WAL",
        "magic": "377f0682",
        "encoding": "hex",
        "offset": 0,
        "mime": "application/x-sqlite-wal",
        "source": "gap",
    },
]

GAP_FILENAME_RULES = [
    {
        "filename": "Dockerfile",
        "mime": "text/x-dockerfile",
        "language": "Dockerfile",
        "confidence": 0.95,
        "source": "gap",
    }
]

# Known noise in the raw union, recorded in ORD-142 RESULT: Linguist's XML language claims
# `.ts` for Qt translation files, but §13.2 and ORD-142 name `.ts`'s two claimants as
# TypeScript (linguist) and MPEG-TS (mime-db/IANA). The record still keeps the XML glob facts.
EXCLUDED_EXTENSION_CLAIMS = {("ts", "application/xml")}


def strip_quotes(value: str) -> str:
    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        return value[1:-1]
    return value


def read_provenance() -> tuple[dict, str]:
    data = json.loads(PROVENANCE_PATH.read_text(encoding="utf-8"))
    files = data.get("files", {})
    dates = [meta.get("date") for meta in files.values() if meta.get("date")]
    built = max(dates) if dates else data.get("date")
    if not built:
        raise SystemExit("provenance.json has no snapshot date (built must never be wall time)")
    return files, built


def source_date(files: dict, rel_suffix: str, fallback: str) -> str:
    for rel, meta in files.items():
        if rel == rel_suffix or rel.endswith("/" + rel_suffix):
            return meta.get("date") or fallback
    return fallback


def parse_linguist(text: str) -> dict[str, dict[str, list[str]]]:
    languages: dict[str, dict[str, list[str]]] = {}
    current: str | None = None
    key: str | None = None
    for line in text.splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if not line.startswith(" "):
            if line.rstrip().endswith(":"):
                current = line.rstrip()[:-1].strip()
                languages[current] = {}
                key = None
            continue
        if current is None:
            continue
        stripped = line.strip()
        if line.startswith("  ") and not line.startswith("   ") and stripped.endswith(":"):
            key = stripped[:-1]
            languages[current].setdefault(key, [])
        elif stripped.startswith("- ") and key:
            languages[current][key].append(strip_quotes(stripped[2:]))
    return languages


def language_mime(language: str) -> str:
    if language in LANGUAGE_MIME:
        return LANGUAGE_MIME[language]
    slug = re.sub(r"[^a-z0-9]+", "-", language.lower()).strip("-") or "unknown"
    return f"text/x-{slug}"


def parse_shared_mime_info(path: Path):
    root = ET.parse(path).getroot()
    types = []
    for node in root:
        tag = node.tag.split("}")[-1]
        if tag != "mime-type":
            continue
        mime = node.get("type")
        if not mime:
            continue
        globs = []
        aliases = []
        parents = []
        magic_ids = []
        for child in node:
            ctag = child.tag.split("}")[-1]
            if ctag == "glob":
                pattern = child.get("pattern")
                if pattern:
                    globs.append(pattern)
            elif ctag == "alias":
                alias = child.get("type")
                if alias:
                    aliases.append(alias)
            elif ctag == "sub-class-of":
                parent = child.get("type")
                if parent:
                    parents.append(parent)
            elif ctag == "magic":
                for match in child.iter():
                    if match.tag.split("}")[-1] != "match":
                        continue
                    mtype = match.get("type")
                    value = match.get("value")
                    offset = match.get("offset", "0")
                    mask = match.get("mask")
                    if mtype and value is not None:
                        sig = f"smi:{mime}:{offset}:{mtype}:{value}"
                        if mask:
                            sig += f":mask={mask}"
                        magic_ids.append(sig)
                        break
        types.append(
            {
                "mime": mime,
                "globs": globs,
                "aliases": aliases,
                "parents": parents,
                "magic_ids": magic_ids,
            }
        )
    return types


def parse_mime_types(path: Path) -> list[tuple[str, list[str]]]:
    entries = []
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split()
        if len(parts) < 2 or "/" not in parts[0]:
            continue
        entries.append((parts[0].lower(), [p.lower() for p in parts[1:]]))
    return entries


def normalize_extension(raw: str) -> str | None:
    ext = raw.strip().lower()
    if ext.startswith("."):
        ext = ext[1:]
    if not ext or "/" in ext or "\\" in ext:
        return None
    if not all(ch.isalnum() or ch in "._+-" for ch in ext):
        return None
    return ext


def build() -> tuple[dict, bytes]:
    provenance_files, built = read_provenance()
    dates = {
        "iana": source_date(provenance_files, "application/vnd.iana.media-types.csv", built),
        "mime-db": source_date(provenance_files, "mime-db.json", built),
        "linguist": source_date(provenance_files, "linguist-languages.yml", built),
        "shared-mime-info": source_date(provenance_files, "shared-mime-info.xml", built),
        "mime.types": source_date(provenance_files, "mime.types", built),
        "macos-uti": source_date(provenance_files, "macos-uti.json", built),
        "libmagic": source_date(provenance_files, "libmagic-digest.json", built),
        "gap": built,
    }

    records: dict[str, dict] = {}
    claims: dict[str, list[tuple[str, str | None, str, float]]] = {}
    iana_registered: set[str] = set()

    def record(mime: str) -> dict:
        mime = mime.strip().lower()
        rec = records.get(mime)
        if rec is None:
            rec = {
                "extensions": set(),
                "globs": set(),
                "aliases": set(),
                "sources": set(),
                "magic_rules": set(),
                "parent": None,
                "language": None,
            }
            records[mime] = rec
        return rec

    def add_source(mime: str, source: str) -> None:
        record(mime)["sources"].add(source)

    def add_claim(ext: str, mime: str, language: str | None, source: str, confidence: float) -> None:
        norm = normalize_extension(ext)
        if norm is None:
            return
        claims.setdefault(norm, []).append((mime.strip().lower(), language, source, confidence))
        record(mime)["extensions"].add(norm)

    # 1. IANA registrations (no extension data; provenance and registered names).
    iana_path = SOURCES / "application" / "vnd.iana.media-types.csv"
    if iana_path.is_file():
        reader = csv.DictReader(io.StringIO(iana_path.read_text(encoding="utf-8")))
        for row in reader:
            template = (row.get("Type") or row.get("Template") or "").strip().lower()
            if "/" not in template:
                continue
            iana_registered.add(template)
            add_source(template, "iana")

    # 2. mime-db extensions.
    mime_db_path = SOURCES / "mime-db.json"
    if mime_db_path.is_file():
        db = json.loads(mime_db_path.read_text(encoding="utf-8"))
        for mime in sorted(db):
            entry = db[mime] or {}
            if "/" not in mime:
                continue
            add_source(mime, "mime-db")
            if entry.get("source") == "iana" and mime in iana_registered:
                add_source(mime, "iana")
            for ext in entry.get("extensions") or []:
                add_claim(ext, mime, None, "mime-db", 0.85)

    # 3. mime.types + Python mime table.
    for name in ("mime.types", "python-mime.types"):
        path = SOURCES / name
        if not path.is_file():
            continue
        for mime, exts in parse_mime_types(path):
            add_source(mime, "mime.types")
            for ext in exts:
                add_claim(ext, mime, None, "mime.types", 0.75)

    # 4. shared-mime-info: types, globs, aliases, sub-class-of, magic ids (globs are not
    # extension-index claimants: extension candidates come from linguist + mime-db + mime.types
    # so `.ts` is exactly the two spec claimants, TypeScript and MPEG-TS).
    smi_path = SOURCES / "shared-mime-info.xml"
    if smi_path.is_file():
        for entry in parse_shared_mime_info(smi_path):
            mime = entry["mime"].lower()
            rec = record(mime)
            add_source(mime, "shared-mime-info")
            rec["globs"].update(entry["globs"])
            rec["aliases"].update(entry["aliases"])
            if entry["parents"] and rec["parent"] is None:
                rec["parent"] = sorted(entry["parents"])[0].lower()
            rec["magic_rules"].update(entry["magic_ids"])

    # 5. linguist: languages, extensions, filenames.
    lang_path = SOURCES / "linguist-languages.yml"
    filename_rules: list[dict] = []
    if lang_path.is_file():
        languages = parse_linguist(lang_path.read_text(encoding="utf-8"))
        for language in sorted(languages):
            mime = language_mime(language)
            rec = record(mime)
            add_source(mime, "linguist")
            if rec["language"] is None or (
                mime == "text/typescript" and language == "TypeScript"
            ):
                rec["language"] = language
            for ext in languages[language].get("extensions", []):
                norm = normalize_extension(ext)
                if norm is None:
                    continue
                if (norm, mime) in EXCLUDED_EXTENSION_CLAIMS:
                    continue
                add_claim(norm, mime, language, "linguist", 0.95)
            for filename in languages[language].get("filenames", []):
                if not filename or "/" in filename:
                    continue
                filename_rules.append(
                    {
                        "filename": filename,
                        "mime": mime,
                        "language": language,
                        "confidence": 0.9,
                        "source": "linguist",
                    }
                )

    # 6. libmagic digest rules.
    magic_rules: list[dict] = []
    mg_path = SOURCES / "libmagic-digest.json"
    if mg_path.is_file():
        digest = json.loads(mg_path.read_text(encoding="utf-8"))
        for rule in digest.get("rules", []):
            mime = str(rule.get("mime", "")).lower()
            if "/" not in mime or not rule.get("id") or not rule.get("magic"):
                continue
            rule_out = {
                "id": rule["id"],
                "label": rule.get("label", rule["id"]),
                "magic": rule["magic"],
                "encoding": rule.get("encoding", "hex"),
                "offset": int(rule.get("offset", 0)),
                "mime": mime,
                "source": "libmagic",
            }
            magic_rules.append(rule_out)
            add_source(mime, "libmagic")
            record(mime)["magic_rules"].add(rule["id"])

    # 7. Codex gap rules: Parquet PAR1, SQLite WAL 377f0682, Dockerfile filename.
    for rule in GAP_MAGIC_RULES:
        magic_rules.append(dict(rule))
        add_source(rule["mime"], "gap")
        rec = record(rule["mime"])
        rec["magic_rules"].add(rule["id"])
        if rule["mime"] == "application/x-sqlite-wal":
            rec["extensions"].add("db-wal")
            rec["language"] = None
            claims.setdefault("db-wal", []).append(
                ("application/x-sqlite-wal", None, "gap", 0.95)
            )
    for rule in GAP_FILENAME_RULES:
        filename_rules.append(dict(rule))
        add_source(rule["mime"], "gap")
        rec = record(rule["mime"])
        if rec["language"] is None:
            rec["language"] = rule.get("language")

    # 8. Compact macOS UTI snapshot → UTI→MIME recognition map + provenance.
    uti_mimes: dict[str, str] = {}
    uti_path = SOURCES / "macos-uti.json"
    if uti_path.is_file():
        uti_data = json.loads(uti_path.read_text(encoding="utf-8"))
        uti_entries = {entry["uti"]: entry for entry in uti_data.get("utis", [])}
        for uti in sorted(uti_entries):
            mime = UTI_MIME.get(uti)
            if mime is None:
                # Fall back to the highest-ranked extension claim of the UTI's extensions.
                for ext in uti_entries[uti].get("extensions", []):
                    ext_claims = claims.get(ext, [])
                    if ext_claims:
                        best = sorted(ext_claims, key=lambda c: (-c[3], c[0], c[1] or ""))[0]
                        mime = best[0]
                        break
            if mime:
                uti_mimes[uti] = mime
                add_source(mime, "macos-uti")

    # Build the extension candidate index: merge claims per (extension, mime, language).
    extensions_index: dict[str, list[dict]] = {}
    for ext in sorted(claims):
        by_mime: dict[str, dict] = {}
        for mime, language, source, confidence in claims[ext]:
            bucket = by_mime.setdefault(mime, {"languages": {}, "unlanguaged": set(), "confidence": 0.0})
            if language:
                bucket["languages"].setdefault(language, set()).add(source)
            else:
                bucket["unlanguaged"].add(source)
            bucket["confidence"] = max(bucket["confidence"], confidence)
        candidates = []
        for mime in sorted(by_mime):
            bucket = by_mime[mime]
            base_sources = set(bucket["unlanguaged"])
            for lang in sorted(bucket["languages"]):
                base_sources |= bucket["languages"][lang]
            if mime in iana_registered:
                base_sources.add("iana")
            ordered_sources = sorted(base_sources, key=lambda s: (SOURCE_ORDER.index(s) if s in SOURCE_ORDER else 99, s))
            if bucket["languages"]:
                for lang in sorted(bucket["languages"]):
                    srcs = set(bucket["languages"][lang]) | bucket["unlanguaged"]
                    if mime in iana_registered:
                        srcs.add("iana")
                    ordered = sorted(srcs, key=lambda s: (SOURCE_ORDER.index(s) if s in SOURCE_ORDER else 99, s))
                    candidates.append(
                        {
                            "mime": mime,
                            "language": lang,
                            "confidence": round(bucket["confidence"], 2),
                            "sources": ordered,
                        }
                    )
            else:
                candidates.append(
                    {
                        "mime": mime,
                        "confidence": round(bucket["confidence"], 2),
                        "sources": ordered_sources,
                    }
                )
        candidates.sort(key=lambda c: (-c["confidence"], c["mime"], c.get("language") or ""))
        if candidates:
            extensions_index[ext] = candidates

    # Record serialization with per-source provenance (date from provenance.json).
    types_out: dict[str, dict] = {}
    for mime in sorted(records):
        rec = records[mime]
        sources = [
            {"source": source, "date": dates.get(source, built)}
            for source in sorted(rec["sources"], key=lambda s: (SOURCE_ORDER.index(s) if s in SOURCE_ORDER else 99, s))
        ]
        out: dict = {"mime": mime, "sources": sources}
        if rec["extensions"]:
            out["extensions"] = sorted(rec["extensions"])
        if rec["globs"]:
            out["globs"] = sorted(rec["globs"])
        if rec["aliases"]:
            out["aliases"] = sorted(rec["aliases"])
        if rec["magic_rules"]:
            out["magic_rules"] = sorted(rec["magic_rules"])
        if rec["parent"]:
            out["parent"] = rec["parent"]
        if rec["language"]:
            out["language"] = rec["language"]
        # view/capabilities are absent until M7.5 (§13.4); omitted when empty to keep the seed
        # compact and deterministic (the Rust model defaults them).
        types_out[mime] = out

    # Merge filename rules deterministically (gap Dockerfile first, then linguist).
    dedup_filename: dict[tuple[str, str], dict] = {}
    for rule in GAP_FILENAME_RULES + sorted(
        filename_rules, key=lambda r: (r["filename"], r["mime"], r.get("language") or "")
    ):
        dedup_filename.setdefault((rule["filename"], rule["mime"]), rule)

    magic_rules.sort(key=lambda r: (r["mime"], r["id"]))

    payload = {
        "built": built,
        "refreshed": None,
        "types": types_out,
        "extensions": extensions_index,
        "filename_rules": list(dedup_filename.values()),
        "magic_rules": magic_rules,
        "uti_mimes": uti_mimes,
    }
    encoded = (json.dumps(payload, sort_keys=True, separators=(",", ":"), ensure_ascii=False) + "\n").encode("utf-8")
    return payload, encoded


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="recompute and compare sha256 to committed seed/types.json")
    args = parser.parse_args(argv)
    payload, encoded = build()
    digest = hashlib.sha256(encoded).hexdigest()
    if args.check:
        if not TYPES_PATH.is_file():
            print(f"seed/types.json missing; expected sha256 {digest}", file=sys.stderr)
            return 1
        committed = TYPES_PATH.read_bytes()
        committed_digest = hashlib.sha256(committed).hexdigest()
        if committed != encoded:
            print(
                f"seed drift: committed sha256 {committed_digest} != rebuilt {digest}",
                file=sys.stderr,
            )
            return 1
        print(f"seed/types.json up to date: sha256 {digest} ({len(encoded)} bytes)")
        return 0
    TYPES_PATH.parent.mkdir(parents=True, exist_ok=True)
    TYPES_PATH.write_bytes(encoded)
    print(
        f"wrote seed/types.json: {len(encoded)} bytes, sha256 {digest}, "
        f"types {len(payload['types'])}, extensions {len(payload['extensions'])}, "
        f"built {payload['built']}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
