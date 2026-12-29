### M.6 Scheduled later, not omitted

- **Ring 3 (v1.2)** — the full TUI, PTY relay, micro-panes, themes/fonts/motion stay a replaceable
  client over Ring 1 IPC (C87-17); no Ring 1/2 requirement depends on them.
- **Enabler verbs** — `comp.<name>@doctor` and `txn.<id>~bundle` ship in v1.1; the other six
  enablers of C87-33 are recorded as Ring 2 recipes.
- **macOS `.app` bundle packaging** for the LaunchAgent is required by C87-34 and lands with signed
  releases; the `E_TCC_DENIED` code, `codex doctor --tcc` probe and dry-run preconditions are
  already normative.
- **Tier 4 horizon hardening** (C87-34…37) is applied as normative requirements above; items whose
  Option A names a later release (e.g. `--allow-network-fs` opt-in, read-only-parent `--in-place`)
  are written as opt-ins and stay opt-in.

Nothing in the five lens reports is left unaccounted for; the only deliberate reductions are the
Option B alternatives, which the user declined by accepting Option A across the board.


---
