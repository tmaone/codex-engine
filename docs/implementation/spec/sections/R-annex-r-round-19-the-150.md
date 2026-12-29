## Annex R — Round 19: the 150-program measurement (v3.3)

Source: `docs/2-research/2-R26-program-surface-150-eval.md` (evaluation) and
`docs/2-research/2-R27-llm-2b-characterisation.md` (2B). Set: `EVAL-set-150.jsonl` (50 man / 50
help / 50 subcommand help, 9 families, seed 20261224, decoded-text snapshot pinned).

**D159 — the standard preamble is P2 (`role+task`).** Measured on 2B, 150 docs:

| Level | valid % | trunc % | recall long % | dash % | invented % | median s |
|---|---|---|---|---|---|---|
| P0 none | 98.7 | 1.3 | 48.5 | 97.3 | 22.9 | 8.91 |
| P1 role | 90.0 | 10.0 | 39.3 | 96.0 | 23.5 | 10.48 |
| **P2 role+task** | **100.0** | **0.0** | **84.9** | **99.4** | **10.2** | **8.14** |
| P3 role+task+system | 100.0 | 0.0 | 85.3 | 99.7 | 16.9 | 7.42 |

The task description is the whole effect (P2−P0 = +36.4 long recall, −12.7 invented). A role
sentence *alone* is worse than nothing (P1: −8.7 valid, −9.2 recall). The system-context sentence
adds +0.5 recall and +6.7 invented → **ship P2, drop P3**. Cross-model at P2 (matched 50 docs):
0.8B 50.6 % recall / 83.6 % dash; 2B 80.4 % / 99.9 % / 17.7 % invented / 9.95 s; 4B 83.0 % / 100 % /
5.2 % invented / 18.2 s (3.15 GB RSS).

**D160 — grammar/schema changes, by measured gain over cost** (20 hard docs, 2B, P2):
closed-world name gate → invented 0.0 % at −0.1 recall, 0 ms (adopt, always); enum-constrained
names → 0.1 % invented but −4.7 recall (do not adopt; the gate is cheaper); name-first two-pass →
−12.3 recall, 2.6× latency (reject); `kind` enum field → +53 % latency, −6.3 recall (reject);
tighter caps → −16.5 recall (reject); chunking long docs → 47.9 → 86.1 recall on the 9 long docs
at 4.3× latency (adopt for docs over the window). A whitespace loop (`\s*` unbounded) is the one
grammar-side runaway: bound whitespace to ≤ 8 in the GBNF (≤ 4 empties lists).

**D161 — 2B host requirements** (M1 16 GB, llama.cpp 1.2.0, Q4_K_M, ctx 8192, `-ngl 99`): RSS
1.67 GB; ~500 prompt tok/s and ~31 gen tok/s; TTFT 5.4 s at a 12k-char document (2,758 tokens);
4 threads best; 4-slot batching gives +18 % aggregate for 3.4× latency (only for batches);
greedy output byte-identical across runs; failures are loops (duplicate fill, whitespace
runaway), not malformed JSON.

**D162 — the NixOS frame is `nixos-system`** (89 attrs: frame 37 + system 47 + docs 5) →
**838 programs**, 726 with man, 799 with help; the 481-program image default is kept as
`nixos-minimal` for reference. Residual vs a booted ISO ≈ 10–25 names (wrappers, 4 module-generated
`nixos-*` scripts, NetworkManager/polkit). Note: `nix-env` needs an 8 GiB container (4 GiB OOM-killed).

**D163 — the deny list governs the unsandboxed sweep only.** A sandboxed pass (macOS `seatbelt`
with `deny file-write*` + `deny network*`, canary-gated) is the one place deny-listed programs may
be invoked: 107 denied → 1,070 probes, 89 ran, 72 help-like, 7 refused (setuid), 11 SIGKILLed,
19 timeouts, 0 sandbox-unavailable. The gate exemption is `/dev/null` only.

**D164 — macOS documentation coverage after the sandbox pass:** denied 96/107 with man, 100/107
documented; killed-at-exec 210/302 with man; no-documentation union (denied + killed) 99 of 1,570;
whole-snapshot no-doc 194 (99 non-runnable + 95 probed with no output). Nothing is dropped: the
record states `help: denied` or `no output` and keeps the docs.

**NFR80.** The extraction pipeline adopts: P2 preamble, the closed-world gate, bounded whitespace
in the GBNF, and chunking above the window — no other grammar change without a measured gain.

**D165 — 0.8B is dropped entirely** (owner, 2026-12-23, round 20). No `light` tier: the standard
extractor is 2B with P2, the `thorough` tier 4B with the gate; a host that cannot run 2B does not
run the extraction. (§32.8 ladder amended; the light-tier sentence in §32.8/D153 is superseded.)

**D166 — NixOS is `nixos-system` only.** The 481-program minimal profile is discarded; the frame
is the 838-program `systemPackages`-sized profile (89 attrs).

**D167 — the binary string probe is adopted** as a *completeness cross-check*: `strings` over the
binary for option-like tokens is reported as `undocumented_candidates` with its own confidence,
never as a fact and never as a card option unless a document confirms it; its yield and false-
positive rate are measured before it contributes to coverage.

**NFR81.** Work is sequential: one deep dive at a time, no parallel heavy jobs (one GPU tenant, own
the CPU).


**D168 — atomic records, derived grouping.** `options[]` stays one record per documented spelling-group (`forms[]` with per-form attachment and literal values); a form such as `--sort=general-numeric` is a form of the `-g` option, not an option of its own. Equivalence between options is a derived edge (`equivalent_to`), recomputable without touching records.

**D169 — per-snapshot card, class overlay.** The per-snapshot card is authoritative; the class overlay is derived, never stored over the card. A behaviour in class `gnu` is not evidence for class `bsd`; an operation may resolve on 2, 3 or 4 of the classes, and the missing ones are errors.

**D170 — resolution is host-transparent.** A logical call names a behaviour (`resolve(name="sort", label="general-numeric-sort")`); the resolver binds it per installed host to that host's card and renders the host's spelling, attachment and value form; where the host lacks the behaviour the resolution is an explicit host-specific error, never a silent substitution. The canonical overlay is the vocabulary (behaviour id, label); the per-host card is the binding (§24 §5).

**D171 — the ultra-light tier is reopened, conditionally** (owner, 2026-12-24, round 20). A
1.2–1.7B model may be adopted as the `light` tier **only if it is on par with the 2B standard**
on the 150-doc harness (recall, dash retention, invented after the gate, schema-valid) and no
slower than the 2B per doc; otherwise there is no light tier (D165 stands for 0.8B, which stays
dropped). Candidate screening is part of the model screen, not a separate track. **Closed in v3.6**
(D191, §T.5): no candidate reached the bar — LFM2.5-1.2B misses by −17.8 / −23.9 pp recall,
Qwen3-1.7B fails outright. No light tier.

**D187 — Alpine is not a baseline family; containers are an extension** (owner, 2026-12-24, round 21;
renumbered from D172 — the language round uses D172–D186). The baseline family
set is the eight host families (macOS, Ubuntu, Debian, Fedora, openSUSE, Arch, Gentoo, NixOS).
Alpine — a BusyBox-applet container distro with a 329-program surface and no per-applet man pages —
is reclassified as a **container-extension target**: a command chain resolved for a container runs
there when it adheres to the expected characteristics, limitations and exceptions included. Its
snapshot is kept under `data/container-extension/alpine-3.24-…`. Cross-platform breadth at the
unified layer is expected; **depth of reach varies by host and is defined by what can be captured
repeatably** — that is the capability the dataset unlocks.

---
