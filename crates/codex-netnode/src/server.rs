//! The node daemon: listens on loopback, speaks the DRISL op protocol, gates every request through
//! the peer's grants (default deny) and audits both the request and its outcome.
//!
//! Part B serves the foundation ops (HELLO, CAPS, ATTACH, GET, SET, TREE, STAT, ROSTER_GET,
//! ROSTER_PUT, JOIN) and the network ops: DISPATCH/EVAL (a script evaluated on this node),
//! RUN_EXTERNAL (argv-allowlisted), PLAN/COMMIT/ROLLBACK (staged config changes), SUBSCRIBE
//! (a watched prefix snapshot), JOB_START/STATUS/CANCEL/CANCEL, BLOB_GET/PUT (the block store),
//! BUNDLE_PUT/GET (a dataset/tree that arrives and runs here), SHARE_GET/PUT (manifests, conflict
//! copies, block delta) and MODEL_CAPS/INFER/EMBED/RERANK (the stub inference seam).

use crate::transport::{Connection, Listener, LoopbackListener};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value as JsonValue, json};

use crate::bundle;
use crate::catalog::Catalog;
use crate::drisl::{self, Value};
use crate::error::{NetError, Result};
use crate::grants::{self, AuditLog, Decision};
use crate::identity::{NodeKey, short_id_of, verify_signature};
use crate::invite::by_code;
use crate::iroh_transport::IrohTransport;
use crate::libp2p_transport::Libp2pTransport;
use crate::model;
use crate::protocol::{self, Message};
use crate::roster::{Event, Log, Op, SignedEvent};
use crate::script::{self, DispatchResult, Stmt};
use crate::share::{self, FileEntry, PendingFile};
use crate::srv;
use crate::state::{self, NodeMeta};

/// A job record (JOB_START/STATUS/CANCEL).
#[derive(Debug, Clone)]
pub struct JobRecord {
    /// The job id.
    pub id: String,
    /// `done`, `failed` or `cancelled`.
    pub state: String,
    /// The dispatch result, as JSON text.
    pub result: Option<String>,
    /// When it started (unix seconds).
    pub started: u64,
}

/// The mutable state of a running daemon.
#[derive(Debug)]
pub struct Inner {
    state_dir: PathBuf,
    key: NodeKey,
    meta: NodeMeta,
    log: Log,
    config: BTreeMap<String, JsonValue>,
    audit: AuditLog,
    catalog: Catalog,
    jobs: BTreeMap<String, JobRecord>,
    txns: BTreeMap<String, BTreeMap<String, JsonValue>>,
    pending: BTreeMap<String, PendingFile>,
    /// The serving quota book (§30.17): in-flight and windowed request counts per (principal, class).
    quota: model::QuotaBook,
    /// The `codex models serve` declaration this node carries (`models/serve.json`), if any.
    serving: Option<JsonValue>,
    /// The cpu sessions of this node (`srv/cpu`; T211 / ORD-207).
    sessions: BTreeMap<String, crate::session::Session>,
    /// The session id counter.
    session_seq: u64,
}

/// Unix seconds now.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Load the identity a server needs (meta + node key).
fn load_server_identity(state_dir: &Path) -> Result<(NodeMeta, NodeKey)> {
    let Some(meta) = state::load_meta(state_dir)? else {
        return Err(NetError::State(
            "no node meta: run `codex net init --name <network>` first".to_string(),
        ));
    };
    let Some(key) = state::load_key(state_dir, false)? else {
        return Err(NetError::State(
            "no node key: run `codex net init --name <network>` first".to_string(),
        ));
    };
    Ok((meta, key))
}

fn write_text_file(path: Option<&Path>, text: &str) -> Result<()> {
    if let Some(path) = path {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, format!("{text}\n"))
            .map_err(|error| NetError::State(error.to_string()))?;
    }
    Ok(())
}

/// Serve until the process is stopped over the loopback TCP transport: bind `addr` (loopback
/// only), optionally write the bound address to `port_file`, and handle each connection on its
/// own thread.
pub fn serve(state_dir: &Path, addr: &str, port_file: Option<&Path>) -> Result<String> {
    let (meta, key) = load_server_identity(state_dir)?;
    let (listener, bound) = LoopbackListener::bind(addr)?;
    write_text_file(port_file, &bound)?;
    eprintln!("codex net serve listening on {bound}");
    serve_with(state_dir, key, meta, &listener, bound)
}

/// Serve over the **iroh** transport (SR-14): bind the endpoint for the node key (the endpoint id
/// IS the node id), write the ticket (`iroh:` + endpoint address) to `ticket_file`, record the
/// transport in the state dir, and handle each inbound QUIC bi stream on its own thread.
/// `local_only`: no relay, no discovery — direct 127.0.0.1 addresses only (tests, offline
/// networks). With `local_only == false` the endpoint uses the production preset (relay + discovery).
pub fn serve_iroh(
    state_dir: &Path,
    ticket_file: Option<&Path>,
    local_only: bool,
) -> Result<String> {
    let (meta, key) = load_server_identity(state_dir)?;
    let transport = IrohTransport::bind(&key, local_only)?;
    let ticket = transport.ticket().to_string();
    write_text_file(ticket_file, &ticket)?;
    let _ = state::save_transport(state_dir, "iroh", Some(&ticket), local_only);
    eprintln!("codex net iroh listening on {ticket}");
    serve_with(state_dir, key, meta, &transport, ticket)
}

/// Serve over the **libp2p** transport (SR-14 federation path): TCP + Noise + yamux, the
/// `/codex/1` stream protocol, with the traversal components enabled (identify, AutoNAT v2,
/// circuit relay v2 client, DCUtR, rendezvous — T187). The ticket (`libp2p:<multiaddr>`) is
/// written to `ticket_file`. The listener binds loopback and, unless `CODEX_LIBP2P_LOCAL=1`,
/// the non-loopback `0.0.0.0` address too (the LAN path).
pub fn serve_libp2p(state_dir: &Path, ticket_file: Option<&Path>) -> Result<String> {
    let (meta, key) = load_server_identity(state_dir)?;
    let local_only = matches!(
        std::env::var("CODEX_LIBP2P_LOCAL").as_deref(),
        Ok("1") | Ok("true")
    );
    let transport = Libp2pTransport::bind(&key, local_only)?;
    let ticket = transport.ticket().to_string();
    write_text_file(ticket_file, &ticket)?;
    let _ = state::save_transport(state_dir, "libp2p", Some(&ticket), local_only);
    eprintln!("codex net libp2p listening on {ticket}");
    serve_with(state_dir, key, meta, &transport, ticket)
}

fn serve_with(
    state_dir: &Path,
    key: NodeKey,
    meta: NodeMeta,
    listener: &dyn Listener,
    bound: String,
) -> Result<String> {
    let log = state::load_log(state_dir)?;
    let config = state::load_config_store(state_dir)?;
    let audit = AuditLog::open_buffered(&state::audit_path(state_dir))?;
    let catalog = Catalog::build(&key, &meta.network_id);
    let inner = Arc::new(Mutex::new(Inner {
        state_dir: state_dir.to_path_buf(),
        key,
        meta,
        log,
        config,
        audit,
        catalog,
        jobs: BTreeMap::new(),
        txns: BTreeMap::new(),
        pending: BTreeMap::new(),
        quota: model::QuotaBook::default(),
        serving: model::load_serving(state_dir),
        sessions: BTreeMap::new(),
        session_seq: 0,
    }));
    loop {
        let Ok(connection) = listener.accept() else {
            return Ok(bound);
        };
        let inner = Arc::clone(&inner);
        std::thread::spawn(move || {
            let mut connection = connection;
            let _ = serve_connection(&mut connection, &inner);
        });
    }
}

fn serve_connection(stream: &mut Connection, inner: &Arc<Mutex<Inner>>) -> Result<()> {
    let hello = protocol::read_frame(stream)?;
    if hello.op != "HELLO" {
        protocol::write_frame(
            stream,
            &Message::error(protocol::E_INVALID, "HELLO must come first"),
        )?;
        return Ok(());
    }
    let principal = hello.text("node").unwrap_or("").to_string();
    let caller_network = hello.text("network").unwrap_or("").to_string();
    let reply = {
        let guard = inner
            .lock()
            .map_err(|_| NetError::State("daemon lock poisoned".to_string()))?;
        Message::new("HELLO")
            .with("version", Value::Uint(protocol::VERSION as u64))
            .with_text("node", guard.key.node_id())
            .with_text("network", guard.meta.network_id.clone())
            .with("epoch", Value::Uint(guard.log.state().epoch))
            .with_text("catalog", guard.catalog.digest.clone())
            // T187 anti-entropy: the roster rides the HELLO reply (merged on the client's connect)
            .with("roster", Value::Array(guard.log.to_values()))
    };
    protocol::write_frame(stream, &reply)?;
    loop {
        let message = match protocol::read_frame(stream) {
            Ok(message) => message,
            Err(_) => return Ok(()),
        };
        let reply = if is_model_op(&message.op) {
            let reply = model_request(inner, stream, &principal, &caller_network, &message)?;
            // one batched write + one fsync per request (T191)
            if let Ok(mut guard) = inner.lock() {
                let _ = guard.audit.group_commit();
            }
            reply
        } else {
            let mut guard = inner
                .lock()
                .map_err(|_| NetError::State("daemon lock poisoned".to_string()))?;
            let reply = dispatch_call(&mut guard, &principal, &caller_network, &message, now());
            // the request's audit records are one write and one fsync, not one per append
            let _ = guard.audit.group_commit();
            reply
        };
        if reply.op.is_empty() {
            // the model path already wrote its reply (a stream finished with `VALUE`)
            continue;
        }
        protocol::write_frame(stream, &reply)?;
        if reply.op == "ERROR" && reply.text("code") == Some(protocol::E_INVALID) {
            return Ok(());
        }
    }
}

/// Whether an op belongs to the model serving surface (§30.17).
fn is_model_op(op: &str) -> bool {
    matches!(
        op,
        "MODEL_CAPS" | "MODEL_INFER" | "MODEL_EMBED" | "MODEL_RERANK"
    )
}

