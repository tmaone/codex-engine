//! The iroh transport (SR-14; ORD-159b, T163b): QUIC/TLS, **dial-by-key**, relay and discovery
//! (`iroh` 1.7, `iroh::endpoint::presets::N0`), with a **local-only mode** (`presets::Minimal`:
//! no relay, no discovery, direct addresses on 127.0.0.1) for tests and offline networks.
//!
//! **Identity is the codex node id**: the endpoint's Ed25519 secret key is the node's seed, so the
//! iroh endpoint id equals the node id (checked at bind). A ticket is `iroh:` + the JSON of the
//! endpoint address (node id + direct addresses + relay). The endpoint runs on a tokio runtime
//! owned by this transport; inbound QUIC bidi streams are bridged to a blocking
//! [`IrohLink`](crate::transport::Connection) so the part-A/B protocol framing is unchanged.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

use iroh::RelayMode;
use iroh::endpoint::presets::{Minimal, N0};
use iroh::{Endpoint, EndpointAddr, SecretKey};

use crate::error::{NetError, Result};
use crate::identity::NodeKey;
use crate::transport::{Connection, Listener, Transport};

/// The ALPN of the codex op protocol over iroh.
pub const ALPN: &[u8] = b"codex/1";
/// The ticket prefix: `iroh:` + JSON of the endpoint address.
pub const TICKET_PREFIX: &str = "iroh:";

/// The ticket payload: the codex node id (base32) and the iroh endpoint address.
#[derive(serde::Serialize, serde::Deserialize)]
struct Ticket {
    node: String,
    endpoint: EndpointAddr,
}

fn parse_ticket(text: &str) -> Result<Ticket> {
    serde_json::from_str(text).map_err(|error| NetError::Transport(format!("iroh ticket: {error}")))
}

fn iroh_err(what: &str, detail: impl std::fmt::Display) -> NetError {
    NetError::Transport(format!("iroh {what}: {detail}"))
}

/// Whether an address is an iroh ticket.
pub fn is_ticket(addr: &str) -> bool {
    addr.starts_with(TICKET_PREFIX)
}

/// The dial timeout in seconds (0 = unset): default 10, `CODEX_IROH_DIAL_TIMEOUT_SECS` or
/// `set_dial_timeout_secs` (tests use a short one).
static DIAL_TIMEOUT_SECS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Set the dial timeout in seconds (T187).
pub fn set_dial_timeout_secs(seconds: u64) {
    DIAL_TIMEOUT_SECS.store(seconds, std::sync::atomic::Ordering::Relaxed);
}

fn dial_timeout_secs() -> u64 {
    let set = DIAL_TIMEOUT_SECS.load(std::sync::atomic::Ordering::Relaxed);
    if set > 0 {
        return set;
    }
    std::env::var("CODEX_IROH_DIAL_TIMEOUT_SECS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(10)
}

/// Local-only mode from the environment (`CODEX_IROH_LOCAL=1`).
pub fn local_mode_from_env() -> bool {
    matches!(
        std::env::var("CODEX_IROH_LOCAL").as_deref(),
        Ok("1") | Ok("true")
    )
}

/// The blocking view of one QUIC bidi stream: reads and writes drive the async stream through
/// the transport's runtime.
struct IrohLink {
    /// Keeps the runtime and endpoint alive while the link exists.
    shared: Arc<Shared>,
    _conn: iroh::endpoint::Connection,
    send: iroh::endpoint::SendStream,
    recv: iroh::endpoint::RecvStream,
}

impl Read for IrohLink {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let Self { shared, recv, .. } = self;
        match shared.rt.block_on(recv.read(buf)) {
            Ok(Some(count)) => Ok(count),
            Ok(None) => Ok(0),
            Err(error) => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                error.to_string(),
            )),
        }
    }
}

impl Write for IrohLink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let Self { shared, send, .. } = self;
        shared.rt.block_on(send.write_all(buf)).map_err(|error| {
            std::io::Error::new(std::io::ErrorKind::BrokenPipe, error.to_string())
        })?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for IrohLink {
    fn drop(&mut self) {
        let _ = self.send.finish();
    }
}

/// Skip the relay certificate verification for a custom (local test) relay when the
/// `relay-test-tls` feature is on (this crate's own tests); otherwise the builder is unchanged.
#[cfg(feature = "relay-test-tls")]
fn skip_relay_tls(builder: iroh::endpoint::Builder) -> iroh::endpoint::Builder {
    builder.ca_tls_config(iroh::tls::CaTlsConfig::insecure_skip_verify())
}

#[cfg(not(feature = "relay-test-tls"))]
fn skip_relay_tls(builder: iroh::endpoint::Builder) -> iroh::endpoint::Builder {
    builder
}

/// How an endpoint is built (T187).
enum BuildMode {
    /// No relay, no discovery, loopback only (tests, offline networks).
    Local,
    /// The n0 preset: default relay and discovery.
    N0,
    /// A custom relay map only: no direct IP transports (a session must go through the relay).
    RelayOnly(iroh::RelayMap),
    /// Loopback direct transports plus a custom relay (direct preferred, relay fallback).
    DirectAndRelay(iroh::RelayMap),
}

