//! The roster: the network's membership as a signed event log — a CRDT (§37.1).
//!
//! Every member holds the whole log; there is no canonical copy on one node. Events are
//! content-addressed by the CID of their DRISL bytes and signed by their author, so a log is a
//! grow-only set that merges by union (gossip + anti-entropy). The state is a deterministic fold
//! over (roster epoch, author, cid):
//!
//! * `remove` wins against a concurrent `add` (same epoch, or an add at or before the removal);
//! * re-adding a removed node needs a fresh invite and a fresh key (`reauth`);
//! * role changes are last-writer by roster epoch, ties broken by the signing key.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value as JsonValue, json};

use crate::drisl::{self, Value};
use crate::error::{NetError, Result};
use crate::identity::{NodeKey, verify_signature};

/// One roster operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// Add a node with its public key and roles, backed by an invite.
    Add {
        /// The node id (base32 public key).
        node: String,
        /// The invite cid this add consumes.
        invite: String,
        /// The roles granted.
        roles: Vec<String>,
    },
    /// Remove a node.
    Remove {
        /// The node removed.
        node: String,
    },
    /// Change a member's roles.
    SetRoles {
        /// The node.
        node: String,
        /// The roles.
        roles: Vec<String>,
    },
    /// Set the invite policy (`closed`, `member`, `quorum(k)`).
    SetPolicy {
        /// The policy name.
        policy: String,
        /// The quorum when `policy` is `quorum`.
        quorum: u64,
    },
    /// Declare a peer network with a policy.
    Peer {
        /// The other network's id.
        network: String,
        /// The policy (`closed`, `member`).
        policy: String,
    },
    /// A federation peering (§37.2): a signed record exposing capabilities of this network to
    /// another network and naming the capabilities this network may ask of it.
    Peering {
        /// The other network's id.
        network: String,
        /// The peer network's coordinating node id.
        node: String,
        /// Capabilities of this network that nodes of `network` may ask for.
        expose: Vec<String>,
        /// Capabilities of `network` that this network's nodes may ask for.
        ask: Vec<String>,
    },
    /// Revoke a peering with a network.
    PeeringRevoke {
        /// The other network's id.
        network: String,
    },
}

