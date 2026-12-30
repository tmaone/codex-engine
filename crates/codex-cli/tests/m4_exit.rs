//! T132: the M4 exit harness — a scripted raw JSON-RPC client over the real `codex mcp` stdio
//! process, in a temporary HOME/CODEX_* environment. No new tool behaviour is implemented here.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

const FISH_FIXTURE: &str = "\
# fixture fish config for the M4 exit harness
# comments must survive every mutation
fish_add_path ~/.local/bin
set -gx EDITOR vim
set -gx WORKER_PROCESSES 4
set -gx PATH /usr/local/bin /usr/bin /bin
";

const PATH_ADDED: &str = "/opt/codex/bin";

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
    outside_config: PathBuf,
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
        let elsewhere = home.join("elsewhere");
        fs::create_dir_all(&fish_dir).expect("fish dir");
        fs::create_dir_all(&elsewhere).expect("outside dir");
        fs::create_dir_all(&config_home).expect("config home");
        fs::create_dir_all(&state_dir).expect("state dir");
        fs::create_dir_all(&bin_dir).expect("bin dir");
        let fish_config = fish_dir.join("config.fish");
        fs::write(&fish_config, FISH_FIXTURE).expect("write config.fish");
        let outside_config = elsewhere.join("outside.fish");
        fs::write(&outside_config, "set -gx OUTSIDE one\n").expect("write outside.fish");
        Self {
            _dir: dir,
            home,
            cache,
            config_home,
            state_dir,
            bin_dir,
            fish_dir,
            fish_config,
            outside_config,
        }
    }

    fn path_env(&self) -> std::ffi::OsString {
        let mut paths = vec![self.bin_dir.clone()];
        if let Some(host) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&host));
        }
        std::env::join_paths(paths).expect("join PATH")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(bin());
        command
            .args(args)
            .env_clear()
            .env("PATH", self.path_env())
            .env("HOME", &self.home)
            .env("CODEX_CACHE_DIR", &self.cache)
            .env("CODEX_CONFIG_HOME", &self.config_home)
            .env("CODEX_STATE_DIR", &self.state_dir);
        command
    }

    fn install_agent(&self, id: &str, roots: &[&Path], confirm: &str) -> String {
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
        let body = format!(
            "id = \"{id}\"\ntoken_file = \"{}\"\nroots = [{}]\nwrite = true\nexec = {{ allow = [\"git\"], max_output = \"1MB\", timeout_ms = 10000 }}\nnetwork = false\nconfirm = \"{confirm}\"\n",
            token_path
                .display()
                .to_string()
                .replace('\\', "\\\\")
                .replace('"', "\\\""),
            roots_toml.join(", "),
        );
        fs::write(&config_path, body).expect("write agent config");
        token
    }

    fn cell(&self, file: &Path, key: &str) -> String {
        format!("config.\"{}\".{key}", file.display())
    }

    fn run_cli(&self, args: &[&str]) -> std::process::Output {
        self.command(args).output().expect("run codex")
    }

    fn audit_verify(&self) -> std::process::Output {
        self.run_cli(&["audit", "--verify"])
    }
}

fn meta(token: Option<&str>) -> Value {
    let mut value = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {}
    });
    if let Some(token) = token {
        value
            .as_object_mut()
            .expect("meta object")
            .insert("codex/agent_token".to_string(), json!(token));
    }
    value
}

