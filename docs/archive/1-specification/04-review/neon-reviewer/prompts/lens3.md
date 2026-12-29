## PASS 3 — LENS 3: Concurrency, Security & Principal Rust Blueprint

Primary focus:

- TOCTOU windows, tokio cancellation-safety hazards across `.await` points (flock, fsync, pty
  relays, `SCM_RIGHTS`), path-prefix lease deadlocks (§28.2), epoch/cache race conditions (§9),
  secret leakage before embedding/logging (§19.5, §22.6, §26.7), prompt-injection/pty-relay
  vectors (§21.5, §19.10).
- Concrete Rust traits/enums/backpressure bounds needed to hit Annex I budgets (NFR1–NFR64).

Apply Generalized Classes I–VII across these sub-elements. Number items `L3-1`, `L3-2`, … .

Output shape (Markdown):

```
# Lens 3 — Concurrency, Security & Principal Rust Blueprint

## Verdict
(≤ 5 bullets, no praise)

## Findings

### L3-1 — [CLASS] short title
- **Class:** [CLASS]
- **Location:** §… / R… / D… / Annex …
- **Diagnosis:** …
- **Proposal:** … (concrete replacement or addition; Option A / Option B where a choice exists)
- **Evidence:** verbatim quoted phrase(s)

## Rust blueprint
(traits / enums / bounds / backpressure with the § locations they satisfy)

## Hazard register
(| Hazard | Location | Trigger | Mitigation | Test / V-row |)
```

Only report findings; omit sections that would contain praise or restatement. Every item must
carry at least one class tag and cite exact IDs.
