### P.3 Requirements

| Id | Requirement |
|---|---|
| **R253** | Enumerate the surface: the OS standard directories plus package prefixes, deduplicated by `(dev, ino)`, classified by kind (Mach-O, ELF, script, shim, multi-call), with resolved path and symlink chain (§32.1). |
| **R254** | Attribute origin, version, date and source for every program from the owning database or receipt, with a confidence; record "inferred" where no database knows the file (§32.2). |
| **R255** | Collect documentation from every form available (§32.3), record each source with path, hash and retrieval time, and record `documentation: none` with the `system-internal` flag where no form exists. |
| **R256** | Hold a `ProgramSpec` per program with the field groups of §32.4, each field carrying `source` and `confidence`. |
| **R257** | Model arguments with arity (`nullary | 1 | n`), the kind taxonomy of §32.5, acceptance, default, repeatability and effect. |
| **R258** | Discover and record subcommand trees to a bounded depth, with each subcommand's own `ProgramSpec`; `unknown` rather than a guess when the list is not obtainable. |
| **R259** | Run the harvest as one resumable background job: enumerate → attribute → collect → parse → extract → consolidate, with progress and cost recorded (`harvest.*`). |
| **R260** | Produce per-OS/arch dataset snapshots (image digest, package versions, corpus, extracted specs) as the baseline for model measurement (§32.8). |
| **R261** | Measure candidate local models (0.8B/2B/4B and larger) on the dataset — wall-clock, schema validity, field completeness, factual accuracy against the source — and record the chosen model per host. |
| **R262** | Validate every LLM-extracted name against the source text; drop what does not appear; never take a value from the model. |
| **R263** | Refresh incrementally: re-harvest a program when its version or its documentation hash changes; keep the previous spec with its timestamp. |
| **NFR74** | The full-surface harvest fits a one-off background budget on the host (order of hours at 0.8B on an M1; the arithmetic is in §32.8 and `2-R23`), is pausable and resumable, and never blocks interactive use. |
| **NFR75** | Help-form detection is exit-status aware: a usage error on stderr is not help. |
| **NFR76** | The no-LLM path (deterministic parse of man pages, completions and usage lines) yields a usable partial spec; the LLM only raises coverage. |
| **NFR77** | The harvested record for one program stays within a small cell budget (a few KB); the whole surface is a fraction of the graph's index. |
| **NFR78** | No harvest step needs the network: the surface and its documentation are local; dataset harvesting in containers is a build-time activity. |
