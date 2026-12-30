//! ORD-150 (T154): `codex config` palette + `.codex/.secrets` vault acceptance.
//!
//! Everything runs in a temp HOME/config/state root; passwords and values are assembled at
//! runtime (no literal secret-shaped strings); the vault's keychain is the file-backed store via
//! `CODEX_KEYCHAIN_FILE` (hermetic seam for the OS credential store).

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

struct Fixture {
    home: PathBuf,
    config: PathBuf,
    state: PathBuf,
    socket: PathBuf,
    keychain: PathBuf,
}

impl Fixture {
    fn new(kind: &str) -> Self {
        // /tmp keeps the socket path under the 104-byte sun_path limit
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serial = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let root =
            PathBuf::from("/tmp").join(format!("cx-o150-{kind}-{}-{serial}", std::process::id()));
        let home = root.join("home");
        let config = root.join("cfg");
        let state = root.join("state");
        for dir in [&home, &config, &state] {
            std::fs::create_dir_all(dir).expect("mkdir");
        }
        Self {
            home,
            config,
            state,
            socket: root.join("daemon.sock"),
            keychain: root.join("keychain.json"),
        }
    }

    fn cmd(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_codex"));
        cmd.args(args);
        cmd.env_clear();
        cmd.env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
        cmd.env("HOME", &self.home);
        cmd.env("XDG_CONFIG_HOME", &self.config);
        cmd.env("XDG_STATE_HOME", &self.state);
        cmd.env("CODEX_CONFIG_HOME", &self.config);
        cmd.env("CODEX_STATE_DIR", &self.state);
        cmd.env("CODEX_SOCKET", &self.socket);
        cmd.env("CODEX_KEYCHAIN_FILE", &self.keychain);
        cmd.stdin(Stdio::null());
        cmd
    }

    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> (bool, String, String) {
        let mut cmd = self.cmd(args);
        for (name, value) in env {
            cmd.env(name, value);
        }
        let output = cmd.output().expect("spawn codex");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        )
    }

    /// Run with lines on stdin (the no-terminal password path).
    fn run_stdin(
        &self,
        args: &[&str],
        env: &[(&str, &str)],
        input: &str,
    ) -> (bool, String, String) {
        use std::io::Write;
        let mut cmd = self.cmd(args);
        for (name, value) in env {
            cmd.env(name, value);
        }
        cmd.stdin(Stdio::piped());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        let mut child = cmd.spawn().expect("spawn codex");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(input.as_bytes())
            .expect("write stdin");
        let output = child.wait_with_output().expect("wait");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        )
    }

    fn ok(&self, args: &[&str], env: &[(&str, &str)]) -> String {
        let (success, stdout, stderr) = self.run(args, env);
        assert!(success, "`codex {args:?}` failed: {stderr}");
        stdout
    }

    fn json(&self, args: &[&str], env: &[(&str, &str)]) -> Value {
        let stdout = self.ok(args, env);
        serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("not JSON: {error}: {stdout}"))
    }

    fn config_text(&self, relative: &str) -> String {
        std::fs::read_to_string(self.config.join(relative)).unwrap_or_default()
    }
}

fn value(tag: &str) -> String {
    format!("{}-{}-{}", tag, "9f8e7d", "c6b5a4")
}

// ───────────────────────────── config palette ─────────────────────────────

