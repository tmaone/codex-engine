//! T126 `codex mcp` end-to-end over stdio with a temporary HOME/XDG/CODEX_CACHE_DIR.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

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
        let config_home = dir.path().join("codex-config");
        let state_dir = dir.path().join("state");
        let bin_dir = dir.path().join("bin");
        let fish_dir = home.join(".config").join("fish");
        fs::create_dir_all(&fish_dir).expect("fish dir");
        fs::create_dir_all(&config_home).expect("config home");
        fs::create_dir_all(&state_dir).expect("state dir");
        fs::create_dir_all(&bin_dir).expect("bin dir");
        let fish_config = fish_dir.join("config.fish");
        fs::write(
            &fish_config,
            "set -gx EDITOR vim\nset -gx WORKER_PROCESSES 4\n",
        )
        .expect("write config.fish");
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

    fn install_agent(
        &self,
        id: &str,
        roots: &[&std::path::Path],
        write: bool,
        exec_allow: &[&str],
    ) -> String {
        let output = self
            .command(&["agents", "init", id])
            .output()
            .expect("run codex agents init");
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
            .map(|root| {
                format!(
                    "\"{}\"",
                    root.display()
                        .to_string()
                        .replace('\\', "\\\\")
                        .replace('"', "\\\"")
                )
            })
            .collect();
        let allow_toml: Vec<String> = exec_allow
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect();
        let body = format!(
            "id = \"{id}\"\ntoken_file = \"{}\"\nroots = [{}]\nwrite = {write}\nexec = {{ allow = [{}], max_output = \"1MB\", timeout_ms = 10000 }}\nnetwork = false\nconfirm = \"always\"\n",
            token_path.display().to_string().replace('\\', "\\\\"),
            roots_toml.join(", "),
            allow_toml.join(", "),
        );
        fs::write(&config_path, body).expect("write agent config");
        token
    }
}

fn meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {}
    })
}

fn token_request(
    id: u64,
    method: &str,
    mut params: Value,
    token: Option<&str>,
    spoof_name: Option<&str>,
) -> String {
    if let Some(object) = params.as_object_mut() {
        let mut meta_object = meta();
        if let Some(token) = token {
            meta_object
                .as_object_mut()
                .expect("meta object")
                .insert("codex/agent_token".to_string(), json!(token));
        }
        if let Some(name) = spoof_name {
            meta_object.as_object_mut().expect("meta object").insert(
                "io.modelcontextprotocol/clientInfo".to_string(),
                json!({"name": name, "version": "0"}),
            );
        }
        object.insert("_meta".to_string(), meta_object);
    }
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

fn run_lines(fixture: &Fixture, args: &[&str], lines: &[String]) -> std::process::Output {
    let mut child = fixture
        .command(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn codex mcp");
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        for line in lines {
            writeln!(stdin, "{line}").expect("write request");
        }
        stdin.flush().expect("flush");
    }
    drop(child.stdin.take());
    child.wait_with_output().expect("wait codex mcp")
}

fn lines_of(output: &std::process::Output) -> Vec<Value> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect()
}

#[test]
fn tools_list_round_trips_over_stdio_and_exits_zero_on_eof() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], true, &["git"]);
    let mut child = fixture
        .command(&["mcp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn codex mcp");
    let line = token_request(1, "tools/list", json!({}), Some(&token), None);
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        writeln!(stdin, "{line}").expect("write request");
        stdin.flush().expect("flush");
    }
    let stdout = child.stdout.take().expect("stdout");
    let mut reader = BufReader::new(stdout);
    let mut response_line = String::new();
    reader.read_line(&mut response_line).expect("read response");
    let response: Value = serde_json::from_str(&response_line).expect("json response");
    assert_eq!(response["id"], json!(1));
    let tools = response["result"]["tools"].as_array().expect("tools");
    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(
        names,
        vec![
            "resolve", "children", "recall", "mutate", "exec", "status", "jobs"
        ]
    );
    for tool in tools {
        assert!(
            tool.get("outputSchema").is_some(),
            "missing outputSchema for {tool}"
        );
        assert!(
            tool.get("annotations").is_some(),
            "missing annotations for {tool}"
        );
    }
    drop(child.stdin.take());
    let status = child.wait().expect("wait");
    assert_eq!(status.code(), Some(0));
    let mut rest = String::new();
    reader.read_line(&mut rest).expect("read eof");
    assert!(rest.is_empty(), "no extra stdout line: {rest:?}");
}

