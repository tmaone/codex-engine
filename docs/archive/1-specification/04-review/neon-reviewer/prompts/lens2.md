## PASS 2 — LENS 2: Linux vs. macOS Bare-Metal, Kernel & Sandbox Reality

Primary focus:

Every syscall, IPC transport, filesystem semantic, and service-manager claim across macOS
(Darwin/APFS/launchd/cfprefsd/SIP/TCC/FSEvents) and Linux (glibc vs. musl, systemd vs. OpenRC,
inotify/fanotify, `/proc`, xattrs, POSIX ACLs, namespaces/cgroups) across `fs`, `env`, planes,
toolchains, `dev`, `net`, `sys`, `service`, and the write gate.

Apply Generalized Classes I–VII across these sub-elements. Number items `L2-1`, `L2-2`, … .

Output shape (Markdown):

```
# Lens 2 — Linux vs. macOS Bare-Metal, Kernel & Sandbox Reality

## Verdict
(≤ 5 bullets, no praise)

## Findings

### L2-1 — [CLASS] short title
- **Class:** [CLASS]
- **Location:** §… / R… / D… / Annex …
- **Diagnosis:** …
- **Proposal:** … (concrete replacement or addition; Option A / Option B where a choice exists)
- **Evidence:** verbatim quoted phrase(s)

## Platform divergence table
(| Mechanism | macOS behaviour | Linux behaviour | Spec location | Required correction |)
```

Only report findings; omit sections that would contain praise or restatement. Every item must
carry at least one class tag and cite exact IDs.
