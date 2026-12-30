//! T135 CLI cases: `codex get ctx.*` through the existing get path, the `ctx` verbs one-shot
//! across processes (`cd`, `cd -`, `pushd`, `popd`, `import`, `context`), relative resolution
//! (alias -> loc-relative -> unique prefix -> E_AMBIGUOUS), the user alias table in
//! `<config_home>/config.toml`, 0600/0700 state modes and the Round-14 script boundary
//! (`E_UNBOUND_IDENT`).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    state_dir: PathBuf,
    dir_a: PathBuf,
    dir_b: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let dir_a = home.join("dirA");
        let dir_b = home.join("dirB");
        fs::create_dir_all(&dir_a).expect("dirA");
        fs::create_dir_all(&dir_b).expect("dirB");
        let state_dir = home.join("state");
        Self {
            _dir: dir,
            home,
            state_dir,
            dir_a,
            dir_b,
        }
    }

    fn codex(&self, args: &[&str]) -> Output {
        Command::new(bin())
            .args(args)
            .current_dir(&self.home)
            .env_clear()
            .env("PATH", "/bin:/usr/bin")
            .env("HOME", &self.home)
            .env("PWD", &self.home)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("CODEX_STATE_DIR", &self.state_dir)
            .output()
            .expect("run codex")
    }

    fn session_path(&self) -> PathBuf {
        self.state_dir.join("session.json")
    }
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("utf-8 stdout")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("utf-8 stderr")
}

fn expect_ok(output: Output) -> String {
    assert!(
        output.status.success(),
        "codex failed: status {:?}, stderr: {}",
        output.status.code(),
        stderr_of(&output)
    );
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr: {}",
        stderr_of(&output)
    );
    stdout_of(&output)
}

fn expect_fail(output: Output) -> String {
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout: {}",
        stdout_of(&output)
    );
    stderr_of(&output)
}

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).expect("valid json")
}

fn path_json(path: &std::path::Path) -> Value {
    serde_json::json!({"$path": path.display().to_string()})
}

#[test]
fn defaults_are_gettable_without_writing_a_session_file() {
    let fixture = Fixture::new();
    assert!(!fixture.session_path().exists());
    let cwd = json_of(&expect_ok(fixture.codex(&["get", "ctx.cwd", "--json"])));
    assert_eq!(cwd["cell"], "ctx.cwd");
    assert_eq!(cwd["value"], path_json(&fixture.home));
    let loc = json_of(&expect_ok(fixture.codex(&["get", "ctx.loc", "--json"])));
    assert_eq!(loc["value"], path_json(&fixture.home));
    let prev = json_of(&expect_ok(fixture.codex(&["get", "ctx.prev", "--json"])));
    assert_eq!(prev["value"], Value::Null);
    let stack = json_of(&expect_ok(fixture.codex(&["get", "ctx.stack", "--json"])));
    assert_eq!(stack["value"], serde_json::json!([]));
    let history = json_of(&expect_ok(fixture.codex(&["get", "ctx.history", "--json"])));
    assert_eq!(history["value"], serde_json::json!([]));
    assert!(
        !fixture.session_path().exists(),
        "reads do not create the session file"
    );
}

#[test]
fn cd_persists_cwd_loc_prev_history_and_modes_across_processes() {
    let fixture = Fixture::new();
    let dir_a = fixture.dir_a.display().to_string();
    let home = fixture.home.display().to_string();
    let out = expect_ok(fixture.codex(&["cd", &dir_a]));
    assert_eq!(out, format!("ctx.loc = {dir_a}\n"));
    let out = expect_ok(fixture.codex(&["get", "ctx.cwd", "--json"]));
    assert_eq!(json_of(&out)["value"], path_json(&fixture.dir_a));
    let out = expect_ok(fixture.codex(&["get", "ctx.loc", "--json"]));
    assert_eq!(json_of(&out)["value"], path_json(&fixture.dir_a));
    let out = expect_ok(fixture.codex(&["get", "ctx.prev", "--json"]));
    assert_eq!(json_of(&out)["value"], path_json(&fixture.home));

    let out = expect_ok(fixture.codex(&["get", "ctx.history", "--json"]));
    let history = json_of(&out);
    let items = history["value"].as_array().expect("history array");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["path"], dir_a);
    assert_eq!(items[0]["via"], "cd");
    assert!(items[0]["ts"].as_str().expect("ts").ends_with('Z'));

    let out = expect_ok(fixture.codex(&["get", "ctx.history@count", "--json"]));
    let counted = json_of(&out);
    assert_eq!(counted["facets"]["count"], 1);
    assert_eq!(counted["cell"], "ctx.history");

    // Persisted across a fresh process: `cd -` returns to HOME and prev becomes dirA.
    assert_eq!(
        expect_ok(fixture.codex(&["cd", "-"])),
        format!("ctx.loc = {home}\n")
    );
    let out = expect_ok(fixture.codex(&["get", "ctx.prev", "--json"]));
    assert_eq!(json_of(&out)["value"], path_json(&fixture.dir_a));

    let path = fixture.session_path();
    assert_eq!(
        fs::metadata(&path)
            .expect("session meta")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(&fixture.state_dir)
            .expect("state meta")
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
}