#[test]
fn stdio_resolve_returns_structured_content_and_text_mirror() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("tester", &[&fixture.fish_dir], false, &[]);
    let path = fixture.cell("EDITOR");
    let lines = vec![
        token_request(
            2,
            "tools/call",
            json!({
                "name": "resolve",
                "arguments": {
                    "path": path,
                    "facets": ["@value", "@type", "@meta"]
                }
            }),
            Some(&token),
            None,
        ),
        token_request(
            3,
            "tools/call",
            json!({"name": "status", "arguments": {}}),
            Some(&token),
            None,
        ),
    ];
    let output = run_lines(
        &fixture,
        &["mcp", "--read-only", "--agent", "tester"],
        &lines,
    );
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let responses = lines_of(&output);
    assert_eq!(
        responses.len(),
        2,
        "stdout: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    let resolve = responses
        .iter()
        .find(|response| response["id"] == json!(2))
        .expect("resolve response");
    assert_eq!(resolve["result"]["isError"], json!(false));
    assert_eq!(
        resolve["result"]["structuredContent"]["value"],
        json!(["vim"])
    );
    assert_eq!(
        resolve["result"]["structuredContent"]["facets"]["value"],
        json!(["vim"])
    );
    assert_eq!(resolve["result"]["resultType"], json!("complete"));
    let content = resolve["result"]["content"][0]["text"]
        .as_str()
        .expect("text mirror");
    assert!(content.contains(&path), "text: {content}");
    assert!(content.contains("vim"));
    let status = responses
        .iter()
        .find(|response| response["id"] == json!(3))
        .expect("status response");
    assert_eq!(status["result"]["isError"], json!(false));
    assert_eq!(
        status["result"]["structuredContent"]["semantic"],
        Value::Null
    );
    assert_eq!(
        status["result"]["structuredContent"]["queue_depth"],
        json!(0)
    );
}

#[test]
fn stdio_malformed_request_is_handled_without_panicking() {
    let fixture = Fixture::new();
    let output = run_lines(&fixture, &["mcp"], &["{not json".to_string()]);
    assert!(
        output.status.code() == Some(0) || output.status.code() == Some(1),
        "unexpected status: {:?}, stderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !String::from_utf8_lossy(&output.stderr).contains("panicked"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn stdio_unsupported_tool_call_is_a_tool_error() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], true, &[]);
    let output = run_lines(
        &fixture,
        &["mcp"],
        &[token_request(
            4,
            "tools/call",
            json!({"name": "jobs", "arguments": {"op": "run"}}),
            Some(&token),
            None,
        )],
    );
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let responses = lines_of(&output);
    let response = responses.first().expect("response");
    assert_eq!(response["result"]["isError"], json!(true));
    assert_eq!(
        response["result"]["structuredContent"]["code"],
        json!("E_UNSUPPORTED")
    );
    assert_eq!(
        response["result"]["structuredContent"]["message"],
        json!("jobs run arrives in M6")
    );
}

#[test]
fn stdio_recall_round_trip_uses_temp_cache_dir() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], false, &[]);
    let built = fixture.command(&["index", "rebuild", "--json"]).output();
    let built = built.expect("run codex index rebuild");
    assert!(
        built.status.success(),
        "rebuild stderr: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let output = run_lines(
        &fixture,
        &["mcp"],
        &[token_request(
            5,
            "tools/call",
            json!({"name": "recall", "arguments": {"intent": "EDITOR", "limit": 4}}),
            Some(&token),
            None,
        )],
    );
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let responses = lines_of(&output);
    let response = responses.first().expect("recall response");
    assert_eq!(response["id"], json!(5));
    assert_eq!(response["result"]["isError"], json!(false));
    let structured = &response["result"]["structuredContent"];
    let cards = structured["cards"].as_array().expect("cards array");
    assert!(!cards.is_empty(), "structured: {structured}");
    assert_eq!(cards[0]["rank"], json!(1));
    assert!(cards[0]["match"].as_str().is_some());
    assert!(
        cards[0]["cell_path"]
            .as_str()
            .is_some_and(|path| path.ends_with(".EDITOR"))
    );
    assert!(structured["route_used"].is_array());
    assert!(structured["total"].as_u64().is_some_and(|total| total >= 1));
    assert_eq!(structured["index"]["schema_version"], json!(2));
    assert_eq!(structured["ttlMs"], json!(5000));
    assert_eq!(structured["cacheScope"], json!("private"));
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .expect("text mirror");
    assert!(text.contains("cell_path"));
    assert!(text.contains("result(s), route:"));
    assert!(text.contains("ttlMs 5000, scope private"));
}

