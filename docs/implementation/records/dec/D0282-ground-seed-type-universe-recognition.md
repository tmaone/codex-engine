---
id: "D282"
type: "dec"
title: "`codex-ground`: compiled seed build (IANA + mime-db + linguist + shared-mime-info + macOS UTI + libmagic + mime.types), merged type record, type.* cells (type."<ext>", type.mime.<mime>, type."<path>", seed@version|built|refreshed), recognition (magic → UTI/OS → extension → unknown, disagreements reported, known-gap rules Dockerfile/.db-wal/PAR1)"
status: "agreed"
defined_in: "§13.1–§13.4"
reason: "M8.0-RESULTS.md (ORD-142)"
refs: ["13.1", "13.2", "13.3", "13.4"]
---

`harvest/seed/{fetch.py,build_types.py,README.md}` (stdlib Python, deterministic, `--check` in CI on ubuntu + macOS); `seed/sources/` 7 snapshots (IANA CSV rows, mime-db.json, linguist languages.yml, shared-mime-info XML, compact macOS UTI JSON, mime.types, libmagic digest) + `provenance.json`; `seed/types.json` (1,113,458 bytes, sha `3b3f7bfc...`); `codex-ground::{types,recognition,seed}`; `type."x.ts"` → exactly two candidates (`text/typescript` via linguist 0.95; `video/mp2t` via mime-db/iana/mime.types 0.85); `type."<path>"` → recognition (magic → UTI/OS → extension → unknown, disagreements reported, known-gap rules Dockerfile `text/x-dockerfile` by filename, `.db-wal` by magic `377f0682`, Parquet by magic `PAR1`); `seed@version` = sha of types.json, `seed@built` from provenance (2026-12-30), `seed@refreshed` = null (no type-seed refresh in M8.0).