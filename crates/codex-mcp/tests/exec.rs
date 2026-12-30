//! T130 in-process tests: exec grants/caps/no-shell/timeout/stdin, jobs list and status.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use codex_mcp::{Server, ServerOptions, Session, audit, init_agent, verify_chain};
use serde_json::{Value, json};

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    cache: PathBuf,
    state_root: PathBuf,
    config_root: PathBuf,
    fish_dir: PathBuf,
    inside_file: PathBuf,
    outside_file: PathBuf,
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
        fs::write(fish_dir.join("config.fish"), "set -gx EDITOR vim\n").expect("fish config");
        let inside_file = fish_dir.join("stdin.txt");
        fs::write(&inside_file, "hello stdin\n").expect("inside stdin");
        let outside_file = home.join("outside.txt");
        fs::write(&outside_file, "outside\n").expect("outside stdin");
        let session = Session::for_home(&home, Some(cache.clone()));
        let state_root = session.state_root();
        Self {
            _dir: dir,
            home,
            cache,
            state_root,
            config_root,
            fish_dir,
            inside_file,
            outside_file,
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

    fn install_agent(
        &self,
        id: &str,
        exec_allow: &[&str],
        max_output: &str,
        timeout_ms: u64,
    ) -> String {
        init_agent(&self.config_root, &self.home, id).expect("init agent");
        let token_path = self.config_root.join("agents").join(format!("{id}.token"));
        let token = fs::read_to_string(&token_path)
            .expect("read token")
            .trim()
            .to_string();
        let config_path = self.config_root.join("agents").join(format!("{id}.toml"));
        let allow: Vec<String> = exec_allow
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect();
        let body = format!(
            "id = \"{id}\"\ntoken_file = \"{}\"\nroots = [\"{}\"]\nwrite = true\nexec = {{ allow = [{}], max_output = \"{max_output}\", timeout_ms = {timeout_ms} }}\nnetwork = false\nconfirm = \"never\"\n",
            token_path.display(),
            self.fish_dir.display(),
            allow.join(", "),
        );
        fs::write(&config_path, body).expect("write config");
        token
    }

    fn install_no_exec_agent(&self, id: &str) -> String {
        init_agent(&self.config_root, &self.home, id).expect("init agent");
        let token_path = self.config_root.join("agents").join(format!("{id}.token"));
        let token = fs::read_to_string(&token_path)
            .expect("read token")
            .trim()
            .to_string();
        let config_path = self.config_root.join("agents").join(format!("{id}.toml"));
        let body = format!(
            "id = \"{id}\"\ntoken_file = \"{}\"\nroots = [\"{}\"]\nwrite = false\nexec = false\nnetwork = false\nconfirm = \"never\"\n",
            token_path.display(),
            self.fish_dir.display(),
        );
        fs::write(&config_path, body).expect("write config");
        token
    }

    fn exec(&self, server: &Server, token: &str, args: Value) -> codex_mcp::ToolResult {
        server.call_as("exec", &args, Some(token))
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
fn exec_allowed_binary_returns_stdout_status_and_audit() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("runner", &["git", "echo", "sleep"], "1MB", 10_000);
    let server = fixture.server(false, None);
    let result = fixture.exec(
        &server,
        &token,
        json!({"binary": "git", "argv": ["--version"]}),
    );
    assert!(!result.is_error, "error: {}", result.text);
    let structured = result.structured.as_object().expect("object");
    assert_eq!(structured["status"], json!(0));
    assert!(
        structured["stdout"]
            .as_str()
            .is_some_and(|text| text.contains("git version"))
    );
    assert!(structured["stderr_tail"].as_str().is_some());
    assert_eq!(structured["binary"], json!("git"));
    assert_eq!(structured["argv"], json!(["--version"]));
    assert!(structured["duration_ms"].is_u64());
    assert_eq!(structured["ttlMs"], json!(0));
    assert_eq!(structured["cacheScope"], json!("private"));
    assert!(result.text.contains("git version"));

    let lines = audit::read_lines(&fixture.state_root).expect("audit lines");
    let exec_lines: Vec<_> = lines
        .iter()
        .filter(|line| line.record.op == "exec")
        .collect();
    assert!(
        exec_lines.iter().any(|line| {
            line.record.agent == "runner"
                && line.record.path.as_deref() == Some("git")
                && line.record.result == "ok"
                && line.record.code.is_none()
        }),
        "{:?}",
        exec_lines
    );
    assert!(verify_chain(&fixture.state_root).expect("verify").ok);
}

#[test]
fn exec_grants_tool_absence_and_path_rules() {
    let fixture = Fixture::new();
    let no_exec = fixture.install_no_exec_agent("reader");
    let server = fixture.server(false, None);
    let reader = server.identity_for_token(Some(&no_exec)).expect("identity");
    assert!(!names(&server.tools_for(&reader)).contains(&"exec".to_string()));
    let denied = fixture.exec(
        &server,
        &no_exec,
        json!({"binary": "git", "argv": ["--version"]}),
    );
    assert!(denied.is_error);
    assert_eq!(code(&denied), "E_GRANT_DENIED");

    let runner = fixture.install_agent("runner", &["git", "echo"], "1MB", 10_000);
    let denied_binary = fixture.exec(&server, &runner, json!({"binary": "rm", "argv": []}));
    assert_eq!(code(&denied_binary), "E_GRANT_DENIED");
    let message = denied_binary.structured["message"].as_str().unwrap_or("");
    let hint = denied_binary.structured["hint"].as_str().unwrap_or("");
    assert!(message.contains("rm"), "message: {message}");
    assert!(message.contains("runner.toml"), "message: {message}");
    assert!(hint.contains("runner.toml"), "hint: {hint}");

    let traversal = fixture.exec(
        &server,
        &runner,
        json!({"binary": "../bin/echo", "argv": []}),
    );
    assert_eq!(code(&traversal), "E_GRANT_DENIED");
    let absolute_not_allowed = fixture.exec(
        &server,
        &runner,
        json!({"binary": "/bin/echo", "argv": ["hi"]}),
    );
    assert_eq!(code(&absolute_not_allowed), "E_GRANT_DENIED");

    let absolute_agent = fixture.install_agent("absolute", &["/bin/echo"], "1MB", 10_000);
    let absolute_ok = fixture.exec(
        &server,
        &absolute_agent,
        json!({"binary": "/bin/echo", "argv": ["abs"]}),
    );
    assert!(!absolute_ok.is_error, "error: {}", absolute_ok.text);
    assert_eq!(absolute_ok.structured["stdout"], json!("abs\n"));

    let read_only_server = fixture.server(true, None);
    let read_only_identity = read_only_server
        .identity_for_token(Some(&runner))
        .expect("identity");
    assert!(!names(&read_only_server.tools_for(&read_only_identity)).contains(&"exec".to_string()));
    let read_only = fixture.exec(
        &read_only_server,
        &runner,
        json!({"binary": "git", "argv": ["--version"]}),
    );
    assert_eq!(code(&read_only), "E_GRANT_DENIED");
    assert!(
        read_only.structured["message"]
            .as_str()
            .unwrap_or("")
            .contains("read-only bridge")
    );
}

#[test]
fn exec_no_shell_passes_argv_literally() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("runner", &["echo"], "1MB", 10_000);
    let server = fixture.server(false, None);
    let pwned = fixture._dir.path().join("pwned");
    let literal = format!("; touch {}", pwned.display());
    let result = fixture.exec(
        &server,
        &token,
        json!({"binary": "echo", "argv": ["hello", literal]}),
    );
    assert!(!result.is_error, "error: {}", result.text);
    let stdout = result.structured["stdout"].as_str().unwrap_or("");
    assert!(stdout.contains("; touch"), "stdout: {stdout}");
    assert!(
        stdout.contains(&pwned.display().to_string()),
        "stdout: {stdout}"
    );
    assert!(!pwned.exists(), "the shell metacharacter must not run");
}

