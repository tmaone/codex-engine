//! T185 (ORD-181) Convergence E — the dev/package surface seams: `dev.files` resolves against
//! the graph root (not the process cwd), `dev.lsp.installed` resolves the server path or a
//! reason, `codex machine devenv baseline --plan` lists the rows (report-only by D328),
//! `pkg.search.<term>` runs the manager's own search cached with a typed failure when no manager
//! is on PATH, providers carry `resolved`, `bin.<cmd>.env.<NAME>` serves the card, and
//! `env.<NAME>@doc/@values` fall back to the deterministic `--help` probe with a content-hash
//! cache.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn codex_in(
    cwd: &Path,
    home: &Path,
    path: &str,
    args: &[&str],
    envs: &[(&str, &str)],
) -> (bool, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
    command
        .args(args)
        .current_dir(cwd)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", path)
        .env_remove("CODEX_NET_PUBLIC_PROBE");
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().expect("run codex");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn script(dir: &Path, name: &str, body: &str) {
    std::fs::create_dir_all(dir).expect("mkdir");
    let path = dir.join(name);
    std::fs::write(&path, body).expect("write script");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("bad json: {error}\n{text}"))
}

#[test]
fn dev_files_views_resolve_against_the_graph_root_not_the_cwd() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = std::fs::canonicalize(dir.path()).expect("canonical");
    let work = home.join("work");
    let other = home.join("other");
    std::fs::create_dir_all(&work).expect("work");
    std::fs::create_dir_all(&other).expect("other");
    std::fs::write(home.join("README.md"), "# Title\n[ref](other.md)\n").expect("readme");
    let path = "/usr/bin:/bin";

    // the same relative path resolves to the same file from two different cwds
    let (ok, out, err) = codex_in(
        &work,
        &home,
        path,
        &["graph", "get", "dev.files.\"README.md\"", "--json"],
        &[],
    );
    assert!(ok, "from work: {err}");
    let a = json(&out);
    let (ok, out, err) = codex_in(
        &other,
        &home,
        path,
        &["graph", "get", "dev.files.\"README.md\"", "--json"],
        &[],
    );
    assert!(ok, "from other: {err}");
    let b = json(&out);
    assert_eq!(a["value"], b["value"], "the view is cwd-independent");
    assert_eq!(a["value"]["file"].as_str(), Some("README.md"));
    assert_eq!(a["value"]["type"].as_str(), Some("md"));
    assert_eq!(
        a["value"]["values"]["headings"][0]["text"].as_str(),
        Some("Title")
    );
    assert_eq!(
        a["value"]["values"]["links"][0]["url"].as_str(),
        Some("other.md")
    );

    // an absolute path is unchanged
    let absolute = format!("dev.files.\"{}\".links", home.join("README.md").display());
    let (ok, out, err) = codex_in(
        &other,
        &home,
        path,
        &["graph", "get", &absolute, "--json"],
        &[],
    );
    assert!(ok, "absolute: {err}");
    let links = json(&out);
    assert_eq!(links["value"][0]["url"].as_str(), Some("other.md"));

    // an absent path is the typed absence with the reason naming the graph root
    let (ok, _out, err) = codex_in(
        &work,
        &home,
        path,
        &["graph", "get", "dev.files.\"NOPE.md\"", "--json"],
        &[],
    );
    assert!(!ok);
    assert!(err.contains("E_NOT_FOUND"), "{err}");
    assert!(
        err.contains("cannot read NOPE.md relative to the graph root"),
        "{err}"
    );

    // the types view names the MIME types and their view fields
    let (ok, out, err) = codex_in(
        &work,
        &home,
        path,
        &[
            "graph",
            "get",
            "dev.files.types.\"text/markdown\"",
            "--json",
        ],
        &[],
    );
    assert!(ok, "types: {err}");
    let types = json(&out);
    assert_eq!(types["value"]["type"].as_str(), Some("md"));
}

