//! T129 in-process tests: mutate through the write gate, grants, dry-run, confirm tokens,
//! expect_hash, rollback and audit lines.

use std::fs;
use std::path::{Path, PathBuf};

use codex_mcp::{Server, ServerOptions, Session, audit, init_agent, verify_chain};
use serde_json::{Value, json};

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    cache: PathBuf,
    state_root: PathBuf,
    config_root: PathBuf,
    fish_dir: PathBuf,
    fish_config: PathBuf,
    outside_config: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let cache = home.join(".cache").join("codex");
        let config_root = home.join(".config").join("codex");
        let fish_dir = home.join(".config").join("fish");
        fs::create_dir_all(&fish_dir).expect("fish dir");
        fs::create_dir_all(&config_root).expect("config root");
        let fish_config = fish_dir.join("config.fish");
        fs::write(
            &fish_config,
            "# my fish config\nset -gx EDITOR vim\nset -gx PATH /usr/local/bin /usr/bin\nset -gx FAVES alpha beta\n# trailing comment\n",
        )
        .expect("fish config");
        let outside_dir = home.join("elsewhere");
        fs::create_dir_all(&outside_dir).expect("outside dir");
        let outside_config = outside_dir.join("other.fish");
        fs::write(&outside_config, "# outside\nset -gx OUTER one\n").expect("outside config");
        let session = Session::for_home(&home, Some(cache.clone()));
        let state_root = session.state_root();
        Self {
            _dir: dir,
            home,
            cache,
            state_root,
            config_root,
            fish_dir,
            fish_config,
            outside_config,
        }
    }

    fn server(&self, read_only: bool, agent: Option<&str>) -> Server {
        Server::new(
            Session::for_home(&self.home, Some(self.cache.clone())),
            ServerOptions {
                read_only,
                agent: agent.map(str::to_string),
            },
        )
    }

    fn server_at(&self, read_only: bool, agent: Option<&str>, now: i64) -> Server {
        self.server(read_only, agent).with_now_unix(now)
    }

    fn cell(&self, file: &Path, key: &str) -> String {
        format!("config.\"{}\".{key}", file.display())
    }

    fn fish_cell(&self, key: &str) -> String {
        self.cell(&self.fish_config, key)
    }

    fn outside_cell(&self, key: &str) -> String {
        self.cell(&self.outside_config, key)
    }

    fn install_agent(&self, id: &str, roots: &[&Path], write: bool, confirm: &str) -> String {
        init_agent(&self.config_root, &self.home, id).expect("init agent");
        let token_path = self.config_root.join("agents").join(format!("{id}.token"));
        let token = fs::read_to_string(&token_path)
            .expect("read token")
            .trim()
            .to_string();
        let config_path = self.config_root.join("agents").join(format!("{id}.toml"));
        let roots_toml: Vec<String> = roots
            .iter()
            .map(|root| format!("\"{}\"", root.display()))
            .collect();
        let body = format!(
            "id = \"{id}\"\ntoken_file = \"{}\"\nroots = [{}]\nwrite = {write}\nexec = {{ allow = [], max_output = \"1MB\", timeout_ms = 10000 }}\nnetwork = false\nconfirm = \"{confirm}\"\n",
            token_path.display(),
            roots_toml.join(", "),
        );
        fs::write(&config_path, body).expect("write config");
        token
    }
}