/// The runtime + endpoint shared by a transport and every link it made.
struct Shared {
    rt: tokio::runtime::Runtime,
    endpoint: Endpoint,
}

impl Shared {
    fn dial(self: &Arc<Self>, ticket: &str) -> Result<Connection> {
        let keepalive = Arc::clone(self);
        let text = ticket.strip_prefix(TICKET_PREFIX).unwrap_or(ticket);
        let addr = parse_ticket(text)?.endpoint;
        let rt = &self.rt;
        let endpoint = &self.endpoint;
        // T187: a failed dial is E_UNAVAILABLE / E_TIMEOUT, never a hang
        let seconds: u64 = dial_timeout_secs();
        let conn = match rt.block_on(async {
            tokio::time::timeout(
                std::time::Duration::from_secs(seconds),
                endpoint.connect(addr, ALPN),
            )
            .await
        }) {
            Ok(Ok(conn)) => conn,
            Ok(Err(error)) => {
                return Err(NetError::Transport(format!(
                    "E_UNAVAILABLE: iroh connect: {error}"
                )));
            }
            Err(_) => {
                return Err(NetError::Transport(format!(
                    "E_TIMEOUT: iroh connect did not complete in {seconds}s"
                )));
            }
        };
        let (send, recv) = rt
            .block_on(async { conn.open_bi().await })
            .map_err(|error| iroh_err("open_bi", error))?;
        Ok(Connection::new(IrohLink {
            shared: keepalive,
            _conn: conn,
            send,
            recv,
        }))
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        let endpoint = self.endpoint.clone();
        self.rt.block_on(async move {
            endpoint.close().await;
        });
    }
}

/// The iroh transport: binds one endpoint for the node's key, accepts inbound bi streams on a
/// background thread and dials tickets.
pub struct IrohTransport {
    shared: Arc<Shared>,
    endpoint: Endpoint,
    inbound: Arc<Mutex<std::sync::mpsc::Receiver<Connection>>>,
    last_accepted: Arc<Mutex<Option<iroh::endpoint::Connection>>>,
    ticket: String,
    local_only: bool,
}

impl std::fmt::Debug for IrohTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IrohTransport")
            .field("endpoint", &self.endpoint.id().to_string())
            .field("local_only", &self.local_only)
            .finish()
    }
}

impl IrohTransport {
    /// Bind an endpoint for the node's key. `local_only`: no relay, no discovery, a 127.0.0.1
    /// socket only (tests, offline networks).
    pub fn bind(key: &NodeKey, local_only: bool) -> Result<Self> {
        let mode = if local_only {
            BuildMode::Local
        } else {
            BuildMode::N0
        };
        Self::bind_mode(key, mode)
    }

    /// Bind an endpoint whose **only** path is the given relay map (T187): a custom relay, no
    /// direct IP transports, no discovery. The ticket advertises the relay address only — a
    /// session established from it went over the relayed path.
    pub fn bind_relay_only(key: &NodeKey, relay_map: iroh::RelayMap) -> Result<Self> {
        Self::bind_mode(key, BuildMode::RelayOnly(relay_map))
    }

    /// Bind an endpoint with loopback direct transports **and** the given relay (T187): the
    /// direct path is preferred when it works, the relay is the fallback.
    pub fn bind_with_relay(key: &NodeKey, relay_map: iroh::RelayMap) -> Result<Self> {
        Self::bind_mode(key, BuildMode::DirectAndRelay(relay_map))
    }

