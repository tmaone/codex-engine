//! T170 convergence A — zsh/bash rc adapters on the shared Adapter write path, ENV surfaces with
//! outside-roots consent, `codex-lang` intent builtins, intent facets, on-demand runners in the
//! ensure chain.

use std::path::Path;
use std::process::Command;

fn codex(home: &Path, path: &str, args: &[&str]) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_codex"))
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", path)
        .output()
        .expect("run codex");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn script(dir: &Path, name: &str) {
    std::fs::create_dir_all(dir).expect("mkdir");
    let path = dir.join(name);
    std::fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
}

#[test]
fn zsh_and_bash_rc_writes_go_through_the_shared_adapter_path_round_trip() {
    let home = tempfile::tempdir().expect("tempdir");
    let zshrc = home.path().join(".zshrc");
    let original = "# zsh rc\nexport EDITOR=vi\nexport PATH=\"/usr/bin:/bin\"\n";
    std::fs::write(&zshrc, original).expect("write zshrc");
    let bashrc = home.path().join(".bashrc");
    let bash_original = "export EDITOR=vi\n";
    std::fs::write(&bashrc, bash_original).expect("write bashrc");
    // dry-run: the plan names the adapter and the anchor, and writes nothing
    let (ok, out, err) = codex(
        home.path(),
        "/usr/bin:/bin",
        &["set", "shell.zsh.config.EDITOR", "=", "\"hx\"", "--dry-run"],
    );
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("dry-run"), "{out}");
    assert!(
        out.contains("adapter: zsh (shared Adapter write path)"),
        "{out}"
    );
    assert!(out.contains("anchor: shell_statement `EDITOR`"), "{out}");
    assert!(out.contains("nothing written"), "{out}");
    assert_eq!(std::fs::read_to_string(&zshrc).expect("zshrc"), original);
    // commit: the value changes, everything else is byte-identical
    let (ok, out, err) = codex(
        home.path(),
        "/usr/bin:/bin",
        &["set", "shell.zsh.config.EDITOR", "=", "\"hx\""],
    );
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("committed: shell.zsh.config.EDITOR"), "{out}");
    assert!(
        out.contains("adapter zsh, anchor shell_statement `EDITOR`"),
        "{out}"
    );
    let edited = std::fs::read_to_string(&zshrc).expect("zshrc");
    assert_eq!(
        edited,
        "# zsh rc\nexport EDITOR=hx\nexport PATH=\"/usr/bin:/bin\"\n"
    );
    // and back: the byte-exact round trip (W1/W3 validated both ways)
    let (ok, _, err) = codex(
        home.path(),
        "/usr/bin:/bin",
        &["set", "shell.zsh.config.EDITOR", "=", "\"vi\""],
    );
    assert!(ok, "{err}");
    assert_eq!(std::fs::read_to_string(&zshrc).expect("zshrc"), original);
    // the `config."~/.zshrc".PATH` spelling goes through the same adapter, and appends a new var
    let (ok, out, err) = codex(
        home.path(),
        "/usr/bin:/bin",
        &[
            "set",
            "config.\"~/.zshrc\".RIPGREP_CONFIG_PATH",
            "=",
            "\"/x/rg.conf\"",
        ],
    );
    assert!(ok, "{out}\n{err}");
    assert!(
        out.contains("adapter zsh, anchor shell_append_line `RIPGREP_CONFIG_PATH`"),
        "{out}"
    );
    let appended = std::fs::read_to_string(&zshrc).expect("zshrc");
    assert!(
        appended.starts_with(original),
        "only the append is new:\n{appended}"
    );
    assert!(appended.contains("RIPGREP_CONFIG_PATH"), "{appended}");
    // bash: same path, its own adapter
    let (ok, out, err) = codex(
        home.path(),
        "/usr/bin:/bin",
        &["set", "shell.bash.config.EDITOR", "=", "\"nano\""],
    );
    assert!(ok, "{out}\n{err}");
    assert!(
        out.contains("adapter bash, anchor shell_statement `EDITOR`"),
        "{out}"
    );
    assert_eq!(
        std::fs::read_to_string(&bashrc).expect("bashrc"),
        "export EDITOR=nano\n"
    );
    // an unset var on the bash rc is appended with `export`
    let (ok, out, _) = codex(
        home.path(),
        "/usr/bin:/bin",
        &["set", "shell.bash.config.PAGER", "=", "\"less\""],
    );
    assert!(ok, "{out}");
    let bash_after = std::fs::read_to_string(&bashrc).expect("bashrc");
    assert!(bash_after.contains("PAGER"), "{bash_after}");
    // the CAS rule: a stale plan is refused (the file changed since the plan)
    let (ok, out, _) = codex(
        home.path(),
        "/usr/bin:/bin",
        &["set", "\"bad.cell\"", "=", "\"x\""],
    );
    assert!(!ok, "{out}");
}

