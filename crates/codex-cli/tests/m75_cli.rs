//! ORD-154 M7.5 acceptance: the dev domain and the container root domain through the CLI.

use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    state: PathBuf,
    bin_dir: PathBuf,
    work: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_path_buf();
        let home = root.join("home");
        let state = root.join("state");
        let bin_dir = root.join("bin");
        let work = root.join("work");
        for path in [&home, &state, &bin_dir, &work] {
            std::fs::create_dir_all(path).expect("dir");
        }
        Self {
            _dir: dir,
            home,
            state,
            bin_dir,
            work,
        }
    }

    fn script(&self, name: &str, body: &str) {
        let path = self.bin_dir.join(name);
        std::fs::write(&path, body).expect("script");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&path).expect("meta").permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&path, perms).expect("chmod");
        }
    }

    fn path_with(&self, base: &str) -> String {
        format!("{}:{base}", self.bin_dir.to_string_lossy())
    }

    /// A PATH with the fixture bin dir only: the host's own tools cannot leak in (on usrmerge
    /// Linux `/bin` is `/usr/bin`, which ships sqlite3; on macOS it does not).
    fn hermetic(&self) -> String {
        self.bin_dir.to_string_lossy().to_string()
    }

    fn run(&self, args: &[&str], path: &str, cwd: &PathBuf) -> Output {
        Command::new(bin())
            .args(args)
            .env_clear()
            .env("PATH", path)
            .env("HOME", &self.home)
            .env("CODEX_STATE_DIR", &self.state)
            .env("USER", "tester")
            .current_dir(cwd)
            .output()
            .expect("run codex")
    }

    fn json(&self, args: &[&str]) -> Value {
        let output = self.run(args, &self.path_with("/usr/bin:/bin"), &self.work);
        assert!(
            output.status.success(),
            "codex {args:?} failed: {}\n{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice(&output.stdout).expect("json stdout")
    }
}

