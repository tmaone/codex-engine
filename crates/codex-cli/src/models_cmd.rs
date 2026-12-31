//! `codex models …` (T186; §30.13–§30.16): list (the adopted roster), enlist/unlist (profiles,
//! through the write grant), bind/unbind/status (the binding cells, resolution, coverage), tune
//! (the derived profile with its version and audit) and why (rule → value → reason per knob).

use codex_models::domain::{self, ModelError};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Value as JsonValue, json};

fn coded(error: ModelError) -> CodexError {
    let message = if error.code == "E_VALIDATION" {
        error.message
    } else {
        format!("{}: {}", error.code, error.message)
    };
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn print_json(value: &JsonValue) -> Result<String, CodexError> {
    serde_json::to_string_pretty(value)
        .map_err(|error| coded(ModelError::validation(format!("cannot serialize: {error}"))))
}

/// The write grant: enlist/unlist/bind/unbind need an explicit `--yes` (consent, through the
/// write gate; the state is written under the state root and audited).
fn require_grant(action: &str, yes: bool) -> Result<(), CodexError> {
    if yes {
        return Ok(());
    }
    Err(coded(ModelError::validation(format!(
        "`codex models {action}` needs the write grant: re-run with --yes"
    ))))
}

/// Score a model's transcripts through the coding-gate pipeline (runner → transcript → the
/// Python scorer → `state/eval/coding/<model>.json` → the audit line). The verdict is the exit
/// code: 0 gate pass, 1 gate fail (the record and the faults are printed; not an error).
fn run_gate(
    id: &str,
    transcripts: Option<&std::path::Path>,
    json: bool,
) -> (Result<String, CodexError>, u8) {
    let state = domain::state_dir();
    let outcome = match codex_models::gate::gate(id, transcripts, &state) {
        Ok(outcome) => outcome,
        Err(error) => return (Err(coded(error)), 0),
    };
    let exit = outcome.exit;
    if json {
        let mut value = outcome.record.clone();
        value["record"] = json!(outcome.record_path.to_string_lossy());
        return (print_json(&value), exit);
    }
    let mut out = String::new();
    out.push_str(&format!(
        "models gate {}  gate={}  overall={:.4} (threshold {})  tasks={}\n",
        outcome.model,
        outcome.gate,
        outcome.record["overall"]["rate"].as_f64().unwrap_or(0.0),
        outcome.record["overall"]["threshold"],
        outcome.record["tasks"],
    ));
    if let Some(dimensions) = outcome.record["dimensions"].as_object() {
        for (dim, item) in dimensions {
            out.push_str(&format!(
                "  {dim}: {}/{} = {:.4} (threshold {}) → {}\n",
                item["passed"],
                item["tasks"],
                item["rate"].as_f64().unwrap_or(0.0),
                item["threshold"],
                item["verdict"].as_str().unwrap_or(""),
            ));
        }
    }
    if let Some(failures) = outcome.record["failures"].as_array() {
        for failure in failures {
            out.push_str(&format!(
                "  FAIL {} · {}: {}\n",
                failure["task"].as_str().unwrap_or(""),
                failure["dimension"].as_str().unwrap_or(""),
                failure["finding"].as_str().unwrap_or(""),
            ));
        }
    }
    out.push_str(&format!(
        "  record: {}\n  transcripts: {}\n  audit: {}\n",
        outcome.record_path.display(),
        outcome.transcripts_path.display(),
        state.join("eval/audit.jsonl").display(),
    ));
    (Ok(out), exit)
}

/// Run `codex models …` with the process exit code beside the output: `models gate` exits 1 on a
/// gate-fail verdict; every other verb is [`run_models`] and exits 0 on success.
pub(crate) fn run_models_with_code(
    cmd: crate::cli::ModelsCommand,
) -> (Result<String, CodexError>, u8) {
    match cmd {
        crate::cli::ModelsCommand::Gate {
            id,
            transcripts,
            json,
        } => run_gate(&id, transcripts.as_deref(), json),
        other => (run_models(other), 0),
    }
}

/// Run `codex models …`.
pub(crate) fn run_models(cmd: crate::cli::ModelsCommand) -> Result<String, CodexError> {
    use crate::cli::ModelsCommand;
    match cmd {
        ModelsCommand::List { json } => {
            let rows = domain::list_rows();
            if json {
                return print_json(&json!({
                    "roster_version": domain::roster().roster_version,
                    "source": domain::roster().source,
                    "models": rows,
                }));
            }
            let mut out = String::new();
            out.push_str(&format!(
                "models roster {} ({} models)\n",
                domain::roster().roster_version,
                rows.len()
            ));
            for row in &rows {
                let variants = row["variants"]
                    .as_array()
                    .map(|v| {
                        v.iter()
                            .filter_map(|x| x.as_str())
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .unwrap_or_default();
                let gates = row["gates"]
                    .as_array()
                    .map(|g| {
                        g.iter()
                            .filter_map(|gate| {
                                Some(format!(
                                    "{}={}",
                                    gate["class"].as_str()?,
                                    gate["result"].as_str()?
                                ))
                            })
                            .collect::<Vec<_>>()
                            .join("; ")
                    })
                    .unwrap_or_default();
                let fit = row["fit"]["ram_this_host_mb"].as_u64().unwrap_or(0);
                out.push_str(&format!(
                    "  {:<18} {:<10} {:<24} variants: {:<16} gates: {:<28} fit: {} MB  enlisted: {}\n",
                    row["id"].as_str().unwrap_or(""),
                    row["state"].as_str().unwrap_or(""),
                    row["classes"]
                        .as_array()
                        .map(|c| c
                            .iter()
                            .filter_map(|x| x.as_str())
                            .collect::<Vec<_>>()
                            .join(","))
                        .unwrap_or_default(),
                    variants,
                    gates,
                    fit,
                    if row["enlisted"].as_bool().unwrap_or(false) {
                        "yes"
                    } else {
                        "no"
                    },
                ));
            }
            Ok(out)
        }
        ModelsCommand::Enlist {
            id,
            variant,
            profile,
            yes,
            json,
        } => {
            require_grant("enlist", yes)?;
            let (record, bound) =
                domain::enlist(&id, variant.as_deref(), &profile).map_err(coded)?;
            if json {
                return print_json(&json!({
                    "id": id,
                    "enlisted": true,
                    "variant": record.variant,
                    "profile": record.profile,
                    "bound": bound,
                }));
            }
            Ok(format!(
                "enlisted {id}@{} (profile {profile}); bound: {}\n",
                record.variant,
                if bound.is_empty() {
                    "none (cells already set)".to_string()
                } else {
                    bound.join(", ")
                }
            ))
        }
        ModelsCommand::Unlist { id, yes, json } => {
            require_grant("unlist", yes)?;
            let dropped = domain::unlist(&id).map_err(coded)?;
            if json {
                return print_json(&json!({
                    "id": id,
                    "enlisted": false,
                    "dropped_bindings": dropped,
                }));
            }
            Ok(format!(
                "unlisted {id}; dropped bindings: {}\n",
                if dropped.is_empty() {
                    "none".to_string()
                } else {
                    dropped.join(", ")
                }
            ))
        }
        ModelsCommand::Bind {
            cell,
            target,
            yes,
            json,
        } => {
            require_grant("bind", yes)?;
            let (cell, resolved) = domain::bind(&cell, &target).map_err(coded)?;
            if json {
                return print_json(&json!({
                    "cell": format!("models.{cell}"),
                    "resolved": resolved,
                }));
            }
            let extra = if resolved.served_locally {
                String::new()
            } else {
                format!(" — {}", resolved.note)
            };
            Ok(format!(
                "models.{cell} = {target} → {} ({}){extra}\n",
                resolved.kind, resolved.target
            ))
        }
        ModelsCommand::Unbind { cell, yes, json } => {
            require_grant("unbind", yes)?;
            let cell = domain::unbind(&cell).map_err(coded)?;
            if json {
                return print_json(&json!({"cell": format!("models.{cell}"), "unbound": true}));
            }
            Ok(format!("models.{cell} unset\n"))
        }
        ModelsCommand::Status { json } => {
            let enlisted = domain::enlisted();
            let cells = domain::bindings();
            let effective: Vec<JsonValue> = domain::FUNCTIONS
                .iter()
                .map(|(class, function)| domain::effective(class, function).to_json())
                .collect();
            let coverage: Vec<JsonValue> = domain::coverage()
                .into_iter()
                .map(|row| {
                    json!({
                        "class": row.class,
                        "function": row.function,
                        "state": row.state,
                        "target": row.target,
                        "source_cell": row.source_cell,
                        "note": row.note,
                        "error": row.error,
                    })
                })
                .collect();
            if json {
                return print_json(&json!({
                    "enlisted": enlisted,
                    "bindings": cells,
                    "effective": effective,
                    "coverage": coverage,
                }));
            }
            let mut out = String::new();
            out.push_str(&format!("enlisted: {}\n", enlisted.len()));
            for (id, record) in &enlisted {
                out.push_str(&format!(
                    "  {id}@{} (profile {})\n",
                    record.variant, record.profile
                ));
            }
            out.push_str("bindings:\n");
            if cells.is_empty() {
                out.push_str("  (none)\n");
            }
            for (cell, target) in &cells {
                out.push_str(&format!("  models.{cell} = {target}\n"));
            }
            out.push_str("coverage:\n");
            for row in &coverage {
                out.push_str(&format!(
                    "  {}.{}  {:<8}  {}{}\n",
                    row["class"].as_str().unwrap_or(""),
                    row["function"].as_str().unwrap_or(""),
                    row["state"].as_str().unwrap_or(""),
                    row["target"].as_str().unwrap_or(""),
                    if row["note"].as_str().unwrap_or("").is_empty() {
                        String::new()
                    } else {
                        format!(" — {}", row["note"].as_str().unwrap_or(""))
                    }
                ));
            }
            Ok(out)
        }
        ModelsCommand::Tune { id, measure, json } => {
            if measure {
                return Err(coded(ModelError::validation(
                    "`--measure` benchmarks are M3.5 part 2 (GPU-bound); this order computes the derived profile only",
                )));
            }
            let (tuning, changed, previous) = domain::tune(&id).map_err(coded)?;
            if json {
                return print_json(&serde_json::to_value(&tuning).unwrap_or(JsonValue::Null));
            }
            Ok(format!(
                "models.tuning.{id}: variant {} ctx {} threads {} batch {}/{} gpu_layers {}{} engram {} rss {} MB (budget {} MB, within={}) source {} version {}{}\n",
                tuning.variant,
                tuning.ctx,
                tuning.n_threads,
                tuning.n_batch,
                tuning.n_ubatch,
                tuning.n_gpu_layers,
                tuning
                    .n_cpu_moe
                    .map(|v| format!(" cpu_moe {v}"))
                    .unwrap_or_default(),
                tuning.engram,
                tuning.estimated_rss_mb,
                tuning.tier_budget_mb,
                tuning.within_budget,
                tuning.source,
                tuning.tuning_version,
                if changed {
                    format!(
                        " (changed{}; audited)",
                        previous.map(|p| format!(" from {p}")).unwrap_or_default()
                    )
                } else {
                    " (unchanged)".to_string()
                }
            ))
        }
        ModelsCommand::Why { id, json } => {
            let tuning = domain::why(&id).map_err(coded)?;
            if json {
                return print_json(&serde_json::to_value(&tuning).unwrap_or(JsonValue::Null));
            }
            let mut out = String::new();
            out.push_str(&format!(
                "models.tuning.{id}: variant {} (version {}, source {})\n",
                tuning.variant, tuning.tuning_version, tuning.source
            ));
            for row in &tuning.rules {
                out.push_str(&format!(
                    "  {:<20} {:<12} rule: {:<55} reason: {} [{}]\n",
                    row.knob,
                    row.value.to_string(),
                    row.rule,
                    row.reason,
                    row.source
                ));
            }
            Ok(out)
        }
        ModelsCommand::Bench {
            id,
            suite,
            combo,
            list,
            json,
        } => {
            if list {
                let rows = codex_models::bench::list_records();
                if json {
                    return print_json(&json!({"records": rows}));
                }
                if rows.is_empty() {
                    return Ok(
                        "no bench records (run `codex models bench stub --json`)\n".to_string()
                    );
                }
                let mut out = String::new();
                for row in &rows {
                    out.push_str(&format!(
                        "{}  variant={}  stub={}  verdict={}  passed={} failed={} skipped={}  suites={}\n",
                        row["id"].as_str().unwrap_or(""),
                        row["variant"].as_str().unwrap_or(""),
                        row["stub"],
                        row["summary"]["verdict"].as_str().unwrap_or(""),
                        row["summary"]["passed"].as_u64().unwrap_or(0),
                        row["summary"]["failed"].as_u64().unwrap_or(0),
                        row["summary"]["skipped"].as_u64().unwrap_or(0),
                        row["suites"]
                            .as_array()
                            .map(|items| items
                                .iter()
                                .filter_map(|item| item.as_str())
                                .collect::<Vec<_>>()
                                .join(","))
                            .unwrap_or_default(),
                    ));
                }
                return Ok(out);
            }
            let id = match id {
                Some(id) => id,
                None => {
                    return Err(coded(ModelError::validation(
                        "models bench: give a model id (`stub` for the stub model) or `--list`",
                    )));
                }
            };
            let (record, path) =
                codex_models::bench::bench(&id, suite.as_deref(), combo.as_deref())
                    .map_err(coded)?;
            if json {
                let mut value = serde_json::to_value(&record).map_err(|error| {
                    coded(ModelError::validation(format!("cannot serialize: {error}")))
                })?;
                value["record"] = json!(path.to_string_lossy());
                return print_json(&value);
            }
            let mut out = String::new();
            out.push_str(&format!(
                "models bench {} ({}{})  suites={}  verdict={}\n",
                record.id,
                record.variant,
                if record.stub { ", stub" } else { "" },
                record.suites.join(","),
                record.summary.verdict,
            ));
            for probe in &record.probes {
                out.push_str(&format!(
                    "  [{}] {} · {}  {}\n",
                    probe.status, probe.suite, probe.name, probe.note
                ));
            }
            if let Some(combo) = &record.combo {
                out.push_str(&format!("combo {combo}:\n"));
                for binding in &record.bindings {
                    out.push_str(&format!(
                        "  {} → {} ({}, coverage {})\n",
                        binding.cell, binding.target, binding.kind, binding.coverage
                    ));
                }
            }
            out.push_str(&format!(
                "record: {}  ({} passed, {} failed, {} skipped)\n",
                path.display(),
                record.summary.passed,
                record.summary.failed,
                record.summary.skipped
            ));
            Ok(out)
        }
        ModelsCommand::Run {
            id,
            task,
            transcript,
            json,
        } => {
            let dir = codex_models::gate::coding_dir().map_err(coded)?;
            let tasks = codex_models::gate::load_tasks(&dir.join("tasks.jsonl")).map_err(coded)?;
            let Some(row) = codex_models::gate::find_task(&tasks, &task) else {
                return Err(coded(ModelError::validation(format!(
                    "no task `{task}` in eval/coding/tasks.jsonl (have: {})",
                    codex_models::gate::task_ids(&tasks).join(", ")
                ))));
            };
            let produced = codex_models::gate::run_task(&id, row).map_err(coded)?;
            let value = produced.to_value();
            let steps = value["steps"].as_array().map_or(0, Vec::len);
            if let Some(path) = transcript {
                codex_models::gate::write_transcripts(&path, std::slice::from_ref(&produced))
                    .map_err(coded)?;
                if json {
                    return print_json(&json!({
                        "model": id,
                        "task": task,
                        "transcript": path.to_string_lossy(),
                        "steps": steps,
                    }));
                }
                return Ok(format!(
                    "models run {id} · task {task} · {steps} steps → {}\n",
                    path.display()
                ));
            }
            if json {
                return print_json(&value);
            }
            Ok(format!("{}\n", value))
        }
        ModelsCommand::Gate {
            id,
            transcripts,
            json,
        } => {
            // only reached when the caller bypasses `run_models_with_code`: exit code 0 here
            let (result, _exit) = run_gate(&id, transcripts.as_deref(), json);
            result
        }
        ModelsCommand::Serve {
            target,
            class,
            addr,
            port_file,
            transport,
            no_relay,
            dry_run,
            json,
        } => {
            let (id, variant) = match target.split_once('@') {
                Some((id, variant)) => (id.to_string(), Some(variant.to_string())),
                None => (target.clone(), None),
            };
            let Some(entry) = domain::model(&id) else {
                return Err(coded(ModelError::unavailable(format!(
                    "no adopted model `{id}` in the roster"
                ))));
            };
            if entry.state != "adopted" {
                return Err(coded(ModelError::unavailable(format!(
                    "`{id}` is `{}`, not adopted: it cannot be served",
                    entry.state
                ))));
            }
            let variant = variant.unwrap_or_else(|| entry.default_variant.clone());
            if !entry.variants.contains_key(&variant) {
                return Err(coded(ModelError::validation(format!(
                    "no variant `{variant}` for `{id}` (variants: {})",
                    entry
                        .variants
                        .keys()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                ))));
            }
            let class = class.unwrap_or_else(|| {
                entry
                    .classes
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "general".to_string())
            });
            let functions: Vec<&str> = match class.as_str() {
                "embed" => vec!["embed"],
                "rerank" => vec!["rerank"],
                _ => vec!["infer"],
            };
            let enlisted = domain::enlisted().contains_key(&id);
            let record = json!({
                "id": id,
                "variant": variant,
                "class": class,
                "functions": functions,
                "enlisted": enlisted,
                "stub": true,
                "weights_travel": false,
                "at": codex_netnode::now(),
            });
            let state_dir = codex_netnode::state::default_state_dir();
            codex_netnode::model::save_serving(&state_dir, &record).map_err(|reason| {
                coded(ModelError::validation(format!(
                    "cannot record the serving target: {reason}"
                )))
            })?;
            if dry_run {
                if json {
                    return print_json(&record);
                }
                return Ok(format!(
                    "serving {id}@{variant} as class {class} (functions {}{}) — recorded, daemon not started (--dry-run)\n",
                    record["functions"]
                        .as_array()
                        .map(|items| items
                            .iter()
                            .filter_map(|item| item.as_str())
                            .collect::<Vec<_>>()
                            .join(","))
                        .unwrap_or_default(),
                    if enlisted {
                        ""
                    } else {
                        "; not enlisted on this host"
                    }
                ));
            }
            match transport.as_str() {
                "iroh" => {
                    codex_netnode::serve_iroh(&state_dir, port_file.as_deref(), no_relay)
                        .map_err(|error| coded(ModelError::validation(error.to_string())))?;
                }
                "loopback" => {
                    codex_netnode::serve(&state_dir, &addr, port_file.as_deref())
                        .map_err(|error| coded(ModelError::validation(error.to_string())))?;
                }
                other => {
                    return Err(coded(ModelError::validation(format!(
                        "unknown transport `{other}` (loopback, iroh)"
                    ))));
                }
            }
            Ok(String::new())
        }
    }
}
