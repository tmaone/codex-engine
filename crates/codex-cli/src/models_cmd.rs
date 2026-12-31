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
    }
}
