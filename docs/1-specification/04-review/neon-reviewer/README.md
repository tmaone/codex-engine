# neon-reviewer — Codex Engine spec review sub-agent

Dedicated, review-only sub-agent for the Codex Engine specification, backed by
`google/gemini-4-neon` on OpenRouter at the **Google AI Studio Flex** tier (50% off, best-effort
scheduling, ~4 s TTFT). It is not registered as a Hermes `delegate_task` route: it runs from this
folder, and the script refuses any input outside `docs/1-specification/04-review/` and `docs/1-specification/`,
so no other delegation task can pick it up.

## Run

```bash
# Stage 1 only (audit) — max_tokens 32768
python3 docs/1-specification/04-review/neon-reviewer/neon_reviewer.py audit docs/1-specification/04-review/01_part2a_arch_core.md

# Stage 2 only (rewrite) from a saved audit — max_tokens 65536
python3 docs/1-specification/04-review/neon-reviewer/neon_reviewer.py rewrite docs/1-specification/04-review/01_part2a_arch_core.md \
  --audit docs/1-specification/04-review/out/01_part2a_arch_core.stage1-audit.md

# Both stages for one chunk (audit saved, then fed to rewrite)
python3 docs/1-specification/04-review/neon-reviewer/neon_reviewer.py pipeline docs/1-specification/04-review/01_part2a_arch_core.md
```

Outputs go to `docs/1-specification/04-review/out/<chunk>.stage1-audit.md` and `<chunk>.stage2-rewrite.md`; each
run prints a JSON summary (provider, service tier, tokens, cached tokens, cost, elapsed).
`--max-tokens` / `--max-tokens-audit` / `--max-tokens-rewrite` override the configured budgets
(only for smoke tests — the pipeline defaults are the configured 32768 / 65536).

API key: `OPENROUTER_API_KEY` from the environment, else from `~/.hermes/.env`.

## Request shape (config.json)

```json
{
  "model": "google/gemini-4-neon",
  "provider": { "order": ["google-ai-studio/flex"], "allow_fallbacks": false },
  "service_tier": "flex",
  "session_id": "codex-spec-review",
  "reasoning": { "effort": "high" },
  "usage": { "include": true },
  "max_tokens": 32768  // audit; 65536 in rewrite
}
```

- **Flex endpoint slug.** `provider.order` takes provider/endpoint slugs. `"Google AI Studio Flex"`
  is not one: a live probe returned `404 No endpoints found ... Filter by Fallback` with every
  endpoint removed. The flex endpoint's slug is `google-ai-studio/flex` (endpoint tag
  `google-ai-studio/flex`, `service_tier: "flex"`, `$1.5 / $7.5` per 1M vs `$3 / $15` standard).
  Pinning it with `allow_fallbacks: false` plus top-level `"service_tier": "flex"` returned
  `provider: "Google AI Studio"`, `service_tier: "flex"` and flex-rate usage on the live probe.
- **max_tokens by mode.** Stage 1 (audit) is 32768; Stage 2 (rewrite) is 65536. Note that
  `max_tokens` includes reasoning tokens at effort `high`: a 512-token audit smoke test spent the
  whole budget reasoning and returned empty content (`finish_reason: length`), so do not lower
  these budgets for real chunks.
- **Prefill cache.** Both stages share the same system prompt and the same first user message
  (`chunk + Stage 1 instruction`); Stage 2 sends the Stage 1 audit back as an assistant turn and
  appends the Stage 2 instruction, so the shared prefix is unchanged. `session_id` is static
  (`codex-spec-review`) across all chunks and passes. In a tiny smoke test (1.3 K prefix tokens)
  `cached_tokens` was 0 — the prefix was below Gemini's implicit-cache minimum; real chunks are
  100–184 KB (~25–45 K tokens), so the prefix is well above it.

## Two stages

| Stage | max_tokens | Input | Output |
|---|---|---|---|
| 1 · Audit | 32768 | one chunk | findings report (`A-<chunk>-<n>`, severity, location, quoted evidence, proposed fix; D/Q proposals; cross-chunk dependencies; top 5) |
| 2 · Rewrite | 65536 | chunk + audit (same prefix) | complete revised Markdown for the chunk; headings and IDs preserved; unfixable cross-chunk items in one trailing `<!-- NEON-REVIEWER-HANDOFF: ... -->` comment |

Prompts: `prompts/system.md`, `prompts/stage1_audit.md`, `prompts/stage2_rewrite.md`.

## Files

- `config.json` — model, provider pin, session_id, reasoning, usage, per-stage max_tokens, guard roots.
- `neon_reviewer.py` — stdlib runner (streaming SSE, retries on 408/429/5xx, review-only input guard).
- `prompts/` — shared system prompt and the two stage instructions.
