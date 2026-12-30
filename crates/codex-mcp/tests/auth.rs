//! T128 in-process tests: agent configs, token identity, default-deny grants and audit chain.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use codex_mcp::{AUDIT_ROTATE_BYTES, Identity, Server, ServerOptions, Session, audit, init_agent};
use serde_json::{Value, json};

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    cache: PathBuf,
    config_root: PathBuf,
    fish_dir: PathBuf,
    fish_config: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let cache = dir.path().join("cache");
        let config_root = home.join(".config").join("codex");
        let fish_dir = home.join(".config").join("fish");
        fs::create_dir_all(&fish_dir).expect("fish dir");
        fs::create_dir_all(&config_root).expect("config root");
        let fish_config = fish_dir.join("config.fish");
        fs::write(&fish_config, "set -gx EDITOR vim\n").expect("fish config");
        Self {
            _dir: dir,
            home,
            cache,
            config_root,
            fish_dir,
            fish_config,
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

    fn cell(&self, key: &str) -> String {
        format!("config.\"{}\".{key}", self.fish_config.display())
    }

    fn install_agent(&self, id: &str, roots: &[&Path], write: bool, exec_allow: &[&str]) -> String {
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
        let allow_toml: Vec<String> = exec_allow
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect();
        let body = format!(
            "id = \"{id}\"\ntoken_file = \"{}\"\nroots = [{}]\nwrite = {write}\nexec = {{ allow = [{}], max_output = \"1MB\", timeout_ms = 10000 }}\nnetwork = false\nconfirm = \"always\"\n",
            token_path.display(),
            roots_toml.join(", "),
            allow_toml.join(", "),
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

fn names(tools: &[rmcp::model::Tool]) -> Vec<String> {
    tools.iter().map(|tool| tool.name.to_string()).collect()
}

#[test]
fn unknown_agent_is_denied_with_the_file_hint() {
    let fixture = Fixture::new();
    let server = fixture.server(false, None);
    let result = server.call_as("resolve", &json!({"path": fixture.cell("EDITOR")}), None);
    assert!(result.is_error);
    assert_eq!(code(&result), "E_GRANT_DENIED");
    let message = result.structured["message"].as_str().unwrap_or("");
    let hint = result.structured["hint"].as_str().unwrap_or("");
    assert!(
        message.contains("agents/") && message.contains(".toml"),
        "message: {message}"
    );
    assert!(
        hint.contains("agents/") && hint.contains(".toml"),
        "hint: {hint}"
    );
    let status = server.call_as("status", &json!({}), None);
    assert!(!status.is_error);
}

#[test]
fn token_binds_agent_and_reads_are_root_contained() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], false, &[]);
    let server = fixture.server(false, None);
    let inside = server.call_as(
        "resolve",
        &json!({"path": fixture.cell("EDITOR")}),
        Some(&token),
    );
    assert!(!inside.is_error, "text: {}", inside.text);
    assert_eq!(inside.structured["value"], json!(["vim"]));

    let outside_file = fixture.home.join("outside.txt");
    fs::write(&outside_file, "out").expect("write outside");
    let outside_path = format!("fs.\"{}\"", outside_file.display());
    let outside = server.call_as("resolve", &json!({"path": outside_path}), Some(&token));
    assert!(outside.is_error);
    assert_eq!(code(&outside), "E_GRANT_DENIED");
    let hint = outside.structured["hint"].as_str().unwrap_or("");
    assert!(hint.contains("hermes.toml"), "hint: {hint}");

    let wrong = server.call_as(
        "resolve",
        &json!({"path": fixture.cell("EDITOR")}),
        Some("00"),
    );
    assert!(wrong.is_error);
    assert_eq!(code(&wrong), "E_GRANT_DENIED");
}

#[test]
fn fn_path_is_readable_without_roots_or_token() {
    let fixture = Fixture::new();
    let fn_file = fixture.config_root.join("fn").join("greet.codex");
    fs::create_dir_all(fn_file.parent().expect("fn parent")).expect("fn dir");
    fs::write(
        &fn_file,
        "#: Say hello\nfn tools.greet(name) {\n  \"hi \" + name\n}\n",
    )
    .expect("write fn");
    let server = fixture.server(false, None);
    let result = server.call_as("resolve", &json!({"path": "fn.user.tools.greet"}), None);
    assert!(!result.is_error, "text: {}", result.text);
    assert_eq!(result.structured["cell"], json!("fn.user.tools.greet"));
}