#[test]
fn config_palette_sections_get_set_list_defaults_schema_reset_edit() {
    let fx = Fixture::new("cfg");
    // defaults omitted by default, present with --all, flagged (default)
    let plain = fx.ok(&["config", "get"], &[]);
    assert!(plain.contains("no values set"), "{plain}");
    let all = fx.ok(&["config", "get", "--all"], &[]);
    for section in [
        "agents",
        "daemon",
        "elevated",
        "experimental",
        "jobs",
        "mcp",
        "models",
        "network",
        "pkg",
        "ui",
    ] {
        assert!(
            all.contains(&format!("[{section}]")),
            "missing [{section}]: {all}"
        );
    }
    assert!(
        all.contains("theme = \"auto\"  # source: default (default)"),
        "{all}"
    );

    // set → typed write into the owning file, provenance names it
    let out = fx.ok(
        &["config", "set", "models.coding", "node.a.models.coding"],
        &[],
    );
    assert!(out.contains("written to config.toml"), "{out}");
    assert!(fx.config_text("config.toml").contains("[models]"));
    assert!(
        fx.config_text("config.toml")
            .contains("coding = \"node.a.models.coding\"")
    );
    fx.ok(&["config", "set", "ui.theme", "dark"], &[]);
    fx.ok(&["config", "set", "daemon.idle_stop_s", "120"], &[]);
    fx.ok(&["config", "set", "jobs.default_shell", "/bin/zsh"], &[]);
    fx.ok(&["config", "set", "pkg.default_manager", "nix"], &[]);
    fx.ok(&["config", "set", "mcp.transport", "http"], &[]);
    fx.ok(
        &["config", "set", "elevated.socket_path", "/tmp/e.sock"],
        &[],
    );
    fx.ok(&["config", "set", "experimental.iroh", "true"], &[]);
    fx.ok(&["config", "set", "network.name", "lab"], &[]);
    fx.ok(&["config", "set", "agents.default.pinned", "coding"], &[]);
    fx.ok(
        &[
            "config",
            "set",
            "agents.default.allow",
            "[\"curl\",\"tar\"]",
        ],
        &[],
    );

    // every section round-trips and reports its source file
    let got = fx.ok(&["config", "get"], &[]);
    assert!(
        got.contains("coding = \"node.a.models.coding\"  # source: config.toml"),
        "{got}"
    );
    assert!(
        got.contains("theme = \"dark\"  # source: config.toml"),
        "{got}"
    );
    assert!(
        got.contains("idle_stop_s = 120  # source: config.toml"),
        "{got}"
    );
    assert!(
        got.contains("default_shell = \"/bin/zsh\"  # source: config.toml"),
        "{got}"
    );
    assert!(
        got.contains("default_manager = \"nix\"  # source: config.toml"),
        "{got}"
    );
    assert!(
        got.contains("transport = \"http\"  # source: mcp.toml"),
        "{got}"
    );
    assert!(
        got.contains("socket_path = \"/tmp/e.sock\"  # source: elevated.toml"),
        "{got}"
    );
    assert!(got.contains("iroh = true  # source: config.toml"), "{got}");
    assert!(
        got.contains("name = \"lab\"  # source: config.toml"),
        "{got}"
    );
    assert!(
        got.contains("pinned = \"coding\"  # source: agents/default.toml"),
        "{got}"
    );
    assert!(got.contains("allow = [\"curl\", \"tar\"]"), "{got}");
    assert!(
        fx.config_text("elevated.toml")
            .contains("socket_path = \"/tmp/e.sock\"")
    );
    assert!(fx.config_text("mcp.toml").contains("transport = \"http\""));
    assert!(
        fx.config_text("agents/default.toml")
            .contains("pinned = \"coding\"")
    );

    // one key, text and JSON
    let one = fx.ok(&["config", "get", "ui.theme"], &[]);
    assert_eq!(one.trim(), "ui.theme = \"dark\"  # source: config.toml");
    let one_json = fx.json(&["config", "get", "ui.theme", "--json"], &[]);
    assert_eq!(one_json["schema"], "codex.config.v1");
    assert_eq!(one_json["value"], "dark");
    assert_eq!(one_json["source"], "config.toml");
    assert_eq!(one_json["default"], false);
    assert_eq!(one_json["file"], "config.toml");

    // agents.<id>.<key> addresses agents/<id>.toml
    fx.ok(&["config", "set", "agents.helper.write", "true"], &[]);
    assert!(
        fx.config_text("agents/helper.toml")
            .contains("write = true")
    );
    let helper = fx.json(&["config", "get", "agents.helper.write", "--json"], &[]);
    assert_eq!(helper["value"], true);
    assert_eq!(helper["source"], "agents/helper.toml");

    // list: flat with sources; --all adds defaults; --json carries the schema tag
    let list = fx.ok(&["config", "list"], &[]);
    assert!(
        list.contains("models.coding = \"node.a.models.coding\"  # source: config.toml"),
        "{list}"
    );
    let list_all = fx.ok(&["config", "list", "--all"], &[]);
    assert!(
        list_all.contains("ui.bars = false  # source: default (default)"),
        "{list_all}"
    );
    let list_json = fx.json(&["config", "list", "--json"], &[]);
    assert_eq!(list_json["schema"], "codex.config.list.v1");
    assert!(list_json["values"].as_array().expect("array").len() >= 10);

    // determinism: two runs on the same state are byte-identical (text and JSON)
    assert_eq!(
        fx.ok(&["config", "get", "--all"], &[]),
        fx.ok(&["config", "get", "--all"], &[])
    );
    assert_eq!(
        fx.ok(&["config", "get", "--all", "--json"], &[]),
        fx.ok(&["config", "get", "--all", "--json"], &[])
    );
    assert_eq!(
        fx.ok(&["config", "list", "--all", "--json"], &[]),
        fx.ok(&["config", "list", "--all", "--json"], &[])
    );

    // defaults + schema
    let defaults = fx.json(&["config", "defaults", "models", "--json"], &[]);
    assert_eq!(defaults["schema"], "codex.config.defaults.v1");
    assert_eq!(
        defaults["sections"]["models"]["keys"]["coding"]["default"],
        "local"
    );
    assert!(
        defaults["sections"]["models"]["keys"]["coding"]["description"]
            .as_str()
            .expect("desc")
            .contains("coding slot")
    );
    let schema = fx.json(&["config", "schema", "ui", "--json"], &[]);
    assert_eq!(schema["schema"], "codex.config.schema.v1");
    let theme = &schema["sections"][0]["keys"][3];
    assert_eq!(theme["key"], "theme");
    assert_eq!(theme["type"], "enum");
    assert_eq!(theme["enum"], serde_json::json!(["auto", "light", "dark"]));

    // type and enum refusals happen before any write
    let (success, _, stderr) = fx.run(&["config", "set", "ui.bars", "maybe"], &[]);
    assert!(!success);
    assert!(stderr.contains("E_TYPE"), "{stderr}");
    let (success, _, stderr) = fx.run(&["config", "set", "ui.theme", "purple"], &[]);
    assert!(!success);
    assert!(stderr.contains("E_VALIDATION"), "{stderr}");
    let (success, _, stderr) = fx.run(&["config", "set", "daemon.idle_stop_s", "soon"], &[]);
    assert!(!success);
    assert!(stderr.contains("E_TYPE"), "{stderr}");
    let (success, _, stderr) = fx.run(&["config", "set", "nope.key", "1"], &[]);
    assert!(!success);
    assert!(stderr.contains("unknown section"), "{stderr}");
    assert_eq!(
        fx.ok(&["config", "get", "ui.theme"], &[]).trim(),
        "ui.theme = \"dark\"  # source: config.toml"
    );

    // env override is reported with its variable name and beats the file
    let env_get = fx.ok(
        &["config", "get", "ui.theme", "--json"],
        &[("CODEX_UI_THEME", "light")],
    );
    let env_json: Value = serde_json::from_str(&env_get).expect("json");
    assert_eq!(env_json["value"], "light");
    assert_eq!(env_json["source"], "env:CODEX_UI_THEME");

    // comments survive a rewrite
    let path = fx.config.join("config.toml");
    let text = std::fs::read_to_string(&path).expect("read");
    std::fs::write(&path, format!("# keep me\n{text}")).expect("write");
    fx.ok(&["config", "set", "ui.theme", "light"], &[]);
    assert!(fx.config_text("config.toml").starts_with("# keep me\n"));
    assert!(fx.config_text("config.toml").contains("theme = \"light\""));

    // reset removes the override; the default applies
    let reset = fx.ok(&["config", "reset", "ui.theme"], &[]);
    assert!(reset.contains("default \"auto\" applies"), "{reset}");
    let after = fx.ok(&["config", "get", "ui.theme"], &[]);
    assert!(after.contains("source: default (default)"), "{after}");
    assert!(!fx.config_text("config.toml").contains("theme ="));

    // edit opens $EDITOR on the owning file and creates the scaffold when absent
    let script = fx.home.join("editor.sh");
    std::fs::write(&script, "#!/bin/sh\necho '# edited' >> \"$1\"\n").expect("editor");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    let editor = script.to_string_lossy().to_string();
    let edited = fx.ok(&["config", "edit", "network"], &[("EDITOR", &editor)]);
    assert!(edited.contains("edited config.toml"), "{edited}");
    assert!(fx.config_text("config.toml").contains("# edited"));
}

