//! T184 (ORD-180) Convergence D: the §8 intent verbs on the language stdlib (plan / run with
//! the grant / verify), the `get(cell)` graph-read builtin, the TUI slot UI (ghost text that
//! Enter never accepts, the popup with its counter and navigation, `Ctrl+E` raw), and the
//! opt-in `net.addr.public` probe (off by default, cached with a TTL, failures as a reason).

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;
use tempfile::TempDir;

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    work: PathBuf,
    state: PathBuf,
    config: PathBuf,
    sessions: PathBuf,
    bin: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = fs::canonicalize(dir.path()).expect("canonical");
        let work = home.join("work");
        let state = home.join("state");
        let config = home.join("config");
        let sessions = home.join("sessions");
        let bin = home.join("bin");
        for path in [&work, &state, &config, &sessions, &bin] {
            fs::create_dir_all(path).expect("dir");
        }
        Self {
            _dir: dir,
            home,
            work,
            state,
            config,
            sessions,
            bin,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
        command
            .args(args)
            .current_dir(&self.work)
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("CODEX_CONFIG_HOME", self.config.join("codex"))
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_SESSION_DIR", &self.sessions)
            .env("PATH", "/usr/bin:/bin")
            .env_remove("CODEX_NET_PUBLIC_PROBE")
            .env_remove("CODEX_NET_PUBLIC_PROBE_URL")
            .env_remove("CODEX_NET_PUBLIC_TTL_SECS");
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run codex")
    }

    fn fake_program(&self, name: &str) {
        let path = self.bin.join(name);
        fs::write(&path, "#!/bin/sh\nexit 0\n").expect("script");
        let mut perms = fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).expect("chmod");
    }

    fn session_files(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![self.sessions.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|ext| ext == "session") {
                    out.push(path);
                }
            }
        }
        out
    }

    fn session_id(&self) -> String {
        let files = self.session_files();
        let path = files.first().expect("a session file");
        let name = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .to_string();
        name.trim_end_matches(".session")
            .split_once('-')
            .map(|(_, id)| id.to_string())
            .expect("id in name")
    }
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "invalid json: {error}\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

