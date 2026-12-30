//! `codex toolchain` handlers (§11; M6.7; ORD-153): list, show, use, ext, lock, gc, ground, cards.

use std::process::Command;

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_toolchain::{
    Artifact, CardStore, Families, Lock, LockEntry, Pkg, Toolchain, ToolchainId, ToolchainStore,
    gc_apply, gc_plan, ground as ground_card, host_baseline, now_unix, on_path, probe_on_path,
};
use serde_json::{Value as JsonValue, json};

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn path_var() -> String {
    std::env::var("PATH").unwrap_or_default()
}

fn families(store: &ToolchainStore) -> Families {
    let mut families = Families::builtin();
    let _ = families.load_dir(&store.families_dir());
    families
}

fn json_string(value: &JsonValue) -> Result<String, CodexError> {
    serde_json::to_string_pretty(value)
        .map_err(|error| validation(format!("cannot serialize: {error}")))
}

/// The current id, or the host's id.
fn current_or_host(store: &ToolchainStore) -> Result<ToolchainId, CodexError> {
    match store.current() {
        Some(text) => ToolchainId::parse(&text).map_err(validation),
        None => Ok(ToolchainId::host(&path_var())),
    }
}

/// The ensure argv for a tool through the first usable manager of the id.
fn ensure_argv(id: &ToolchainId, tool: &str, path: &str) -> Option<(String, Vec<String>)> {
    for pkg in &id.pkgs {
        match pkg {
            Pkg::Nix if on_path("nix", path) => {
                return Some((
                    "nix".to_string(),
                    vec![
                        "profile".to_string(),
                        "install".to_string(),
                        format!("nixpkgs#{tool}"),
                    ],
                ));
            }
            Pkg::Brew if on_path("brew", path) => {
                return Some((
                    "brew".to_string(),
                    vec!["install".to_string(), tool.to_string()],
                ));
            }
            _ => {}
        }
    }
    None
}

