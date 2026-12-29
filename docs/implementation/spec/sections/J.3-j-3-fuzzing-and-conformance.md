### J.3 Fuzzing and conformance

- `cargo-fuzz` targets: the cell-path grammar (must never panic on arbitrary bytes), each adapter's
  `parse`, each adapter's `plan`+`validate` (must never produce bytes that fail validation), the
  MCP JSON layer.
- Conformance per adapter: for every fixture, `parse → plan(no-op) → validate` succeeds and the
  bytes are identical (P1). A fixture whose adapter cannot round-trip is either fixed or marked
  `read_only`, never silently skipped.
- Platform behaviour is tested where it can be: cfprefsd and the Nix store cases are simulated with
  a temp tree and a read-only bind file; macOS-only tests are gated on `cfg(target_os)` and run in
  CI on both platforms (V33, V34).
