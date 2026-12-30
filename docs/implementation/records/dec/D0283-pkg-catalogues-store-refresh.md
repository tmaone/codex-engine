---
id: "D283"
type: "dec"
title: "`codex-pkg`: normalised CatalogueRecord (name, version, summary, description?, homepage?, licence[], deps[], main_program?, deprecated, popularity?, categories[], tags[]); ingests for brew/nix/debian/arch/alpine (fixture-tested); store <cache>/pkg/<mgr>.json (schema_version, refreshed_at, source, count, sha256, records[]; atomic 0600/0700, verified on read, seed fallback); RefreshRunner + HostRunner + JobLock; pkg resolver on graph (pkg.<mgr>.catalog.<name>, @count, pkg.<mgr>@refreshed); CLI catalog|count|refresh; seed pkg/sources/ raw formats + provenance + SEED.sha256 + build_pkg_seed.py --check in CI"
status: "agreed"
defined_in: "§13.5, §13.9"
reason: "M8.0-RESULTS.md (ORD-143)"
refs: ["13.5", "13.9"]
---

Brew live refresh on this host: 16,841 records (8,853 formulae + 7,987 casks), 22.8 s, 18.2 MiB store; Debian/Arch/Alpine absent → seed only; Nix parser fixture-tested, sweep cache from T150; casks optional; seed 100 per absent manager; licence [] for Debian; no network lookups; offline query test (brew store answers with no network).