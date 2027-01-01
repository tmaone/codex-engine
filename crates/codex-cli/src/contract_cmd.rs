//! `codex contract` handlers (§16; M8.5; ORD-151): run, check, dry-run an envelope; show the
//! queue and leases.

use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use codex_contract::{
    Admission, Arbiter, ContractState, Envelope, Executor, LeaseKey, Mode, Node, Submission,
    plan_hash,
};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Value as JsonValue, json};

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn arbiter_path() -> PathBuf {
    codex_proto::home::config_root(&codex_proto::home::env_lookup)
        .map(|resolved| resolved.dir)
        .unwrap_or_else(|| std::path::PathBuf::from(".codex"))
        .join("contract-queue.json")
}

fn load_arbiter() -> Arbiter {
    std::fs::read_to_string(arbiter_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_arbiter(arbiter: &Arbiter) -> Result<(), CodexError> {
    let path = arbiter_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| validation(format!("cannot create {}: {error}", parent.display())))?;
    }
    let text = serde_json::to_string_pretty(arbiter)
        .map_err(|error| validation(format!("cannot serialize arbiter: {error}")))?;
    std::fs::write(&path, text)
        .map_err(|error| validation(format!("cannot write {}: {error}", path.display())))
}

/// Parse a lease key: `prefix:<p>`, `package:<name>`, `container:<id>`, `defaults:<domain>`,
/// `cell:<path>`, `path:<p>` or a bare absolute path (lowered via `LeaseKey::for_path`).
pub(crate) fn parse_lease_key(text: &str) -> Result<LeaseKey, CodexError> {
    if let Some(rest) = text.strip_prefix("prefix:") {
        return Ok(LeaseKey::Prefix(rest.to_string()));
    }
    if let Some(rest) = text.strip_prefix("package:") {
        return Ok(LeaseKey::Package(rest.to_string()));
    }
    if let Some(rest) = text.strip_prefix("container:") {
        return Ok(LeaseKey::Container(rest.to_string()));
    }
    if let Some(rest) = text.strip_prefix("defaults:") {
        return Ok(LeaseKey::Defaults(rest.to_string()));
    }
    if let Some(rest) = text.strip_prefix("cell:") {
        return Ok(LeaseKey::Cell(rest.to_string()));
    }
    if let Some(rest) = text.strip_prefix("path:") {
        return LeaseKey::for_path(Path::new(rest)).map_err(validation);
    }
    if text.starts_with('/') {
        return LeaseKey::for_path(Path::new(text)).map_err(validation);
    }
    Err(validation(format!(
        "unknown lease key `{text}` (use prefix:, package:, container:, defaults:, cell:, path: or an absolute path)"
    )))
}

fn read_envelope_text(file: &str) -> Result<String, CodexError> {
    if file == "-" {
        let mut buffer = String::new();
        std::io::stdin()
            .read_to_string(&mut buffer)
            .map_err(|error| validation(format!("cannot read stdin: {error}")))?;
        Ok(buffer)
    } else {
        std::fs::read_to_string(file)
            .map_err(|error| validation(format!("cannot read `{file}`: {error}")))
    }
}

fn state_from_json(raw: &JsonValue, nodes: &[Node], epoch: u64) -> ContractState {
    match raw.get("state").and_then(|value| value.as_str()) {
        Some("skeleton") => ContractState::Skeleton,
        Some("resolved") => ContractState::Resolved,
        _ => ContractState::Anchored {
            plan_hash: plan_hash(nodes),
            graph_epoch: epoch,
        },
    }
}

/// Run the `codex contract` subcommand.
pub(crate) fn run_contract(cmd: crate::cli::ContractCommand) -> Result<String, CodexError> {
    use crate::cli::ContractCommand;
    match cmd {
        ContractCommand::Status { json } => contract_status(json),
        ContractCommand::Run {
            file,
            json,
            leases,
            ttl,
            hold,
        } => contract_run(&file, json, &leases, ttl, hold, None),
        ContractCommand::Check { file, json } => {
            contract_run(&file, json, &[], 300, true, Some(Mode::Check))
        }
        ContractCommand::DryRun { file, json } => {
            contract_run(&file, json, &[], 300, true, Some(Mode::DryRun))
        }
    }
}