#[test]
fn intent_verbs_plan_register_a_cell_and_run_needs_the_grant() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.home.join("src")).expect("src");
    fs::create_dir_all(fixture.home.join("dst")).expect("dst");
    fs::write(fixture.home.join("src/a.txt"), "hi\n").expect("file");
    fixture.fake_program("brew");
    let bin_path = format!("{}:/usr/bin:/bin", fixture.bin.display());
    let run = |args: &[&str]| {
        fixture
            .command(args)
            .env("PATH", &bin_path)
            .output()
            .expect("run codex")
    };

    // plan: the sentence becomes a plan cell, registered before anything runs
    let program = fixture.home.join("plan.codex");
    fs::write(
        &program,
        "let p = intent.plan(\"move ~/src/a.txt to ~/dst/a.txt\")\np\n",
    )
    .expect("program");
    let planned = run(&["eval", "-f", &program.display().to_string(), "--json"]);
    assert!(
        planned.status.success(),
        "plan: {}",
        String::from_utf8_lossy(&planned.stderr)
    );
    let record = json(&planned);
    let id = record["id"].as_str().expect("intent id").to_string();
    assert_eq!(record["state"].as_str(), Some("planned"), "{record}");
    assert!(id.starts_with("01"), "a uuidv7 id: {id}");
    // the cell is resolvable through the graph with the §15 facets
    let goal = run(&["graph", "get", &format!("intent.\"{id}\"@goal"), "--json"]);
    assert!(goal.status.success());
    let goal_json = json(&goal);
    assert_eq!(
        goal_json["facets"]["goal"].as_str(),
        Some("move"),
        "{goal_json}"
    );
    let status = run(&["graph", "get", &format!("intent.\"{id}\"@status"), "--json"]);
    assert_eq!(json(&status)["facets"]["status"].as_str(), Some("planned"));
    let plan_facet = run(&["graph", "get", &format!("intent.\"{id}\"@plan"), "--json"]);
    let plan_json = json(&plan_facet);
    assert!(plan_json["facets"]["plan"].is_object(), "{plan_json}");

    // run without the grant: the typed grant error, nothing moved
    let refused = run(&["eval", &format!("intent.run(\"{id}\")")]);
    assert!(!refused.status.success());
    let err = String::from_utf8_lossy(&refused.stderr).to_string();
    assert!(
        err.contains("E_VALIDATION") && err.contains("write grant"),
        "typed grant error: {err}"
    );
    assert!(!fixture.home.join("dst/a.txt").exists(), "nothing moved");

    // with --grant: executes through the gate
    let executed = run(&[
        "eval",
        "--grant",
        &format!("intent.run(\"{id}\")"),
        "--json",
    ]);
    assert!(
        executed.status.success(),
        "grant run: {}",
        String::from_utf8_lossy(&executed.stderr)
    );
    let after = json(&executed);
    assert_eq!(after["state"].as_str(), Some("verified"), "{after}");
    assert!(fixture.home.join("dst/a.txt").exists(), "the move executed");
    assert!(!fixture.home.join("src/a.txt").exists());

    // verify returns the report; the cell's status facet follows the state
    let verified = run(&["eval", &format!("intent.verify(\"{id}\")"), "--json"]);
    assert!(verified.status.success());
    let report = json(&verified);
    assert_eq!(report["id"].as_str(), Some(id.as_str()), "{report}");
    assert_eq!(report["state"].as_str(), Some("verified"));
    let status = run(&["graph", "get", &format!("intent.\"{id}\"@status"), "--json"]);
    assert_eq!(json(&status)["facets"]["status"].as_str(), Some("verified"));

    // malformed input is a typed error value, never a panic
    let wrong_type = run(&["eval", "intent.plan(42)"]);
    assert!(!wrong_type.status.success());
    let err = String::from_utf8_lossy(&wrong_type.stderr).to_string();
    assert!(err.contains("E_TYPE"), "{err}");
    let missing = run(&["eval", "intent.plan()"]);
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("E_TYPE"));
    let unknown = run(&["eval", "intent.run(\"no-such-intent\")", "--grant"]);
    assert!(!unknown.status.success());
    let err = String::from_utf8_lossy(&unknown.stderr).to_string();
    assert!(err.contains("E_"), "typed error: {err}");
}

#[test]
fn the_get_builtin_reads_a_cell_through_the_host_graph() {
    let fixture = Fixture::new();
    // a value cell: env.CODEX_PROBE_VALUE
    let value = fixture
        .command(&["eval", "get(\"env.CODEX_PROBE_VALUE\")"])
        .env("CODEX_PROBE_VALUE", "hello-cell")
        .output()
        .expect("eval");
    assert!(
        value.status.success(),
        "{}",
        String::from_utf8_lossy(&value.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&value.stdout).trim(), "hello-cell");
    // shelved through JSON too: a list cell is a list
    let path_cell = fixture
        .command(&["eval", "get(\"env.CODEX_PROBE_VALUE\")", "--json"])
        .env("CODEX_PROBE_VALUE", "hello-cell")
        .output()
        .expect("eval");
    assert_eq!(json(&path_cell).as_str(), Some("hello-cell"));
    // an absent cell is the typed absence (`null`), not a crash
    let absent = fixture.run(&["eval", "get(\"env.CODEX_NO_SUCH_VAR_ZZ\")", "--json"]);
    assert!(absent.status.success());
    assert_eq!(json(&absent), Value::Null);
    // a `codex run` script shares the same builtin
    let script = fixture.home.join("read.codex");
    fs::write(&script, "get(\"env.CODEX_PROBE_VALUE\")\n").expect("script");
    let via_run = fixture
        .command(&["eval", "-f", &script.display().to_string()])
        .env("CODEX_PROBE_VALUE", "hello-cell")
        .output()
        .expect("script");
    assert!(
        via_run.status.success(),
        "{}",
        String::from_utf8_lossy(&via_run.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&via_run.stdout).trim(),
        "hello-cell"
    );
    // a graph cell with facets: bin.<name> exists when the fake program is on PATH
    fixture.fake_program("zzget");
    let bin_path = format!("{}:/usr/bin:/bin", fixture.bin.display());
    let bin_cell = fixture
        .command(&["eval", "get(\"bin.zzget\")", "--json"])
        .env("PATH", bin_path)
        .output()
        .expect("eval");
    assert!(
        bin_cell.status.success(),
        "{}",
        String::from_utf8_lossy(&bin_cell.stderr)
    );
    let text = String::from_utf8_lossy(&bin_cell.stdout);
    assert!(text.contains("zzget"), "the bin cell path: {text}");
    // a wrong-typed argument is a typed error
    let bad = fixture.run(&["eval", "get(7)"]);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("E_TYPE"));
}