#[test]
fn cd_graph_location_and_pushd_popd_verbs() {
    let fixture = Fixture::new();
    let dir_a = fixture.dir_a.display().to_string();
    let dir_b = fixture.dir_b.display().to_string();
    let home = fixture.home.display().to_string();
    assert_eq!(
        expect_ok(fixture.codex(&["cd", &dir_a])),
        format!("ctx.loc = {dir_a}\n")
    );
    assert_eq!(
        expect_ok(fixture.codex(&["cd", "sys.devices"])),
        "ctx.loc = sys.devices\n"
    );
    let out = expect_ok(fixture.codex(&["get", "ctx.cwd", "--json"]));
    assert_eq!(json_of(&out)["value"], path_json(&fixture.dir_a));
    let out = expect_ok(fixture.codex(&["get", "ctx.loc", "--json"]));
    assert_eq!(json_of(&out)["value"], "sys.devices");

    assert_eq!(
        expect_ok(fixture.codex(&["cd", "-"])),
        format!("ctx.loc = {dir_a}\n")
    );
    assert_eq!(
        expect_ok(fixture.codex(&["pushd", &dir_b])),
        format!("ctx.loc = {dir_b}\n")
    );
    let out = expect_ok(fixture.codex(&["get", "ctx.stack", "--json"]));
    assert_eq!(
        json_of(&out)["value"],
        serde_json::json!([path_json(&fixture.dir_a)])
    );
    assert_eq!(
        expect_ok(fixture.codex(&["popd"])),
        format!("ctx.loc = {dir_a}\n")
    );
    let out = expect_ok(fixture.codex(&["get", "ctx.stack", "--json"]));
    assert_eq!(json_of(&out)["value"], serde_json::json!([]));
    assert_eq!(
        expect_ok(fixture.codex(&["cd"])),
        format!("ctx.loc = {home}\n")
    );
    assert_eq!(
        expect_ok(fixture.codex(&["pushd", &dir_a])),
        format!("ctx.loc = {dir_a}\n")
    );
    assert_eq!(
        expect_ok(fixture.codex(&["pushd", &dir_b])),
        format!("ctx.loc = {dir_b}\n")
    );
    assert_eq!(
        expect_ok(fixture.codex(&["popd"])),
        format!("ctx.loc = {dir_a}\n")
    );
    assert_eq!(
        expect_ok(fixture.codex(&["popd"])),
        format!("ctx.loc = {home}\n")
    );
    let error = expect_fail(fixture.codex(&["popd"]));
    assert!(error.contains("stack is empty"), "{error}");
}

#[test]
fn import_alias_get_and_context_work_and_user_aliases_have_scope_user() {
    let fixture = Fixture::new();
    let config = fixture.home.join(".config/codex/config.toml");
    fs::create_dir_all(config.parent().expect("config dir")).expect("config dir");
    fs::write(&config, "[aliases]\nuserfish = \"shell.default\"\n").expect("config");
    let out = expect_ok(fixture.codex(&["import", "shell.default", "as", "fish"]));
    assert_eq!(out, "ctx.aliases.fish = shell.default\n");
    let out = expect_ok(fixture.codex(&["get", "ctx.aliases.fish@scope,@by", "--json"]));
    let parsed = json_of(&out);
    assert_eq!(parsed["value"], "shell.default");
    assert_eq!(parsed["facets"]["scope"], "session");
    let by = parsed["facets"]["by"].as_str().expect("by");
    assert!(!by.is_empty(), "uid must be present");
    let out = expect_ok(fixture.codex(&["get", "ctx.imports.fish@ext,@scope", "--json"]));
    let imported = json_of(&out);
    assert_eq!(imported["value"], "shell.default");
    assert_eq!(imported["facets"]["ext"], "import");
    assert_eq!(imported["facets"]["scope"], "session");
    assert_eq!(
        json_of(&expect_ok(fixture.codex(&["get", "fish", "--json"])))["cell"],
        "shell.default"
    );

    let out = expect_ok(fixture.codex(&["get", "ctx.aliases.userfish@scope", "--json"]));
    let user = json_of(&out);
    assert_eq!(user["value"], "shell.default");
    assert_eq!(user["facets"]["scope"], "user");
    assert_eq!(
        json_of(&expect_ok(fixture.codex(&["get", "userfish", "--json"])))["cell"],
        "shell.default"
    );

    // Dotted alias, default alias, rebind through the CLI.
    assert_eq!(
        expect_ok(fixture.codex(&["import", "sys.devices", "as", "hw.dev"])),
        "ctx.aliases.hw.dev = sys.devices\n"
    );
    assert_eq!(
        expect_ok(fixture.codex(&["import", "shell.valid"])),
        "ctx.aliases.valid = shell.valid\n"
    );
    assert_eq!(
        json_of(&expect_ok(fixture.codex(&["get", "hw.dev", "--json"])))["cell"],
        "sys.devices"
    );

    let context = expect_ok(fixture.codex(&["context"]));
    assert!(
        context.contains(&format!("cwd = {}\n", fixture.home.display())),
        "{context}"
    );
    assert!(context.contains("loc = "), "{context}");
    assert!(context.contains("prev = "), "{context}");
    assert!(context.contains("stack = ["), "{context}");
    assert!(
        context.contains("fish [session] = shell.default"),
        "{context}"
    );
    assert!(
        context.contains("userfish [user] = shell.default"),
        "{context}"
    );
    assert!(context.contains("history = "), "{context}");
    assert!(context.contains("  import  shell.default"), "{context}");
    let json = json_of(&expect_ok(fixture.codex(&["context", "--json"])));
    assert_eq!(json["aliases"]["fish"]["scope"], "session");
    assert_eq!(json["aliases"]["userfish"]["scope"], "user");
}