// ───────────────────────────── secrets vault ─────────────────────────────

#[test]
fn vault_cli_round_trip_recover_rotate_and_export_import() {
    let fx = Fixture::new("vault");
    let pw1 = "first-pass-771";
    // init shows the 12-word recovery phrase once
    let init = fx.json(
        &["secret", "init", "--json"],
        &[("CODEX_SECRET_PASSWORD", pw1)],
    );
    assert_eq!(init["kdf"], "argon2id");
    assert_eq!(init["kdf_params"]["m"], 65536);
    assert_eq!(init["kdf_params"]["t"], 3);
    assert_eq!(init["kdf_params"]["p"], 4);
    let mnemonic = init["mnemonic"].as_str().expect("mnemonic").to_string();
    assert_eq!(mnemonic.split_whitespace().count(), 12);

    // the vault file and its directory have the private modes
    let vault_file = fx.home.join(".codex").join(".secrets");
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&vault_file)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_eq!(
        std::fs::metadata(vault_file.parent().expect("parent"))
            .expect("meta")
            .permissions()
            .mode()
            & 0o777,
        0o700
    );

    // set / get / list
    let hf = value("hf");
    let gh = value("gh");
    fx.ok(
        &[
            "secret",
            "set",
            "HF_TOKEN",
            &hf,
            "--kind",
            "token",
            "--note",
            "inference",
        ],
        &[("CODEX_SECRET_PASSWORD", pw1)],
    );
    fx.ok(
        &["secret", "set", "GITHUB_TOKEN", &gh],
        &[("CODEX_SECRET_PASSWORD", pw1)],
    );
    let got = fx.ok(
        &["secret", "get", "HF_TOKEN"],
        &[("CODEX_SECRET_PASSWORD", pw1)],
    );
    assert_eq!(got.trim(), hf);
    let got_json = fx.json(
        &["secret", "get", "HF_TOKEN", "--json"],
        &[("CODEX_SECRET_PASSWORD", pw1)],
    );
    assert_eq!(got_json["value"], hf);
    assert_eq!(got_json["kind"], "token");
    assert_eq!(got_json["note"], "inference");
    // the file never contains the plaintext
    let raw = std::fs::read_to_string(&vault_file).expect("read");
    assert!(!raw.contains(&hf));
    assert!(!raw.contains(&gh));
    // list is redacted by default
    let list = fx.ok(&["secret", "list"], &[]);
    assert!(list.contains("HF_TOKEN"));
    assert!(list.contains("●●●●"));
    assert!(!list.contains(&hf));
    let list_json = fx.json(&["secret", "list", "--json"], &[]);
    assert_eq!(list_json["revealed"], false);
    assert_eq!(list_json["entries"][0]["value"], Value::Null);
    // --reveal needs the password
    let revealed = fx.ok(
        &["secret", "list", "--reveal"],
        &[("CODEX_SECRET_PASSWORD", pw1)],
    );
    assert!(revealed.contains(&format!("HF_TOKEN = {hf}")), "{revealed}");

    // wrong password fails cleanly
    let (success, _, stderr) = fx.run(
        &["secret", "get", "HF_TOKEN"],
        &[("CODEX_SECRET_PASSWORD", "wrong")],
    );
    assert!(!success);
    assert!(stderr.contains("E_VALIDATION"), "{stderr}");
    assert!(stderr.contains("does not unlock"), "{stderr}");

    // export / import: age, sops and plaintext json
    let pass = "export-pass-993";
    let age_file = fx.home.join("export.age");
    let sops_file = fx.home.join("export.sops.yaml");
    let json_file = fx.home.join("export.json");
    let env = [
        ("CODEX_SECRET_PASSWORD", pw1),
        ("CODEX_SECRET_EXPORT_PASSPHRASE", pass),
    ];
    fx.ok(
        &[
            "secret",
            "export",
            "--format",
            "age",
            "--output",
            &age_file.to_string_lossy(),
        ],
        &env,
    );
    fx.ok(
        &[
            "secret",
            "export",
            "--format",
            "sops",
            "--output",
            &sops_file.to_string_lossy(),
        ],
        &env,
    );
    fx.ok(
        &[
            "secret",
            "export",
            "--format",
            "json",
            "--output",
            &json_file.to_string_lossy(),
        ],
        &env,
    );
    let age_text = std::fs::read_to_string(&age_file).expect("age");
    assert!(!age_text.contains(&hf));
    let sops_text = std::fs::read_to_string(&sops_file).expect("sops");
    assert!(sops_text.contains("ENC[AES256_GCM,data:"));
    assert!(sops_text.contains("version: 3.8.1"));
    assert!(!sops_text.contains(&hf));
    assert!(
        std::fs::read_to_string(&json_file)
            .expect("json")
            .contains(&hf)
    );
    assert_eq!(
        std::fs::metadata(&age_file)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    // rm
    fx.ok(&["secret", "rm", "GITHUB_TOKEN"], &[]);
    let (success, _, stderr) = fx.run(
        &["secret", "get", "GITHUB_TOKEN"],
        &[("CODEX_SECRET_PASSWORD", pw1)],
    );
    assert!(!success);
    assert!(stderr.contains("E_VALIDATION"), "{stderr}");

    // rotate-password (stdin: current password, new password, confirmation)
    let (success, stdout, stderr) = fx.run_stdin(
        &["secret", "rotate-password"],
        &[],
        &format!("{pw1}\n{}\n{}\n", "third-pass-334", "third-pass-334"),
    );
    assert!(success, "rotate failed: {stderr}");
    assert!(stdout.contains("rotated"), "{stdout}");
    let new_pw = "third-pass-334";
    let got = fx.ok(
        &["secret", "get", "HF_TOKEN"],
        &[("CODEX_SECRET_PASSWORD", new_pw)],
    );
    assert_eq!(got.trim(), hf);
    let (success, _, stderr) = fx.run(
        &["secret", "get", "HF_TOKEN"],
        &[("CODEX_SECRET_PASSWORD", pw1)],
    );
    assert!(!success);
    assert!(stderr.contains("does not unlock"), "{stderr}");

    // recover with the 12-word phrase installs a fourth password; the entry still decrypts
    let recovered = fx.ok(
        &["secret", "recover", "--json"],
        &[
            ("CODEX_SECRET_MNEMONIC", &mnemonic),
            ("CODEX_SECRET_PASSWORD", "fourth-pass-445"),
        ],
    );
    assert_eq!(
        serde_json::from_str::<Value>(&recovered).expect("json")["ok"],
        true
    );
    let got = fx.ok(
        &["secret", "get", "HF_TOKEN"],
        &[("CODEX_SECRET_PASSWORD", "fourth-pass-445")],
    );
    assert_eq!(got.trim(), hf);
    let (success, _, stderr) = fx.run(
        &["secret", "get", "HF_TOKEN"],
        &[("CODEX_SECRET_PASSWORD", new_pw)],
    );
    assert!(!success);
    assert!(stderr.contains("does not unlock"), "{stderr}");

    // a world-readable vault is refused
    std::fs::set_permissions(&vault_file, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    let (success, _, stderr) = fx.run(&["secret", "list"], &[]);
    assert!(!success);
    assert!(stderr.contains("E_VALIDATION"), "{stderr}");
    assert!(stderr.contains("refusing"), "{stderr}");
    std::fs::set_permissions(&vault_file, std::fs::Permissions::from_mode(0o600)).expect("chmod");

    // import into a second vault round-trips age and sops
    let fx2 = Fixture::new("vault2");
    let pw = "import-pass-556";
    let _ = fx2.json(
        &["secret", "init", "--json"],
        &[("CODEX_SECRET_PASSWORD", pw)],
    );
    let env2 = [
        ("CODEX_SECRET_PASSWORD", pw),
        ("CODEX_SECRET_EXPORT_PASSPHRASE", pass),
    ];
    let imported = fx2.json(
        &[
            "secret",
            "import",
            "--format",
            "age",
            &age_file.to_string_lossy(),
            "--json",
        ],
        &env2,
    );
    assert_eq!(imported["entries"], 2);
    assert_eq!(
        fx2.ok(
            &["secret", "get", "HF_TOKEN"],
            &[("CODEX_SECRET_PASSWORD", pw)]
        )
        .trim(),
        hf
    );
    fx2.ok(&["secret", "rm", "HF_TOKEN"], &[]);
    let imported = fx2.json(
        &[
            "secret",
            "import",
            "--format",
            "sops",
            &sops_file.to_string_lossy(),
            "--json",
        ],
        &env2,
    );
    assert_eq!(imported["entries"], 2);
    assert_eq!(
        fx2.ok(
            &["secret", "get", "HF_TOKEN"],
            &[("CODEX_SECRET_PASSWORD", pw)]
        )
        .trim(),
        hf
    );
    // a wrong export passphrase does not decrypt
    let (success, _, _) = fx2.run(
        &[
            "secret",
            "import",
            "--format",
            "age",
            &age_file.to_string_lossy(),
        ],
        &[
            ("CODEX_SECRET_PASSWORD", pw),
            ("CODEX_SECRET_EXPORT_PASSPHRASE", "nope"),
        ],
    );
    assert!(!success);
}

// ───────────────────────────── daemon-held DEK ─────────────────────────────

fn daemon_log_text(fx: &Fixture) -> String {
    let logs = fx.state.join("logs");
    let mut text = String::new();
    if let Ok(entries) = std::fs::read_dir(&logs) {
        for entry in entries.flatten() {
            if let Ok(content) = std::fs::read_to_string(entry.path()) {
                text.push_str(&content);
            }
        }
    }
    text
}

fn wait_until(timeout: Duration, mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if check() {
            return true;
        }
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Ready means the accept loop answered a `vault.status` (the socket binds before the vault
/// unlock finishes, which in a debug build is a slow Argon2id derive).
fn socket_ready(path: &std::path::Path) -> bool {
    use std::io::{BufRead, Write};
    let Ok(mut stream) = std::os::unix::net::UnixStream::connect(path) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));
    if stream.write_all(b"{\"op\":\"vault.status\"}\n").is_err() {
        return false;
    }
    let mut reader = std::io::BufReader::new(stream);
    let mut line = String::new();
    matches!(reader.read_line(&mut line), Ok(n) if n > 0 && line.contains("state"))
}

/// Spawn `codex daemon run` and wait until `daemon.json` reports running.
fn start_daemon(fx: &Fixture, extra: &[(&str, &str)]) -> std::process::Child {
    let mut cmd = fx.cmd(&["daemon", "run"]);
    for (name, value) in extra {
        cmd.env(name, value);
    }
    cmd.stdout(Stdio::null()).stderr(Stdio::null());
    let child = cmd.spawn().expect("spawn daemon");
    let up = wait_until(Duration::from_secs(40), || socket_ready(&fx.socket));
    if !up {
        let _ = Command::new("/bin/kill")
            .arg("-KILL")
            .arg(child.id().to_string())
            .status();
        panic!("daemon did not come up: {}", daemon_log_text(fx));
    }
    child
}

/// SIGTERM the daemon and wait for it to exit (status 0); panic on timeout.
fn stop_daemon(mut child: std::process::Child) {
    let _ = Command::new("/bin/kill")
        .arg("-TERM")
        .arg(child.id().to_string())
        .status();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return,
            _ if Instant::now() > deadline => {
                let _ = child.kill();
                panic!("daemon did not stop on SIGTERM");
            }
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

#[test]
fn daemon_holds_the_dek_unlocks_from_the_store_and_zeroizes_on_stop() {
    let fx = Fixture::new("daemon");
    let pw = "daemon-pass-118";
    let hf = value("dhf");
    let _ = fx.json(
        &["secret", "init", "--json"],
        &[("CODEX_SECRET_PASSWORD", pw)],
    );
    fx.ok(
        &["secret", "set", "HF_TOKEN", &hf],
        &[("CODEX_SECRET_PASSWORD", pw)],
    );
    // remember the auto-unlock key in the file-backed credential store
    fx.ok(
        &["secret", "unlock", "--remember"],
        &[("CODEX_SECRET_PASSWORD", pw)],
    );
    let keychain = std::fs::read_to_string(&fx.keychain).expect("keychain");
    assert!(
        keychain.contains("dev.codex.engine.vault/vault"),
        "{keychain}"
    );

    // 1. the daemon starts unlocked from the OS credential store (no env password)
    let daemon = start_daemon(&fx, &[]);
    let (success, got, stderr) = fx.run(&["secret", "get", "HF_TOKEN", "--via-daemon"], &[]);
    assert!(
        success,
        "via-daemon failed: {stderr}\nsocket={} exists={}\nlog: {}",
        fx.socket.display(),
        fx.socket.exists(),
        daemon_log_text(&fx)
    );
    assert_eq!(got.trim(), hf);
    let (success, revealed, stderr) = fx.run(&["secret", "list", "--reveal", "--via-daemon"], &[]);
    assert!(
        success,
        "list --reveal failed: {stderr}\nsocket={} exists={}\nlog: {}",
        fx.socket.display(),
        fx.socket.exists(),
        daemon_log_text(&fx)
    );
    assert!(revealed.contains(&hf), "{revealed}");
    let status = fx.json(&["service", "status", "--json"], &[]);
    assert_eq!(status["vault"]["state"], "unlocked", "{status}");
    assert_eq!(status["vault"]["entries"][0], "HF_TOKEN");

    // 2. stop: the DEK is zeroized and the log records the unlock and the zeroize
    stop_daemon(daemon);
    let log = daemon_log_text(&fx);
    assert!(log.contains("vault state=unlocked"), "{log}");
    assert!(log.contains("vault state=zeroized"), "{log}");
    assert!(log.contains("signal signal=SIGTERM"), "{log}");
    assert!(wait_until(Duration::from_secs(10), || !fx.socket.exists()));

    // 3. forget: the keychain item and the wrap are gone; with CODEX_SECRET_PASSWORD the daemon
    //    still unlocks (second fallback)
    fx.ok(&["secret", "forget", "--json"], &[]);
    let keychain = std::fs::read_to_string(&fx.keychain).unwrap_or_default();
    assert!(
        !keychain.contains("dev.codex.engine.vault/vault"),
        "{keychain}"
    );
    let daemon = start_daemon(&fx, &[("CODEX_SECRET_PASSWORD", pw)]);
    let (success, got, stderr) = fx.run(&["secret", "get", "HF_TOKEN", "--via-daemon"], &[]);
    assert!(
        success,
        "phase 3 via-daemon failed: {stderr}\nsocket={} exists={}\nlog: {}",
        fx.socket.display(),
        fx.socket.exists(),
        daemon_log_text(&fx)
    );
    assert_eq!(got.trim(), hf);
    stop_daemon(daemon);
    assert!(wait_until(Duration::from_secs(10), || !fx.socket.exists()));

    // 4. no store item, no env password, no terminal: the daemon still runs with the vault
    //    locked and secret reads fail cleanly
    let daemon = start_daemon(&fx, &[]);
    let (success, _, stderr) = fx.run(&["secret", "get", "HF_TOKEN", "--via-daemon"], &[]);
    assert!(!success);
    assert!(stderr.contains("vault locked"), "{stderr}");
    let status = fx.json(&["service", "status", "--json"], &[]);
    assert_eq!(status["vault"]["state"], "locked", "{status}");
    stop_daemon(daemon);
    let log = daemon_log_text(&fx);
    assert!(log.contains("vault state=locked"), "{log}");
}
