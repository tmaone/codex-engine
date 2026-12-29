## Annex Q — Round 18: model floor, caps, and the no-exclusion rule (v3.2)

**D153.** The model ladder is **2B standard minimum, 0.8B light tier, 4B thorough tier**. 0.8B is
kept provisionally as `light` (summary-only, no option/subcommand typing); its future is decided
**the round has reported** (2-R26, 150 docs): at the `role+task` preamble 2B is 100 % valid, 0 % truncated, 84.9 % long-option recall, 99.4 % dash retention, 10.2 % invented; 0.8B 50.6 % / 83.6 % dash → unusable; 4B 83.0 % recall, 5.2 % invented at 3.15 GB. 2B stays the standard, 0.8B the light tier (D159). *(2-R25: 0.8B 41.4 % long-option recall, 38.3 % truncated; 2B 81.2 % / 1.7 %; 4B 96.6 % / 3.3 % but 26.4 % invented.)*

**D154.** **Caps are derived, not guessed.** `max_tokens` for an extraction is the grammar's
worst-case length for the bounded schema (items × per-item bound); the context window is sized to
the document window plus the preamble plus that worst case; when a capture truncates, the cap is
doubled and the document re-run, and the truncation is logged with the final cap. No fixed 700 or
600-token cap remains in the spec.

**D155.** **No exclusion from documentation capture.** Deny-listed programs are documented and
probed inside a sandbox; non-runnable programs keep their record and docs; the only exclusions are
scope exclusions (GUI bundles, user-installed prefixes, dev-oriented programs) and they are
recorded per snapshot.

**D156.** **NixOS frame** is a full `environment.systemPackages`-sized profile (the module
`environment.corePackages` + `environment.defaultPackages` + the network-interfaces core set +
the NixOS ISO tools: systemd suite, nixos-* tools, w3m, parted, vim, jq …), not the 174-package
image default. The super-slim default (481 programs) is kept as the `nixos-minimal` reference.

**D157.** **Preamble is a variable, not a constant.** The 2B prompt carries a preamble in one of
four levels — `none`, `role`, `role+task`, `role+task+system` — and the level is an ablation
dimension, reported (§32.8; Annex Q measurement: see `2-R26`).

**D158.** The evaluation set for the 150-program round is stratified by family and doc kind
(man / help / subcommand help), sampled with a fixed seed, and published as
`EVAL-set-150.jsonl`; no artificial token caps.

**NFR79.** A truncation rate above zero on the final evaluation is a defect to fix, not an
accepted cost: raise the cap, re-run, record.

---
