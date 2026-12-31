//! T179 convergence C — the small carried seams: the gate adapter registry (zsh/bash/env with
//! history and rollback), on-demand runner execution in `act run`, the `@chain`/`@doc`/`@values`
//! facets through the graph, `config env unset` through the gate, `@providers` on toolchains and
//! `dash` through the bash adapter.

use std::path::{Path, PathBuf};
use std::process::Command;

fn codex(home: &Path, path: &str, args: &[&str]) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_codex"))
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", path)
        .env("RIPGREP_CONFIG_PATH", "/tmp/rg.conf")
        .output()
        .expect("run codex");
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
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
}

fn history_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".jsonl"))
            {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

#[test]
fn zsh_bash_and_env_writes_go_through_the_gate_with_history_and_rollback() {
    let home = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(home.path().join(".config/codex")).expect("config home");
    let zshrc = home.path().join(".zshrc");
    let zsh_original = "# zsh rc\nexport PATH=\"/usr/bin:/bin\"\n";
    std::fs::write(&zshrc, zsh_original).expect("zshrc");
    let bashrc = home.path().join(".bashrc");
    let bash_original = "export EDITOR=vi\n";
    std::fs::write(&bashrc, bash_original).expect("bashrc");
    let env_dir = home.path().join("environment.d");
    std::fs::create_dir_all(&env_dir).expect("env dir");
    let conf = env_dir.join("50-codex.conf");
    let conf_original = "# user env\nFOO=1\n";
    std::fs::write(&conf, conf_original).expect("conf");
    let path = "/usr/bin:/bin";

    // zsh: append to PATH, recorded in the state history, rollback restores byte-exact
    let (ok, out, err) = codex(
        home.path(),
        path,
        &[
            "graph",
            "set",
            "config.\"~/.zshrc\".PATH",
            "+=",
            "\"/opt/bin\"",
        ],
    );
    assert!(ok, "zsh set: {out}\n{err}");
    assert!(out.contains("committed: config.\"~/.zshrc\".PATH"), "{out}");
    let edited = std::fs::read_to_string(&zshrc).expect("zshrc");
    assert_ne!(edited, zsh_original);
    assert!(
        !history_files(&home.path().join("state")).is_empty(),
        "a .codex-state history entry exists"
    );
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "rollback", "config.\"~/.zshrc\".PATH"],
    );
    assert!(ok, "zsh rollback: {out}\n{err}");
    assert_eq!(
        std::fs::read_to_string(&zshrc).expect("zshrc"),
        zsh_original
    );

    // bash: same path, its own adapter, history and rollback
    let before = history_files(&home.path().join("state")).len();
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "set", "shell.bash.config.EDITOR", "=", "\"nano\""],
    );
    assert!(ok, "bash set: {out}\n{err}");
    assert_eq!(
        std::fs::read_to_string(&bashrc).expect("bashrc"),
        "export EDITOR=nano\n"
    );
    assert!(history_files(&home.path().join("state")).len() > before);
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "rollback", "shell.bash.config.EDITOR"],
    );
    assert!(ok, "bash rollback: {out}\n{err}");
    assert_eq!(
        std::fs::read_to_string(&bashrc).expect("bashrc"),
        bash_original
    );

    // a removed statement takes its whole line (the result hash is over the spliced bytes) and
    // the bytes come back to the original
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "set", "shell.bash.config.PAGER", "=", "\"less\""],
    );
    assert!(ok, "bash add PAGER: {out}\n{err}");
    assert!(
        std::fs::read_to_string(&bashrc)
            .expect("bashrc")
            .contains("PAGER=less"),
        "PAGER added"
    );
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "set", "shell.bash.config.PAGER", "-=", "\"less\""],
    );
    assert!(ok, "bash remove PAGER: {out}\n{err}");
    assert!(
        out.contains("anchor shell_statement_remove `PAGER`"),
        "{out}"
    );
    assert_eq!(
        std::fs::read_to_string(&bashrc).expect("bashrc"),
        bash_original
    );

    // ENV surface: consent rule, then history and rollback
    let addr = format!("config.\"{}\".FOO", conf.display());
    let (ok, _, err) = codex(home.path(), path, &["graph", "set", &addr, "=", "\"2\""]);
    assert!(!ok);
    assert!(err.contains("--allow-outside-state"), "{err}");
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "set", &addr, "=", "\"2\"", "--allow-outside-state"],
    );
    assert!(ok, "env set: {out}\n{err}");
    assert_eq!(
        std::fs::read_to_string(&conf).expect("conf"),
        "# user env\nFOO=2\n"
    );
    let (ok, out, err) = codex(home.path(), path, &["graph", "rollback", &addr]);
    assert!(ok, "env rollback: {out}\n{err}");
    assert_eq!(std::fs::read_to_string(&conf).expect("conf"), conf_original);
}

