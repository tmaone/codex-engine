//! `codex answers …` (ORD-206 / T210) — the answer store: `get`, `pin`, `unpin`, `list`,
//! `prune`, `share`, `judge`. The engine verb behind the CLI; the store is
//! `codex_models::answers` (the cache tier, the pinned ledger and the share snapshot) and the
//! capability judgment is `codex_netnode::answers::judge`.

use codex_client::cli::AnswersCommand;
use codex_models::answers::{AnswerEntry, AnswerStore, Reuse};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Value, json};

/// `codex answers …` (the args after the verb, already parsed).
pub(crate) fn run(command: AnswersCommand) -> Result<String, CodexError> {
    match command {
        AnswersCommand::Get { key, reuse, json } => get(&key, &reuse, json),
        AnswersCommand::Pin { key, json } => pin(&key, json),
        AnswersCommand::Unpin { key, json } => unpin(&key, json),
        AnswersCommand::List { json } => list(json),
        AnswersCommand::Prune { json } => prune(json),
        AnswersCommand::Share { from, import, json } => {
            share(from.as_deref(), import.as_deref(), json)
        }
        AnswersCommand::Judge {
            binary,
            config,
            json,
        } => judge(&binary, &config, json),
    }
}

fn not_found(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::NotFound, message))
}

