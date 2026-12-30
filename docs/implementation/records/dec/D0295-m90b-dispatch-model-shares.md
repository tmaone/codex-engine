---
id: "D295"
type: "dec"
title: "M9.0-B decisions: dispatch is a small remote statement language (`get`/`set`/`append`/`run`/`bundle`) with caller-supplied read-only overlays, evaluated on the remote node under grants; 31 protocol ops served (DISPATCH/EVAL, RUN_EXTERNAL, PLAN/COMMIT/ROLLBACK, SUBSCRIBE, JOB_*, BLOB_*, BUNDLE_*, SHARE_*, MODEL_*); shares are graph records with 128 KiB `b3:` blocks, BLAKE3 root, keyed-BLAKE3 payload encryption (to revisit), conflict copies `name.conflict-<short>-<epoch>`, mirror = member joined `--mirror`; model serving is a deterministic stub with `models.serve` bounds; audit split inbound/outbound and merged by `net audit`"
status: "agreed"
defined_in: "Annex D"
reason: "M9.0-B sign-off (ORD-157, T161)"
refs: ["37.5", "37.6", "30.17", "19.2", "19.6"]
---

M9.0-B closed 2026-12-30: 999 tests; `tests/M9.0-B-EXIT.md`. Four loopback daemons pass the five
part-B criteria (dispatch edits remote PATH, bundle runs remotely, share conflict + masked
secret, bound model with audit, mirror serving). Carried: loopback only (iroh in C), small
dispatch language, keyed-BLAKE3 instead of an AEAD, stub model serving, `files` shares only.