fn code(result: &codex_mcp::ToolResult) -> &str {
    result
        .structured
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn mutate(server: &Server, token: &str, args: Value) -> codex_mcp::ToolResult {
    server.call_as("mutate", &args, Some(token))
}

#[test]
fn set_append_remove_and_rollback_pass_the_write_gate() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("writer", &[&fixture.fish_dir], true, "never");
    let server = fixture.server(false, None);

    let set = mutate(
        &server,
        &token,
        json!({"path": fixture.fish_cell("EDITOR"), "op": "set", "value": ["nvim"]}),
    );
    assert!(!set.is_error, "error: {}", set.text);
    assert_eq!(set.structured["committed"], json!(true));
    assert_eq!(set.structured["ok"], json!(true));
    assert_eq!(set.structured["op"], json!("set"));
    assert_eq!(set.structured["ttlMs"], json!(0));
    assert_eq!(set.structured["cacheScope"], json!("private"));
    let base_hash = set.structured["base_hash"].as_str().expect("base_hash");
    let new_hash = set.structured["new_hash"].as_str().expect("new_hash");
    assert_eq!(base_hash.len(), 64);
    assert_eq!(new_hash.len(), 64);
    assert_ne!(base_hash, new_hash);

    let contents = fs::read_to_string(&fixture.fish_config).expect("read fish config");
    assert!(contents.contains("# my fish config"), "{contents}");
    assert!(contents.contains("# trailing comment"), "{contents}");
    assert!(contents.contains("set -gx EDITOR nvim"), "{contents}");
    assert!(
        contents.contains("set -gx PATH /usr/local/bin /usr/bin"),
        "{contents}"
    );

    let resolved = server.call_as(
        "resolve",
        &json!({"path": fixture.fish_cell("EDITOR"), "facets": ["@value", "@meta"]}),
        Some(&token),
    );
    assert!(!resolved.is_error, "error: {}", resolved.text);
    assert_eq!(resolved.structured["value"], json!(["nvim"]));
    assert_eq!(
        resolved.structured["facets"]["meta"]["hash"],
        json!(new_hash)
    );

    let appended = mutate(
        &server,
        &token,
        json!({"path": fixture.fish_cell("FAVES"), "op": "append", "value": "gamma"}),
    );
    assert!(!appended.is_error, "error: {}", appended.text);
    let contents = fs::read_to_string(&fixture.fish_config).expect("read fish config");
    assert!(
        contents.contains("set -gx FAVES alpha beta gamma"),
        "{contents}"
    );

    let removed = mutate(
        &server,
        &token,
        json!({"path": fixture.fish_cell("FAVES"), "op": "remove", "value": "beta"}),
    );
    assert!(!removed.is_error, "error: {}", removed.text);
    let contents = fs::read_to_string(&fixture.fish_config).expect("read fish config");
    assert!(contents.contains("set -gx FAVES alpha gamma"), "{contents}");

    let rolled = mutate(
        &server,
        &token,
        json!({"path": fixture.fish_cell("FAVES"), "op": "rollback"}),
    );
    assert!(!rolled.is_error, "error: {}", rolled.text);
    assert_eq!(rolled.structured["op"], json!("rollback"));
    let contents = fs::read_to_string(&fixture.fish_config).expect("read fish config");
    assert!(
        contents.contains("set -gx FAVES alpha beta gamma"),
        "{contents}"
    );

    let snapshots = fs::read_dir(fixture.state_root.join("snapshots"))
        .map(|entries| entries.count())
        .unwrap_or(0);
    let history = fs::read_dir(fixture.state_root.join("history"))
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert!(snapshots > 0, "snapshots present");
    assert!(history > 0, "history present");
}

#[test]
fn dry_run_shows_plan_and_writes_nothing() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("writer", &[&fixture.fish_dir], true, "never");
    let server = fixture.server(false, None);
    let before = fs::read_to_string(&fixture.fish_config).expect("read");
    let result = mutate(
        &server,
        &token,
        json!({
            "path": fixture.fish_cell("EDITOR"),
            "op": "set",
            "value": ["nano"],
            "dry_run": true
        }),
    );
    assert!(!result.is_error, "error: {}", result.text);
    assert_eq!(result.structured["dry_run"], json!(true));
    assert_eq!(result.structured["committed"], json!(false));
    assert_eq!(result.structured["needs_confirm"], json!(false));
    assert!(result.structured.get("confirm_token").is_none());
    let plan = result.structured["plan"].as_array().expect("plan");
    assert!(!plan.is_empty());
    let after = fs::read_to_string(&fixture.fish_config).expect("read");
    assert_eq!(before, after);
}

