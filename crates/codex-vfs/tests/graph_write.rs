//! T196 (ORD-192) — the `graph` write path: a write to a value file is a `codex set` through
//! the write gate and the audit (the history agent carries the mount's audit tag); a value that
//! does not parse is `EINVAL`; a read-only facet and a cell that is not a `codex set` address
//! are `EROFS`; a read-only volume refuses every write.
//!
//! The writable graph view is the `config` domain: a cell `config."<file>".<path>` is exactly a
//! `codex set` address, so a write through the mount is the gate's own write.

use std::path::Path;

use codex_vfs::addr::AddressEnv;
use codex_vfs::graph::{GraphOptions, GraphSource};
use codex_vfs::{VfsError, Volume};

/// Every line of every history file under `state/history`.
fn history_lines(state: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let history = state.join("history");
    let Ok(entries) = std::fs::read_dir(&history) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Ok(inner) = std::fs::read_dir(&path) {
                for file in inner.flatten() {
                    if let Ok(text) = std::fs::read_to_string(file.path()) {
                        out.extend(text.lines().map(str::to_string));
                    }
                }
            }
        } else if let Ok(text) = std::fs::read_to_string(&path) {
            out.extend(text.lines().map(str::to_string));
        }
    }
    out
}

#[test]
fn a_graph_write_is_a_codex_set_through_the_gate_and_the_audit() {
    let temp = tempfile::tempdir().expect("tempdir");
    let config = temp.path().join("config.fish");
    std::fs::write(&config, "set -gx GREETING old\n").expect("config");
    let state = temp.path().join("state");
    std::fs::create_dir_all(&state).expect("state");
    let env = AddressEnv {
        home: Some(temp.path().to_path_buf()),
        xdg_config_home: None,
    };
    let options = GraphOptions {
        domain: Some("config".to_string()),
        read_only: false,
        state_dir: state.clone(),
        audit_tag: "mount:graph".to_string(),
    };
    let source = GraphSource::open(options)
        .expect("open the config domain")
        .with_env(env.clone());
    // the file segment is one encoded directory name (`/` is `%2F`)
    let file = codex_vfs::graph::encode_segment(&config.to_string_lossy());
    let cell = format!("/{file}/GREETING@value");

    // the cell reads its value as JSON through the facet file (a fish list of one)
    let before = source.read(&cell, 0, 4096).expect("GREETING@value");
    assert_eq!(String::from_utf8_lossy(&before).trim(), "[\"old\"]");

    // the write: buffered, read back from the buffer, committed on flush
    assert_eq!(source.write(&cell, 0, b"[\"new\"]").expect("write"), 7);
    assert_eq!(
        source.read(&cell, 0, 4096).expect("buffered read"),
        b"[\"new\"]"
    );
    source.flush(&cell).expect("flush commits through the gate");
    let after = std::fs::read_to_string(&config).expect("config after");
    assert!(after.contains("new"), "the gate wrote the value: {after}");
    assert!(!after.contains(" old"), "the old value is gone: {after}");
    // the graph resolves the committed value
    let value = source.read(&cell, 0, 4096).expect("GREETING@value after");
    assert_eq!(String::from_utf8_lossy(&value).trim(), "[\"new\"]");

    // the audit: the history line is the gate's own, its agent the mount's audit tag
    let lines = history_lines(&state);
    assert!(!lines.is_empty(), "the gate wrote a history line");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("codex-mountd[mount:graph]")),
        "the audit tag is on the history line: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("\"op\":\"set\"") && line.contains("\"epoch\":1")),
        "the history line is the gate's own commit record: {lines:?}"
    );

    // a value that does not parse is EINVAL (the §7.2 literal grammar: bare words must be quoted)
    source
        .write(&cell, 0, b"bare word")
        .expect("buffer the bad literal");
    match source.flush(&cell) {
        Err(VfsError::Invalid(_)) => {}
        other => panic!("a bare word must be EINVAL, got {other:?}"),
    }
    let line = std::fs::read_to_string(&config).expect("config unchanged");
    assert!(
        line.contains("GREETING") && line.contains("new") && !line.contains("bare"),
        "a refused set leaves the file untouched: {line}"
    );

    // a new key is the gate's own refusal (fish creation is not supported in M1): nothing
    // bypasses the gate — the mount gives back the gate's E_NOT_FOUND
    let fresh = format!("/{file}/ADDED@value");
    source.create(&fresh, 0o644).expect("create buffers");
    source.write(&fresh, 0, b"\"yes\"").expect("buffer");
    match source.flush(&fresh) {
        Err(VfsError::NotFound) => {}
        other => panic!("a new key is the gate's E_NOT_FOUND, got {other:?}"),
    }
    let unchanged = std::fs::read_to_string(&config).expect("config");
    assert!(!unchanged.contains("ADDED"), "{unchanged}");

    // a read-only facet is EROFS
    let desc = format!("/{file}/GREETING@desc");
    match source.write(&desc, 0, b"\"x\"") {
        Err(VfsError::ReadOnly) => {}
        other => panic!("a facet other than @value is EROFS, got {other:?}"),
    }
    match source.create(&desc, 0o644) {
        Err(VfsError::ReadOnly) => {}
        other => panic!("creating a facet file is EROFS, got {other:?}"),
    }

    // a cell that is not a `codex set` address is a read-only cell: a write is EROFS
    let read_env = GraphSource::open(GraphOptions {
        domain: Some("env".to_string()),
        read_only: false,
        state_dir: state.clone(),
        audit_tag: "mount:graph".to_string(),
    })
    .expect("open env rw")
    .with_env(env.clone());
    read_env
        .write("/PATH@value", 0, b"\"x\"")
        .expect("buffer into an env cell");
    match read_env.flush("/PATH@value") {
        Err(VfsError::ReadOnly) => {}
        other => panic!("an env cell is not a set address: expected EROFS, got {other:?}"),
    }

    // a read-only volume refuses the write outright
    let read_only = GraphSource::open(GraphOptions {
        domain: Some("config".to_string()),
        read_only: true,
        state_dir: state.clone(),
        audit_tag: "mount:graph".to_string(),
    })
    .expect("open config ro")
    .with_env(env);
    match read_only.write(&cell, 0, b"\"z\"") {
        Err(VfsError::ReadOnly) => {}
        other => panic!("the read-only graph volume is EROFS, got {other:?}"),
    }
}
