//! CLI integration tests: the `codex` binary end to end, with a fixture HOME and PATH
//! (ORD-004 / M0-DoR D4, D7). Golden JSON (compact and pretty), text output, errors, exit
//! codes.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

/// A fixture home: `a.txt` (hello), `.hidden` (x), `sub/inner.txt` (inner), symlinks
/// `link -> a.txt` and `dirlink -> sub`.
struct Fixture {
    _dir: TempDir,
    home: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        std::fs::write(home.join("a.txt"), b"hello").expect("a.txt");
        std::fs::write(home.join(".hidden"), b"x").expect(".hidden");
        std::fs::create_dir(home.join("sub")).expect("sub");
        std::fs::write(home.join("sub/inner.txt"), b"inner").expect("inner.txt");
        std::os::unix::fs::symlink("a.txt", home.join("link")).expect("link");
        std::os::unix::fs::symlink("sub", home.join("dirlink")).expect("dirlink");
        Self { _dir: dir, home }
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

/// A fixture directory holding `count` files named `f000` … — for the truncation cap.
fn many_files(count: usize) -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    for index in 0..count {
        std::fs::write(dir.path().join(format!("f{index:03}")), b"").expect("file");
    }
    dir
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

fn expect_err(output: Output, code: &str) -> String {
    assert_eq!(
        output.status.code(),
        Some(1),
        "exit code for {code}: stderr {}",
        stderr_of(&output)
    );
    assert!(
        output.stdout.is_empty(),
        "stdout on error: {}",
        stdout_of(&output)
    );
    let stderr = stderr_of(&output);
    assert!(
        stderr.starts_with(&format!("{code}: ")),
        "stderr should start with `{code}: `, got {stderr:?}"
    );
    stderr
}

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).expect("valid json")
}

// ─────────────────────────────── get: JSON golden ───────────────────────────────

#[test]
fn get_env_path_json_compact_golden() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["get", "env.PATH", "--json"]));
    assert_eq!(
        out,
        "{\"cell\":\"env.PATH\",\"epoch\":0,\"facets\":{\"value\":[{\"$path\":\"/bin\"},\
         {\"$path\":\"/usr/bin\"}]},\"kind\":\"env\",\"type\":\"List[Path]\",\"value\":\
         [{\"$path\":\"/bin\"},{\"$path\":\"/usr/bin\"}]}\n"
    );
    let parsed = json_of(&out);
    assert_eq!(parsed["cell"], "env.PATH");
    assert_eq!(parsed["kind"], "env");
    assert_eq!(parsed["type"], "List[Path]");
    assert_eq!(parsed["epoch"], 0);
}

#[test]
fn get_env_path_json_pretty_golden() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["get", "env.PATH", "--json", "--pretty"]));
    let expected = "\
{
  \"cell\": \"env.PATH\",
  \"epoch\": 0,
  \"facets\": {
    \"value\": [
      {
        \"$path\": \"/bin\"
      },
      {
        \"$path\": \"/usr/bin\"
      }
    ]
  },
  \"kind\": \"env\",
  \"type\": \"List[Path]\",
  \"value\": [
    {
      \"$path\": \"/bin\"
    },
    {
      \"$path\": \"/usr/bin\"
    }
  ]
}
";
    assert_eq!(out, expected);
    assert_eq!(
        json_of(&out),
        json_of(&expect_ok(fixture.codex(&["get", "env.PATH", "--json"])))
    );
}

#[test]
fn get_absent_domain_json_golden() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["get", "pkg", "--json"]));
    assert_eq!(
        out,
        "{\"cell\":\"pkg\",\"epoch\":0,\"facets\":{\"desc\":\"absent: domain `pkg` has no \
         provider on this machine (R1)\",\"value\":null},\"kind\":null,\"type\":\"Null\",\
         \"value\":null}\n"
    );
    let parsed = json_of(&out);
    assert!(parsed["kind"].is_null());
    assert!(parsed["value"].is_null());
    assert_eq!(parsed["facets"]["value"], Value::Null);
}

#[test]
fn get_text_mode_prints_the_value() {
    let fixture = Fixture::new();
    assert_eq!(
        expect_ok(fixture.codex(&["get", "env.PATH"])),
        "/bin\n/usr/bin\n"
    );
    assert_eq!(
        expect_ok(fixture.codex(&["get", "env.PATH@type"])),
        "List[Path]\n"
    );
    assert_eq!(
        expect_ok(fixture.codex(&["get", "env.PATH@type,@desc"])),
        "@type: List[Path]\n@desc: environment variable PATH\n"
    );
    assert_eq!(
        expect_ok(fixture.codex(&["get", "env.HOME"])),
        format!("{}\n", fixture.home.display())
    );
}

