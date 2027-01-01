//! `codex jobs …` (ORD-205 / T209) — the job digest, the action cache and placement
//! (2-R102 §3.4). The engine verb behind `codex jobs submit|status|result|cancel|cache …`:
//!
//! * `submit <script>` — the bundle is the script text; `D = H(canonical work)` over the bundle
//!   id, the args, the input blobs, the toolchain pins and the `deterministic` flag; a cached
//!   result of `D` is returned under the reuse policy (`exact | class | any`, default `class`);
//!   otherwise the placement picks the node (the local node, then the roster's peers by alias)
//!   whose capabilities satisfy the needs, the work runs locally, and the result lands in the
//!   ledger (`jobs.<id>.result`) and — when deterministic — in the action cache.
//! * `status` / `result` / `cancel` read the ledger record; `cache list|clear` the cache.

use std::collections::BTreeMap;
use std::path::Path;

use codex_client::cli::{JobsCacheCommand, JobsCommand};
use codex_jobs::action::{
    self, ActionCache, JobRecord, Ledger, NodeCaps, Provenance, Reuse, WorkSpec,
};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

/// `codex jobs …` (the args after the verb, already parsed).
pub(crate) fn run(command: JobsCommand) -> Result<String, CodexError> {
    match command {
        JobsCommand::Submit {
            script,
            args,
            inputs,
            toolchain,
            needs,
            deterministic,
            reuse,
            no_cache,
            json,
        } => submit(
            &SubmitArgs {
                script,
                args,
                inputs,
                toolchain,
                needs,
                deterministic,
                reuse,
                no_cache,
            },
            json,
        ),
        JobsCommand::Status { id, json } => status(&id, json),
        JobsCommand::Result { id, json } => result(&id, json),
        JobsCommand::Cancel { id, json } => cancel(&id, json),
        JobsCommand::Cache { command } => cache(command),
    }
}

struct SubmitArgs {
    script: String,
    args: Vec<String>,
    inputs: Vec<String>,
    toolchain: Vec<String>,
    needs: Vec<String>,
    deterministic: bool,
    reuse: String,
    no_cache: bool,
}

fn coded(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn not_found(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::NotFound, message))
}

fn submit(args: &SubmitArgs, json: bool) -> Result<String, CodexError> {
    let root = codex_jobs::action_root();
    let ledger = Ledger::new(&root);
    let cache = ActionCache::new(&root);

    // 1. the work: the bundle is the script text; the args, inputs and pins the caller's
    let source = std::fs::read_to_string(&args.script).map_err(|error| {
        not_found(format!(
            "E_NOT_FOUND: cannot read the bundle `{}`: {error}",
            args.script
        ))
    })?;
    let bundle = action::bundle_id(&source);
    let mut pins: BTreeMap<String, String> = BTreeMap::new();
    for pin in &args.toolchain {
        let (key, value) = pin.split_once('=').ok_or_else(|| {
            coded(format!(
                "E_VALIDATION: `--toolchain {pin}` is not key=value"
            ))
        })?;
        pins.insert(key.to_string(), value.to_string());
    }
    let work = WorkSpec::new(
        bundle.clone(),
        args.args.clone(),
        args.inputs.clone(),
        pins.clone(),
        args.deterministic,
    );
    let digest = work.digest();
    let id = action::job_id(&digest);

    // 2. the needs and the capability class
    let need_list = action::parse_needs(&args.needs)?;
    let rendered_needs: Vec<String> = need_list.iter().map(action::Need::render).collect();
    let class = action::capability_class(&need_list);
    let policy = Reuse::parse(&args.reuse)?;
    let now = action::now_rfc3339();
    let created = ledger
        .get(&id)?
        .map(|record| record.created)
        .unwrap_or_else(|| now.clone());

    // 3. the action cache: a deterministic result of the same work, when the policy allows
    if !args.no_cache
        && args.deterministic
        && let Some(entry) = cache.get(&digest, &class, &rendered_needs, policy)?
    {
        let record = JobRecord {
            id: id.clone(),
            digest: digest.clone(),
            bundle: bundle.clone(),
            args: args.args.clone(),
            deterministic: args.deterministic,
            needs: rendered_needs.clone(),
            capability_class: class.clone(),
            state: "done".to_string(),
            cached: true,
            result: entry.result.clone(),
            provenance: Some(entry.provenance.clone()),
            error: None,
            created,
            updated: now,
        };
        ledger.put(record.clone())?;
        return Ok(render_submit(&record, json));
    }

    // 4. placement: the local node first, then the roster's peers by alias
    let nodes = placement_candidates();
    let chosen = action::place(&need_list, &nodes)?;
    if chosen.alias != "local" {
        return Err(coded(format!(
            "E_PLACEMENT: `{}` is the node that satisfies {} — remote dispatch is not wired in \
             this build (carried: JOB_START placement)",
            chosen.alias,
            if rendered_needs.is_empty() {
                "the request".to_string()
            } else {
                rendered_needs.join(", ")
            }
        )));
    }

    // 5. run the work locally (the script host, JSON output) and record the result
    let (state, result, error) =
        match codex_client::script::evaluate_source(&source, &args.args, true, false) {
            Ok(text) => {
                let value = serde_json::from_str::<serde_json::Value>(text.trim())
                    .unwrap_or_else(|_| serde_json::Value::String(text));
                ("done".to_string(), value, None)
            }
            Err(failure) => (
                "failed".to_string(),
                serde_json::Value::Null,
                Some(failure.to_string()),
            ),
        };
    let provenance = Provenance {
        node: chosen.node.clone(),
        capability: class.clone(),
        toolchain: pins,
        time: now.clone(),
    };
    let record = JobRecord {
        id: id.clone(),
        digest: digest.clone(),
        bundle,
        args: args.args.clone(),
        deterministic: args.deterministic,
        needs: rendered_needs.clone(),
        capability_class: class.clone(),
        state: state.clone(),
        cached: false,
        result: result.clone(),
        provenance: Some(provenance.clone()),
        error: error.clone(),
        created,
        updated: now,
    };
    ledger.put(record.clone())?;
    if state == "done" && args.deterministic {
        cache.put(action::CacheEntry {
            digest,
            capability_class: class,
            needs: rendered_needs,
            result,
            provenance,
        })?;
    }
    Ok(render_submit(&record, json))
}

