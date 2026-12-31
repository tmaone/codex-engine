//! Transports (§37.2; SR-14): the op protocol is transport-agnostic. A [`Connection`] is a
//! blocking byte stream; [`Transport::dial`] makes one, [`Listener::accept`] yields the next
//! inbound one.
//!
//! * [`LoopbackTransport`] / [`LoopbackListener`] — loopback TCP (tests bind 127.0.0.1 only);
//! * [`IrohTransport`] — QUIC/TLS, dial-by-key, relay and discovery (`iroh_transport.rs`).

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use crate::error::{NetError, Result};
use crate::iroh_transport::IrohTransport;

/// A blocking link: the framed protocol only needs `Read + Write + Send`.
pub trait Link: Read + Write + Send {}

impl<T: Read + Write + Send> Link for T {}

/// A blocking byte stream carrying the framed protocol.
pub struct Connection(Box<dyn Link>);

impl Connection {
    /// Wrap a link.
    pub fn new(link: impl Link + 'static) -> Self {
        Self(Box::new(link))
    }
}

impl std::fmt::Debug for Connection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Connection")
    }
}

impl Read for Connection {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.as_mut().read(buf)
    }
}

impl Write for Connection {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.as_mut().write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.as_mut().flush()
    }
}

/// A transport: dials an address and returns a blocking connection.
pub trait Transport: std::fmt::Debug + Send + Sync {
    /// The transport's name (`loopback`, `iroh`).
    fn name(&self) -> &'static str;

    /// Dial a peer.
    fn dial(&self, addr: &str) -> Result<Connection>;
}

/// A listener: accept inbound connections.
pub trait Listener: Send {
    /// The transport's name (`loopback`, `iroh`).
    fn name(&self) -> &'static str;

    /// Block until the next inbound connection.
    fn accept(&self) -> Result<Connection>;
}

/// Refuse any address that is not loopback (loopback tests must never reach the public network).
pub fn check_loopback(addr: &str) -> Result<()> {
    let host = addr.rsplit_once(':').map(|(host, _)| host).unwrap_or(addr);
    let host = host.trim_matches(['[', ']']);
    if host == "localhost" || host == "::1" || host.starts_with("127.") {
        return Ok(());
    }
    Err(NetError::Transport(format!(
        "`{addr}` is not a loopback address: the loopback transport binds and dials loopback only"
    )))
}

/// The loopback TCP transport.
#[derive(Debug, Clone, Copy, Default)]
pub struct LoopbackTransport;

impl Transport for LoopbackTransport {
    fn name(&self) -> &'static str {
        "loopback"
    }

    fn dial(&self, addr: &str) -> Result<Connection> {
        check_loopback(addr)?;
        let stream = TcpStream::connect(addr)
            .map_err(|error| NetError::Transport(format!("dial {addr}: {error}")))?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
        Ok(Connection::new(stream))
    }
}

/// The loopback TCP listener.
#[derive(Debug)]
pub struct LoopbackListener {
    inner: TcpListener,
}

impl LoopbackListener {
    /// Bind `addr` (loopback only); returns the listener and its bound address.
    pub fn bind(addr: &str) -> Result<(Self, String)> {
        check_loopback(addr)?;
        let inner = TcpListener::bind(addr)
            .map_err(|error| NetError::Transport(format!("bind {addr}: {error}")))?;
        let bound = inner
            .local_addr()
            .map_err(|error| NetError::Transport(error.to_string()))?
            .to_string();
        Ok((Self { inner }, bound))
    }
}

impl Listener for LoopbackListener {
    fn name(&self) -> &'static str {
        "loopback"
    }

    fn accept(&self) -> Result<Connection> {
        let (stream, _) = self
            .inner
            .accept()
            .map_err(|error| NetError::Transport(error.to_string()))?;
        let _ = stream.set_nodelay(true);
        Ok(Connection::new(stream))
    }
}

/// Whether an address is an iroh ticket.
pub fn is_iroh_ticket(addr: &str) -> bool {
    crate::iroh_transport::is_ticket(addr)
}

/// Dial `addr` over the transport its shape names: an iroh ticket (`iroh:…`) uses
/// [`IrohTransport`] bound with the node's key (the endpoint id is the node id); anything else
/// uses the loopback TCP transport.
pub fn dial_with(addr: &str, key: &crate::identity::NodeKey) -> Result<Connection> {
    if crate::libp2p_transport::is_ticket(addr) {
        let transport = crate::libp2p_transport::Libp2pTransport::bind(key, true)?;
        transport.dial(addr)
    } else if crate::iroh_transport::is_ticket(addr) {
        let transport = IrohTransport::bind(key, crate::iroh_transport::local_mode_from_env())?;
        transport.dial(addr)
    } else {
        LoopbackTransport.dial(addr)
    }
}