impl Op {
    /// The op name.
    pub fn name(&self) -> &'static str {
        match self {
            Op::Add { .. } => "add",
            Op::Remove { .. } => "remove",
            Op::SetRoles { .. } => "set_roles",
            Op::SetPolicy { .. } => "set_policy",
            Op::Peer { .. } => "peer",
            Op::Peering { .. } => "peering",
            Op::PeeringRevoke { .. } => "peering_revoke",
        }
    }

    fn to_value(&self) -> Value {
        match self {
            Op::Add {
                node,
                invite,
                roles,
            } => Value::map(vec![
                ("kind", Value::text("add")),
                ("node", Value::text(node.clone())),
                ("invite", Value::text(invite.clone())),
                (
                    "roles",
                    Value::Array(roles.iter().map(|r| Value::text(r.clone())).collect()),
                ),
            ]),
            Op::Remove { node } => Value::map(vec![
                ("kind", Value::text("remove")),
                ("node", Value::text(node.clone())),
            ]),
            Op::SetRoles { node, roles } => Value::map(vec![
                ("kind", Value::text("set_roles")),
                ("node", Value::text(node.clone())),
                (
                    "roles",
                    Value::Array(roles.iter().map(|r| Value::text(r.clone())).collect()),
                ),
            ]),
            Op::SetPolicy { policy, quorum } => Value::map(vec![
                ("kind", Value::text("set_policy")),
                ("policy", Value::text(policy.clone())),
                ("quorum", Value::Uint(*quorum)),
            ]),
            Op::Peer { network, policy } => Value::map(vec![
                ("kind", Value::text("peer")),
                ("network", Value::text(network.clone())),
                ("policy", Value::text(policy.clone())),
            ]),
            Op::Peering {
                network,
                node,
                expose,
                ask,
            } => Value::map(vec![
                ("kind", Value::text("peering")),
                ("network", Value::text(network.clone())),
                ("node", Value::text(node.clone())),
                (
                    "expose",
                    Value::Array(expose.iter().map(|c| Value::text(c.clone())).collect()),
                ),
                (
                    "ask",
                    Value::Array(ask.iter().map(|c| Value::text(c.clone())).collect()),
                ),
            ]),
            Op::PeeringRevoke { network } => Value::map(vec![
                ("kind", Value::text("peering_revoke")),
                ("network", Value::text(network.clone())),
            ]),
        }
    }

    fn from_value(value: &Value) -> Result<Self> {
        let kind = value
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| NetError::Roster("op has no kind".to_string()))?;
        let roles = |key: &str| -> Vec<String> {
            match value.get(key) {
                Some(Value::Array(items)) => items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect(),
                _ => Vec::new(),
            }
        };
        let node = value
            .get("node")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        Ok(match kind {
            "add" => Op::Add {
                node,
                invite: value
                    .get("invite")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                roles: roles("roles"),
            },
            "remove" => Op::Remove { node },
            "set_roles" => Op::SetRoles {
                node,
                roles: roles("roles"),
            },
            "set_policy" => Op::SetPolicy {
                policy: value
                    .get("policy")
                    .and_then(Value::as_str)
                    .unwrap_or("closed")
                    .to_string(),
                quorum: match value.get("quorum") {
                    Some(Value::Uint(u)) => *u,
                    Some(Value::Int(i)) if *i >= 0 => *i as u64,
                    _ => 0,
                },
            },
            "peer" => Op::Peer {
                network: value
                    .get("network")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                policy: value
                    .get("policy")
                    .and_then(Value::as_str)
                    .unwrap_or("closed")
                    .to_string(),
            },
            "peering" => Op::Peering {
                network: value
                    .get("network")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                node: value
                    .get("node")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                expose: roles("expose"),
                ask: roles("ask"),
            },
            "peering_revoke" => Op::PeeringRevoke {
                network: value
                    .get("network")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            },
            other => return Err(NetError::Roster(format!("unknown roster op `{other}`"))),
        })
    }
}

/// A roster event body (what the signature covers, via its DRISL bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// The network id.
    pub network: String,
    /// The roster epoch (logical clock, increased per roster commit).
    pub epoch: u64,
    /// The authoring node id.
    pub author: String,
    /// The author's per-node sequence number.
    pub seq: u64,
    /// The operation.
    pub op: Op,
}

impl Event {
    /// The DRISL value of the body.
    pub fn to_value(&self) -> Value {
        Value::map(vec![
            ("network", Value::text(self.network.clone())),
            ("epoch", Value::Uint(self.epoch)),
            ("author", Value::text(self.author.clone())),
            ("seq", Value::Uint(self.seq)),
            ("op", self.op.to_value()),
        ])
    }

    /// Parse a body from DRISL.
    pub fn from_value(value: &Value) -> Result<Self> {
        let op = value
            .get("op")
            .ok_or_else(|| NetError::Roster("event has no op".to_string()))?;
        Ok(Event {
            network: value
                .get("network")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            epoch: match value.get("epoch") {
                Some(Value::Uint(u)) => *u,
                Some(Value::Int(i)) if *i >= 0 => *i as u64,
                _ => 0,
            },
            author: value
                .get("author")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            seq: match value.get("seq") {
                Some(Value::Uint(u)) => *u,
                _ => 0,
            },
            op: Op::from_value(op)?,
        })
    }

    /// The event's DRISL bytes.
    pub fn bytes(&self) -> Vec<u8> {
        drisl::encode(&self.to_value())
    }

    /// The event's CID.
    pub fn cid(&self) -> String {
        drisl::cid_of_bytes(&self.bytes())
    }
}

