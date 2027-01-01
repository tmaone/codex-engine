//! T196 (ORD-192) — the mountable sources through the CLI and the live mount: `seed`, `models`,
//! `claims`, `sessions` mount read-only and their files match the stores; the `graph` source
//! mounts the control filesystem and a write to a value file is a `codex set` through the gate
//! and the audit. On a host without FUSE-T (CI) the live legs return early; the plan and status
//! shapes are exercised in `mount_live.rs` and `codex-vfs`'s own tests.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use serde_json::Value;
use tempfile::TempDir;

fn codex_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_codex"))
}

fn fuse_t_present() -> bool {
    cfg!(target_os = "macos")
        && [
            "/usr/local/lib/libfuse-t.dylib",
            "/opt/homebrew/lib/libfuse-t.dylib",
        ]
        .iter()
        .any(|path| Path::new(path).exists())
}

struct Node {
    home: PathBuf,
    state: PathBuf,
}

impl Node {
    fn new(root: &Path, name: &str) -> Self {
        let home = root.join(name).join("home");
        let state = root.join(name).join("state");
        std::fs::create_dir_all(&home).expect("home");
        std::fs::create_dir_all(&state).expect("state");
        Self { home, state }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(codex_bin());
        command
            .args(args)
            .env_clear()
            .env(
                "PATH",
                "/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin",
            )
            .env("HOME", &self.home)
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_KEYCHAIN_FILE", self.state.join("keychain.json"))
            .env("USER", "tester")
            .env("TMPDIR", &self.home)
            .current_dir(&self.home);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run codex")
    }

    fn json(&self, args: &[&str]) -> Value {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "codex {args:?} failed: {}\n{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice(&output.stdout).expect("json stdout")
    }
}

struct Cleanup {
    mounts: Vec<(u32, String)>,
    states: Vec<PathBuf>,
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        for (pid, mountpoint) in &self.mounts {
            let _ = Command::new("/bin/kill")
                .args(["-TERM", &pid.to_string()])
                .stderr(Stdio::null())
                .status();
            for _ in 0..30 {
                if !is_mounted(mountpoint) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = Command::new("/bin/kill")
                .args(["-KILL", &pid.to_string()])
                .stderr(Stdio::null())
                .status();
            if is_mounted(mountpoint) {
                let _ = Command::new("/sbin/umount")
                    .args(["-f", mountpoint])
                    .stderr(Stdio::null())
                    .status();
            }
        }
        for state in &self.states {
            stop_mountd(state);
        }
    }
}

