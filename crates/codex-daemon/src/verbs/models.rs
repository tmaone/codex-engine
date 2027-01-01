//! `codex models …` (T186; §30.13–§30.16): list (the adopted roster), enlist/unlist (profiles,
//! through the write grant), bind/unbind/status (the binding cells, resolution, coverage), tune
//! (the derived profile with its version and audit) and why (rule → value → reason per knob).

use crate::verbs::models_config::set_models_dir;
use codex_client::cli::ProfilesCommand;
use codex_models::domain::{self, ModelError};
use codex_models::tune;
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
/// gate-fail verdict, `models verify` exits 1 when the root does not verify; every other verb is
/// [`run_models`] and exits 0 on success.
pub(crate) fn run_models_with_code(
    cmd: codex_client::cli::ModelsCommand,
) -> (Result<String, CodexError>, u8) {
    match cmd {
        codex_client::cli::ModelsCommand::Gate {
            id,
            transcripts,
            json,
        } => run_gate(&id, transcripts.as_deref(), json),
        codex_client::cli::ModelsCommand::Verify { json } => run_verify(json),
        other => (run_models(other), 0),
    }
}

/// `codex models paths`: the resolved roots (weights, the embedder inside it, state), which one
/// came from where and whether each exists (T206).
/// `codex models tune <id>` without a GGUF: the derived profile (the original behaviour).
fn tune_derived(id: &str, json: bool) -> Result<String, CodexError> {
    let (tuning, changed, previous) = domain::tune(id).map_err(coded)?;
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

fn unix_now() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

/// The general tuner (ORD-209 / T213): host facts, the GGUF header, the engine probe, feasibility
/// first, the measurement (when an engine is named), the Pareto set, the cached profile.
#[allow(clippy::too_many_arguments)]
fn tune_general(
    id: &str,
    model_file: &str,
    engine_bin: Option<&str>,
    quick: bool,
    full: bool,
    apply: bool,
    bench: bool,
    json: bool,
) -> Result<String, CodexError> {
    let _ = full;
    let mode = if quick {
        tune::Mode::Quick
    } else {
        tune::Mode::Full
    };
    let host = domain::host_facts();
    let fingerprint = tune::host_fingerprint(&host);
    let model = tune::gguf_facts(std::path::Path::new(model_file)).map_err(coded)?;
    let engine = match engine_bin {
        Some(binary) => tune::probe_engine(binary),
        None => tune::EngineFacts {
            binary: String::new(),
            version: "none".to_string(),
            flags: Vec::new(),
            valued: Vec::new(),
        },
    };
    let key = tune::Profile::cache_key(&fingerprint, &model.hash, &engine.version);
    if let Some(cached) = tune::load_profiles()
        .into_iter()
        .find(|cached| cached.key == key)
        .filter(|cached| cached.measured || engine.binary.is_empty())
    {
        // the profile is cached by (host fingerprint, model hash, engine version): a second run
        // reuses it and does not measure again
        let mut applied = false;
        if apply {
            tune::apply_profile(id, &cached).map_err(coded)?;
            applied = true;
        }
        return render_profile(&cached, json, applied, true, None);
    }
    let protocol = tune::Protocol::for_mode(mode);
    let (measurements, outcomes, measured) = if !engine.binary.is_empty() {
        let (measurements, outcomes) =
            tune::measure(&host, &model, &engine, mode, protocol, |knobs| {
                if bench {
                    tune::run_bench(&engine.binary, std::path::Path::new(model_file), knobs)
                } else {
                    tune::run_engine(
                        &engine.binary,
                        std::path::Path::new(model_file),
                        &engine,
                        knobs,
                    )
                }
            });
        let survived = measurements.iter().any(|m| m.survived);
        (measurements, outcomes, survived)
    } else {
        // no engine: feasibility only — a candidate that cannot load is a recorded outcome with
        // its fallback, the defaults point (or its first fitting fallback) is the profile
        let base = tune::Knobs::defaults(&host, &model);
        let mut outcomes = Vec::new();
        if let Err(reason) = tune::feasible(&model, &host, &base) {
            let fallback = tune::fallbacks_for(&model, &host, &engine, &base)
                .into_iter()
                .next()
                .map(|(why, knobs)| format!("{why}: {}", knobs.label()));
            outcomes.push(tune::Outcome {
                knobs: base.label(),
                outcome: "infeasible".to_string(),
                reason,
                fallback,
            });
        }
        (Vec::new(), outcomes, false)
    };
    let (fastest, balanced, max_context, frontier) = match tune::pareto(&measurements) {
        Some(set) => (
            set.fastest_usable.knobs,
            set.balanced.knobs,
            set.max_context.knobs,
            set.frontier,
        ),
        None => {
            let base = tune::Knobs::defaults(&host, &model);
            let point = if tune::feasible(&model, &host, &base).is_ok() {
                base
            } else {
                tune::fallbacks_for(&model, &host, &engine, &base)
                    .into_iter()
                    .find(|(_, knobs)| tune::feasible(&model, &host, knobs).is_ok())
                    .map(|(_, knobs)| knobs)
                    .unwrap_or(base)
            };
            (point.clone(), point.clone(), point, Vec::new())
        }
    };
    let fallbacks: Vec<tune::Fallback> = tune::fallbacks_for(&model, &host, &engine, &fastest)
        .into_iter()
        .map(|(reason, knobs)| tune::Fallback {
            knob: reason.split(':').next().unwrap_or("knob").to_string(),
            from: fastest.label(),
            to: knobs.label(),
            reason,
        })
        .collect();
    let profile = tune::Profile {
        key: tune::Profile::cache_key(&fingerprint, &model.hash, &engine.version),
        host_fingerprint: fingerprint,
        model_hash: model.hash.clone(),
        model_id: id.to_string(),
        engine_version: engine.version.clone(),
        engine_binary: engine.binary.clone(),
        host: host.clone(),
        model: model.clone(),
        measured,
        mode: mode.name().to_string(),
        protocol,
        fastest_usable: fastest,
        balanced,
        max_context,
        frontier,
        fallbacks,
        failsafes: tune::failsafes(&model, &engine),
        outcomes,
        created: unix_now(),
    };
    let path = tune::save_profile(&profile).map_err(coded)?;
    let mut applied = false;
    if apply {
        tune::apply_profile(id, &profile).map_err(coded)?;
        applied = true;
    }
    render_profile(&profile, json, applied, false, Some(&path))
}

/// Print a profile: JSON (with `applied`, `reused`, `file`) or the text report.
fn render_profile(
    profile: &tune::Profile,
    json: bool,
    applied: bool,
    reused: bool,
    path: Option<&std::path::Path>,
) -> Result<String, CodexError> {
    if json {
        let mut value = tune::profile_json(profile);
        if let Some(object) = value.as_object_mut() {
            object.insert("applied".to_string(), JsonValue::Bool(applied));
            object.insert("reused".to_string(), JsonValue::Bool(reused));
            if let Some(path) = path {
                object.insert(
                    "file".to_string(),
                    JsonValue::String(path.display().to_string()),
                );
            }
        }
        return print_json(&value);
    }
    let mut out = format!(
        "profile {} ({})\nmodel {} · {} · {} layers · {} KV heads · {} · {} MB\nengine {}{}\nmeasured {} (mode {}, warmup {}, reps {})\n",
        profile.key,
        path.map(|path| path.display().to_string())
            .unwrap_or_else(|| "cached".to_string()),
        profile.model_id,
        profile.model.arch,
        profile.model.layers,
        profile.model.head_count_kv,
        profile.model.quant,
        profile.model.size_bytes / (1024 * 1024),
        profile.engine_version,
        if profile.engine_binary.is_empty() {
            String::new()
        } else {
            format!(" ({})", profile.engine_binary)
        },
        profile.measured,
        profile.mode,
        profile.protocol.warmup,
        profile.protocol.reps,
    );
    out.push_str(&format!(
        "host {} · {} cores · {} MB ram{} · budget {} MB\n",
        profile.host.cpu_model,
        profile.host.cores,
        profile.host.ram_total_mb,
        if profile.host.unified {
            " (unified)"
        } else {
            ""
        },
        tune::memory_budget_mb(&profile.host),
    ));
    out.push_str(&format!(
        "fastest-usable  {}{}\nbalanced        {}{}\nmax-context     {}{}\n",
        profile.fastest_usable.label(),
        point_suffix(&profile.frontier, &profile.fastest_usable),
        profile.balanced.label(),
        point_suffix(&profile.frontier, &profile.balanced),
        profile.max_context.label(),
        point_suffix(&profile.frontier, &profile.max_context),
    ));
    out.push_str(&format!(
        "frontier {} points · fallbacks {} · failsafes {} · outcomes {}\ncached {}{} · applied {}\n",
        profile.frontier.len(),
        profile.fallbacks.len(),
        profile.failsafes.len(),
        profile.outcomes.len(),
        path.map(|path| path.display().to_string())
            .unwrap_or_else(|| "cached".to_string()),
        if reused { " (reused, not re-measured)" } else { "" },
        applied,
    ));
    Ok(out)
}

/// The point suffix of a Pareto knob set when it is on the frontier: its measured speed.
fn point_suffix(frontier: &[tune::Point], knobs: &tune::Knobs) -> String {
    frontier
        .iter()
        .find(|point| &point.knobs == knobs)
        .map(|point| {
            format!(
                " · {:.1} tok/s (spread {:.2})",
                point.mean_tok_s, point.spread
            )
        })
        .unwrap_or_default()
}

fn profiles_list(json: bool) -> Result<String, CodexError> {
    let profiles = tune::load_profiles();
    if json {
        let items: Vec<JsonValue> = profiles
            .iter()
            .map(|profile| {
                json!({
                    "key": profile.key,
                    "model": profile.model_id,
                    "measured": profile.measured,
                    "mode": profile.mode,
                    "fastest_usable": profile.fastest_usable,
                    "created": profile.created,
                })
            })
            .collect();
        return print_json(&json!({"count": items.len(), "profiles": items}));
    }
    if profiles.is_empty() {
        return Ok("no tuning profiles cached\n".to_string());
    }
    let mut out = String::from("KEY  MODEL  MEASURED  FASTEST\n");
    for profile in &profiles {
        out.push_str(&format!(
            "{}  {}  {}  {}\n",
            profile.key,
            profile.model_id,
            profile.measured,
            profile.fastest_usable.label()
        ));
    }
    Ok(out)
}

fn profiles_show(key: &str, json: bool) -> Result<String, CodexError> {
    let profiles = tune::load_profiles();
    let Some(profile) = profiles
        .iter()
        .find(|profile| profile.key == key)
        .or_else(|| profiles.iter().find(|profile| profile.key.starts_with(key)))
    else {
        return Err(coded(ModelError::unavailable(format!(
            "no tuning profile `{key}` (hint: codex models profiles list)"
        ))));
    };
    if json {
        return print_json(&tune::profile_json(profile));
    }
    let mut out = format!(
        "profile {}\nmodel {} ({}, {}, {} layers, {} KV heads, {} MB)\nengine {} ({})\nmeasured {} (mode {}, warmup {}, reps {})\nhost {} · {} cores · {} MB{}\n",
        profile.key,
        profile.model_id,
        profile.model.arch,
        profile.model.quant,
        profile.model.layers,
        profile.model.head_count_kv,
        profile.model.size_bytes / (1024 * 1024),
        profile.engine_version,
        if profile.engine_binary.is_empty() {
            "none"
        } else {
            profile.engine_binary.as_str()
        },
        profile.measured,
        profile.mode,
        profile.protocol.warmup,
        profile.protocol.reps,
        profile.host.cpu_model,
        profile.host.cores,
        profile.host.ram_total_mb,
        if profile.host.unified {
            " (unified)"
        } else {
            ""
        },
    );
    out.push_str(&format!(
        "fastest-usable  {}{}\nbalanced        {}{}\nmax-context     {}{}\n",
        profile.fastest_usable.label(),
        point_suffix(&profile.frontier, &profile.fastest_usable),
        profile.balanced.label(),
        point_suffix(&profile.frontier, &profile.balanced),
        profile.max_context.label(),
        point_suffix(&profile.frontier, &profile.max_context),
    ));
    out.push_str(&format!("frontier ({} points)\n", profile.frontier.len()));
    for point in &profile.frontier {
        out.push_str(&format!(
            "  ctx {} · {:.1} tok/s (spread {:.2}) · {} MB · {}\n",
            point.ctx,
            point.mean_tok_s,
            point.spread,
            point.estimate_mb,
            point.knobs.label()
        ));
    }
    out.push_str("fallbacks\n");
    for fallback in &profile.fallbacks {
        out.push_str(&format!(
            "  {} → {} ({})\n",
            fallback.knob, fallback.to, fallback.reason
        ));
    }
    out.push_str("failsafes\n");
    for (index, step) in profile.failsafes.iter().enumerate() {
        out.push_str(&format!("  {}. {}\n", index + 1, step));
    }
    if !profile.outcomes.is_empty() {
        out.push_str("outcomes (recorded, not failures)\n");
        for outcome in &profile.outcomes {
            out.push_str(&format!(
                "  {} — {}: {}{}\n",
                outcome.knobs,
                outcome.outcome,
                outcome.reason,
                outcome
                    .fallback
                    .as_deref()
                    .map(|fallback| format!(" (fallback: {fallback})"))
                    .unwrap_or_default()
            ));
        }
    }
    Ok(out)
}

/// `codex models caps <id> [--json]` (T217 / ORD-213): the measured MODEL_CAPS record of one
/// model — each cap a value with its provenance (host, engine version, model hash, time), read
/// from `<state>/models/caps/<id>.json` (written by `eval/caps/probe_caps.py` from measurements
/// on this host). The stored model hash is checked against the file on disk.
fn run_caps(id: &str, json: bool) -> Result<String, CodexError> {
    let caps =
        codex_models::caps::load(id).map_err(|message| coded(ModelError::validation(message)))?;
    let Some(caps) = caps else {
        let where_ = codex_models::caps::caps_file(id)
            .map(|path| path.display().to_string())
            .unwrap_or_else(|error| error);
        return Err(coded(ModelError::validation(format!(
            "E_NOT_MEASURED: no MODEL_CAPS record for `{id}` ({where_}); run eval/caps/probe_caps.py"
        ))));
    };
    let hash_ok = codex_models::caps::verify_hash(&caps).unwrap_or(false);
    if json {
        let mut value = serde_json::to_value(&caps).map_err(|error| {
            coded(ModelError::validation(format!(
                "cannot serialize caps: {error}"
            )))
        })?;
        value["provenance_verified"] = json!(hash_ok);
        return print_json(&value);
    }
    let mut out = String::new();
    out.push_str(&format!(
        "MODEL_CAPS  {}  variant {}  quant {}  arch {}\n",
        caps.model,
        caps.variant.as_deref().unwrap_or("-"),
        caps.quant,
        caps.arch
    ));
    out.push_str(&format!(
        "file        {}  ({} bytes)\n",
        caps.model_file, caps.size_bytes
    ));
    out.push_str(&format!(
        "provenance  host {}  engine {}  model {}  at {}\n",
        caps.provenance.host,
        caps.provenance.engine,
        caps.provenance.model_hash,
        caps.provenance.measured_at
    ));
    out.push_str(&format!(
        "hash        {}\n",
        if hash_ok {
            "matches the file on disk"
        } else {
            "STALE: the file on disk hashes differently (re-run the probe)"
        }
    ));
    for (name, cap) in &caps.caps {
        out.push_str(&format!(
            "  {:<16} {}  [probe: {}]\n",
            name, cap.value, cap.probe
        ));
        if let Some(note) = &cap.note {
            out.push_str(&format!("      note: {note}\n"));
        }
    }
    Ok(out)
}

fn run_paths(json: bool) -> Result<String, CodexError> {
    let root = codex_models::root::resolve_root_env();
    let subdir = root.root.join(codex_models::MODEL_SUBDIR);
    let (embedder_dir, found) = if subdir.join(codex_models::MODEL_FILE).is_file() {
        (subdir, true)
    } else if root.root.join(codex_models::MODEL_FILE).is_file() {
        (root.root.clone(), true)
    } else {
        (root.root.join(codex_models::MODEL_SUBDIR), false)
    };
    let state = domain::state_dir().join("models");
    let config_sets_dir = codex_models::config_models_dir(&|name| std::env::var(name).ok());
    if json {
        return print_json(&json!({
            "weights": {
                "path": root.root.to_string_lossy(),
                "source": root.source.label(),
                "source_kind": root.source.kind(),
                "exists": root.exists,
            },
            "embedder": {
                "path": embedder_dir.to_string_lossy(),
                "found": found,
                "model": embedder_dir.join(codex_models::MODEL_FILE).to_string_lossy(),
            },
            "state": {"path": state.to_string_lossy(), "exists": state.is_dir()},
            "default": {
                "path": root.default_root.to_string_lossy(),
                "exists": root.default_root.is_dir(),
            },
            "config": {
                "file": root.config_file.as_ref().map(|p| p.to_string_lossy().to_string()),
                "sets_models_dir": config_sets_dir.is_some(),
            },
        }));
    }
    let mut out = String::new();
    out.push_str(&format!(
        "weights   {}  ({})  {}\n",
        root.root.display(),
        root.source.label(),
        if root.exists { "exists" } else { "missing" }
    ));
    out.push_str(&format!(
        "embedder  {}  {}\n",
        embedder_dir.display(),
        if found {
            "model.onnx found"
        } else {
            "model.onnx not found"
        }
    ));
    out.push_str(&format!(
        "state     {}  {}\n",
        state.display(),
        if state.is_dir() { "exists" } else { "missing" }
    ));
    out.push_str(&format!(
        "default   {}  {}\n",
        root.default_root.display(),
        if root.default_root.is_dir() {
            "exists"
        } else {
            "missing"
        }
    ));
    match (&root.config_file, &config_sets_dir) {
        (Some(file), Some(dir)) => out.push_str(&format!(
            "config    {}  (models.dir = {})\n",
            file.display(),
            dir
        )),
        (Some(file), None) => out.push_str(&format!(
            "config    {}  (models.dir unset)\n",
            file.display()
        )),
        (None, _) => out.push_str("config    (not located: HOME and CODEX_HOME unset)\n"),
    }
    Ok(out)
}

/// Canonicalise a path even when its tail does not exist: the deepest existing ancestor is
/// canonicalised and the remaining components appended (so `/var/...` and `/private/var/...`
/// compare equal on macOS).
fn canonical_lenient(path: &std::path::Path) -> std::path::PathBuf {
    let mut base = path.to_path_buf();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(canon) = std::fs::canonicalize(&base) {
            let mut out = canon;
            for part in tail.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match (base.file_name(), base.parent()) {
            (Some(name), Some(parent)) => {
                tail.push(name.to_os_string());
                base = parent.to_path_buf();
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// `codex models relocate <dir> [--copy|--move] [--yes] [--fallback]`: copy the artefacts, verify
/// every file by sha256, write the manifest, switch `models.dir`; `--move --yes` then prunes the
/// old root once the copy verified (T206).
fn run_relocate(
    dir: &str,
    move_mode: bool,
    yes: bool,
    fallback: bool,
    json: bool,
) -> Result<String, CodexError> {
    let current = codex_models::root::resolve_root_env();
    let from = current.root.clone();
    if !from.is_dir() {
        return Err(coded(ModelError::unavailable(format!(
            "the current models root `{}` does not exist (source {}); nothing to relocate",
            from.display(),
            current.source.label()
        ))));
    }
    let to = if let Some(rest) = dir.strip_prefix("~/") {
        std::env::var("HOME")
            .map(|home| std::path::PathBuf::from(home).join(rest))
            .unwrap_or_else(|_| std::path::PathBuf::from(dir))
    } else {
        std::path::PathBuf::from(dir)
    };
    let from_canon = canonical_lenient(&from);
    let to_canon = canonical_lenient(&to);
    if from_canon == to_canon {
        return Err(coded(ModelError::validation(format!(
            "`{}` is the current models root; nothing to relocate",
            to.display()
        ))));
    }
    if to_canon.starts_with(&from_canon) || from_canon.starts_with(&to_canon) {
        return Err(coded(ModelError::validation(format!(
            "`{}` and the current root `{}` are nested; pick a directory outside it",
            to.display(),
            from.display()
        ))));
    }
    if move_mode && !yes {
        return Err(coded(ModelError::validation(
            "`codex models relocate --move` prunes the old root: re-run with --yes",
        )));
    }
    let report = codex_models::relocate::copy_verified(&from, &to).map_err(coded)?;
    let config_path = set_models_dir(Some(&to.display().to_string()))?;
    // the switch must leave a readable root behind
    let readable = to.is_dir() && std::fs::read_dir(&to).is_ok();
    let mut note = String::new();
    let mut fell_back = false;
    if !readable {
        if fallback {
            set_models_dir(None)?;
            fell_back = true;
            note = format!(
                "the target `{}` is not a readable directory; --fallback kept the default root `{}`",
                to.display(),
                current.default_root.display()
            );
        } else {
            return Err(coded(ModelError::unavailable(format!(
                "the models root `{}` is not a readable directory after the switch (re-run with --fallback to keep the default root `{}`)",
                to.display(),
                current.default_root.display()
            ))));
        }
    }
    let mut pruned: Vec<String> = Vec::new();
    let mut pruned_bytes = 0u64;
    if move_mode && readable {
        let manifest = codex_models::relocate::load_manifest(&to).ok_or_else(|| {
            coded(ModelError::verify(format!(
                "no manifest at `{}` after the copy; the old root was not pruned",
                to.join(codex_models::MANIFEST_NAME).display()
            )))
        })?;
        let prune = codex_models::relocate::prune_root(&from, &manifest);
        pruned = prune.removed;
        pruned_bytes = prune.bytes;
    }
    if current.source.kind() == "env" && !fell_back {
        note = format!(
            "note: {} is set and wins over the config; the copy and the config write stand, but the env still names `{}`",
            current.source.label(),
            from.display()
        );
    }
    if json {
        return print_json(&json!({
            "from": from.to_string_lossy(),
            "to": to.to_string_lossy(),
            "mode": if move_mode { "move" } else { "copy" },
            "files": report.files.len(),
            "bytes": report.bytes,
            "skipped": report.skipped,
            "verified": true,
            "manifest": to.join(codex_models::MANIFEST_NAME).to_string_lossy(),
            "config": config_path.to_string_lossy(),
            "fallback": fell_back,
            "pruned": pruned,
            "pruned_bytes": pruned_bytes,
            "note": note,
        }));
    }
    let mut out = String::new();
    out.push_str(&format!(
        "relocated {} files ({} bytes) {} → {}\n",
        report.files.len(),
        report.bytes,
        from.display(),
        to.display()
    ));
    out.push_str(&format!(
        "  verified: sha256 of every file matches the source{}; manifest {}\n",
        if report.skipped.is_empty() {
            String::new()
        } else {
            format!(" ({} already present, identical)", report.skipped.len())
        },
        to.join(codex_models::MANIFEST_NAME).display()
    ));
    out.push_str(&format!(
        "  config:   models.dir = {} ({})\n",
        to.display(),
        config_path.display()
    ));
    if move_mode {
        out.push_str(&format!(
            "  pruned:   {} files ({} bytes) from {}\n",
            pruned.len(),
            pruned_bytes,
            from.display()
        ));
    } else {
        out.push_str(&format!(
            "  the old copy in {} was kept (--move --yes prunes it once verified)\n",
            from.display()
        ));
    }
    if !note.is_empty() {
        out.push_str(&format!("  {note}\n"));
    }
    Ok(out)
}

/// `codex models verify [--json]`: hash the configured root against its manifest; exit 1 when a
/// file is missing or changed.
fn run_verify(json: bool) -> (Result<String, CodexError>, u8) {
    let root = codex_models::root::resolve_root_env();
    let report = codex_models::relocate::verify_root(&root.root);
    let exit = u8::from(!report.ok);
    if json {
        return (
            print_json(&json!({
                "root": report.root.to_string_lossy(),
                "source": root.source.label(),
                "manifest": report.manifest,
                "ok": report.ok,
                "files": report.files,
                "bytes": report.bytes,
                "missing": report.missing,
                "changed": report.changed,
                "extra": report.extra,
                "error": report.error,
            })),
            exit,
        );
    }
    let mut out = String::new();
    if let Some(error) = &report.error {
        out.push_str(&format!(
            "models verify {}: {error}\n",
            report.root.display()
        ));
        return (Err(coded(ModelError::verify(error.clone()))), exit);
    }
    out.push_str(&format!(
        "models verify {}: {} {} ({} files, {} bytes)\n",
        report.root.display(),
        if report.ok { "verified" } else { "FAILED" },
        root.source.label(),
        report.files,
        report.bytes
    ));
    for path in &report.missing {
        out.push_str(&format!("  missing: {path}\n"));
    }
    for path in &report.changed {
        out.push_str(&format!("  changed: {path}\n"));
    }
    for path in &report.extra {
        out.push_str(&format!("  extra:   {path}\n"));
    }
    (Ok(out), exit)
}

/// `codex models prune --yes`: remove the stale copy in the default root when the configured root
/// verifies against its manifest.
fn run_prune(yes: bool, json: bool) -> Result<String, CodexError> {
    require_grant("prune", yes)?;
    let root = codex_models::root::resolve_root_env();
    if root.source.kind() == "default" {
        return Err(coded(ModelError::validation(format!(
            "the configured root `{}` IS the default root; nothing to prune",
            root.root.display()
        ))));
    }
    let report = codex_models::relocate::verify_root(&root.root);
    if !report.ok {
        return Err(coded(ModelError::verify(format!(
            "the configured root `{}` does not verify ({} missing, {} changed{}) — refusing to prune",
            root.root.display(),
            report.missing.len(),
            report.changed.len(),
            report
                .error
                .as_ref()
                .map(|e| format!(": {e}"))
                .unwrap_or_default()
        ))));
    }
    let Some(manifest) = codex_models::relocate::load_manifest(&root.root) else {
        return Err(coded(ModelError::verify(format!(
            "no manifest at `{}` — refusing to prune",
            root.root.join(codex_models::MANIFEST_NAME).display()
        ))));
    };
    let default = root.default_root.clone();
    if !default.is_dir() {
        if json {
            return print_json(&json!({
                "root": root.root.to_string_lossy(),
                "stale_root": default.to_string_lossy(),
                "removed": [],
                "bytes": 0,
                "note": "the default root does not exist; nothing to prune",
            }));
        }
        return Ok(format!(
            "models prune: the default root `{}` does not exist; nothing to prune\n",
            default.display()
        ));
    }
    let default_canon = std::fs::canonicalize(&default).unwrap_or_else(|_| default.clone());
    let live_canon = std::fs::canonicalize(&root.root).unwrap_or_else(|_| root.root.clone());
    if default_canon == live_canon {
        return Err(coded(ModelError::validation(
            "the default root and the configured root are the same directory; nothing to prune",
        )));
    }
    let prune = codex_models::relocate::prune_root(&default, &manifest);
    if json {
        return print_json(&json!({
            "root": root.root.to_string_lossy(),
            "stale_root": default.to_string_lossy(),
            "removed": prune.removed,
            "bytes": prune.bytes,
            "kept": prune.kept.iter().map(|(path, why)| json!({"path": path, "reason": why})).collect::<Vec<_>>(),
        }));
    }
    let mut out = String::new();
    out.push_str(&format!(
        "pruned {} stale files ({} bytes) from the default root {} (the verified copy in {} stays)\n",
        prune.removed.len(),
        prune.bytes,
        default.display(),
        root.root.display()
    ));
    for (path, why) in &prune.kept {
        out.push_str(&format!("  kept: {path} ({why})\n"));
    }
    Ok(out)
}

/// `codex models fetch <id> [--from <dir>]`: restore the artefacts matching an id into the
/// configured root from a source root (default: the default root), verified by sha256.
fn run_fetch(id: &str, from: Option<&str>, json: bool) -> Result<String, CodexError> {
    let root = codex_models::root::resolve_root_env();
    let source = match from {
        Some(dir) => std::path::PathBuf::from(dir),
        None => root.default_root.clone(),
    };
    let live_canon = std::fs::canonicalize(&root.root).unwrap_or_else(|_| root.root.clone());
    let source_canon = std::fs::canonicalize(&source).unwrap_or_else(|_| source.clone());
    if live_canon == source_canon {
        return Err(coded(ModelError::validation(format!(
            "the source root `{}` is the configured root itself; give --from <dir>",
            source.display()
        ))));
    }
    let report = codex_models::relocate::fetch_into(&root.root, &source, id).map_err(coded)?;
    if json {
        return print_json(&json!({
            "id": id,
            "root": root.root.to_string_lossy(),
            "from": source.to_string_lossy(),
            "files": report.files.iter().map(|row| json!({"path": row.path, "bytes": row.bytes, "sha256": row.sha256})).collect::<Vec<_>>(),
            "bytes": report.bytes,
        }));
    }
    let mut out = String::new();
    out.push_str(&format!(
        "fetched {} files ({} bytes) for `{id}` from {} → {}\n",
        report.files.len(),
        report.bytes,
        source.display(),
        root.root.display()
    ));
    for row in &report.files {
        out.push_str(&format!("  {} ({} bytes)\n", row.path, row.bytes));
    }
    Ok(out)
}

/// Run `codex models …`.
pub(crate) fn run_models(cmd: codex_client::cli::ModelsCommand) -> Result<String, CodexError> {
    use codex_client::cli::ModelsCommand;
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
        ModelsCommand::Tune {
            id,
            measure,
            model_file,
            engine,
            quick,
            full,
            apply,
            bench,
            json,
        } => {
            let Some(model_file) = model_file else {
                if measure {
                    return Err(coded(ModelError::validation(
                        "`--measure` is the measured tuner (part 2): it needs --model-file <gguf> (and --engine <bin>); the derived profile needs none",
                    )));
                }
                if engine.is_some() || apply || bench {
                    return Err(coded(ModelError::validation(
                        "the general tuner needs --model-file <gguf> (the derived profile needs none)",
                    )));
                }
                return tune_derived(&id, json);
            };
            tune_general(
                &id,
                &model_file,
                engine.as_deref(),
                quick,
                full,
                apply,
                bench,
                json,
            )
        }
        ModelsCommand::Profiles { command } => match command {
            ProfilesCommand::List { json } => profiles_list(json),
            ProfilesCommand::Show { key, json } => profiles_show(&key, json),
        },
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
            engine,
            model_file,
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
            let produced = match (engine, model_file) {
                (Some(binary), Some(model_file)) => {
                    let spec = codex_models::gate::EngineSpec {
                        binary,
                        model_file,
                        ctx: 8192,
                        n_predict: 1024,
                    };
                    codex_models::gate::run_task_engine(&id, row, &spec).map_err(coded)?
                }
                (None, None) => codex_models::gate::run_task(&id, row).map_err(coded)?,
                _ => {
                    return Err(coded(ModelError::validation(
                        "a real-model run needs both --engine <bin> and --model-file <gguf>",
                    )));
                }
            };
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
        ModelsCommand::Paths { json } => run_paths(json),
        ModelsCommand::Caps { id, json } => run_caps(&id, json),
        ModelsCommand::Relocate {
            dir,
            copy: _,
            move_mode,
            yes,
            fallback,
            json,
        } => run_relocate(&dir, move_mode, yes, fallback, json),
        ModelsCommand::Verify { json } => {
            // reached only when the caller bypasses `run_models_with_code`: exit code 0 here
            run_verify(json).0
        }
        ModelsCommand::Prune { yes, json } => run_prune(yes, json),
        ModelsCommand::Fetch { id, from, json } => run_fetch(&id, from.as_deref(), json),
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
            let mut record = json!({
                "id": id,
                "variant": variant,
                "class": class,
                "functions": functions,
                "enlisted": enlisted,
                "stub": true,
                "weights_travel": false,
                "at": codex_netnode::now(),
            });
            // the tuning profile adopted for this model (T213): served when it was measured for the
            // live host fingerprint, with its fallback chain beside the record
            let host = domain::host_facts();
            if let Some(profile) = tune::applied_profile(&id, &host) {
                record["profile"] = json!({
                    "key": profile.key,
                    "measured": profile.measured,
                    "fastest_usable": profile.fastest_usable,
                    "balanced": profile.balanced,
                    "max_context": profile.max_context,
                    "fallbacks": profile.fallbacks,
                    "failsafes": profile.failsafes,
                });
            }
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