/// A prepared model request: what runs **after** the daemon lock is released, so concurrent
/// requests overlap and the quota's `max_concurrent` is a real in-flight bound (T188).
enum ModelJob {
    Caps {
        serving: Option<JsonValue>,
        queue: std::collections::BTreeMap<String, u32>,
    },
    Infer {
        name: String,
        prompt: String,
        max_tokens: u64,
        schema: Option<JsonValue>,
        stream: bool,
        /// The sampling temperature (`> 0` without a seed is stochastic; T210).
        temperature: Option<f64>,
        /// The sampling seed (a seeded call is keyed normally; T210).
        seed: Option<u64>,
    },
    Embed {
        name: String,
        input: String,
    },
    Rerank {
        name: String,
        query: String,
        documents: Vec<String>,
    },
}

fn audit_op_of(op: &str) -> &'static str {
    match op {
        "MODEL_CAPS" => "model.caps",
        "MODEL_INFER" => "model.infer",
        "MODEL_EMBED" => "model.embed",
        _ => "model.rerank",
    }
}

/// Authorize a model op under the lock: the gate (default deny, audited), the grant's bounds
/// (`classes`, `ctx_max`, `allow_remote_context`) and the quota reservation (`max_concurrent`,
/// `max_requests`/`window_secs`). Returns the prepared job and the reservation ticket.
fn model_authorize(
    inner: &mut Inner,
    principal: &str,
    message: &Message,
    now: u64,
) -> std::result::Result<(ModelJob, Option<model::Ticket>), Message> {
    let op = message.op.as_str();
    let audit_op = audit_op_of(op);
    let name = match op {
        "MODEL_INFER" => message.text("model").unwrap_or("coding").to_string(),
        "MODEL_EMBED" => message.text("model").unwrap_or("embed").to_string(),
        "MODEL_RERANK" => message.text("model").unwrap_or("rerank").to_string(),
        _ => "coding".to_string(),
    };
    let class = match op {
        "MODEL_CAPS" => "caps".to_string(),
        "MODEL_EMBED" => "embed".to_string(),
        "MODEL_RERANK" => "rerank".to_string(),
        _ => model::class_of(&name),
    };
    let capability = match op {
        "MODEL_CAPS" => "models.caps",
        "MODEL_INFER" => "models.infer",
        "MODEL_EMBED" => "models.embed",
        _ => "models.rerank",
    };
    let decision = inner.gate(principal, capability, audit_op, &class, now);
    if decision != Decision::Allow {
        return Err(deny(protocol::E_GRANT_DENIED, &decision));
    }
    let grant = grants::load_peer_grants(&inner.state_dir, principal)
        .unwrap_or_default()
        .grants
        .into_iter()
        .find(|g| g.capability == "models.serve" || g.capability.starts_with("models."));
    if let Some(grant) = &grant {
        if op != "MODEL_CAPS" && !grant.classes.is_empty() && !grant.classes.contains(&class) {
            return Err(Message::error(
                protocol::E_GRANT_DENIED,
                &format!("the models.serve grant does not cover class `{class}`"),
            ));
        }
        let sized = match op {
            "MODEL_INFER" => message.text("prompt").unwrap_or("").len() as u64,
            "MODEL_EMBED" => message.text("input").unwrap_or("").len() as u64,
            _ => 0,
        };
        if grant.ctx_max > 0 && sized > grant.ctx_max {
            return Err(Message::error(
                protocol::E_GRANT_DENIED,
                &format!(
                    "the request ({sized} bytes) exceeds ctx_max ({})",
                    grant.ctx_max
                ),
            ));
        }
        if op == "MODEL_INFER" {
            let context = message.text("context").unwrap_or("");
            if !context.is_empty() && !grant.allow_remote_context {
                return Err(Message::error(
                    protocol::E_GRANT_DENIED,
                    "the grant does not allow remote context",
                ));
            }
        }
    }
    let quota_class = class.clone();
    let ticket = match &grant {
        Some(grant) if op != "MODEL_CAPS" => {
            match inner.quota.reserve(
                principal,
                &quota_class,
                grant.max_concurrent,
                grant.max_requests,
                if grant.window_secs == 0 {
                    3600
                } else {
                    grant.window_secs
                },
                now,
            ) {
                Ok(ticket) => Some(ticket),
                Err(reason) => {
                    inner.audit_decision(
                        "in",
                        principal,
                        capability,
                        audit_op,
                        &quota_class,
                        &Decision::Deny(reason.clone()),
                        now,
                    );
                    return Err(Message::error(protocol::E_QUOTA, &reason));
                }
            }
        }
        _ => None,
    };
    let job = match op {
        "MODEL_CAPS" => {
            let mut queue = std::collections::BTreeMap::new();
            for info in model::models() {
                queue.insert(
                    info.class.clone(),
                    model::queue_depth(&inner.quota, &info.class),
                );
            }
            ModelJob::Caps {
                serving: inner.serving.clone(),
                queue,
            }
        }
        "MODEL_INFER" => {
            let max_tokens = message
                .get("max_tokens")
                .and_then(Value::as_i64)
                .unwrap_or(256)
                .max(0) as u64;
            let schema = message
                .text("schema")
                .filter(|text| !text.trim().is_empty())
                .and_then(|text| serde_json::from_str::<JsonValue>(text).ok());
            ModelJob::Infer {
                name,
                prompt: message.text("prompt").unwrap_or("").to_string(),
                max_tokens,
                schema,
                stream: matches!(message.get("stream"), Some(Value::Bool(true))),
                temperature: message.get("temperature").and_then(Value::as_f64),
                seed: message
                    .get("seed")
                    .and_then(Value::as_i64)
                    .map(|seed| seed.max(0) as u64),
            }
        }
        "MODEL_EMBED" => ModelJob::Embed {
            name,
            input: message.text("input").unwrap_or("").to_string(),
        },
        _ => ModelJob::Rerank {
            name,
            query: message.text("query").unwrap_or("").to_string(),
            documents: text_list(message, "documents"),
        },
    };
    Ok((job, ticket))
}

/// Run a prepared model job (no lock held) and return the reply message. T210: the model calls
/// consult the answer store before they compute (`crate::answers`).
fn model_execute(job: ModelJob, node: &str) -> Message {
    match job {
        ModelJob::Caps { serving, queue } => Message::new("VALUE").with(
            "value",
            Value::from_json(&model::caps_with(serving.as_ref(), &queue)),
        ),
        ModelJob::Infer {
            name,
            prompt,
            max_tokens,
            schema,
            stream,
            temperature,
            seed,
        } => {
            let answered = crate::answers::infer(
                node,
                &name,
                &prompt,
                max_tokens,
                schema.as_ref(),
                temperature,
                seed,
                crate::answers::Reuse::Class,
            );
            if schema.is_some() && answered.answer["error"] == "E_GRAMMAR" {
                let reason = answered.answer["message"]
                    .as_str()
                    .unwrap_or("the answer does not conform to the schema");
                return Message::error(protocol::E_GRAMMAR, reason);
            }
            let mut message = Message::new("VALUE")
                .with("value", Value::from_json(&answered.answer))
                .with("answer_reused", Value::Bool(answered.reused))
                .with("answer_key", Value::text(answered.key));
            if stream {
                message = message.with("streamed", Value::Bool(false));
            }
            message
        }
        ModelJob::Embed { name, input } => {
            let answered = crate::answers::embed(node, &name, &input);
            Message::new("VALUE")
                .with("value", Value::from_json(&answered.answer))
                .with("answer_reused", Value::Bool(answered.reused))
                .with("answer_key", Value::text(answered.key))
        }
        ModelJob::Rerank {
            name,
            query,
            documents,
        } => {
            let answered = crate::answers::rerank(node, &name, &query, &documents);
            Message::new("VALUE")
                .with("value", Value::from_json(&answered.answer))
                .with("answer_reused", Value::Bool(answered.reused))
                .with("answer_key", Value::text(answered.key))
        }
    }
}

/// Serve a model op: authorize under the lock, release the lock, run the model (streaming the
/// `STREAM` frames when asked), release the quota reservation. Writes the reply itself and returns
/// an empty-op message when it streamed.
fn model_request(
    inner: &Arc<Mutex<Inner>>,
    stream: &mut Connection,
    principal: &str,
    caller_network: &str,
    message: &Message,
) -> Result<Message> {
    let now_value = now();
    let (job, ticket) = {
        let mut guard = inner
            .lock()
            .map_err(|_| NetError::State("daemon lock poisoned".to_string()))?;
        refresh_log(&mut guard);
        let own = guard.meta.network_id.clone();
        let federated_caller = !(caller_network.is_empty()
            || caller_network == own
            || guard.log.state().is_member(principal));
        if federated_caller {
            // across a peering the request stays on the locked dispatch path (peering exposure,
            // peering id in the audit chain); no streaming, no quota unlock
            return Ok(dispatch_call(
                &mut guard,
                principal,
                caller_network,
                message,
                now_value,
            ));
        }
        match model_authorize(&mut guard, principal, message, now_value) {
            Ok(pair) => pair,
            Err(refusal) => return Ok(refusal),
        }
    };
    if let ModelJob::Infer {
        name,
        prompt,
        max_tokens,
        schema: None,
        stream: true,
        ..
    } = &job
    {
        // streaming: `STREAM` frames first, then the final `VALUE` carrying the whole answer
        let pieces = model::infer_stream(name, prompt, *max_tokens);
        for piece in &pieces {
            protocol::write_frame(
                stream,
                &Message::new("STREAM")
                    .with_text("piece", piece.clone())
                    .with_text("model", name.clone()),
            )?;
        }
        let mut answer = model::infer(name, prompt, *max_tokens);
        answer["streamed"] = JsonValue::Bool(true);
        answer["pieces"] = JsonValue::from(pieces.len() as u64);
        let reply = Message::new("VALUE").with("value", Value::from_json(&answer));
        protocol::write_frame(stream, &reply)?;
        if let Some(ticket) = ticket.as_ref() {
            let mut guard = inner
                .lock()
                .map_err(|_| NetError::State("daemon lock poisoned".to_string()))?;
            guard.quota.release(ticket);
        }
        return Ok(Message::empty());
    }
    let node = inner
        .lock()
        .map(|guard| crate::answers::node_name(Some(&guard.state_dir)))
        .unwrap_or_else(|_| "local".to_string());
    let reply = model_execute(job, &node);
    if let Some(ticket) = ticket {
        let mut guard = inner
            .lock()
            .map_err(|_| NetError::State("daemon lock poisoned".to_string()))?;
        guard.quota.release(&ticket);
    }
    Ok(reply)
}

