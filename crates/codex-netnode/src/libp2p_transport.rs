//! The libp2p transport (ORD-160, T164; SR-14 — the federation path): TCP + Noise + yamux with the
//! `libp2p-stream` protocol `/codex/1`. Tickets are `libp2p:<multiaddr>` (a direct loopback
//! address with `/p2p/<peer id>`); dialing is explicit — no DHT, no indexer.
//!
//! The codex node key is the libp2p Ed25519 identity (the libp2p `PeerId` is derived from it);
//! the codex node id stays the wire-level identity carried in the op protocol (`HELLO`).
//!
//! Carried (not in this build): AutoNAT, circuit relay v2, DCUtR hole punching and rendezvous —
//! the transport dials direct addresses only. iroh stays primary for own-network traffic; libp2p
//! is the federation path.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use libp2p::futures::{AsyncReadExt, AsyncWriteExt, StreamExt};
use libp2p::identity::Keypair;
use libp2p::swarm::SwarmEvent;
use libp2p::{Multiaddr, PeerId, StreamProtocol, SwarmBuilder, noise, tcp, yamux};
use libp2p_stream::{Behaviour as StreamBehaviour, Control};

use crate::libp2p_behaviour::CodexBehaviour;
use tokio::sync::mpsc;

use crate::error::{NetError, Result};
use crate::identity::NodeKey;
use crate::transport::{Connection, Listener, Transport};

/// The ticket prefix: `libp2p:` + a multiaddr with `/p2p/<peer id>`.
pub const LIBP2P_PREFIX: &str = "libp2p:";
/// The stream protocol of the codex op protocol.
pub const PROTOCOL: &str = "/codex/1";

/// Whether an address is a libp2p ticket.
pub fn is_ticket(addr: &str) -> bool {
    addr.starts_with(LIBP2P_PREFIX)
}

fn libp2p_err(what: &str, detail: impl std::fmt::Display) -> NetError {
    NetError::Transport(format!("libp2p {what}: {detail}"))
}

/// The traversal components this build enables (T187; M9.1 A): the stream behaviour for the
/// codex protocol, identify, AutoNAT v2 (client), circuit relay v2 (client), DCUtR hole punching
/// and rendezvous (client). The order's acceptance: a non-local multiaddr is accepted and the
/// traversal code paths are enabled offline; two local nodes exercise the composed swarm.
pub fn traversal_components() -> [&'static str; 5] {
    [
        "identify",
        "autonat",
        "circuit-relay-v2",
        "dcutr",
        "rendezvous",
    ]
}

/// Parse a libp2p ticket (`libp2p:<multiaddr>` or a bare multiaddr): loopback or a non-local
/// address — the transport no longer restricts dials to loopback (T187).
pub fn parse_ticket(text: &str) -> Result<Multiaddr> {
    let body = text.strip_prefix(LIBP2P_PREFIX).unwrap_or(text);
    body.parse::<Multiaddr>()
        .map_err(|error| NetError::Transport(format!("libp2p ticket: {error}")))
}

fn io_error(error: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::BrokenPipe, error.to_string())
}

/// The blocking view of one libp2p stream.
struct Libp2pLink {
    shared: Arc<Shared>,
    stream: libp2p::Stream,
}

impl Read for Libp2pLink {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let Self { shared, stream } = self;
        shared
            .rt
            .block_on(AsyncReadExt::read(&mut *stream, buf))
            .map_err(io_error)
    }
}

impl Write for Libp2pLink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let Self { shared, stream } = self;
        shared
            .rt
            .block_on(AsyncWriteExt::write_all(&mut *stream, buf))
            .map_err(io_error)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let Self { shared, stream } = self;
        shared
            .rt
            .block_on(AsyncWriteExt::flush(&mut *stream))
            .map_err(io_error)
    }
}

/// The runtime, the stream control and the swarm's dial queue.
struct Shared {
    rt: tokio::runtime::Runtime,
    control: tokio::sync::Mutex<Control>,
    dialer: mpsc::UnboundedSender<DialCommand>,
    peer_id: PeerId,
}

/// A dial request to the swarm driver, with the channel that reports the connection outcome.
type DialCommand = (
    Multiaddr,
    tokio::sync::oneshot::Sender<std::result::Result<(), String>>,
);

