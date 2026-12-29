---
id: "NFR8"
type: "nfr"
title: "Portability"
status: "agreed"
defined_in: "§C"
target: "macOS arm64/x86_64, Linux x86_64/aarch64; one self-contained binary per platform linking only OS base libraries (macOS dynamic system libs are unavoidable; mirror `dlopen`-free builds where possible, replace `libudev` with pure-Rust netlink); optional `codex-elevated` helper; no Python/JVM/Node at runtime"
measured_at: "CI matrix"
refs: ["G.1", "M.6"]
---

Portability — macOS arm64/x86_64, Linux x86_64/aarch64; one self-contained binary per platform linking only OS base libraries (macOS dynamic system libs are unavoidable; mirror `dlopen`-free builds where possible, replace `libudev` with pure-Rust netlink); optional `codex-elevated` helper; no Python/JVM/Node at runtime