#[test]
fn write_false_hides_mutate_and_read_only_hides_mutate_and_exec() {
    let fixture = Fixture::new();
    let reader_token = fixture.install_agent("reader", &[&fixture.fish_dir], false, &["git"]);
    let reader_server = fixture.server(false, None);
    let reader = reader_server
        .identity_for_token(Some(&reader_token))
        .expect("identity");
    let reader_tools = names(&reader_server.tools_for(&reader));
    assert!(
        !reader_tools.contains(&"mutate".to_string()),
        "{reader_tools:?}"
    );
    assert!(
        !reader_tools.contains(&"exec".to_string()),
        "write = false removes exec too: {reader_tools:?}"
    );
    let mutate = reader_server.call_as(
        "mutate",
        &json!({"path": fixture.cell("EDITOR"), "op": "set", "value": ["vi"]}),
        Some(&reader_token),
    );
    assert!(mutate.is_error);
    assert_eq!(code(&mutate), "E_GRANT_DENIED");
    let reader_exec_ok = reader_server.call_as(
        "exec",
        &json!({"binary": "git", "argv": ["--version"]}),
        Some(&reader_token),
    );
    assert_eq!(code(&reader_exec_ok), "E_GRANT_DENIED");
    let reader_exec_denied = reader_server.call_as(
        "exec",
        &json!({"binary": "rm", "argv": []}),
        Some(&reader_token),
    );
    assert_eq!(code(&reader_exec_denied), "E_GRANT_DENIED");

    let writer_token = fixture.install_agent("writer", &[&fixture.fish_dir], true, &["git"]);
    let writer_server = fixture.server(false, None);
    let writer = writer_server
        .identity_for_token(Some(&writer_token))
        .expect("writer identity");
    let writer_tools = names(&writer_server.tools_for(&writer));
    assert!(
        writer_tools.contains(&"mutate".to_string()),
        "{writer_tools:?}"
    );
    assert!(
        writer_tools.contains(&"exec".to_string()),
        "{writer_tools:?}"
    );
    let unsupported = writer_server.call_as(
        "mutate",
        &json!({"path": fixture.cell("EDITOR"), "op": "set", "value": ["vi"]}),
        Some(&writer_token),
    );
    assert_eq!(code(&unsupported), "E_NEEDS_CONFIRM");
    let exec_ok = writer_server.call_as(
        "exec",
        &json!({"binary": "git", "argv": ["--version"]}),
        Some(&writer_token),
    );
    assert!(!exec_ok.is_error, "error: {}", exec_ok.text);
    assert_eq!(exec_ok.structured["status"], json!(0));
    let exec_denied = writer_server.call_as(
        "exec",
        &json!({"binary": "rm", "argv": []}),
        Some(&writer_token),
    );
    assert_eq!(code(&exec_denied), "E_GRANT_DENIED");

    let read_only_server = fixture.server(true, None);
    let read_only_identity = read_only_server
        .identity_for_token(Some(&writer_token))
        .expect("read-only identity");
    let read_only_tools = names(&read_only_server.tools_for(&read_only_identity));
    assert!(!read_only_tools.contains(&"mutate".to_string()));
    assert!(!read_only_tools.contains(&"exec".to_string()));
    let read_only_mutate = read_only_server.call_as(
        "mutate",
        &json!({"path": fixture.cell("EDITOR"), "op": "set", "value": "\"vi\""}),
        Some(&writer_token),
    );
    assert_eq!(code(&read_only_mutate), "E_GRANT_DENIED");
    let message = read_only_mutate.structured["message"]
        .as_str()
        .unwrap_or("");
    assert!(message.contains("read-only bridge"), "message: {message}");
}

