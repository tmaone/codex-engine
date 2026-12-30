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