fn request(id: u64, token: Option<&str>, method: &str, mut params: Value) -> Value {
    if let Some(object) = params.as_object_mut() {
        object.insert("_meta".to_string(), meta(token));
    }
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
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

fn resource_uri(cell_path: &str) -> String {
    format!("codex://node/{}", percent_encode(cell_path))
}

/// A raw JSON-RPC 2026-07-28 stdio client. It archives server notifications while waiting for
/// responses, so a `notifications/resources/updated` that arrives before a commit response is not
/// lost.
struct McpClient {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    responses: Vec<Value>,
    notifications: Vec<Value>,
    _reader: JoinHandle<()>,
}

impl McpClient {
    fn spawn(mut command: Command) -> Self {
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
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
            responses: Vec::new(),
            notifications: Vec::new(),
            _reader: reader,
        }
    }

    fn send(&mut self, message: &Value) {
        let line = serde_json::to_string(message).expect("serialize request");
        writeln!(self.stdin, "{line}").expect("write request");
        self.stdin.flush().expect("flush");
    }

    fn read_line(&mut self, deadline: Instant) -> Option<Value> {
        let remaining = deadline.checked_duration_since(Instant::now())?;
        let line = self.lines.recv_timeout(remaining).ok()?;
        serde_json::from_str(&line).ok()
    }

    fn wait_response(&mut self, id: u64, timeout: Duration) -> Value {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(index) = self
                .responses
                .iter()
                .position(|response| response["id"] == json!(id))
            {
                return self.responses.remove(index);
            }
            let line = self
                .read_line(deadline)
                .unwrap_or_else(|| panic!("no response for id {id} within {timeout:?}"));
            if line.get("method").is_some() {
                self.notifications.push(line);
            } else {
                self.responses.push(line);
            }
        }
    }

    fn wait_notification(
        &mut self,
        timeout: Duration,
        predicate: impl Fn(&Value) -> bool,
    ) -> Value {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(index) = self.notifications.iter().position(&predicate) {
                return self.notifications.remove(index);
            }
            let line = self
                .read_line(deadline)
                .unwrap_or_else(|| panic!("no matching notification within {timeout:?}"));
            if line.get("method").is_some() {
                self.notifications.push(line);
            } else {
                self.responses.push(line);
            }
        }
    }

    fn rpc(&mut self, id: u64, token: Option<&str>, method: &str, params: Value) -> Value {
        self.send(&request(id, token, method, params));
        let response = self.wait_response(id, Duration::from_secs(5));
        assert!(
            response.get("error").is_none(),
            "JSON-RPC error for {method}: {response}"
        );
        response
    }

    fn call_tool(&mut self, id: u64, token: &str, name: &str, arguments: Value) -> Value {
        self.rpc(
            id,
            Some(token),
            "tools/call",
            json!({"name": name, "arguments": arguments}),
        )
    }

    fn close(mut self) {
        drop(self.stdin);
        let status = self.child.wait().expect("wait codex mcp");
        assert_eq!(status.code(), Some(0), "codex mcp exited with {status:?}");
    }
}

fn ok_structured(response: &Value) -> &Value {
    assert_eq!(
        response["result"]["isError"],
        json!(false),
        "tool call failed: {response}"
    );
    &response["result"]["structuredContent"]
}

fn error_code(response: &Value) -> &str {
    assert_eq!(
        response["result"]["isError"],
        json!(true),
        "expected tool error: {response}"
    );
    response["result"]["structuredContent"]["code"]
        .as_str()
        .unwrap_or("")
}

