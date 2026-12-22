# P5 — process-crash atomicity of the §24.5 commit sequence (partial closure of the crash-injection probe)

**Date.** 2026-12-22. **Host.** macOS 27.3.1, Apple M1, APFS. **Item.** R-IMPL-10 blocked probe
"crash injection for the write gate" — partially closed: process crash (SIGKILL), not power loss.

**Method** (`P5-src/crashsim.c`): a 64 KiB target file; 400 iterations per configuration; each
iteration forks a writer that performs step 5–7 of the §24.5 sequence (open temp file in the
target's directory, write 64 KiB, `fcntl(F_BARRIERFSYNC)`, `renameat(tmp → target)`,
`fcntl(dirfd, F_FULLFSYNC)`), while the parent kills it with `SIGKILL` at a uniform random delay
in `[0, max_delay_us]`; the parent then reads the target and requires it to be exactly the old
bytes or exactly the new bytes (no mixed/partial), and counts leftover temp files.

| Run | Kills | Old outcome | New outcome | **Mixed / partial** | Temp leaks |
|---|---|---|---|---|---|
| max delay 2000 µs | 400 | 26 | 374 | **0** | 23 |
| max delay 600 µs | 400 | 114 | 286 | **0** | 112 |
| max delay 2000 µs (first run) | 400 | 44 | 356 | **0** | 42 |
| max delay 600 µs (first run) | 400 | 98 | 302 | **0** | 86 |

**Findings.**
1. Across 1,600 kills, the target was never observable in a partial state: `renameat` atomicity
   holds for process crash on APFS, as §24.5 assumes. (This does not test durability: the page
   cache survives a kill, so it says nothing about power loss.)
2. Every kill that landed before the rename left one temp file behind (leaks ≈ pre-rename kills:
   23/26, 112/114, 42/44, 86/98); no kill after the rename leaked. The startup sweep §24.5 already
   names is therefore the required recovery path, and a leaked temp is the normal residue of a
   crash, not an anomaly.
3. `F_BARRIERFSYNC` returns success on this APFS build (agreeing with R-IMPL-10's 750/750 samples);
   the writer never exited non-zero for a sync error in these runs.

**Still blocked.** Power-loss durability (APFS has no crash-injection interface on this host; needs
a Linux `dm-flakey` runner or a hardware fault injector), and the directory-sync ordering under
power loss. Everything above is a process-crash result and is labelled as such.
