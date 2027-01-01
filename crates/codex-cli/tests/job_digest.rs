//! T209 (ORD-205) — the job digest, the action cache and placement: `codex jobs submit|status|
//! result|cancel|cache`, `jobs.<id>.result` as a graph cell, the reuse policies, the typed
//! placement refusal and the provenance.

use std::process::Command;

use serde_json::Value;

struct Home {
    _dir: tempfile::TempDir,
    root: std::path::PathBuf,
}

impl Home {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = std::fs::canonicalize(dir.path()).expect("canonical");
        Self { _dir: dir, root }
    }

    fn script(&self, name: &str, text: &str) -> std::path::PathBuf {
        let path = self.root.join(name);
        std::fs::write(&path, text).expect("write the script");
        path
    }

    fn run_env(&self, args: &[&str], extra: &[(&str, &str)]) -> (bool, String, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
        command
            .args(args)
            .env("HOME", &self.root)
            .env("XDG_CONFIG_HOME", self.root.join(".config"))
            .env("CODEX_CONFIG_HOME", self.root.join(".config/codex"))
            .env("CODEX_STATE_DIR", self.root.join("state"))
            .env("PATH", "/usr/bin:/bin")
            .env("CODEX_NET_KEYSTORE", "file")
            .env("CODEX_KEYCHAIN_FILE", self.root.join("keychain.json"))
            .env_remove("CODEX_IROH_LOCAL")
            .env_remove("CODEX_LIBP2P_LOCAL")
            .env_remove("CODEX_NET_PUBLIC_PROBE");
        for (key, value) in extra {
            command.env(key, value);
        }
        let output = command.output().expect("run codex");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        )
    }

    fn run(&self, args: &[&str]) -> (bool, String, String) {
        self.run_env(args, &[])
    }

    fn json(&self, args: &[&str]) -> Value {
        let (ok, out, err) = self.run(args);
        assert!(ok, "codex {args:?} failed:\n{err}\n{out}");
        serde_json::from_str(&out).unwrap_or_else(|error| panic!("bad json: {error}\n{out}"))
    }

    /// `codex net init` so the node has an identity (the provenance node id).
    fn init_node(&self, name: &str) {
        let (ok, out, err) = self.run_env(&["net", "init", "home", "--node", name, "--json"], &[]);
        assert!(ok, "net init: {out}\n{err}");
    }

    fn node_id(&self) -> String {
        let text = std::fs::read_to_string(self.root.join("state/net/node.json"))
            .expect("node.json after net init");
        let value: Value = serde_json::from_str(&text).expect("json");
        value["node_id"].as_str().expect("node id").to_string()
    }
}

/// The local architecture, canonicalised as the placement stores it (`arm64` → `aarch64`).
fn arch() -> String {
    let raw = match Command::new("/usr/bin/uname").arg("-m").output() {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        }
        _ => std::env::consts::ARCH.to_string(),
    };
    match raw.as_str() {
        "arm64" | "arm64e" => "aarch64".to_string(),
        "amd64" | "x86-64" => "x86_64".to_string(),
        other => other.to_string(),
    }
}

#[test]
fn the_same_work_has_the_same_digest_on_two_nodes() {
    let alice = Home::new();
    let bob = Home::new();
    alice.init_node("alice");
    let script = "1 + 1\n";
    let path_a = alice.script("work.codex", script);
    let path_b = bob.script("work.codex", script);
    let need = format!("arch:{}", arch());

    let a = alice.json(&[
        "jobs",
        "submit",
        path_a.to_str().unwrap(),
        "--deterministic",
        "--need",
        &need,
        "--toolchain",
        "rustc=1.101.0",
        "--json",
    ]);
    let b = bob.json(&[
        "jobs",
        "submit",
        path_b.to_str().unwrap(),
        "--deterministic",
        "--need",
        &need,
        "--toolchain",
        "rustc=1.101.0",
        "--json",
    ]);
    assert_eq!(
        a["digest"], b["digest"],
        "the same work has the same digest on two nodes: {a} vs {b}"
    );
    assert!(a["digest"].as_str().expect("digest").starts_with("d1:"));
    assert_eq!(a["id"], b["id"], "the job id is the digest");
    assert_eq!(
        a["bundle"], b["bundle"],
        "the bundle id is the script's hash"
    );
    // the provenance names each node: alice's node id, bob's `local` (no node initialised)
    assert_eq!(a["provenance"]["node"], alice.node_id());
    assert_eq!(b["provenance"]["node"], "local");
    assert_ne!(a["provenance"]["node"], b["provenance"]["node"]);
    // the node identity is not in the digest inputs: the same digest, different provenance
    assert!(!a["digest"].as_str().expect("digest").contains("local"));
    // both ran the work and got the same result
    assert_eq!(a["result"], 2);
    assert_eq!(b["result"], 2);
    assert_eq!(a["state"], "done");
    assert_eq!(a["cached"], false);
}