#[test]
fn act_run_executes_the_on_demand_install_step_behind_the_write_grant() {
    let home = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(home.path().join(".config/codex")).expect("config home");
    let bin = home.path().join("bin");
    let marker = home.path().join("nix-ran");
    script(
        &bin,
        "nix",
        &format!("#!/bin/sh\necho ran >> \"{}\"\nexit 0\n", marker.display()),
    );
    let path = bin.display().to_string();

    // the plan names the on-demand runner (nix present, no package manager, rsync absent)
    let (ok, out, err) = codex(home.path(), &path, &["act", "plan", "install rsync"]);
    assert!(ok, "plan: {out}\n{err}");
    assert!(
        out.contains("ensure `rsync` on demand via nix run (rsync)"),
        "{out}"
    );
    assert!(out.contains("nix run nixpkgs#rsync -c"), "{out}");

    // without the write grant the run is refused with a typed error and nothing spawns
    let (ok, out, err) = codex(home.path(), &path, &["act", "run", "install rsync"]);
    assert!(!ok, "expected a refusal: {out}\n{err}");
    assert!(err.contains("E_GRANT_DENIED"), "{err}");
    assert!(!marker.exists(), "no runner spawned without the grant");

    // dry-run: the step is shown as deferred, nothing spawns
    let (ok, out, err) = codex(
        home.path(),
        &path,
        &["act", "run", "install rsync", "--dry-run", "--json"],
    );
    assert!(ok, "dry-run: {out}\n{err}");
    let dry: serde_json::Value = serde_json::from_str(out.trim()).expect("dry json");
    let steps = dry["steps"].as_array().expect("steps");
    let step = steps
        .iter()
        .find(|step| step.get("runner").is_some())
        .expect("runner step in the dry-run");
    assert_eq!(step["runner"], "nix");
    assert_eq!(step["state"], "deferred");
    assert_eq!(
        step["argv"],
        serde_json::json!(["nix", "run", "nixpkgs#rsync", "-c"])
    );
    assert!(!marker.exists(), "a dry-run spawns nothing");

    // with --yes the runner executes and the report records runner, argv and exit
    let (ok, out, err) = codex(
        home.path(),
        &path,
        &["act", "run", "install rsync", "--yes", "--json"],
    );
    assert!(ok, "granted run: {out}\n{err}");
    let record: serde_json::Value = serde_json::from_str(out.trim()).expect("record json");
    let steps = record["outcome"]["steps"]
        .as_array()
        .expect("outcome steps");
    let step = steps
        .iter()
        .find(|step| step.get("runner").is_some())
        .expect("runner step in the report");
    assert_eq!(step["runner"], "nix");
    assert_eq!(step["op"], "ensure");
    assert_eq!(step["state"], "ok");
    assert_eq!(step["exit"], 0);
    assert_eq!(
        step["argv"],
        serde_json::json!(["nix", "run", "nixpkgs#rsync", "-c"])
    );
    assert!(marker.exists(), "the runner spawned");

    // a failing runner is a typed step failure, never a panic
    script(&bin, "nix", "#!/bin/sh\necho boom >&2\nexit 3\n");
    let (_, out, err) = codex(
        home.path(),
        &path,
        &["act", "run", "install jq", "--yes", "--json"],
    );
    let record: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|_| panic!("record json: {out}\n{err}"));
    assert_eq!(record["outcome"]["ok"], false, "{record}");
    let steps = record["outcome"]["steps"].as_array().expect("steps");
    let step = steps
        .iter()
        .find(|step| step.get("runner").is_some())
        .expect("runner step");
    assert_eq!(step["ok"], false);
    assert_eq!(step["exit"], 3);
    assert!(
        step["error"].as_str().is_some_and(|e| e.contains("E_EXEC")),
        "{step}"
    );
}

