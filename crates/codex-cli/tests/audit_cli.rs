//! T128 end-to-end tests: `codex agents`, `codex audit`, and MCP grants/identity.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    cache: PathBuf,
    config_home: PathBuf,
    state_dir: PathBuf,
    bin_dir: PathBuf,
    fish_dir: PathBuf,
    fish_config: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let cache = dir.path().join("cache");
        let config_home = dir.path().join("config");
        let state_dir = dir.path().join("state");
        let bin_dir = dir.path().join("bin");
        let fish_dir = home.join(".config").join("fish");
        fs::create_dir_all(&fish_dir).expect("fish dir");
        fs::create_dir_all(&config_home).expect("config home");
        fs::create_dir_all(&state_dir).expect("state dir");
        fs::create_dir_all(&bin_dir).expect("bin dir");
        let fish_config = fish_dir.join("config.fish");
        fs::write(&fish_config, "set -gx EDITOR vim\n").expect("fish config");
        Self {
            _dir: dir,
            home,
            cache,
            config_home,
            state_dir,
            bin_dir,
            fish_dir,
            fish_config,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(bin());
        command
            .args(args)
            .env_clear()
            .env("PATH", &self.bin_dir)
            .env("HOME", &self.home)
            .env("CODEX_CACHE_DIR", &self.cache)
            .env("CODEX_CONFIG_HOME", &self.config_home)
            .env("CODEX_STATE_DIR", &self.state_dir);
        command
    }

    fn cell(&self, key: &str) -> String {
        format!("config.\"{}\".{key}", self.fish_config.display())
    }

    fn install_agent(&self, id: &str, roots: &[&Path], write: bool, exec_allow: &[&str]) -> String {
        let output = self
            .command(&["agents", "init", id])
            .output()
            .expect("agents init");
        assert!(
            output.status.success(),
            "agents init stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let token_path = self.config_home.join("agents").join(format!("{id}.token"));
        let token = fs::read_to_string(&token_path)
            .expect("read token")
            .trim()
            .to_string();
        let config_path = self.config_home.join("agents").join(format!("{id}.toml"));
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

    fn run_mcp(&self, args: &[&str], lines: &[String]) -> Output {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn mcp");
        {
            let stdin = child.stdin.as_mut().expect("stdin");
            for line in lines {
                writeln!(stdin, "{line}").expect("write request");
            }
            stdin.flush().expect("flush");
        }
        drop(child.stdin.take());
        child.wait_with_output().expect("wait mcp")
    }
}

fn meta(token: Option<&str>, spoof: Option<&str>) -> Value {
    let mut map = serde_json::Map::new();
    map.insert(
        "io.modelcontextprotocol/protocolVersion".to_string(),
        json!("2026-07-28"),
    );
    map.insert(
        "io.modelcontextprotocol/clientCapabilities".to_string(),
        json!({}),
    );
    if let Some(token) = token {
        map.insert("codex/agent_token".to_string(), json!(token));
    }
    if let Some(name) = spoof {
        map.insert(
            "io.modelcontextprotocol/clientInfo".to_string(),
            json!({"name": name, "version": "0"}),
        );
    }
    Value::Object(map)
}

fn request(
    id: u64,
    method: &str,
    params: Value,
    token: Option<&str>,
    spoof: Option<&str>,
) -> String {
    let mut params = params;
    if let Some(object) = params.as_object_mut() {
        object.insert("_meta".to_string(), meta(token, spoof));
    }
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

fn json_responses(output: &Output) -> Vec<Value> {
    let mut values: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect();
    values.sort_by_key(|value| value["id"].as_u64().unwrap_or(u64::MAX));
    values
}

fn error_code(response: &Value) -> &str {
    response["result"]["structuredContent"]["code"]
        .as_str()
        .unwrap_or("")
}

fn tool_names(response: &Value) -> Vec<String> {
    response["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .map(|tool| tool["name"].as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn agents_init_writes_0600_files_and_never_overwrites_token() {
    let fixture = Fixture::new();
    let first = fixture
        .command(&["agents", "init", "hermes"])
        .output()
        .expect("init");
    assert!(
        first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let config_path = fixture.config_home.join("agents").join("hermes.toml");
    let token_path = fixture.config_home.join("agents").join("hermes.token");
    assert!(config_path.is_file());
    assert!(token_path.is_file());
    let config_mode = fs::metadata(&config_path)
        .expect("config meta")
        .permissions()
        .mode()
        & 0o777;
    let token_mode = fs::metadata(&token_path)
        .expect("token meta")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(config_mode, 0o600);
    assert_eq!(token_mode, 0o600);
    let token = fs::read_to_string(&token_path).expect("token");
    let token = token.trim().to_string();
    assert_eq!(token.len(), 64);
    assert!(token.chars().all(|c| c.is_ascii_hexdigit()));

    let list = fixture.command(&["agents", "list"]).output().expect("list");
    assert!(list.status.success());
    let list_text = String::from_utf8_lossy(&list.stdout).to_string();
    assert!(list_text.contains("hermes"));
    assert!(list_text.contains("always"));
    assert!(!list_text.contains(&token));

    let second = fixture
        .command(&["agents", "init", "hermes"])
        .output()
        .expect("init again");
    assert!(second.status.success());
    let token_after = fs::read_to_string(&token_path).expect("token after");
    assert_eq!(token_after.trim(), token, "token must never be overwritten");
    assert!(String::from_utf8_lossy(&second.stdout).contains("existing"));
}

#[test]
fn malformed_or_mismatched_agent_config_is_an_error_with_the_path() {
    let fixture = Fixture::new();
    let agents = fixture.config_home.join("agents");
    fs::create_dir_all(&agents).expect("agents dir");
    let bad = agents.join("bad.toml");
    fs::write(&bad, "not toml = [\n").expect("write bad");
    let output = fixture.command(&["agents", "list"]).output().expect("list");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(&bad.display().to_string()),
        "stderr: {stderr}"
    );

    fs::remove_file(&bad).expect("remove bad");
    let wrong = agents.join("hermes.toml");
    fs::write(
        &wrong,
        "id = \"other\"\ntoken_file = \"~/x.token\"\nroots = []\nwrite = false\n",
    )
    .expect("write wrong id");
    let output = fixture.command(&["agents", "list"]).output().expect("list");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("does not match"), "stderr: {stderr}");
    assert!(stderr.contains(&wrong.display().to_string()));
}

#[test]
fn mcp_unknown_agent_spoof_roots_and_fn_reads() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], false, &[]);
    let outside_dir = fixture.home.join("outside");
    fs::create_dir_all(&outside_dir).expect("outside dir");
    let fn_file = fixture
        .config_home
        .join("fn")
        .join("tools")
        .join("greet.codex");
    fs::create_dir_all(fn_file.parent().expect("fn parent")).expect("fn dir");
    fs::write(
        &fn_file,
        "#: Say hello\nfn tools.greet(name) {\n  \"hi \" + name\n}\n",
    )
    .expect("fn file");
    let output = fixture.run_mcp(
        &["mcp"],
        &[
            request(
                1,
                "tools/call",
                json!({"name": "resolve", "arguments": {"path": fixture.cell("EDITOR")}}),
                None,
                None,
            ),
            request(
                2,
                "tools/call",
                json!({"name": "resolve", "arguments": {"path": fixture.cell("EDITOR")}}),
                None,
                Some("hermes"),
            ),
            request(
                3,
                "tools/call",
                json!({"name": "resolve", "arguments": {"path": fixture.cell("EDITOR")}}),
                Some(&token),
                None,
            ),
            request(
                4,
                "tools/call",
                json!({"name": "resolve", "arguments": {"path": format!("fs.\"{}\"", outside_dir.display())}}),
                Some(&token),
                None,
            ),
            request(
                5,
                "tools/call",
                json!({"name": "resolve", "arguments": {"path": "fn.user.tools.greet"}}),
                None,
                None,
            ),
            request(
                6,
                "tools/call",
                json!({"name": "status", "arguments": {}}),
                None,
                None,
            ),
        ],
    );
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let responses = json_responses(&output);
    assert_eq!(responses.len(), 6);
    for index in [0usize, 1] {
        assert_eq!(
            error_code(&responses[index]),
            "E_GRANT_DENIED",
            "response: {}",
            responses[index]
        );
        let message = responses[index]["result"]["structuredContent"]["message"]
            .as_str()
            .unwrap_or("");
        assert!(
            message.contains("agents/") && message.contains(".toml"),
            "{message}"
        );
    }
    assert_eq!(responses[2]["result"]["isError"], json!(false));
    assert_eq!(
        responses[2]["result"]["structuredContent"]["value"],
        json!(["vim"])
    );
    assert_eq!(error_code(&responses[3]), "E_GRANT_DENIED");
    assert_eq!(responses[4]["result"]["isError"], json!(false));
    assert_eq!(
        responses[4]["result"]["structuredContent"]["cell"],
        json!("fn.user.tools.greet")
    );
    assert_eq!(responses[5]["result"]["isError"], json!(false));
}