    fn bind_mode(key: &NodeKey, mode: BuildMode) -> Result<Self> {
        let local_only = matches!(mode, BuildMode::Local);
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("codex-iroh")
            .build()
            .map_err(|error| iroh_err("runtime", error))?;
        let secret = SecretKey::from_bytes(&key.seed());
        let builder = match &mode {
            BuildMode::Local => Endpoint::builder(Minimal),
            BuildMode::N0 => Endpoint::builder(N0),
            // the custom relay is a local test relay with a self-signed certificate: with the
            // `relay-test-tls` feature (tests) the relay certificate check is skipped (T187)
            BuildMode::RelayOnly(relay_map) => skip_relay_tls(
                Endpoint::builder(Minimal)
                    .relay_mode(RelayMode::Custom(relay_map.clone()))
                    .clear_ip_transports(),
            ),
            BuildMode::DirectAndRelay(relay_map) => skip_relay_tls(
                Endpoint::builder(Minimal).relay_mode(RelayMode::Custom(relay_map.clone())),
            ),
        };
        let mut builder = builder.secret_key(secret).alpns(vec![ALPN.to_vec()]);
        if matches!(mode, BuildMode::Local | BuildMode::DirectAndRelay(_)) {
            let addr: std::net::SocketAddr = "127.0.0.1:0"
                .parse()
                .map_err(|error| iroh_err("loopback address", error))?;
            builder = builder
                .bind_addr(addr)
                .map_err(|error| iroh_err("bind_addr", error))?;
        }
        let endpoint = rt
            .block_on(async { builder.bind().await })
            .map_err(|error| iroh_err("bind", error))?;
        // identity check: the iroh endpoint id IS the codex node id (same Ed25519 key)
        if endpoint.id().as_bytes() != &key.public() {
            return Err(NetError::Transport(
                "the iroh endpoint id does not match the codex node id".to_string(),
            ));
        }
        // for the custom-relay modes, wait (bounded) until the relay home and the direct
        // candidates are known so the ticket carries them (T187)
        if matches!(mode, BuildMode::RelayOnly(_) | BuildMode::DirectAndRelay(_)) {
            rt.block_on(async {
                let _ = tokio::time::timeout(std::time::Duration::from_secs(10), endpoint.online())
                    .await;
            });
        }
        let mut ticket_addr = endpoint.addr();
        match &mode {
            BuildMode::Local => {
                // local-only tickets advertise loopback addresses only
                ticket_addr.addrs.retain(
                    |addr| matches!(addr, iroh::TransportAddr::Ip(socket) if socket.ip().is_loopback()),
                );
            }
            BuildMode::RelayOnly(_) => {
                // relay-only tickets carry the relay address and nothing else
                ticket_addr
                    .addrs
                    .retain(|addr| matches!(addr, iroh::TransportAddr::Relay(_)));
            }
            _ => {}
        }
        let ticket = format!(
            "{TICKET_PREFIX}{}",
            serde_json::to_string(&Ticket {
                node: key.node_id(),
                endpoint: ticket_addr,
            })
            .map_err(|error| NetError::Transport(format!("iroh ticket: {error}")))?
        );
        let shared = Arc::new(Shared {
            rt,
            endpoint: endpoint.clone(),
        });
        let (tx, rx) = std::sync::mpsc::channel::<Connection>();
        let accept_endpoint = endpoint.clone();
        let accept_handle = shared.rt.handle().clone();
        let spawner = shared.rt.handle().clone();
        let shared_links = Arc::clone(&shared);
        let last_accepted = Arc::new(Mutex::new(None));
        let last_accepted_thread = Arc::clone(&last_accepted);
        std::thread::Builder::new()
            .name("codex-iroh-accept".to_string())
            .spawn(move || {
                accept_handle.block_on(async move {
                    while let Some(incoming) = accept_endpoint.accept().await {
                        let tx = tx.clone();
                        let spawner = spawner.clone();
                        let shared_links = Arc::clone(&shared_links);
                        let last_accepted_accept = Arc::clone(&last_accepted_thread);
                        spawner.clone().spawn(async move {
                            let Ok(conn) = incoming.await else { return };
                            if let Ok(mut slot) = last_accepted_accept.lock() {
                                *slot = Some(conn.clone());
                            }
                            loop {
                                let Ok((send, recv)) = conn.accept_bi().await else {
                                    break;
                                };
                                let link = Connection::new(IrohLink {
                                    shared: Arc::clone(&shared_links),
                                    _conn: conn.clone(),
                                    send,
                                    recv,
                                });
                                if tx.send(link).is_err() {
                                    break;
                                }
                            }
                        });
                    }
                });
            })
            .map_err(|error| iroh_err("accept thread", error))?;
        Ok(Self {
            shared,
            endpoint,
            inbound: Arc::new(Mutex::new(rx)),
            last_accepted,
            ticket,
            local_only,
        })
    }

    /// Whether the selected path of the most recently accepted connection is a **relay** path
    /// (T187: `Some(true)` = the session goes through the relay, `Some(false)` = direct IP).
    /// `None` when nothing has been accepted yet.
    pub fn last_accepted_selected_is_relay(&self) -> Option<bool> {
        let guard = self.last_accepted.lock().ok()?;
        let conn = guard.as_ref()?;
        Some(
            conn.paths()
                .iter()
                .find(|path| path.is_selected())
                .is_some_and(|path| path.is_relay()),
        )
    }

    /// This endpoint's ticket (`iroh:` + JSON of the endpoint address).
    pub fn ticket(&self) -> &str {
        &self.ticket
    }

    /// Whether the transport runs in local-only mode.
    pub fn local_only(&self) -> bool {
        self.local_only
    }

    /// The endpoint id's raw bytes (the node id's key).
    pub fn endpoint_bytes(&self) -> [u8; 32] {
        *self.endpoint.id().as_bytes()
    }
}

impl Transport for IrohTransport {
    fn name(&self) -> &'static str {
        "iroh"
    }

    fn dial(&self, addr: &str) -> Result<Connection> {
        self.shared.dial(addr)
    }
}

impl Listener for IrohTransport {
    fn name(&self) -> &'static str {
        "iroh"
    }

    fn accept(&self) -> Result<Connection> {
        let rx = self
            .inbound
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        rx.recv()
            .map_err(|_| NetError::Transport("the iroh endpoint is closed".to_string()))
    }
}