#[test]
fn get_single_facet_json_carries_requested_facets_only() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["get", "env.PATH@type", "--json"]));
    let parsed = json_of(&out);
    let facets = parsed["facets"].as_object().expect("facets object");
    assert_eq!(facets.len(), 1);
    assert_eq!(facets["type"], "List[Path]");
    // Top-level `value` stays the cell's value; `facets` holds only what was asked.
    let items = parsed["value"].as_array().expect("value array");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["$path"], "/bin");
}

// ─────────────────────────────── get: R10 / errors ───────────────────────────────

#[test]
fn get_null_facet_json_carries_the_reason_under_desc() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["get", "env.HOME@hash", "--json"]));
    let parsed = json_of(&out);
    assert_eq!(parsed["facets"]["hash"], Value::Null);
    assert_eq!(
        parsed["facets"]["desc"],
        "not computed: an environment variable has no file bytes"
    );
    assert!(
        out.starts_with("{\"cell\":\"env.HOME\",\"epoch\":0,\"facets\":{\"desc\":"),
        "{out}"
    );
    assert!(
        out.contains("},\"kind\":\"env\",\"type\":\"Str\",\"value\":"),
        "{out}"
    );

    // Text mode for a null facet: `null (reason)`.
    assert_eq!(
        expect_ok(fixture.codex(&["get", "env.HOME@hash"])),
        "null (not computed: an environment variable has no file bytes)\n"
    );
}

#[test]
fn get_hash_of_a_fixture_file_is_computed_on_request() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["get", "fs.~.\"a.txt\"@hash", "--json"]));
    let parsed = json_of(&out);
    let expected: String = blake3::hash(b"hello")
        .to_hex()
        .as_str()
        .chars()
        .take(16)
        .collect();
    assert_eq!(parsed["facets"]["hash"], expected);
    // Without asking, the skeleton carries a null hash with its reason.
    let plain = json_of(&expect_ok(fixture.codex(&[
        "get",
        "fs.~.\"a.txt\"@hash",
        "--json",
    ])));
    assert_eq!(plain["facets"]["hash"], expected);
}

#[test]
fn errors_are_stable_codes_on_stderr_exit_1() {
    let fixture = Fixture::new();

    let stderr = expect_err(fixture.codex(&["get", "widget"]), "E_UNKNOWN_DOMAIN");
    assert_eq!(stderr, "E_UNKNOWN_DOMAIN: unknown domain `widget`\n");

    let stderr = expect_err(fixture.codex(&["get", "env.PAHT"]), "E_NOT_FOUND");
    assert_eq!(
        stderr,
        "E_NOT_FOUND: no such cell `env.PAHT`\n  candidates: PATH\n"
    );

    let stderr = expect_err(fixture.codex(&["get", "env.PATH@descc"]), "E_NO_FACET");
    assert!(
        stderr.starts_with("E_NO_FACET: no facet `@descc`"),
        "{stderr}"
    );
    assert!(stderr.contains("  hint: did you mean @desc?"), "{stderr}");
    assert!(stderr.contains("  path: env.PATH\n"), "{stderr}");

    let stderr = expect_err(fixture.codex(&["get", "env."]), "E_PARSE");
    assert_eq!(stderr, "E_PARSE: expected a segment after `.`\n  at 1:5\n");

    let stderr = expect_err(fixture.codex(&["get", "fs.~.missing"]), "E_NOT_FOUND");
    assert!(stderr.starts_with("E_NOT_FOUND: "), "{stderr}");

    let stderr = expect_err(fixture.codex(&["tree", "widget"]), "E_UNKNOWN_DOMAIN");
    assert_eq!(stderr, "E_UNKNOWN_DOMAIN: unknown domain `widget`\n");

    let stderr = expect_err(fixture.codex(&["tree", "env.PATH@type"]), "E_PARSE");
    assert!(stderr.starts_with("E_PARSE: "), "{stderr}");

    let stderr = expect_err(fixture.codex(&["get", "@type"]), "E_PARSE");
    assert!(
        stderr.contains("a cell path is required before a facet list"),
        "{stderr}"
    );
}

// ─────────────────────────────── tree ───────────────────────────────

