### P.2 Decisions

| Id | Decision |
|---|---|
| **D147** | The program surface is a first-class part of the graph: every program in the standard directories and package prefixes is a `bin.<name>` node with a `ProgramSpec`; the surface is enumerated per host, not fetched on demand. |
| **D148** | Documentation means **all** forms found: man pages (all sections), info, `/usr/share/doc`, `/usr/share/help`, completion definitions, package metadata, `whatis`/`apropos`, language-tool docs, and every help form (`--help`, `-h`, `-help`, `-?`, `--usage`, `-H`, `help`, `h`, `?`, `usage`, `help <subcommand>`, `--manual`). A form counts by its result (output shape, exit status), not by the flag. |
| **D149** | Deterministic parse first (mdoc macros, `mandoc -T tree`, completion specs, usage line); the local LLM extracts only prose fields and the residue; every name it returns is validated against the source text; values never come from the model. |
| **D150** | The harvest is a one-off, resumable, background job per host; per-OS/arch datasets (macOS arm64; Debian/Ubuntu; Fedora/RHEL; Arch or Alpine) are the baseline that **measures** which local model (0.8B/2B/4B) is adequate; the model choice is a recorded per-host decision. |
| **D151** | Origin is attributed with evidence and a confidence (`receipt | database | manifest | inferred`); an unknown origin is recorded as inferred, never invented. |
| **D152** | Harvest safety: static documentation first; help probing only under timeout, closed stdin, minimal environment, scratch cwd and a sandbox; a deny list of destructive programs is never invoked; documentation is untrusted input against prompt injection. |