#[test]
fn a_redispatch_of_the_same_work_is_an_action_cache_hit() {
    let home = Home::new();
    let script = home.script("work.codex", "2 * 21\n");
    let path = script.to_str().unwrap().to_string();
    let need = format!("arch:{}", arch());

    let first = home.json(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        &need,
        "--toolchain",
        "rustc=1.101.0",
        "--json",
    ]);
    assert_eq!(first["cached"], false, "{first}");
    assert_eq!(first["result"], 42);
    let id = first["id"].as_str().expect("id").to_string();

    // the same work again: the cached result, with the first run's provenance
    let second = home.json(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        &need,
        "--toolchain",
        "rustc=1.101.0",
        "--json",
    ]);
    assert_eq!(second["cached"], true, "{second}");
    assert_eq!(second["result"], 42);
    assert_eq!(second["id"], id.as_str());
    assert_eq!(second["digest"], first["digest"]);
    assert_eq!(second["provenance"], first["provenance"]);
    assert_eq!(second["state"], "done");

    // the cache holds the one entry
    let listed = home.json(&["jobs", "cache", "list", "--json"]);
    assert_eq!(listed["count"], 1, "{listed}");
    assert_eq!(listed["entries"][0]["digest"], first["digest"]);
    assert_eq!(
        listed["entries"][0]["provenance"]["node"],
        first["provenance"]["node"]
    );
    let (ok, out, err) = home.run(&["jobs", "cache", "list"]);
    assert!(ok, "{err}");
    assert!(
        out.contains(first["digest"].as_str().expect("digest")),
        "{out}"
    );

    // cleared: the next dispatch runs the work again
    let cleared = home.json(&["jobs", "cache", "clear", "--json"]);
    assert_eq!(cleared["cleared"], 1, "{cleared}");
    let third = home.json(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        &need,
        "--toolchain",
        "rustc=1.101.0",
        "--json",
    ]);
    assert_eq!(third["cached"], false, "{third}");
    assert_eq!(third["result"], 42);
}

#[test]
fn the_reuse_policy_governs_which_cached_result_is_reused() {
    let home = Home::new();
    let path = home
        .script("work.codex", "3 + 3\n")
        .to_str()
        .unwrap()
        .to_string();
    let arch_need = format!("arch:{}", arch());

    // the run with both needs: the cache entry's needs cover [arch] as well
    let both = home.json(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        &arch_need,
        "--need",
        "cap:codex.jobs",
        "--json",
    ]);
    assert_eq!(both["cached"], false, "{both}");

    // any: the digest alone is enough — a different need set still reuses the result
    let any = home.json(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        "model:coding",
        "--reuse",
        "any",
        "--json",
    ]);
    assert_eq!(any["cached"], true, "{any}");
    assert_eq!(any["result"], 6);

    // class (the default): the cached needs cover the requested ones
    let class = home.json(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        &arch_need,
        "--json",
    ]);
    assert_eq!(class["cached"], true, "{class}");

    // exact: only the same capability class — a narrower request misses and runs again
    let exact = home.json(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        &arch_need,
        "--reuse",
        "exact",
        "--json",
    ]);
    assert_eq!(exact["cached"], false, "{exact}");
    assert_eq!(exact["result"], 6);

    // a bad policy is a typed validation error
    let (ok, out, err) = home.run(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--reuse",
        "sometimes",
    ]);
    assert!(!ok, "{out}");
    assert!(format!("{out}{err}").contains("E_VALIDATION"), "{out}{err}");
}

#[test]
fn a_capability_mismatch_refuses_with_the_typed_placement_error() {
    let home = Home::new();
    let path = home
        .script("work.codex", "1 + 1\n")
        .to_str()
        .unwrap()
        .to_string();

    // no node serves `model:nope`
    let (ok, out, err) = home.run(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        "model:nope",
    ]);
    assert!(!ok, "the mismatch must refuse: {out}");
    let text = format!("{out}{err}");
    assert!(text.contains("E_PLACEMENT"), "{text}");
    assert!(text.contains("model:nope"), "{text}");
    assert!(text.contains("candidates: local"), "{text}");
    // nothing was recorded
    let cache = home.json(&["jobs", "cache", "list", "--json"]);
    assert_eq!(cache["count"], 0, "{cache}");

    // a GPU need is recorded, not scheduled
    let (ok, out, err) = home.run(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        "gpu:metal",
    ]);
    assert!(!ok, "{out}");
    let text = format!("{out}{err}");
    assert!(text.contains("E_PLACEMENT"), "{text}");
    assert!(text.contains("GPU capability"), "{text}");

    // a malformed need is the same typed error
    let (ok, out, err) = home.run(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        "nonsense",
    ]);
    assert!(!ok, "{out}");
    assert!(format!("{out}{err}").contains("E_PLACEMENT"), "{out}{err}");
}

