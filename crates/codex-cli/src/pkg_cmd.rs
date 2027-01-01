//! `codex pkg catalog|count|refresh|sweep|options|counter-offer|candidates|classify [--json]` and the `pkg.*@count/@refreshed` get-cell
//! normalization (§13.1, §13.5; M8.0-DoR D5; ORD-143).

use codex_pkg::{HostRunner, Manager, Store, capability, classify, nix, refresh};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::json;

use crate::cli::PkgCommand;
use codex_client::display::finish;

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

/// Rewrite the CLI spellings `pkg.<mgr>.catalog@count`, `pkg.<mgr>@refreshed` and
/// `capability.<cat>@candidates` into the resolver's key paths; other cells are unchanged.
pub(crate) fn normalize_get_cell(cell: &str) -> String {
    if let Some(category) = cell
        .strip_suffix("@candidates")
        .and_then(|cell| cell.strip_prefix("capability."))
        && !category.is_empty()
    {
        return format!("capability.{category}.candidates");
    }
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
    if cell == "pkg.default" {
        return "pkg.default".to_string();
    }
    cell.to_string()
}

/// Run `codex pkg <catalog|count|refresh|sweep|options|counter-offer|candidates|classify>`.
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
        PkgCommand::Sweep { json: json_output } => run_sweep(json_output),
        PkgCommand::Options {
            module,
            ingest,
            json: json_output,
        } => run_options(&module, ingest, json_output),
        PkgCommand::CounterOffer {
            name,
            manager,
            json: json_output,
        } => run_counter_offer(&name, manager.as_deref(), json_output),
        PkgCommand::Candidates {
            capability,
            manager,
            limit,
            json: json_output,
        } => run_candidates(&capability, manager.as_deref(), limit, json_output),
        PkgCommand::Classify {
            text,
            record,
            json: json_output,
        } => run_classify(&text, &record, json_output),
        PkgCommand::Search {
            query,
            manager,
            limit,
            json: json_output,
        } => run_search(&query, manager.as_deref(), limit, json_output),
        PkgCommand::Default { json: json_output } => run_default(json_output),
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
    let mut record = record.clone();
    let _ = classify::apply_categories(&mut record);
    if json_output {
        let value = serde_json::to_value(&record)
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
    if !record.categories.is_empty() {
        out.push_str(&format!("categories: {}\n", record.categories.join(", ")));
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

fn run_sweep(json_output: bool) -> Result<String, CodexError> {
    let store = Store::from_env()?;
    let runner = nix::SweepRunner::new(store.cache_root());
    let report = runner
        .run()
        .map_err(|error| validation(format!("nix sweep: {error}")))?;
    if json_output {
        let value = serde_json::to_value(&report)
            .map_err(|error| validation(format!("cannot encode sweep report: {error}")))?;
        return Ok(finish(&value, false));
    }
    let mut out = format!(
        "sweep: {} count={} elapsed_ms={} platform={} nixpkgs_rev={}\n",
        if report.ok { "ok" } else { "failed" },
        report.count,
        report.elapsed_ms,
        report.platform,
        report.nixpkgs_rev
    );
    if let Some(error) = report.error {
        out.push_str(&format!("error: {error}\n"));
    }
    Ok(out)
}

fn run_options(
    modules: &[std::path::PathBuf],
    ingest: bool,
    json_output: bool,
) -> Result<String, CodexError> {
    let records = if modules.is_empty() {
        let parser = nix::OptionParser::new(None);
        parser
            .parse()
            .map_err(|error| validation(format!("parse options: {error}")))?
    } else {
        codex_pkg::parse_option_modules(modules)
            .map_err(|error| validation(format!("parse option modules: {error}")))?
    };
    let mut ingested: Option<usize> = None;
    if ingest {
        let store = Store::from_env()?;
        let written = codex_pkg::ingest_option_records(store.cache_root(), &records)
            .map_err(|error| validation(format!("ingest options: {error}")))?;
        ingested = Some(written);
    }
    if json_output {
        let value = serde_json::to_value(&records)
            .map_err(|error| validation(format!("cannot encode options: {error}")))?;
        return Ok(finish(&value, false));
    }
    let mut out = match ingested {
        Some(written) => format!("options: {} records ({written} ingested)\n", records.len()),
        None => format!("options: {} records\n", records.len()),
    };
    for record in &records {
        out.push_str(&format!("{}: type={}", record.path, record.option_type));
        if let Some(desc) = &record.description {
            out.push_str(&format!(" desc={}", desc));
        }
        if let Some(source) = &record.option_source {
            out.push_str(&format!(" source={}", source));
        }
        out.push('\n');
    }
    Ok(out)
}

fn run_counter_offer(
    name: &str,
    manager_text: Option<&str>,
    json_output: bool,
) -> Result<String, CodexError> {
    let manager = match manager_text {
        Some(text) => parse_manager(text)?,
        None => Manager::Brew,
    };
    let store = Store::from_env()?;
    let offer = nix::CounterOffer::check(&store, manager, name)
        .map_err(|error| validation(format!("counter-offer check: {error}")))?;
    if json_output {
        let value = match offer {
            Some(offer) => serde_json::to_value(&offer),
            None => serde_json::to_value(serde_json::Value::Null),
        }
        .map_err(|error| validation(format!("cannot encode counter-offer: {error}")))?;
        return Ok(finish(&value, false));
    }
    match offer {
        Some(offer) => {
            let mut out = format!(
                "counter-offer: {} (from {}) -> nix attr: {}\n",
                offer.query, offer.from_manager, offer.nix_attr
            );
            out.push_str(&format!("evidence: {}\n", offer.evidence));
            if let Some(record) = offer.nix_record {
                out.push_str(&format!(
                    "nix record: {} {} (deprecated: {})\n",
                    record.name, record.version, record.deprecated
                ));
            }
            Ok(out)
        }
        None => Ok("no counter-offer (package not in Nix or not found in manager)\n".to_string()),
    }
}

fn run_candidates(
    capability_id: &str,
    manager_text: Option<&str>,
    limit: Option<usize>,
    json_output: bool,
) -> Result<String, CodexError> {
    let manager = match manager_text {
        Some(text) => Some(parse_manager(text)?),
        None => None,
    };
    let store = Store::from_env()?;
    let list = capability::candidates(&store, capability_id, manager, limit)?;
    if json_output {
        let value = serde_json::to_value(&list)
            .map_err(|error| validation(format!("cannot encode candidates: {error}")))?;
        return Ok(finish(&value, false));
    }
    let mut out = format!(
        "{}\n",
        capability::candidates_heading(capability_id, manager)
    );
    for (index, candidate) in list.iter().enumerate() {
        out.push_str(&format!(
            "{}. {} ({}) {} score={:.6}\n",
            index + 1,
            candidate.name,
            candidate.manager,
            candidate.version,
            candidate.score
        ));
        if !candidate.pros.is_empty() {
            out.push_str(&format!("   pros: {}\n", candidate.pros.join("; ")));
        }
        if !candidate.cons.is_empty() {
            out.push_str(&format!("   cons: {}\n", candidate.cons.join("; ")));
        }
        out.push_str(&format!("   {}\n", candidate.explanation));
    }
    Ok(out)
}

fn record_from_spec(spec: &[String]) -> Result<codex_pkg::CatalogueRecord, CodexError> {
    let (manager_text, name) = match spec {
        [one] => one
            .split_once(':')
            .ok_or_else(|| validation("--record expects <manager>:<name> or two arguments"))?,
        [manager, name] => (manager.as_str(), name.as_str()),
        _ => {
            return Err(validation(
                "--record expects <manager>:<name> or two arguments",
            ));
        }
    };
    let manager = parse_manager(manager_text)?;
    let store = Store::from_env()?;
    let catalogue = store.catalogue(manager)?;
    catalogue
        .find(name)
        .cloned()
        .ok_or_else(|| CodexError::NotFound {
            path: format!("pkg.{}.catalog.{name}", manager.as_str()),
            candidates: catalogue.candidates(name, 5),
        })
}

fn run_classify(
    words: &[String],
    record_spec: &[String],
    json_output: bool,
) -> Result<String, CodexError> {
    let classification = if !record_spec.is_empty() {
        if !words.is_empty() {
            return Err(validation(
                "classify takes either text or --record, not both",
            ));
        }
        let mut record = record_from_spec(record_spec)?;
        classify::apply_categories(&mut record)
    } else if !words.is_empty() {
        classify::classify(&words.join(" "))
    } else {
        return Err(validation(
            "classify needs text or --record <manager>:<name>",
        ));
    };
    if json_output {
        let value = serde_json::to_value(&classification)
            .map_err(|error| validation(format!("cannot encode classification: {error}")))?;
        return Ok(finish(&value, false));
    }
    if classification.categories.is_empty() {
        return Ok("categories: (none)\n".to_string());
    }
    let mut out = String::new();
    for category in &classification.categories {
        let terms = classification
            .evidence
            .get(category)
            .map(|terms| terms.join(", "))
            .unwrap_or_default();
        out.push_str(&format!("{category}: {terms}\n"));
    }
    Ok(out)
}

fn run_search(
    query: &str,
    manager_text: Option<&str>,
    limit: Option<usize>,
    json_output: bool,
) -> Result<String, CodexError> {
    let manager = match manager_text {
        Some(text) => Some(parse_manager(text)?),
        None => None,
    };
    let store = Store::from_env()?;
    let request = codex_pkg::SearchRequest {
        query: query.to_string(),
        manager,
        limit,
    };
    let response = codex_pkg::search(&store, &request)?;
    if json_output {
        let value = serde_json::to_value(&response)
            .map_err(|error| validation(format!("cannot encode search response: {error}")))?;
        return Ok(finish(&value, false));
    }
    let default = codex_pkg::DefaultManager::detect();
    let mut out = format!(
        "searched: {} — default: {} ({})\n",
        response.searched_managers.join(", "),
        default.as_manager().as_str(),
        default.label()
    );
    for (idx, candidate) in response.candidates.iter().enumerate() {
        out.push_str(&format!(
            "{}. {} ({}) {} score={:.6}\n",
            idx + 1,
            candidate.name,
            candidate.manager,
            candidate.version,
            candidate.score
        ));
        out.push_str(&format!("   {}\n", candidate.explanation));
    }
    if response.total_hits > response.candidates.len() {
        out.push_str(&format!(
            "... {} more hit(s) (limit {})\n",
            response.total_hits - response.candidates.len(),
            request.limit()
        ));
    }
    Ok(out)
}

fn run_default(json_output: bool) -> Result<String, CodexError> {
    let store = Store::from_env()?;
    let default_cell = codex_pkg::DefaultManagerCell::from_store(&store);
    if json_output {
        let value = serde_json::to_value(&default_cell)
            .map_err(|error| validation(format!("cannot encode default: {error}")))?;
        return Ok(finish(&value, false));
    }
    Ok(format!(
        "default: {} ({}) available: {}\n",
        default_cell.manager, default_cell.label, default_cell.available
    ))
}