impl Shared {
    fn dial(self: &Arc<Self>, ticket: &str) -> Result<Connection> {
        let addr = parse_ticket(ticket)?;
        let peer = addr
            .iter()
            .find_map(|protocol| match protocol {
                libp2p::multiaddr::Protocol::P2p(peer) => Some(peer),
                _ => None,
            })
            .ok_or_else(|| {
                NetError::Transport("libp2p ticket: no /p2p/<peer id> in the address".to_string())
            })?;
        let (done_tx, done_rx) = tokio::sync::oneshot::channel();
        self.dialer
            .send((addr, done_tx))
            .map_err(|_| NetError::Transport("libp2p swarm is closed".to_string()))?;
        let rt = &self.rt;
        let stream = rt.block_on(async {
            let outcome = done_rx
                .await
                .map_err(|_| NetError::Transport("libp2p swarm closed".to_string()))?;
            outcome.map_err(NetError::Transport)?;
            let mut control = self.control.lock().await;
            control
                .open_stream(peer, StreamProtocol::new(PROTOCOL))
                .await
                .map_err(|error| libp2p_err("open_stream", error))
        })?;
        Ok(Connection::new(Libp2pLink {
            shared: Arc::clone(self),
            stream,
        }))
    }
}

/// The libp2p transport: one swarm (TCP + Noise + yamux, identify + stream) on a tokio runtime.
pub struct Libp2pTransport {
    shared: Arc<Shared>,
    inbound: Arc<Mutex<std::sync::mpsc::Receiver<Connection>>>,
    ticket: String,
}

impl std::fmt::Debug for Libp2pTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Libp2pTransport")
            .field("peer_id", &self.shared.peer_id.to_string())
            .finish()
    }
}

