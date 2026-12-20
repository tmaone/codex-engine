# docs/ — Codex Engine specification set

The specification was synthesised from an eight-turn design conversation. This is the reviewable
set, in reading order.

| Path | What it is | Start here if… |
|---|---|---|
| `00-source/codex-ai-specification.rtf` | The original export, byte-for-byte | you want provenance |
| `00-source/codex-ai-specification.transcript.md` | The same text split into 8 numbered turns, verbatim | you want to check what was actually said |
| `01-analysis/turn-by-turn-analysis.md` | Per turn: what the user asked, what was replied, what became **binding**, what stayed **open** | you want the reasoning trail |
| `01-analysis/requirements-register.md` | Goals, non-goals, R / NFR requirements, decisions D, open questions Q — with source turn, status, priority | you want to review requirements by ID |
| `02-research/verification-log.md` | 58 external claims checked against primary sources, verdict per claim | you want to know which numbers are true |
| `10-specification/codex-engine-spec-v0.1.md` | **The unified specification.** v0.1, for review | you are reviewing the design |

## How to review

The spec is written so that comments attach to IDs. The most useful feedback:

- against a requirement (`R6`, `NFR3`) — "this is wrong / missing / should be narrower";
- against a decision (`D2`, `D5`) — "reject, I want X instead", the `Reversal` column says when it
  would change anyway;
- against an open question (`Q1`–`Q14`) — close it with a default now so the next iteration can
  cite a decision rather than a question;
- against a gap — the spec-originated sections (§20.3 lists them) are the parts the conversation
  never touched; they are the likeliest to be wrong about your intent.

## What is not in here yet

No code, no build files, no `Cargo.toml`. The repository has no commits: this is the first content
added. Implementation starts at milestone M0 (§17 of the spec) once §18's decisions are confirmed.