#[test]
fn exec_stdin_path_containment_and_missing() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("runner", &["echo", "cat"], "1MB", 10_000);
    let server = fixture.server(false, None);
    let inside = fixture.exec(
        &server,
        &token,
        json!({
            "binary": "cat",
            "argv": [],
            "stdin_path": fixture.inside_file
        }),
    );
    assert!(!inside.is_error, "error: {}", inside.text);
    assert_eq!(inside.structured["stdout"], json!("hello stdin\n"));

    let missing = fixture.exec(
        &server,
        &token,
        json!({
            "binary": "cat",
            "argv": [],
            "stdin_path": fixture.fish_dir.join("missing.txt")
        }),
    );
    assert_eq!(code(&missing), "E_NOT_FOUND");

    let outside = fixture.exec(
        &server,
        &token,
        json!({
            "binary": "cat",
            "argv": [],
            "stdin_path": fixture.outside_file
        }),
    );
    assert_eq!(code(&outside), "E_GRANT_DENIED");
    let message = outside.structured["message"].as_str().unwrap_or("");
    assert!(message.contains("outside"), "message: {message}");
}

#[test]
fn exec_timeout_and_max_output_and_nonzero_exit() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("runner", &["sleep", "echo", "git"], "1MB", 10_000);
    let server = fixture.server(false, None);

    let start = Instant::now();
    let timeout = fixture.exec(
        &server,
        &token,
        json!({"binary": "sleep", "argv": ["5"], "timeout_ms": 50}),
    );
    let elapsed = start.elapsed();
    assert!(timeout.is_error);
    assert_eq!(code(&timeout), "E_TIMEOUT");
    assert_eq!(timeout.structured["timed_out"], json!(true));
    assert_eq!(timeout.structured["status"], Value::Null);
    assert!(timeout.structured["stdout"].is_string());
    assert!(timeout.structured["stderr_tail"].is_string());
    assert!(elapsed.as_secs() < 3, "timeout returned in {elapsed:?}");

    let tiny = fixture.install_agent("tiny", &["echo"], "8", 10_000);
    let too_large = fixture.exec(
        &server,
        &tiny,
        json!({"binary": "echo", "argv": ["0123456789abcdef"]}),
    );
    assert!(too_large.is_error);
    assert_eq!(code(&too_large), "E_TOO_LARGE");
    assert_eq!(too_large.structured["limit_bytes"], json!(8));
    assert!(
        too_large.structured["partial_bytes"]
            .as_u64()
            .is_some_and(|bytes| bytes >= 16)
    );
    let under_cap = fixture.exec(&server, &tiny, json!({"binary": "echo", "argv": ["hi"]}));
    assert!(!under_cap.is_error, "error: {}", under_cap.text);
    assert_eq!(under_cap.structured["stdout"], json!("hi\n"));

    let grant_timeout = fixture.install_agent("short", &["sleep"], "1MB", 50);
    let start = Instant::now();
    let capped = fixture.exec(
        &server,
        &grant_timeout,
        json!({"binary": "sleep", "argv": ["5"], "timeout_ms": 10_000}),
    );
    assert_eq!(code(&capped), "E_TIMEOUT");
    assert!(start.elapsed().as_secs() < 3);

    let nonzero = fixture.exec(
        &server,
        &token,
        json!({"binary": "git", "argv": ["rev-parse", "--verify", "no-such-ref-xyz"]}),
    );
    assert!(nonzero.is_error);
    assert_eq!(code(&nonzero), "E_EXEC_FAILED");
    assert!(
        nonzero.structured["status"]
            .as_i64()
            .is_some_and(|status| status != 0)
    );
    assert!(nonzero.structured["stdout"].is_string());
    assert!(
        !nonzero.structured["stderr_tail"]
            .as_str()
            .unwrap_or("")
            .is_empty()
    );
}

