//! The op-protocol client: one framed DRISL connection to a peer's daemon.

use crate::catalog::Catalog;
use crate::drisl::Value;
use crate::error::{NetError, Result};
use crate::identity::NodeKey;
use crate::protocol::{self, Message};
use crate::roster::{Log, SignedEvent};
use crate::transport::{Connection, dial_with};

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
    stream: Connection,
    /// The peer's node id (from its `HELLO`).
    pub peer: String,
    /// The peer's catalog digest (from its `HELLO`).
    pub peer_catalog: String,
    /// The peer's network id (from its `HELLO`); differs from our own for a federated peer.
    pub peer_network: String,
    /// The peer's roster events carried in its `HELLO` reply (T187 anti-entropy): merged into the
    /// local log by `absorb_roster` on the next request — no explicit `net sync` needed.
    peer_roster: Vec<Value>,
}

impl NodeClient {
    /// Dial `addr` and perform the `HELLO` exchange.
    pub fn connect(addr: &str, key: &NodeKey, catalog: &Catalog) -> Result<Self> {
        let stream = dial_with(addr, key)?;
        let mut client = Self {
            stream,
            peer: String::new(),
            peer_catalog: String::new(),
            peer_network: String::new(),
            peer_roster: Vec::new(),
        };
        let hello = Message::new("HELLO")
            .with("version", Value::Uint(protocol::VERSION as u64))
            .with_text("node", key.node_id())
            .with_text("network", catalog.network.clone())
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
        client.peer_network = reply.text("network").unwrap_or("").to_string();
        client.peer_roster = match reply.get("roster") {
            Some(Value::Array(items)) => items.clone(),
            _ => Vec::new(),
        };
        Ok(client)
    }

