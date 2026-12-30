//! ORD-153 M6.7 acceptance: toolchains and grounding through the CLI.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    state: PathBuf,
    bin_dir: PathBuf,
    fixture_dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_path_buf();
        let home = root.join("home");
        let state = root.join("state");
        let bin_dir = root.join("bin");
        let fixture_dir = root.join("fixtures");
        for path in [&home, &state, &bin_dir, &fixture_dir] {
            std::fs::create_dir_all(path).expect("dir");
        }
        Self {
            _dir: dir,
            home,
            state,
            bin_dir,
            fixture_dir,
        }
    }

    fn write_script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.bin_dir.join(name);
        std::fs::write(&path, body).expect("script");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&path).expect("meta").permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&path, perms).expect("chmod");
        }
        path
    }

    fn write_fixture(&self, name: &str, text: &str) -> PathBuf {
        let path = self.fixture_dir.join(name);
        std::fs::write(&path, text).expect("fixture");
        path
    }

    fn nix_stub(&self) {
        self.write_script(
            "nix",
            "#!/bin/sh\ndir=$(cd \"$(dirname \"$0\")\" && pwd)\ntool=\"\"\nfor a in \"$@\"; do\n  case \"$a\" in\n    nixpkgs#*) tool=\"${a#nixpkgs#}\" ;;\n  esac\ndone\n[ -n \"$tool\" ] || exit 1\nprintf '#!/bin/sh\\necho \"%s 6.12.0\"\\n' \"$tool\" > \"$dir/$tool\"\nchmod 755 \"$dir/$tool\"\necho \"$tool\" >> \"$dir/../nix.log\"\nexit 0\n",
        );
    }

    fn mlr_man(&self) -> String {
        const MAN: &str = ".TH MLR 1 \"2026-12-30\" \"mlr 6.12.0\" \"User Commands\"\n.SH NAME\nmlr \\- Miller is a modern csv toolkit\n.SH SYNOPSIS\nmlr [options] [command] [files]\n.SH OPTIONS\n  -c, --csv   treat the input as CSV\n  -I, --icsv  input is CSV\n  -O, --ojson  output is JSON\n  -n, --dry-run  do not modify files\n  --json  emit JSON output\n.SH ENVIRONMENT\n  MLRRC  path to the rc file\n.SH FILES\n  ~/.mlrrc  user rc file\n.SH \"EXIT STATUS\"\n  0  success\n  1  error\n.SH EXAMPLES\n  mlr --icsv --ojson cat data.csv\n  mlr head -n 10 data.csv\n";
        self.write_fixture("mlr.man", MAN);
        self.write_fixture("mlr.version", "mlr 6.12.0\n");
        self.write_fixture(
            "mlr.help",
            "Usage: mlr [options] command\n  -c, --csv   treat the input as CSV\n  -n, --dry-run  do not modify files\n",
        );
        "mlr.man".to_string()
    }

    fn path_var(&self) -> String {
        format!("{}:/usr/bin:/bin", self.bin_dir.to_string_lossy())
    }

    fn codex(&self, args: &[&str]) -> Output {
        Command::new(bin())
            .args(args)
            .env_clear()
            .env("PATH", self.path_var())
            .env("HOME", &self.home)
            .env("CODEX_STATE_DIR", &self.state)
            .env("USER", "tester")
            .output()
            .expect("run codex")
    }

    fn json(&self, args: &[&str]) -> Value {
        let output = self.codex(args);
        assert!(
            output.status.success(),
            "codex {args:?} failed: {}\n{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice(&output.stdout).expect("json stdout")
    }
}

fn find_capability<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    value["capabilities"]
        .as_array()?
        .iter()
        .find(|entry| entry["capability"] == name)
}