#[test]
fn stdio_mutate_dry_run_token_commit_and_audit_verify() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], true, &[]);
    let path = fixture.cell("EDITOR");

    let dry_output = run_lines(
        &fixture,
        &["mcp"],
        &[token_request(
            6,
            "tools/call",
            json!({"name": "mutate", "arguments": {
                "path": path, "op": "set", "value": ["nvim"], "dry_run": true
            }}),
            Some(&token),
            None,
        )],
    );
    assert!(
        dry_output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&dry_output.stderr)
    );
    let dry_responses = lines_of(&dry_output);
    let dry = dry_responses.first().expect("dry response");
    assert_eq!(dry["result"]["isError"], json!(false));
    let structured = &dry["result"]["structuredContent"];
    assert_eq!(structured["dry_run"], json!(true));
    assert_eq!(structured["needs_confirm"], json!(true));
    assert_eq!(structured["committed"], json!(false));
    assert!(
        structured["plan"]
            .as_array()
            .is_some_and(|plan| !plan.is_empty())
    );
    let confirm_token = structured["confirm_token"]
        .as_str()
        .expect("confirm token")
        .to_string();
    assert_eq!(structured["expires_in_s"], json!(600));
    assert_eq!(
        fs::read_to_string(&fixture.fish_config).expect("read"),
        "set -gx EDITOR vim\nset -gx WORKER_PROCESSES 4\n"
    );

    let commit_output = run_lines(
        &fixture,
        &["mcp"],
        &[token_request(
            7,
            "tools/call",
            json!({"name": "mutate", "arguments": {
                "path": path, "op": "set", "value": ["nvim"], "confirm_token": confirm_token
            }}),
            Some(&token),
            None,
        )],
    );
    assert!(
        commit_output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&commit_output.stderr)
    );
    let commit_responses = lines_of(&commit_output);
    let commit = commit_responses.first().expect("commit response");
    assert_eq!(commit["result"]["isError"], json!(false));
    let committed = &commit["result"]["structuredContent"];
    assert_eq!(committed["committed"], json!(true));
    assert!(committed["new_hash"].as_str().is_some());
    assert_eq!(
        fs::read_to_string(&fixture.fish_config).expect("read"),
        "set -gx EDITOR nvim\nset -gx WORKER_PROCESSES 4\n"
    );

    let verify = fixture
        .command(&["audit", "--verify"])
        .output()
        .expect("audit verify");
    assert!(
        verify.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&verify.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&verify.stdout).trim(), "ok");
}

#[test]
fn stdio_exec_runs_allowlisted_absolute_binary_and_audits() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], true, &["/bin/echo"]);
    let output = run_lines(
        &fixture,
        &["mcp"],
        &[token_request(
            8,
            "tools/call",
            json!({"name": "exec", "arguments": {
                "binary": "/bin/echo", "argv": ["hello", "world"]
            }}),
            Some(&token),
            None,
        )],
    );
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let responses = lines_of(&output);
    let response = responses.first().expect("exec response");
    assert_eq!(response["result"]["isError"], json!(false));
    let structured = &response["result"]["structuredContent"];
    assert_eq!(structured["status"], json!(0));
    assert_eq!(structured["stdout"], json!("hello world\n"));
    assert_eq!(structured["binary"], json!("/bin/echo"));
    assert_eq!(structured["argv"], json!(["hello", "world"]));
    assert_eq!(structured["ttlMs"], json!(0));
    assert_eq!(structured["cacheScope"], json!("private"));
    assert!(
        response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .contains("hello world")
    );

    let verify = fixture
        .command(&["audit", "--verify"])
        .output()
        .expect("audit verify");
    assert!(
        verify.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&verify.stderr)
    );
}
