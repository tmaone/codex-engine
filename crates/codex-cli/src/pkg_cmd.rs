//! `codex pkg catalog|count|refresh [--json]` and the `pkg.*@count/@refreshed` get-cell
//! normalization (§13.1, §13.5; M8.0-DoR D5; ORD-143).

use codex_pkg::{HostRunner, Manager, Store, refresh};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::json;

use crate::cli::PkgCommand;
use crate::render::finish;

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn parse_manager(text: &str) -> Result<Manager, CodexError> {
    Manager::parse(text).ok_or_else(|| {
        validation(format!(
            "unknown package manager `{text}`; expected one of brew, nix, debian, arch, alpine"
        ))
    })
}

/// Rewrite the CLI spellings `pkg.<mgr>.catalog@count` and `pkg.<mgr>@refreshed` into the
/// resolver's key paths; other cells are unchanged.
pub(crate) fn normalize_get_cell(cell: &str) -> String {
    if let Some(prefix) = cell.strip_suffix(".catalog@count")
        && prefix
            .strip_prefix("pkg.")
            .is_some_and(|manager| !manager.is_empty() && !manager.contains('.'))
    {
        return format!("{prefix}.catalog.count");
    }
    if let Some(prefix) = cell.strip_suffix("@refreshed")
        && prefix
            .strip_prefix("pkg.")
            .is_some_and(|manager| !manager.is_empty() && !manager.contains('.'))
    {
        return format!("{prefix}.refreshed");
    }
    cell.to_string()
}

/// Run `codex pkg <catalog|count|refresh>`.
pub(crate) fn run(command: PkgCommand) -> Result<String, CodexError> {
    match command {
        PkgCommand::Catalog {
            manager,
            name,
            json: json_output,
        } => run_catalog(&manager, &name, json_output),
        PkgCommand::Count {
            manager,
            json: json_output,
        } => run_count(&manager, json_output),
        PkgCommand::Refresh {
            manager,
            json: json_output,
        } => run_refresh(manager.as_deref(), json_output),
    }
}

fn run_catalog(manager_text: &str, name: &str, json_output: bool) -> Result<String, CodexError> {
    let manager = parse_manager(manager_text)?;
    let store = Store::from_env()?;
    let catalogue = store.catalogue(manager)?;
    let Some(record) = catalogue.find(name) else {
        return Err(CodexError::NotFound {
            path: format!("pkg.{}.catalog.{name}", manager.as_str()),
            candidates: catalogue.candidates(name, 5),
        });
    };
    if json_output {
        let value = serde_json::to_value(record)
            .map_err(|error| validation(format!("cannot encode package record: {error}")))?;
        return Ok(finish(&value, false));
    }
    let mut out = format!("{} {}\n{}\n", record.name, record.version, record.summary);
    if let Some(homepage) = &record.homepage {
        out.push_str(&format!("homepage: {homepage}\n"));
    }
    if !record.licence.is_empty() {
        out.push_str(&format!("licence: {}\n", record.licence.join(", ")));
    }
    if !record.deps.is_empty() {
        out.push_str(&format!("deps: {}\n", record.deps.join(", ")));
    }
    if let Some(main_program) = &record.main_program {
        out.push_str(&format!("main_program: {main_program}\n"));
    }
    if record.deprecated {
        out.push_str("deprecated: true\n");
    }
    out.push_str(&format!("source: {}\n", catalogue.source));
    Ok(out)
}

fn run_count(manager_text: &str, json_output: bool) -> Result<String, CodexError> {
    let manager = parse_manager(manager_text)?;
    let store = Store::from_env()?;
    let catalogue = store.catalogue(manager)?;
    if json_output {
        let value = json!({
            "manager": manager.as_str(),
            "count": catalogue.count(),
            "source": catalogue.source,
            "refreshed_at": catalogue.refreshed_at,
            "from_store": catalogue.from_store,
        });
        return Ok(finish(&value, false));
    }
    Ok(format!(
        "{}: {} ({})\n",
        manager.as_str(),
        catalogue.count(),
        catalogue.source
    ))
}

fn run_refresh(manager_text: Option<&str>, json_output: bool) -> Result<String, CodexError> {
    let manager = match manager_text {
        Some(text) => Some(parse_manager(text)?),
        None => None,
    };
    let store = Store::from_env()?;
    let runner = HostRunner::new(store.cache_root());
    let report = refresh(&store, &runner, manager)?;
    if json_output {
        let value = serde_json::to_value(&report)
            .map_err(|error| validation(format!("cannot encode refresh report: {error}")))?;
        return Ok(finish(&value, false));
    }
    let mut out = format!(
        "refreshed_at: {}\ncache: {}\n",
        report.refreshed_at, report.cache_root
    );
    for item in &report.managers {
        out.push_str(&format!(
            "{}: {} count={} elapsed_ms={}",
            item.manager, item.status, item.count, item.elapsed_ms
        ));
        if let Some(source) = &item.source {
            out.push_str(&format!(" source={source}"));
        }
        if let Some(reason) = &item.reason {
            out.push_str(&format!(" reason={reason}"));
        }
        out.push('\n');
    }
    Ok(out)
}
