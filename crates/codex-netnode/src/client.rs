//! The op-protocol client: one framed DRISL connection to a peer's daemon.

use std::net::TcpStream;

use crate::catalog::Catalog;
use crate::drisl::Value;
use crate::error::{NetError, Result};
use crate::identity::NodeKey;
use crate::protocol::{self, Message};
use crate::transport::{LoopbackTransport, Transport};

/// The reply to a request: a value or a §17.3 error envelope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// A `VALUE` / `OK` / `JOINED` message.
    Value(Message),
    /// An `ERROR` message.
    Error {
        /// The error code (`E_GRANT_DENIED`, `E_NOT_FOUND`, …).
        code: String,
        /// The message.
        message: String,
    },
}

/// A connected peer.
#[derive(Debug)]
pub struct NodeClient {
    stream: TcpStream,
    /// The peer's node id (from its `HELLO`).
    pub peer: String,
    /// The peer's catalog digest (from its `HELLO`).
    pub peer_catalog: String,
}

impl NodeClient {
    /// Dial `addr` and perform the `HELLO` exchange.
    pub fn connect(addr: &str, key: &NodeKey, catalog: &Catalog) -> Result<Self> {
        let stream = LoopbackTransport.dial(addr)?;
        let mut client = Self {
            stream,
            peer: String::new(),
            peer_catalog: String::new(),
        };
        let hello = Message::new("HELLO")
            .with("version", Value::Uint(protocol::VERSION as u64))
            .with_text("node", key.node_id())
            .with_text("catalog", catalog.digest.clone());
        let reply = client.call(&hello)?;
        if reply.op == "ERROR" {
            return Err(NetError::Protocol(format!(
                "HELLO refused: {}",
                reply.text("message").unwrap_or("")
            )));
        }
        if reply.op != "HELLO" {
            return Err(NetError::Protocol(format!(
                "expected HELLO, got {}",
                reply.op
            )));
        }
        client.peer = reply.text("node").unwrap_or("").to_string();
        client.peer_catalog = reply.text("catalog").unwrap_or("").to_string();
        Ok(client)
    }

    /// Send a request and wait for its reply.
    pub fn call(&mut self, message: &Message) -> Result<Message> {
        protocol::write_frame(&mut self.stream, message)?;
        protocol::read_frame(&mut self.stream)
    }

    fn reply(message: &Message) -> Reply {
        if message.op == "ERROR" {
            Reply::Error {
                code: message
                    .text("code")
                    .unwrap_or(protocol::E_INVALID)
                    .to_string(),
                message: message.text("message").unwrap_or("").to_string(),
            }
        } else {
            Reply::Value(message.clone())
        }
    }

    /// `CAPS`: the peer's signed catalog.
    pub fn caps(&mut self) -> Result<Catalog> {
        let reply = self.call(&Message::new("CAPS"))?;
        if reply.op == "ERROR" {
            return Err(NetError::Protocol(format!(
                "CAPS refused: {}",
                reply.text("message").unwrap_or("")
            )));
        }
        let value = reply
            .get("catalog")
            .ok_or_else(|| NetError::Protocol("CAPS reply has no catalog".to_string()))?;
        Catalog::from_value(value)
    }

    /// `GET` a path of the peer's config store.
    pub fn get(&mut self, path: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(&Message::new("GET").with_text("path", path))?,
        ))
    }

    /// `SET` a path of the peer's config store.
    pub fn set(&mut self, path: &str, value: Value) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(
                &Message::new("SET")
                    .with_text("path", path)
                    .with("value", value),
            )?,
        ))
    }

    /// `TREE` under a prefix.
    pub fn tree(&mut self, prefix: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(&Message::new("TREE").with_text("prefix", prefix))?,
        ))
    }

    /// `STAT` a path.
    pub fn stat(&mut self, path: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(&Message::new("STAT").with_text("path", path))?,
        ))
    }

    /// `ATTACH` a prefix under a capability (returns the handle).
    pub fn attach(&mut self, prefix: &str, capability: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(
                &Message::new("ATTACH")
                    .with_text("prefix", prefix)
                    .with_text("capability", capability),
            )?,
        ))
    }

    /// `ROSTER_GET`: the peer's events.
    pub fn roster_get(&mut self) -> Result<Vec<Value>> {
        let reply = self.call(&Message::new("ROSTER_GET"))?;
        Ok(match reply.get("events") {
            Some(Value::Array(items)) => items.clone(),
            _ => Vec::new(),
        })
    }

    /// `ROSTER_PUT`: send events, receive the peer's.
    pub fn roster_put(&mut self, events: &[Value]) -> Result<Vec<Value>> {
        let reply =
            self.call(&Message::new("ROSTER_PUT").with("events", Value::Array(events.to_vec())))?;
        if reply.op == "ERROR" {
            return Err(NetError::Protocol(format!(
                "ROSTER_PUT refused: {}",
                reply.text("message").unwrap_or("")
            )));
        }
        Ok(match reply.get("events") {
            Some(Value::Array(items)) => items.clone(),
            _ => Vec::new(),
        })
    }

    /// `JOIN` with a short code: the new node's signature over the code binds its key.
    pub fn join(&mut self, code: &str, new_key: &NodeKey) -> Result<Reply> {
        let signature = new_key.sign(code.as_bytes()).to_vec();
        Ok(Self::reply(
            &self.call(
                &Message::new("JOIN")
                    .with_text("code", code)
                    .with_text("node", new_key.node_id())
                    .with("signature", Value::Bytes(signature)),
            )?,
        ))
    }
}