/// A signed roster event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedEvent {
    /// The event body.
    pub event: Event,
    /// The Ed25519 signature over the body's DRISL bytes.
    pub signature: Vec<u8>,
    /// The CID of the body.
    pub cid: String,
}

impl SignedEvent {
    /// Sign an event with its author's key.
    pub fn sign(key: &NodeKey, event: Event) -> Result<Self> {
        if event.author != key.node_id() {
            return Err(NetError::Roster(
                "an event must be authored by the signing key".to_string(),
            ));
        }
        let bytes = event.bytes();
        let signature = key.sign(&bytes).to_vec();
        let cid = drisl::cid_of_bytes(&bytes);
        Ok(Self {
            event,
            signature,
            cid,
        })
    }

    /// Verify the signature against the author's node id.
    pub fn verify(&self) -> Result<()> {
        let expected = self.event.cid();
        if expected != self.cid {
            return Err(NetError::Roster(
                "cid does not match the event body".to_string(),
            ));
        }
        verify_signature(&self.event.author, &self.event.bytes(), &self.signature)
    }

    /// The DRISL value (body + signature + cid).
    pub fn to_value(&self) -> Value {
        Value::map(vec![
            ("event", self.event.to_value()),
            ("signature", Value::Bytes(self.signature.clone())),
            ("cid", Value::text(self.cid.clone())),
        ])
    }

    /// Parse and verify from DRISL.
    pub fn from_value(value: &Value) -> Result<Self> {
        let event_value = value
            .get("event")
            .ok_or_else(|| NetError::Roster("signed event has no body".to_string()))?;
        let signature = value
            .get("signature")
            .and_then(Value::as_bytes)
            .unwrap_or(&[])
            .to_vec();
        let cid = value
            .get("cid")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let event = Event::from_value(event_value)?;
        let signed = SignedEvent {
            event,
            signature,
            cid,
        };
        signed.verify()?;
        Ok(signed)
    }

    /// The JSON shape.
    pub fn to_json(&self) -> JsonValue {
        json!({
            "cid": self.cid,
            "network": self.event.network,
            "epoch": self.event.epoch,
            "author": self.event.author,
            "seq": self.event.seq,
            "op": self.event.op.name(),
            "node": match &self.event.op {
                Op::Add { node, .. } | Op::Remove { node } | Op::SetRoles { node, .. } => node.clone(),
                _ => String::new(),
            },
        })
    }
}

/// The grow-only set of signed events (the CRDT).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Log {
    events: BTreeMap<String, SignedEvent>,
}

impl Log {
    /// An empty log.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert an event (verifies the signature; idempotent by CID).
    pub fn insert(&mut self, signed: SignedEvent) -> Result<bool> {
        signed.verify()?;
        if self.events.contains_key(&signed.cid) {
            return Ok(false);
        }
        // equivocation: an author signing two different events at the same sequence number is
        // refused (a rollback attempt, or a forked roster)
        for existing in self.events.values() {
            if existing.event.author == signed.event.author
                && existing.event.seq == signed.event.seq
                && existing.cid != signed.cid
            {
                return Err(NetError::Roster(format!(
                    "roster equivocation: `{}` signed two events at seq {}",
                    signed.event.author, signed.event.seq
                )));
            }
        }
        self.events.insert(signed.cid.clone(), signed);
        Ok(true)
    }

    /// Merge another log (union). Returns how many events were new.
    pub fn merge(&mut self, other: &Log) -> Result<usize> {
        let mut added = 0;
        for signed in other.events.values() {
            if self.insert(signed.clone())? {
                added += 1;
            }
        }
        Ok(added)
    }

    /// The events `other` does not have (anti-entropy delta).
    pub fn missing_from(&self, other: &Log) -> Vec<SignedEvent> {
        self.events
            .values()
            .filter(|signed| !other.events.contains_key(&signed.cid))
            .cloned()
            .collect()
    }

