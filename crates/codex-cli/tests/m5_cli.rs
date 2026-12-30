//! ORD-155 M5 acceptance: shells, provider table, pkg default/search/nix profile through the CLI.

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

    fn run(&self, args: &[&str], path: &str, extra: &[(&str, &str)]) -> Output {
        let mut command = Command::new(bin());
        command
            .args(args)
            .env_clear()
            .env("PATH", path)
            .env("HOME", &self.home)
            .env("CODEX_STATE_DIR", &self.state)
            .env("USER", "tester")
            .env("SHELL", "/bin/zsh")
            .current_dir(&self.work);
        for (key, value) in extra {
            command.env(key, value);
        }
        command.output().expect("run codex")
    }

    fn json(&self, args: &[&str], extra: &[(&str, &str)]) -> Value {
        let output = self.run(args, "/usr/bin:/bin", extra);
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
fn shell_default_layers_installed_endpoints_and_config() {
    let fixture = Fixture::new();
    // this Mac: $SHELL wins, and the @layers facet names the load-order layers
    let output = fixture.run(
        &["get", "shell.default"],
        "/usr/bin:/bin",
        &[("SHELL", "/bin/zsh")],
    );
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "/bin/zsh");
    let cell = fixture.json(
        &["get", "shell.default@layers", "--json"],
        &[("SHELL", "/bin/zsh")],
    );
    let layers = cell["facets"]["layers"].as_array().expect("layers");
    let names: Vec<&str> = layers
        .iter()
        .map(|layer| layer["layer"].as_str().unwrap_or(""))
        .collect();
    assert!(names.contains(&"os_default"), "{names:?}");
    assert!(names.contains(&"declaration"), "{names:?}");
    assert!(names.contains(&"env"), "{names:?}");
    // the user layer appears when the account shell is readable (dscl for this user);
    // when it is, it must be shadowed by $SHELL
    if let Some(user_layer) = layers.iter().find(|l| l["layer"] == "user") {
        assert_eq!(user_layer["shadowed"], true);
    }
    let env_layer = layers
        .iter()
        .find(|l| l["layer"] == "env")
        .expect("env layer");
    assert_eq!(env_layer["shadowed"], false);
    assert_eq!(env_layer["value"]["$path"], "/bin/zsh");

    // shell.installed: the default set with adapters and presence
    let installed = fixture.json(&["get", "shell.installed", "--json"], &[]);
    let shells = installed["value"]["shells"].as_array().expect("shells");
    let find = |name: &str| {
        shells
            .iter()
            .find(|s| s["name"] == name)
            .unwrap_or_else(|| panic!("{name}"))
    };
    assert_eq!(find("fish")["adapter"], "fish");
    assert_eq!(find("zsh")["adapter"], "zsh");
    assert_eq!(find("bash")["adapter"], "bash");
    assert_eq!(find("sh")["posix"], true);
    assert_eq!(find("dash")["posix"], true);

    // shell.endpoints: the entry points the domain exposes
    let endpoints = fixture.json(
        &["get", "shell.endpoints", "--json"],
        &[("SHELL", "/bin/zsh")],
    );
    assert_eq!(endpoints["value"]["default"], "/bin/zsh");
    let names: Vec<&str> = endpoints["value"]["endpoints"]
        .as_array()
        .expect("endpoints")
        .iter()
        .map(|e| e["name"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(names, vec!["login", "interactive", "command", "env"]);

    // shell.config.zsh: the zsh load order begins with /etc/zsh/zshenv then ~/.zshenv
    let zsh = fixture.json(&["get", "shell.config.zsh", "--json"], &[]);
    let files = zsh["value"].as_array().expect("files");
    assert_eq!(files[0]["path"], "/etc/zsh/zshenv");
    assert!(
        files[1]["path"]
            .as_str()
            .unwrap_or("")
            .ends_with("/.zshenv")
    );
    let all: Vec<&str> = files
        .iter()
        .map(|f| f["path"].as_str().unwrap_or(""))
        .collect();
    assert!(all.iter().any(|p| p.ends_with("/.zshrc")));
    assert!(all.iter().any(|p| p.ends_with("/.zlogin")));
}

#[test]
fn pkg_default_is_brew_on_this_mac_and_apt_on_a_debian_box_and_search_names_its_source() {
    let fixture = Fixture::new();
    // this Mac
    let mac = fixture.json(
        &["get", "pkg.default", "--json"],
        &[("CODEX_DEFAULT_MANAGER", "brew")],
    );
    assert_eq!(mac["value"]["manager"], "brew");
    assert_eq!(mac["value"]["available"], true);
    // a Debian box (the documented CODEX_DEFAULT_MANAGER seam + the seed catalogue)
    let debian = fixture.json(
        &["get", "pkg.default", "--json"],
        &[("CODEX_DEFAULT_MANAGER", "apt")],
    );
    assert_eq!(debian["value"]["manager"], "debian");
    assert_eq!(debian["value"]["label"], "apt (Debian/Ubuntu)");
    assert_eq!(debian["value"]["available"], true);
    // pkg.search answers with hits and names the catalogue source
    let search = fixture.json(&["get", "pkg.search.py", "--json"], &[]);
    assert_eq!(search["value"]["query"], "py");
    let hits = search["value"]["hits"].as_array().expect("hits");
    assert!(!hits.is_empty(), "no hits for `py`: {}", search["value"]);
    for hit in hits {
        assert!(
            hit["source"]
                .as_str()
                .map(|s| !s.is_empty())
                .unwrap_or(false),
            "a hit must name its source: {hit}"
        );
        assert!(hit["manager"].is_string());
    }
    let sources = search["value"]["sources"].as_array().expect("sources");
    assert!(sources.iter().any(|s| {
        s["manager"] == "brew"
            && s["source"]
                .as_str()
                .unwrap_or("")
                .contains("seed/pkg/sources/brew.json")
    }));
    assert!(sources.iter().any(|s| s["manager"] == "debian"));
}

#[test]
fn provider_which_resolves_a_preferred_tool_or_the_fallback_chain() {
    let fixture = Fixture::new();
    // an empty bin dir plus /bin: eza is absent, ls is present -> fallback
    let output = fixture.run(
        &["provider", "which", "list", "--json"],
        &format!("{}:/bin", fixture.bin_dir.display()),
        &[],
    );
    assert!(
        output.status.success(),
        "provider which failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let resolved: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(resolved["op"], "list");
    assert_eq!(resolved["tool"], "ls");
    assert_eq!(resolved["source"], "fallback");
    assert_eq!(resolved["argv"], serde_json::json!(["ls", "-la"]));
    let tried = resolved["tried"].as_array().expect("tried");
    assert_eq!(tried[0]["tool"], "eza");
    assert_eq!(tried[0]["present"], false);
    assert!(
        tried
            .iter()
            .any(|t| t["tool"] == "ls" && t["present"] == true)
    );
    // the cell form resolves the same way
    let cell = fixture.json(&["get", "provider.list", "--json"], &[]);
    assert_eq!(cell["value"]["source"], "fallback");
    // install a preferred tool (a stub eza) -> the preferred layer answers with its args
    fixture.script("eza", "#!/bin/sh\nexit 0\n");
    let output = fixture.run(
        &["provider", "which", "list", "--json"],
        &format!("{}:/bin", fixture.bin_dir.display()),
        &[],
    );
    let resolved: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(resolved["tool"], "eza");
    assert_eq!(resolved["source"], "prefer");
    assert_eq!(
        resolved["argv"],
        serde_json::json!(["eza", "--long", "--git", "--group-directories-first"])
    );
    // every op resolves; the table lists them all
    let listed = fixture.json(&["provider", "list", "--json"], &[]);
    let ops = listed["ops"].as_array().expect("ops");
    assert_eq!(ops.len(), 11);
    for expected in [
        "list",
        "view",
        "find",
        "du",
        "df",
        "ps",
        "ports",
        "diff",
        "preview.md",
        "history",
        "jump",
    ] {
        assert!(
            ops.iter().any(|o| o["op"] == expected),
            "missing provider op {expected}"
        );
    }
    // an unknown op is a NotFound with candidates
    let unknown = fixture.run(&["provider", "which", "lsit"], "/bin", &[]);
    assert!(!unknown.status.success());
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&unknown.stdout),
        String::from_utf8_lossy(&unknown.stderr)
    );
    assert!(
        text.to_lowercase().contains("not found") || text.contains("E_NOT_FOUND"),
        "{text}"
    );
    assert!(text.contains("list"), "{text}");
}

#[test]
fn provider_table_is_data_and_a_user_file_overrides_an_op() {
    let fixture = Fixture::new();
    let config = fixture.home.join("config");
    std::fs::create_dir_all(&config).expect("config dir");
    std::fs::write(
        config.join("providers.toml"),
        "[ops.list]\ndesc = \"user override\"\nprefer = [\"mytool\"]\nfallback = [\"ls\"]\n[ops.list.args]\nmytool = [\"--mine\"]\nls = [\"-1\"]\n",
    )
    .expect("providers.toml");
    fixture.script("mytool", "#!/bin/sh\nexit 0\n");
    let output = fixture.run(
        &["provider", "which", "list", "--json"],
        &format!("{}:/bin", fixture.bin_dir.display()),
        &[("CODEX_CONFIG_HOME", config.to_str().unwrap_or(""))],
    );
    assert!(
        output.status.success(),
        "provider which failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let resolved: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(resolved["tool"], "mytool");
    assert_eq!(resolved["argv"], serde_json::json!(["mytool", "--mine"]));
    // an op the user did not override keeps the built-in table
    let output = fixture.run(
        &["provider", "which", "diff", "--json"],
        &format!("{}:/bin", fixture.bin_dir.display()),
        &[("CODEX_CONFIG_HOME", config.to_str().unwrap_or(""))],
    );
    let resolved: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert!(
        ["delta", "difftastic", "colordiff", "diff"]
            .contains(&resolved["tool"].as_str().unwrap_or(""))
    );
}

#[test]
fn pkg_nix_profile_exposes_profile_elements_from_a_nix_stub() {
    let fixture = Fixture::new();
    fixture.script(
        "nix",
        "#!/bin/sh\nif [ \"$1\" = profile ] && [ \"$2\" = list ]; then printf '%s' '{\"elements\":{\"abc\":{\"name\":\"mlr\",\"attrPath\":\"nixpkgs#mlr\",\"storePath\":\"/nix/store/aaa-mlr\",\"originalUrl\":\"nixpkgs\",\"active\":true}}}'; exit 0; fi\nexit 1\n",
    );
    let output = fixture.run(
        &["get", "pkg.nix.profile", "--json"],
        &format!("{}:/usr/bin:/bin", fixture.bin_dir.display()),
        &[],
    );
    assert!(
        output.status.success(),
        "nix profile failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cell: Value = serde_json::from_slice(&output.stdout).expect("json");
    let value = &cell["facets"]["value"];
    assert_eq!(value["manager"], "nix");
    assert_eq!(value["available"], true);
    let elements = value["elements"].as_array().expect("elements");
    assert_eq!(elements.len(), 1);
    assert_eq!(elements[0]["name"], "mlr");
    assert_eq!(elements[0]["store_path"], "/nix/store/aaa-mlr");
    assert_eq!(elements[0]["attr_path"], "nixpkgs#mlr");
    // without nix on PATH the cell answers available:false instead of failing
    let output = fixture.run(&["get", "pkg.nix.profile", "--json"], "/bin", &[]);
    assert!(
        output.status.success(),
        "profile without nix should answer: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cell: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(cell["facets"]["value"]["available"], false);
    assert_eq!(
        cell["facets"]["value"]["elements"]
            .as_array()
            .map(|a| a.len()),
        Some(0)
    );
}