#[test]
fn confirm_required_write_needs_confirm_and_one_shot_token() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("outer", &[&fixture.fish_dir], true, "outside_roots");
    let server = fixture.server(false, None);
    let path = fixture.outside_cell("OUTER");
    let before = fs::read_to_string(&fixture.outside_config).expect("read");

    let no_token = mutate(
        &server,
        &token,
        json!({"path": path, "op": "set", "value": ["two"]}),
    );
    assert!(no_token.is_error);
    assert_eq!(code(&no_token), "E_NEEDS_CONFIRM");
    for field in ["path", "op", "base_hash", "patch_hash", "expires_in_s"] {
        assert!(
            no_token.structured.get(field).is_some(),
            "missing {field}: {}",
            no_token.structured
        );
    }
    assert!(
        no_token.structured["hint"]
            .as_str()
            .unwrap_or("")
            .contains("dry_run")
    );
    let after_refusal = fs::read_to_string(&fixture.outside_config).expect("read");
    assert_eq!(before, after_refusal);

    let dry = mutate(
        &server,
        &token,
        json!({"path": path, "op": "set", "value": ["two"], "dry_run": true}),
    );
    assert!(!dry.is_error, "error: {}", dry.text);
    assert_eq!(dry.structured["needs_confirm"], json!(true));
    let confirm_token = dry.structured["confirm_token"]
        .as_str()
        .expect("confirm_token")
        .to_string();
    assert_eq!(dry.structured["expires_in_s"], json!(600));
    let after_dry = fs::read_to_string(&fixture.outside_config).expect("read");
    assert_eq!(before, after_dry);

    let committed = mutate(
        &server,
        &token,
        json!({
            "path": path,
            "op": "set",
            "value": ["two"],
            "confirm_token": confirm_token
        }),
    );
    assert!(!committed.is_error, "error: {}", committed.text);
    assert_eq!(committed.structured["committed"], json!(true));
    let after_commit = fs::read_to_string(&fixture.outside_config).expect("read");
    assert!(after_commit.contains("set -gx OUTER two"), "{after_commit}");
    assert!(after_commit.contains("# outside"), "{after_commit}");

    let second = mutate(
        &server,
        &token,
        json!({
            "path": path,
            "op": "set",
            "value": ["three"],
            "confirm_token": confirm_token
        }),
    );
    assert!(second.is_error);
    assert_eq!(code(&second), "E_GRANT_DENIED");
    let after_second = fs::read_to_string(&fixture.outside_config).expect("read");
    assert_eq!(after_commit, after_second);

    // A fresh token is bound to the arguments it was issued for.
    let dry_two = mutate(
        &server,
        &token,
        json!({"path": path, "op": "set", "value": ["two"], "dry_run": true}),
    );
    let bound_token = dry_two.structured["confirm_token"]
        .as_str()
        .expect("token")
        .to_string();
    let different_value = mutate(
        &server,
        &token,
        json!({
            "path": path,
            "op": "set",
            "value": ["changed"],
            "confirm_token": bound_token
        }),
    );
    assert!(different_value.is_error);
    assert_eq!(code(&different_value), "E_GRANT_DENIED");

    // A different agent cannot use this token.
    let other_token = fixture.install_agent("other", &[&fixture.fish_dir], true, "outside_roots");
    let other_agent = mutate(
        &server,
        &other_token,
        json!({
            "path": path,
            "op": "set",
            "value": ["two"],
            "confirm_token": bound_token
        }),
    );
    assert!(other_agent.is_error);
    assert_eq!(code(&other_agent), "E_GRANT_DENIED");
}

#[test]
fn expired_token_and_expect_hash_and_policies() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("outer", &[&fixture.fish_dir], true, "outside_roots");
    let now = 1_700_000_000_i64;
    let server = fixture.server_at(false, None, now);
    let path = fixture.outside_cell("OUTER");
    let dry = mutate(
        &server,
        &token,
        json!({"path": path, "op": "set", "value": ["two"], "dry_run": true}),
    );
    let expired_token = dry.structured["confirm_token"]
        .as_str()
        .expect("token")
        .to_string();
    let late = fixture.server_at(false, None, now + 601);
    let expired = mutate(
        &late,
        &token,
        json!({
            "path": path,
            "op": "set",
            "value": ["two"],
            "confirm_token": expired_token
        }),
    );
    assert!(expired.is_error);
    assert_eq!(code(&expired), "E_GRANT_DENIED");

    let never = fixture.install_agent("never", &[&fixture.fish_dir], true, "never");
    let never_denied = mutate(
        &server,
        &never,
        json!({"path": path, "op": "set", "value": ["two"]}),
    );
    assert!(never_denied.is_error);
    assert_eq!(code(&never_denied), "E_GRANT_DENIED");

    let always = fixture.install_agent("always", &[&fixture.fish_dir], true, "always");
    let always_inside = mutate(
        &server,
        &always,
        json!({"path": fixture.fish_cell("EDITOR"), "op": "set", "value": ["needs-token"]}),
    );
    assert!(always_inside.is_error);
    assert_eq!(code(&always_inside), "E_NEEDS_CONFIRM");

    let writer = fixture.install_agent("writer", &[&fixture.fish_dir], true, "never");
    let mismatch = mutate(
        &server,
        &writer,
        json!({
            "path": fixture.fish_cell("EDITOR"),
            "op": "set",
            "value": ["ed"],
            "expect_hash": "0".repeat(64)
        }),
    );
    assert!(mismatch.is_error);
    assert_eq!(code(&mismatch), "E_CONFLICT");
    let message = mismatch.structured["message"].as_str().unwrap_or("");
    assert!(message.contains(&"0".repeat(64)), "{message}");
    assert!(message.contains("base hash"), "{message}");
    assert_eq!(
        fs::read_to_string(&fixture.fish_config).expect("read"),
        "# my fish config\nset -gx EDITOR vim\nset -gx PATH /usr/local/bin /usr/bin\nset -gx FAVES alpha beta\n# trailing comment\n"
    );
}