#[test]
fn dev_lsp_installed_resolves_through_the_declared_server_id_and_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = std::fs::canonicalize(dir.path()).expect("canonical");
    let bin = home.join("bin");
    script(&bin, "clangd", "#!/bin/sh\nexit 0\n");
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let (ok, out, err) = codex_in(
        &home,
        &home,
        &path,
        &["graph", "get", "dev.lsp.installed", "--json"],
        &[],
    );
    assert!(ok, "lsp installed: {err}");
    let value = json(&out);
    let servers = value["value"]["servers"].as_array().expect("servers");
    let c = servers
        .iter()
        .find(|row| row["lang"].as_str() == Some("c"))
        .expect("the c row");
    assert_eq!(c["server"].as_str(), Some("clangd"));
    assert_eq!(
        c["resolved"].as_str(),
        Some(bin.join("clangd").display().to_string().as_str()),
        "the resolved path: {c}"
    );
    assert!(c["reason"].is_null());
    // an absent server resolves to null with a reason
    let absent = servers
        .iter()
        .find(|row| row["resolved"].is_null() && row["reason"].is_string())
        .expect("one absent server");
    assert!(
        absent["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("not on PATH") || reason.contains("file-named")),
        "{absent}"
    );
}

#[test]
fn devenv_baseline_plan_lists_rows_and_yes_is_refused_by_decision() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path();
    let (ok, out, err) = codex_in(
        home,
        home,
        "/usr/bin:/bin",
        &["machine", "devenv", "baseline", "--plan", "--json"],
        &[],
    );
    assert!(ok, "baseline plan: {err}");
    let plan = json(&out);
    let rows = plan["rows"].as_array().expect("rows");
    assert!(!rows.is_empty(), "the baseline has rows: {plan}");
    for row in rows {
        assert!(row["manager"].is_string(), "{row}");
        assert!(row["argv"].is_array(), "{row}");
        assert!(
            matches!(row["elevation"].as_str(), Some("sudo") | Some("prompt")),
            "{row}"
        );
    }
    assert_eq!(plan["dry_run"].as_bool(), Some(true));
    assert!(plan["decided"].as_str().unwrap_or("").contains("D328"));

    // --yes is refused: report-only by decision D328
    let (ok, _out, err) = codex_in(
        home,
        home,
        "/usr/bin:/bin",
        &["machine", "devenv", "baseline", "--yes"],
        &[],
    );
    assert!(!ok, "--yes is refused");
    assert!(
        err.contains("D328") && err.contains("report-only"),
        "the refusal names the decision: {err}"
    );
}

#[test]
fn pkg_search_returns_manager_rows_cached_and_a_typed_failure_when_absent() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path();
    let bin = home.join("bin");
    script(
        &bin,
        "brew",
        "#!/bin/sh\nif [ \"$1\" = \"search\" ]; then echo zzfoo; echo zzfbaz; exit 0; fi\nexit 1\n",
    );
    let with_brew = format!("{}:/usr/bin:/bin", bin.display());
    let (ok, out, err) = codex_in(
        home,
        home,
        &with_brew,
        &["graph", "get", "pkg.search.zzf", "--json"],
        &[],
    );
    assert!(ok, "pkg.search with brew: {err}");
    let first = json(&out);
    let hits = first["value"]["hits"].as_array().expect("hits");
    let names: Vec<&str> = hits.iter().filter_map(|hit| hit["name"].as_str()).collect();
    assert!(
        names.contains(&"zzfoo") && names.contains(&"zzfbaz"),
        "{names:?}"
    );
    let brew_row = hits
        .iter()
        .find(|hit| hit["manager"].as_str() == Some("brew"))
        .expect("a brew row");
    assert_eq!(brew_row["source"].as_str(), Some("brew search zzf"));

    // cached: the manager gone from PATH, the answer still comes from the cache
    let (ok, out, err) = codex_in(
        home,
        home,
        "/usr/bin:/bin",
        &["graph", "get", "pkg.search.zzf", "--json"],
        &[],
    );
    assert!(ok, "pkg.search from cache: {err}");
    let cached = json(&out);
    let hits = cached["value"]["hits"].as_array().expect("hits");
    let cached_row = hits
        .iter()
        .find(|hit| hit["manager"].as_str() == Some("brew"))
        .expect("the cached brew row");
    assert_eq!(cached_row["cached"].as_bool(), Some(true), "{cached_row}");
    assert!(
        home.join("state/pkg/search-brew-zzf.json").is_file(),
        "the cache file lives under the state dir"
    );

    // no manager on PATH and no catalogue hit: the typed failure
    let (ok, _out, err) = codex_in(
        home,
        home,
        "/usr/bin:/bin",
        &["graph", "get", "pkg.search.qqqznothing", "--json"],
        &[],
    );
    assert!(!ok);
    assert!(err.contains("E_NOT_FOUND"), "{err}");
    assert!(err.contains("no package manager on PATH"), "{err}");
}