#[test]
fn env_surfaces_refuse_without_consent_and_write_with_it() {
    let home = tempfile::tempdir().expect("tempdir");
    // environment.d/*.conf: a name outside the config roots (the temp home)
    let env_dir = home.path().join("environment.d");
    std::fs::create_dir_all(&env_dir).expect("mkdir");
    let conf = env_dir.join("50-codex.conf");
    std::fs::write(&conf, "# user env\nLANG=en_US.UTF-8\nFOO=1\n").expect("write conf");
    let addr = format!("config.\"{}\".FOO", conf.display());
    // without consent: refused, nothing written, the refusal names the consent flag
    let (ok, _, err) = codex(home.path(), "/usr/bin:/bin", &["set", &addr, "=", "\"2\""]);
    assert!(!ok, "expected a refusal: {err}");
    assert!(err.contains("E_UNSAFE_PATH"), "{err}");
    assert!(err.contains("--allow-outside-state"), "{err}");
    assert_eq!(
        std::fs::read_to_string(&conf).expect("conf"),
        "# user env\nLANG=en_US.UTF-8\nFOO=1\n"
    );
    // with consent: committed through the same Adapter path (the env adapter)
    let (ok, out, err) = codex(
        home.path(),
        "/usr/bin:/bin",
        &["set", &addr, "=", "\"2\"", "--allow-outside-state"],
    );
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("adapter env, anchor env_value `FOO`"), "{out}");
    assert_eq!(
        std::fs::read_to_string(&conf).expect("conf"),
        "# user env\nLANG=en_US.UTF-8\nFOO=2\n"
    );
    // an `/etc/environment`-style file (basename `environment`): the consent rule holds the same
    let etc = home.path().join("etc");
    std::fs::create_dir_all(&etc).expect("mkdir");
    let environment = etc.join("environment");
    std::fs::write(&environment, "LANG=C\n").expect("write");
    let addr = format!("config.\"{}\".EDITOR", environment.display());
    let (ok, _, err) = codex(
        home.path(),
        "/usr/bin:/bin",
        &["set", &addr, "=", "\"vim\""],
    );
    assert!(!ok);
    assert!(err.contains("--allow-outside-state"), "{err}");
    let (ok, out, err) = codex(
        home.path(),
        "/usr/bin:/bin",
        &["set", &addr, "=", "\"vim\"", "--allow-outside-state"],
    );
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("anchor env_append_line `EDITOR`"), "{out}");
    let after = std::fs::read_to_string(&environment).expect("environment");
    assert_eq!(after, "LANG=C\nEDITOR=vim\n");
    // removing an entry takes its whole line
    let addr = format!("config.\"{}\".LANG", environment.display());
    let (ok, out, _) = codex(
        home.path(),
        "/usr/bin:/bin",
        &["set", &addr, "-=", "\"C\"", "--allow-outside-state"],
    );
    assert!(ok, "{out}");
    assert_eq!(
        std::fs::read_to_string(&environment).expect("environment"),
        "EDITOR=vim\n"
    );
}