#[test]
fn the_slot_ui_shows_a_ghost_enter_never_accepts_and_a_popup_that_navigates() {
    // one strong candidate: zzqx is the only program with prefix `zzq` on PATH
    let fixture = Fixture::new();
    fixture.fake_program("zzqx");
    let path = fixture.bin.display().to_string();
    let run = |args: &[&str]| {
        fixture
            .command(args)
            .env("PATH", &path)
            .output()
            .expect("run tui harness")
    };
    let shot = run(&["tui", "--harness", "keys:zzq", "--snapshot", "100x28"]);
    assert!(
        shot.status.success(),
        "{}",
        String::from_utf8_lossy(&shot.stderr)
    );
    let screen = String::from_utf8_lossy(&shot.stdout).to_string();
    assert!(
        screen.contains("› zzqx"),
        "the ghost completes the typed word: \n{screen}"
    );
    assert!(
        !screen.contains("command ·"),
        "no popup for one candidate:\n{screen}"
    );
    // Enter takes what was typed: the journal prompt record is `zzq`, never `zzqx`
    let enter_fixture = Fixture::new();
    enter_fixture.fake_program("zzqx");
    let enter_path = enter_fixture.bin.display().to_string();
    let entered = enter_fixture
        .command(&[
            "tui",
            "--harness",
            "keys:zzq{enter}",
            "--snapshot",
            "100x28",
        ])
        .env("PATH", &enter_path)
        .output()
        .expect("harness");
    assert!(entered.status.success());
    let id = enter_fixture.session_id();
    let show = enter_fixture.run(&["session", "show", &id, "--json"]);
    let json: Value = serde_json::from_slice(&show.stdout).expect("show --json");
    let prompts: Vec<&str> = json["records"]
        .as_array()
        .expect("records")
        .iter()
        .filter(|record| record["kind"].as_str() == Some("prompt"))
        .filter_map(|record| record["text"].as_str())
        .collect();
    assert_eq!(prompts, vec!["zzq"], "Enter submitted the typed text");
    // the ghost is dropped after Enter too (the second run's screen shows the empty prompt)
    assert!(
        !String::from_utf8_lossy(&entered.stdout).contains("zzqx"),
        "the ghost is dropped after Enter"
    );
    // Esc steps back popup/ghost → bare slot; Ctrl+E inserts the raw typed value
    let raw_fixture = Fixture::new();
    raw_fixture.fake_program("zzqx");
    let raw_path = raw_fixture.bin.display().to_string();
    let raw = raw_fixture
        .command(&[
            "tui",
            "--harness",
            "keys:zzq{ctrl-e}",
            "--snapshot",
            "100x28",
        ])
        .env("PATH", &raw_path)
        .output()
        .expect("harness");
    assert!(raw.status.success());
    let raw_id = raw_fixture.session_id();
    let show = raw_fixture.run(&["session", "show", &raw_id, "--json"]);
    let json: Value = serde_json::from_slice(&show.stdout).expect("show --json");
    let prompts: Vec<&str> = json["records"]
        .as_array()
        .expect("records")
        .iter()
        .filter(|record| record["kind"].as_str() == Some("prompt"))
        .filter_map(|record| record["text"].as_str())
        .collect();
    assert_eq!(prompts, vec!["zzq"], "Ctrl+E submits the raw typed value");

    // two or more candidates: the popup opens with rows, kind/source/evidence and a n/total count
    let popup = Fixture::new();
    for name in ["zzqa", "zzqb", "zzqc"] {
        popup.fake_program(name);
    }
    let popup_path = popup.bin.display().to_string();
    let run_popup = |script: &str| {
        popup
            .command(&["tui", "--harness", script, "--snapshot", "100x28"])
            .env("PATH", &popup_path)
            .output()
            .expect("harness")
    };
    let opened = run_popup("keys:zzq");
    assert!(opened.status.success());
    let screen = String::from_utf8_lossy(&opened.stdout).to_string();
    assert!(
        screen.contains("zzqa") && screen.contains("command · installed"),
        "rows:\n{screen}"
    );
    assert!(screen.contains("zzqb"), "rows:\n{screen}");
    assert!(screen.contains("1/3"), "the counter:\n{screen}");
    assert!(screen.contains("bin.zzqa"), "the evidence line:\n{screen}");
    assert!(
        !screen.contains("› zzqx"),
        "no ghost while the popup is open"
    );

    // arrows move the highlight and the counter follows
    let moved = run_popup("keys:zzq{down}{down}");
    let screen = String::from_utf8_lossy(&moved.stdout).to_string();
    assert!(
        screen.contains("▸ zzqc"),
        "down moves the highlight:\n{screen}"
    );
    assert!(screen.contains("3/3"), "the counter follows:\n{screen}");
    let up = run_popup("keys:zzq{down}{up}");
    let screen = String::from_utf8_lossy(&up.stdout).to_string();
    assert!(screen.contains("▸ zzqa"), "up returns:\n{screen}");
    assert!(screen.contains("1/3"), "{screen}");

    // Enter accepts the highlighted candidate (an explicit list choice)
    let accepted = run_popup("keys:zzq{down}{enter}");
    let screen = String::from_utf8_lossy(&accepted.stdout).to_string();
    assert!(
        screen.contains("› zzqb"),
        "Enter accepts the highlighted row:\n{screen}"
    );
    assert!(!screen.contains("1/3"), "the popup closed:\n{screen}");

    // Tab cycles the popup; Esc closes it; Ctrl+Space reopens it
    let cycled = run_popup("keys:zzq{tab}");
    let screen = String::from_utf8_lossy(&cycled.stdout).to_string();
    assert!(screen.contains("▸ zzqb"), "Tab cycles:\n{screen}");
    assert!(screen.contains("2/3"), "{screen}");
    let escaped = run_popup("keys:zzq{esc}");
    let screen = String::from_utf8_lossy(&escaped.stdout).to_string();
    assert!(
        !screen.contains("command ·"),
        "Esc closes the popup:\n{screen}"
    );
    assert!(screen.contains("› zzq"), "the typed text stays:\n{screen}");
    let reopened = run_popup("keys:zzq{esc}{ctrl-space}");
    let screen = String::from_utf8_lossy(&reopened.stdout).to_string();
    assert!(
        screen.contains("1/3"),
        "Ctrl+Space reopens the popup:\n{screen}"
    );

    // a slot with no candidates shows no ghost and no popup
    let none = run_popup("keys:nosuchprefix");
    let screen = String::from_utf8_lossy(&none.stdout).to_string();
    assert!(!screen.contains("command ·"), "no popup:\n{screen}");
    assert!(!screen.contains("1/"), "no counter:\n{screen}");
}

