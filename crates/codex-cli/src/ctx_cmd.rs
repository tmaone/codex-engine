//! The `ctx` verbs (§7.10 C8, R37; ORD-135): `codex cd`, `pushd`, `popd`, `import`,
//! and the read-only `codex context`. Each mutating verb persists `<state>/session.json` and
//! prints the new state line (`ctx.loc = …` or `ctx.aliases.<name> = …`).

use std::collections::BTreeMap;

use codex_graph::{SessionState, SessionStore, cd, import, popd, pushd};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

fn store() -> SessionStore {
    SessionStore::discover()
}

fn load() -> Result<(SessionStore, SessionState), CodexError> {
    let store = store();
    let state = store.load()?;
    Ok((store, state))
}

/// `codex cd <loc>`.
pub(crate) fn run_cd(target: Option<&str>) -> Result<String, CodexError> {
    let (store, mut state) = load()?;
    cd(&store, &mut state, target)?;
    store.save(&state)?;
    Ok(format!("ctx.loc = {}\n", state.loc))
}

/// `codex pushd <loc>`.
pub(crate) fn run_pushd(target: &str) -> Result<String, CodexError> {
    let (store, mut state) = load()?;
    pushd(&store, &mut state, target)?;
    store.save(&state)?;
    Ok(format!("ctx.loc = {}\n", state.loc))
}

/// `codex popd`.
pub(crate) fn run_popd() -> Result<String, CodexError> {
    let (store, mut state) = load()?;
    popd(&store, &mut state)?;
    store.save(&state)?;
    Ok(format!("ctx.loc = {}\n", state.loc))
}

/// `codex import <cell path> [as <alias>]`.
pub(crate) fn run_import(
    cell: &str,
    as_kw: Option<&str>,
    alias: Option<&str>,
) -> Result<String, CodexError> {
    let alias_arg = match (as_kw, alias) {
        (None, None) => None,
        (Some("as"), Some(alias)) => Some(alias),
        _ => {
            return Err(CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::Parse,
                    "import expects `<cell path>` or `<cell path> as <alias>`",
                )
                .with_hint("codex import <cell path> [as <alias>]"),
            ));
        }
    };
    let (store, mut state) = load()?;
    let bound = import(&store, &mut state, cell, alias_arg)?;
    store.save(&state)?;
    let target = state.aliases.get(&bound).cloned().unwrap_or_default();
    Ok(format!("ctx.aliases.{bound} = {target}\n"))
}

/// `codex context [--json]`: read-only cwd/loc/prev/stack/aliases/imports/history.
pub(crate) fn run_context(json: bool) -> Result<String, CodexError> {
    let (store, state) = load()?;
    let user_aliases = store.user_aliases()?;
    let mut aliases: BTreeMap<String, (String, &'static str)> = BTreeMap::new();
    for (name, target) in &user_aliases {
        aliases.insert(name.clone(), (target.clone(), "user"));
    }
    for (name, target) in &state.aliases {
        aliases.insert(name.clone(), (target.clone(), "session"));
    }
    if json {
        let aliases_json: serde_json::Map<String, serde_json::Value> = aliases
            .iter()
            .map(|(name, (target, scope))| {
                (
                    name.clone(),
                    serde_json::json!({"target": target, "scope": scope}),
                )
            })
            .collect();
        let imports_json: serde_json::Map<String, serde_json::Value> = state
            .imports
            .iter()
            .map(|(name, target)| {
                (
                    name.clone(),
                    serde_json::json!({"target": target, "scope": "session", "import": true}),
                )
            })
            .collect();
        let object = serde_json::json!({
            "cwd": state.cwd,
            "loc": state.loc,
            "prev": state.prev,
            "stack": state.stack,
            "aliases": aliases_json,
            "imports": imports_json,
            "history": state.history,
        });
        let mut text = serde_json::to_string(&object).map_err(|err| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("cannot encode the context: {err}"),
            ))
        })?;
        text.push('\n');
        return Ok(text);
    }
    let mut out = String::new();
    out.push_str(&format!("cwd = {}\n", state.cwd));
    out.push_str(&format!("loc = {}\n", state.loc));
    out.push_str(&format!(
        "prev = {}\n",
        state.prev.as_deref().unwrap_or("(none)")
    ));
    out.push_str(&format!("stack = [{}]\n", state.stack.join(", ")));
    out.push_str(&format!("aliases = {}\n", aliases.len()));
    for (name, (target, scope)) in &aliases {
        out.push_str(&format!("  {name} [{scope}] = {target}\n"));
    }
    out.push_str(&format!("imports = {}\n", state.imports.len()));
    for (name, target) in &state.imports {
        out.push_str(&format!("  {name} [import] = {target}\n"));
    }
    out.push_str(&format!("history = {}\n", state.history.len()));
    for entry in &state.history {
        out.push_str(&format!("  {}  {}  {}\n", entry.ts, entry.via, entry.path));
    }
    Ok(out)
}