fn invalid(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn store() -> AnswerStore {
    AnswerStore::default_store()
}

fn entry_json(entry: &AnswerEntry) -> Value {
    serde_json::to_value(entry).unwrap_or(Value::Null)
}

fn render_entry(entry: &AnswerEntry, json: bool) -> String {
    if json {
        return format!(
            "{}\n",
            serde_json::to_string(&entry_json(entry)).unwrap_or_default()
        );
    }
    format!(
        "{} — {}\nhits: {}\ndeterminism: {}\nconfidence: {}\nprovenance: node={} capability={} runtime={} model_hash={} clock={}\nanswer: {}\n",
        entry.key,
        entry.state,
        entry.hits,
        entry.determinism,
        entry.confidence,
        entry.provenance.node,
        entry.provenance.capability_class,
        entry.provenance.runtime,
        entry.provenance.model_hash,
        entry.provenance.clock,
        serde_json::to_string(&entry.answer).unwrap_or_default()
    )
}

fn get(key: &str, reuse: &str, json: bool) -> Result<String, CodexError> {
    let policy = Reuse::parse(reuse).map_err(|error| invalid(error.to_string()))?;
    // a get is a use: it counts toward the LFU promotion
    match store().use_text(key, policy) {
        Some(entry) => Ok(render_entry(&entry, json)),
        None => Err(not_found(format!(
            "E_NOT_FOUND: no answer for `{key}` under the `{}` policy",
            policy.as_str()
        ))),
    }
}

fn pin(key: &str, json: bool) -> Result<String, CodexError> {
    let entry = store().pin(key).map_err(map_error)?;
    if json {
        return Ok(format!(
            "{}\n",
            serde_json::to_string(&entry_json(&entry)).unwrap_or_default()
        ));
    }
    Ok(format!("pinned {} (hits: {})\n", entry.key, entry.hits))
}

fn unpin(key: &str, json: bool) -> Result<String, CodexError> {
    let entry = store().unpin(key).map_err(map_error)?;
    if json {
        return Ok(format!(
            "{}\n",
            serde_json::to_string(&entry_json(&entry)).unwrap_or_default()
        ));
    }
    Ok(format!("unpinned {} (state: {})\n", entry.key, entry.state))
}

fn map_error(error: codex_models::answers::AnswerError) -> CodexError {
    match error {
        codex_models::answers::AnswerError::NotFound(message) => {
            not_found(format!("E_NOT_FOUND: no answer `{message}`"))
        }
        codex_models::answers::AnswerError::Invalid(message) => {
            invalid(format!("E_VALIDATION: {message}"))
        }
        codex_models::answers::AnswerError::Io(message) => {
            invalid(format!("E_VALIDATION: answers store: {message}"))
        }
    }
}

fn list(json: bool) -> Result<String, CodexError> {
    let store = store();
    let entries = store.list();
    let pinned = entries.iter().filter(|entry| entry.pinned()).count();
    if json {
        let value = json!({
            "root": store.root().to_string_lossy(),
            "count": entries.len(),
            "pinned": pinned,
            "entries": entries.iter().map(entry_json).collect::<Vec<_>>(),
        });
        return Ok(format!(
            "{}\n",
            serde_json::to_string(&value).unwrap_or_default()
        ));
    }
    if entries.is_empty() {
        return Ok(format!(
            "the answer store is empty ({})\n",
            store.root().display()
        ));
    }
    let mut out = format!("ROOT: {}\n", store.root().display());
    out.push_str("KEY                                                  STATE     HITS  DETERMINISM     NODE\n");
    for entry in &entries {
        out.push_str(&format!(
            "{:<52}  {:<8}  {:>4}  {:<14}  {}\n",
            entry.key, entry.state, entry.hits, entry.determinism, entry.provenance.node
        ));
    }
    out.push_str(&format!("{} entries, {} pinned\n", entries.len(), pinned));
    Ok(out)
}

fn prune(json: bool) -> Result<String, CodexError> {
    let pruned = store().prune().map_err(map_error)?;
    if json {
        return Ok(format!("{{\"pruned\":{pruned}}}\n"));
    }
    Ok(format!(
        "pruned {pruned} entries (the pinned ledger is kept)\n"
    ))
}

fn share(from: Option<&str>, import: Option<&str>, json: bool) -> Result<String, CodexError> {
    let store = store();
    if let Some(alias) = from {
        // a mounted peer's pinned set over the netnode: `ANSWER_SHARE`
        let backend = codex_netnode::RemoteBackend::from_env();
        let Some(mut client) = backend.peer_client(alias) else {
            return Err(not_found(format!(
                "E_NOT_FOUND: no mounted peer `{alias}` to fetch the answers share from"
            )));
        };
        match client
            .answer_share()
            .map_err(|error| invalid(error.to_string()))?
        {
            codex_netnode::client::Reply::Value(message) => {
                let text = message.text("snapshot").unwrap_or("").to_string();
                let snapshot: Value = serde_json::from_str(&text)
                    .map_err(|error| invalid(format!("E_VALIDATION: snapshot: {error}")))?;
                let imported = store.share_import(&snapshot).map_err(map_error)?;
                return Ok(render_share(imported, &snapshot, "imported", json));
            }
            codex_netnode::client::Reply::Error { code, message } => {
                return Err(invalid(format!("E_VALIDATION: {code}: {message}")));
            }
        }
    }
    if let Some(path) = import {
        let text = std::fs::read_to_string(path).map_err(|error| {
            not_found(format!(
                "E_NOT_FOUND: cannot read the snapshot `{path}`: {error}"
            ))
        })?;
        let snapshot: Value = serde_json::from_str(&text)
            .map_err(|error| invalid(format!("E_VALIDATION: snapshot: {error}")))?;
        let imported = store.share_import(&snapshot).map_err(map_error)?;
        return Ok(render_share(imported, &snapshot, "imported", json));
    }
    let snapshot = store.share_publish().map_err(map_error)?;
    Ok(render_share(
        snapshot["count"].as_u64().unwrap_or(0) as usize,
        &snapshot,
        "published",
        json,
    ))
}

fn render_share(count: usize, snapshot: &Value, verb: &str, json: bool) -> String {
    if json {
        let value = json!({
            "action": verb,
            "count": count,
            "digest": snapshot["digest"],
            "path": store().share_file().to_string_lossy(),
        });
        return format!("{}\n", serde_json::to_string(&value).unwrap_or_default());
    }
    format!(
        "answers share {verb}: {count} pinned answers, digest {}\n",
        snapshot["digest"].as_str().unwrap_or("-")
    )
}

fn judge(binary: &str, config_path: &str, json: bool) -> Result<String, CodexError> {
    let text = std::fs::read_to_string(config_path).map_err(|error| {
        not_found(format!(
            "E_NOT_FOUND: cannot read the config `{config_path}`: {error}"
        ))
    })?;
    let config: Value = serde_json::from_str(&text)
        .map_err(|error| invalid(format!("E_VALIDATION: config: {error}")))?;
    let state = codex_jobs::state_root();
    let node = codex_netnode::answers::node_name(Some(&state));
    let answered = codex_netnode::answers::judge(&node, binary, &config)
        .map_err(|error| invalid(format!("E_VALIDATION: {error}")))?;
    if json {
        let value = json!({
            "answer": answered.answer,
            "key": answered.key,
            "reused": answered.reused,
            "state": answered.state,
            "hits": answered.hits,
        });
        return Ok(format!(
            "{}\n",
            serde_json::to_string(&value).unwrap_or_default()
        ));
    }
    let satisfied = answered
        .answer
        .get("satisfied")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Ok(format!(
        "{} {} {} — {}\nkey: {}\nreused: {}\n",
        binary,
        if satisfied {
            "satisfies"
        } else {
            "does not satisfy"
        },
        config_path,
        serde_json::to_string(&answered.answer["reasons"]).unwrap_or_default(),
        answered.key,
        answered.reused
    ))
}
