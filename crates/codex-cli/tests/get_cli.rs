//! T133 CLI cases: `@layers` through the existing `codex get <cell>@facet` path, the plain
//! `shell.default` winner, and the host `env.PATH` layer stack with a temp fish config.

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
    fish_config: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let fish_dir = home.join(".config/fish");
        std::fs::create_dir_all(&fish_dir).expect("fish dir");
        let fish_config = fish_dir.join("config.fish");
        std::fs::write(
            &fish_config,
            "# user PATH\nfish_add_path ~/.local/bin\nset -gx EDITOR vim\nset -gx PATH /opt/fish/bin /usr/bin\n",
        )
        .expect("fish config");
        std::fs::create_dir_all(home.join(".local/bin")).expect("local bin");
        Self {
            _dir: dir,
            home,
            fish_config,
        }
    }

    fn codex(&self, args: &[&str]) -> Output {
        Command::new(bin())
            .args(args)
            .env_clear()
            .env("PATH", "/bin:/usr/bin")
            .env("HOME", &self.home)
            .env("PWD", &self.home)
            .output()
            .expect("run codex")
    }
}

fn expect_ok(output: Output) -> String {
    assert!(
        output.status.success(),
        "codex failed: status {:?}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("utf-8 stdout")
}

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).expect("valid json")
}

#[test]
fn shell_default_layers_and_plain_get_work_through_get() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["get", "shell.default@layers", "--json"]));
    let parsed = json_of(&out);
    assert_eq!(parsed["cell"], "shell.default");
    assert_eq!(parsed["kind"], "shell");
    let layers = parsed["facets"]["layers"]
        .as_array()
        .expect("facets.layers array");
    assert!(!layers.is_empty());
    for entry in layers {
        assert!(entry["layer"].is_string(), "{entry}");
        assert!(entry["source"].is_string(), "{entry}");
        assert!(entry["shadowed"].is_boolean(), "{entry}");
        assert!(entry.get("value").is_some(), "{entry}");
    }
    let names: Vec<&str> = layers
        .iter()
        .map(|entry| entry["layer"].as_str().expect("layer name"))
        .collect();
    assert!(names.contains(&"os_default"), "{names:?}");
    assert!(names.contains(&"declaration"), "{names:?}");
    assert!(names.contains(&"user"), "{names:?}");
    assert_eq!(names[0], "os_default");
    assert_eq!(names[1], "declaration");
    let declaration = &layers[1];
    assert_eq!(declaration["shadowed"], false);
    let user = layers
        .iter()
        .find(|entry| entry["layer"] == "user")
        .expect("user layer");
    assert_eq!(user["shadowed"], false);
    let source = user["source"].as_str().expect("user source");
    assert!(
        source.starts_with("dscl . -read /Users/") || source.starts_with("getent passwd "),
        "unexpected user layer source: {source}"
    );
    assert_eq!(layers.last().expect("last")["layer"], "user");

    let layer = json_of(&expect_ok(fixture.codex(&[
        "get",
        "shell.default@layer",
        "--json",
    ])));
    assert_eq!(layer["facets"]["layer"], "user");
    assert_eq!(
        expect_ok(fixture.codex(&["get", "shell.default@layer"])),
        "user\n"
    );

    let plain = expect_ok(fixture.codex(&["get", "shell.default"]));
    assert!(!plain.trim().is_empty(), "plain get prints the winner");
    assert!(!plain.starts_with("null"), "{plain}");
    assert_eq!(
        plain.trim(),
        user["value"]["$path"].as_str().expect("winner path")
    );

    let valid = json_of(&expect_ok(fixture.codex(&[
        "get",
        "shell.valid@value",
        "--json",
    ])));
    assert!(valid["facets"]["value"].is_array(), "{valid}");
}

#[test]
fn env_path_layers_json_has_the_host_layer_stack_and_sources() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["get", "env.PATH@layers", "--json"]));
    let parsed = json_of(&out);
    assert_eq!(parsed["cell"], "env.PATH");
    assert_eq!(parsed["kind"], "env");
    assert_eq!(parsed["value"].as_array().expect("value array").len(), 2);
    let layers = parsed["facets"]["layers"]
        .as_array()
        .expect("facets.layers array");
    let names: Vec<&str> = layers
        .iter()
        .map(|entry| entry["layer"].as_str().expect("layer name"))
        .collect();
    for expected in ["os_default", "user", "env"] {
        assert!(names.contains(&expected), "{names:?}");
    }
    assert!(layers.iter().all(|entry| {
        entry["source"]
            .as_str()
            .is_some_and(|source| !source.is_empty())
    }));
    let env = layers
        .iter()
        .find(|entry| entry["layer"] == "env")
        .expect("env layer");
    assert_eq!(env["source"], "daemon");
    assert_eq!(env["shadowed"], false);
    let user = layers
        .iter()
        .find(|entry| entry["layer"] == "user")
        .expect("user layer");
    assert_eq!(user["source"], fixture.fish_config.display().to_string());
    let user_paths: Vec<&str> = user["value"]
        .as_array()
        .expect("user paths")
        .iter()
        .map(|item| item["$path"].as_str().expect("path item"))
        .collect();
    assert!(user_paths.contains(&"/opt/fish/bin"), "{user_paths:?}");
    assert!(user_paths.contains(&"/usr/bin"), "{user_paths:?}");
    let local_bin = fixture.home.join(".local/bin").display().to_string();
    assert!(user_paths.contains(&local_bin.as_str()), "{user_paths:?}");

    let layer = json_of(&expect_ok(fixture.codex(&[
        "get",
        "env.PATH@layer",
        "--json",
    ])));
    assert_eq!(layer["facets"]["layer"], "env");
    let desc_origin = json_of(&expect_ok(fixture.codex(&[
        "get",
        "env.PATH@desc_origin",
        "--json",
    ])));
    assert_eq!(desc_origin["facets"]["desc_origin"], "derived");

    assert_eq!(
        expect_ok(fixture.codex(&["get", "env.PATH"])),
        "/bin\n/usr/bin\n"
    );
}

