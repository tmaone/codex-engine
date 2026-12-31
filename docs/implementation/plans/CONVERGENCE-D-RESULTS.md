# Convergence D — results (T184 / ORD-180)

Short record; the acceptance table with evidence is `tests/CONVERGENCE-D-EXIT.md`.

**What landed.**

1. **`codex-lang` §8 intent verbs** (the T170 builtins wired to the real gate grant):
   `intent.plan(sentence)` / `intent.run(id)` / `intent.verify(id)` already lowered to the
   intent engine through `Host::intent_call`; this order closes the grant seam. `codex eval`
   (and `-f`/stdin scripts on the eval surface) now builds its host **without** the write grant by
   default and with `--grant` when given; `CliHost::write_grant()` = `grant && !dry_run`, and
   `CliHost::intent_call("run")` passes `RunOptions { allow_runners: grant, dry_run }` to
   `Engine::run_with` — with the grant a planned move executes and verifies, without it the
   refusal is the typed `E_VALIDATION` grant error. A plan is the `intent.<id>` cell
   (`IntentResolver` in `codex-intent` over `<state>/intents/<id>.json`, mounted in the CLI host
   graph): registered by `plan` before anything runs; `@goal`, `@plan`, `@status`, `@text`,
   … resolve through the graph facet dispatch (the §15 section facets from T170 stay green in
   the `codex-proto` completeness test — no proto change was needed).
2. **`get(cell)` — the eval graph-read builtin**: `Host::read_cell` (default typed refusal),
   `Ctx::read_cell`, stdlib builtin `get(cell)` (`name: "get"`, `params: ["cell"]`, required 1);
   `CliHost::read_cell` resolves the path through the host graph (`Graph::resolve_str`): the value
   is converted from the cell's `DataValue`, an absent cell is `null` (the typed absence), other
   errors are typed `E_*`. `codex eval`, `codex e -f` and the `codex script` path share it.
3. **The slot UI in the TUI** (§14.5, R181, Q89): the `Prompt` widget (ghost, popup ≤ 5 rows,
   `n/5` counter, kind/source/evidence, `Enter` never accepts the ghost) was already drawn; this
   order wires a graph-backed candidate resolver into the live workspace:
   `Live::refresh_slots` / `slot_candidates` — command slots read the graph's `bin` children
   (`installed`, evidence `bin.<name>`), path slots (a word with `/`) read the directory's
   children (`from cell`, evidence `fs.<path>`), candidates truncated to `MAX_POPUP`; one strong
   candidate becomes the ghost, ≥ 2 open the popup with `slot_index/slot_total` maintained.
   New keys wired in `App`: `Up`/`Down` move the popup highlight, `BackTab` cycles back,
   `Ctrl+Space` reopens the popup (`Prompt::reopen`), `Esc` steps back popup → ghost → bare slot
   (routed to the prompt while the popup/ghost is open), `Tab` accepts the ghost or cycles the
   popup, `Right` accepts to the next boundary, `Ctrl+E` inserts the raw typed value. The
   prompt-owned navigation keys win over the global next-pane binding while the prompt pane has
   focus. Fixed `Prompt::type_char` (a typed character that matched the ghost's first character
   used to re-push the ghost into the input, doubling spaces) and `offer` resetting the counter.
   The rendered prompt pane shows the evidence line under the popup rows. The `--harness` keys
   grammar gained `{down}`, `{up}`, `{tab}`, `{backtab}`, `{enter}`, `{esc}`, `{space}`,
   `{ctrl-space}`, `{ctrl-e}`, `{right}`, `{left}` tokens.
4. **`net.addr.public`** (in `crates/codex-net`, where the `net` resolver lives; the order's
   scope named `codex-graph` but the domain's resolver is `codex_net::NetResolver` mounted by
   the CLI host graph): `public.rs` — `PublicProbeConfig::from_env` (opt-in from
   `CODEX_NET_PUBLIC_PROBE=1` or config `[net] public_probe = true`; URL
   `CODEX_NET_PUBLIC_PROBE_URL`, default `http://api.ipify.org`; TTL `CODEX_NET_PUBLIC_TTL_SECS`,
   default 300 s; cache `<state>/net/public_addr.json`), `probe_public` (off → no socket; fresh
   cache → `Cached`; else one plain-HTTP GET validated as an IP address → `Probed` and cached;
   failure → `Failed(reason)`), `NetSnapshot.public` filled in `collect()`; the cell carries the
   address with `@status` (`off` / `ok` / `probe-failed`), `@desc` (reason) and `@desc_origin`
   provenance (`generated` / `probe` / `cached`); `net.probe` reports `enabled`.
5. **`intent.<id>` facets in `codex-proto`** — already present from T170 (`Facet::Goal`,
   `Facet::Plan`, the `IntentResolver` in `codex-intent::cell`); verified unchanged:
   `codex proto` facet completeness test green, `codex graph get intent."<id>"@goal --json` and
   `@plan`/`@status` resolve through the graph facet dispatch.

**Files.** `crates/codex-lang/src/{host.rs, eval.rs, stdlib.rs}`;
`crates/codex-cli/src/{run.rs, cli.rs, main.rs, eval_cmd.rs}`;
`crates/codex-tui/src/{prompt.rs, app.rs, render.rs, live.rs, interactive.rs}`;
`crates/codex-net/src/{public.rs (new), lib.rs}` + `crates/codex-net/tests/net.rs`;
`crates/codex-cli/tests/convergence_d.rs` (4 tests).

**Carried / notes.** The `net.addr.public` probe speaks plain HTTP only (no TLS stack in
`codex-net`); the default URL is a plain-HTTP endpoint. `codex eval` without `--grant` is
read-only for intent runs (other writes through `set` keep their own path). The TUI's slot
resolver covers command and path slots; flag/value candidates from `@switches` stay a later
step. The `config_secrets.rs` daemon test flaked once under full-suite load and passed alone and
on the re-run.

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1240 passed / 0 failed** (1234 + 6 net), exit doc rows
1–6 PASS. Commit `783f0d4`. Closed; next is ORD-181 (convergence E).