fn deny(code: &str, decision: &Decision) -> Message {
    let message = match decision {
        Decision::Deny(reason) => reason.clone(),
        Decision::NeedsConfirm(reason) => reason.clone(),
        Decision::Allow => String::new(),
    };
    let code = match decision {
        Decision::NeedsConfirm(_) => protocol::E_NEEDS_CONFIRM,
        _ => code,
    };
    Message::error(code, &message)
}

fn json_text(value: &JsonValue) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

fn text_list(message: &Message, key: &str) -> Vec<String> {
    match message.get(key) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

impl Inner {
    #[allow(clippy::too_many_arguments)]
    fn audit_decision(
        &mut self,
        direction: &str,
        principal: &str,
        capability: &str,
        op: &str,
        path: &str,
        decision: &Decision,
        now: u64,
    ) {
        self.audit_decision_chain(
            direction,
            principal,
            capability,
            op,
            path,
            decision,
            &[],
            now,
        );
    }

    /// Audit a decision with the delegation chain of the grant that made it (ORD-208 / T212).
    #[allow(clippy::too_many_arguments)]
    fn audit_decision_chain(
        &mut self,
        direction: &str,
        principal: &str,
        capability: &str,
        op: &str,
        path: &str,
        decision: &Decision,
        chain: &[String],
        now: u64,
    ) {
        let epoch = self.log.state().epoch;
        if chain.is_empty() {
            let _ = self.audit.append(
                direction, epoch, principal, capability, op, path, decision, now,
            );
        } else {
            let _ = self.audit.append_chain(
                direction, epoch, principal, capability, op, path, decision, chain, now,
            );
        }
    }

    /// Evaluate the principal's grants for a capability and path, auditing the decision (with the
    /// delegation chain of the deciding grant, when it is a delegated one) under the roster epoch.
    fn gate(
        &mut self,
        principal: &str,
        capability: &str,
        op: &str,
        path: &str,
        now: u64,
    ) -> Decision {
        if !self.log.state().is_member(principal) {
            let decision = Decision::Deny(format!("`{principal}` is not a member of this network"));
            self.audit_decision("in", principal, capability, op, path, &decision, now);
            return decision;
        }
        let grants = grants::load_peer_grants(&self.state_dir, principal).unwrap_or_default();
        let (decision, chain) =
            grants::evaluate_with_chain(&grants, capability, path, "agent", now);
        self.audit_decision_chain(
            "in", principal, capability, op, path, &decision, &chain, now,
        );
        decision
    }

    fn save_config(&self) -> Result<()> {
        state::save_config_store(&self.state_dir, &self.config)
    }

    fn apply_get(&mut self, principal: &str, path: &str, op: &str, now: u64) -> Result<JsonValue> {
        let decision = self.gate(principal, "config.read", op, path, now);
        if decision != Decision::Allow {
            return Err(NetError::Denied(match &decision {
                Decision::NeedsConfirm(reason) | Decision::Deny(reason) => reason.clone(),
                Decision::Allow => String::new(),
            }));
        }
        self.config
            .get(path)
            .cloned()
            .ok_or_else(|| NetError::NotFound(format!("no config value at `{path}`")))
    }

    fn apply_set(
        &mut self,
        principal: &str,
        path: &str,
        value: JsonValue,
        op: &str,
        now: u64,
    ) -> Result<()> {
        let decision = self.gate(principal, "config.write", op, path, now);
        if decision != Decision::Allow {
            return Err(NetError::Denied(match &decision {
                Decision::NeedsConfirm(reason) | Decision::Deny(reason) => reason.clone(),
                Decision::Allow => String::new(),
            }));
        }
        self.config.insert(path.to_string(), value);
        self.save_config()
    }

    /// Append a value to a list (or create a one-element list) at a config path.
    fn apply_append(
        &mut self,
        principal: &str,
        path: &str,
        value: String,
        op: &str,
        now: u64,
    ) -> Result<JsonValue> {
        let decision = self.gate(principal, "config.write", op, path, now);
        if decision != Decision::Allow {
            return Err(NetError::Denied(match &decision {
                Decision::NeedsConfirm(reason) | Decision::Deny(reason) => reason.clone(),
                Decision::Allow => String::new(),
            }));
        }
        let mut list = match self.config.get(path) {
            Some(JsonValue::Array(items)) => items.clone(),
            Some(JsonValue::String(text)) if !text.is_empty() => {
                vec![JsonValue::String(text.clone())]
            }
            _ => Vec::new(),
        };
        let item = JsonValue::String(value);
        if !list.contains(&item) {
            list.push(item);
        }
        let value = JsonValue::Array(list);
        self.config.insert(path.to_string(), value.clone());
        self.save_config()?;
        Ok(value)
    }

    /// Run an argv-allowlisted command (roots of the `host.exec` grant name the allowed argv[0]).
    fn run_external(
        &mut self,
        principal: &str,
        argv: &[String],
        op: &str,
        now: u64,
    ) -> std::result::Result<JsonValue, Message> {
        if argv.is_empty() {
            return Err(Message::error(
                protocol::E_INVALID,
                "RUN_EXTERNAL needs an argv",
            ));
        }
        let decision = self.gate(principal, "host.exec", op, &argv[0], now);
        if decision != Decision::Allow {
            return Err(match decision {
                Decision::NeedsConfirm(reason) => {
                    Message::error(protocol::E_NEEDS_CONFIRM, &reason)
                }
                Decision::Deny(reason) => Message::error(protocol::E_GRANT_DENIED, &reason),
                Decision::Allow => Message::error(protocol::E_GRANT_DENIED, "denied"),
            });
        }
        let output = std::process::Command::new(&argv[0])
            .args(&argv[1..])
            .output()
            .map_err(|error| {
                Message::error(
                    protocol::E_EXEC,
                    &format!("`{}` did not run: {error}", argv[0]),
                )
            })?;
        let exit = output.status.code().unwrap_or(-1);
        Ok(json!({
            "argv": argv,
            "exit": exit,
            "stdout": String::from_utf8_lossy(&output.stdout).trim_end().to_string(),
            "stderr": String::from_utf8_lossy(&output.stderr).trim_end().to_string(),
        }))
    }

    /// Evaluate a dispatch script on this node: its gate, its config store, its CPU.
    fn run_script(
        &mut self,
        principal: &str,
        script: &str,
        overlay: &JsonValue,
        op: &str,
        now: u64,
    ) -> DispatchResult {
        let statements = match script::parse(script) {
            Ok(statements) => statements,
            Err(message) => {
                return DispatchResult::failure(protocol::E_INVALID, &message, Vec::new());
            }
        };
        let overlay_keys: Vec<String> = overlay
            .as_object()
            .map(|map| map.keys().cloned().collect())
            .unwrap_or_default();
        let mut result = DispatchResult {
            value: JsonValue::Null,
            log: Vec::new(),
            artifacts: Vec::new(),
            overlay: overlay_keys,
            error: None,
        };
        for statement in statements {
            match statement {
                Stmt::Get(path) => {
                    if let Some(key) = path.strip_prefix("overlay.") {
                        let value = overlay.get(key).cloned().unwrap_or(JsonValue::Null);
                        result.log.push(format!("get {path} -> {value}"));
                        result.value = value;
                        continue;
                    }
                    match self.apply_get(principal, &path, op, now) {
                        Ok(value) => {
                            result.log.push(format!("get {path} -> {value}"));
                            result.value = value;
                        }
                        Err(NetError::Denied(reason)) => {
                            result.error =
                                Some(json!({"code": protocol::E_GRANT_DENIED, "message": reason}));
                            result.log.push(format!("get {path} denied"));
                            return result;
                        }
                        Err(error) => {
                            result.error = Some(
                                json!({"code": protocol::E_NOT_FOUND, "message": error.to_string()}),
                            );
                            result.log.push(format!("get {path} failed"));
                            return result;
                        }
                    }
                }
                Stmt::Set { path, value } => {
                    let value = script::parse_value(&value);
                    match self.apply_set(principal, &path, value.clone(), op, now) {
                        Ok(()) => {
                            result.log.push(format!("set {path}"));
                            result.artifacts.push(json!({"path": path, "value": value}));
                        }
                        Err(NetError::Denied(reason)) => {
                            result.error =
                                Some(json!({"code": protocol::E_GRANT_DENIED, "message": reason}));
                            result.log.push(format!("set {path} denied"));
                            return result;
                        }
                        Err(error) => {
                            result.error = Some(
                                json!({"code": protocol::E_INVALID, "message": error.to_string()}),
                            );
                            return result;
                        }
                    }
                }
                Stmt::Append { path, value } => {
                    match self.apply_append(principal, &path, value.clone(), op, now) {
                        Ok(new_value) => {
                            result.log.push(format!("append {path} {value}"));
                            result
                                .artifacts
                                .push(json!({"path": path, "value": new_value}));
                        }
                        Err(NetError::Denied(reason)) => {
                            result.error =
                                Some(json!({"code": protocol::E_GRANT_DENIED, "message": reason}));
                            result.log.push(format!("append {path} denied"));
                            return result;
                        }
                        Err(error) => {
                            result.error = Some(
                                json!({"code": protocol::E_INVALID, "message": error.to_string()}),
                            );
                            return result;
                        }
                    }
                }
                Stmt::Run(argv) => match self.run_external(principal, &argv, op, now) {
                    Ok(output) => {
                        let exit = output["exit"].as_i64().unwrap_or(-1);
                        result
                            .log
                            .push(format!("run {} -> exit {exit}", argv.join(" ")));
                        result.artifacts.push(output);
                        if exit != 0 {
                            result.error = Some(
                                json!({"code": protocol::E_EXEC, "message": format!("`{}` exited {exit}", argv.join(" "))}),
                            );
                            return result;
                        }
                    }
                    Err(message) => {
                        result.log.push(format!("run {} refused", argv.join(" ")));
                        result.error = Some(json!({
                            "code": message.text("code").unwrap_or(protocol::E_GRANT_DENIED),
                            "message": message.text("message").unwrap_or(""),
                        }));
                        return result;
                    }
                },
                Stmt::Bundle { id, entry } => {
                    let decision = self.gate(principal, "bundle.run", op, &id, now);
                    if decision != Decision::Allow {
                        result.error = Some(json!({
                            "code": protocol::E_GRANT_DENIED,
                            "message": match decision {
                                Decision::NeedsConfirm(reason) | Decision::Deny(reason) => reason,
                                Decision::Allow => String::new(),
                            }
                        }));
                        result.log.push(format!("bundle {id} denied"));
                        return result;
                    }
                    match bundle::run(&self.state_dir, &id, &entry) {
                        Ok(output) => {
                            let exit = output["exit"].as_i64().unwrap_or(-1);
                            result
                                .log
                                .push(format!("bundle {id} {entry} -> exit {exit}"));
                            result.value = output["stdout"].clone();
                            result.artifacts.push(output);
                            if exit != 0 {
                                result.error = Some(
                                    json!({"code": protocol::E_EXEC, "message": format!("bundle entry exited {exit}")}),
                                );
                                return result;
                            }
                        }
                        Err(error) => {
                            result.error = Some(
                                json!({"code": protocol::E_NOT_FOUND, "message": error.to_string()}),
                            );
                            return result;
                        }
                    }
                }
            }
        }
        result
    }

    fn blob_path(&self, id: &str) -> PathBuf {
        let clean: String = id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.state_dir.join("net").join("blobs").join(clean)
    }

    fn blob_get(&self, id: &str) -> Result<Vec<u8>> {
        let path = self.blob_path(id);
        if !path.is_file() {
            return Err(NetError::NotFound(format!("no blob `{id}`")));
        }
        std::fs::read(&path).map_err(|error| NetError::State(error.to_string()))
    }

    /// Store a blob, then assemble any pending file whose blocks are now complete.
    fn blob_put(&mut self, principal: &str, id: &str, data: Vec<u8>) -> Result<Vec<String>> {
        let path = self.blob_path(id);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| NetError::State(error.to_string()))?;
        }
        std::fs::write(&path, &data).map_err(|error| NetError::State(error.to_string()))?;
        let mut assembled = Vec::new();
        let ready: Vec<String> = self
            .pending
            .iter()
            .filter(|(_, pending)| {
                pending
                    .blocks
                    .iter()
                    .all(|block| self.blob_path(block).is_file())
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in ready {
            if let Some(pending) = self.pending.remove(&key)
                && self.assemble(&pending, principal)?
            {
                assembled.push(pending.path.clone());
            }
        }
        Ok(assembled)
    }

    /// Assemble one pending file from its blocks: decrypt when confidential, verify every block
    /// against its hash and the concatenation against the root, write the file.
    fn assemble(&mut self, pending: &PendingFile, principal: &str) -> Result<bool> {
        let mut share = match share::load_share(&self.state_dir, &pending.share)? {
            Some(share) => share,
            None => return Ok(false),
        };
        if share.mirror {
            // a mirror holds ciphertext only: nothing is decrypted or assembled locally (§37.6)
            return Ok(false);
        }
        let mut bytes = Vec::new();
        for block in &pending.blocks {
            let raw = self.blob_get(block)?;
            let plain = if share.confidential() {
                share::decrypt(&share.key, &raw)?
            } else {
                raw
            };
            if share::block_id(&plain) != *block {
                return Err(NetError::Identity(format!(
                    "block `{block}` does not verify"
                )));
            }
            bytes.extend_from_slice(&plain);
        }
        if share::root_of(&bytes) != pending.root {
            return Err(NetError::Identity(format!(
                "`{}` does not match its root after assembly",
                pending.path
            )));
        }
        let target = Path::new(&share.path).join(&pending.path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|error| NetError::State(error.to_string()))?;
        }
        std::fs::write(&target, &bytes).map_err(|error| NetError::State(error.to_string()))?;
        let entry = FileEntry {
            path: pending.path.clone(),
            hash: pending.root.clone(),
            size: bytes.len() as u64,
            mtime: now(),
            kind: "file".to_string(),
            blocks: pending.blocks.clone(),
        };
        share
            .base
            .insert(pending.path.clone(), pending.root.clone());
        share.files.insert(pending.path.clone(), entry);
        share::bump(
            &mut share,
            &short_id_of(&self.key.node_id()),
            &format!("applied {} from {}", pending.path, short_id_of(principal)),
        );
        share::save_share(&self.state_dir, &share)?;
        Ok(true)
    }

    /// Seed this node's blob store with a file's blocks (encrypted when confidential) so the node
    /// can serve them.
    fn store_blocks(&self, share: &crate::share::Share, data: &[u8]) -> Result<()> {
        let dir = self.state_dir.join("net").join("blobs");
        std::fs::create_dir_all(&dir).map_err(|error| NetError::State(error.to_string()))?;
        for chunk in data.chunks(share::BLOCK_SIZE) {
            let id = share::block_id(chunk);
            let path = self.blob_path(&id);
            if path.is_file() {
                continue;
            }
            let payload = if share.confidential() {
                share::encrypt(&share.key, chunk)?
            } else {
                chunk.to_vec()
            };
            std::fs::write(&path, payload).map_err(|error| NetError::State(error.to_string()))?;
        }
        Ok(())
    }

    /// Apply an incoming manifest to a local share: conflict copies, base tracking, pending
    /// assembly, the wanted-block delta.
    fn apply_manifest(
        &mut self,
        _principal: &str,
        name: &str,
        manifest: &JsonValue,
    ) -> Result<JsonValue> {
        let mut share = share::load_share(&self.state_dir, name)?
            .ok_or_else(|| NetError::NotFound(format!("no share named `{name}` on this node")))?;
        let root = PathBuf::from(&share.path);
        std::fs::create_dir_all(&root).map_err(|error| NetError::State(error.to_string()))?;
        let mut wanted: Vec<String> = Vec::new();
        let mut accepted: Vec<String> = Vec::new();
        let mut conflicts: Vec<JsonValue> = Vec::new();
        // the losing copy is the receiver's own version, kept as `<path>.conflict-<own>-<epoch>`
        let node_short = short_id_of(&self.key.node_id());
        let epoch = share.epoch + 1;
        for incoming in share::manifest_entries(manifest) {
            let local_now = share::hash_file(&root.join(&incoming.path))?;
            let local_hash = local_now.as_ref().map(|entry| entry.hash.clone());
            let base = share.base.get(&incoming.path).cloned();
            if local_hash.as_deref() == Some(incoming.hash.as_str()) {
                share
                    .base
                    .insert(incoming.path.clone(), incoming.hash.clone());
                share.files.insert(incoming.path.clone(), incoming.clone());
                continue;
            }
            let local_changed = match (&local_hash, &base) {
                (Some(local), Some(base)) => local != base,
                (Some(_), None) => true,
                (None, _) => false,
            };
            let remote_changed = match (&base, &incoming.hash) {
                (Some(base), hash) => hash != base,
                (None, _) => true,
            };
            if local_changed && !remote_changed {
                // local is ahead: keep it, the peer will receive it on the next push
                continue;
            }
            if local_changed && remote_changed {
                // both sides changed: keep the losing copy as a conflict file, never silently
                let copy = share::conflict_copy(&incoming.path, &node_short, epoch);
                let copy_path = root.join(&copy);
                if let Some(parent) = copy_path.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|error| NetError::State(error.to_string()))?;
                }
                std::fs::copy(root.join(&incoming.path), &copy_path)
                    .map_err(|error| NetError::State(error.to_string()))?;
                if let Some(mut entry) = share::hash_file(&copy_path)? {
                    entry.path = copy.clone();
                    if let Ok(bytes) = std::fs::read(&copy_path) {
                        self.store_blocks(&share, &bytes)?;
                    }
                    share.base.insert(copy.clone(), entry.hash.clone());
                    share.files.insert(copy.clone(), entry);
                }
                share.conflicts.push(share::Conflict {
                    path: incoming.path.clone(),
                    copy: copy.clone(),
                    node: node_short.clone(),
                    epoch,
                });
                conflicts.push(json!({"path": incoming.path, "copy": copy, "node": node_short, "epoch": epoch}));
            }
            for block in &incoming.blocks {
                if !self.blob_path(block).is_file() && !wanted.contains(block) {
                    wanted.push(block.clone());
                }
            }
            if !share.mirror {
                self.pending.insert(
                    format!("{name}:{}", incoming.path),
                    PendingFile {
                        share: name.to_string(),
                        path: incoming.path.clone(),
                        root: incoming.hash.clone(),
                        blocks: incoming.blocks.clone(),
                    },
                );
            } else {
                // a mirror never assembles plaintext: its manifest follows the accepted entry
                share.files.insert(incoming.path.clone(), incoming.clone());
            }
            accepted.push(incoming.path);
        }
        // signed tombstones: delete paths the peer deleted (signature by the principal)
        if let Some(tombstones) = manifest["tombstones"].as_array() {
            for entry in tombstones {
                let path = entry["path"].as_str().unwrap_or("");
                if path.is_empty() {
                    continue;
                }
                let target = root.join(path);
                if target.is_file() {
                    let _ = std::fs::remove_file(&target);
                }
                share
                    .tombstones
                    .insert(path.to_string(), entry["epoch"].as_u64().unwrap_or(0));
                share.base.remove(path);
                share.files.remove(path);
            }
        }
        if !accepted.is_empty() || !conflicts.is_empty() {
            share::bump(
                &mut share,
                &short_id_of(&self.key.node_id()),
                &format!("accepted {} file(s) from {}", accepted.len(), node_short),
            );
        }
        share::save_share(&self.state_dir, &share)?;
        // a pending entry whose blocks are already in the blob store (the same content arrived
        // before, or the file is empty) has nothing to wait for: assemble it now, or it would sit
        // until an unrelated `BLOB_PUT` (T195 / D0338)
        let ready: Vec<String> = self
            .pending
            .iter()
            .filter(|(_, pending)| {
                pending.share == name
                    && pending
                        .blocks
                        .iter()
                        .all(|block| self.blob_path(block).is_file())
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in ready {
            if let Some(pending) = self.pending.remove(&key) {
                self.assemble(&pending, _principal)?;
            }
        }
        Ok(json!({"wanted": wanted, "accepted": accepted, "conflicts": conflicts}))
    }
}

