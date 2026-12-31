//! The composed libp2p swarm behaviour for the codex network (T187): the codex stream protocol
//! plus the traversal components — identify, AutoNAT v2 (client), circuit relay v2 (client),
//! DCUtR and rendezvous (client).
// The NetworkBehaviour derive emits a match arm its lints read as unreachable; the generated
// code is not ours to edit, so the lint is allowed for this module only.
#![allow(unreachable_code)]

use libp2p::swarm::NetworkBehaviour;
use libp2p_stream::Behaviour as StreamBehaviour;

/// The composed swarm behaviour.
#[derive(NetworkBehaviour)]
#[behaviour(prelude = "libp2p::swarm::derive_prelude")]
pub(crate) struct CodexBehaviour {
    /// The codex stream protocol (`/codex/1`).
    pub(crate) stream: StreamBehaviour,
    /// identify: peer info and protocol support.
    pub(crate) identify: libp2p::identify::Behaviour,
    /// AutoNAT v2 client: reachability and address suggestions.
    pub(crate) autonat: libp2p::autonat::v2::client::Behaviour,
    /// circuit relay v2 client: the relayed path when no direct connection exists.
    pub(crate) relay: libp2p::relay::client::Behaviour,
    /// DCUtR: hole punching to upgrade a relayed connection to a direct one.
    pub(crate) dcutr: libp2p::dcutr::Behaviour,
    /// rendezvous client: peer discovery for federation.
    pub(crate) rendezvous: libp2p::rendezvous::client::Behaviour,
}