/// Run the `codex toolchain` subcommand.
pub(crate) fn run_toolchain(cmd: crate::cli::ToolchainCommand) -> Result<String, CodexError> {
    use crate::cli::ToolchainCommand;
    let store = ToolchainStore::from_env();
    let path = path_var();
    let families = families(&store);
    match cmd {
        ToolchainCommand::List { json } => {
            let current = store.current();
            let host = ToolchainId::host(&path).canonical();
            let events = store.events();
            if json {
                json_string(&json!({
                    "current": current,
                    "host": host,
                    "events": events,
                }))
            } else {
                let mut out = String::new();
                out.push_str(&format!(
                    "current: {}\n",
                    current.unwrap_or_else(|| "-".to_string())
                ));
                out.push_str(&format!("host: {host}\n"));
                for event in events {
                    out.push_str(&format!("{} {} {}\n", event.at, event.kind, event.id));
                }
                Ok(out)
            }
        }
        ToolchainCommand::Show { id, json } => {
            let id = match id {
                Some(text) => ToolchainId::parse(&text).map_err(validation)?,
                None => current_or_host(&store)?,
            };
            let toolchain = Toolchain::of(&id, &families, &path);
            let lock = store.load_lock(&id.canonical());
            let value = toolchain.facets_json(lock.as_ref());
            if json {
                json_string(&value)
            } else {
                let mut out = format!(
                    "toolchain {} ({} layers, {} capabilities available)\n",
                    toolchain.id_text,
                    toolchain.layers.len(),
                    toolchain.available_capabilities().len()
                );
                for layer in &toolchain.layers {
                    out.push_str(&format!(
                        "  layer {} ({}): {} tools\n",
                        layer.name,
                        layer.kind.name(),
                        layer.tools.len()
                    ));
                }
                for (capability, providers) in toolchain.capabilities() {
                    let available: Vec<String> = providers
                        .iter()
                        .filter(|p| p.available)
                        .map(|p| format!("{} ({})", p.tool, p.layer))
                        .collect();
                    out.push_str(&format!(
                        "  capability {capability}: {}\n",
                        if available.is_empty() {
                            "- none available".to_string()
                        } else {
                            available.join(", ")
                        }
                    ));
                }
                Ok(out)
            }
        }
        ToolchainCommand::Use { id, json } => {
            let parsed = ToolchainId::parse(&id).map_err(validation)?;
            let canonical = parsed.canonical();
            let previous = store.current();
            store.record(&canonical, "use").map_err(validation)?;
            let toolchain = Toolchain::of(&parsed, &families, &path);
            let lock = store.load_lock(&canonical);
            let mut value = toolchain.facets_json(lock.as_ref());
            value["previous"] = json!(previous);
            if json {
                json_string(&value)
            } else {
                Ok(format!(
                    "toolchain {}\ncapabilities available: {}\n",
                    canonical,
                    toolchain.available_capabilities().join(", ")
                ))
            }
        }
        ToolchainCommand::Ext { command } => run_ext(command, &store, &path, &families),
        ToolchainCommand::Lock { json } => {
            let id = current_or_host(&store)?;
            let toolchain = Toolchain::of(&id, &families, &path);
            let artifacts = store.artifacts().list();
            let cards = CardStore::new(store.cards_dir());
            let mut entries: Vec<LockEntry> = artifacts
                .iter()
                .map(|artifact| LockEntry {
                    name: artifact.tool.clone(),
                    version: artifact.version.clone(),
                    provider: artifact.source.clone(),
                    store_path: Some(artifact.path.clone()),
                    layer: artifact.layer.clone(),
                })
                .collect();
            for family in &id.ext {
                if let Some(spec) = families.get(family) {
                    for tool in &spec.requires {
                        if entries.iter().any(|entry| entry.name == *tool) {
                            continue;
                        }
                        if let Some(card) = cards.load(tool) {
                            entries.push(LockEntry {
                                name: tool.clone(),
                                version: card
                                    .version
                                    .as_ref()
                                    .and_then(|v| v.value.as_str().map(str::to_string)),
                                provider: "path".to_string(),
                                store_path: Some(card.path),
                                layer: format!("ext[{family}]"),
                            });
                        }
                    }
                }
            }
            let lock = Lock {
                toolchain: id.canonical(),
                entries,
                created: now_unix(),
            };
            store.save_lock(&lock).map_err(validation)?;
            let value = json!({"toolchain": toolchain.id_text, "lock": lock});
            if json {
                json_string(&value)
            } else {
                let mut out = format!("lock {} ({} entries)\n", lock.toolchain, lock.entries.len());
                for entry in &lock.entries {
                    out.push_str(&format!(
                        "  {} {} via {} ({})\n",
                        entry.name,
                        entry.version.as_deref().unwrap_or("-"),
                        entry.provider,
                        entry.layer
                    ));
                }
                Ok(out)
            }
        }
        ToolchainCommand::Gc {
            apply,
            remove,
            json,
        } => {
            let id = current_or_host(&store)?;
            let artifacts = store.artifacts().list();
            let plan = gc_plan(&artifacts, &id.ext, &remove);
            let outcomes = if apply {
                gc_apply(&plan, &store.artifacts())
            } else {
                Vec::new()
            };
            let value = json!({
                "toolchain": id.canonical(),
                "dry_run": !apply,
                "remove": plan.remove,
                "keep": plan.keep_json(),
                "outcomes": outcomes,
            });
            if json {
                json_string(&value)
            } else {
                let mut out = String::new();
                for artifact in &plan.remove {
                    out.push_str(&format!(
                        "remove {} {} ({})\n",
                        artifact.tool, artifact.path, artifact.source
                    ));
                }
                for (artifact, reason) in &plan.keep {
                    out.push_str(&format!("keep {} ({reason})\n", artifact.tool));
                }
                if apply {
                    for outcome in &outcomes {
                        out.push_str(&format!(
                            "{} {}: {}\n",
                            if outcome.removed { "removed" } else { "kept" },
                            outcome.path,
                            outcome.detail
                        ));
                    }
                }
                Ok(out)
            }
        }
        ToolchainCommand::Ground {
            bin,
            fixture_dir,
            json,
        } => {
            let Some(path) = probe_on_path(&bin, &path) else {
                return Err(validation(format!("`{bin}` is not on PATH")));
            };
            let cards = CardStore::new(store.cards_dir());
            let card = ground_card(
                &bin,
                &path.to_string_lossy(),
                fixture_dir.as_deref().map(std::path::Path::new),
                host_baseline(),
            );
            cards.save(&card).map_err(validation)?;
            let value = serde_json::to_value(&card)
                .map_err(|error| validation(format!("cannot serialize card: {error}")))?;
            if json {
                json_string(&value)
            } else {
                let mut out = format!("tool.{} {}\n", card.bin, card.summary.value);
                if let Some(version) = &card.version {
                    out.push_str(&format!(
                        "  version {} ({})\n",
                        version.value,
                        version.confidence.name()
                    ));
                }
                for option in &card.options {
                    out.push_str(&format!(
                        "  {} {} ({})\n",
                        option.name,
                        option.description,
                        option.confidence.name()
                    ));
                }
                Ok(out)
            }
        }
        ToolchainCommand::Cards { json } => {
            let cards = CardStore::new(store.cards_dir()).list();
            if json {
                let value = serde_json::to_value(&cards)
                    .map_err(|error| validation(format!("cannot serialize cards: {error}")))?;
                json_string(&value)
            } else {
                let mut out = String::new();
                for card in cards {
                    out.push_str(&format!(
                        "tool.{} {} ({} options, baseline {})\n",
                        card.bin,
                        card.summary.value,
                        card.options.len(),
                        card.baseline
                    ));
                }
                if out.is_empty() {
                    out.push_str("no cards\n");
                }
                Ok(out)
            }
        }
    }
}