fn spawn_probe_server(body: &'static str) -> (String, Arc<AtomicUsize>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("addr");
    let hits = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&hits);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            counter.fetch_add(1, Ordering::SeqCst);
            let mut request = [0u8; 512];
            let _ = stream.read(&mut request);
            let response = format!("HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\n{body}\n");
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        }
    });
    (format!("http://{addr}/ip"), hits)
}

#[test]
fn net_addr_public_is_opt_in_cached_with_a_ttl_and_never_an_error() {
    let fixture = Fixture::new();
    let (url, hits) = spawn_probe_server("203.0.113.7");
    // default off: null with a reason, no probe was made (the loopback server stays untouched)
    let off = fixture
        .command(&[
            "graph",
            "get",
            "net.addr.public@status,@desc,@desc_origin",
            "--json",
        ])
        .env("CODEX_NET_PUBLIC_PROBE_URL", &url)
        .output()
        .expect("graph get");
    assert!(
        off.status.success(),
        "{}",
        String::from_utf8_lossy(&off.stderr)
    );
    let off_json = json(&off);
    assert!(off_json["value"].is_null(), "{off_json}");
    assert_eq!(off_json["facets"]["status"].as_str(), Some("off"));
    assert!(
        off_json["facets"]["desc"]
            .as_str()
            .is_some_and(|desc| desc.contains("opt-in probe off")),
        "{off_json}"
    );
    assert_eq!(hits.load(Ordering::SeqCst), 0, "no probe while off");

    // opt-in through the config file: the probe fills the cell, provenance `probe`
    let config_home = fixture.config.join("codex");
    fs::create_dir_all(&config_home).expect("config");
    fs::write(
        config_home.join("config.toml"),
        "[net]\npublic_probe = true\n",
    )
    .expect("config");
    let probed = fixture
        .command(&[
            "graph",
            "get",
            "net.addr.public@status,@desc,@desc_origin",
            "--json",
        ])
        .env("CODEX_NET_PUBLIC_PROBE_URL", &url)
        .output()
        .expect("graph get");
    assert!(probed.status.success());
    let probed_json = json(&probed);
    assert_eq!(
        probed_json["value"].as_str(),
        Some("203.0.113.7"),
        "{probed_json}"
    );
    assert_eq!(probed_json["facets"]["status"].as_str(), Some("ok"));
    assert_eq!(probed_json["facets"]["desc_origin"].as_str(), Some("probe"));
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // the second read is served from the cache: provenance marked `cached`, no second probe
    let cached = fixture
        .command(&[
            "graph",
            "get",
            "net.addr.public@status,@desc,@desc_origin",
            "--json",
        ])
        .env("CODEX_NET_PUBLIC_PROBE_URL", &url)
        .output()
        .expect("graph get");
    let cached_json = json(&cached);
    assert_eq!(cached_json["value"].as_str(), Some("203.0.113.7"));
    assert_eq!(
        cached_json["facets"]["desc_origin"].as_str(),
        Some("cached"),
        "the cache is marked in the provenance: {cached_json}"
    );
    assert_eq!(hits.load(Ordering::SeqCst), 1, "the cache answered");

    // TTL expiry re-probes
    let expired = fixture
        .command(&[
            "graph",
            "get",
            "net.addr.public@status,@desc,@desc_origin",
            "--json",
        ])
        .env("CODEX_NET_PUBLIC_PROBE_URL", &url)
        .env("CODEX_NET_PUBLIC_TTL_SECS", "0")
        .output()
        .expect("graph get");
    let expired_json = json(&expired);
    assert_eq!(
        expired_json["facets"]["desc_origin"].as_str(),
        Some("probe")
    );
    assert_eq!(
        hits.load(Ordering::SeqCst),
        2,
        "the expired entry re-probed"
    );

    // a probe failure is null with the reason, never an error
    let dead = fixture
        .command(&[
            "graph",
            "get",
            "net.addr.public@status,@desc,@desc_origin",
            "--json",
        ])
        .env("CODEX_NET_PUBLIC_PROBE_URL", "http://127.0.0.1:1/ip")
        .env("CODEX_NET_PUBLIC_TTL_SECS", "0")
        .output()
        .expect("graph get");
    assert!(dead.status.success(), "a failed probe is not an error exit");
    let dead_json = json(&dead);
    assert!(dead_json["value"].is_null(), "{dead_json}");
    assert_eq!(dead_json["facets"]["status"].as_str(), Some("probe-failed"));
    assert!(
        dead_json["facets"]["desc"]
            .as_str()
            .is_some_and(|desc| desc.contains("public probe failed")),
        "{dead_json}"
    );
    let _ = Path::new(".");
}
