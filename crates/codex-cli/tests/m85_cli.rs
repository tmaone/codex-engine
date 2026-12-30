//! T155 M8.5 acceptance: contract run/check/dry-run, blocked contract with holder and lease,
//! ambiguous slot counter `2/5`, `/usr/bin` denied with reason, `net.port.listen` partial.

use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    _dir: TempDir,
    config_home: PathBuf,
    work: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let config_home = dir.path().join("codex-home");
        let work = dir.path().join("work");
        std::fs::create_dir_all(&config_home).expect("config home");
        std::fs::create_dir_all(&work).expect("work dir");
        Self {
            _dir: dir,
            config_home,
            work,
        }
    }

    fn write_envelope(&self, name: &str, json: &str) -> PathBuf {
        let path = self.work.join(name);
        std::fs::write(&path, json).expect("write envelope");
        path
    }

    fn codex(&self, args: &[&str]) -> Output {
        Command::new(bin())
            .args(args)
            .env_clear()
            .env("PATH", "/bin:/usr/bin")
            .env("HOME", self._dir.path())
            .env("CODEX_CONFIG_HOME", &self.config_home)
            .output()
            .expect("run codex")
    }

    fn json(&self, args: &[&str]) -> Value {
        let output = self.codex(args);
        assert!(
            output.status.success(),
            "codex {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).expect("json stdout")
    }
}

const NESTED: &str = r#"{
  "id": "0195a3c8-0000-7000-8000-0000000000a1",
  "from": "user:tester",
  "nodes": [
    {"id": "cond", "kind": "condition", "cond": "true", "then": [
      {"id": "loop", "kind": "iterate", "over": "[1, 2, 3]", "as": "n", "do": [
        {"id": "double", "kind": "expr", "source": "n * 2"}
      ]}
    ]},
    {"id": "fan", "kind": "parallel", "branches": [
      {"id": "b1", "kind": "expr", "source": "1 + 1"},
      {"id": "b2", "kind": "cell", "path": "env.HOME"}
    ]}
  ],
  "postconditions": ["1 + 1 == 2"]
}"#;

#[test]
fn contract_run_nested_condition_iterate_parallel_returns_chain() {
    let fixture = Fixture::new();
    let path = fixture.write_envelope("nested.json", NESTED);
    let value = fixture.json(&["contract", "run", path.to_str().unwrap(), "--json"]);
    assert_eq!(value["state"], "ok");
    assert_eq!(value["summary"]["failed"], 0);
    let nodes = value["nodes"].as_array().expect("nodes");
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0]["kind"], "condition");
    assert_eq!(nodes[0]["children"][0]["kind"], "iterate");
    assert_eq!(
        nodes[0]["children"][0]["children"]
            .as_array()
            .map(|a| a.len()),
        Some(3)
    );
    assert_eq!(nodes[1]["kind"], "parallel");
    assert_eq!(nodes[1]["children"].as_array().map(|a| a.len()), Some(2));
    assert_eq!(value["postconditions"][0]["ok"], true);
}

#[test]
fn contract_check_and_dry_run_do_not_spawn_tools() {
    let fixture = Fixture::new();
    let envelope = r#"{
      "id": "0195a3c8-0000-7000-8000-0000000000a2",
      "from": "user:tester",
      "nodes": [{"id": "tool", "kind": "tool", "card": "echo", "argv": ["hello"]}]
    }"#;
    let path = fixture.write_envelope("tool.json", envelope);

    let check = fixture.json(&["contract", "check", path.to_str().unwrap(), "--json"]);
    assert_eq!(check["state"], "ok");
    assert_eq!(check["nodes"][0]["state"], "skipped");

    let dry = fixture.json(&["contract", "dry-run", path.to_str().unwrap(), "--json"]);
    assert_eq!(dry["state"], "ok");
    assert_eq!(dry["nodes"][0]["state"], "deferred");
    assert_eq!(dry["nodes"][0]["out"]["spawned"], false);
}