/// The node id of this machine's network node when one is initialised (`local` otherwise).
fn local_node(state: &Path) -> String {
    codex_netnode::state::load_meta(state)
        .ok()
        .flatten()
        .map(|meta| meta.node_id)
        .unwrap_or_else(|| "local".to_string())
}

/// The roster's candidates: the local node, then the mounted peers (their catalog descriptors
/// and `MODEL_CAPS` models when the peer answers).
fn placement_candidates() -> Vec<NodeCaps> {
    let state = codex_jobs::state_root();
    let mut nodes = vec![NodeCaps {
        alias: "local".to_string(),
        node: local_node(&state),
        arch: Some(std::env::consts::ARCH.to_string()),
        capabilities: codex_netnode::catalog::descriptors()
            .iter()
            .map(|descriptor| descriptor.id.clone())
            .collect(),
        models: {
            let mut models: Vec<String> = codex_netnode::model::models()
                .iter()
                .map(|model| model.name.clone())
                .collect();
            // ORD-213 (T217): the models with a measured MODEL_CAPS record are schedulable by
            // their roster id as well — the placement filter of ORD-205 reads them here.
            for id in codex_models::caps::list_ids() {
                if !models.contains(&id) {
                    models.push(id);
                }
            }
            models
        },
    }];
    let backend = codex_netnode::RemoteBackend::from_env();
    for alias in backend.peer_aliases() {
        let Some(mut client) = backend.peer_client(&alias) else {
            continue;
        };
        let capabilities: Vec<String> = client
            .caps()
            .map(|catalog| {
                catalog
                    .descriptors
                    .iter()
                    .map(|descriptor| descriptor.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let models: Vec<String> = client
            .model_caps()
            .ok()
            .and_then(|value| value.get("models").and_then(|m| m.as_array()).cloned())
            .map(|models| {
                models
                    .iter()
                    .filter_map(|model| model.get("name").and_then(|n| n.as_str()))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        nodes.push(NodeCaps {
            alias: alias.clone(),
            node: alias,
            arch: None,
            capabilities,
            models,
        });
    }
    nodes
}

fn render_submit(record: &JobRecord, json: bool) -> String {
    if json {
        return format!(
            "{}\n",
            serde_json::to_string(&record.to_json()).unwrap_or_default()
        );
    }
    let mut out = format!(
        "job {} — {}{}\ndigest: {}\ncached: {}\n",
        record.id,
        record.state,
        if record.cached {
            " (from the action cache)"
        } else {
            ""
        },
        record.digest,
        record.cached
    );
    if let Some(provenance) = &record.provenance {
        out.push_str(&format!(
            "provenance: node={} capability={} toolchain={} time={}\n",
            provenance.node,
            provenance.capability,
            render_pins(&provenance.toolchain),
            provenance.time
        ));
    }
    if let Some(error) = &record.error {
        out.push_str(&format!("error: {error}\n"));
    } else {
        out.push_str(&format!(
            "result: {}\n",
            serde_json::to_string(&record.result).unwrap_or_default()
        ));
    }
    out
}

fn render_pins(pins: &BTreeMap<String, String>) -> String {
    if pins.is_empty() {
        return "-".to_string();
    }
    pins.iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// The ledger record of an id (or of a digest, as `d1:…`).
fn record_of(root: &Path, id: &str) -> Result<JobRecord, CodexError> {
    let ledger = Ledger::new(root);
    let key = if id.starts_with("d1:") {
        action::job_id(id)
    } else {
        id.to_string()
    };
    match ledger.get(&key)? {
        Some(record) => Ok(record),
        None => {
            let mut candidates: Vec<String> = ledger.load()?.keys().cloned().collect();
            candidates.sort();
            Err(not_found(format!(
                "E_NOT_FOUND: no job `{id}` (known: {})",
                if candidates.is_empty() {
                    "none".to_string()
                } else {
                    candidates.join(", ")
                }
            )))
        }
    }
}

fn status(id: &str, json: bool) -> Result<String, CodexError> {
    let record = record_of(&codex_jobs::action_root(), id)?;
    if json {
        return Ok(format!(
            "{}\n",
            serde_json::to_string(&record.to_json()).unwrap_or_default()
        ));
    }
    let mut out = format!(
        "job {}\ndigest: {}\nstate: {}\ncached: {}\nneeds: {}\ncapability: {}\n",
        record.id,
        record.digest,
        record.state,
        record.cached,
        if record.needs.is_empty() {
            "-".to_string()
        } else {
            record.needs.join(", ")
        },
        record.capability_class
    );
    match &record.provenance {
        Some(provenance) => out.push_str(&format!(
            "provenance: node={} capability={} toolchain={} time={}\n",
            provenance.node,
            provenance.capability,
            render_pins(&provenance.toolchain),
            provenance.time
        )),
        None => out.push_str("provenance: none\n"),
    }
    if let Some(error) = &record.error {
        out.push_str(&format!("error: {error}\n"));
    }
    Ok(out)
}

fn result(id: &str, json: bool) -> Result<String, CodexError> {
    let record = record_of(&codex_jobs::action_root(), id)?;
    if json {
        let value = serde_json::json!({ "id": record.id, "result": record.result });
        return Ok(format!(
            "{}\n",
            serde_json::to_string(&value).unwrap_or_default()
        ));
    }
    match &record.result {
        serde_json::Value::String(text) => Ok(format!("{text}\n")),
        value => Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(value).unwrap_or_default()
        )),
    }
}

fn cancel(id: &str, json: bool) -> Result<String, CodexError> {
    let root = codex_jobs::action_root();
    let mut record = record_of(&root, id)?;
    // a done or failed job stays as it is; a running one is cancelled
    if record.state != "done" && record.state != "failed" && record.state != "cancelled" {
        record.state = "cancelled".to_string();
        record.updated = action::now_rfc3339();
        Ledger::new(&root).put(record.clone())?;
    }
    if json {
        return Ok(format!(
            "{}\n",
            serde_json::to_string(&record.to_json()).unwrap_or_default()
        ));
    }
    Ok(format!("job {} — {}\n", record.id, record.state))
}

fn cache(command: JobsCacheCommand) -> Result<String, CodexError> {
    let cache = ActionCache::new(&codex_jobs::action_root());
    match command {
        JobsCacheCommand::List { json } => {
            let entries = cache.list()?;
            if json {
                let value = serde_json::json!({ "count": entries.len(), "entries": entries });
                return Ok(format!(
                    "{}\n",
                    serde_json::to_string(&value).unwrap_or_default()
                ));
            }
            if entries.is_empty() {
                return Ok("the action cache is empty\n".to_string());
            }
            let mut out = String::from(
                "DIGEST                                        CLASS                 NODE   TIME\n",
            );
            for entry in &entries {
                out.push_str(&format!(
                    "{:<45}  {:<20}  {:<5}  {}\n",
                    entry.digest,
                    entry.capability_class,
                    entry.provenance.node,
                    entry.provenance.time
                ));
            }
            Ok(out)
        }
        JobsCacheCommand::Clear { json } => {
            let cleared = cache.clear()?;
            if json {
                return Ok(format!("{{\"cleared\":{cleared}}}\n"));
            }
            Ok(format!("cleared {cleared} entries\n"))
        }
    }
}