    /// Merge the roster events the peer carried in its `HELLO` reply into the local log at
    /// `state_dir` (anti-entropy without `net sync`, T187): returns how many new events arrived.
    /// A peer that was offline converges on its next connection; a running peer on its next
    /// request. A malformed event is skipped (the merge never rejects the whole reply).
    pub fn absorb_roster(&mut self, state_dir: &std::path::Path) -> Result<usize> {
        if self.peer_roster.is_empty() {
            return Ok(0);
        }
        let mut log = crate::state::load_log(state_dir)?;
        // only events of this node's own network are merged: a federated peer's roster
        // (another network id) never pollutes the local log
        let own_network = log.state().network;
        let mut incoming = Log::new();
        for value in &self.peer_roster {
            if let Ok(signed) = SignedEvent::from_value(value)
                && signed.event.network == own_network
            {
                let _ = incoming.insert(signed);
            }
        }
        if incoming.is_empty() {
            return Ok(0);
        }
        let before = log.len();
        let _ = log.merge(&incoming)?;
        let added = log.len().saturating_sub(before);
        if added > 0 {
            crate::state::save_log(state_dir, &log)?;
        }
        Ok(added)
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

    /// `GET` a cell of the peer's host graph (`domain: "graph"`, capability `graph.read`).
    pub fn graph_get(&mut self, path: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(
                &Message::new("GET")
                    .with_text("path", path)
                    .with_text("domain", "graph"),
            )?,
        ))
    }

    /// `TREE` under a prefix of the peer's host graph (`domain: "graph"`, `graph.read`).
    pub fn graph_tree(&mut self, prefix: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(
                &Message::new("TREE")
                    .with_text("prefix", prefix)
                    .with_text("domain", "graph"),
            )?,
        ))
    }

    /// `SRV_LIST` — the peer's `srv` registry (`srv.read`, ORD-204).
    pub fn srv_list(&mut self) -> Result<Reply> {
        Ok(Self::reply(&self.call(&Message::new("SRV_LIST"))?))
    }

    /// `SRV_DESCRIBE` — one entry of the peer's `srv` registry (`srv.read`, ORD-204).
    pub fn srv_describe(&mut self, name: &str) -> Result<Reply> {
        Ok(Self::reply(&self.call(
            &Message::new("SRV_DESCRIBE").with_text("name", name),
        )?))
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

impl NodeClient {
    /// `DISPATCH`: evaluate a script on the peer; the reply's `result` is the JSON outcome.
    pub fn dispatch(&mut self, script: &str, overlay: &Value) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(
                &Message::new("DISPATCH")
                    .with_text("script", script)
                    .with("overlay", overlay.clone()),
            )?,
        ))
    }

    /// `RUN_EXTERNAL`: an argv-allowlisted command on the peer.
    pub fn run_external(&mut self, argv: &[String]) -> Result<Reply> {
        let items: Vec<Value> = argv.iter().map(|arg| Value::text(arg.clone())).collect();
        Ok(Self::reply(&self.call(
            &Message::new("RUN_EXTERNAL").with("argv", Value::Array(items)),
        )?))
    }

    /// `PLAN`: stage config writes on the peer.
    pub fn plan(&mut self, script: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(&Message::new("PLAN").with_text("script", script))?,
        ))
    }

    /// `COMMIT` a staged txn.
    pub fn commit(&mut self, txn: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(&Message::new("COMMIT").with_text("txn", txn))?,
        ))
    }

    /// `ROLLBACK` a staged txn.
    pub fn rollback(&mut self, txn: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(&Message::new("ROLLBACK").with_text("txn", txn))?,
        ))
    }

    /// `SUBSCRIBE`: a watched prefix snapshot (poll in part B).
    pub fn subscribe(&mut self, prefix: &str) -> Result<Reply> {
        Ok(Self::reply(&self.call(
            &Message::new("SUBSCRIBE").with_text("prefix", prefix),
        )?))
    }

    /// `JOB_START`.
    pub fn job_start(&mut self, script: &str) -> Result<Reply> {
        Ok(Self::reply(&self.call(
            &Message::new("JOB_START").with_text("script", script),
        )?))
    }

    /// `JOB_STATUS`.
    pub fn job_status(&mut self, job: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(&Message::new("JOB_STATUS").with_text("job", job))?,
        ))
    }

    /// `JOB_CANCEL`.
    pub fn job_cancel(&mut self, job: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(&Message::new("JOB_CANCEL").with_text("job", job))?,
        ))
    }

    /// `BLOB_PUT`.
    pub fn blob_put(&mut self, id: &str, data: Vec<u8>) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(
                &Message::new("BLOB_PUT")
                    .with_text("id", id)
                    .with("data", Value::Bytes(data)),
            )?,
        ))
    }

    /// `BLOB_GET`.
    pub fn blob_get(&mut self, id: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(&Message::new("BLOB_GET").with_text("id", id))?,
        ))
    }

    /// `BUNDLE_PUT`.
    pub fn bundle_put(&mut self, bundle: &serde_json::Value) -> Result<Reply> {
        let text = serde_json::to_string(bundle).unwrap_or_default();
        Ok(Self::reply(&self.call(
            &Message::new("BUNDLE_PUT").with_text("bundle", text),
        )?))
    }

    /// `BUNDLE_GET`.
    pub fn bundle_get(&mut self, id: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(&Message::new("BUNDLE_GET").with_text("id", id))?,
        ))
    }

    /// `MODEL_CAPS`.
    pub fn model_caps(&mut self) -> Result<serde_json::Value> {
        let reply = self.call(&Message::new("MODEL_CAPS"))?;
        if reply.op == "ERROR" {
            return Err(NetError::Protocol(format!(
                "{}: MODEL_CAPS refused: {}",
                reply.text("code").unwrap_or(protocol::E_INVALID),
                reply.text("message").unwrap_or("")
            )));
        }
        Ok(reply
            .get("value")
            .map(Value::to_json)
            .unwrap_or(serde_json::Value::Null))
    }

    /// `MODEL_INFER`.
    pub fn model_infer(
        &mut self,
        model: &str,
        prompt: &str,
        max_tokens: u64,
        context: &str,
    ) -> Result<Reply> {
        self.model_infer_with(model, prompt, max_tokens, context, None, false)
    }

    /// `MODEL_INFER` with the §30.17 options: a JSON-schema gate (`schema`) and token streaming
    /// (`stream` → `STREAM` frames, then a final `VALUE` whose `text` is the concatenation).
    pub fn model_infer_with(
        &mut self,
        model: &str,
        prompt: &str,
        max_tokens: u64,
        context: &str,
        schema: Option<&str>,
        stream: bool,
    ) -> Result<Reply> {
        let mut message = Message::new("MODEL_INFER")
            .with_text("model", model)
            .with_text("prompt", prompt)
            .with("max_tokens", Value::Uint(max_tokens));
        if !context.is_empty() {
            message = message.with_text("context", context);
        }
        if let Some(schema) = schema {
            message = message.with_text("schema", schema);
        }
        if stream {
            message = message.with("stream", Value::Bool(true));
        }
        protocol::write_frame(&mut self.stream, &message)?;
        if !stream {
            return Ok(Self::reply(&protocol::read_frame(&mut self.stream)?));
        }
        let mut pieces = String::new();
        loop {
            let frame = protocol::read_frame(&mut self.stream)?;
            match frame.op.as_str() {
                "STREAM" => pieces.push_str(frame.text("piece").unwrap_or("")),
                "ERROR" => return Ok(Self::reply(&frame)),
                _ => {
                    let mut message = frame;
                    message
                        .fields
                        .push(("text".to_string(), Value::text(pieces.clone())));
                    return Ok(Reply::Value(message));
                }
            }
        }
    }

    /// `MODEL_EMBED`.
    pub fn model_embed(&mut self, model: &str, input: &str) -> Result<Reply> {
        Ok(Self::reply(
            &self.call(
                &Message::new("MODEL_EMBED")
                    .with_text("model", model)
                    .with_text("input", input),
            )?,
        ))
    }

    /// `MODEL_RERANK`.
    pub fn model_rerank(
        &mut self,
        model: &str,
        query: &str,
        documents: &[String],
    ) -> Result<Reply> {
        let items: Vec<Value> = documents.iter().map(|d| Value::text(d.clone())).collect();
        Ok(Self::reply(
            &self.call(
                &Message::new("MODEL_RERANK")
                    .with_text("model", model)
                    .with_text("query", query)
                    .with("documents", Value::Array(items)),
            )?,
        ))
    }

    /// `SHARE_GET`: the share's manifest (with the key when this node is a member).
    pub fn share_get(&mut self, name: &str) -> Result<Reply> {
        Ok(Self::reply(&self.call(
            &Message::new("SHARE_GET").with_text("name", name),
        )?))
    }

    /// `SHARE_PUT`: send a manifest; the reply carries the wanted blocks and any conflicts.
    pub fn share_put(&mut self, manifest: &serde_json::Value) -> Result<Reply> {
        let text = serde_json::to_string(manifest).unwrap_or_default();
        Ok(Self::reply(&self.call(
            &Message::new("SHARE_PUT").with_text("manifest", text),
        )?))
    }

    /// `ANSWER_SHARE` (T210): the peer's `answers` share snapshot — its pinned answer set.
    pub fn answer_share(&mut self) -> Result<Reply> {
        Ok(Self::reply(&self.call(&Message::new("ANSWER_SHARE"))?))
    }

    /// `SESSION_OPEN` (T211 / ORD-207): open a cpu session — argv (empty = the node's shell),
    /// cwd (empty = the grant's default root), lease in seconds, env lines `K=V`.
    pub fn session_open(
        &mut self,
        argv: &[String],
        cwd: &str,
        lease: u64,
        env: &[(String, String)],
    ) -> Result<Reply> {
        let env_text = env
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join("\n");
        let message = Message::new("SESSION_OPEN")
            .with(
                "argv",
                Value::Array(argv.iter().map(|arg| Value::text(arg.clone())).collect()),
            )
            .with_text("cwd", cwd)
            .with("lease", Value::Int(lease as i64))
            .with_text("env", env_text);
        Ok(Self::reply(&self.call(&message)?))
    }

    /// `SESSION_POLL`: the output since the last poll (`all` = the whole transcript).
    pub fn session_poll(&mut self, session: &str, all: bool) -> Result<Reply> {
        let message = Message::new("SESSION_POLL")
            .with_text("session", session)
            .with("all", Value::Bool(all));
        Ok(Self::reply(&self.call(&message)?))
    }

    /// `SESSION_INPUT`: write input to the session's PTY.
    pub fn session_input(&mut self, session: &str, data: &str) -> Result<Reply> {
        let message = Message::new("SESSION_INPUT")
            .with_text("session", session)
            .with_text("data", data);
        Ok(Self::reply(&self.call(&message)?))
    }

    /// `SESSION_CLOSE`: end the session and get its transcript.
    pub fn session_close(&mut self, session: &str) -> Result<Reply> {
        let message = Message::new("SESSION_CLOSE").with_text("session", session);
        Ok(Self::reply(&self.call(&message)?))
    }

    /// `SESSION_LIST`: the sessions of the node.
    pub fn session_list(&mut self) -> Result<Reply> {
        Ok(Self::reply(&self.call(&Message::new("SESSION_LIST"))?))
    }

    /// `DELEGATE` (T212 / ORD-208): hand a scoped, revocable, lease-bound handle of a srv entry to
    /// a third peer.
    pub fn delegate(
        &mut self,
        srv: &str,
        to: &str,
        capability: &str,
        roots: &[String],
        ttl: u64,
    ) -> Result<Reply> {
        let message = Message::new("DELEGATE")
            .with_text("srv", srv)
            .with_text("to", to)
            .with_text("capability", capability)
            .with(
                "roots",
                Value::Array(roots.iter().map(|root| Value::text(root.clone())).collect()),
            )
            .with("ttl", Value::Int(ttl as i64));
        Ok(Self::reply(&self.call(&message)?))
    }

    /// `REVOKE`: revoke a delegation by id (and every delegation derived from it).
    pub fn revoke(&mut self, id: &str) -> Result<Reply> {
        let message = Message::new("REVOKE").with_text("id", id);
        Ok(Self::reply(&self.call(&message)?))
    }

    /// `DELEGATIONS`: the delegation chains of the node.
    pub fn delegations(&mut self) -> Result<Reply> {
        Ok(Self::reply(&self.call(&Message::new("DELEGATIONS"))?))
    }
}