#[test]
fn audit_writes_chained_records_and_verify_detects_tamper() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], false, &[]);
    let server = fixture.server(false, None);
    let state = server.session().state_root();
    let ok = server.call_as(
        "resolve",
        &json!({"path": fixture.cell("EDITOR")}),
        Some(&token),
    );
    assert!(!ok.is_error);
    let denied = server.call_as(
        "resolve",
        &json!({"path": format!("fs.\"{}\"", fixture.home.join("missing") .display())}),
        None,
    );
    assert_eq!(code(&denied), "E_GRANT_DENIED");
    let status = server.call_as("status", &json!({}), Some(&token));
    assert!(!status.is_error);

    let audit_path = state.join("audit.jsonl");
    assert!(audit_path.is_file());
    let mode = fs::metadata(&audit_path)
        .expect("audit metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);
    let lines = audit::read_lines(&state).expect("read audit");
    assert_eq!(lines.len(), 2, "status must be excluded");
    let first = &lines[0].record;
    assert_eq!(first.agent, "hermes");
    assert_eq!(first.op, "resolve");
    assert_eq!(first.result, "ok");
    assert!(first.code.is_none());
    assert!(first.ts.ends_with('Z') && first.ts.contains('T'));
    assert!(
        first
            .path
            .as_deref()
            .is_some_and(|p| p.ends_with(".EDITOR"))
    );
    assert!(first.prev_hash.is_none());
    assert_eq!(first.warnings, Vec::<String>::new());
    let second = &lines[1].record;
    assert_eq!(second.agent, "unknown");
    assert_eq!(second.result, "error");
    assert_eq!(second.code.as_deref(), Some("E_GRANT_DENIED"));
    assert_eq!(second.prev_hash, Some(audit::record_hash(first)));
    let report = audit::verify_chain(&state).expect("verify");
    assert!(report.ok, "break: {:?}", report.broken);
    assert_eq!(report.lines, 2);

    let raw = fs::read_to_string(&audit_path).expect("raw audit");
    let mut tampered_lines: Vec<String> = raw.lines().map(str::to_string).collect();
    tampered_lines[1] = tampered_lines[1].replace("\"unknown\"", "\"hermes\"");
    fs::write(&audit_path, format!("{}\n", tampered_lines.join("\n"))).expect("tamper");
    let broken = audit::verify_chain(&state).expect("verify tampered");
    assert!(!broken.ok);
    let break_info = broken.broken.expect("break");
    assert_eq!(break_info.file, "audit.jsonl");
    assert_eq!(break_info.line, 2);
}

#[test]
fn audit_rotation_at_limit_keeps_files_and_starts_new_chain() {
    let fixture = Fixture::new();
    let state = fixture.home.join("state-rotate");
    fs::create_dir_all(&state).expect("state");
    let active = state.join("audit.jsonl");
    let file = fs::File::create(&active).expect("active");
    file.set_len(AUDIT_ROTATE_BYTES).expect("sparse");
    drop(file);
    audit::append_call(
        &state,
        "hermes",
        "resolve",
        Some("fn.user.x".to_string()),
        "ok",
        None,
        1,
        Vec::new(),
    )
    .expect("append");
    assert!(state.join("audit.jsonl.1").is_file());
    let active_text = fs::read_to_string(&active).expect("active audit");
    let active_lines: Vec<&str> = active_text.lines().collect();
    assert_eq!(active_lines.len(), 1);
    let record: audit::AuditRecord = serde_json::from_str(active_lines[0]).expect("record");
    assert!(record.prev_hash.is_none());
}

#[test]
fn identities_carry_grant_helpers() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("writer", &[&fixture.fish_dir], true, &["git", "ls"]);
    let server = fixture.server(false, None);
    let identity: Identity = server.identity_for_token(Some(&token)).expect("identity");
    assert_eq!(identity.id, "writer");
    assert!(identity.write_granted());
    assert!(identity.exec_granted());
    assert!(identity.exec_allows("git"));
    assert!(identity.exec_allows("ls"));
    assert!(!identity.exec_allows("rm"));
    assert!(identity.cell_path_allowed(&fixture.cell("EDITOR"), &fixture.home));
    assert!(!identity.cell_path_allowed("env.PATH", &fixture.home));
    assert!(identity.cell_path_allowed("fn.user.x", &fixture.home));
}