    /// Every event, in CID order.
    pub fn events(&self) -> Vec<SignedEvent> {
        self.events.values().cloned().collect()
    }

    /// How many events the log holds.
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Whether the log is empty.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// The highest roster epoch in the log.
    pub fn epoch(&self) -> u64 {
        self.events
            .values()
            .map(|s| s.event.epoch)
            .max()
            .unwrap_or(0)
    }

    /// The next epoch for a new event authored from this log (max + 1).
    pub fn next_epoch(&self) -> u64 {
        self.epoch() + 1
    }

    /// The next sequence number for `author`.
    pub fn next_seq(&self, author: &str) -> u64 {
        self.events
            .values()
            .filter(|s| s.event.author == author)
            .map(|s| s.event.seq)
            .max()
            .unwrap_or(0)
            + 1
    }

    /// Fold the log into the roster state.
    pub fn state(&self) -> RosterState {
        fold(self.events.values())
    }

    /// The log as DRISL values.
    pub fn to_values(&self) -> Vec<Value> {
        self.events.values().map(SignedEvent::to_value).collect()
    }

    /// Parse events from DRISL values (verifying every signature).
    pub fn from_values(values: &[Value]) -> Result<Self> {
        let mut log = Log::new();
        for value in values {
            log.insert(SignedEvent::from_value(value)?)?;
        }
        Ok(log)
    }
}

/// A member of the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// The node id.
    pub node: String,
    /// The roles (`coordinator`, `relay`, `member`).
    pub roles: Vec<String>,
    /// The epoch of the add.
    pub added_epoch: u64,
    /// The invite cid that admitted the node.
    pub invite: String,
}

impl Member {
    /// Whether the member carries a role.
    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r == role)
    }
}

/// A folded federation peering record: which capabilities this network exposes to `network`
/// (`expose`), which it may ask of `network` (`ask`), and the CID of the signed record that
/// established it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Peering {
    /// The peer network id.
    pub network: String,
    /// The peer network's coordinating node id.
    pub node: String,
    /// Capabilities of this network that nodes of the peer network may ask for.
    pub expose: Vec<String>,
    /// Capabilities of the peer network that this network's nodes may ask for.
    pub ask: Vec<String>,
    /// The CID of the signed peering record that set this peering.
    pub record: String,
    /// The epoch of that record.
    pub epoch: u64,
}

/// The folded roster.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RosterState {
    /// The network id.
    pub network: String,
    /// The highest epoch seen.
    pub epoch: u64,
    /// Current members.
    pub members: BTreeMap<String, Member>,
    /// Removed nodes: node → (epoch of removal, key that was removed, author).
    pub removed: BTreeMap<String, (u64, String, String)>,
    /// The invite policy.
    pub invite_policy: String,
    /// The quorum for `policy = quorum`.
    pub quorum: u64,
    /// Peer networks: network id → policy.
    pub peers: BTreeMap<String, String>,
    /// Federation peering records: peer network id → peering.
    pub peerings: BTreeMap<String, Peering>,
    /// Invite cids already consumed.
    pub used_invites: BTreeSet<String>,
}

impl RosterState {
    /// Whether the node is a current member.
    pub fn is_member(&self, node: &str) -> bool {
        self.members.contains_key(node)
    }

    /// Whether the node is a member with a role.
    pub fn has_role(&self, node: &str, role: &str) -> bool {
        self.members
            .get(node)
            .map(|member| member.has_role(role))
            .unwrap_or(false)
    }

    /// Whether the node may invite: `closed` → coordinators; `member` → any member; `quorum(k)` →
    /// any member while the membership is at least k; a coordinator may always invite.
    pub fn may_invite(&self, node: &str) -> bool {
        let Some(member) = self.members.get(node) else {
            return false;
        };
        if member.has_role("coordinator") {
            return true;
        }
        match self.invite_policy.as_str() {
            "member" => true,
            "quorum" => (self.members.len() as u64) >= self.quorum,
            _ => false,
        }
    }

