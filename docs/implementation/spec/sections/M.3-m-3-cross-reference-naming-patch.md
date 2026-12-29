### M.3 Cross-reference & naming patch table (all rows applied)

#### Patch table

| Slice | Location | Current | Correct |
|---|---|---|---|
| 00 | `§1.4` | ``14 root domains by v0.12 (`fs env bin config shell pkg comp ctx fn jobs dev container net` + `hist`)`` | Canonical registered root domains table matching `§7.5` (remove `hist`, which is facet `@hist`, not a domain) |
| 00 | `§1.9` (table) | 8-part Edition 1 map (`Part 0`–`Part VII`, chapters `1–31`) | 4-part Edition 2.1 map (`Part I` `§1–§5`, `Part II` `§6–§19`, `Part III` `§20–§23`, `Part IV` `§24–§29`, `Annexes A–L`) |
| 00 | `§1.9` (Reading paths) | `Walk A (0.8)` | `Walk A (§1.8)` |
| 00 | `§1.11` | `Annexes A–H and K` | `Annexes A–H, K and L` |
| 00 | `Annex A` (`Domain` row) | 10 domains (`env`..`jobs`) | Complete registered domain list reconciled with `§7.5`/`§7.14` |
| 00 | `Annex A` (`Toolchain` row) | `(§11.1–19.2)` | `(§11.1–§11.2)` |
| 00 | `Annex E` (In brief) | `decisions, D1–D117` | `decisions, D1–D133` |
| 00 | `Annex E` (opening prose) | `Status is pending for every row: none of these has been confirmed... v0.1 exists` | `Status reflects user review per round (pending / agreed / explained / reversed / superseded).` |
| 00 | `Annex E` (second `D108` row) | `D108 \| (revised v0.12) Nix offered once via the upstream installer...` | Renumber to `D133`; mark original `D108` status `superseded by D133` |
| 01 | `§6.1` | `round-trip property test (P1–P3)` | `round-trip property test (INV1–INV3, Annex J.1)` |
| 01 | `§7.2` (prose) | `Proposals, not grammar: a where clause, arithmetic, and variables are deliberately absent from v1 (D2)... embed Rhai (V25)` | Delete stale `D2`/Rhai bullet (superseded by `D23`, `§7.11`, `§8`) |
| 01 | `§7.14` (tree) | `filevault/lecture` | `filevault/luks` |
| 01 | `§7.14` (table) | `/sys/kernel/security/lsm, ufw/nft, mmcli? — mokutil` | `/sys/kernel/security/lsm, ufw/nft, mokutil` |
| 01 | `§7.14` (table) | `ip route` (Linux `sys.net.*` row) | `ip -j route` (with text fallback, matching `§7.14` prose and `D129`) |
| 01 | `§9.6` | `writes to env.* do not exist in v1` | `bare env.X = v without a plane target is refused (E_AMBIGUOUS); target a writable plane per §10.4` |
| 01 | `§10.1`, `§10.4`, `§10.6` | `~/.config/codex/config.yaml` | `~/.config/codex/config.toml` (matching `§6.3`, `§7.10`) |
| 01 | `§10.3` | `env.TMPDIR@user` | `env.TMPDIR@user-shell` (or `@scope["user-shell"]` per `C87-27`) |
| 02 | `§12.7` | `every container operation goes through the write gate (§25.2)` | `every container operation goes through the API mutation gate (§24B)` |
| 02 | `§12.10` | `§11.1–19.2` | `§11.1–§11.2` |
| 02 | `§13.1` | `the refresh is a job (§22.9)` | `the refresh is a job (§28.1)` |
| 02 | `§13.9` | `evictable like any other cache (§22.9)` | `evictable like any other cache (§6.3, §28.1)` |
| 02 | `§14.6` | `(§11.2's grounding rules apply)` | `(§11.4–§11.5's grounding rules apply)` |
| 02 | `§14.7` | ``ip route` (text — **`ip -j route` does not exist**; only `ip -j addr\|link\|neigh` are JSON)` | ``ip -j route` (JSON on current iproute2, text fallback on older releases; §7.14, D129)` |
| 02 | `§14.7` | `net.proc.<pid> \| ... \| nethogs \| 2 s \| none` | `net.proc.<pid> \| ... \| nethogs -t \| 2 s \| root / CAP_NET_RAW (Linux)` |
| 02 | `§16.5` | `this is the preview §14.6 shows` | `this is the preview §14.5 shows` |
| 02 | `§16.7` | `becomes a job row (§22.9)` | `becomes a job row (§28.3–§28.4)` |
| 02 | `§16.10` | `with evidence capped (§15.6)` | `with evidence capped (§15.8, NFR39)` |
| 02 | `§18.3` | `a dedicated _codex service user, a root-owned state directory` | `a dedicated _codex service user, a _codex-owned state directory` (matching `§6.3`) |
| 03 | `§21.6` | `iostat -d -w 1 (macOS/Linux)` | `iostat -d -w 1 (macOS); /proc/diskstats (Linux)` |
| 03 | `§21.8` | `codex-dark`, `codex-light`, `tokyonight-night` (9 variants) | Reconcile to `§21.18.3` 25-theme curated set (`tokyo-night-night`, etc.) |
| 03 | `§22.7` | `already the plan for fs search, §7.3` | `already the plan for fs search, §7.7` |
| 03 | `§22.10` | `audit log (§24.6)` | `audit log (§19.6)` |
| 03 | `§23.1` | `returns E_GRANT` | `returns E_GRANT_DENIED` (matching `§17.3`) |
| 04 | Part IV opener | `27.14, 28.5 and 26.10` | `§27.14, §28.1–§28.4 and §26.10` (`§28.5` does not exist) |
| 04 | `§24` (In brief) | `the ack means durable` | `status: "committed" means durable; status: "accepted" means validated in overlay` |
| 04 | `§24.2` (step 5) | `see 11.4` | `see §24.4` |
| 04 | `§24.6` | `itself through steps 4–9` | `itself through §24.4 validation and §24.5 steps 1–9` |
| 04 | `§25.2` | `(sidecar, see 12.5)` | `(sidecar, see §25.5)` |
| 04 | `§26.10` | `under the 50 ms target of §I` | `under the 90 ms p50 target of §I.2` |
| 04 | `§26.12`–`§26.13` | `### 26.13` precedes `### 26.12` | Reorder sequentially (`26.12` then `26.13`) |
| 04 | `§27.14`–`§27.15` | `### 27.15` precedes `### 27.14` | Reorder sequentially (`27.14` then `27.15`) |
| 04 | `§27.14` | `is sketched in §12` | `is sketched in §27.10` |
| 04 | `§27.15` (items 1, 2, 4, 6, 7, 9) | `R207`, `R208`, `R209`, `R210`, `R211`, `R212` | `R206`, `R212`, `R207`, `R208`, `R209`, `R210` (matching `Annex B`) |
| 04 | `§28.1` | `interactive`, `normal`, `maintenance` | Unified 4-level priority enum: `interactive`, `foreground`, `background`, `maintenance` (matching `§16.2`) |
| 04 | `§28.3` | `E_LOCKED`, `E_UNAVAILABLE` | `E_BUSY`, `E_UNAVAILABLE` (adding `E_UNAVAILABLE` to `§17.3` and removing phantom `E_LOCKED`) |
| 04 | `§29.1` | `coded` (binary), 5 binaries, 10 divergent crate names | `codex` single multicall binary (`codex daemon run`, per `§18.1`/`NFR9`) + `codex-elevated`; reconcile crate names with `§6.1` |
| 04 | `§29.2` | `journal/sessions/*.jsonl`, `index/` and `models/` inside macOS `Application Support` | `sessions/YYYY/MM/DD/<hhmm>-<ulid>.session` (`§22.3`); evictable `index/`/`models/`/`seeds/` under `cache` (`§6.3`) |
| 04 | `§29.4` | `a digest footer per record` | `a digest footer at session close` (matching `§22.3`) |
| 04 | Annexes opener | `A–K`, `D1–D125`, `Q1–Q93` | `A–L`, `D1–D133`, `Q1–Q94` |
| 04 | `Annex B` (In brief) | `R1–R185` | `R1–R212` |
| 04 | `Annex B` (`R57`, `R76`, `R95`, `R132`, `R140`, `R148`, `R162`, `R179`) | `§22.1–16.2`, `§21.16.1–15.16.2`, `§10.1–17.2`, `§18.1–20.2`, `§18.5–20.6`, `§12.1–20.2`, `§13.2–21.3`, `§14.2–23.3` | `§22.1–§22.2`, `§21.16.1–§21.16.2`, `§10.1–§10.2`, `§18.1–§18.2`, `§18.5–§18.6`, `§12.1–§12.2`, `§13.2–§13.3`, `§14.2–§14.3` |
| 04 | `Annex B` (`R69`, `R89`, `R171`) | Active requirements (`no icon fonts`; `6 families`; `Determinate receipt`) | Mark `superseded by R86/D55`, `superseded by R91/D59`, and `superseded by R178/D133` |
| 04 | `Annex B` (`R185`) | `Linux sources without JSON (ip route text, ss, nmcli)` | `Linux sources without JSON (ss, nmcli; ip -j route JSON with text fallback)` |
| 04 | `Annex B` (`R202`) | `(§8 of Annex G)` | `(Annex G.4)` |
| 04 | `Annex D` (`M1`) | `P1–P6, P10 pass` | `INV1–INV6, INV10 pass` |
| 04 | `Annex F` (In brief & `Q2`, `Q11`, `Q30`) | `Q1–Q92`; stale `D2` / `single` border defaults | `Q1–Q94`; mark `Q2`/`Q11` closed (`D23`, `§8`) and `Q30` closed (`D55`, `rounded`) |
| 04 | `Annex G.1` (13 rows + tail) | `§8.1–10.4`, `§22.1–16.2`, `§22.3–16.4`, `§21.16.1–15.16.2`, `§21.13.2–15.13.3`, `§10.1–17.3`, `§11.1–19.2`, `§18.1–20.2`, `§12.1–20.2`, `§13.2–21.4`, `§16.1–22.2`, `§14.2–23.4`, `§14.5–23.6`; stops at `R185`/`NFR16`/`D30` | Fix all 13 second-endpoint chapter numbers; add rows for `R186–R212`, `NFR17–NFR64`, and `D31–D133` |
| 04 | `Annex G.2` (`T3`) & `G.3` | `R4, R5, R6, R7`; `§7.8–9.12` | Remove nonexistent `R7` (or restore in `Annex B`); fix `§7.8–§7.12` |
| 04 | `Annex H` (footer) | `*End of v0.3. Review comments... iteration 4.*` | Remove stale v0.3 footer |
| 04 | `Annex I` (`§I.4`) | `macOS x86_64 \| nix \| supported` | `macOS x86_64 \| nix \| degraded (nixpkgs 26.11 dropped x86_64-darwin; Homebrew-primary per §13.8)` |
| 04 | `Annex J.1` | Invariant IDs `P1`–`P10` (collides with Principles `P1`–`P15`) | Rename to `INV1`–`INV10` (plus `INV11`–`INV18`) |
| 04 | `Annex K` | `Annexes A–K`; `§14.1–23.6` | `Annexes A–L`; `§14.1–§14.6` |
| 04 | `Annex L.4`, `L.7`, `L.8` | `§23.7` (4×); `MAC for USB`; `socketfilterfw --getglobalstate (admin?)` | `§14.7`; `bus:port / vid:pid:serial` for USB; `/usr/libexec/ApplicationFirewall/socketfilterfw --getglobalstate` (`user` read / `root` write) |
| 04 | `Annex L.8` (mapping) | `sys.identity.{hostname,model,serial,uuid,chassis} → sys.hostname, sys.serial, sys.chassis, sys.firmware, sys.board`; `sys.fonts`, `sys.time` "unchanged" | Map `sys.identity.{hostname,model,serial,uuid,chassis}` → `sys.{hostname,model,serial,uuid,chassis}`; `sys.software.fonts` → `sys.fonts`; `sys.locale.time` → `sys.locale.tz` |

---
