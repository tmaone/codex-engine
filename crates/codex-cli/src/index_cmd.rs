//! `codex index rebuild|status` (T122, M2-DoR D7; §25.4).
//!
//! Host collection for M2 is bounded and best-effort: fish `config.fish` + `conf.d/*.fish`,
//! `fn.user.*` through the config-home registry, the process environment and `PATH` binaries.
//! Absent sources are skipped, never errors. A skipped config/fn file prints one warning line on
//! stderr (the command still exits 0 if the build succeeds). Errors follow the CLI convention:
//! `CODE: message` on stderr with exit 1.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use codex_index::{
    BinSource, ConfigFileSource, EnvSource, FnSource, IndexLayout, IndexNode, NodeSource,
    SourceDiagnostic, build_index,
};
use codex_lang::config_home_from_env;
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

/// Maximum number of fish config files (config.fish + conf.d files) collected.
pub(crate) const HOST_FISH_FILES_MAX: usize = 64;
/// Maximum number of `fn.user.*` nodes collected from the registry.
pub(crate) const HOST_FN_MAX: usize = 1024;
/// Maximum number of environment variables collected.
pub(crate) const HOST_ENV_MAX: usize = 512;
/// Maximum number of PATH directories scanned for binary names.
pub(crate) const HOST_PATH_DIRS_MAX: usize = 32;
/// Maximum number of binary names collected.
pub(crate) const HOST_BIN_MAX: usize = 512;
/// Hard cap on the total collected host nodes (sorted by cell path before truncating).
pub(crate) const HOST_NODE_TOTAL_MAX: usize = 4096;

/// Run `codex index rebuild [--json]`.
pub(crate) fn run_rebuild(json: bool) -> Result<String, CodexError> {
    let layout = IndexLayout::require_from_env()?;
    let nodes = collect_host_nodes();
    let stats = build_index(&layout, &nodes)?;
    if json {
        let mut out = serde_json::to_string(&stats).map_err(|error| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("cannot serialise the index stats: {error}"),
            ))
        })?;
        out.push('\n');
        return Ok(out);
    }
    let mut domain_counts: BTreeMap<String, usize> = BTreeMap::new();
    for node in &nodes {
        let domain = codex_index::schema::domain_of(&node.cell_path);
        if !domain.is_empty() {
            *domain_counts.entry(domain).or_insert(0) += 1;
        }
    }
    let mut out = format!(
        "indexed {} nodes ({} secret) → {}\n",
        stats.nodes,
        stats.secret_nodes,
        layout.index_root().display()
    );
    out.push_str("domains:");
    if domain_counts.is_empty() {
        out.push_str(" none");
    } else {
        for (domain, count) in &domain_counts {
            out.push_str(&format!(" {domain}={count}"));
        }
    }
    out.push('\n');
    Ok(out)
}

/// Run `codex index status [--json]`.
pub(crate) fn run_status(json: bool) -> Result<String, CodexError> {
    let layout = IndexLayout::require_from_env()?;
    let meta = layout.read_meta()?;
    if json {
        let mut out = serde_json::to_string(&meta).map_err(|error| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("cannot serialise the index metadata: {error}"),
            ))
        })?;
        out.push('\n');
        return Ok(out);
    }
    let embed_model = match &meta.embed_model {
        Some(model) => format!("{} dim={} quant={}", model.id, model.dim, model.quant),
        None => "null".to_string(),
    };
    let dict_len = match codex_index::PathDictionary::read(&layout.dict_path()) {
        Ok(dictionary) => dictionary.len(),
        Err(_) => meta.counts.dict_len,
    };
    Ok(format!(
        "built_at: {}\nschema_version: {}\nchunker_version: {}\ntantivy_version: {}\n\
         embed_model: {}\nnodes: {}\nsecret_nodes: {}\ndomains: {}\ndict_len: {}\n",
        meta.built_at,
        meta.schema_version,
        meta.chunker_version,
        meta.tantivy_version,
        embed_model,
        meta.counts.nodes,
        meta.counts.secret_nodes,
        meta.counts.domains,
        dict_len
    ))
}

/// Run `codex switches derive [--limit N] [--json]` (T136; §8.6).
pub(crate) fn run_switches_derive(limit: usize, json: bool) -> Result<String, CodexError> {
    let store = codex_graph::SwitchStore::discover();
    let index = store.derive_and_cache(Some(limit))?;
    if json {
        let mut out = serde_json::to_string(&index).map_err(|error| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("cannot serialise the switches index: {error}"),
            ))
        })?;
        out.push('\n');
        return Ok(out);
    }
    let mut out = format!(
        "derived {} of {} top binaries ({} effective) → {}\n",
        index.bins.len(),
        index.top.len(),
        index.effective.len(),
        store
            .cache_path()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(no cache dir)".to_string())
    );
    if let Some(reason) = &index.reason {
        out.push_str(&format!("reason: {reason}\n"));
    }
    out.push_str(&format!("effective: {}\n", index.effective.join(" ")));
    if !index.missing.is_empty() {
        out.push_str("skipped:\n");
        for (name, why) in &index.missing {
            out.push_str(&format!("  {name}: {why}\n"));
        }
    }
    Ok(out)
}

