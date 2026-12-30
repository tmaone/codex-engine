//! CLI integration tests for `codex type`, `codex get 'type.*'` and `codex get seed@*` (ORD-142).

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

fn codex(args: &[&str]) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_codex"))
        .args(args)
        .output()
        .expect("run codex");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn run_json(args: &[&str]) -> Value {
    let (ok, stdout, stderr) = codex(args);
    assert!(
        ok,
        "command failed: {args:?}\nstdout: {stdout}\nstderr: {stderr}"
    );
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("not JSON: {error}\n{stdout}"))
}

fn tempdir() -> tempfile::TempDir {
    tempfile::tempdir().expect("tempdir")
}

#[test]
fn type_extension_ts_returns_two_candidates() {
    let value = run_json(&["type", "x.ts", "--json"]);
    let candidates = value.as_array().expect("candidates array");
    assert_eq!(candidates.len(), 2, "{value}");
    assert_eq!(candidates[0]["mime"], "text/typescript");
    assert_eq!(candidates[0]["language"], "TypeScript");
    assert!(
        candidates[0]["sources"]
            .as_array()
            .expect("sources")
            .iter()
            .any(|source| source == "linguist")
    );
    assert_eq!(candidates[1]["mime"], "video/mp2t");
    let second_sources = candidates[1]["sources"].as_array().expect("sources");
    assert!(second_sources.iter().any(|source| source == "mime-db"));
    assert!(second_sources.iter().any(|source| source == "iana"));

    let (ok, text, _) = codex(&["type", "x.ts"]);
    assert!(ok);
    assert!(text.contains("text/typescript"));
    assert!(text.contains("video/mp2t"));
}

#[test]
fn type_mime_returns_merged_record_and_get_type_path_works() {
    let record = run_json(&["type", "image/png", "--json"]);
    assert_eq!(record["mime"], "image/png");
    assert!(
        record["extensions"]
            .as_array()
            .expect("extensions")
            .iter()
            .any(|ext| ext == "png")
    );
    let sources = record["sources"].as_array().expect("sources");
    for expected in ["iana", "mime-db", "shared-mime-info", "libmagic"] {
        assert!(
            sources.iter().any(|s| s["source"] == expected),
            "missing {expected}"
        );
    }

    let envelope = run_json(&["get", "type.\"x.ts\"", "--json"]);
    assert_eq!(envelope["cell"], "type.\"x.ts\"");
    let candidates = envelope["value"].as_array().expect("value array");
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0]["mime"], "text/typescript");
    assert_eq!(candidates[1]["mime"], "video/mp2t");

    let record_envelope = run_json(&["get", "type.mime.\"text/typescript\"", "--json"]);
    assert_eq!(record_envelope["value"]["mime"], "text/typescript");
    assert_eq!(record_envelope["value"]["language"], "TypeScript");

    let unquoted = run_json(&["get", "type.mime.image/png", "--json"]);
    assert_eq!(unquoted["value"]["mime"], "image/png");
}

#[test]
fn type_path_recognition_seam_covers_magic_disagreement_and_gaps() {
    let temp = tempdir();
    let png_path = temp.path().join("photo.png");
    fs::write(&png_path, [0xff, 0xd8, 0xff, 0xe0]).expect("write jpeg bytes");
    let recognized = run_json(&["type", png_path.to_str().expect("path"), "--json"]);
    assert_eq!(recognized["mime"], "image/jpeg");
    assert_eq!(recognized["by"], "magic");
    assert_eq!(recognized["magic"], "ffd8ff");
    let disagree = recognized["disagree"].as_array().expect("disagree");
    assert!(
        disagree
            .iter()
            .any(|d| d["by"] == "extension" && d["mime"] == "image/png")
    );

    let dockerfile = temp.path().join("Dockerfile");
    fs::write(&dockerfile, b"FROM scratch\n").expect("write Dockerfile");
    let docker = run_json(&["type", dockerfile.to_str().expect("path"), "--json"]);
    assert_eq!(docker["mime"], "text/x-dockerfile");
    assert_eq!(docker["by"], "filename");
    assert_eq!(docker["language"], "Dockerfile");

    let wal = temp.path().join("app.db-wal");
    fs::write(&wal, [0x37, 0x7f, 0x06, 0x82, 0x01]).expect("write wal");
    let wal_result = run_json(&["type", wal.to_str().expect("path"), "--json"]);
    assert_eq!(wal_result["mime"], "application/x-sqlite-wal");
    assert_eq!(wal_result["by"], "magic");
    assert_eq!(wal_result["magic"], "377f0682");

    let parquet = temp.path().join("data.parquet");
    fs::write(&parquet, b"PAR1xxxx").expect("write parquet");
    let parquet_result = run_json(&["type", parquet.to_str().expect("path"), "--json"]);
    assert_eq!(parquet_result["mime"], "application/vnd.apache.parquet");
    assert_eq!(parquet_result["by"], "magic");
    assert_eq!(parquet_result["magic"], "PAR1");

    let unknown = temp.path().join("blob.zzz");
    fs::write(&unknown, [0x00, 0x01, 0x02, 0xff]).expect("write unknown");
    let unknown_result = run_json(&["type", unknown.to_str().expect("path"), "--json"]);
    assert_eq!(unknown_result["mime"], "application/octet-stream");
    assert_eq!(unknown_result["by"], "unknown");
    assert_eq!(unknown_result["magic"], "000102ff");

    let get_path = format!("type.\"{}\"", png_path.display());
    let envelope = run_json(&["get", &get_path, "--json"]);
    assert_eq!(envelope["value"]["mime"], "image/jpeg");
    assert_eq!(envelope["value"]["by"], "magic");
}

#[test]
fn seed_cells_expose_version_built_refreshed_stable_across_processes() {
    let version_envelope = run_json(&["get", "seed@version", "--json"]);
    let version = version_envelope["value"]
        .as_str()
        .expect("version string")
        .to_string();
    assert_eq!(version.len(), 64);
    assert!(version.chars().all(|ch| ch.is_ascii_hexdigit()));
    assert_eq!(version_envelope["cell"], "seed@version");
    assert_eq!(version_envelope["facets"]["version"], version.as_str());

    let (ok, text_version, _) = codex(&["get", "seed@version"]);
    assert!(ok);
    assert_eq!(text_version.trim(), version);

    let second = run_json(&["get", "seed@version", "--json"]);
    assert_eq!(
        second["value"],
        version.as_str(),
        "version must be stable across processes"
    );

    let graph_cell = run_json(&["get", "seed.version", "--json"]);
    assert_eq!(graph_cell["value"], version.as_str());

    let built = run_json(&["get", "seed@built", "--json"]);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("repo root")
        .to_path_buf();
    let provenance: Value = serde_json::from_str(
        &fs::read_to_string(root.join("seed/provenance.json")).expect("provenance"),
    )
    .expect("provenance JSON");
    assert_eq!(built["value"], provenance["date"]);
    let (ok, text_built, _) = codex(&["get", "seed@built"]);
    assert!(ok);
    assert_eq!(
        text_built.trim(),
        provenance["date"].as_str().expect("date")
    );

    let refreshed = run_json(&["get", "seed@refreshed", "--json"]);
    assert!(refreshed["value"].is_null());
    assert_eq!(refreshed["type"], "Null");
    let (ok, text_refreshed, _) = codex(&["get", "seed@refreshed"]);
    assert!(ok);
    assert_eq!(text_refreshed.trim(), "null");
}
