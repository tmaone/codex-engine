//! `codex-netnode` — the codex network foundation (M9.0-A; ORD-156; §37.1–§37.4).
//!
//! * [`identity`] — Ed25519 node keys, node ids (base32 fingerprints), network ids, signing.
//! * [`roster`] — the network as a signed event log (a CRDT): add/remove/roles/policy/peer events,
//!   merge by union, anti-entropy deltas, the conflict rules (remove beats add; re-add needs a
//!   fresh invite and a fresh key).
//! * [`invite`] — pairing: signed single-use invites and the short code.
//! * [`drisl`] — the deterministic CBOR profile and the codex CID.
//! * [`protocol`] — the op protocol messages (§37.2), framed in DRISL.
//! * [`transport`] — the loopback transport (part A) and the iroh seam.
//! * [`catalog`] — the signed capability catalog.
//! * [`grants`] — per-node peer grant files (default deny) and the hash-chained audit log.
//! * [`server`] / [`client`] — the node daemon and its client.
//! * [`backend`] — the `node` domain backend for `codex-graph`.

pub mod answers;
pub mod backend;
pub mod bundle;
pub mod catalog;
pub mod client;
pub mod drisl;
pub mod error;
pub mod grants;
pub mod identity;
pub mod invite;
pub mod iroh_transport;
pub mod keystore;
mod libp2p_behaviour;
pub mod libp2p_transport;
pub mod model;
pub mod protocol;
pub mod roster;
pub mod script;
pub mod server;
pub mod session;
pub mod share;
pub mod srv;
pub mod state;
pub mod transport;

pub use backend::RemoteBackend;
pub use catalog::{Catalog, Descriptor};
pub use client::{NodeClient, Reply};
pub use drisl::{Value, cid, decode, encode};
pub use error::{NetError, Result};
pub use grants::{AuditLog, Decision, Grant, PeerGrants, evaluate};
pub use identity::{NodeKey, network_id, node_id_of, short_id_of, verify_signature};
pub use invite::{Invite, SignedInvite};
pub use iroh_transport::IrohTransport;
pub use protocol::Message;
pub use roster::{Event, Log, Member, Op, RosterState, SignedEvent};
pub use script::{DispatchResult, Stmt};
pub use server::{now, serve, serve_iroh, serve_libp2p};
pub use share::{FileEntry, Share};
pub use srv::{SrvEntry, SrvResolver};
pub use state::{Alias, NodeMeta};
pub use transport::{
    Connection, Listener, LoopbackListener, LoopbackTransport, Transport, check_loopback,
};