#[test]
fn use_resolves_and_lists_capabilities() {
    let fixture = Fixture::new();
    let used = fixture.json(&["toolchain", "use", "darwin-arm64-brew+nix", "--json"]);
    assert_eq!(used["id"], "darwin-arm64-brew+nix");
    // the layers are named in order: system, package, baseline
    let layers = used["layers"].as_array().expect("layers");
    let kinds: Vec<&str> = layers
        .iter()
        .map(|layer| layer["kind"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(kinds, vec!["system", "package", "baseline"]);
    // capabilities aggregate the layers with providers
    let move_files = find_capability(&used, "move.files").expect("move.files");
    assert!(
        move_files["providers"]
            .as_array()
            .expect("providers")
            .iter()
            .any(|p| p["tool"] == "mv" && p["layer"] == "system")
    );
    let format = find_capability(&used, "format.json").expect("format.json");
    assert!(
        format["providers"]
            .as_array()
            .expect("providers")
            .iter()
            .any(|p| p["tool"] == "jq" && p["layer"] == "baseline")
    );
    let install = find_capability(&used, "pkg.install").expect("pkg.install");
    let install_tools: Vec<&str> = install["providers"]
        .as_array()
        .expect("providers")
        .iter()
        .map(|p| p["tool"].as_str().unwrap_or(""))
        .collect();
    assert!(install_tools.contains(&"brew"));
    assert!(install_tools.contains(&"nix"));
    // the id is recorded as an event, and it is the current one
    let list = fixture.json(&["toolchain", "list", "--json"]);
    assert_eq!(list["current"], "darwin-arm64-brew+nix");
    assert_eq!(list["events"][0]["kind"], "use");
}

#[test]
fn ext_enable_data_installs_mlr_and_grounds_it_from_the_man_page() {
    let fixture = Fixture::new();
    fixture.nix_stub();
    fixture.mlr_man();
    fixture.json(&["toolchain", "use", "darwin-arm64-brew+nix", "--json"]);
    let enabled = fixture.json(&[
        "toolchain",
        "ext",
        "enable",
        "data",
        "--fixture-dir",
        fixture.fixture_dir.to_str().expect("dir"),
        "--json",
    ]);
    assert_eq!(enabled["toolchain"], "darwin-arm64-brew+nix-ext[data]");
    assert_eq!(enabled["enabled"], "data");
    let ensured = enabled["ensured"].as_array().expect("ensured");
    let mlr = ensured
        .iter()
        .find(|entry| entry["tool"] == "mlr")
        .expect("mlr ensured");
    assert_eq!(mlr["installed"], true);
    assert_eq!(mlr["manager"], "nix");
    assert_eq!(
        mlr["argv"],
        serde_json::json!(["profile", "install", "nixpkgs#mlr"])
    );
    // grounded from the man page fixture: summary, synopsis, options, env, files, exit codes, examples
    let card = &mlr["card"];
    assert_eq!(card["summary"]["value"], "Miller is a modern csv toolkit");
    assert_eq!(card["summary"]["confidence"], "documented");
    assert_eq!(card["options"], 5);
    let field_confidence = card["confidence"].as_array().expect("confidence");
    assert!(
        field_confidence
            .iter()
            .any(|entry| entry["field"] == "summary" && entry["confidence"] == "documented")
    );
    assert!(
        field_confidence
            .iter()
            .any(|entry| entry["field"] == "version" && entry["confidence"] == "verified")
    );
    assert!(
        field_confidence.iter().any(
            |entry| entry["field"] == "options--dry-run" && entry["confidence"] == "documented"
        )
    );
    // the baseline names the host userland: bsd on macOS/FreeBSD, gnu on Linux
    assert_eq!(card["baseline"], codex_toolchain::host_baseline());
    // the card is in the cache and the tool is an artifact
    let cards = fixture.json(&["toolchain", "cards", "--json"]);
    let bins: Vec<&str> = cards
        .as_array()
        .expect("cards")
        .iter()
        .map(|card| card["bin"].as_str().unwrap_or(""))
        .collect();
    assert!(bins.contains(&"mlr"));
}

#[test]
fn tool_card_has_confidence_per_field_and_sources() {
    let fixture = Fixture::new();
    fixture.mlr_man();
    // a binary on PATH that the fixture probe stands in for
    fixture.write_script("mlr", "#!/bin/sh\necho \"mlr 6.12.0\"\n");
    let card = fixture.json(&[
        "toolchain",
        "ground",
        "mlr",
        "--fixture-dir",
        fixture.fixture_dir.to_str().expect("dir"),
        "--json",
    ]);
    assert_eq!(card["summary"]["confidence"], "documented");
    assert_eq!(card["summary"]["source"]["document"], "man mlr");
    assert!(card["summary"]["source"]["end"].as_u64().unwrap_or(0) > 0);
    assert_eq!(card["version"]["confidence"], "verified");
    assert_eq!(card["synopsis"]["confidence"], "documented");
    let options = card["options"].as_array().expect("options");
    assert_eq!(options.len(), 5);
    for option in options {
        assert_eq!(option["confidence"], "documented", "{option}");
        assert!(option["source"]["document"] == "man mlr");
    }
    let dry_run = options
        .iter()
        .find(|option| option["name"] == "--dry-run")
        .expect("dry-run option");
    assert_eq!(dry_run["confidence"], "documented");
    assert_eq!(card["dry_run"]["value"], "--dry-run");
    assert_eq!(card["dry_run"]["confidence"], "documented");
    assert_eq!(card["env"][0]["value"]["var"], "MLRRC");
    assert_eq!(card["files"][0]["value"]["path"], "~/.mlrrc");
    assert_eq!(card["exit_codes"][0]["value"]["code"], 0);
    assert_eq!(card["examples"].as_array().map(|a| a.len()), Some(2));
    // no field is inferred on this card: deterministic extraction only
    assert!(
        card["options"]
            .as_array()
            .expect("options")
            .iter()
            .all(|option| option["confidence"] != "inferred")
    );
}

#[test]
fn gc_lists_exactly_what_this_program_installed() {
    let fixture = Fixture::new();
    fixture.nix_stub();
    fixture.mlr_man();
    // a user-owned file that this program never installed
    let user_file = fixture.home.join("user-owned.txt");
    std::fs::write(&user_file, "mine").expect("user file");
    fixture.json(&["toolchain", "use", "darwin-arm64-brew+nix", "--json"]);
    fixture.json(&[
        "toolchain",
        "ext",
        "enable",
        "data",
        "--fixture-dir",
        fixture.fixture_dir.to_str().expect("dir"),
        "--json",
    ]);
    // while the extension is enabled nothing is removed
    let kept = fixture.json(&["toolchain", "gc", "--json"]);
    assert_eq!(kept["remove"].as_array().map(|a| a.len()), Some(0));
    assert_eq!(kept["keep"].as_array().map(|a| a.len()), Some(4));
    // disabling keeps the artifacts; gc then lists exactly the four installed by the ext
    fixture.json(&["toolchain", "ext", "disable", "data", "--json"]);
    let planned = fixture.json(&["toolchain", "gc", "--json"]);
    let remove = planned["remove"].as_array().expect("remove");
    let mut names: Vec<&str> = remove
        .iter()
        .map(|artifact| artifact["tool"].as_str().unwrap_or(""))
        .collect();
    names.sort_unstable();
    assert_eq!(names, vec!["csvkit", "duckdb", "mlr", "xsv"]);
    assert!(remove.iter().all(|artifact| {
        !artifact["path"]
            .as_str()
            .unwrap_or("")
            .contains("user-owned")
    }));
    // apply removes them and leaves the user file alone
    let applied = fixture.json(&["toolchain", "gc", "--apply", "--json"]);
    assert_eq!(applied["outcomes"].as_array().map(|a| a.len()), Some(4));
    for name in &names {
        assert!(!fixture.bin_dir.join(name).exists(), "{name} removed");
    }
    assert!(user_file.exists(), "user file untouched");
    // the store no longer lists them
    let after = fixture.json(&["toolchain", "gc", "--json"]);
    assert_eq!(after["remove"].as_array().map(|a| a.len()), Some(0));
}

#[test]
fn protected_system_paths_are_never_removed() {
    // the guard is a pure function: a protected root is refused
    let path = Path::new("/usr/bin/mv");
    assert!(codex_toolchain::protected_path(&path.to_string_lossy()));
    let ok = Path::new("/tmp/not-system");
    assert!(!codex_toolchain::protected_path(&ok.to_string_lossy()));
}