impl Libp2pTransport {
    /// Bind a listener for the node's key: loopback only in `local_only` mode (tests, offline
    /// networks), or `0.0.0.0` — the LAN path — with the traversal components enabled (T187).
    pub fn bind(key: &NodeKey, local_only: bool) -> Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("codex-libp2p")
            .build()
            .map_err(|error| libp2p_err("runtime", error))?;
        let keypair =
            Keypair::ed25519_from_bytes(key.seed()).map_err(|error| libp2p_err("key", error))?;
        let peer_id = keypair.public().to_peer_id();
        let (tx, rx) = std::sync::mpsc::channel::<Connection>();
        let (addr_tx, addr_rx) = std::sync::mpsc::channel::<String>();
        let (dial_tx, mut dial_rx) = mpsc::unbounded_channel::<DialCommand>();
        let stream_behaviour = StreamBehaviour::new();
        let mut accept_control = stream_behaviour.new_control();
        let control = stream_behaviour.new_control();
        let mut incoming = accept_control
            .accept(StreamProtocol::new(PROTOCOL))
            .map_err(|error| libp2p_err("accept", error))?;
        let mut swarm = {
            let _enter = rt.enter();
            SwarmBuilder::with_existing_identity(keypair)
                .with_tokio()
                .with_tcp(
                    tcp::Config::default(),
                    noise::Config::new,
                    yamux::Config::default,
                )
                .map_err(|error| libp2p_err("tcp", error))?
                // circuit relay v2 client: the relayed path when no direct connection exists
                .with_relay_client(noise::Config::new, yamux::Config::default)
                .map_err(|error| libp2p_err("relay", error))?
                .with_behaviour(move |key, relay| {
                    Ok::<_, Box<dyn std::error::Error + Send + Sync>>(CodexBehaviour {
                        stream: stream_behaviour,
                        identify: libp2p::identify::Behaviour::new(libp2p::identify::Config::new(
                            "/codex/id/1.0".to_string(),
                            key.public(),
                        )),
                        autonat: libp2p::autonat::v2::client::Behaviour::default(),
                        relay,
                        dcutr: libp2p::dcutr::Behaviour::new(peer_id),
                        rendezvous: libp2p::rendezvous::client::Behaviour::new(key.clone()),
                    })
                })
                .map_err(|error| libp2p_err("behaviour", error))?
                .build()
        };
        {
            let _enter = rt.enter();
            let loopback: Multiaddr = "/ip4/127.0.0.1/tcp/0"
                .parse()
                .map_err(|error| libp2p_err("listen", error))?;
            swarm
                .listen_on(loopback)
                .map_err(|error| libp2p_err("listen", error))?;
            if !local_only {
                // the LAN path: a non-loopback listener beside the loopback one (T187)
                let lan: Multiaddr = "/ip4/0.0.0.0/tcp/0"
                    .parse()
                    .map_err(|error| libp2p_err("listen", error))?;
                swarm
                    .listen_on(lan)
                    .map_err(|error| libp2p_err("listen", error))?;
            }
        }
        let shared = Arc::new(Shared {
            rt,
            control: tokio::sync::Mutex::new(control),
            dialer: dial_tx,
            peer_id,
        });
        // drive the swarm: report the listen address, dial on command
        {
            let handle = shared.rt.handle().clone();
            handle.spawn(async move {
                let mut pending: Vec<(
                    PeerId,
                    tokio::sync::oneshot::Sender<std::result::Result<(), String>>,
                )> = Vec::new();
                loop {
                    tokio::select! {
                        event = swarm.select_next_some() => match event {
                            SwarmEvent::NewListenAddr { address, .. } => {
                                let _ = addr_tx.send(address.to_string());
                            }
                            SwarmEvent::ConnectionEstablished { peer_id, .. } => {
                                if let Some(index) = pending.iter().position(|(id, _)| *id == peer_id) {
                                    let (_, done) = pending.remove(index);
                                    let _ = done.send(Ok(()));
                                }
                            }
                            SwarmEvent::OutgoingConnectionError { peer_id, error, .. } => {
                                if let Some(peer) = peer_id
                                    && let Some(index) = pending.iter().position(|(id, _)| *id == peer)
                                {
                                    let (_, done) = pending.remove(index);
                                    let _ = done.send(Err(format!("libp2p dial {peer}: {error}")));
                                }
                            }
                            _ => {}
                        },
                        Some((addr, done)) = dial_rx.recv() => {
                            let peer = addr.iter().find_map(|protocol| match protocol {
                                libp2p::multiaddr::Protocol::P2p(peer) => Some(peer),
                                _ => None,
                            });
                            match peer {
                                Some(peer) => {
                                    pending.push((peer, done));
                                    if let Err(error) = swarm.dial(addr.clone())
                                        && let Some(index) =
                                            pending.iter().position(|(id, _)| *id == peer)
                                    {
                                        let (_, done) = pending.remove(index);
                                        let _ = done.send(Err(format!("libp2p dial {addr}: {error}")));
                                    }
                                }
                                None => {
                                    let _ = done.send(Err(
                                        "libp2p ticket: no /p2p/<peer id> in the address".to_string(),
                                    ));
                                }
                            }
                        }
                    }
                }
            });
        }
        // accept inbound streams and hand blocking connections to the server thread
        {
            let handle = shared.rt.handle().clone();
            let shared_in = Arc::clone(&shared);
            handle.spawn(async move {
                while let Some((_peer, stream)) = incoming.next().await {
                    let link = Libp2pLink {
                        shared: Arc::clone(&shared_in),
                        stream,
                    };
                    if tx.send(Connection::new(link)).is_err() {
                        break;
                    }
                }
            });
        }
        // the ticket advertises the loopback address when a loopback listener answered (the
        // local tests and a same-host peer keep working), else the first listen address
        let mut addr = None;
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            let Ok(candidate) = addr_rx.recv_timeout(Duration::from_secs(5)) else {
                break;
            };
            if candidate.starts_with("/ip4/127.0.0.1/") {
                addr = Some(candidate);
                break;
            }
            if addr.is_none() {
                addr = Some(candidate);
            }
            if local_only {
                break;
            }
        }
        let addr = addr.ok_or_else(|| libp2p_err("listen address", "no address was reported"))?;
        let ticket = format!("{LIBP2P_PREFIX}{addr}/p2p/{peer_id}");
        Ok(Self {
            shared,
            inbound: Arc::new(Mutex::new(rx)),
            ticket,
        })
    }

    /// This node's libp2p ticket (`libp2p:<multiaddr>`).
    pub fn ticket(&self) -> &str {
        &self.ticket
    }

    /// The libp2p peer id (derived from the node key).
    pub fn peer_id(&self) -> &PeerId {
        &self.shared.peer_id
    }
}

impl Transport for Libp2pTransport {
    fn name(&self) -> &'static str {
        "libp2p"
    }

    fn dial(&self, addr: &str) -> Result<Connection> {
        self.shared.dial(addr)
    }
}

impl Listener for Libp2pTransport {
    fn name(&self) -> &'static str {
        "libp2p"
    }

    fn accept(&self) -> Result<Connection> {
        let rx = self
            .inbound
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        rx.recv()
            .map_err(|_| NetError::Transport("the libp2p swarm is closed".to_string()))
    }
}
