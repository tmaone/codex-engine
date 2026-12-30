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
        let conn = rt
            .block_on(async { endpoint.connect(addr, ALPN).await })
            .map_err(|error| iroh_err("connect", error))?;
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
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("codex-iroh")
            .build()
            .map_err(|error| iroh_err("runtime", error))?;
        let secret = SecretKey::from_bytes(&key.seed());
        let builder = if local_only {
            Endpoint::builder(Minimal)
        } else {
            Endpoint::builder(N0)
        };
        let mut builder = builder.secret_key(secret).alpns(vec![ALPN.to_vec()]);
        if local_only {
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
        let mut ticket_addr = endpoint.addr();
        if local_only {
            // local-only tickets advertise loopback addresses only
            ticket_addr.addrs.retain(
                |addr| matches!(addr, iroh::TransportAddr::Ip(socket) if socket.ip().is_loopback()),
            );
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
        std::thread::Builder::new()
            .name("codex-iroh-accept".to_string())
            .spawn(move || {
                accept_handle.block_on(async move {
                    while let Some(incoming) = accept_endpoint.accept().await {
                        let tx = tx.clone();
                        let spawner = spawner.clone();
                        let shared_links = Arc::clone(&shared_links);
                        spawner.clone().spawn(async move {
                            let Ok(conn) = incoming.await else { return };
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
            ticket,
            local_only,
        })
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
