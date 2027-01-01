//! T208 (ORD-204) — the `srv` registry: `codex srv list` / `describe`, the IDL text of each
//! entry, `codex get srv/models` through the graph read path, and the control filesystem's
//! `srv/<name>` files (IDL + status, read-only).

use std::path::Path;
use std::process::Command;

use serde_json::Value;

const ENTRIES: [&str; 7] = [
    "cpu", "models", "jobs", "graph", "recall", "audit", "shares",
];

fn codex(home: &Path, args: &[&str]) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_codex"))
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", "/usr/bin:/bin")
        .output()
        .expect("run codex");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn srv_list_shows_the_seven_entries_and_srv_describe_prints_the_idl() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = std::fs::canonicalize(dir.path()).expect("canonical");

    let (ok, out, err) = codex(&home, &["srv", "list"]);
    assert!(ok, "srv list: {out}\n{err}");
    assert!(out.starts_with("NAME"), "{out}");
    for name in ENTRIES {
        assert!(
            out.lines().any(|line| line.starts_with(name)),
            "the list has {name}:\n{out}"
        );
    }
    assert!(out.contains("netnode:cpu"), "{out}");
    assert!(out.contains("local:codexd/models"), "{out}");
    assert!(
        out.contains("models.caps, models.infer, models.embed, models.rerank"),
        "{out}"
    );

    let (ok, out, err) = codex(&home, &["srv", "list", "--json"]);
    assert!(ok, "srv list --json: {out}\n{err}");
    let value: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(value["count"], 7);
    let entries = value["entries"].as_array().expect("entries");
    assert_eq!(entries[0]["name"], "cpu");
    assert_eq!(entries[0]["status"], "live");
    assert!(
        entries[0]["idl"]
            .as_str()
            .expect("idl")
            .contains("interface srv.cpu")
    );
    for entry in entries {
        let name = entry["name"].as_str().expect("name");
        for field in ["endpoint", "idl", "grants", "status"] {
            assert!(!entry[field].is_null(), "{name}: {field} missing");
        }
        assert!(
            entry["idl"]
                .as_str()
                .expect("idl")
                .contains(&format!("interface srv.{name}")),
            "{name}: the IDL names its interface"
        );
        assert!(
            entry["idl"].as_str().expect("idl").contains("\nmethod "),
            "{name}: the IDL lists methods"
        );
    }

    let (ok, out, err) = codex(&home, &["srv", "describe", "models"]);
    assert!(ok, "srv describe models: {out}\n{err}");
    assert!(
        out.starts_with("srv/models — live\nendpoint: local:codexd/models\n"),
        "{out}"
    );
    assert!(out.contains("interface srv.models"), "{out}");
    assert!(out.contains("method ModelInfer("), "{out}");
    assert!(out.contains("error Quota"), "{out}");

    let (ok, out, err) = codex(&home, &["srv", "describe", "cpu"]);
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("netnode:cpu"), "{out}");
    assert!(out.contains("method SessionOpen("), "{out}");

    let (ok, out, err) = codex(&home, &["srv", "describe", "models", "--json"]);
    assert!(ok, "{out}\n{err}");
    let value: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(value["name"], "models");
    assert_eq!(value["endpoint"], "local:codexd/models");
    assert_eq!(value["grants"][0], "models.caps");
    assert!(
        value["idl"]
            .as_str()
            .expect("idl")
            .contains("interface srv.models")
    );

    let (ok, out, err) = codex(&home, &["srv", "describe", "nope"]);
    assert!(!ok, "an unknown entry fails: {out}");
    let text = format!("{out}{err}");
    assert!(text.contains("E_NOT_FOUND"), "{text}");
    assert!(
        text.contains("entries: cpu, models, jobs, graph, recall, audit, shares"),
        "{text}"
    );
}