#[test]
fn chain_doc_and_values_facets_resolve_through_the_graph() {
    let home = tempfile::tempdir().expect("tempdir");
    let path = "/usr/bin:/bin";

    // @chain on env.PATH: the plane chain rows
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "get", "env.PATH@chain", "--json"],
    );
    assert!(ok, "@chain: {out}\n{err}");
    let value: serde_json::Value = serde_json::from_str(out.trim()).expect("json");
    let chain = value["facets"]["chain"].as_array().expect("chain facet");
    assert!(!chain.is_empty(), "{value}");
    assert!(chain.iter().any(|row| row["effective"] == true), "{value}");
    assert!(chain.iter().any(|row| row["plane"] == "system"), "{value}");
    assert!(
        chain
            .iter()
            .any(|row| row["value"].as_str() == Some("/usr/bin:/bin")),
        "{value}"
    );

    // @doc on a variable the curated cards document
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "get", "env.RIPGREP_CONFIG_PATH@doc", "--json"],
    );
    assert!(ok, "@doc: {out}\n{err}");
    let value: serde_json::Value = serde_json::from_str(out.trim()).expect("json");
    assert!(
        value["facets"]["doc"]
            .as_str()
            .is_some_and(|doc| !doc.is_empty()),
        "{value}"
    );

    // @values on a variable without a card: null with a reason, not an error (exit 0)
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "get", "env.PATH@values", "--json"],
    );
    assert!(ok, "@values: {out}\n{err}");
    let value: serde_json::Value = serde_json::from_str(out.trim()).expect("json");
    assert!(value["facets"]["values"].is_null(), "{value}");
    let desc = value["facets"]["desc"].as_str().unwrap_or("");
    assert!(desc.contains("discovery card"), "{value}");

    // a cell that has no such facet: null facet + reason, not an error
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "get", "shell.default@chain", "--json"],
    );
    assert!(ok, "@chain on shell.default: {out}\n{err}");
    let value: serde_json::Value = serde_json::from_str(out.trim()).expect("json");
    assert!(value["facets"]["chain"].is_null(), "{value}");
}

#[test]
fn config_env_unset_removes_the_line_through_the_gate_and_rollback_restores_it() {
    let home = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(home.path().join(".config/codex")).expect("config home");
    let bashrc = home.path().join(".bashrc");
    let original = "export EDITOR=vi\nexport PAGER=less\n";
    std::fs::write(&bashrc, original).expect("bashrc");
    let file_arg = bashrc.display().to_string();
    let root_arg = home.path().display().to_string();
    let path = "/usr/bin:/bin";

    // dry-run: the plan, nothing written
    let (ok, out, err) = codex(
        home.path(),
        path,
        &[
            "config",
            "env",
            "unset",
            "PAGER",
            "--file",
            &file_arg,
            "--root",
            &root_arg,
            "--dry-run",
        ],
    );
    assert!(ok, "dry-run: {out}\n{err}");
    assert!(out.contains("adapter: bash"), "{out}");
    assert!(out.contains("nothing was written"), "{out}");
    assert_eq!(std::fs::read_to_string(&bashrc).expect("bashrc"), original);

    // --yes: the line is removed through the gate, with a history entry
    let (ok, out, err) = codex(
        home.path(),
        path,
        &[
            "config", "env", "unset", "PAGER", "--file", &file_arg, "--root", &root_arg, "--yes",
        ],
    );
    assert!(ok, "unset: {out}\n{err}");
    assert!(out.contains("committed:"), "{out}");
    assert_eq!(
        std::fs::read_to_string(&bashrc).expect("bashrc"),
        "export EDITOR=vi\n"
    );
    assert!(!history_files(&home.path().join("state")).is_empty());

    // rollback restores the removed line byte-exact
    let addr = format!("config.\"{}\".PAGER", bashrc.display());
    let (ok, out, err) = codex(home.path(), path, &["graph", "rollback", &addr]);
    assert!(ok, "rollback: {out}\n{err}");
    assert_eq!(std::fs::read_to_string(&bashrc).expect("bashrc"), original);

    // an absent name is a typed not-found, not a silent success
    let (ok, _, err) = codex(
        home.path(),
        path,
        &[
            "config", "env", "unset", "NOPE", "--file", &file_arg, "--root", &root_arg, "--yes",
        ],
    );
    assert!(!ok);
    assert!(err.contains("E_NOT_FOUND"), "{err}");

    // an ENV surface removes through the env adapter, with consent
    let env_dir = home.path().join("environment.d");
    std::fs::create_dir_all(&env_dir).expect("env dir");
    let conf = env_dir.join("50-codex.conf");
    std::fs::write(&conf, "FOO=1\nBAR=2\n").expect("conf");
    let conf_arg = conf.display().to_string();
    let (ok, _, err) = codex(
        home.path(),
        path,
        &[
            "config", "env", "unset", "FOO", "--file", &conf_arg, "--root", &root_arg, "--yes",
        ],
    );
    assert!(!ok, "no consent: {err}");
    assert!(err.contains("--allow-outside-state"), "{err}");
    let (ok, out, err) = codex(
        home.path(),
        path,
        &[
            "config",
            "env",
            "unset",
            "FOO",
            "--file",
            &conf_arg,
            "--root",
            &root_arg,
            "--yes",
            "--allow-outside",
        ],
    );
    assert!(ok, "env unset: {out}\n{err}");
    assert_eq!(std::fs::read_to_string(&conf).expect("conf"), "BAR=2\n");
}

