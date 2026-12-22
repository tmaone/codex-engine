# 04-review — byte-exact review chunks of Specification v2.1

`codex-engine-spec-v2.1.md` (645,435 bytes) split deterministically into five review chunks.
Every source byte is in exactly one file: the byte counts sum to 645,435 and reassembling the
slices in source order reproduces the original byte-for-byte (`MANIFEST.json` records the slices,
sizes and sha256 of each).

| File | Contents | Bytes |
|---|---|---:|
| `00_anchor_prefix.md` | front matter + Contents + Part I (Ch. 1–5) + Annex A (Definitions) + Annex E (Decisions) | 101,780 |
| `01_part2a_arch_core.md` | Part II marker + Ch. 6–11 | 111,812 |
| `02_part2b_arch_grounding.md` | Part II, Ch. 12–19 | 126,212 |
| `03_part3_end_to_end.md` | Part III marker + Ch. 20–23 | 121,494 |
| `04_part4_impl_and_ledgers.md` | Part IV (Ch. 24–29) + Annexes B, C, D, F, G, H, I, J, K, L | 184,137 |
| | **Total** | **645,435** |

Source sha256: `87d3880de51feb546dadee5ed89199ca15f63ab9164b44ba79801c3727d9ea84`.
Rebuild from source at any time with `python3 docs/1-specification/04-review/split_spec.py` (idempotent; rewrites
the same bytes and `MANIFEST.json`).

`neon-reviewer/` holds the review-only sub-agent (OpenRouter `google/gemini-4-neon`, Google AI
Studio Flex, two-stage audit → rewrite). Outputs land in `out/`. See
`neon-reviewer/README.md`.
