---
id: "D187"
type: "dec"
title: "D187 — Alpine is not a baseline family; containers are an extension (owner, 2026-12-24, ro"
status: "agreed"
defined_in: "§R"
status_cell: "agreed"
refs: ["32.8", "34.9", "T.11", "T.2"]
---

**D187 — Alpine is not a baseline family; containers are an extension** (owner, 2026-12-24, round 21;
renumbered from D172 — the language round uses D172–D186). The baseline family
set is the eight host families (macOS, Ubuntu, Debian, Fedora, openSUSE, Arch, Gentoo, NixOS).
Alpine — a BusyBox-applet container distro with a 329-program surface and no per-applet man pages —
is reclassified as a **container-extension target**: a command chain resolved for a container runs
there when it adheres to the expected characteristics, limitations and exceptions included. Its
snapshot is kept under `data/container-extension/alpine-3.24-…`. Cross-platform breadth at the
unified layer is expected; **depth of reach varies by host and is defined by what can be captured
repeatably** — that is the capability the dataset unlocks.