#[test]
fn codex_get_reads_srv_through_the_graph_read_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = std::fs::canonicalize(dir.path()).expect("canonical");

    // the control-FS spelling `srv/<name>` and the cell spelling `srv.<name>` both read
    let (ok, out, err) = codex(&home, &["get", "srv/models"]);
    assert!(ok, "get srv/models: {out}\n{err}");
    let value: Value = serde_json::from_str(&out).expect("the value is the entry JSON");
    assert_eq!(value["name"], "models");
    assert_eq!(value["status"], "live");
    assert!(
        value["idl"]
            .as_str()
            .expect("idl")
            .contains("interface srv.models")
    );
    assert_eq!(value["grants"][2], "models.embed");

    let (ok, out, err) = codex(&home, &["get", "srv.models.idl"]);
    assert!(ok, "get srv.models.idl: {out}\n{err}");
    assert!(out.starts_with("# srv/models — the model plane"), "{out}");
    assert!(out.contains("method ModelEmbed("), "{out}");

    let (ok, out, err) = codex(&home, &["get", "srv.models.status"]);
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), "live");

    let (ok, out, err) = codex(&home, &["get", "srv/models", "--json"]);
    assert!(ok, "{out}\n{err}");
    let value: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(value["cell"], "srv.models");

    let (ok, out, err) = codex(&home, &["tree", "srv", "--depth", "1"]);
    assert!(ok, "{out}\n{err}");
    for name in ENTRIES {
        assert!(out.contains(name), "tree srv lists {name}:\n{out}");
    }

    let (ok, _out, err) = codex(&home, &["get", "srv/nope"]);
    assert!(!ok, "an unknown entry is an error");
    assert!(err.contains("E_NOT_FOUND"), "{err}");
}

#[test]
fn the_control_filesystem_reads_srv_entries_as_idl_plus_status_files() {
    use codex_vfs::graph::{GraphOptions, GraphSource};
    use codex_vfs::{Kind, VfsError, Volume};

    let source = GraphSource::open(GraphOptions::default()).expect("open the control filesystem");
    let root = source.readdir("/").expect("readdir /");
    assert!(
        root.iter()
            .any(|entry| entry.name == "srv" && entry.kind == Kind::Dir),
        "the root lists srv: {root:?}"
    );
    let entries = source.readdir("/srv").expect("readdir /srv");
    let names: Vec<String> = entries.iter().map(|entry| entry.name.clone()).collect();
    assert_eq!(
        names,
        [
            "audit", "cpu", "graph", "jobs", "models", "recall", "shares"
        ]
    );
    assert!(entries.iter().all(|entry| entry.kind == Kind::File));

    let bytes = source
        .read("/srv/models", 0, 1 << 20)
        .expect("read /srv/models");
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.starts_with("srv/models — live\nendpoint: local:codexd/models\n"),
        "{text}"
    );
    assert!(
        text.contains("grants: models.caps, models.infer, models.embed, models.rerank\n"),
        "{text}"
    );
    assert!(text.contains("interface srv.models"), "{text}");
    assert!(text.contains("method ModelRerank("), "{text}");
    let attr = source.getattr("/srv/models").expect("attr");
    assert_eq!(attr.kind, Kind::File);
    assert_eq!(attr.size as usize, bytes.len());
    // a ranged read returns the slice
    let head = source.read("/srv/models", 0, 10).expect("head");
    assert_eq!(String::from_utf8_lossy(&head), "srv/models");

    let cpu = source.read("/srv/cpu", 0, 1 << 20).expect("read /srv/cpu");
    let cpu = String::from_utf8_lossy(&cpu);
    assert!(cpu.starts_with("srv/cpu — live\n"), "{cpu}");
    assert!(cpu.contains("method SessionPoll("), "{cpu}");

    // read-only: the srv files refuse every write, even in rw mode
    assert!(matches!(
        source.write("/srv/models", 0, b"x"),
        Err(VfsError::ReadOnly)
    ));
    assert!(matches!(
        source.create("/srv/x", 0o644),
        Err(VfsError::ReadOnly)
    ));
    assert!(matches!(
        source.read("/srv/nope", 0, 64),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        source.readdir("/srv/models"),
        Err(VfsError::NotDir)
    ));
    let rw = GraphSource::open(GraphOptions {
        read_only: false,
        ..GraphOptions::default()
    })
    .expect("rw control filesystem");
    assert!(matches!(
        rw.write("/srv/models", 0, b"x"),
        Err(VfsError::ReadOnly)
    ));
}
