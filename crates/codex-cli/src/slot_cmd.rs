//! `codex slot resolve` and `codex plan` handlers (§14.2–§14.4; M8.5; ORD-151).

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_slots::{
    Candidate, CandidateIndex, DenySet, Effect, Provenance, Resolution, SlotType, plan,
};
use serde_json::Value as JsonValue;

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// Run the `codex slot` subcommand.
pub(crate) fn run_slot(cmd: crate::cli::SlotCommand) -> Result<String, CodexError> {
    use crate::cli::SlotCommand;
    match cmd {
        SlotCommand::Resolve {
            kind,
            query,
            effect,
            dir,
            index,
            provenance,
            json,
        } => {
            let slot_type = SlotType::parse(&kind)
                .ok_or_else(|| validation(format!("unknown slot kind `{kind}`")))?;
            let effect = match effect.as_str() {
                "read" => Effect::Read,
                "write" => Effect::Write,
                other => {
                    return Err(validation(format!(
                        "unknown effect `{other}` (use read or write)"
                    )));
                }
            };
            let provenance = match provenance.as_str() {
                "inferred" => Provenance::Inferred,
                "observed" => Provenance::Observed,
                "declared" => Provenance::Declared,
                "inherited" => Provenance::Inherited,
                other => {
                    return Err(validation(format!(
                        "unknown provenance `{other}` (use observed or inferred)"
                    )));
                }
            };

            let candidate_index = if let Some(list) = &index {
                let entries = list
                    .split(',')
                    .filter(|part| !part.trim().is_empty())
                    .map(|part| {
                        let (value, context) = match part.split_once('>') {
                            Some((value, ctx)) => {
                                (value.trim(), ctx.trim().parse::<f64>().unwrap_or(1.0))
                            }
                            None => (part.trim(), 1.0),
                        };
                        Candidate::new(value.to_string(), provenance)
                            .with_context(context)
                            .with_source("cli")
                    })
                    .collect::<Vec<_>>();
                CandidateIndex::from_entries(entries)
            } else if let Some(dir) = &dir {
                let graph = codex_client::host_graph::host_graph();
                CandidateIndex::from_graph_dir(&graph, dir)
            } else {
                CandidateIndex::new()
            };

            let deny = DenySet::default_set();
            let resolution = candidate_index.resolve(&slot_type, &query, effect, &deny);

            if json {
                Ok(serde_json::to_string_pretty(&resolution)
                    .map_err(|error| validation(format!("cannot serialize: {error}")))?)
            } else {
                Ok(render_resolution(&resolution))
            }
        }
    }
}

fn render_resolution(resolution: &Resolution) -> String {
    match resolution {
        Resolution::Filled { value, provenance } => {
            format!("filled: {value} ({})\n", provenance.name())
        }
        Resolution::Ambiguous {
            candidates,
            counter,
            total,
            ..
        } => {
            let mut text = format!("ambiguous: {counter} candidates ({total} total)\n");
            for candidate in candidates {
                text.push_str(&format!(
                    "  {} ({} {:.2})\n",
                    candidate.value,
                    candidate.provenance.name(),
                    candidate.score
                ));
            }
            text
        }
        Resolution::Unresolved {
            query,
            closest,
            excluded,
            reasons,
        } => {
            let mut text = format!("unresolved: `{query}`\n");
            for reason in reasons {
                text.push_str(&format!("  reason: {reason}\n"));
            }
            for candidate in closest {
                text.push_str(&format!("  closest: {}\n", candidate.value));
            }
            for entry in excluded {
                text.push_str(&format!("  excluded {}: {}\n", entry.value, entry.reason));
            }
            text
        }
    }
}

/// Run `codex plan "<sentence>"`.
pub(crate) fn run_plan(sentence: &str, json: bool) -> Result<String, CodexError> {
    let skeleton = plan(sentence);
    if json {
        Ok(serde_json::to_string_pretty(&skeleton)
            .map_err(|error| validation(format!("cannot serialize: {error}")))?)
    } else {
        let mut text = format!("skeleton: {}\n", skeleton.sentence);
        for step in &skeleton.steps {
            text.push_str(&format!(
                "  step {} -> {} ({} slots)\n",
                step.verb,
                step.node_kind,
                step.slots.len()
            ));
            for slot in &step.slots {
                text.push_str(&format!(
                    "    {} : {} = {}\n",
                    slot.name,
                    slot.slot_type.name(),
                    serde_json::to_string(&slot.value).unwrap_or_else(|_| "?".to_string())
                ));
            }
        }
        Ok(text)
    }
}

/// Serialise a resolution to JSON (the acceptance fixtures compare this shape).
#[allow(dead_code)]
pub(crate) fn resolution_json(resolution: &Resolution) -> JsonValue {
    serde_json::to_value(resolution).unwrap_or(JsonValue::Null)
}
