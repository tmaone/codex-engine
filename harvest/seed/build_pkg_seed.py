#!/usr/bin/env python3
"""Build/check the committed package-catalogue seed samples (ORD-143/T148).

The samples under ``seed/pkg/sources`` are compact, deterministic slices of the managers'
own indexes (real formats, not a private schema):

- brew.json: Homebrew ``brew info --json=v2 --formula`` / ``--cask`` objects (first 200
  formulae and 50 casks, sorted by name/token);
- nix.json: the meta map produced by the Nix sweep (first 100 attrs, sorted);
- debian/Packages: Debian ``Packages`` stanzas (first 100, sorted by Package);
- arch/desc: Arch sync-db ``desc`` records (first 100, sorted by NAME);
- alpine/APKINDEX: Alpine ``APKINDEX`` stanzas (first 100, sorted by P).

``--raw-dir DIR`` reconstructs the samples from full raw snapshots (network/harvest step,
never run in CI). ``--check`` verifies the committed samples against their canonical trim,
the provenance sha256 values, and the combined seed digest; it is deterministic and runs
in CI. No network and no wall-clock time are used.
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import lzma
import sys
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SEED_DIR = ROOT / "seed" / "pkg"
SOURCES_DIR = SEED_DIR / "sources"
PROVENANCE_PATH = SEED_DIR / "provenance.json"
DIGEST_PATH = SEED_DIR / "SEED.sha256"

BUILT = "2026-12-30"
LIMITS = {
    "brew_formulae": 200,
    "brew_casks": 50,
    "nix": 100,
    "debian": 100,
    "arch": 100,
    "alpine": 100,
}

MANAGER_META = {
    "brew": {
        "source": "Homebrew formula/cask JSON (brew info --json=v2)",
        "version": "Homebrew 7.0.24",
        "date": BUILT,
        "licence": "BSD-2-Clause (Homebrew data; individual package licences in the records)",
        "url": "https://formulae.brew.sh/api/formula.json",
        "path": "sources/brew.json",
    },
    "nix": {
        "source": "nixpkgs meta map (nix eval legacyPackages.aarch64-darwin .meta)",
        "version": "nixpkgs 27.05.20261230.c844c73",
        "date": BUILT,
        "licence": "MIT (nixpkgs; individual package licences in the license field)",
        "url": "https://channels.nixos.org/nixpkgs-unstable/nixexprs.tar.zst",
        "path": "sources/nix.json",
    },
    "debian": {
        "source": "Debian trixie main amd64 Packages",
        "version": "trixie main amd64 2026-12-30",
        "date": BUILT,
        "licence": "package metadata from the Debian archive index (individual licences apply)",
        "url": "https://deb.debian.org/debian/dists/trixie/main/binary-amd64/Packages.xz",
        "path": "sources/debian/Packages",
    },
    "arch": {
        "source": "Arch core x86_64 sync db (desc records)",
        "version": "core x86_64 2026-12-30",
        "date": BUILT,
        "licence": "package metadata from the Arch sync db (individual licences apply)",
        "url": "https://geo.mirror.pkgbuild.com/core/os/x86_64/core.db",
        "path": "sources/arch/desc",
    },
    "alpine": {
        "source": "Alpine v3.21 main x86_64 APKINDEX",
        "version": "v3.21 main x86_64 2026-12-30",
        "date": BUILT,
        "licence": "package metadata from the Alpine APKINDEX (individual licences apply)",
        "url": "https://dl-cdn.alpinelinux.org/alpine/v3.21/main/x86_64/APKINDEX.tar.gz",
        "path": "sources/alpine/APKINDEX",
    },
}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def canonical_json(value: object) -> bytes:
    return (json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False) + "\n").encode("utf-8")


def read_text(path: Path, compressed: str | None = None) -> str:
    if compressed == "xz" or path.suffix == ".xz":
        with lzma.open(path, "rt", encoding="utf-8") as handle:
            return handle.read()
    if compressed == "gz" or path.suffix == ".gz":
        with gzip.open(path, "rt", encoding="utf-8") as handle:
            return handle.read()
    return path.read_text(encoding="utf-8")


def split_stanzas(text: str) -> list[str]:
    normalized = text.replace("\r\n", "\n").replace("\r", "\n").strip()
    if not normalized:
        return []
    return [block.strip("\n") for block in normalized.split("\n\n") if block.strip()]


def field_of(stanza: str, prefix: str) -> str:
    for line in stanza.splitlines():
        if line.startswith(prefix):
            return line[len(prefix):].strip()
    return ""


def trim_brew(formula_raw: object, cask_raw: object) -> bytes:
    formulae = formula_raw.get("formulae", []) if isinstance(formula_raw, dict) else formula_raw
    casks = cask_raw.get("casks", []) if isinstance(cask_raw, dict) else cask_raw
    formulae = sorted((item for item in formulae if isinstance(item, dict)), key=lambda item: str(item.get("name", "")))
    casks = sorted((item for item in casks if isinstance(item, dict)), key=lambda item: str(item.get("token", "")))
    return canonical_json({"formulae": formulae[: LIMITS["brew_formulae"]], "casks": casks[: LIMITS["brew_casks"]]})


def trim_nix(raw: object) -> bytes:
    if not isinstance(raw, dict):
        return canonical_json({})
    picked = {name: raw[name] for name in sorted(raw)[: LIMITS["nix"]]}
    return canonical_json(picked)


def trim_debian_stanzas(text: str) -> bytes:
    stanzas = sorted(split_stanzas(text), key=lambda block: field_of(block, "Package: "))
    return ("\n\n".join(stanzas[: LIMITS["debian"]]) + "\n").encode("utf-8")


def arch_records(text: str) -> list[str]:
    """Arch ``desc`` records: each record starts at a ``%FILENAME%`` line (or ``%NAME%`` when
    the file has no FILENAME); fields inside a record are themselves blank-line separated."""
    normalized = text.replace("\r\n", "\n").replace("\r", "\n").strip()
    if not normalized:
        return []
    starts = [index for index, line in enumerate(normalized.splitlines()) if line == "%FILENAME%"]
    lines = normalized.splitlines()
    if not starts:
        starts = [index for index, line in enumerate(lines) if line == "%NAME%"]
    records = []
    for position, start in enumerate(starts):
        end = starts[position + 1] if position + 1 < len(starts) else len(lines)
        block = "\n".join(lines[start:end]).strip("\n")
        if block:
            records.append(block)
    return records


def trim_arch_records(text: str) -> bytes:
    records = arch_records(text)
    records.sort(key=lambda block: field_of(block, "%NAME%") or field_of(block, "%PKGNAME%") or field_of(block, "%BASE%"))
    picked = records[: LIMITS["arch"]]
    return ("\n\n".join(picked) + "\n").encode("utf-8")


def arch_records_from_db(path: Path) -> str:
    records = []
    with tarfile.open(path, "r:gz") as archive:
        for member in archive.getmembers():
            if member.isfile() and member.name.endswith("/desc"):
                handle = archive.extractfile(member)
                if handle is None:
                    continue
                records.append(handle.read().decode("utf-8").strip("\n"))
    records.sort(key=lambda block: field_of(block, "%NAME%") or field_of(block, "%PKGNAME%") or field_of(block, "%BASE%"))
    return "\n\n".join(records)


def trim_alpine_stanzas(text: str) -> bytes:
    stanzas = sorted(split_stanzas(text), key=lambda block: field_of(block, "P:"))
    return ("\n\n".join(stanzas[: LIMITS["alpine"]]) + "\n").encode("utf-8")


def alpine_index_from_tar(path: Path) -> str:
    with tarfile.open(path, "r:gz") as archive:
        for member in archive.getmembers():
            if member.isfile() and member.name.rsplit("/", 1)[-1] == "APKINDEX":
                handle = archive.extractfile(member)
                if handle is not None:
                    return handle.read().decode("utf-8")
    raise SystemExit(f"APKINDEX not found in {path}")


def combined_digest(provenance: dict) -> str:
    lines = []
    for name in sorted(provenance["managers"]):
        entry = provenance["managers"][name]
        lines.append(f"{entry['path']}:{entry['sha256']}\n")
    return sha256_bytes("".join(lines).encode("utf-8"))


def source_files() -> dict[str, Path]:
    return {
        "brew": SOURCES_DIR / "brew.json",
        "nix": SOURCES_DIR / "nix.json",
        "debian": SOURCES_DIR / "debian" / "Packages",
        "arch": SOURCES_DIR / "arch" / "desc",
        "alpine": SOURCES_DIR / "alpine" / "APKINDEX",
    }


def canonical_for(name: str, data: bytes) -> bytes:
    if name == "brew":
        value = json.loads(data.decode("utf-8"))
        return trim_brew(value.get("formulae", []), value.get("casks", []))
    if name == "nix":
        return trim_nix(json.loads(data.decode("utf-8")))
    if name == "debian":
        return trim_debian_stanzas(data.decode("utf-8"))
    if name == "arch":
        return trim_arch_records(data.decode("utf-8"))
    if name == "alpine":
        return trim_alpine_stanzas(data.decode("utf-8"))
    raise SystemExit(f"unknown source {name}")


def build_from_raw(raw_dir: Path) -> None:
    formula_raw = json.loads((raw_dir / "brew-formula.json").read_text(encoding="utf-8"))
    cask_raw = json.loads((raw_dir / "brew-cask.json").read_text(encoding="utf-8"))
    nix_raw = json.loads((raw_dir / "nix.json").read_text(encoding="utf-8"))
    debian_text = read_text(raw_dir / "Packages.xz", "xz")
    arch_text = arch_records_from_db(raw_dir / "core.db")
    alpine_text = alpine_index_from_tar(raw_dir / "alpine.tar.gz")

    outputs = {
        "brew": trim_brew(formula_raw, cask_raw),
        "nix": trim_nix(nix_raw),
        "debian": trim_debian_stanzas(debian_text),
        "arch": trim_arch_records(arch_text),
        "alpine": trim_alpine_stanzas(alpine_text),
    }
    files = source_files()
    for name, path in files.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(outputs[name])

    managers = {}
    for name in sorted(MANAGER_META):
        meta = dict(MANAGER_META[name])
        data = outputs[name]
        meta["sha256"] = sha256_bytes(data)
        meta["bytes"] = len(data)
        meta["sample_count"] = sample_count(name, data)
        managers[name] = meta
    provenance = {"built": BUILT, "managers": managers}
    PROVENANCE_PATH.write_text(
        json.dumps(provenance, sort_keys=True, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    digest = combined_digest(provenance)
    DIGEST_PATH.write_text(digest + "\n", encoding="utf-8")
    print(f"wrote seed/pkg: {sum(len(v) for v in outputs.values())} bytes, combined sha256 {digest}")


def sample_count(name: str, data: bytes) -> int:
    if name == "brew":
        value = json.loads(data.decode("utf-8"))
        return len(value.get("formulae", [])) + len(value.get("casks", []))
    if name == "nix":
        return len(json.loads(data.decode("utf-8")))
    if name == "arch":
        return len(arch_records(data.decode("utf-8")))
    return len(split_stanzas(data.decode("utf-8")))


def check() -> int:
    if not PROVENANCE_PATH.is_file():
        print(f"missing {PROVENANCE_PATH}", file=sys.stderr)
        return 1
    provenance = json.loads(PROVENANCE_PATH.read_text(encoding="utf-8"))
    files = source_files()
    for name in sorted(MANAGER_META):
        path = files[name]
        if not path.is_file():
            print(f"missing seed source {path}", file=sys.stderr)
            return 1
        data = path.read_bytes()
        expected = provenance["managers"].get(name, {})
        actual_sha = sha256_bytes(data)
        if expected.get("sha256") != actual_sha:
            print(
                f"seed/pkg/{name}: sha256 drift: provenance {expected.get('sha256')} != file {actual_sha}",
                file=sys.stderr,
            )
            return 1
        canonical = canonical_for(name, data)
        if canonical != data:
            print(f"seed/pkg/{name}: not in canonical deterministic trim form", file=sys.stderr)
            return 1
        count = sample_count(name, data)
        if expected.get("sample_count") != count:
            print(
                f"seed/pkg/{name}: sample_count drift: provenance {expected.get('sample_count')} != {count}",
                file=sys.stderr,
            )
            return 1
        if expected.get("bytes") != len(data):
            print(f"seed/pkg/{name}: bytes drift", file=sys.stderr)
            return 1
    digest = combined_digest(provenance)
    if not DIGEST_PATH.is_file() or DIGEST_PATH.read_text(encoding="utf-8").strip() != digest:
        print(f"seed/pkg: combined digest drift (expected {digest})", file=sys.stderr)
        return 1
    total = sum((files[name].stat().st_size) for name in files)
    print(f"seed/pkg up to date: {total} bytes, combined sha256 {digest}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify committed seed samples and digests")
    parser.add_argument("--raw-dir", type=Path, help="rebuild samples from raw harvested snapshots")
    args = parser.parse_args()
    if args.raw_dir:
        build_from_raw(args.raw_dir)
        return 0
    if args.check:
        return check()
    parser.print_help()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