#[test]
fn validation_errors_and_audit_lines() {
    let fixture = Fixture::new();
    let writer = fixture.install_agent("writer", &[&fixture.fish_dir], true, "never");
    let reader = fixture.install_agent("reader", &[&fixture.fish_dir], false, "never");
    let server = fixture.server(false, None);

    let unknown_cell = mutate(
        &server,
        &writer,
        json!({"path": fixture.fish_cell("NOPE"), "op": "set", "value": ["x"]}),
    );
    assert_eq!(code(&unknown_cell), "E_NOT_FOUND");
    let binary_root = mutate(
        &server,
        &writer,
        json!({"path": "bin.foo.bar", "op": "set", "value": ["x"]}),
    );
    assert_eq!(code(&binary_root), "E_VALIDATION");
    let unknown_op = mutate(
        &server,
        &writer,
        json!({"path": fixture.fish_cell("EDITOR"), "op": "explode", "value": ["x"]}),
    );
    assert_eq!(code(&unknown_op), "E_VALIDATION");
    let missing_value = mutate(
        &server,
        &writer,
        json!({"path": fixture.fish_cell("EDITOR"), "op": "set"}),
    );
    assert_eq!(code(&missing_value), "E_VALIDATION");
    let reader_denied = mutate(
        &server,
        &reader,
        json!({"path": fixture.fish_cell("EDITOR"), "op": "set", "value": ["x"]}),
    );
    assert_eq!(code(&reader_denied), "E_GRANT_DENIED");
    let read_only_server = fixture.server(true, None);
    let read_only = mutate(
        &read_only_server,
        &writer,
        json!({"path": fixture.fish_cell("EDITOR"), "op": "set", "value": ["x"]}),
    );
    assert_eq!(code(&read_only), "E_GRANT_DENIED");

    let dry = mutate(
        &server,
        &writer,
        json!({"path": fixture.fish_cell("EDITOR"), "op": "set", "value": ["nvim"], "dry_run": true}),
    );
    assert!(!dry.is_error, "error: {}", dry.text);
    let commit = mutate(
        &server,
        &writer,
        json!({"path": fixture.fish_cell("EDITOR"), "op": "set", "value": ["nvim"]}),
    );
    assert!(!commit.is_error, "error: {}", commit.text);
    let always = fixture.install_agent("always", &[&fixture.fish_dir], true, "always");
    let token_dry = mutate(
        &server,
        &always,
        json!({"path": fixture.fish_cell("EDITOR"), "op": "set", "value": ["ed"], "dry_run": true}),
    );
    assert!(!token_dry.is_error, "error: {}", token_dry.text);
    assert!(token_dry.structured["confirm_token"].is_string());

    let lines = audit::read_lines(&fixture.state_root).expect("audit lines");
    let mut mutate_lines: Vec<_> = lines
        .iter()
        .filter(|line| line.record.op == "mutate")
        .collect();
    assert!(!mutate_lines.is_empty());
    let has = |result: &str| {
        mutate_lines
            .iter()
            .any(|line| line.record.agent == "writer" && line.record.result == result)
    };
    assert!(has("dry_run"), "{:?}", mutate_lines);
    assert!(has("ok"), "{:?}", mutate_lines);
    assert!(
        mutate_lines.iter().any(|line| line.record.result == "error"
            && line.record.code.as_deref() == Some("E_NOT_FOUND")),
        "{:?}",
        mutate_lines
    );
    assert!(
        mutate_lines.iter().any(|line| line.record.result == "ok"
            && line.record.base_hash.is_some()
            && line.record.new_hash.is_some()),
        "{:?}",
        mutate_lines
    );
    assert!(
        mutate_lines.iter().any(|line| line
            .record
            .warnings
            .iter()
            .any(|w| w.starts_with("confirm_token="))),
        "dry-run/commit token warnings recorded"
    );
    let verified = verify_chain(&fixture.state_root).expect("verify chain");
    assert!(verified.ok, "{verified:?}");
    mutate_lines.clear();
}