#[test]
fn blocked_contract_shows_holder_and_lease() {
    let fixture = Fixture::new();
    let first = fixture.write_envelope(
        "first.json",
        r#"{
          "id": "0195a3c8-0000-7000-8000-0000000000b1",
          "from": "user:tester",
          "annotations": {"label": "first writer"},
          "nodes": [{"id": "read", "kind": "cell", "path": "env.HOME"}]
        }"#,
    );
    let second = fixture.write_envelope(
        "second.json",
        r#"{
          "id": "0195a3c8-0000-7000-8000-0000000000b2",
          "from": "user:tester",
          "nodes": [{"id": "read", "kind": "cell", "path": "env.HOME"}]
        }"#,
    );

    let held = fixture.json(&[
        "contract",
        "run",
        first.to_str().unwrap(),
        "--lease",
        "prefix:/tmp/m85-cli-write",
        "--ttl",
        "120",
        "--hold",
        "--json",
    ]);
    assert_eq!(held["state"], "ok");
    assert_eq!(held["lease"]["held"], true);

    let blocked = fixture.json(&[
        "contract",
        "run",
        second.to_str().unwrap(),
        "--lease",
        "prefix:/tmp/m85-cli-write",
        "--json",
    ]);
    assert_eq!(blocked["admission"], "queued");
    assert_eq!(
        blocked["blocked_by"],
        "0195a3c8-0000-7000-8000-0000000000b1"
    );
    assert_eq!(blocked["holder"], "0195a3c8-0000-7000-8000-0000000000b1");
    assert!(blocked["lease_remaining"].as_u64().unwrap_or(0) > 0);
    assert_eq!(blocked["queue_position"], 1);

    let status = fixture.json(&["contract", "status", "--json"]);
    let queue = status["queue"].as_array().expect("queue");
    assert_eq!(queue.len(), 1);
    assert_eq!(queue[0]["holder"], "0195a3c8-0000-7000-8000-0000000000b1");
    assert!(queue[0]["lease_remaining"].as_u64().unwrap_or(0) > 0);
    let leases = status["leases"].as_array().expect("leases");
    assert_eq!(leases.len(), 1);
}

#[test]
fn ambiguous_slot_shows_two_of_five_candidates() {
    let fixture = Fixture::new();
    let value = fixture.json(&[
        "slot",
        "resolve",
        "path",
        "data",
        "--index",
        "data-one,data-two,data-three>0,data-four>0,data-five>0",
        "--json",
    ]);
    assert_eq!(value["resolution"], "ambiguous");
    assert_eq!(value["counter"], "2/5");
    assert_eq!(value["shown"], 2);
    assert_eq!(value["total"], 5);
    assert_eq!(value["candidates"].as_array().map(|a| a.len()), Some(2));
}

#[test]
fn usr_bin_is_never_offered_and_says_why() {
    let fixture = Fixture::new();
    let value = fixture.json(&[
        "slot", "resolve", "path", "/usr/bin", "--effect", "write", "--index", "/usr/bin", "--json",
    ]);
    assert_eq!(value["resolution"], "unresolved");
    let excluded = value["excluded"].as_array().expect("excluded");
    assert_eq!(excluded.len(), 1);
    assert!(
        excluded[0]["reason"]
            .as_str()
            .unwrap_or("")
            .contains("slot.deny.write")
    );
}

#[test]
fn plan_returns_a_skeleton_with_typed_slots() {
    let fixture = Fixture::new();
    let value = fixture.json(&["plan", "find /tmp/data 3", "--json"]);
    assert_eq!(value["sentence"], "find /tmp/data 3");
    let slots = value["slots"].as_array().expect("slots");
    assert!(slots.iter().any(|slot| slot["type"]["kind"] == "path"));
    assert!(slots.iter().any(|slot| slot["type"]["kind"] == "number"));
    assert!(slots.iter().all(|slot| slot["value"]["state"] == "unbound"));
}

#[test]
fn net_port_listen_is_partial_unprivileged() {
    let root = Command::new("id")
        .arg("-u")
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim() == "0")
        .unwrap_or(false);
    if root {
        return; // the partial marking is for unprivileged processes
    }
    let fixture = Fixture::new();
    let output = fixture.codex(&["get", "net.port.listen@status"]);
    assert!(
        output.status.success(),
        "get failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("partial"), "status: {text}");
}