#[test]
fn tree_env_depth_1_json_golden_compact_and_pretty() {
    let fixture = Fixture::new();
    let compact = expect_ok(fixture.codex(&["tree", "env", "--json"]));
    assert_eq!(
        compact,
        "{\"cell\":\"env\",\"children\":[\
         {\"cell\":\"env.HOME\",\"children\":[],\"epoch\":0,\"kind\":\"env\"},\
         {\"cell\":\"env.PATH\",\"children\":[],\"epoch\":0,\"kind\":\"env\"},\
         {\"cell\":\"env.PWD\",\"children\":[],\"epoch\":0,\"kind\":\"env\"}],\
         \"epoch\":0,\"kind\":\"directory\"}\n"
    );
    let pretty = expect_ok(fixture.codex(&["tree", "env", "--json", "--pretty"]));
    let expected_pretty = "\
{
  \"cell\": \"env\",
  \"children\": [
    {
      \"cell\": \"env.HOME\",
      \"children\": [],
      \"epoch\": 0,
      \"kind\": \"env\"
    },
    {
      \"cell\": \"env.PATH\",
      \"children\": [],
      \"epoch\": 0,
      \"kind\": \"env\"
    },
    {
      \"cell\": \"env.PWD\",
      \"children\": [],
      \"epoch\": 0,
      \"kind\": \"env\"
    }
  ],
  \"epoch\": 0,
  \"kind\": \"directory\"
}
";
    assert_eq!(pretty, expected_pretty);
    assert_eq!(json_of(&compact), json_of(&pretty));
}

#[test]
fn tree_env_text_is_sorted_and_indented() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["tree", "env"]));
    assert_eq!(
        out,
        "env  directory\n  HOME  env\n  PATH  env\n  PWD  env\n"
    );
}

#[test]
fn tree_depth_0_shows_only_the_cell() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["tree", "env", "--depth", "0", "--json"]));
    assert_eq!(
        out,
        "{\"cell\":\"env\",\"children\":[],\"epoch\":0,\"kind\":\"directory\"}\n"
    );
    let text = expect_ok(fixture.codex(&["tree", "env", "--depth", "0"]));
    assert_eq!(text, "env  directory\n");
}

#[test]
fn tree_home_depth_2_json_has_the_fixture_tree() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["tree", "fs.~", "--depth", "2", "--json"]));
    let parsed = json_of(&out);
    assert_eq!(parsed["cell"], "fs.~");
    assert_eq!(parsed["kind"], "directory");
    assert!(parsed["size"].is_i64());
    assert!(parsed["mtime"].is_i64());
    assert!(parsed.get("truncated").is_none());
    let children = parsed["children"].as_array().expect("children");
    let names: Vec<&str> = children
        .iter()
        .map(|child| child["cell"].as_str().expect("cell"))
        .collect();
    assert_eq!(
        names,
        vec![
            "fs.~.\".hidden\"",
            "fs.~.\"a.txt\"",
            "fs.~.dirlink",
            "fs.~.link",
            "fs.~.sub"
        ]
    );
    let by_name = |name: &str| -> &Value {
        children
            .iter()
            .find(|child| child["cell"] == name)
            .unwrap_or_else(|| panic!("missing child {name}"))
    };
    let file = by_name("fs.~.\"a.txt\"");
    assert_eq!(file["kind"], "file");
    assert_eq!(file["size"], 5);
    assert!(file["mtime"].is_i64());
    assert_eq!(file["children"].as_array().expect("children").len(), 0);

    let sub = by_name("fs.~.sub");
    assert_eq!(sub["kind"], "directory");
    let inner = sub["children"].as_array().expect("sub children");
    assert_eq!(inner.len(), 1);
    assert_eq!(inner[0]["cell"], "fs.~.sub.\"inner.txt\"");
    assert_eq!(inner[0]["size"], 5);

    // A symlinked directory is not followed (fs lstat rule, T3).
    let dirlink = by_name("fs.~.dirlink");
    assert_eq!(dirlink["kind"], "file");
    assert_eq!(dirlink["children"].as_array().expect("children").len(), 0);
}

#[test]
fn tree_home_text_has_size_and_mtime_when_cheap() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["tree", "fs.~", "--depth", "1"]));
    let lines: Vec<&str> = out.lines().collect();
    assert!(
        lines[0].starts_with("fs.~  directory  size="),
        "{:?}",
        lines[0]
    );
    assert!(lines[0].contains("  mtime="), "{:?}", lines[0]);
    assert!(
        lines[1].starts_with("  \".hidden\"  file  size=1"),
        "{:?}",
        lines[1]
    );
    assert!(
        lines[2].starts_with("  \"a.txt\"  file  size=5"),
        "{:?}",
        lines[2]
    );
    assert!(
        lines[3].starts_with("  dirlink  file  size=3"),
        "{:?}",
        lines[3]
    );
    assert!(
        lines[4].starts_with("  link  file  size=5"),
        "{:?}",
        lines[4]
    );
    assert!(
        lines[5].starts_with("  sub  directory  size="),
        "{:?}",
        lines[5]
    );
    assert_eq!(lines.len(), 6);
}

