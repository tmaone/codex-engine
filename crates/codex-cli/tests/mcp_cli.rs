//! T126 `codex mcp` end-to-end over stdio with a temporary HOME/XDG/CODEX_CACHE_DIR.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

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

fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn resource_uri(cell_path: &str, facet: Option<&str>) -> String {
    let mut uri = format!("codex://node/{}", percent_encode(cell_path));
    if let Some(facet) = facet {
        uri.push('@');
        uri.push_str(facet);
    }
    uri
}

struct McpProcess {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    _reader: JoinHandle<()>,
}

impl McpProcess {
    fn spawn(mut command: Command) -> Self {
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().expect("spawn codex mcp");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = child.stdout.take().expect("stdout");
        let (sender, lines): (Sender<String>, Receiver<String>) = channel();
        let reader = std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        if sender.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            child,
            stdin,
            lines,
            _reader: reader,
        }
    }

    fn send(&mut self, line: &str) {
        writeln!(self.stdin, "{line}").expect("write request");
        self.stdin.flush().expect("flush");
    }

    fn next_line(&self, timeout: Duration) -> Option<Value> {
        self.lines
            .recv_timeout(timeout)
            .ok()
            .and_then(|line| serde_json::from_str::<Value>(&line).ok())
    }

    fn next_matching(
        &self,
        timeout: Duration,
        predicate: impl Fn(&Value) -> bool,
    ) -> Option<Value> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.checked_duration_since(Instant::now())?;
            let line = self.next_line(remaining)?;
            if predicate(&line) {
                return Some(line);
            }
        }
    }

    fn expect_id(&self, id: u64, timeout: Duration) -> Value {
        self.next_matching(timeout, |line| line["id"] == json!(id))
            .unwrap_or_else(|| panic!("no response for id {id} within {timeout:?}"))
    }

    fn close(mut self) {
        drop(self.stdin);
        let status = self.child.wait().expect("wait codex mcp");
        assert_eq!(status.code(), Some(0));
    }
}

#[test]
fn stdio_resources_list_templates_and_read() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], false, &[]);
    let mut process = McpProcess::spawn(fixture.command(&["mcp"]));
    process.send(&token_request(
        10,
        "resources/list",
        json!({}),
        Some(&token),
        None,
    ));
    let list = process.expect_id(10, Duration::from_secs(5));
    assert!(list.get("error").is_none(), "list error: {list}");
    assert_eq!(list["result"]["ttlMs"], json!(5000));
    assert_eq!(list["result"]["cacheScope"], json!("private"));
    let resources = list["result"]["resources"].as_array().expect("resources");
    assert!(
        resources
            .iter()
            .any(|resource| resource["uri"] == json!("codex://node/"))
    );
    assert!(resources.iter().any(|resource| {
        resource["uri"]
            .as_str()
            .is_some_and(|uri| uri.contains("codex://node/fn"))
    }));

    process.send(&token_request(
        11,
        "resources/templates/list",
        json!({}),
        Some(&token),
        None,
    ));
    let templates = process.expect_id(11, Duration::from_secs(5));
    assert!(
        templates.get("error").is_none(),
        "templates error: {templates}"
    );
    let template_items = templates["result"]["resourceTemplates"]
        .as_array()
        .expect("resourceTemplates");
    assert!(
        template_items
            .iter()
            .any(|template| template["uriTemplate"] == json!("codex://node/{path}"))
    );

    let path = fixture.cell("EDITOR");
    let uri = resource_uri(&path, None);
    process.send(&token_request(
        12,
        "resources/read",
        json!({"uri": uri}),
        Some(&token),
        None,
    ));
    let read = process.expect_id(12, Duration::from_secs(5));
    assert!(read.get("error").is_none(), "read error: {read}");
    assert_eq!(read["result"]["ttlMs"], json!(1000));
    assert_eq!(read["result"]["cacheScope"], json!("private"));
    let contents = read["result"]["contents"].as_array().expect("contents");
    assert_eq!(contents.len(), 1);
    assert_eq!(contents[0]["uri"], json!(uri));
    assert_eq!(contents[0]["mimeType"], json!("application/json"));
    let body: Value =
        serde_json::from_str(contents[0]["text"].as_str().expect("text")).expect("node JSON");
    assert_eq!(body["cell"], json!(path));
    assert_eq!(body["value"], json!(["vim"]));
    assert_eq!(body["ttlMs"], json!(1000));
    assert_eq!(body["cacheScope"], json!("private"));

    let meta_uri = resource_uri(&path, Some("meta"));
    process.send(&token_request(
        13,
        "resources/read",
        json!({"uri": meta_uri}),
        Some(&token),
        None,
    ));
    let meta = process.expect_id(13, Duration::from_secs(5));
    assert!(meta.get("error").is_none(), "meta error: {meta}");
    let meta_body: Value = serde_json::from_str(
        meta["result"]["contents"][0]["text"]
            .as_str()
            .expect("meta text"),
    )
    .expect("meta JSON");
    assert!(
        meta_body["facets"]["meta"]["source"]
            .as_str()
            .is_some_and(|source| source.contains("config.fish"))
    );
    process.close();

    let verify = fixture
        .command(&["audit", "--verify"])
        .output()
        .expect("audit verify");
    assert!(verify.status.success());
    assert_eq!(String::from_utf8_lossy(&verify.stdout).trim(), "ok");
}