    /// The JSON shape.
    pub fn to_json(&self) -> JsonValue {
        json!({
            "network": self.network,
            "epoch": self.epoch,
            "invite_policy": self.invite_policy,
            "quorum": self.quorum,
            "members": self.members.values().map(|member| json!({
                "node": member.node,
                "short": crate::identity::short_id_of(&member.node),
                "roles": member.roles,
                "added_epoch": member.added_epoch,
                "invite": member.invite,
            })).collect::<Vec<_>>(),
            "removed": self.removed.iter().map(|(node, (epoch, key, author))| json!({
                "node": node, "epoch": epoch, "key": key, "author": author,
            })).collect::<Vec<_>>(),
            "peers": self.peers,
            "peerings": self.peerings.values().map(|peering| json!({
                "network": peering.network,
                "node": peering.node,
                "expose": peering.expose,
                "ask": peering.ask,
                "record": peering.record,
                "epoch": peering.epoch,
            })).collect::<Vec<_>>(),
        })
    }
}

fn fold<'a>(events: impl Iterator<Item = &'a SignedEvent>) -> RosterState {
    let mut sorted: Vec<&SignedEvent> = events.collect();
    sorted.sort_by(|a, b| {
        a.event
            .epoch
            .cmp(&b.event.epoch)
            .then_with(|| a.event.author.cmp(&b.event.author))
            .then_with(|| a.cid.cmp(&b.cid))
    });
    let mut state = RosterState {
        invite_policy: "member".to_string(),
        ..RosterState::default()
    };
    for signed in sorted {
        let event = &signed.event;
        state.network = event.network.clone();
        state.epoch = state.epoch.max(event.epoch);
        match &event.op {
            Op::Add {
                node,
                invite,
                roles,
            } => {
                // remove wins against a concurrent or earlier add
                if let Some((removed_epoch, removed_key, _)) = state.removed.get(node) {
                    let fresh_epoch = event.epoch > *removed_epoch;
                    let fresh_key = node != removed_key;
                    if !fresh_epoch || !fresh_key {
                        continue;
                    }
                }
                if state.members.contains_key(node) {
                    continue;
                }
                if state.used_invites.contains(invite) {
                    continue;
                }
                state.used_invites.insert(invite.clone());
                state.members.insert(
                    node.clone(),
                    Member {
                        node: node.clone(),
                        roles: roles.clone(),
                        added_epoch: event.epoch,
                        invite: invite.clone(),
                    },
                );
            }
            Op::Remove { node } => {
                let key = state
                    .members
                    .get(node)
                    .map(|m| m.node.clone())
                    .unwrap_or_else(|| node.clone());
                state.members.remove(node);
                state
                    .removed
                    .insert(node.clone(), (event.epoch, key, event.author.clone()));
            }
            Op::SetRoles { node, roles } => {
                if let Some(member) = state.members.get_mut(node) {
                    member.roles = roles.clone();
                }
            }
            Op::SetPolicy { policy, quorum } => {
                state.invite_policy = policy.clone();
                state.quorum = *quorum;
            }
            Op::Peer { network, policy } => {
                state.peers.insert(network.clone(), policy.clone());
            }
            Op::Peering {
                network,
                node,
                expose,
                ask,
            } => {
                // the last record in fold order wins: an older epoch, or the same epoch from a
                // later author/cid order, overwrites; a revoke after it removes the peering
                state.peerings.insert(
                    network.clone(),
                    Peering {
                        network: network.clone(),
                        node: node.clone(),
                        expose: expose.clone(),
                        ask: ask.clone(),
                        record: signed.cid.clone(),
                        epoch: event.epoch,
                    },
                );
            }
            Op::PeeringRevoke { network } => {
                state.peerings.remove(network);
            }
        }
    }
    state
}