/// Merge the on-disk roster log into the daemon's in-memory copy: roster changes made by the
/// CLI (`net remove`, `net reauth`, `net leave`, `net sync`) in another process are seen by the
/// next request, so a removed node is refused immediately.
fn refresh_log(inner: &mut Inner) {
    if let Ok(disk) = state::load_log(&inner.state_dir) {
        let _ = inner.log.merge(&disk);
    }
}

/// Dispatch a message from a caller, federating when the caller claims a foreign network: a node
/// that is not a member of this network may only reach capabilities a signed peering record
/// exposes (SR-14, §37.2). Every foreign request is audited with the peering record id and the
/// roster epoch.
fn dispatch_call(
    inner: &mut Inner,
    principal: &str,
    caller_network: &str,
    message: &Message,
    now: u64,
) -> Message {
    refresh_log(inner);
    let own = inner.meta.network_id.clone();
    if caller_network.is_empty() || caller_network == own || inner.log.state().is_member(principal)
    {
        return dispatch(inner, principal, message, now);
    }
    federated(inner, principal, caller_network, message, now)
}

/// The capability an op asks for.
/// Whether a message asks the **graph** domain rather than the config store (T187): a `GET` /
/// `TREE` with `domain: "graph"` reads the node's own host graph (`env.*`, `fs.*`, `bin.*`)
/// under the `graph.read` capability, default deny.
fn graph_domain(message: &Message) -> bool {
    message.text("domain") == Some("graph")
}