#[test]
fn first_sql_query_installs_the_dev_db_default_set() {
    let fixture = Fixture::new();
    // a nix stub that "installs" each tool as a tiny script in the fixture bin dir
    fixture.script(
        "nix",
        "#!/bin/sh\ndir=${0%/*}\ntool=\"\"\nfor a in \"$@\"; do case \"$a\" in nixpkgs#*) tool=\"${a#nixpkgs#}\";; esac; done\n[ -n \"$tool\" ] || exit 1\nprintf '#!/bin/sh\\necho 1\\n' > \"$dir/$tool\"\n/bin/chmod 755 \"$dir/$tool\"\nexit 0\n",
    );
    // a toolchain id with the nix package layer, and a hermetic PATH (sqlite3 absent)
    let used = fixture.json(&["toolchain", "use", "darwin-arm64-brew+nix", "--json"]);
    assert_eq!(used["id"], "darwin-arm64-brew+nix");
    let path = fixture.hermetic();
    // before the first query nothing is installed
    let before = fixture.run(&["dev", "db", "status", "--json"], &path, &fixture.work);
    assert!(before.status.success());
    let before: Value = serde_json::from_slice(&before.stdout).expect("json");
    assert_eq!(before["installed"], false);
    assert_eq!(
        before["default"],
        serde_json::json!(["sqlite3", "psql", "duckdb"])
    );
    assert_eq!(
        before["optional"],
        serde_json::json!(["mysql", "redis-cli"])
    );

    // the first query installs the whole default set through the ensure chain
    let output = fixture.run(
        &["dev", "db", "query", "select 1", "--json"],
        &path,
        &fixture.work,
    );
    assert!(
        output.status.success(),
        "db query failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let outcome: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(outcome["first_query"], true);
    assert_eq!(outcome["installed"], true);
    let tools = outcome["tools"].as_array().expect("tools");
    let sqlite = tools
        .iter()
        .find(|t| t["tool"] == "sqlite3")
        .expect("sqlite3 ensured");
    assert_eq!(sqlite["present_before"], false);
    assert_eq!(sqlite["manager"], "nix");
    assert_eq!(
        sqlite["argv"],
        serde_json::json!(["profile", "install", "nixpkgs#sqlite3"])
    );
    assert_eq!(sqlite["present_after"], true);
    // the optional set is never auto-installed: mysql and redis-cli are not in the ensure
    assert!(
        tools
            .iter()
            .all(|t| t["tool"] != "mysql" && t["tool"] != "redis-cli")
    );
    assert_eq!(outcome["result"], "1");

    // the state now records the install and the next query does not re-ensure
    let after: Value = serde_json::from_slice(
        &fixture
            .run(&["dev", "db", "status", "--json"], &path, &fixture.work)
            .stdout,
    )
    .expect("json");
    assert_eq!(after["installed"], true);
    let second: Value = serde_json::from_slice(
        &fixture
            .run(
                &["dev", "db", "query", "select 2", "--json"],
                &path,
                &fixture.work,
            )
            .stdout,
    )
    .expect("json");
    assert_eq!(second["first_query"], false);
    assert_eq!(second["result"], "1");
}

#[test]
fn dev_files_md_headings_resolve_as_a_cell() {
    let fixture = Fixture::new();
    // T185: dev.files resolves against the graph root (the home directory), not the cwd
    std::fs::write(
        fixture.home.join("README.md"),
        "# Title\n\ntext\n\n## Section A\n\n```\n# fenced\n```\n\n### Deep\n",
    )
    .expect("readme");
    let path = fixture.path_with("/usr/bin:/bin");
    let output = fixture.run(
        &["get", "dev.files.md.\"README.md\".headings", "--json"],
        &path,
        &fixture.work,
    );
    assert!(
        output.status.success(),
        "get failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cell: Value = serde_json::from_slice(&output.stdout).expect("json");
    let headings = cell["value"].as_array().expect("headings");
    assert_eq!(headings.len(), 3, "fenced # is not a heading: {headings:?}");
    assert_eq!(headings[0]["level"], 1);
    assert_eq!(headings[0]["text"], "Title");
    assert_eq!(headings[1]["text"], "Section A");
    assert_eq!(headings[2]["level"], 3);
    // the same view through the CLI subcommand
    let words = fixture.json(&["dev", "files", "md", "README.md", "words", "--json"]);
    assert!(words.as_u64().unwrap_or(0) > 0);
    // the view list names the fields
    let types = fixture.json(&["get", "dev.files.md", "--json"]);
    assert_eq!(types["value"]["offered"], true);
    assert!(
        types["value"]["fields"]
            .as_array()
            .expect("fields")
            .iter()
            .any(|f| f == "headings")
    );
}

#[test]
fn container_docker_ps_lists_containers_and_the_write_gate_refuses_run() {
    let fixture = Fixture::new();
    fixture.script(
        "docker",
        "#!/bin/sh\ncase \"$1\" in\n  --version) echo \"Docker version 27.0.0, build abc1234\" ;;\n  ps) printf 'c0ffee111111\\tnginx:latest\\tUp 2 hours\\tweb\\ndef4562222222\\tpostgres:16\\tUp 1 hour\\tdb\\n' ;;\n  images) printf 'nginx:latest\\tsha256:111\\t25MB\\n' ;;\n  *) echo \"unsupported $*\" >&2; exit 1 ;;\nesac\n",
    );
    let path = fixture.path_with("/usr/bin:/bin");
    let output = fixture.run(
        &["get", "container.docker.ps", "--json"],
        &path,
        &fixture.work,
    );
    assert!(
        output.status.success(),
        "container ps failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cell: Value = serde_json::from_slice(&output.stdout).expect("json");
    let containers = cell["value"]["containers"].as_array().expect("containers");
    assert_eq!(containers.len(), 2);
    assert_eq!(containers[0]["name"], "web");
    assert_eq!(containers[0]["image"], "nginx:latest");
    assert_eq!(containers[1]["name"], "db");
    assert_eq!(cell["value"]["count"], 2);
    // the CLI subcommand and the version cell
    let version = fixture.json(&["container", "version", "--json"]);
    assert!(
        version["version"]
            .as_str()
            .unwrap_or("")
            .starts_with("Docker version")
    );
    // a write is refused by the write gate
    let denied = fixture.run(
        &["get", "container.docker.run", "--json"],
        &path,
        &fixture.work,
    );
    assert!(!denied.status.success(), "run must be refused");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&denied.stdout),
        String::from_utf8_lossy(&denied.stderr)
    );
    assert!(text.contains("E_GRANT_DENIED"), "{text}");
}

#[test]
fn ext_data_enables_dev_data_and_dev_db() {
    let fixture = Fixture::new();
    // no extension: no subdomain is enabled
    let tree = fixture.json(&["dev", "tree", "--json"]);
    assert_eq!(tree["enabled"], serde_json::json!([]));
    // ext[data] in the toolchain id enables dev.data and dev.db
    let used = fixture.json(&[
        "toolchain",
        "use",
        "darwin-arm64-brew+nix-ext[data]",
        "--json",
    ]);
    assert_eq!(used["id"], "darwin-arm64-brew+nix-ext[data]");
    let tree = fixture.json(&["dev", "tree", "--json"]);
    let enabled: Vec<String> = tree["enabled"]
        .as_array()
        .expect("enabled")
        .iter()
        .map(|s| s.as_str().unwrap_or("").to_string())
        .collect();
    assert!(enabled.contains(&"data".to_string()), "{enabled:?}");
    assert!(enabled.contains(&"db".to_string()), "{enabled:?}");
    assert!(!enabled.contains(&"web".to_string()));
    let sub = tree["subdomains"]
        .as_array()
        .expect("subdomains")
        .iter()
        .find(|s| s["name"] == "db")
        .expect("db subdomain");
    assert_eq!(sub["enabled"], true);
    // disabling keeps the artifacts (gc is explicit) and turns the subdomain off again
    let disabled = fixture.json(&["toolchain", "ext", "disable", "data", "--json"]);
    assert!(disabled["note"].as_str().unwrap_or("").contains("gc"));
    let tree = fixture.json(&["dev", "tree", "--json"]);
    assert_eq!(tree["enabled"], serde_json::json!([]));
}

#[test]
fn the_dev_domain_is_deterministic_and_needs_no_model() {
    let fixture = Fixture::new();
    // two identical runs return byte-identical JSON: pure data + probes, no model
    let first = fixture.run(
        &["dev", "lang", "--json"],
        &fixture.path_with("/usr/bin:/bin"),
        &fixture.work,
    );
    let second = fixture.run(
        &["dev", "lang", "--json"],
        &fixture.path_with("/usr/bin:/bin"),
        &fixture.work,
    );
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let langs: Value = serde_json::from_slice(&first.stdout).expect("json");
    let rows = langs["languages"].as_array().expect("languages");
    assert!(rows.len() >= 15, "languages: {}", rows.len());
    // every language carries a tier, a compiler, a package manager and an LSP
    for row in rows {
        assert!(!row["compiler"].as_str().unwrap_or("").is_empty());
        assert!(!row["package_manager"].as_str().unwrap_or("").is_empty());
        assert!(!row["lsp"].as_str().unwrap_or("").is_empty());
        assert!(
            ["core", "preferred", "optional"].contains(&row["tier"].as_str().unwrap_or("")),
            "tier {}",
            row["tier"]
        );
    }
    // LSP records carry provider and licence; the edit view's agent path needs no editor
    let lsp = fixture.json(&["dev", "lsp", "--json"]);
    let servers = lsp["servers"].as_array().expect("servers");
    assert!(servers.len() >= 10);
    for server in servers {
        assert!(server["licence"].is_string());
        assert!(
            server["provider"] == "first-party" || server["provider"] == "third-party",
            "{server}"
        );
    }
    let edit = fixture.json(&["dev", "edit", "--json"]);
    assert_eq!(edit["agent"]["requires_editor"], false);
    let transforms = edit["agent"]["transforms"].as_array().expect("transforms");
    assert!(
        transforms
            .iter()
            .all(|t| t["dry_run"].is_array() && !t["undo"].is_null())
    );
    // the python row answers PEP 668 (deterministic on this host: managed or not)
    let python = fixture.json(&["dev", "lang", "python", "--json"]);
    assert_eq!(python["lsp"]["licence"], "MIT");
    assert!(python["pep668"]["managed"].is_boolean());
}