#[test]
fn comp_fish_get_tree_and_membership_work_through_existing_verbs() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new();
    let functions = fixture.home.join(".config/fish/functions");
    let completions = fixture.home.join(".config/fish/completions");
    for dir in [
        functions.clone(),
        completions,
        fixture.home.join(".cache/fish"),
        fixture.home.join(".local/share/fish"),
        fixture.home.join("bin"),
    ] {
        std::fs::create_dir_all(&dir).expect("fixture dir");
    }
    let greet = functions.join("greet.fish");
    std::fs::write(&greet, "function greet\n    echo hi\nend\n").expect("function");
    let fish_bin = fixture.home.join("bin/fish");
    std::fs::write(&fish_bin, "#!/bin/sh\n").expect("bin");
    let mut permissions = std::fs::metadata(&fish_bin).expect("meta").permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&fish_bin, permissions).expect("chmod");
    let path = format!("{}:/bin:/usr/bin", fixture.home.join("bin").display());
    let run = |args: &[&str]| -> Output {
        Command::new(bin())
            .args(args)
            .env_clear()
            .env("PATH", &path)
            .env("HOME", &fixture.home)
            .env("PWD", &fixture.home)
            .output()
            .expect("run codex")
    };

    let out = expect_ok(run(&["get", "comp.fish", "--json"]));
    let parsed = json_of(&out);
    assert_eq!(parsed["cell"], "comp.fish");
    assert_eq!(parsed["kind"], "directory");
    assert_eq!(
        json_of(&expect_ok(run(&["get", "comp.fish@component", "--json",])))["facets"]["component"]
            [0],
        "comp.fish"
    );
    assert_eq!(
        json_of(&expect_ok(run(&[
            "get",
            "comp.fish@component_src",
            "--json",
        ])))["facets"]["component_src"],
        "recipe"
    );
    let summary = parsed["facets"]["value"]
        .as_object()
        .expect("comp.fish summary map");
    for (surface, kind) in [
        ("config", "config"),
        ("functions", "functions"),
        ("completions", "completions"),
        ("cache", "cache"),
        ("state", "state"),
    ] {
        assert_eq!(summary[surface]["surface_kind"], kind, "{surface}");
        assert_eq!(summary[surface]["source"], "recipe", "{surface}");
    }
    assert_eq!(
        expect_ok(run(&["get", "comp.fish.functions"])),
        format!("{}\n", greet.display())
    );
    let member = json_of(&expect_ok(run(&[
        "get",
        "comp.fish.functions.greet",
        "--json",
    ])));
    assert_eq!(member["value"]["$path"], greet.display().to_string());
    assert_eq!(
        json_of(&expect_ok(run(&[
            "get",
            "comp.fish.functions.greet@component",
            "--json",
        ])))["facets"]["component"][0],
        "comp.fish"
    );
    assert_eq!(
        json_of(&expect_ok(run(&[
            "get",
            "comp.fish.functions.greet@component_src",
            "--json",
        ])))["facets"]["component_src"],
        "recipe"
    );

    let layers_json = json_of(&expect_ok(run(&[
        "get",
        "comp.fish.config@layers",
        "--json",
    ])));
    let layers = layers_json["facets"]["layers"]
        .as_array()
        .expect("facets.layers array");
    let user = layers
        .iter()
        .find(|entry| entry["layer"] == "user")
        .expect("user config layer");
    assert_eq!(
        user["source"],
        fixture.home.join(".config/fish").display().to_string()
    );
    assert_eq!(user["shadowed"], false);
    assert_eq!(
        json_of(&expect_ok(run(&[
            "get",
            "comp.fish.config@layer",
            "--json",
        ])))["facets"]["layer"],
        "user"
    );

    let tree = expect_ok(run(&["tree", "comp.fish"]));
    assert!(tree.contains("comp.fish"), "{tree}");
    assert!(tree.contains("functions"), "{tree}");
    assert!(tree.contains("config"), "{tree}");

    let bin_component = json_of(&expect_ok(run(&["get", "bin.fish@component", "--json"])));
    assert_eq!(bin_component["facets"]["component"][0], "comp.fish");
    let bin_src = json_of(&expect_ok(run(&[
        "get",
        "bin.fish@component_src",
        "--json",
    ])));
    assert_eq!(bin_src["facets"]["component_src"], "recipe");
}