#[test]
fn relative_resolution_prefix_ambiguous_and_history_suggestion() {
    let fixture = Fixture::new();
    let dir_a = fixture.dir_a.display().to_string();
    fs::write(fixture.dir_a.join("note.txt"), "note").expect("note");
    assert_eq!(
        expect_ok(fixture.codex(&["cd", &dir_a])),
        format!("ctx.loc = {dir_a}\n")
    );
    expect_ok(fixture.codex(&["import", "shell.default", "as", "fish"]));

    // Alias first: `fish` resolves to shell.default even though loc is dirA.
    let out = json_of(&expect_ok(fixture.codex(&["get", "fish", "--json"])));
    assert_eq!(out["cell"], "shell.default");

    // Loc-relative fs path: `note.txt` resolves under ctx.cwd.
    let out = json_of(&expect_ok(fixture.codex(&["get", "note.txt", "--json"])));
    let note_cell = out["cell"].as_str().expect("cell");
    assert!(note_cell.starts_with("fs.\""), "{note_cell}");
    assert!(note_cell.contains("dirA/note.txt"), "{note_cell}");

    // Loc-relative graph node: cd shell, then `default` resolves to shell.default.
    expect_ok(fixture.codex(&["cd", "shell"]));
    let out = json_of(&expect_ok(fixture.codex(&["get", "default", "--json"])));
    assert_eq!(out["cell"], "shell.default");

    // Unique prefix binds `ctx.cwd` and records `via = "get"` in history.
    expect_ok(fixture.codex(&["cd", &dir_a]));
    let out = json_of(&expect_ok(fixture.codex(&["get", "ctx.cw", "--json"])));
    assert_eq!(out["cell"], "ctx.cwd");
    let history = json_of(&expect_ok(fixture.codex(&["get", "ctx.history", "--json"])));
    let items = history["value"].as_array().expect("history");
    assert_eq!(items[0]["path"], "ctx.cwd");
    assert_eq!(items[0]["via"], "get");

    // More than one prefix match -> E_AMBIGUOUS with candidates in the hint.
    let error = expect_fail(fixture.codex(&["get", "env.P", "--json"]));
    assert!(error.contains("E_AMBIGUOUS"), "{error}");
    assert!(error.contains("env.PATH"), "{error}");
    assert!(error.contains("env.PWD"), "{error}");

    // History is a suggestion, not a meaning: dirB is recorded but `dirB` does not bind a cell.
    expect_ok(fixture.codex(&["cd", &fixture.dir_b.display().to_string()]));
    expect_ok(fixture.codex(&["cd", &dir_a]));
    let error = expect_fail(fixture.codex(&["get", "dirB", "--json"]));
    assert!(!error.contains("fs.\""), "history must not bind: {error}");
}

#[test]
fn round14_script_identifiers_stay_unbound_e_unbound_ident() {
    let fixture = Fixture::new();
    expect_ok(fixture.codex(&["import", "shell.default", "as", "fish"]));
    let script = fixture.home.join("unbound.codex");
    fs::write(&script, "fish\n").expect("script");
    let output = fixture.codex(&["run", &script.display().to_string()]);
    let error = expect_fail(output);
    assert!(error.contains("E_UNBOUND_IDENT"), "{error}");
    assert!(error.contains("unbound identifier `fish`"), "{error}");

    // An alias visible to the interactive get path is still not visible to a script.
    let ok_script = fixture.home.join("bound.codex");
    fs::write(&ok_script, "\"hello\"\n").expect("script");
    assert_eq!(
        expect_ok(fixture.codex(&["run", &ok_script.display().to_string()])),
        "hello\n"
    );
}
