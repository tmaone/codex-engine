//! Transports (§37.2): the op protocol is transport-agnostic. Part A ships the **loopback** TCP
//! transport (tests bind 127.0.0.1 only, no external network); the **iroh** primary transport
//! (QUIC/TLS, dial-by-key, relay, discovery) plugs into the same [`Transport`] seam and is the
//! carried item — it is named here as `IrohTransport`, whose `dial` reports that it is not
//! compiled into this build.

use std::net::TcpStream;
use std::time::Duration;

use crate::error::{NetError, Result};

/// A transport: dials an address and returns a framed connection.
pub trait Transport: std::fmt::Debug + Send + Sync {
    /// The transport's name (`loopback`, `iroh`).
    fn name(&self) -> &'static str;

    /// Dial a peer.
    fn dial(&self, addr: &str) -> Result<TcpStream>;
}

/// Refuse any address that is not loopback (tests must never reach the public network).
pub fn check_loopback(addr: &str) -> Result<()> {
    let host = addr.rsplit_once(':').map(|(host, _)| host).unwrap_or(addr);
    let host = host.trim_matches(['[', ']']);
    if host == "localhost" || host == "::1" || host.starts_with("127.") {
        return Ok(());
    }
    Err(NetError::Transport(format!(
        "`{addr}` is not a loopback address: part A binds and dials loopback only"
    )))
}

/// The loopback TCP transport.
#[derive(Debug, Clone, Copy, Default)]
pub struct LoopbackTransport;

impl Transport for LoopbackTransport {
    fn name(&self) -> &'static str {
        "loopback"
    }

    fn dial(&self, addr: &str) -> Result<TcpStream> {
        check_loopback(addr)?;
        let stream = TcpStream::connect(addr)
            .map_err(|error| NetError::Transport(format!("dial {addr}: {error}")))?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
        Ok(stream)
    }
}

/// The iroh transport seam (QUIC, Ed25519 dial-by-key, relay, discovery): not compiled in part A.
#[derive(Debug, Clone, Copy, Default)]
pub struct IrohTransport;

impl Transport for IrohTransport {
    fn name(&self) -> &'static str {
        "iroh"
    }

    fn dial(&self, _addr: &str) -> Result<TcpStream> {
        Err(NetError::Transport(
            "the iroh transport is not compiled into this build: part A ships the loopback transport; \
             the Transport seam is ready for the iroh feature"
                .to_string(),
        ))
    }
}