#[test]
fn mcp_tool_list_filters_write_exec_and_read_only() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("writer", &[&fixture.fish_dir], true, &["git"]);
    let output = fixture.run_mcp(
        &["mcp"],
        &[
            request(1, "tools/list", json!({}), Some(&token), None),
            request(2, "tools/list", json!({}), None, None),
        ],
    );
    assert!(output.status.success());
    let responses = json_responses(&output);
    let writer_tools = tool_names(&responses[0]);
    for expected in [
        "resolve", "children", "recall", "mutate", "exec", "status", "jobs",
    ] {
        assert!(
            writer_tools.contains(&expected.to_string()),
            "{writer_tools:?}"
        );
    }
    let unknown_tools = tool_names(&responses[1]);
    assert!(!unknown_tools.contains(&"mutate".to_string()));
    assert!(!unknown_tools.contains(&"exec".to_string()));

    let read_only = fixture.run_mcp(
        &["mcp", "--read-only"],
        &[
            request(3, "tools/list", json!({}), Some(&token), None),
            request(
                4,
                "tools/call",
                json!({"name": "mutate", "arguments": {"path": fixture.cell("EDITOR"), "op": "set", "value": "\"vi\""}}),
                Some(&token),
                None,
            ),
            request(
                5,
                "tools/call",
                json!({"name": "exec", "arguments": {"binary": "git", "argv": []}}),
                Some(&token),
                None,
            ),
        ],
    );
    assert!(read_only.status.success());
    let responses = json_responses(&read_only);
    let tools = tool_names(&responses[0]);
    assert!(!tools.contains(&"mutate".to_string()));
    assert!(!tools.contains(&"exec".to_string()));
    assert_eq!(error_code(&responses[1]), "E_GRANT_DENIED");
    assert!(
        responses[1]["result"]["structuredContent"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("read-only bridge")
    );
    assert_eq!(error_code(&responses[2]), "E_GRANT_DENIED");
    assert!(
        responses[2]["result"]["structuredContent"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("read-only bridge")
    );
}

#[test]
fn audit_view_filters_json_verify_and_tamper_detection() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], false, &[]);
    let outside_dir = fixture.home.join("outside");
    fs::create_dir_all(&outside_dir).expect("outside dir");
    let calls = fixture.run_mcp(
        &["mcp"],
        &[
            request(
                1,
                "tools/call",
                json!({"name": "resolve", "arguments": {"path": fixture.cell("EDITOR")}}),
                Some(&token),
                None,
            ),
            request(
                2,
                "tools/call",
                json!({"name": "resolve", "arguments": {"path": format!("fs.\"{}\"", outside_dir.display())}}),
                Some(&token),
                None,
            ),
            request(
                3,
                "tools/call",
                json!({"name": "resolve", "arguments": {"path": fixture.cell("EDITOR")}}),
                None,
                None,
            ),
            request(
                4,
                "tools/call",
                json!({"name": "status", "arguments": {}}),
                Some(&token),
                None,
            ),
        ],
    );
    assert!(
        calls.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&calls.stderr)
    );

    let table = fixture.command(&["audit"]).output().expect("audit");
    assert!(
        table.status.success(),
        "stderr: {} stdout: {}",
        String::from_utf8_lossy(&table.stderr),
        String::from_utf8_lossy(&table.stdout)
    );
    let table_text = String::from_utf8_lossy(&table.stdout).to_string();
    assert!(table_text.contains("timestamp"));
    assert!(table_text.contains("hermes"));
    assert!(table_text.contains("unknown"));
    assert_eq!(
        table_text.lines().count(),
        4,
        "3 calls + header, status excluded: {table_text}"
    );

    let json_out = fixture
        .command(&["audit", "--json"])
        .output()
        .expect("audit json");
    assert!(json_out.status.success());
    let records: Vec<Value> = String::from_utf8_lossy(&json_out.stdout)
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record"))
        .collect();
    assert_eq!(records.len(), 3);
    for field in [
        "ts",
        "agent",
        "op",
        "path",
        "base_hash",
        "new_hash",
        "result",
        "code",
        "duration_ms",
        "warnings",
        "prev_hash",
    ] {
        assert!(records[0].get(field).is_some(), "missing {field}");
    }
    assert_eq!(records[0]["prev_hash"], Value::Null);
    assert!(
        records
            .iter()
            .any(|record| record["agent"] == json!("hermes") && record["result"] == json!("ok")),
        "{records:?}"
    );
    assert!(
        records
            .iter()
            .any(|record| record["code"] == json!("E_GRANT_DENIED")),
        "{records:?}"
    );
    assert!(
        records
            .iter()
            .any(|record| record["agent"] == json!("unknown")),
        "{records:?}"
    );

    let by_path = fixture
        .command(&["audit", "--path", "config.\"", "--json"])
        .output()
        .expect("audit path");
    assert!(by_path.status.success());
    let path_lines: Vec<Value> = String::from_utf8_lossy(&by_path.stdout)
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record"))
        .collect();
    assert_eq!(path_lines.len(), 2);
    assert!(path_lines.iter().all(|record| {
        record["path"]
            .as_str()
            .unwrap_or("")
            .starts_with("config.\"")
    }));

    let future = fixture
        .command(&["audit", "--since", "2030-01-01T00:00:00Z"])
        .output()
        .expect("audit since future");
    assert!(future.status.success());
    assert!(future.stdout.is_empty());

    let past = fixture
        .command(&["audit", "--since", "2020-01-01T00:00:00Z"])
        .output()
        .expect("audit since past");
    assert!(past.status.success());
    assert_eq!(String::from_utf8_lossy(&past.stdout).lines().count(), 4);

    let verified = fixture
        .command(&["audit", "--verify"])
        .output()
        .expect("audit verify");
    assert!(verified.status.success());
    assert_eq!(String::from_utf8_lossy(&verified.stdout).trim(), "ok");

    let audit_path = fixture.state_dir.join("audit.jsonl");
    let raw = fs::read_to_string(&audit_path).expect("audit raw");
    let mut lines: Vec<String> = raw.lines().map(str::to_string).collect();
    let target = lines
        .iter()
        .position(|line| line.contains("\"hermes\""))
        .expect("hermes line");
    let expected_line = target + 1;
    lines[target] = lines[target].replace("\"hermes\"", "\"tampered\"");
    fs::write(&audit_path, format!("{}\n", lines.join("\n"))).expect("tamper");
    let broken = fixture
        .command(&["audit", "--verify"])
        .output()
        .expect("audit verify broken");
    assert_eq!(broken.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&broken.stderr);
    assert!(stderr.contains("audit.jsonl"), "stderr: {stderr}");
    assert!(
        stderr.contains(&expected_line.to_string()),
        "stderr: {stderr}"
    );
}