fn contract_run(
    file: &str,
    json: bool,
    leases: &[String],
    ttl: u64,
    hold: bool,
    mode_override: Option<Mode>,
) -> Result<String, CodexError> {
    let text = read_envelope_text(file)?;
    let raw: JsonValue = serde_json::from_str(&text)
        .map_err(|error| validation(format!("envelope JSON: {error}")))?;
    let mut envelope =
        Envelope::from_json(&text).map_err(|error| validation(format!("envelope: {error}")))?;
    if let Some(mode) = mode_override {
        envelope.mode = mode;
    }
    let contract_id = envelope.ensure_id();
    let graph = codex_client::host_graph::host_graph();
    let epoch = graph.epoch().get();
    let state = state_from_json(&raw, &envelope.nodes, epoch);

    // Arbitration: when lease keys are given, acquire them before running.
    let keys: Vec<LeaseKey> = leases
        .iter()
        .map(|text| parse_lease_key(text))
        .collect::<Result<Vec<_>, _>>()?;
    let mut granted_lease: Option<codex_contract::Lease> = None;
    if !keys.is_empty() {
        let now = now_epoch();
        let mut arbiter = load_arbiter();
        let label = envelope
            .annotations
            .get("label")
            .cloned()
            .unwrap_or_else(|| contract_id.clone());
        let submission = Submission {
            contract_id: contract_id.clone(),
            label: label.clone(),
            from: envelope.from.clone(),
            session: envelope.session.clone(),
            priority: envelope.priority,
            idem_key: envelope.idem_key.clone(),
            keys: keys.clone(),
            ttl_secs: ttl,
            submitted_at: now,
            graph_epoch: Some(epoch),
        };
        match arbiter.submit(submission, now) {
            Admission::Running { lease } => {
                save_arbiter(&arbiter)?;
                granted_lease = Some(lease);
            }
            Admission::Queued(view) => {
                save_arbiter(&arbiter)?;
                return Ok(render_admission_queued(&view, json));
            }
            Admission::Duplicate { existing } => {
                return Ok(render_duplicate(&existing, &contract_id, json));
            }
            Admission::Rejected { reason } => {
                return Err(validation(reason));
            }
        }
    }

    let executor = Executor::new(&graph);
    let chain = executor.execute(&envelope, &state);

    if let Some(lease) = &granted_lease {
        if !hold {
            // Release the persisted lease: the contract finished its run.
            let mut arbiter = load_arbiter();
            arbiter.finish(&contract_id);
            save_arbiter(&arbiter)?;
        }
        let _ = now_epoch();
        let _ = lease;
    }

    let mut out = serde_json::to_value(&chain)
        .map_err(|error| validation(format!("cannot serialize chain: {error}")))?;
    if let Some(lease) = &granted_lease {
        out["lease"] = json!({
            "token": lease.token,
            "keys": lease.keys.iter().map(LeaseKey::label).collect::<Vec<_>>(),
            "ttl_secs": lease.ttl_secs,
            "expires_at": lease.expires_at,
            "held": hold,
        });
    }
    if json {
        Ok(serde_json::to_string_pretty(&out)
            .map_err(|error| validation(format!("cannot serialize result: {error}")))?)
    } else {
        Ok(render_chain_text(&chain, &out))
    }
}

fn render_admission_queued(view: &codex_contract::QueueView, json: bool) -> String {
    let value = json!({
        "admission": "queued",
        "contract_id": view.contract_id,
        "blocked_by": view.blocked_by,
        "blocking_key": view.blocking_key,
        "holder": view.holder,
        "holder_label": view.holder_label,
        "lease_remaining": view.lease_remaining,
        "queue_position": view.queue_position,
    });
    if json {
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string())
    } else {
        format!(
            "queued: blocked by {} (holder: {}, lease remaining {}s, queue position {})\n",
            view.blocked_by, view.holder_label, view.lease_remaining, view.queue_position
        )
    }
}

fn render_duplicate(existing: &str, contract_id: &str, json: bool) -> String {
    if json {
        json!({"admission": "duplicate", "existing": existing, "contract_id": contract_id})
            .to_string()
    } else {
        format!("duplicate: idempotency key already held by {existing}\n")
    }
}

fn render_chain_text(chain: &codex_contract::ResultChain, out: &JsonValue) -> String {
    let mut text = String::new();
    text.push_str(&format!(
        "contract {} state={} nodes={} ok={} failed={} elapsed_ms={}\n",
        chain.contract_id,
        chain.state.name(),
        chain.summary.total,
        chain.summary.ok,
        chain.summary.failed,
        chain.summary.elapsed_ms
    ));
    for node in &chain.nodes {
        text.push_str(&format!(
            "  {} {} {}\n",
            node.id,
            node.kind,
            node.state.name()
        ));
        if let Some(error) = &node.error {
            text.push_str(&format!("    error {}: {}\n", error.kind, error.message));
        }
    }
    for postcondition in &chain.postconditions {
        text.push_str(&format!(
            "  postcondition {} ok={}\n",
            postcondition.check, postcondition.ok
        ));
    }
    if let Some(lease) = out.get("lease") {
        text.push_str(&format!("  lease {}\n", lease));
    }
    text
}

fn contract_status(json: bool) -> Result<String, CodexError> {
    let now = now_epoch();
    let arbiter = load_arbiter();
    let views = arbiter.status(now);
    let leases = arbiter.live_leases(now);
    if json {
        let value = json!({
            "now": now,
            "queue": views,
            "leases": leases,
        });
        Ok(serde_json::to_string_pretty(&value)
            .map_err(|error| validation(format!("cannot serialize status: {error}")))?)
    } else {
        let mut text = String::new();
        if views.is_empty() {
            text.push_str("queue: empty\n");
        } else {
            for view in &views {
                text.push_str(&format!(
                    "queued {} blocked by {} (holder {}, lease remaining {}s, position {})\n",
                    view.contract_id,
                    view.blocked_by,
                    view.holder_label,
                    view.lease_remaining,
                    view.queue_position
                ));
            }
        }
        if leases.is_empty() {
            text.push_str("leases: none\n");
        } else {
            for lease in &leases {
                text.push_str(&format!(
                    "lease token={} holder={} keys={} remaining={}s\n",
                    lease.token,
                    lease.label,
                    lease
                        .keys
                        .iter()
                        .map(LeaseKey::label)
                        .collect::<Vec<_>>()
                        .join(","),
                    lease.remaining(now)
                ));
            }
        }
        Ok(text)
    }
}
