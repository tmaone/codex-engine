//! Pairing (§37.1): a short code (the acceptance path), an invite file and plain text.
//!
//! An invite is a short-lived, single-use grant signed by the inviting member: it names the
//! network, the roles and an expiry. The short code is derived from the invite id (blake3 of its
//! DRISL CID) as 12 base32 characters in three groups; the joiner's JOIN request carries the code,
//! the new node's key and a signature over the invite id made by the new key, so the inviter can
//! emit a signed `add` event for exactly that key.

use serde_json::{Value as JsonValue, json};

use crate::drisl::{self, Value, base32_encode};
use crate::error::{NetError, Result};
use crate::identity::{NodeKey, verify_signature};

/// An invite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invite {
    /// The invite id (CID of the invite body).
    pub id: String,
    /// The network id.
    pub network: String,
    /// The inviting member's node id.
    pub inviter: String,
    /// The roles the invite grants.
    pub roles: Vec<String>,
    /// The roster epoch at issue.
    pub epoch: u64,
    /// Unix seconds after which the invite is dead (0 = no expiry).
    pub expires_at: u64,
    /// A random nonce so two invites never collide.
    pub nonce: String,
}

impl Invite {
    /// The body (without the id) as DRISL.
    fn body(&self) -> Value {
        Value::map(vec![
            ("network", Value::text(self.network.clone())),
            ("inviter", Value::text(self.inviter.clone())),
            (
                "roles",
                Value::Array(self.roles.iter().map(|r| Value::text(r.clone())).collect()),
            ),
            ("epoch", Value::Uint(self.epoch)),
            ("expires_at", Value::Uint(self.expires_at)),
            ("nonce", Value::text(self.nonce.clone())),
        ])
    }

    /// The invite's DRISL value (body + id).
    pub fn to_value(&self) -> Value {
        Value::map(vec![
            ("body", self.body()),
            ("id", Value::text(self.id.clone())),
        ])
    }

    /// Parse an invite value.
    pub fn from_value(value: &Value) -> Result<Self> {
        let body = value
            .get("body")
            .ok_or_else(|| NetError::Roster("invite has no body".to_string()))?;
        let roles = match body.get("roles") {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect(),
            _ => Vec::new(),
        };
        let uint = |key: &str| match body.get(key) {
            Some(Value::Uint(u)) => *u,
            Some(Value::Int(i)) if *i >= 0 => *i as u64,
            _ => 0,
        };
        Ok(Invite {
            id: value
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            network: body
                .get("network")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            inviter: body
                .get("inviter")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            roles,
            epoch: uint("epoch"),
            expires_at: uint("expires_at"),
            nonce: body
                .get("nonce")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        })
    }

    /// The short code: 12 base32 characters from blake3(invite id), grouped `xxxx-xxxx-xxxx`.
    pub fn code(&self) -> String {
        let digest = blake3::hash(self.id.as_bytes());
        let encoded = base32_encode(&digest.as_bytes()[..8]);
        let short: String = encoded.chars().take(12).collect();
        format!("{}-{}-{}", &short[0..4], &short[4..8], &short[8..12])
    }

    /// Whether the invite is still valid at `now` (unix seconds).
    pub fn is_live(&self, now: u64) -> bool {
        self.expires_at == 0 || now <= self.expires_at
    }
}

/// An invite with its signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedInvite {
    /// The invite.
    pub invite: Invite,
    /// The inviter's signature over the invite body's DRISL bytes.
    pub signature: Vec<u8>,
}

impl SignedInvite {
    /// Create an invite signed by the inviting node's key.
    pub fn create(
        key: &NodeKey,
        network: &str,
        roles: Vec<String>,
        epoch: u64,
        ttl_secs: u64,
        now: u64,
    ) -> Result<Self> {
        let mut nonce_bytes = [0u8; 8];
        getrandom::getrandom(&mut nonce_bytes)
            .map_err(|error| NetError::Identity(error.to_string()))?;
        let mut invite = Invite {
            id: String::new(),
            network: network.to_string(),
            inviter: key.node_id(),
            roles,
            epoch,
            expires_at: if ttl_secs == 0 { 0 } else { now + ttl_secs },
            nonce: base32_encode(&nonce_bytes),
        };
        invite.id = drisl::cid(&invite.body());
        let signature = key.sign(&drisl::encode(&invite.body())).to_vec();
        Ok(Self { invite, signature })
    }

    /// Verify the inviter's signature.
    pub fn verify(&self) -> Result<()> {
        let expected = drisl::cid(&self.invite.body());
        if expected != self.invite.id {
            return Err(NetError::Roster(
                "invite id does not match its body".to_string(),
            ));
        }
        verify_signature(
            &self.invite.inviter,
            &drisl::encode(&self.invite.body()),
            &self.signature,
        )
    }

    /// The DRISL value.
    pub fn to_value(&self) -> Value {
        Value::map(vec![
            ("invite", self.invite.to_value()),
            ("signature", Value::Bytes(self.signature.clone())),
        ])
    }

    /// Parse and verify from DRISL.
    pub fn from_value(value: &Value) -> Result<Self> {
        let invite = Invite::from_value(
            value
                .get("invite")
                .ok_or_else(|| NetError::Roster("signed invite has no invite".to_string()))?,
        )?;
        let signature = value
            .get("signature")
            .and_then(Value::as_bytes)
            .unwrap_or(&[])
            .to_vec();
        let signed = SignedInvite { invite, signature };
        signed.verify()?;
        Ok(signed)
    }

    /// The JSON shape for the CLI and the invite file.
    pub fn to_json(&self) -> JsonValue {
        json!({
            "id": self.invite.id,
            "code": self.invite.code(),
            "network": self.invite.network,
            "inviter": self.invite.inviter,
            "roles": self.invite.roles,
            "epoch": self.invite.epoch,
            "expires_at": self.invite.expires_at,
            "nonce": self.invite.nonce,
            "signature": base32_encode(&self.signature),
        })
    }

    /// Parse from the JSON shape (verifying the signature).
    pub fn from_json(value: &JsonValue) -> Result<Self> {
        let text = |key: &str| value[key].as_str().unwrap_or("").to_string();
        let invite = Invite {
            id: text("id"),
            network: text("network"),
            inviter: text("inviter"),
            roles: value["roles"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|i| i.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            epoch: value["epoch"].as_u64().unwrap_or(0),
            expires_at: value["expires_at"].as_u64().unwrap_or(0),
            nonce: text("nonce"),
        };
        let signature = crate::identity::base32_decode(&text("signature"))?;
        let signed = SignedInvite { invite, signature };
        signed.verify()?;
        Ok(signed)
    }
}

/// Find the invite whose short code matches, among pending invites.
pub fn by_code<'a>(invites: &'a [SignedInvite], code: &str) -> Option<&'a SignedInvite> {
    let needle: String = code
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    invites.iter().find(|signed| {
        signed
            .invite
            .code()
            .chars()
            .filter(|c| *c != '-')
            .collect::<String>()
            == needle
    })
}