#[test]
fn tree_home_depth_2_text_indents_children() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["tree", "fs.~", "--depth", "2"]));
    assert!(
        out.contains("    \"inner.txt\"  file  size=5  mtime="),
        "{out}"
    );
    assert!(out.lines().count() == 7, "{out}");
}

#[test]
fn tree_of_a_file_is_the_file_only() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&["tree", "fs.~.\"a.txt\""]));
    assert!(out.starts_with("fs.~.\"a.txt\"  file  size=5"), "{out}");
    assert_eq!(out.lines().count(), 1);
}

#[test]
fn tree_caps_a_large_listing_and_marks_it_truncated() {
    let dir = many_files(259);
    let output = Command::new(bin())
        .args(["tree", "fs.~", "--depth", "1", "--json"])
        .env_clear()
        .env("PATH", "/bin:/usr/bin")
        .env("HOME", dir.path())
        .output()
        .expect("run codex");
    let out = expect_ok(output);
    let parsed = json_of(&out);
    assert_eq!(parsed["truncated"], true);
    assert_eq!(parsed["children"].as_array().expect("children").len(), 256);

    let text = expect_ok(
        Command::new(bin())
            .args(["tree", "fs.~", "--depth", "1"])
            .env_clear()
            .env("PATH", "/bin:/usr/bin")
            .env("HOME", dir.path())
            .output()
            .expect("run codex"),
    );
    assert!(
        text.ends_with("  … truncated (256 of 259 children)\n"),
        "{}",
        text.lines().last().unwrap_or_default()
    );
    assert_eq!(text.lines().count(), 1 + 256 + 1);
}

#[test]
fn tree_bin_lists_path_executables() {
    let dir = tempfile::tempdir().expect("tempdir");
    let tool = dir.path().join("mytool");
    std::fs::write(&tool, b"#!/bin/sh\necho hi\n").expect("write");
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let path = format!("{}:/bin", dir.path().display());
    let output = Command::new(bin())
        .args(["get", "bin.mytool", "--json"])
        .env_clear()
        .env("PATH", &path)
        .env("HOME", dir.path())
        .output()
        .expect("run codex");
    let parsed = json_of(&expect_ok(output));
    assert_eq!(parsed["cell"], "bin.mytool");
    assert_eq!(parsed["kind"], "binary");
    assert_eq!(
        parsed["value"],
        serde_json::json!({"$path": tool.display().to_string()})
    );
}

// ─────────────────────────────── cli surface ───────────────────────────────

#[test]
fn version_and_help() {
    let fixture = Fixture::new();
    let version = expect_ok(fixture.codex(&["--version"]));
    assert_eq!(version, format!("codex {}\n", env!("CARGO_PKG_VERSION")));
    let help = expect_ok(fixture.codex(&["--help"]));
    assert!(help.contains("USAGE"), "{help}");
    assert!(help.contains("codex <domain> <verb>"), "{help}");
    assert!(help.contains("graph"), "{help}");
    assert!(help.contains("get tree"), "{help}");
    let get_help = expect_ok(fixture.codex(&["get", "--help"]));
    assert!(get_help.contains("--json"), "{get_help}");
    assert!(get_help.contains("--pretty"), "{get_help}");
    let tree_help = expect_ok(fixture.codex(&["tree", "--help"]));
    assert!(tree_help.contains("--depth"), "{tree_help}");
}

#[test]
fn host_smoke_get_and_depth_2_tree() {
    // The M0 exit-criterion commands on this host, whatever the host contains.
    let get = Command::new(bin())
        .args(["get", "env.PATH", "--json"])
        .output()
        .expect("run codex");
    let parsed = json_of(&expect_ok(get));
    assert_eq!(parsed["cell"], "env.PATH");
    assert!(
        parsed["value"]
            .as_array()
            .is_some_and(|items| !items.is_empty()),
        "host PATH is non-empty"
    );

    let tree = Command::new(bin())
        .args(["tree", "fs.~", "--depth", "2"])
        .output()
        .expect("run codex");
    let text = expect_ok(tree);
    assert!(
        text.starts_with("fs.~  directory  size="),
        "{}",
        &text[..text.len().min(80)]
    );
    assert!(
        text.lines()
            .next()
            .is_some_and(|line| line.contains("  mtime=")),
        "{}",
        &text[..text.len().min(80)]
    );
}
