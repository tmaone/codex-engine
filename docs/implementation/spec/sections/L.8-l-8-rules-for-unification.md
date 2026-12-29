### L.8 Rules for unification

1. One cell id, one shape on both platforms; `<id>` is a natural key, never an index.
2. Missing source → `unknown` with a reason token (`no-tpm`, `root-required`, `soldered`), never 0,
   never omitted. `sys.*` is read-only.
3. Collection members share one field set across platforms; extras live in the `@extra` facet (not a `vendor` sub-record).
4. Cost is declared per source (trivial < 50 ms, cheap < 1 s, slow > 1 s); slow sources (Fonts
   23 s, Applications 2.2 s) are background-only and cached.
5. Prefer `-j`/`-J`/`--json`; otherwise parse one command's stable text, never localized headers.
6. `net.*` (§14.7) owns addresses/routes/wifi; `sys.net.ports` is inventory only. `sys.capabilities`
   is derived, not sourced.

**Mapping to spec §7's published tree.** The names above are the research form; where v2.0 §7
publishes a shorter path, §7 wins: `sys.hardware.cpu|memory|gpu|audio` → `sys.cpu`, `sys.memory`,
`sys.gpu`, `sys.audio`; `sys.identity.{hostname,model,serial,uuid,chassis}` →
`sys.hostname`, `sys.model`, `sys.serial`, `sys.uuid`, `sys.chassis`; `sys.firmware.*` →
`sys.firmware`; `sys.power.thermals` → `sys.thermals`; `sys.software.fonts` → `sys.fonts`;
`sys.locale.time` → `sys.locale.tz`; `sys.net.ports` → `sys.net.hardware_ports` (listening sockets
are `net.listeners`); `sys.displays`, `sys.users`, `sys.security`, `sys.software`,
`sys.capabilities` unchanged; extras always in `@extra`.


---