#[test]
fn stdio_subscription_change_noop_cancel_and_ttl() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], false, &[]);
    let path = fixture.cell("EDITOR");
    let uri = resource_uri(&path, None);
    let mut command = fixture.command(&["mcp"]);
    command
        .env("CODEX_MCP_SUBSCRIPTION_POLL_MS", "50")
        .env("CODEX_MCP_SUBSCRIPTION_TTL_MS", "5000");
    let mut process = McpProcess::spawn(command);
    process.send(&token_request(
        20,
        "subscriptions/listen",
        json!({"notifications": {"resourceSubscriptions": [uri]}}),
        Some(&token),
        None,
    ));
    let ack = process
        .next_matching(Duration::from_secs(5), |line| {
            line["method"] == json!("notifications/subscriptions/acknowledged")
        })
        .expect("subscription acknowledgement");
    assert_eq!(
        ack["params"]["notifications"]["resourceSubscriptions"],
        json!([uri])
    );

    fs::write(
        &fixture.fish_config,
        "set -gx EDITOR nvim\nset -gx WORKER_PROCESSES 4\n",
    )
    .expect("mutate fish config");
    let update = process
        .next_matching(Duration::from_secs(2), |line| {
            line["method"] == json!("notifications/resources/updated")
        })
        .expect("resource update notification within 2s");
    assert_eq!(update["params"]["uri"], json!(uri));

    let same = "set -gx EDITOR nvim\nset -gx WORKER_PROCESSES 4\n";
    fs::write(&fixture.fish_config, same).expect("no-op rewrite");
    let unexpected = process.next_line(Duration::from_millis(600));
    assert!(
        unexpected
            .as_ref()
            .is_none_or(|line| { line["method"] != json!("notifications/resources/updated") }),
        "unchanged rewrite must not notify: {unexpected:?}"
    );

    process.send(
        &json!({
            "jsonrpc": "2.0",
            "method": "notifications/cancelled",
            "params": {"requestId": 20}
        })
        .to_string(),
    );
    let after_cancel = process.next_line(Duration::from_millis(300));
    assert!(
        after_cancel
            .as_ref()
            .is_none_or(|line| { line["method"] != json!("notifications/resources/updated") }),
        "cancelled subscription must not notify: {after_cancel:?}"
    );
    process.send(&token_request(
        22,
        "resources/list",
        json!({}),
        Some(&token),
        None,
    ));
    let alive = process.expect_id(22, Duration::from_secs(2));
    assert!(alive.get("error").is_none(), "after cancel: {alive}");
    process.close();

    let mut ttl_command = fixture.command(&["mcp"]);
    ttl_command
        .env("CODEX_MCP_SUBSCRIPTION_POLL_MS", "50")
        .env("CODEX_MCP_SUBSCRIPTION_TTL_MS", "400");
    let mut ttl_process = McpProcess::spawn(ttl_command);
    ttl_process.send(&token_request(
        21,
        "subscriptions/listen",
        json!({"notifications": {"resourceSubscriptions": [uri]}}),
        Some(&token),
        None,
    ));
    ttl_process
        .next_matching(Duration::from_secs(5), |line| {
            line["method"] == json!("notifications/subscriptions/acknowledged")
        })
        .expect("ttl ack");
    let expired = ttl_process.expect_id(21, Duration::from_secs(2));
    assert!(
        expired.get("error").is_none(),
        "ttl final result: {expired}"
    );
    ttl_process.close();
}

#[test]
fn stdio_subscription_handle_cap_refuses_the_seventeenth() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("hermes", &[&fixture.fish_dir], false, &[]);
    let path = fixture.cell("EDITOR");
    let uri = resource_uri(&path, None);
    let mut command = fixture.command(&["mcp"]);
    command
        .env("CODEX_MCP_SUBSCRIPTION_POLL_MS", "50")
        .env("CODEX_MCP_SUBSCRIPTION_TTL_MS", "5000");
    let mut process = McpProcess::spawn(command);
    for index in 0..17u64 {
        process.send(&token_request(
            100 + index,
            "subscriptions/listen",
            json!({"notifications": {"resourceSubscriptions": [uri]}}),
            Some(&token),
            None,
        ));
    }
    let refused = process.next_matching(Duration::from_secs(5), |line| {
        line["id"]
            .as_u64()
            .is_some_and(|id| (100..117).contains(&id))
            && line["error"].is_object()
    });
    let refused = refused.expect("one subscription above the 16-handle cap must be refused");
    assert!(
        refused["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("E_VALIDATION")),
        "{refused}"
    );
    assert!(
        refused["error"]["data"]["code"] == json!("E_VALIDATION"),
        "{refused}"
    );
    process.close();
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
            "resolve",
            "children",
            "recall",
            "mutate",
            "exec",
            "status",
            "jobs",
            "intent.plan",
            "intent.run",
            "intent.verify",
            "intent.report"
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