fn run_ext(
    command: crate::cli::ExtCommand,
    store: &ToolchainStore,
    path: &str,
    families: &Families,
) -> Result<String, CodexError> {
    use crate::cli::ExtCommand;
    match command {
        ExtCommand::List { json } => {
            let all = families.all();
            if json {
                let value: Vec<JsonValue> = all
                    .iter()
                    .map(|family| {
                        json!({
                            "name": family.name,
                            "kind": family.kind,
                            "requires": family.requires,
                            "provides": family.provides,
                        })
                    })
                    .collect();
                json_string(&json!({"families": value}))
            } else {
                let mut out = String::new();
                for family in all {
                    out.push_str(&format!(
                        "ext[{}]: requires {}, provides {}\n",
                        family.name,
                        family.requires.join(", "),
                        family.provides.join(", ")
                    ));
                }
                Ok(out)
            }
        }
        ExtCommand::Enable {
            family,
            fixture_dir,
            json,
        } => {
            let Some(spec) = families.get(&family) else {
                return Err(validation(format!(
                    "unknown extension family `{family}` (known: {})",
                    families.names().join(", ")
                )));
            };
            let id = current_or_host(store)?;
            let next = id.with_ext(&family, true);
            store
                .record(&next.canonical(), &format!("ext-enable {family}"))
                .map_err(validation)?;
            let cards = CardStore::new(store.cards_dir());
            let artifact_store = store.artifacts();
            let mut ensured = Vec::new();
            for tool in &spec.requires {
                let present_before = on_path(tool, path);
                let mut installed = false;
                let mut manager = "path".to_string();
                let mut argv: Vec<String> = Vec::new();
                if !present_before {
                    match ensure_argv(&next, tool, path) {
                        Some((name, args)) => {
                            manager = name.clone();
                            argv = args.clone();
                            let status = Command::new(&name).args(&args).output();
                            installed = status.map(|out| out.status.success()).unwrap_or(false);
                        }
                        None => {
                            ensured.push(json!({
                                "tool": tool,
                                "present_before": false,
                                "installed": false,
                                "manager": JsonValue::Null,
                                "argv": [],
                                "error": "no usable package manager in this toolchain",
                            }));
                            continue;
                        }
                    }
                }
                let tool_path = probe_on_path(tool, path);
                let card = tool_path.as_ref().map(|found| {
                    ground_card(
                        tool,
                        &found.to_string_lossy(),
                        fixture_dir.as_deref().map(std::path::Path::new),
                        host_baseline(),
                    )
                });
                if let (Some(card), Some(found)) = (&card, &tool_path) {
                    let _ = cards.save(card);
                    let size = std::fs::metadata(found).map(|m| m.len()).unwrap_or(0);
                    let artifact = Artifact {
                        tool: tool.clone(),
                        toolchain: next.canonical(),
                        layer: format!("ext[{family}]"),
                        source: manager.clone(),
                        version: card
                            .version
                            .as_ref()
                            .and_then(|v| v.value.as_str().map(str::to_string)),
                        path: found.to_string_lossy().to_string(),
                        size,
                        date: now_unix(),
                        licence: "unknown".to_string(),
                        by: "user".to_string(),
                        ext: Some(family.clone()),
                    };
                    let _ = artifact_store.add(artifact);
                }
                ensured.push(json!({
                    "tool": tool,
                    "present_before": present_before,
                    "installed": installed || present_before,
                    "manager": manager,
                    "argv": argv,
                    "path": tool_path.map(|p| p.to_string_lossy().to_string()),
                    "card": card.as_ref().map(|card| json!({
                        "bin": card.bin,
                        "summary": card.summary,
                        "version": card.version,
                        "options": card.options.len(),
                        "confidence": card.confidence_map().iter().map(|(k, v)| json!({"field": k, "confidence": v})).collect::<Vec<_>>(),
                        "baseline": card.baseline,
                    })),
                }));
            }
            let value = json!({
                "toolchain": next.canonical(),
                "enabled": family,
                "ensured": ensured,
            });
            if json {
                json_string(&value)
            } else {
                let mut out = format!("toolchain {} ext[{family}] enabled\n", next.canonical());
                for entry in &ensured {
                    out.push_str(&format!(
                        "  {} {} ({})\n",
                        entry["tool"].as_str().unwrap_or(""),
                        if entry["installed"].as_bool().unwrap_or(false) {
                            "installed"
                        } else {
                            "not installed"
                        },
                        entry["manager"].as_str().unwrap_or("")
                    ));
                }
                Ok(out)
            }
        }
        ExtCommand::Disable { family, json } => {
            let id = current_or_host(store)?;
            let next = id.with_ext(&family, false);
            store
                .record(&next.canonical(), &format!("ext-disable {family}"))
                .map_err(validation)?;
            let value = json!({
                "toolchain": next.canonical(),
                "disabled": family,
                "note": "artifacts are kept; run `codex toolchain gc` to remove them",
            });
            if json {
                json_string(&value)
            } else {
                Ok(format!(
                    "toolchain {} ext[{family}] disabled (artifacts kept; run `codex toolchain gc`)\n",
                    next.canonical()
                ))
            }
        }
    }
}