/// Run `codex switches list [--json]`: the recorded top list and effective set.
pub(crate) fn run_switches_list(json: bool) -> Result<String, CodexError> {
    let store = codex_graph::SwitchStore::discover();
    let index = store.load_or_derive()?;
    if json {
        let mut out = serde_json::to_string(&index).map_err(|error| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("cannot serialise the switches index: {error}"),
            ))
        })?;
        out.push('\n');
        return Ok(out);
    }
    let mut out = format!(
        "top ({}) = {}\neffective ({}) = {}\n",
        index.top.len(),
        index.top.join(" "),
        index.effective.len(),
        index.effective.join(" ")
    );
    for name in &index.effective {
        if let Some(table) = index.table(name) {
            out.push_str(&format!(
                "  bin.{name}: {} switches ({} — {})\n",
                table.switches.len(),
                table.origin,
                table.help
            ));
        }
    }
    if let Some(reason) = &index.reason {
        out.push_str(&format!("reason: {reason}\n"));
    }
    Ok(out)
}

fn collect_host_nodes() -> Vec<IndexNode> {
    let mut nodes: Vec<IndexNode> = Vec::new();

    // Fish config: `$XDG_CONFIG_HOME/fish` else `~/.config/fish`, bounded to config.fish plus
    // sorted conf.d/*.fish.
    if let Some(fish_dir) = fish_config_dir() {
        let mut files: Vec<PathBuf> = Vec::new();
        let main = fish_dir.join("config.fish");
        if main.is_file() {
            files.push(main);
        }
        let conf_d = fish_dir.join("conf.d");
        if conf_d.is_dir()
            && let Ok(entries) = fs::read_dir(&conf_d)
        {
            let mut conf_files: Vec<PathBuf> = entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| {
                    path.is_file()
                        && path
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("fish"))
                })
                .collect();
            conf_files.sort();
            let remaining = HOST_FISH_FILES_MAX.saturating_sub(files.len());
            files.extend(conf_files.into_iter().take(remaining));
        }
        if !files.is_empty() {
            let source = ConfigFileSource::new(files);
            warn_diagnostics(source.diagnostics());
            nodes.extend(source.nodes());
        }
    }

    // fn.user.* registry through the config home.
    if let Some(config_home) = config_home_from_env() {
        let source = FnSource::new(&config_home);
        warn_diagnostics(source.diagnostics());
        let mut fn_nodes = source.nodes();
        fn_nodes.truncate(HOST_FN_MAX);
        nodes.extend(fn_nodes);
    }

    // Process environment (sorted by key, capped; non-UTF-8 entries are skipped).
    let mut pairs: Vec<(String, String)> = std::env::vars_os()
        .filter_map(
            |(key, value)| match (key.into_string(), value.into_string()) {
                (Ok(key), Ok(value)) => Some((key, value)),
                _ => None,
            },
        )
        .filter(|(key, _)| !codex_proto::is_runtime_env_key(key))
        .collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    pairs.truncate(HOST_ENV_MAX);
    if !pairs.is_empty() {
        nodes.extend(EnvSource::from_map(&pairs).nodes());
    }

    // Binaries from PATH (bounded directories and names, sorted names).
    let binaries = collect_bin_names();
    if !binaries.is_empty() {
        nodes.extend(BinSource::from_names(binaries).nodes());
    }

    nodes.sort_by(|a, b| a.cell_path.cmp(&b.cell_path));
    nodes.truncate(HOST_NODE_TOTAL_MAX);
    nodes
}

fn fish_config_dir() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(xdg).join("fish"));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".config").join("fish"))
}

fn collect_bin_names() -> Vec<String> {
    let Some(path) = std::env::var_os("PATH") else {
        return Vec::new();
    };
    let mut names: BTreeSet<String> = BTreeSet::new();
    for dir in std::env::split_paths(&path).take(HOST_PATH_DIRS_MAX) {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if !is_executable_file(&entry_path) {
                continue;
            }
            if let Some(name) = entry_path.file_name().and_then(|name| name.to_str())
                && !name.is_empty()
            {
                names.insert(name.to_string());
            }
        }
    }
    names.into_iter().take(HOST_BIN_MAX).collect()
}

fn is_executable_file(path: &Path) -> bool {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(_) => return false,
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn warn_diagnostics(diagnostics: &[SourceDiagnostic]) {
    if diagnostics.is_empty() {
        return;
    }
    let mut stderr = std::io::stderr().lock();
    for diagnostic in diagnostics {
        let _ = writeln!(
            stderr,
            "warning: skipped {}: {}",
            diagnostic.file.display(),
            diagnostic.message
        );
    }
}