#[test]
fn jobs_list_and_status_final_fields() {
    let fixture = Fixture::new();
    let server = fixture.server(false, None);
    let list = server.call("jobs", &json!({}));
    assert!(!list.is_error, "error: {}", list.text);
    assert_eq!(list.structured["jobs"], json!([]));
    let explicit = server.call("jobs", &json!({"op": "list"}));
    assert!(!explicit.is_error, "error: {}", explicit.text);
    assert_eq!(explicit.structured["jobs"], json!([]));
    let run = server.call("jobs", &json!({"op": "run", "name": "refresh"}));
    assert!(run.is_error);
    assert_eq!(code(&run), "E_UNSUPPORTED");
    assert_eq!(run.structured["message"], json!("jobs run arrives in M6"));
    let unknown = server.call("jobs", &json!({"op": "pause"}));
    assert!(unknown.is_error);
    assert_eq!(code(&unknown), "E_VALIDATION");

    let status = server.call("status", &json!({}));
    assert!(!status.is_error, "error: {}", status.text);
    let structured = status.structured.as_object().expect("object");
    assert!(structured["epoch"].is_u64());
    assert!(structured["uptime_s"].is_u64());
    assert_eq!(structured["semantic"], Value::Null);
    assert_eq!(structured["model"], Value::Null);
    assert_eq!(structured["queue_depth"], json!(0));
    assert_eq!(structured["index"]["present"], json!(false));
    assert_eq!(structured["index"]["schema_version"], Value::Null);
    assert_eq!(structured["index"]["built_at"], Value::Null);
    assert_eq!(structured["index"]["lag_s"], Value::Null);
    assert_eq!(structured["ttlMs"], json!(5000));
    assert_eq!(structured["cacheScope"], json!("private"));
    assert!(status.text.contains("epoch="));
}