/// Read one cell of the node's host graph under `graph.read` (default deny, audited by the
/// caller's gate). The remote error maps to `NetError` codes.
fn graph_get_value(
    inner: &mut Inner,
    principal: &str,
    path: &str,
    op: &str,
    now: u64,
) -> std::result::Result<JsonValue, NetError> {
    let decision = inner.gate(principal, "graph.read", op, path, now);
    if decision != Decision::Allow {
        return Err(NetError::Denied(match &decision {
            Decision::NeedsConfirm(reason) | Decision::Deny(reason) => reason.clone(),
            Decision::Allow => String::new(),
        }));
    }
    let mut graph = codex_graph::Graph::host();
    // the srv registry is part of the node's graph view (ORD-204): `srv.models` resolves remotely
    graph.mount(Box::new(srv::SrvResolver::new()));
    let cell = graph
        .resolve_str(path)
        .map_err(|error| NetError::NotFound(error.to_string()))?;
    Ok(cell.value.to_json())
}

/// The children of a prefix in the node's host graph, as path strings, under `graph.read`.
fn graph_tree_keys(
    inner: &mut Inner,
    principal: &str,
    prefix: &str,
    op: &str,
    now: u64,
) -> std::result::Result<Vec<String>, NetError> {
    let decision = inner.gate(principal, "graph.read", op, prefix, now);
    if decision != Decision::Allow {
        return Err(NetError::Denied(match &decision {
            Decision::NeedsConfirm(reason) | Decision::Deny(reason) => reason.clone(),
            Decision::Allow => String::new(),
        }));
    }
    let graph = codex_graph::Graph::host();
    let path =
        codex_proto::parse_path(prefix).map_err(|error| NetError::NotFound(error.to_string()))?;
    let children = graph
        .children(&path)
        .map_err(|error| NetError::NotFound(error.to_string()))?;
    Ok(children
        .iter()
        .map(|child| {
            let last = child
                .path
                .segments
                .last()
                .and_then(|segment| match &segment.kind {
                    codex_proto::SegmentKind::Key(name) => Some(name.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            if prefix.is_empty() {
                format!("{}.{last}", child.path.root)
            } else if child.path.root == prefix {
                format!("{prefix}.{last}")
            } else {
                format!("{}.{last}", child.path.root)
            }
        })
        .collect())
}

/// The capability an op needs, taking the `graph` domain into account (T187).
fn capability_for(op: &str, message: &Message) -> Option<&'static str> {
    if graph_domain(message) && matches!(op, "GET" | "TREE" | "STAT") {
        Some("graph.read")
    } else {
        op_capability(op)
    }
}

fn op_capability(op: &str) -> Option<&'static str> {
    match op {
        "HELLO" | "CAPS" => Some("network.catalog"),
        "GET" | "TREE" | "STAT" => Some("config.read"),
        "SET" => Some("config.write"),
        "BLOB_GET" => Some("blob.read"),
        "BLOB_PUT" => Some("blob.write"),
        "SHARE_GET" => Some("share.read"),
        "SHARE_PUT" => Some("share.write"),
        "MODEL_CAPS" => Some("models.caps"),
        "MODEL_INFER" => Some("models.infer"),
        "MODEL_EMBED" => Some("models.embed"),
        "MODEL_RERANK" => Some("models.rerank"),
        "SRV_LIST" | "SRV_DESCRIBE" => Some(srv::SRV_READ),
        "ANSWER_SHARE" => Some(protocol::ANSWER_READ),
        "SESSION_OPEN" | "SESSION_INPUT" | "SESSION_POLL" | "SESSION_CLOSE" | "SESSION_LIST" => {
            Some(protocol::CPU_RUN)
        }
        "DELEGATE" | "REVOKE" => Some(protocol::SRV_SHARE),
        "DELEGATIONS" => Some(srv::SRV_READ),
        _ => None,
    }
}

fn federated(
    inner: &mut Inner,
    principal: &str,
    caller_network: &str,
    message: &Message,
    now: u64,
) -> Message {
    let op = message.op.clone();
    let path = message.text("path").unwrap_or("").to_string();
    let state = inner.log.state();
    let epoch = state.epoch;
    let Some(peering) = state.peerings.get(caller_network).cloned() else {
        let decision = Decision::Deny(format!(
            "no peering with network `{caller_network}`: `{op}` is refused"
        ));
        let capability = capability_for(&op, message).unwrap_or("peering");
        let _ = inner.audit.append(
            "in", epoch, principal, capability, &op, &path, &decision, now,
        );
        return Message::error(
            protocol::E_GRANT_DENIED,
            &format!("no peering with network `{caller_network}`"),
        );
    };
    let Some(capability) = capability_for(&op, message) else {
        let decision = Decision::Deny(format!(
            "op `{op}` is not reachable across a peering with `{caller_network}`"
        ));
        let _ = inner.audit.append_peering(
            "in",
            epoch,
            principal,
            "peering",
            &op,
            &path,
            &decision,
            &peering.record,
            now,
        );
        return Message::error(
            protocol::E_GRANT_DENIED,
            &format!("op `{op}` is not reachable across a peering with `{caller_network}`"),
        );
    };
    if !peering
        .expose
        .iter()
        .any(|grant| grants::capability_matches(grant, capability))
    {
        let decision = Decision::Deny(format!(
            "capability `{capability}` is not exposed to network `{caller_network}` by peering {}",
            peering.record
        ));
        let _ = inner.audit.append_peering(
            "in",
            epoch,
            principal,
            capability,
            &op,
            &path,
            &decision,
            &peering.record,
            now,
        );
        return Message::error(protocol::E_GRANT_DENIED, &decision_message(&decision));
    }
    let reply = match op.as_str() {
        "HELLO" => Message::new("HELLO")
            .with("version", Value::Uint(protocol::VERSION as u64))
            .with_text("node", inner.key.node_id())
            .with_text("network", inner.meta.network_id.clone())
            .with("epoch", Value::Uint(epoch))
            .with_text("catalog", inner.catalog.digest.clone())
            // T187 anti-entropy: the roster rides the HELLO reply
            .with("roster", Value::Array(inner.log.to_values())),
        "CAPS" => Message::new("CAPS").with("catalog", inner.catalog.to_value()),
        "GET" => {
            let read = if graph_domain(message) {
                graph_get_value(inner, principal, &path, "GET", now)
            } else {
                inner
                    .config
                    .get(&path)
                    .cloned()
                    .ok_or_else(|| NetError::NotFound(format!("no config value at `{path}`")))
            };
            match read {
                Ok(value) => Message::new("VALUE")
                    .with_text("path", path.clone())
                    .with("value", Value::from_json(&value)),
                Err(NetError::Denied(reason)) => Message::error(protocol::E_GRANT_DENIED, &reason),
                Err(error) => Message::error(protocol::E_NOT_FOUND, &error.to_string()),
            }
        }
        "SET" => {
            let value = message
                .get("value")
                .map(Value::to_json)
                .unwrap_or(JsonValue::Null);
            inner.config.insert(path.clone(), value.clone());
            match inner.save_config() {
                Ok(()) => Message::new("VALUE")
                    .with_text("path", path.clone())
                    .with("value", Value::from_json(&value)),
                Err(error) => Message::error(protocol::E_INVALID, &error.to_string()),
            }
        }
        "TREE" => {
            if graph_domain(message) {
                let prefix = message.text("prefix").unwrap_or("").to_string();
                match graph_tree_keys(inner, principal, &prefix, "TREE", now) {
                    Ok(keys) => Message::new("VALUE").with(
                        "keys",
                        Value::Array(keys.into_iter().map(Value::text).collect()),
                    ),
                    Err(NetError::Denied(reason)) => {
                        Message::error(protocol::E_GRANT_DENIED, &reason)
                    }
                    Err(error) => Message::error(protocol::E_NOT_FOUND, &error.to_string()),
                }
            } else {
                let keys: Vec<Value> = inner
                    .config
                    .keys()
                    .map(|key| Value::text(key.clone()))
                    .collect();
                Message::new("VALUE").with("keys", Value::Array(keys))
            }
        }
        "STAT" => Message::new("VALUE")
            .with_text("path", path.clone())
            .with("present", Value::Bool(inner.config.contains_key(&path))),
        other => Message::error(
            protocol::E_NOT_IMPLEMENTED,
            &format!("`{other}` is not served across a peering in this build"),
        ),
    };
    let _ = inner.audit.append_peering(
        "in",
        epoch,
        principal,
        capability,
        &op,
        &path,
        &Decision::Allow,
        &peering.record,
        now,
    );
    reply
}

fn decision_message(decision: &Decision) -> String {
    match decision {
        Decision::Deny(reason) | Decision::NeedsConfirm(reason) => reason.clone(),
        Decision::Allow => String::new(),
    }
}

fn dispatch(inner: &mut Inner, principal: &str, message: &Message, now: u64) -> Message {
    refresh_log(inner);
    if is_model_op(&message.op) {
        // the locked path (a federated caller): authorize, run, release — one implementation
        return match model_authorize(inner, principal, message, now) {
            Ok((job, ticket)) => {
                let node = crate::answers::node_name(Some(&inner.state_dir));
                let reply = model_execute(job, &node);
                if let Some(ticket) = ticket {
                    inner.quota.release(&ticket);
                }
                reply
            }
            Err(refusal) => refusal,
        };
    }
    match message.op.as_str() {
        "HELLO" => Message::new("HELLO")
            .with("version", Value::Uint(protocol::VERSION as u64))
            .with_text("node", inner.key.node_id())
            .with_text("network", inner.meta.network_id.clone())
            .with_text("catalog", inner.catalog.digest.clone()),
        "CAPS" => Message::new("CAPS").with("catalog", inner.catalog.to_value()),
        "ATTACH" => {
            let prefix = message.text("prefix").unwrap_or("").to_string();
            let capability = message.text("capability").unwrap_or("").to_string();
            let handle = format!(
                "attach:{}:{}",
                drisl::base32_encode(prefix.as_bytes()),
                drisl::base32_encode(capability.as_bytes())
            );
            Message::new("OK")
                .with_text("handle", handle)
                .with_text("prefix", prefix)
        }
        "GET" => {
            let path = message.text("path").unwrap_or("").to_string();
            let read = if graph_domain(message) {
                graph_get_value(inner, principal, &path, "GET", now)
            } else {
                inner.apply_get(principal, &path, "GET", now)
            };
            match read {
                Ok(value) => Message::new("VALUE")
                    .with_text("path", path.clone())
                    .with("value", Value::from_json(&value)),
                Err(NetError::Denied(reason)) => Message::error(protocol::E_GRANT_DENIED, &reason),
                Err(error) => Message::error(protocol::E_NOT_FOUND, &error.to_string()),
            }
        }
        "SET" => {
            let path = message.text("path").unwrap_or("").to_string();
            let Some(value) = message.get("value") else {
                return Message::error(protocol::E_INVALID, "SET needs a value");
            };
            match inner.apply_set(principal, &path, value.to_json(), "SET", now) {
                Ok(()) => Message::new("OK").with_text("path", path),
                Err(NetError::Denied(reason)) => Message::error(protocol::E_GRANT_DENIED, &reason),
                Err(error) => Message::error(protocol::E_INVALID, &error.to_string()),
            }
        }
        "TREE" => {
            let prefix = message.text("prefix").unwrap_or("").to_string();
            if graph_domain(message) {
                match graph_tree_keys(inner, principal, &prefix, "TREE", now) {
                    Ok(keys) => {
                        return Message::new("VALUE").with(
                            "keys",
                            Value::Array(keys.into_iter().map(Value::text).collect()),
                        );
                    }
                    Err(NetError::Denied(reason)) => {
                        return Message::error(protocol::E_GRANT_DENIED, &reason);
                    }
                    Err(error) => {
                        return Message::error(protocol::E_NOT_FOUND, &error.to_string());
                    }
                }
            }
            let decision = inner.gate(principal, "config.read", "TREE", &prefix, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            let keys: Vec<Value> = inner
                .config
                .keys()
                .filter(|key| prefix.is_empty() || key.starts_with(prefix.as_str()))
                .map(|key| Value::text(key.clone()))
                .collect();
            Message::new("VALUE").with("keys", Value::Array(keys))
        }
        "STAT" => {
            let path = message.text("path").unwrap_or("").to_string();
            let decision = inner.gate(principal, "config.read", "STAT", &path, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            Message::new("VALUE").with(
                "value",
                Value::map(vec![
                    ("path", Value::text(path.clone())),
                    ("exists", Value::Bool(inner.config.contains_key(&path))),
                ]),
            )
        }
        "ROSTER_GET" => {
            Message::new("ROSTER_GET").with("events", Value::Array(inner.log.to_values()))
        }
        "ROSTER_PUT" => {
            let Some(Value::Array(events)) = message.get("events").cloned() else {
                return Message::error(protocol::E_INVALID, "ROSTER_PUT needs events");
            };
            let mut incoming = Log::new();
            for value in &events {
                match SignedEvent::from_value(value) {
                    Ok(signed) => {
                        if let Err(error) = incoming.insert(signed) {
                            return Message::error(protocol::E_INVALID, &error.to_string());
                        }
                    }
                    Err(error) => return Message::error(protocol::E_INVALID, &error.to_string()),
                }
            }
            let _ = inner.log.merge(&incoming).unwrap_or(0);
            let epoch = inner.log.state().epoch;
            let _ = inner.audit.append(
                "in",
                epoch,
                principal,
                "network.roster",
                "ROSTER_PUT",
                "roster",
                &Decision::Allow,
                now,
            );
            let _ = state::save_log(&inner.state_dir, &inner.log);
            Message::new("ROSTER_PUT").with("events", Value::Array(inner.log.to_values()))
        }
        "JOIN" => handle_join(inner, message, now),
        "DISPATCH" | "EVAL" => {
            let script = message.text("script").unwrap_or("").to_string();
            let overlay = message
                .get("overlay")
                .map(Value::to_json)
                .unwrap_or_else(|| json!({}));
            let result = inner.run_script(principal, &script, &overlay, "DISPATCH", now);
            Message::new("DISPATCH").with_text(
                "result",
                json_text(&serde_json::to_value(&result).unwrap_or(JsonValue::Null)),
            )
        }
        "RUN_EXTERNAL" => {
            let argv = text_list(message, "argv");
            match inner.run_external(principal, &argv, "RUN_EXTERNAL", now) {
                Ok(output) => Message::new("VALUE").with("value", Value::from_json(&output)),
                Err(message) => message,
            }
        }
        "PLAN" => {
            let script = message.text("script").unwrap_or("").to_string();
            let statements = match script::parse(&script) {
                Ok(statements) => statements,
                Err(error) => return Message::error(protocol::E_INVALID, &error),
            };
            let mut staged: BTreeMap<String, JsonValue> = BTreeMap::new();
            let mut preview: Vec<Value> = Vec::new();
            for statement in statements {
                match statement {
                    Stmt::Set { path, value } => {
                        let decision = inner.gate(principal, "config.write", "PLAN", &path, now);
                        if decision != Decision::Allow {
                            return deny(protocol::E_GRANT_DENIED, &decision);
                        }
                        let value = script::parse_value(&value);
                        preview.push(Value::map(vec![
                            ("path", Value::text(path.clone())),
                            (
                                "from",
                                Value::from_json(
                                    inner.config.get(&path).unwrap_or(&JsonValue::Null),
                                ),
                            ),
                            ("to", Value::from_json(&value)),
                        ]));
                        staged.insert(path, value);
                    }
                    Stmt::Append { path, value } => {
                        let decision = inner.gate(principal, "config.write", "PLAN", &path, now);
                        if decision != Decision::Allow {
                            return deny(protocol::E_GRANT_DENIED, &decision);
                        }
                        let mut list = match inner.config.get(&path) {
                            Some(JsonValue::Array(items)) => items.clone(),
                            _ => Vec::new(),
                        };
                        list.push(JsonValue::String(value.clone()));
                        let new_value = JsonValue::Array(list);
                        preview.push(Value::map(vec![
                            ("path", Value::text(path.clone())),
                            ("to", Value::from_json(&new_value)),
                        ]));
                        staged.insert(path, new_value);
                    }
                    other => {
                        return Message::error(
                            protocol::E_INVALID,
                            &format!("PLAN stages config writes only: {other:?}"),
                        );
                    }
                }
            }
            let txn = format!("txn-{}", now);
            inner.txns.insert(txn.clone(), staged.clone());
            Message::new("VALUE").with(
                "value",
                Value::map(vec![
                    ("txn", Value::text(txn)),
                    ("preview", Value::Array(preview)),
                ]),
            )
        }
        "COMMIT" => {
            let txn = message.text("txn").unwrap_or("").to_string();
            let Some(staged) = inner.txns.remove(&txn) else {
                return Message::error(protocol::E_NOT_FOUND, &format!("no staged txn `{txn}`"));
            };
            let count = staged.len();
            for (path, value) in staged {
                if let Err(error) = inner.apply_set(principal, &path, value, "COMMIT", now) {
                    return Message::error(protocol::E_GRANT_DENIED, &error.to_string());
                }
            }
            Message::new("OK").with("applied", Value::Uint(count as u64))
        }
        "ROLLBACK" => {
            let txn = message.text("txn").unwrap_or("").to_string();
            let removed = inner.txns.remove(&txn).is_some();
            Message::new("OK").with("rolled_back", Value::Bool(removed))
        }
        "SUBSCRIBE" => {
            let prefix = message.text("prefix").unwrap_or("").to_string();
            let decision = inner.gate(principal, "config.read", "SUBSCRIBE", &prefix, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            let mut snapshot = Vec::new();
            for (key, value) in &inner.config {
                if prefix.is_empty() || key.starts_with(prefix.as_str()) {
                    snapshot.push(Value::map(vec![
                        ("key", Value::text(key.clone())),
                        ("value", Value::from_json(value)),
                    ]));
                }
            }
            Message::new("VALUE").with(
                "value",
                Value::map(vec![
                    ("epoch", Value::Uint(inner.log.state().epoch)),
                    ("snapshot", Value::Array(snapshot)),
                ]),
            )
        }
        "JOB_START" => {
            let script = message.text("script").unwrap_or("").to_string();
            let id = format!("job-{}-{}", now, inner.jobs.len() + 1);
            let result = inner.run_script(principal, &script, &json!({}), "JOB_START", now);
            let failed = result.error.is_some();
            let record = JobRecord {
                id: id.clone(),
                state: if failed {
                    "failed".to_string()
                } else {
                    "done".to_string()
                },
                result: Some(json_text(
                    &serde_json::to_value(&result).unwrap_or(JsonValue::Null),
                )),
                started: now,
            };
            let state = record.state.clone();
            inner.jobs.insert(id.clone(), record);
            Message::new("VALUE").with(
                "value",
                Value::map(vec![
                    ("job", Value::text(id)),
                    ("state", Value::text(state)),
                ]),
            )
        }
        "JOB_STATUS" => {
            let job = message.text("job").unwrap_or("").to_string();
            match inner.jobs.get(&job) {
                Some(record) => Message::new("VALUE").with(
                    "value",
                    Value::map(vec![
                        ("job", Value::text(record.id.clone())),
                        ("state", Value::text(record.state.clone())),
                        (
                            "result",
                            Value::text(record.result.clone().unwrap_or_default()),
                        ),
                    ]),
                ),
                None => Message::error(protocol::E_NO_JOB, &format!("no job `{job}`")),
            }
        }
        "JOB_CANCEL" | "CANCEL" => {
            let job = message.text("job").unwrap_or("").to_string();
            match inner.jobs.get_mut(&job) {
                Some(record) => {
                    if record.state != "done" && record.state != "failed" {
                        record.state = "cancelled".to_string();
                    }
                    let state = record.state.clone();
                    Message::new("OK").with(
                        "value",
                        Value::map(vec![
                            ("job", Value::text(job)),
                            ("state", Value::text(state)),
                        ]),
                    )
                }
                None => Message::error(protocol::E_NO_JOB, &format!("no job `{job}`")),
            }
        }
        "BLOB_GET" => {
            let id = message.text("id").unwrap_or("").to_string();
            let decision = inner.gate(principal, "blob.read", "BLOB_GET", &id, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            match inner.blob_get(&id) {
                Ok(data) => Message::new("VALUE").with(
                    "value",
                    Value::map(vec![("id", Value::text(id)), ("data", Value::Bytes(data))]),
                ),
                Err(error) => Message::error(protocol::E_NOT_FOUND, &error.to_string()),
            }
        }
        "BLOB_PUT" => {
            let id = message.text("id").unwrap_or("").to_string();
            let Some(data) = message
                .get("data")
                .and_then(Value::as_bytes)
                .map(<[u8]>::to_vec)
            else {
                return Message::error(protocol::E_INVALID, "BLOB_PUT needs data bytes");
            };
            let decision = inner.gate(principal, "blob.write", "BLOB_PUT", &id, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            match inner.blob_put(principal, &id, data) {
                Ok(assembled) => Message::new("OK").with(
                    "value",
                    Value::map(vec![
                        ("id", Value::text(id)),
                        (
                            "assembled",
                            Value::Array(
                                assembled.iter().map(|p| Value::text(p.clone())).collect(),
                            ),
                        ),
                    ]),
                ),
                Err(error) => Message::error(protocol::E_INVALID, &error.to_string()),
            }
        }
        "BUNDLE_PUT" => {
            let text = message.text("bundle").unwrap_or("").to_string();
            let bundle_value: JsonValue = match serde_json::from_str(&text) {
                Ok(value) => value,
                Err(error) => {
                    return Message::error(protocol::E_INVALID, &format!("bundle: {error}"));
                }
            };
            let id = bundle_value["id"].as_str().unwrap_or("").to_string();
            let decision = inner.gate(principal, "bundle.write", "BUNDLE_PUT", &id, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            match bundle::Bundle::from_json(&bundle_value)
                .and_then(|bundle| bundle::store(&inner.state_dir, &bundle))
            {
                Ok(dir) => Message::new("OK").with(
                    "value",
                    Value::map(vec![
                        ("id", Value::text(id)),
                        ("dir", Value::text(dir.to_string_lossy().to_string())),
                    ]),
                ),
                Err(error) => Message::error(protocol::E_INVALID, &error.to_string()),
            }
        }
        "BUNDLE_GET" => {
            let id = message.text("id").unwrap_or("").to_string();
            let decision = inner.gate(principal, "bundle.read", "BUNDLE_GET", &id, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            match bundle::load(&inner.state_dir, &id) {
                Ok(Some(bundle)) => {
                    Message::new("VALUE").with_text("bundle", json_text(&bundle.to_json()))
                }
                Ok(None) => Message::error(protocol::E_NOT_FOUND, &format!("no bundle `{id}`")),
                Err(error) => Message::error(protocol::E_INVALID, &error.to_string()),
            }
        }
        "MODEL_CAPS" | "MODEL_INFER" | "MODEL_EMBED" | "MODEL_RERANK" => Message::error(
            protocol::E_INVALID,
            "a model op reached the generic dispatch path",
        ),
        "SHARE_GET" => {
            let name = message.text("name").unwrap_or("").to_string();
            let decision = inner.gate(principal, "share.read", "SHARE_GET", &name, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            match share::load_share(&inner.state_dir, &name) {
                Ok(Some(share)) => {
                    let member = inner.log.state().is_member(principal)
                        || share.members.contains(&principal.to_string());
                    // a mirror (§37.6, D13) holds ciphertext only: it never receives the key
                    let mirror = share.mirrors.iter().any(|node| node == principal);
                    let include_key = member && share.confidential() && !mirror;
                    let manifest = share::manifest_json(&share, include_key);
                    Message::new("VALUE").with_text("manifest", json_text(&manifest))
                }
                Ok(None) => {
                    Message::error(protocol::E_NOT_FOUND, &format!("no share named `{name}`"))
                }
                Err(error) => Message::error(protocol::E_INVALID, &error.to_string()),
            }
        }
        "SHARE_PUT" => {
            let text = message.text("manifest").unwrap_or("").to_string();
            let manifest: JsonValue = match serde_json::from_str(&text) {
                Ok(value) => value,
                Err(error) => {
                    return Message::error(protocol::E_INVALID, &format!("manifest: {error}"));
                }
            };
            let name = manifest["name"].as_str().unwrap_or("").to_string();
            let decision = inner.gate(principal, "share.write", "SHARE_PUT", &name, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            // the mirror role is read-only (D13): a node listed as a mirror of the share
            // originates no write into it, whatever its grants say
            if let Ok(Some(existing)) = share::load_share(&inner.state_dir, &name)
                && existing.mirrors.iter().any(|node| node == principal)
            {
                let reason = format!(
                    "`{principal}` is a mirror of `{name}`: a mirror is read-only and originates no write"
                );
                inner.audit_decision(
                    "in",
                    principal,
                    "share.write",
                    "SHARE_PUT",
                    &name,
                    &Decision::Deny(reason.clone()),
                    now,
                );
                return Message::error(protocol::E_GRANT_DENIED, &reason);
            }
            match inner.apply_manifest(principal, &name, &manifest) {
                Ok(reply) => Message::new("VALUE").with("value", Value::from_json(&reply)),
                Err(NetError::NotFound(message)) => Message::error(protocol::E_NOT_FOUND, &message),
                Err(error) => Message::error(protocol::E_INVALID, &error.to_string()),
            }
        }
        "SRV_LIST" => {
            // the srv registry (ORD-204 / T208): the node capability context, `srv.read`
            let decision = inner.gate(principal, srv::SRV_READ, "SRV_LIST", "", now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            Message::new("VALUE").with(
                "entries",
                Value::Array(srv::entries().iter().map(srv::entry_value).collect()),
            )
        }
        "SRV_DESCRIBE" => {
            let name = message.text("name").unwrap_or("").to_string();
            let decision = inner.gate(principal, srv::SRV_READ, "SRV_DESCRIBE", &name, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            match srv::find(&name) {
                Some(entry) => Message::new("VALUE")
                    .with_text("name", entry.name)
                    .with("entry", srv::entry_value(entry)),
                None => Message::error(
                    protocol::E_NOT_FOUND,
                    &format!(
                        "no srv entry `{name}` (entries: {})",
                        srv::names().join(", ")
                    ),
                ),
            }
        }
        "ANSWER_SHARE" => {
            // the answers share (ORD-206 / T210): the node's pinned answer set as a snapshot
            let decision = inner.gate(principal, protocol::ANSWER_READ, "ANSWER_SHARE", "", now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            match crate::answers::share_snapshot() {
                Ok(snapshot) => Message::new("VALUE")
                    .with_text("snapshot", json_text(&snapshot))
                    .with("count", Value::from_json(&snapshot["count"])),
                Err(error) => Message::error(protocol::E_UNAVAILABLE, &error),
            }
        }
        "SESSION_OPEN" => {
            // a cpu session (ORD-207 / T211): a leased PTY job on this node
            inner.sweep_sessions(now);
            let mut argv = text_list(message, "argv");
            if argv.is_empty() {
                argv = vec![std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string())];
            }
            let requested = message.text("cwd").unwrap_or("").to_string();
            let cwd = match inner.session_cwd(principal, &requested, now) {
                Ok(cwd) => cwd,
                Err(refusal) => return refusal,
            };
            let lease = message
                .get("lease")
                .and_then(Value::as_i64)
                .map(|value| value.max(1) as u64)
                .unwrap_or(crate::session::DEFAULT_LEASE_SECS)
                .min(crate::session::MAX_LEASE_SECS);
            let env = session_env(message.text("env").unwrap_or(""));
            let rows = message
                .get("rows")
                .and_then(Value::as_i64)
                .unwrap_or(crate::session::DEFAULT_ROWS as i64)
                .clamp(1, 1000) as u16;
            let cols = message
                .get("cols")
                .and_then(Value::as_i64)
                .unwrap_or(crate::session::DEFAULT_COLS as i64)
                .clamp(1, 1000) as u16;
            inner.session_seq += 1;
            let id = codex_jobs::session::session_id(inner.session_seq, now);
            let node = inner.meta.node_id.clone();
            match crate::session::Session::open(
                &id, &node, principal, &argv, &cwd, &env, lease, rows, cols, now,
            ) {
                Ok(session) => {
                    let _ =
                        codex_jobs::session::save(&codex_jobs::action_root(), &session.summary());
                    let reply = json!({
                        "session": id,
                        "job": id,
                        "node": node,
                        "state": "running",
                        "argv": argv,
                        "cwd": cwd,
                        "lease_secs": lease,
                        "expires": now.saturating_add(lease),
                    });
                    inner.sessions.insert(id, session);
                    Message::new("VALUE").with("value", Value::from_json(&reply))
                }
                Err(error) => Message::error(protocol::E_EXEC, &error),
            }
        }
        "SESSION_POLL" => {
            inner.sweep_sessions(now);
            let id = message.text("session").unwrap_or("").to_string();
            let Some(session) = inner.sessions.get_mut(&id) else {
                return Message::error(protocol::E_NOT_FOUND, &format!("no session `{id}`"));
            };
            let all = matches!(message.get("all"), Some(Value::Bool(true)));
            let reply = session.poll(all);
            Message::new("VALUE").with("value", Value::from_json(&reply))
        }
        "SESSION_INPUT" => {
            inner.sweep_sessions(now);
            let id = message.text("session").unwrap_or("").to_string();
            let data = message.text("data").unwrap_or("").to_string();
            let Some(session) = inner.sessions.get_mut(&id) else {
                return Message::error(protocol::E_NOT_FOUND, &format!("no session `{id}`"));
            };
            if session.state != "running" {
                // the process already ended: the input is dropped, not an error (an E_INVALID
                // reply would close the caller's connection)
                let reply = json!({"session": id, "written": 0, "state": session.state});
                return Message::new("VALUE").with("value", Value::from_json(&reply));
            }
            match session.input(&data) {
                Ok(written) => Message::new("VALUE").with(
                    "value",
                    Value::from_json(&json!({"session": id, "written": written})),
                ),
                Err(error) => Message::error(protocol::E_EXEC, &error),
            }
        }
        "SESSION_CLOSE" => {
            inner.sweep_sessions(now);
            let id = message.text("session").unwrap_or("").to_string();
            let Some(session) = inner.sessions.get_mut(&id) else {
                return Message::error(protocol::E_NOT_FOUND, &format!("no session `{id}`"));
            };
            let summary = session.close();
            let _ = codex_jobs::session::save(&codex_jobs::action_root(), &summary);
            let reply = json!({
                "session": id,
                "state": summary.state,
                "exit": summary.exit,
                "expired": summary.expired,
                "transcript": summary.transcript,
            });
            Message::new("VALUE").with("value", Value::from_json(&reply))
        }
        "SESSION_LIST" => {
            inner.sweep_sessions(now);
            let sessions: Vec<serde_json::Value> =
                inner.sessions.values().map(|s| s.list_json()).collect();
            Message::new("VALUE").with(
                "value",
                Value::from_json(&json!({"count": sessions.len(), "sessions": sessions})),
            )
        }
        "DELEGATE" => {
            // capability handoff (ORD-208 / T212): A hands a scoped handle of a srv entry to C
            let srv_name = message.text("srv").unwrap_or("").to_string();
            let to = message.text("to").unwrap_or("").to_string();
            let capability = message.text("capability").unwrap_or("").to_string();
            let roots = text_list(message, "roots");
            let ttl = message
                .get("ttl")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .max(0) as u64;
            let path = format!("srv/{srv_name}->{to}");
            match grants::delegate(
                &inner.state_dir,
                &srv_name,
                principal,
                &to,
                &capability,
                &roots,
                ttl,
                now,
            ) {
                Ok(delegation) => {
                    let decision = Decision::Allow;
                    inner.audit_decision_chain(
                        "in",
                        principal,
                        protocol::SRV_SHARE,
                        "DELEGATE",
                        &path,
                        &decision,
                        &delegation.chain,
                        now,
                    );
                    let reply = grants::delegation_json(&delegation, now);
                    Message::new("VALUE").with("value", Value::from_json(&reply))
                }
                Err(refusal) => {
                    let decision = Decision::Deny(refusal.message().to_string());
                    inner.audit_decision(
                        "in",
                        principal,
                        protocol::SRV_SHARE,
                        "DELEGATE",
                        &path,
                        &decision,
                        now,
                    );
                    Message::error(refusal.code(), refusal.message())
                }
            }
        }
        "REVOKE" => {
            let id = message.text("id").unwrap_or("").to_string();
            match grants::revoke(&inner.state_dir, &id, principal, now) {
                Ok(revoked) => {
                    let decision = Decision::Allow;
                    inner.audit_decision(
                        "in",
                        principal,
                        protocol::SRV_SHARE,
                        "REVOKE",
                        &id,
                        &decision,
                        now,
                    );
                    let items: Vec<JsonValue> = revoked
                        .iter()
                        .map(|delegation| grants::delegation_json(delegation, now))
                        .collect();
                    let reply = json!({"revoked": items.len(), "delegations": items});
                    Message::new("VALUE").with("value", Value::from_json(&reply))
                }
                Err(refusal) => {
                    let decision = Decision::Deny(refusal.message().to_string());
                    inner.audit_decision(
                        "in",
                        principal,
                        protocol::SRV_SHARE,
                        "REVOKE",
                        &id,
                        &decision,
                        now,
                    );
                    Message::error(refusal.code(), refusal.message())
                }
            }
        }
        "DELEGATIONS" => {
            let decision = inner.gate(principal, srv::SRV_READ, "DELEGATIONS", "", now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            let store = grants::load_delegations(&inner.state_dir).unwrap_or_default();
            let items: Vec<JsonValue> = store
                .delegations
                .iter()
                .map(|delegation| grants::delegation_json(delegation, now))
                .collect();
            let reply = json!({"count": items.len(), "delegations": items});
            Message::new("VALUE").with("value", Value::from_json(&reply))
        }
        other => Message::error(
            protocol::E_NOT_IMPLEMENTED,
            &format!("unknown op `{other}`"),
        ),
    }
}

/// The env lines of a session: `K=V` per line.
fn session_env(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim().to_string(), value.to_string()))
        .filter(|(key, _)| !key.is_empty())
        .collect()
}

impl Inner {
    /// Resolve the working directory of a session inside the grant's scope: the requested dir
    /// (default: the first root of the `cpu.run` grant, else the node's home), evaluated against
    /// the grant with the dir as the path — outside the granted roots is refused.
    fn session_cwd(
        &mut self,
        principal: &str,
        requested: &str,
        now: u64,
    ) -> std::result::Result<String, Message> {
        let grants = grants::load_peer_grants(&self.state_dir, principal).unwrap_or_default();
        let default_root = grants
            .grants
            .iter()
            .filter(|grant| grants::capability_matches(&grant.capability, protocol::CPU_RUN))
            .flat_map(|grant| grant.roots.iter().cloned())
            .next();
        let cwd = if requested.is_empty() {
            default_root
                .unwrap_or_else(|| std::env::var("HOME").unwrap_or_else(|_| "/".to_string()))
        } else {
            requested.to_string()
        };
        if !self.log.state().is_member(principal) {
            let decision = Decision::Deny(format!("`{principal}` is not a member of this network"));
            self.audit_decision(
                "in",
                principal,
                protocol::CPU_RUN,
                "SESSION_OPEN",
                &cwd,
                &decision,
                now,
            );
            return Err(deny(protocol::E_GRANT_DENIED, &decision));
        }
        let (decision, chain) =
            grants::evaluate_with_chain(&grants, protocol::CPU_RUN, &cwd, "agent", now);
        self.audit_decision_chain(
            "in",
            principal,
            protocol::CPU_RUN,
            "SESSION_OPEN",
            &cwd,
            &decision,
            &chain,
            now,
        );
        if decision != Decision::Allow {
            return Err(deny(protocol::E_GRANT_DENIED, &decision));
        }
        Ok(cwd)
    }

    /// End the sessions whose lease ran out and write their ledger records.
    fn sweep_sessions(&mut self, now: u64) {
        let mut expired: Vec<codex_jobs::session::SessionSummary> = Vec::new();
        for session in self.sessions.values_mut() {
            if session.check_lease(now) {
                expired.push(session.summary());
            }
        }
        for summary in expired {
            let _ = codex_jobs::session::save(&codex_jobs::action_root(), &summary);
        }
    }
}

fn handle_join(inner: &mut Inner, message: &Message, now: u64) -> Message {
    refresh_log(inner);
    let code = message.text("code").unwrap_or("").to_string();
    let node = message.text("node").unwrap_or("").to_string();
    let signature = message
        .get("signature")
        .and_then(Value::as_bytes)
        .unwrap_or(&[])
        .to_vec();
    let invites = state::load_invites(&inner.state_dir).unwrap_or_default();
    let Some(signed_invite) = by_code(&invites, &code).cloned() else {
        return Message::error(protocol::E_NOT_FOUND, "no pending invite matches that code");
    };
    if let Err(error) = signed_invite.verify() {
        return Message::error(protocol::E_INVALID, &error.to_string());
    }
    if signed_invite.invite.network != inner.meta.network_id {
        return Message::error(protocol::E_INVALID, "the invite is for another network");
    }
    if !signed_invite.invite.is_live(now) {
        return Message::error(protocol::E_NOT_FOUND, "the invite has expired");
    }
    let state = inner.log.state();
    if !state.is_member(&signed_invite.invite.inviter)
        || !state.may_invite(&signed_invite.invite.inviter)
    {
        return Message::error(
            protocol::E_GRANT_DENIED,
            "the inviter is not a member allowed to invite under the roster policy",
        );
    }
    if let Err(error) = verify_signature(&node, code.as_bytes(), &signature) {
        return Message::error(protocol::E_INVALID, &format!("join signature: {error}"));
    }
    if state.is_member(&node) {
        return Message::new("JOINED")
            .with("events", Value::Array(inner.log.to_values()))
            .with("epoch", Value::Uint(state.epoch));
    }
    if state.removed.contains_key(&node) {
        return Message::error(
            protocol::E_GRANT_DENIED,
            "reauth required: a removed node must re-join with a fresh key",
        );
    }
    let epoch = inner.log.next_epoch();
    let seq = inner.log.next_seq(&inner.key.node_id());
    let event = Event {
        network: inner.meta.network_id.clone(),
        epoch,
        author: inner.key.node_id(),
        seq,
        op: Op::Add {
            node: node.clone(),
            invite: signed_invite.invite.id.clone(),
            roles: signed_invite.invite.roles.clone(),
        },
    };
    let signed_event = match SignedEvent::sign(&inner.key, event) {
        Ok(signed) => signed,
        Err(error) => return Message::error(protocol::E_INVALID, &error.to_string()),
    };
    if let Err(error) = inner.log.insert(signed_event.clone()) {
        return Message::error(protocol::E_INVALID, &error.to_string());
    }
    let remaining: Vec<_> = invites
        .into_iter()
        .filter(|invite| invite.invite.id != signed_invite.invite.id)
        .collect();
    let _ = state::save_invites(&inner.state_dir, &remaining);
    let _ = state::save_log(&inner.state_dir, &inner.log);
    let _ = inner.audit.append(
        "in",
        epoch,
        &node,
        "network.join",
        "JOIN",
        &code,
        &Decision::Allow,
        now,
    );
    Message::new("JOINED")
        .with("event", signed_event.to_value())
        .with("events", Value::Array(inner.log.to_values()))
        .with("epoch", Value::Uint(epoch))
}