#[test]
fn providers_carry_resolved_bin_env_serves_the_card_and_env_doc_probes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = std::fs::canonicalize(dir.path()).expect("canonical");
    let bin = home.join("bin");
    script(
        &bin,
        "zzenv",
        "#!/bin/sh\necho 'zzenv -- help'\necho '  ZZENV_MODE  the zz environment mode; one of: fast, slow'\nexit 0\n",
    );
    let path = format!("{}:/usr/bin:/bin", bin.display());

    // providers carry @resolved: a path when on PATH, null with a reason otherwise
    let (ok, out, err) = codex_in(
        &home,
        &home,
        &path,
        &[
            "graph",
            "get",
            "toolchain.darwin-arm64-brew@capabilities",
            "--json",
        ],
        &[],
    );
    assert!(ok, "capabilities: {err}");
    let caps = json(&out);
    let mut resolved_paths = 0;
    let mut unresolved = 0;
    for group in caps["facets"]["capabilities"].as_array().expect("groups") {
        for provider in group["providers"].as_array().into_iter().flatten() {
            assert!(
                provider.get("resolved").is_some(),
                "resolved key: {provider}"
            );
            if provider["resolved"].is_string() {
                resolved_paths += 1;
            } else {
                unresolved += 1;
                assert!(
                    provider["reason"].is_string(),
                    "reason when null: {provider}"
                );
            }
        }
    }
    assert!(
        resolved_paths > 0,
        "some provider resolves on /usr/bin:/bin"
    );
    assert!(unresolved > 0, "some provider is absent");
    assert!(resolved_paths + unresolved > 0, "providers were listed");

    // bin.<cmd>.env list and bin.<cmd>.env.<NAME> from the card
    let (ok, out, err) = codex_in(
        &home,
        &home,
        &path,
        &["graph", "get", "bin.git.env", "--json"],
        &[],
    );
    assert!(ok, "bin.git.env: {err}");
    let env_list = json(&out);
    let vars: Vec<&str> = env_list["value"]["vars"]
        .as_array()
        .expect("vars")
        .iter()
        .filter_map(|var| var.as_str())
        .collect();
    assert!(vars.contains(&"GIT_DIR"), "{vars:?}");
    let (ok, out, err) = codex_in(
        &home,
        &home,
        &path,
        &["graph", "get", "bin.git.env.GIT_DIR@doc,@values", "--json"],
        &[],
    );
    assert!(ok, "bin.git.env.GIT_DIR: {err}");
    let git_dir = json(&out);
    assert!(
        git_dir["facets"]["doc"]
            .as_str()
            .is_some_and(|doc| doc.contains("repository")),
        "{git_dir}"
    );
    assert!(
        git_dir["facets"]["values"].is_null(),
        "the card declares no values"
    );

    // env.<NAME>@doc/@values through the deterministic --help probe (content-hash cached)
    let (ok, out, err) = codex_in(
        &home,
        &home,
        &path,
        &["graph", "get", "env.ZZENV_MODE@doc,@values", "--json"],
        &[("ZZENV_MODE", "fast")],
    );
    assert!(ok, "env.ZZENV_MODE: {err}");
    let probed = json(&out);
    assert_eq!(
        probed["facets"]["doc"].as_str(),
        Some("the zz environment mode; one of: fast, slow")
    );
    assert_eq!(
        probed["facets"]["values"],
        serde_json::json!(["fast", "slow"])
    );
    assert!(
        home.join("state/cards/env-zzenv_mode.json").is_file(),
        "the probe result is cached with its content hash"
    );

    // an unprobeable name: null with the reason
    let (ok, out, err) = codex_in(
        &home,
        &home,
        &path,
        &["graph", "get", "env.ZZENV_NOPE@doc", "--json"],
        &[("ZZENV_NOPE", "1")],
    );
    assert!(ok, "unprobeable is not an error: {err}");
    let none = json(&out);
    assert!(none["facets"]["doc"].is_null(), "{none}");
    assert!(
        none["facets"]["desc"]
            .as_str()
            .is_some_and(|reason| reason.contains("does not mention `ZZENV_NOPE`")),
        "{none}"
    );
}
