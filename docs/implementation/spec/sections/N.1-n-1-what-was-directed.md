### N.1 What was directed

1. Relax the runtime memory tiers to **soft** targets: `slim` 400–700 MB, `standard` 2.0–2.5 GB,
   `max` 4–5 GB including a local LLM; `max` may become the default if the natural-language path
   warrants it; aim to stay below, do not enforce; the local LLM may serve NL parsing,
   structured output, other engine roles and companionship.
2. Treat models and assets as **engine-owned inputs** — fetched, verified, cached under our
   platform cache dirs, loaded and parameterised by us, not installed via package managers and
   not served by an external daemon (the fastembed philosophy for every role); manage, clean,
   update, upgrade and account for them.
3. Make **learning a core function**: learn from user and agent use — choices, preferences,
   card construction, chain synthesis, sessions, exceptions, selection criteria, parsing of
   execution outputs — across grounding, top-down/bottom-up mapping, indexing and execution,
   locally and inspectably.