#[test]
fn audit_missing_file_is_empty_exit_zero() {
    let fixture = Fixture::new();
    let output = fixture.command(&["audit"]).output().expect("audit");
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    let verify = fixture
        .command(&["audit", "--verify"])
        .output()
        .expect("audit verify");
    assert!(verify.status.success());
}

#[test]
fn read_only_false_write_false_mutate_denied_and_pin_checked() {
    let fixture = Fixture::new();
    let reader_token = fixture.install_agent("reader", &[&fixture.fish_dir], false, &[]);
    let writer_token = fixture.install_agent("writer", &[&fixture.fish_dir], true, &["git"]);
    let output = fixture.run_mcp(
        &["mcp"],
        &[
            request(
                1,
                "tools/call",
                json!({"name": "mutate", "arguments": {"path": fixture.cell("EDITOR"), "op": "set", "value": "\"vi\""}}),
                Some(&reader_token),
                None,
            ),
            request(
                2,
                "tools/call",
                json!({"name": "resolve", "arguments": {"path": fixture.cell("EDITOR")}}),
                Some(&writer_token),
                None,
            ),
        ],
    );
    assert!(output.status.success());
    let responses = json_responses(&output);
    assert_eq!(
        error_code(&responses[0]),
        "E_GRANT_DENIED",
        "response: {}",
        responses[0]
    );
    assert_eq!(
        responses[1]["result"]["isError"],
        json!(false),
        "response: {}",
        responses[1]
    );

    let pinned = fixture.run_mcp(
        &["mcp", "--agent", "writer"],
        &[request(
            3,
            "tools/call",
            json!({"name": "resolve", "arguments": {"path": fixture.cell("EDITOR")}}),
            Some(&reader_token),
            None,
        )],
    );
    assert!(pinned.status.success());
    let responses = json_responses(&pinned);
    assert_eq!(error_code(&responses[0]), "E_GRANT_DENIED");
}