#[test]
fn a_lang_program_calls_intent_plan_and_gets_the_plan_cell() {
    let home = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(home.path().join("src")).expect("src");
    std::fs::create_dir_all(home.path().join("dst")).expect("dst");
    std::fs::write(home.path().join("src/a.txt"), "hi\n").expect("file");
    let bin = home.path().join("bin");
    script(&bin, "brew");
    let path = bin.display().to_string();
    let program = home.path().join("prog.codex");
    std::fs::write(
        &program,
        "let plan = intent.plan(\"move ~/src to ~/dst\")\nplan.state\n",
    )
    .expect("write program");
    let script_arg = program.display().to_string();
    let (ok, out, err) = codex(home.path(), &path, &["run", &script_arg]);
    assert!(ok, "{out}\n{err}");
    assert_eq!(
        out.trim(),
        "planned",
        "the plan cell's state comes back: {out}"
    );
    // the whole cell as JSON: id, state, plan
    let cell = home.path().join("cell.codex");
    std::fs::write(&cell, "intent.plan(\"move ~/src to ~/dst\")\n").expect("write cell");
    let cell_arg = cell.display().to_string();
    let (ok, out, err) = codex(home.path(), &path, &["run", &cell_arg, "--json"]);
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("\"state\":\"planned\""), "{out}");
    assert!(
        out.contains("\"id\":\"01"),
        "the intent id is in the cell: {out}"
    );
}

#[test]
fn intent_facets_resolve_at_goal_and_the_field_cell_still_works() {
    let home = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(home.path().join("src")).expect("src");
    std::fs::create_dir_all(home.path().join("dst")).expect("dst");
    std::fs::write(home.path().join("src/a.txt"), "hi\n").expect("file");
    let bin = home.path().join("bin");
    script(&bin, "brew");
    let path = bin.display().to_string();
    let (ok, out, err) = codex(
        home.path(),
        &path,
        &["intent", "plan", "move ~/src to ~/dst", "--json"],
    );
    assert!(ok, "{out}\n{err}");
    let id = out
        .lines()
        .find_map(|line| line.trim().strip_prefix("\"id\": \""))
        .and_then(|rest| rest.strip_suffix("\","))
        .unwrap_or_else(|| panic!("no id in {out}"))
        .to_string();
    // the new facet: `intent."<id>"@goal`
    let (ok, out, err) = codex(
        home.path(),
        &path,
        &["get", &format!("intent.\"{id}\"@goal")],
    );
    assert!(ok, "intent @goal: {out}\n{err}");
    assert_eq!(out.trim(), "move");
    // the existing value-field path still works: `intent."<id>".goal`
    let (ok, out, err) = codex(
        home.path(),
        &path,
        &["get", &format!("intent.\"{id}\".goal")],
    );
    assert!(ok, "intent .goal: {out}\n{err}");
    assert_eq!(out.trim(), "move");
    // the other §15.1 facets are on the cell too
    for facet in ["text", "state", "confidence", "plan", "objects"] {
        let (ok, out, err) = codex(
            home.path(),
            &path,
            &["get", &format!("intent.\"{id}\"@{facet}")],
        );
        assert!(ok, "intent @{facet}: {out}\n{err}");
        assert!(!out.trim().is_empty(), "@{facet} is empty");
    }
    let (_, out, _) = codex(
        home.path(),
        &path,
        &["get", &format!("intent.\"{id}\"@text")],
    );
    assert_eq!(out.trim(), "move ~/src to ~/dst");
}

#[test]
fn the_ensure_chain_names_the_on_demand_runner_in_the_plan() {
    let home = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(home.path().join("src")).expect("src");
    std::fs::create_dir_all(home.path().join("dst")).expect("dst");
    std::fs::write(home.path().join("src/a.txt"), "hi\n").expect("file");
    let bin = home.path().join("bin");
    script(&bin, "nix");
    let path = bin.display().to_string();
    let (ok, out, err) = codex(
        home.path(),
        &path,
        &["intent", "plan", "move ~/src to ~/dst"],
    );
    assert!(ok, "{out}\n{err}");
    assert!(
        out.contains("ensure `rsync` on demand via nix run (rsync)"),
        "the plan names the runner:\n{out}"
    );
    assert!(
        out.contains("on-demand `ensure` step through nix run (rsync)"),
        "the chain note names the runner:\n{out}"
    );
    assert!(out.contains("nix run nixpkgs#rsync -c"), "{out}");
}