#[test]
fn provenance_is_recorded_and_shown_by_jobs_status_json() {
    let home = Home::new();
    home.init_node("alice");
    let path = home
        .script("work.codex", "4 * 4\n")
        .to_str()
        .unwrap()
        .to_string();
    let need = format!("arch:{}", arch());
    let record = home.json(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        &need,
        "--toolchain",
        "rustc=1.101.0",
        "--toolchain",
        "codex=0.1.0-rc.1",
        "--json",
    ]);
    let id = record["id"].as_str().expect("id").to_string();

    let status = home.json(&["jobs", "status", &id, "--json"]);
    assert_eq!(status["id"], id.as_str());
    assert_eq!(status["state"], "done");
    assert_eq!(status["digest"], record["digest"]);
    assert_eq!(status["needs"][0], need);
    assert_eq!(status["capability_class"], need);
    assert_eq!(status["provenance"]["node"], home.node_id());
    assert_eq!(status["provenance"]["capability"], need);
    assert_eq!(status["provenance"]["toolchain"]["rustc"], "1.101.0");
    assert_eq!(status["provenance"]["toolchain"]["codex"], "0.1.0-rc.1");
    let time = status["provenance"]["time"].as_str().expect("time");
    assert!(time.ends_with('Z') && time.contains('T'), "{time}");
    assert_eq!(status["result"], 16);

    let (ok, out, err) = home.run(&["jobs", "status", &id]);
    assert!(ok, "{out}\n{err}");
    assert!(
        out.contains(&format!("provenance: node={}", home.node_id())),
        "{out}"
    );
    assert!(
        out.contains("toolchain=codex=0.1.0-rc.1,rustc=1.101.0"),
        "{out}"
    );
    assert!(out.contains("state: done"), "{out}");

    // an unknown id is E_NOT_FOUND with the known ids
    let (ok, out, err) = home.run(&["jobs", "status", "j-000000000000"]);
    assert!(!ok, "{out}");
    let text = format!("{out}{err}");
    assert!(text.contains("E_NOT_FOUND"), "{text}");
    assert!(text.contains(&id), "{text}");
}

#[test]
fn the_result_lands_as_a_jobs_cell_the_caller_reads() {
    let home = Home::new();
    let path = home
        .script("work.codex", "1 + 41\n")
        .to_str()
        .unwrap()
        .to_string();
    let need = format!("arch:{}", arch());
    let record = home.json(&[
        "jobs",
        "submit",
        &path,
        "--deterministic",
        "--need",
        &need,
        "--toolchain",
        "rustc=1.101.0",
        "--json",
    ]);
    let id = record["id"].as_str().expect("id").to_string();

    // `jobs.<id>.result` through the graph read path
    let (ok, out, err) = home.run(&["get", &format!("jobs.{id}.result")]);
    assert!(ok, "get jobs.{id}.result: {out}\n{err}");
    assert_eq!(out.trim(), "42");
    let state = home.run(&["get", &format!("jobs.{id}.state")]);
    assert_eq!(state.1.trim(), "done");
    let digest = home.run(&["get", &format!("jobs.{id}.digest")]);
    assert_eq!(digest.1.trim(), record["digest"].as_str().expect("digest"));
    let provenance = home.json(&["get", &format!("jobs.{id}.provenance"), "--json"]);
    assert_eq!(provenance["value"]["capability"], need.as_str());

    // the same result through `codex jobs result`
    let (ok, out, err) = home.run(&["jobs", "result", &id]);
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), "42");
    let json = home.json(&["jobs", "result", &id, "--json"]);
    assert_eq!(json["id"], id.as_str());
    assert_eq!(json["result"], 42);

    // cancel: a done job stays done
    let cancelled = home.json(&["jobs", "cancel", &id, "--json"]);
    assert_eq!(cancelled["state"], "done", "{cancelled}");
    let (ok, out, err) = home.run(&["jobs", "cancel", &id]);
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("done"), "{out}");
    // the jobs domain lists the record beside the job definitions
    let tree = home.run(&["tree", "jobs", "--depth", "1"]);
    assert!(tree.0, "{}", tree.2);
    assert!(
        tree.1.contains(&id),
        "tree jobs lists the submitted job:\n{}",
        tree.1
    );
}
