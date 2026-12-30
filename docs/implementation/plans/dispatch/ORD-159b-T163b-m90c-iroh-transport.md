# ORD-159b — T163b: the iroh transport (stream abstraction + `IrohTransport`)

status: queued → dispatch now (completes M9.0-C acceptance row 1) · milestone: M9.0-C completion ·
refs: Annex D M9.0 row ("iroh + libp2p transports"); SR-14 (iroh primary: QUIC/TLS, dial-by-key,
relay, discovery); `M9-DoR.md` N2; `tests/M9.0-C-EXIT.md` (row 1 unmet); `ORD-159` RESULT
("`Transport::dial` returns `Result<TcpStream>` … a transport-layer refactor did not attempt
within budget"); deliverable: update `tests/M9.0-C-EXIT.md` + `## RESULT` in ORD-159 or here

## Goal
Make `IrohTransport` real so the part-C acceptance row is met: **two daemons exchange `CAPS`/`GET`
over iroh** (ticket-based, dial-by-key), alongside the loopback transport the tests already use.

## The gap (from ORD-159 RESULT)
`crates/codex-netnode/src/transport.rs`:
```rust
pub trait Transport: Debug + Send + Sync {
    fn dial(&self, addr: &str) -> Result<TcpStream>;   // <- sync, TCP-only
}
```
`server.rs:88-114` binds `TcpListener` and iterates `listener.incoming()`; `client.rs:39` calls
`LoopbackTransport.dial(addr)?`. `IrohTransport::dial` returns the "not compiled" error.

## What to do

### 1. A stream abstraction (mechanical, keeps the protocol sync)
- `pub trait Link: Read + Write + Send {}` with a blanket impl for any `Read + Write + Send`;
- `pub trait Transport { fn dial(&self, addr: &str) -> Result<Box<dyn Link>>; }`;
- a `Listener` trait or enum: `fn accept(&self) -> Result<Box<dyn Link>>`;
- `LoopbackTransport` wraps `TcpStream`, unchanged behaviour; `server.rs` / `client.rs` change
  only at the type boundary (`Box<dyn Link>`; the protocol code that reads/writes the stream is
  untouched).

### 2. `IrohTransport` (the `iroh` crate, latest stable — record the exact version)
- **Identity = the node id**: use the node's Ed25519 key as the iroh endpoint key so the iroh
  `NodeId`/endpoint id is the codex node id (no second identity). The key comes from the
  keystore/state exactly as today.
- **Endpoint in a background tokio runtime** inside the transport (`Runtime` owned by the
  transport, threads named): `Endpoint::bind` with an ALPN (e.g. `b"codex/1"`); an accept loop
  task per inbound connection → `accept_bi()` → bridge the QUIC bidi stream to a blocking
  `IrohLink` (Read from the `RecvStream` via the runtime handle, Write to the `SendStream`, EOF
  and error mapping); the server's per-connection handler runs on a std thread using the sync
  protocol unchanged.
- **Client**: `Endpoint::connect(addr, ALPN)` → `open_bi()` → `IrohLink`.
- **Ticket**: `codex net serve` prints/advertises the endpoint address/ticket (`endpoint.addr()`
  including the node id); `codex net join <code> --peer <ticket>` dials it; `codex net status
  --json` reports `transport: iroh|loopback`.
- **Relay/discovery**: keep the default production behaviour (relay allowed, discovery on), but
  provide a **local-only mode for tests and offline networks** (relay disabled, direct addresses
  only — e.g. `--no-relay` on serve/join or an env). The test must not depend on any public
  relay.

### 3. Tests
- A pair of daemons over `IrohTransport` (direct addresses only, relay disabled) pairs by code
  and exchanges `CAPS` and `GET` — the exact part-C row 1. If two processes cannot both bind on
  this host, two endpoints in one process/thread is acceptable — record what path was taken.
- The existing loopback tests must remain green unchanged; `net status` shows which transport.
- A wrong-key/refused peer fails with the typed error, never a panic.

### 4. Docs
- Update `tests/M9.0-C-EXIT.md` row 1 → PASS with the evidence and the transport notes (relay
  mode, version, what the test took); `## RESULT` here; keep `D297` as is or note the follow-up;
  README one line.

## Acceptance
1. the part-C row 1 test passes: `CAPS` and `GET` over `IrohTransport`;
2. loopback tests unchanged; whole suite green (prior 1011 passing + new);
3. no public relay needed for the test (relay disabled / direct);
4. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## ACK

T163b acknowledged — development session, sequential on `main`, persona Principal Rust Architect.

- **Goal**: make `IrohTransport` real so M9.0-C row 1 (two daemons exchange `CAPS`/`GET` over
  iroh, ticket-based, dial-by-key) passes; loopback unchanged.
- **Scope**: `crates/codex-netnode/**`, `crates/codex-cli/src/{cli.rs, net_cmd.rs}`, tests, docs.

## RESULT

**Row 1 is MET.** `cargo fmt --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
clean; `cargo test --workspace --no-fail-fast` → 1012 passed with one **pre-existing** flake
(`upgrade_cli::checkpoint_at_drain_budget_resumes_every_line_exactly_once`, which fails 4/4 at HEAD
`aeaa9bd` without these changes — ORD-167 territory); with that test skipped: exit 0, **1011
passed, 0 failed** (prior 1011 + `m90c_iroh`, minus the skipped flake).

1. **Stream abstraction.** `transport.rs`: `Link: Read + Write + Send` (blanket impl),
   `Connection` (a blocking `Read + Write` wrapper around `Box<dyn Link>`), `Transport::dial ->
   Result<Connection>`, `Listener::accept -> Result<Connection>`. `LoopbackTransport` and
   `LoopbackListener` wrap `TcpStream`/`TcpListener` unchanged; `server.rs` gained
   `serve_with(listener: &dyn Listener)` and `serve_connection(&mut Connection)`; `client.rs`
   holds a `Connection` and dials via `dial_with(addr, key)` (ticket → iroh, else loopback).
   Protocol framing/op code untouched.
2. **`IrohTransport`** (`crates/codex-netnode/src/iroh_transport.rs`) on **`iroh` 1.7.0** (plus
   `tokio` 1.55.1: `rt-multi-thread`, `net`, `time`, `io-util`, `sync`) — the actively developed
   crate, chosen per the order. It owns a 2-worker tokio runtime and one `Endpoint`; the endpoint
   `SecretKey` is the node's Ed25519 seed and `bind` verifies `endpoint.id().as_bytes() ==
   key.public()` (identity = node id, no second identity). ALPN `codex/1`. A std thread
   `codex-iroh-accept` runs the accept loop; each inbound connection accepts bi streams and hands
   a blocking `IrohLink` (Read: `RecvStream::read`, Write: `SendStream::write_all`, both driven by
   `Runtime::block_on`; `finish` on drop) over a channel to the sync server thread. Dial:
   `Endpoint::connect(addr, ALPN)` → `open_bi()`. The link holds an `Arc` to the runtime+endpoint
   so it outlives a short-lived dialing transport (first run failed "connection lost" until then).
   **No `unsafe`.**
3. **Ticket + CLI.** Ticket = `iroh:` + JSON `{node: <base32 node id>, endpoint: {id, addrs}}`;
   in local-only mode the advertised addrs are filtered to loopback. `net serve` gained
   `--transport loopback|iroh` (default loopback) and `--no-relay`; `--transport iroh` writes the
   ticket to `--port-file` and records `net/transport.json`. Clients dial any `iroh:…` address
   automatically (`net join --peer iroh:…`, aliases store the ticket). `net status --json` reports
   `transport: iroh|loopback` and `ticket`. Relay/discovery: production preset `N0`; local-only
   preset `Minimal`, selected by `--no-relay` on serve and `CODEX_IROH_LOCAL=1` for clients.
4. **Test** `crates/codex-cli/tests/m90c_iroh.rs` (one test, 2 stopped at the end): two separate
   daemon processes, alice `net serve --transport iroh --no-relay`, bob `net join <code>
   --peer <ticket>` — CAPS (digest, 21 descriptors) and GET (`config.greeting` → "hello") through
   the gate over iroh; HELLO peer == alice's node id; `status.transport == "iroh"` on both; a
   malformed ticket and a ticket whose endpoint id is altered both fail with typed `E_VALIDATION`
   iroh errors (no panic). Loopback tests (`m90a`, `m90b`, `m90c`) unchanged and green.
5. **Carried**: live mount with a driver; attach-from-mirror; the relayed/DS path (test is direct
   loopback, no public relay); libp2p transport; the `upgrade_cli` flake; `iroh` adds a sizeable
   dependency tree to `codex-netnode` (compile time).