fn stop_mountd(state: &Path) {
    use codex_vfs::control::{ControlRequest, control_call, control_socket, runtime_dir};
    let pid = control_call(state, &ControlRequest::List)
        .ok()
        .and_then(|value| value["daemon"]["pid"].as_u64());
    let _ = control_call(state, &ControlRequest::Stop);
    for _ in 0..40 {
        if !control_socket(state).exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    if let Some(pid) = pid {
        let _ = Command::new("/bin/kill")
            .args(["-TERM", &pid.to_string()])
            .stderr(Stdio::null())
            .status();
        for _ in 0..20 {
            if !control_socket(state).exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = Command::new("/bin/kill")
            .args(["-KILL", &pid.to_string()])
            .stderr(Stdio::null())
            .status();
    }
    // a daemon that does not answer the control socket is still findable by its state dir
    let state_text = state.display().to_string();
    if let Ok(output) = Command::new("/usr/bin/pgrep")
        .args([
            "-f",
            &format!("codex-mountd serve --state-dir {state_text}"),
        ])
        .output()
    {
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let _ = Command::new("/bin/kill")
                .args(["-TERM", line.trim()])
                .stderr(Stdio::null())
                .status();
        }
    }
    let dir = runtime_dir(state);
    for _ in 0..10 {
        if !dir.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn is_mounted(mountpoint: &str) -> bool {
    let Ok(output) = Command::new("/sbin/mount").output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let resolved = std::fs::canonicalize(mountpoint)
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_else(|_| mountpoint.to_string());
    text.lines().any(|line| {
        line.contains(&format!(" on {mountpoint} ")) || line.contains(&format!(" on {resolved} "))
    })
}

fn wait_for(what: &str, timeout: Duration, mut check: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + timeout;
    while std::time::Instant::now() < deadline {
        if check() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("timed out waiting for {what}");
}

/// Mount a local source and return the mount record.
fn mount_source(
    node: &Node,
    root: &Path,
    name: &str,
    extra: &[&str],
    cleanup: &mut Cleanup,
) -> (PathBuf, Value) {
    let mountpoint = root.join(format!("mp-{}", name));
    std::fs::create_dir_all(&mountpoint).expect("mountpoint");
    let mp = mountpoint.to_string_lossy().to_string();
    let mut args: Vec<String> = vec![
        "mount".to_string(),
        "--source".to_string(),
        name.to_string(),
        "--mountpoint".to_string(),
        mp.clone(),
        "--json".to_string(),
    ];
    args.extend(extra.iter().map(|arg| (*arg).to_string()));
    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
    let mounted = node.json(&borrowed);
    assert_eq!(mounted["mounted"], true, "{mounted}");
    assert_eq!(mounted["source"], name, "{mounted}");
    let pid = u32::try_from(mounted["pid"].as_u64().expect("pid")).expect("pid");
    cleanup.mounts.push((pid, mp.clone()));
    (mountpoint, mounted)
}

#[test]
fn the_read_only_sources_mount_and_show_their_stores() {
    if !fuse_t_present() {
        eprintln!("FUSE-T is not installed on this host: the sources' live mount test is skipped");
        return;
    }
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let node = Node::new(&root, "sources");
    let mut cleanup = Cleanup {
        mounts: Vec::new(),
        states: vec![node.state.clone()],
    };

    // fixtures for the stores: a model store, a claim ledger, a session journal
    let models = root.join("models");
    std::fs::create_dir_all(models.join("shard")).expect("models dir");
    std::fs::write(models.join("tiny.gguf"), b"GGUF\x01\x02").expect("weight");
    std::fs::write(models.join("shard/part.gguf"), b"part").expect("shard");
    let claims = root.join("claims");
    std::fs::create_dir_all(claims.join("arch-files")).expect("claims dir");
    let shard = "{\"claim_id\":\"c1\",\"subject\":\"arch/files\"}\n";
    std::fs::write(claims.join("arch-files/2026-12-26.jsonl"), shard).expect("shard");
    std::fs::write(claims.join("claims.db"), b"sqlite").expect("db");
    let sessions = node.state.join("sessions");
    std::fs::create_dir_all(&sessions).expect("sessions dir");
    let session_out = node.run(&["session", "new", "--cwd", "/tmp"]);
    assert!(session_out.status.success(), "{session_out:?}");

    // seed
    let (seed_mp, seed_record) = mount_source(&node, &root, "seed", &[], &mut cleanup);
    assert_eq!(seed_record["fsname"], "codex:seed", "{seed_record}");
    assert_eq!(seed_record["capabilities"]["xattr"], false);
    assert_eq!(seed_record["capabilities"]["case_sensitive"], true);
    let version = std::fs::read_to_string(seed_mp.join("version")).expect("seed version");
    assert_eq!(version.trim().len(), 64, "{version}");
    let rules: Value =
        serde_json::from_str(&std::fs::read_to_string(seed_mp.join("rules.json")).expect("rules"))
            .expect("rules json");
    assert!(rules["types"].as_u64().unwrap_or(0) > 0, "{rules}");
    let mut names: Vec<String> = std::fs::read_dir(&seed_mp)
        .expect("ls seed")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec!["built", "refreshed", "rules.json", "types.json", "version"]
    );

    // models
    let (models_mp, models_record) = mount_source(
        &node,
        &root,
        "models",
        &["--root", &models.to_string_lossy()],
        &mut cleanup,
    );
    assert_eq!(models_record["fsname"], "codex:models");
    assert_eq!(
        std::fs::read(models_mp.join("tiny.gguf")).expect("weight"),
        b"GGUF\x01\x02"
    );
    let provenance: Value = serde_json::from_str(
        &std::fs::read_to_string(models_mp.join("tiny.gguf.provenance.json")).expect("provenance"),
    )
    .expect("provenance json");
    assert_eq!(provenance["name"], "tiny.gguf");
    assert_eq!(provenance["size"], 6);
    assert_eq!(
        std::fs::read(models_mp.join("shard/part.gguf")).expect("shard"),
        b"part"
    );
    // a write into a read-only source fails and leaves the store alone
    let _ = std::fs::write(models_mp.join("new.gguf"), b"x");
    assert!(
        !models.join("new.gguf").exists(),
        "no write reached the store"
    );

    // claims
    let (claims_mp, claims_record) = mount_source(
        &node,
        &root,
        "claims",
        &["--root", &claims.to_string_lossy()],
        &mut cleanup,
    );
    assert_eq!(claims_record["fsname"], "codex:claims");
    assert_eq!(
        std::fs::read_to_string(claims_mp.join("arch-files/2026-12-26.jsonl")).expect("shard"),
        shard
    );
    let ledger_names: Vec<String> = std::fs::read_dir(&claims_mp)
        .expect("ls claims")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        ledger_names.contains(&"arch-files".to_string()),
        "{ledger_names:?}"
    );
    assert!(
        !ledger_names.contains(&"claims.db".to_string()),
        "the sqlite index is not a shard"
    );

    // sessions
    let (sessions_mp, sessions_record) = mount_source(&node, &root, "sessions", &[], &mut cleanup);
    assert_eq!(sessions_record["fsname"], "codex:sessions");
    let journals: Vec<String> = std::fs::read_dir(&sessions_mp)
        .expect("ls sessions")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        journals.iter().any(|name| name.ends_with(".session")),
        "{journals:?}"
    );
    let journal = journals
        .iter()
        .find(|name| name.ends_with(".session"))
        .expect("a journal")
        .clone();
    let text = std::fs::read_to_string(sessions_mp.join(&journal)).expect("journal");
    assert!(text.starts_with('{'), "the card is the first line: {text}");

    // status lists every volume with its source and capability set
    let status = node.json(&["mount", "status", "--json"]);
    let volumes = status["mountd"]["volumes"].as_array().expect("volumes");
    assert_eq!(volumes.len(), 4, "{status}");
    for volume in volumes {
        assert_eq!(volume["capabilities"]["xattr"], false, "{volume}");
        assert!(volume["source"]["kind"].is_string(), "{volume}");
        assert_eq!(volume["read_only"], true, "{volume}");
    }
    let kinds: Vec<&str> = volumes
        .iter()
        .filter_map(|volume| volume["kind"].as_str())
        .collect();
    for kind in ["seed", "models", "claims", "sessions"] {
        assert!(kinds.contains(&kind), "{kinds:?}");
    }

    // unmount everything
    for mountpoint in [seed_mp, models_mp, claims_mp, sessions_mp] {
        let mp = mountpoint.to_string_lossy().to_string();
        let unmounted = node.json(&["unmount", &mp, "--json"]);
        assert_eq!(unmounted["still_mounted"], false, "{unmounted}");
        assert!(!is_mounted(&mp), "{mp} left the mount table");
    }
    cleanup.mounts.clear();
    let status = node.json(&["mount", "status", "--json"]);
    assert_eq!(
        status["mountd"]["volumes"].as_array().map(Vec::len),
        Some(0),
        "{status}"
    );
}

#[test]
fn the_graph_mount_reads_a_value_and_a_write_commits_through_the_gate() {
    if !fuse_t_present() {
        eprintln!("FUSE-T is not installed on this host: the graph mount test is skipped");
        return;
    }
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let node = Node::new(&root, "graph");
    let mut cleanup = Cleanup {
        mounts: Vec::new(),
        states: vec![node.state.clone()],
    };

    // 1. the read-only default: the `env` domain
    let (env_mp, env_record) =
        mount_source(&node, &root, "graph", &["--domain", "env"], &mut cleanup);
    assert_eq!(env_record["fsname"], "codex:graph", "{env_record}");
    assert_eq!(env_record["read_only"], true, "{env_record}");
    assert_eq!(
        std::fs::read_to_string(env_mp.join("PATH@kind"))
            .expect("PATH@kind")
            .trim(),
        "env"
    );
    let value: Value = serde_json::from_str(
        &std::fs::read_to_string(env_mp.join("PATH@value")).expect("PATH@value"),
    )
    .expect("the value file is JSON");
    assert!(value.is_array() || value.is_string(), "{value}");
    assert!(env_mp.join("PATH@type").exists());
    // the read-only graph volume refuses a write
    let _ = std::fs::write(env_mp.join("PATH@value"), b"\"x\"");
    wait_for(
        "the refused write to settle",
        Duration::from_secs(2),
        || {
            std::fs::read_to_string(env_mp.join("PATH@kind"))
                .map(|kind| kind.trim() == "env")
                .unwrap_or(false)
        },
    );
    let unmounted = node.json(&["unmount", &env_mp.to_string_lossy(), "--json"]);
    assert_eq!(unmounted["still_mounted"], false);
    cleanup.mounts.clear();

    // 2. the gate-written path: the `config` domain (`--rw`)
    let config = root.join("codex.fish");
    std::fs::write(&config, "set -gx GREETING old\n").expect("config");
    let (config_mp, config_record) = mount_source(
        &node,
        &root,
        "graph",
        &["--domain", "config", "--rw"],
        &mut cleanup,
    );
    assert_eq!(config_record["read_only"], false, "{config_record}");
    let file = codex_vfs::graph::encode_segment(&config.to_string_lossy());
    let cell_dir = config_mp.join(&file);
    // the file segment is a directory the graph lists as empty (it does not enumerate config
    // files) but resolves on demand
    assert!(
        std::fs::read_dir(&cell_dir).is_ok(),
        "the config file segment resolves as a directory"
    );
    let before = std::fs::read_to_string(cell_dir.join("GREETING@value")).expect("GREETING@value");
    assert_eq!(
        before.trim().trim_end_matches('\0'),
        "[\"old\"]",
        "{before:?}"
    );
    // the write: through the mount, through the gate, into the file
    std::fs::write(cell_dir.join("GREETING@value"), "[\"new\"]").expect("write the value file");
    wait_for(
        "the gate to commit the write",
        Duration::from_secs(10),
        || {
            std::fs::read_to_string(&config)
                .map(|text| text.contains("new") && !text.contains(" old"))
                .unwrap_or(false)
        },
    );
    let after = std::fs::read_to_string(&config).expect("config after");
    assert!(after.contains("GREETING"), "{after}");
    // the audit: the gate's history carries the mount's audit tag
    let history = node.state.join("history");
    let mut found = false;
    if let Ok(entries) = std::fs::read_dir(&history) {
        for entry in entries.flatten() {
            let path = entry.path();
            let files: Vec<PathBuf> = if path.is_dir() {
                std::fs::read_dir(&path)
                    .map(|inner| inner.flatten().map(|file| file.path()).collect())
                    .unwrap_or_default()
            } else {
                vec![path]
            };
            for file in files {
                if let Ok(text) = std::fs::read_to_string(&file)
                    && text.contains("codex-mountd[mount:graph]")
                {
                    found = true;
                }
            }
        }
    }
    assert!(found, "the history line carries the mount's audit tag");
    // the graph now reads the committed value (the NFS front-end may pad to the cached size)
    let value = std::fs::read_to_string(cell_dir.join("GREETING@value")).expect("GREETING@value");
    assert_eq!(
        value.trim().trim_end_matches('\0'),
        "[\"new\"]",
        "{value:?}"
    );

    // 3. the recorded spec round-trips in the spec book
    let specs = std::fs::read_to_string(node.state.join("mountd/specs.json")).expect("specs");
    assert!(specs.contains("\"source\": \"graph\""), "{specs}");
    assert!(specs.contains("\"prefix\": \"config\""), "{specs}");
    assert!(specs.contains("\"grant\": \"codex-set\""), "{specs}");

    let unmounted = node.json(&["unmount", &config_mp.to_string_lossy(), "--json"]);
    assert_eq!(unmounted["still_mounted"], false);
    cleanup.mounts.clear();
}