#[test]
fn m4_exit_session_resolve_recall_mutate_denials_resources_and_audit() {
    let fixture = Fixture::new();
    let hermes = fixture.install_agent("hermes", &[&fixture.fish_dir], "outside_roots");
    let strict = fixture.install_agent("strict", &[&fixture.fish_dir], "never");
    let confirmer = fixture.install_agent("confirmer", &[&fixture.fish_dir], "always");

    let rebuilt = fixture.run_cli(&["index", "rebuild", "--json"]);
    assert!(
        rebuilt.status.success(),
        "index rebuild stderr: {}",
        String::from_utf8_lossy(&rebuilt.stderr)
    );

    let original_bytes = fs::read(&fixture.fish_config).expect("read original config.fish");
    let outside_before = fs::read(&fixture.outside_config).expect("read outside.fish");
    let editor_cell = fixture.cell(&fixture.fish_config, "EDITOR");
    let path_cell = fixture.cell(&fixture.fish_config, "PATH");
    let outside_cell = fixture.cell(&fixture.outside_config, "OUTSIDE");
    let path_uri = resource_uri(&path_cell);
    let value_before_path = json!(["/usr/local/bin", "/usr/bin", "/bin"]);
    let value_after_path = json!(["/usr/local/bin", "/usr/bin", "/bin", PATH_ADDED]);

    let mut client = McpClient::spawn(fixture.command(&["mcp"]));

    // 1. tools/list: the seven tools, schemas and annotations.
    let listed = client.rpc(1, Some(&hermes), "tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().expect("tools array");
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
        let name = tool["name"].as_str().unwrap_or("");
        assert!(
            tool.get("outputSchema").is_some(),
            "outputSchema for {name}"
        );
        let annotations = tool
            .get("annotations")
            .unwrap_or_else(|| panic!("annotations for {name}"));
        match name {
            "resolve" | "children" | "recall" | "status" | "jobs" | "intent.plan"
            | "intent.verify" | "intent.report" => {
                assert_eq!(annotations["readOnlyHint"], json!(true), "{name}");
                assert_eq!(annotations["idempotentHint"], json!(true), "{name}");
                assert_eq!(annotations["destructiveHint"], json!(false), "{name}");
            }
            "mutate" => {
                assert_eq!(annotations["readOnlyHint"], json!(false));
                assert_eq!(annotations["destructiveHint"], json!(true));
                assert_eq!(annotations["idempotentHint"], json!(false));
                assert_eq!(annotations["openWorldHint"], json!(false));
            }
            "intent.run" => {
                assert_eq!(annotations["readOnlyHint"], json!(false));
                assert_eq!(annotations["destructiveHint"], json!(true));
                assert_eq!(annotations["idempotentHint"], json!(false));
                assert_eq!(annotations["openWorldHint"], json!(false));
            }
            "exec" => {
                assert_eq!(annotations["readOnlyHint"], json!(false));
                assert_eq!(annotations["destructiveHint"], json!(true));
                assert_eq!(annotations["idempotentHint"], json!(false));
                assert_eq!(annotations["openWorldHint"], json!(true));
            }
            other => panic!("unexpected tool `{other}`"),
        }
    }

    // 2. resolve the EDITOR cell with the agent token in `_meta`.
    let resolved = client.call_tool(
        2,
        &hermes,
        "resolve",
        json!({"path": editor_cell, "facets": ["@value", "@type", "@meta"]}),
    );
    let resolved = ok_structured(&resolved);
    assert_eq!(resolved["value"], json!(["vim"]));
    assert_eq!(resolved["facets"]["value"], json!(["vim"]));
    assert!(
        resolved["facets"]["meta"]["source"]
            .as_str()
            .is_some_and(|source| source.contains("config.fish"))
    );
    assert_eq!(resolved["ttlMs"], json!(1000));
    assert_eq!(resolved["cacheScope"], json!("private"));

    // 3. recall `path`: cards naming the PATH cell, never a bare string. The fish file scope
    // is passed explicitly so the test is host-independent; the grant check still applies
    // (and is exercised independently by the root-starvation regression).
    let recall_scope = format!("config.\"{}\"", fixture.fish_config.display());
    let recalled_response = client.call_tool(
        3,
        &hermes,
        "recall",
        json!({"intent": "path", "limit": 8, "scope": recall_scope}),
    );
    let recalled = ok_structured(&recalled_response);
    let cards = recalled["cards"].as_array().expect("cards array");
    assert!(!cards.is_empty(), "recall cards: {recalled}");
    assert!(
        cards.iter().all(|card| card.is_object()
            && card["cell_path"].is_string()
            && card["rank"].is_number()),
        "every recall hit must be a card object: {cards:?}"
    );
    assert!(
        cards
            .iter()
            .any(|card| card["cell_path"] == json!(path_cell)),
        "recall cards must name the PATH cell {path_cell}: {cards:?}"
    );
    assert!(recalled["total"].as_u64().is_some_and(|total| total >= 1));
    let recall_text = recalled_response["result"]["content"][0]["text"]
        .as_str()
        .expect("recall text mirror");
    assert!(recall_text.contains("cell_path"), "{recall_text}");
    assert!(recall_text.contains(&path_cell), "{recall_text}");

    // 4. resources/read the EDITOR cell → JSON contents.
    let read = client.rpc(
        4,
        Some(&hermes),
        "resources/read",
        json!({"uri": resource_uri(&editor_cell)}),
    );
    let contents = read["result"]["contents"]
        .as_array()
        .expect("resource contents");
    assert_eq!(contents.len(), 1);
    assert_eq!(contents[0]["mimeType"], json!("application/json"));
    let body: Value = serde_json::from_str(contents[0]["text"].as_str().expect("resource text"))
        .expect("resource JSON body");
    assert_eq!(body["cell"], json!(editor_cell));
    assert_eq!(body["value"], json!(["vim"]));
    assert_eq!(body["ttlMs"], json!(1000));
    assert_eq!(body["cacheScope"], json!("private"));
    assert_eq!(read["result"]["ttlMs"], json!(1000));
    assert_eq!(read["result"]["cacheScope"], json!("private"));

    // 5. mutate PATH dry-run → plan, nothing written. Inside the agent's roots under
    // `confirm = outside_roots`, T129/§19.2 needs no confirm token.
    let dry = client.call_tool(
        5,
        &hermes,
        "mutate",
        json!({"path": path_cell, "op": "set", "value": value_after_path, "dry_run": true}),
    );
    let dry = ok_structured(&dry);
    assert_eq!(dry["dry_run"], json!(true));
    assert_eq!(dry["committed"], json!(false));
    assert_eq!(dry["needs_confirm"], json!(false));
    assert!(dry.get("confirm_token").is_none_or(Value::is_null));
    assert!(
        dry["plan"].as_array().is_some_and(|plan| !plan.is_empty()),
        "dry-run plan: {dry}"
    );
    assert_eq!(
        fs::read(&fixture.fish_config).expect("read after dry run"),
        original_bytes
    );

    // Subscribe to the PATH resource before the mutating commit.
    client.send(&request(
        6,
        Some(&hermes),
        "subscriptions/listen",
        json!({"notifications": {"resourceSubscriptions": [path_uri]}}),
    ));
    let ack = client.wait_notification(Duration::from_secs(5), |line| {
        line["method"] == json!("notifications/subscriptions/acknowledged")
    });
    assert_eq!(
        ack["params"]["notifications"]["resourceSubscriptions"],
        json!([path_uri])
    );

    // 6. mutate PATH with a new JSON-RPC id → committed; the file keeps its comments.
    let commit = client.call_tool(
        7,
        &hermes,
        "mutate",
        json!({"path": path_cell, "op": "set", "value": value_after_path}),
    );
    let commit = ok_structured(&commit);
    assert_eq!(commit["committed"], json!(true));
    assert!(commit["new_hash"].as_str().is_some());
    let after_commit = fs::read_to_string(&fixture.fish_config).expect("read after commit");
    assert!(after_commit.contains("# fixture fish config for the M4 exit harness"));
    assert!(after_commit.contains("# comments must survive every mutation"));
    assert!(after_commit.contains("fish_add_path ~/.local/bin"));
    assert!(after_commit.contains("set -gx EDITOR vim"));
    assert!(
        after_commit.contains("set -gx PATH /usr/local/bin /usr/bin /bin /opt/codex/bin"),
        "{after_commit}"
    );

    // 7. The subscription receives the change notification with the subscribed uri.
    let update = client.wait_notification(Duration::from_secs(2), |line| {
        line["method"] == json!("notifications/resources/updated")
            && line["params"]["uri"] == json!(path_uri)
    });
    assert_eq!(update["params"]["uri"], json!(path_uri));

    let resolve_new = client.call_tool(
        8,
        &hermes,
        "resolve",
        json!({"path": path_cell, "facets": ["@value"]}),
    );
    assert_eq!(ok_structured(&resolve_new)["value"], value_after_path);

    // 8. CLI rollback after the hermes commit restores config.fish byte-for-byte; the bridge
    // resolves the old value again.
    let rollback_hermes = fixture.run_cli(&["rollback", &path_cell]);
    assert!(
        rollback_hermes.status.success(),
        "rollback after hermes commit stderr: {}",
        String::from_utf8_lossy(&rollback_hermes.stderr)
    );
    assert_eq!(
        fs::read(&fixture.fish_config).expect("read after hermes rollback"),
        original_bytes,
        "codex rollback must restore config.fish byte-for-byte after the hermes commit"
    );
    let resolve_rolled_back = client.call_tool(
        9,
        &hermes,
        "resolve",
        json!({"path": path_cell, "facets": ["@value"]}),
    );
    assert_eq!(
        ok_structured(&resolve_rolled_back)["value"],
        value_before_path
    );

    // 7 (confirm-token round trip on the same PATH cell): `confirmer` is `confirm = always`;
    // dry-run issues a one-shot token without writing, and a different request id commits it.
    let confirm_dry = client.call_tool(
        20,
        &confirmer,
        "mutate",
        json!({"path": path_cell, "op": "set", "value": value_after_path, "dry_run": true}),
    );
    let confirm_dry = ok_structured(&confirm_dry);
    assert_eq!(confirm_dry["needs_confirm"], json!(true));
    assert_eq!(confirm_dry["committed"], json!(false));
    let confirm_token = confirm_dry["confirm_token"]
        .as_str()
        .expect("confirm_token from dry-run")
        .to_string();
    assert_eq!(confirm_dry["expires_in_s"], json!(600));
    assert_eq!(
        fs::read(&fixture.fish_config).expect("config.fish after confirm dry run"),
        original_bytes
    );
    let confirm_commit = client.call_tool(
        21,
        &confirmer,
        "mutate",
        json!({
            "path": path_cell,
            "op": "set",
            "value": value_after_path,
            "confirm_token": confirm_token
        }),
    );
    let confirm_commit = ok_structured(&confirm_commit);
    assert_eq!(confirm_commit["committed"], json!(true));
    let confirm_after = fs::read_to_string(&fixture.fish_config).expect("read config.fish");
    assert!(confirm_after.contains("# fixture fish config for the M4 exit harness"));
    assert!(confirm_after.contains("# comments must survive every mutation"));
    assert!(
        confirm_after.contains("set -gx PATH /usr/local/bin /usr/bin /bin /opt/codex/bin"),
        "{confirm_after}"
    );
    let confirm_resolved = client.call_tool(
        22,
        &confirmer,
        "resolve",
        json!({"path": path_cell, "facets": ["@value"]}),
    );
    assert_eq!(ok_structured(&confirm_resolved)["value"], value_after_path);
    let rollback_confirm = fixture.run_cli(&["rollback", &path_cell]);
    assert!(
        rollback_confirm.status.success(),
        "rollback after confirm commit stderr: {}",
        String::from_utf8_lossy(&rollback_confirm.stderr)
    );
    assert_eq!(
        fs::read(&fixture.fish_config).expect("read after confirm rollback"),
        original_bytes,
        "codex rollback must restore config.fish byte-for-byte after the confirm-token commit"
    );

    // The bridge also resolves the old value after the confirm-token rollback.
    let resolve_after_confirm = client.call_tool(
        23,
        &hermes,
        "resolve",
        json!({"path": path_cell, "facets": ["@value"]}),
    );
    assert_eq!(
        ok_structured(&resolve_after_confirm)["value"],
        value_before_path
    );

    // 9. A write outside the roots: E_NEEDS_CONFIRM without a token, and a hard E_GRANT_DENIED
    // under confirm = never; neither changes the file.
    let outside_needs = client.call_tool(
        10,
        &hermes,
        "mutate",
        json!({"path": outside_cell, "op": "set", "value": ["two"]}),
    );
    assert_eq!(error_code(&outside_needs), "E_NEEDS_CONFIRM");
    assert_eq!(
        fs::read(&fixture.outside_config).expect("read outside after needs-confirm"),
        outside_before
    );
    let outside_denied = client.call_tool(
        11,
        &strict,
        "mutate",
        json!({"path": outside_cell, "op": "set", "value": ["two"]}),
    );
    assert_eq!(error_code(&outside_denied), "E_GRANT_DENIED");
    assert_eq!(
        fs::read(&fixture.outside_config).expect("read outside after denial"),
        outside_before
    );

    // 10. exec: the allowlisted git works; an unlisted binary is denied.
    let git = client.call_tool(
        12,
        &hermes,
        "exec",
        json!({"binary": "git", "argv": ["--version"]}),
    );
    let git = ok_structured(&git);
    assert_eq!(git["status"], json!(0));
    assert!(
        git["stdout"]
            .as_str()
            .is_some_and(|stdout| stdout.starts_with("git version")),
        "exec stdout: {git}"
    );
    assert_eq!(git["ttlMs"], json!(0));
    assert_eq!(git["cacheScope"], json!("private"));
    let denied = client.call_tool(13, &hermes, "exec", json!({"binary": "rm", "argv": []}));
    assert_eq!(error_code(&denied), "E_GRANT_DENIED");

    client.close();

    // 11. Audit verify exits 0 and the chain carries the session's calls.
    let verify = fixture.audit_verify();
    assert!(
        verify.status.success(),
        "audit verify stderr: {}",
        String::from_utf8_lossy(&verify.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&verify.stdout).trim(), "ok");
    let audit_text =
        fs::read_to_string(fixture.state_dir.join("audit.jsonl")).expect("read audit.jsonl");
    let records: Vec<Value> = audit_text
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let ops: Vec<&str> = records
        .iter()
        .filter_map(|record| record["op"].as_str())
        .collect();
    for expected in ["resolve", "recall", "mutate", "exec", "resources/read"] {
        assert!(
            ops.contains(&expected),
            "audit ops missing {expected}: {ops:?}"
        );
    }
    assert!(
        records
            .iter()
            .any(|record| record["agent"] == json!("hermes")
                && record["op"] == json!("mutate")
                && record["result"] == json!("ok")),
        "the hermes mutate commit must be audited"
    );
    assert!(
        records
            .iter()
            .any(|record| record["agent"] == json!("strict")
                && record["op"] == json!("mutate")
                && record["code"] == json!("E_GRANT_DENIED")),
        "the strict denial must be audited"
    );
}