#[test]
fn toolchain_providers_and_dash_through_the_bash_adapter() {
    let home = tempfile::tempdir().expect("tempdir");
    let path = "/usr/bin:/bin";
    let id = "darwin-arm64-brew";

    // @capabilities on the toolchain: every capability with its providers
    let (ok, out, err) = codex(
        home.path(),
        path,
        &[
            "graph",
            "get",
            &format!("toolchain.{id}@capabilities"),
            "--json",
        ],
    );
    assert!(ok, "@capabilities: {out}\n{err}");
    let value: serde_json::Value = serde_json::from_str(out.trim()).expect("json");
    let caps = value["facets"]["capabilities"]
        .as_array()
        .expect("capabilities");
    assert!(!caps.is_empty(), "{value}");
    assert!(
        caps.iter().all(|cap| cap["providers"].is_array()),
        "{value}"
    );

    // @providers on the toolchain: each capability's providers, carrying the toolchain id
    let (ok, out, err) = codex(
        home.path(),
        path,
        &[
            "graph",
            "get",
            &format!("toolchain.{id}@providers"),
            "--json",
        ],
    );
    assert!(ok, "@providers: {out}\n{err}");
    let value: serde_json::Value = serde_json::from_str(out.trim()).expect("json");
    let providers = value["facets"]["providers"].as_array().expect("providers");
    assert!(!providers.is_empty(), "{value}");
    assert!(
        providers
            .iter()
            .flat_map(|entry| entry["providers"].as_array().cloned().unwrap_or_default())
            .any(|provider| provider["toolchain"] == id),
        "{value}"
    );

    // shell.installed.dash resolves through the bash adapter
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "get", "shell.installed.dash", "--json"],
    );
    assert!(ok, "shell.installed.dash: {out}\n{err}");
    let value: serde_json::Value = serde_json::from_str(out.trim()).expect("json");
    assert_eq!(value["value"]["name"], "dash");
    assert_eq!(value["value"]["adapter"], "bash");
    let (ok, out, err) = codex(
        home.path(),
        path,
        &["graph", "get", "shell.installed.dash@adapter", "--json"],
    );
    assert!(ok, "dash @adapter: {out}\n{err}");
    let facet: serde_json::Value = serde_json::from_str(out.trim()).expect("json");
    assert_eq!(facet["facets"]["adapter"], "bash");
    let (ok, out, err) = codex(home.path(), path, &["graph", "get", "shell.installed.dash"]);
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("\"adapter\":\"bash\""), "{out}");
}
