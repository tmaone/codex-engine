//! Recognition tests (ORD-142/T147): magic beats an extension lie, UTI when magic is silent,
//! extension when both are silent, unknown octet-stream + observed magic, and the gap rules.

use std::fs;

use codex_ground::{FixtureProbe, Seed, recognize};

fn fixture_seed() -> Seed {
    let fixture = r#"{
      "built": "2026-12-30",
      "refreshed": null,
      "types": {
        "image/jpeg": {"mime": "image/jpeg", "sources": [{"source": "mime-db", "date": "2026-12-30"}]},
        "image/png": {"mime": "image/png", "sources": [{"source": "mime-db", "date": "2026-12-30"}]},
        "text/x-rust": {"mime": "text/x-rust", "language": "Rust", "sources": [{"source": "linguist", "date": "2026-12-30"}]},
        "text/x-dockerfile": {"mime": "text/x-dockerfile", "language": "Dockerfile", "sources": [{"source": "gap", "date": "2026-12-30"}]},
        "application/vnd.apache.parquet": {"mime": "application/vnd.apache.parquet", "sources": [{"source": "gap", "date": "2026-12-30"}]},
        "application/x-sqlite-wal": {"mime": "application/x-sqlite-wal", "sources": [{"source": "gap", "date": "2026-12-30"}]},
        "application/octet-stream": {"mime": "application/octet-stream"}
      },
      "extensions": {
        "png": [{"mime": "image/png", "confidence": 0.85, "sources": ["mime-db"]}],
        "rs": [{"mime": "text/x-rust", "language": "Rust", "confidence": 0.95, "sources": ["linguist"]}]
      },
      "filename_rules": [
        {"filename": "Dockerfile", "mime": "text/x-dockerfile", "language": "Dockerfile", "confidence": 0.95, "source": "gap"}
      ],
      "magic_rules": [
        {"id": "jpeg", "label": "JPEG", "magic": "ffd8ff", "encoding": "hex", "offset": 0, "mime": "image/jpeg", "source": "libmagic"},
        {"id": "png", "label": "PNG", "magic": "89504e470d0a1a0a", "encoding": "hex", "offset": 0, "mime": "image/png", "source": "libmagic"},
        {"id": "parquet-par1", "label": "Parquet", "magic": "PAR1", "encoding": "ascii", "offset": 0, "mime": "application/vnd.apache.parquet", "source": "gap"},
        {"id": "sqlite-wal-header", "label": "SQLite WAL", "magic": "377f0682", "encoding": "hex", "offset": 0, "mime": "application/x-sqlite-wal", "source": "gap"}
      ],
      "uti_mimes": {"public.png": "image/png", "public.plain-text": "text/plain"}
    }"#;
    Seed::from_json(fixture).expect("fixture seed")
}

#[test]
fn magic_beats_an_extension_lie_and_reports_disagreement() {
    let seed = fixture_seed();
    let temp = tempfile::tempdir().expect("tempdir");
    let path = temp.path().join("photo.png");
    fs::write(&path, [0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10]).expect("write jpeg bytes");
    let probe = FixtureProbe::new();
    let result = recognize(&seed, &path, &probe);
    assert_eq!(result.mime, "image/jpeg");
    assert_eq!(result.by, "magic");
    assert_eq!(result.magic.as_deref(), Some("ffd8ff"));
    assert!(result.confidence > 0.95);
    assert_eq!(result.disagree.len(), 1);
    assert_eq!(result.disagree[0].by, "extension");
    assert_eq!(result.disagree[0].mime, "image/png");
}

#[test]
fn uti_is_used_when_magic_is_silent() {
    let seed = fixture_seed();
    let temp = tempfile::tempdir().expect("tempdir");
    let path = temp.path().join("blob.zzz");
    fs::write(&path, b"not an image").expect("write file");
    let probe = FixtureProbe::new().with_uti("public.png");
    let result = recognize(&seed, &path, &probe);
    assert_eq!(result.mime, "image/png");
    assert_eq!(result.by, "uti");
    assert_eq!(result.uti.as_deref(), Some("public.png"));
    assert!(result.disagree.is_empty());
}

#[test]
fn extension_is_used_when_magic_and_uti_are_silent() {
    let seed = fixture_seed();
    let temp = tempfile::tempdir().expect("tempdir");
    let path = temp.path().join("main.rs");
    fs::write(&path, b"fn main() {}").expect("write rs");
    let probe = FixtureProbe::new();
    let result = recognize(&seed, &path, &probe);
    assert_eq!(result.mime, "text/x-rust");
    assert_eq!(result.by, "extension");
    assert_eq!(result.language.as_deref(), Some("Rust"));
    assert_eq!(result.confidence, 0.95);
}

#[test]
fn unknown_stays_octet_stream_with_observed_magic() {
    let seed = fixture_seed();
    let temp = tempfile::tempdir().expect("tempdir");
    let path = temp.path().join("blob.zzz");
    fs::write(&path, [0xde, 0xad, 0xbe, 0xef]).expect("write blob");
    let probe = FixtureProbe::new();
    let result = recognize(&seed, &path, &probe);
    assert_eq!(result.mime, "application/octet-stream");
    assert_eq!(result.by, "unknown");
    assert_eq!(result.magic.as_deref(), Some("deadbeef"));
    assert_eq!(result.confidence, 0.0);
}

#[test]
fn dockerfile_filename_rule_and_gap_magics_are_recognised() {
    let seed = fixture_seed();
    let temp = tempfile::tempdir().expect("tempdir");
    let probe = FixtureProbe::new();

    let dockerfile = temp.path().join("Dockerfile");
    fs::write(&dockerfile, b"FROM scratch\n").expect("write Dockerfile");
    let docker = recognize(&seed, &dockerfile, &probe);
    assert_eq!(docker.mime, "text/x-dockerfile");
    assert_eq!(docker.by, "filename");
    assert_eq!(docker.language.as_deref(), Some("Dockerfile"));

    let wal = temp.path().join("app.db-wal");
    fs::write(&wal, [0x37, 0x7f, 0x06, 0x82, 0x00]).expect("write wal");
    let wal_result = recognize(&seed, &wal, &probe);
    assert_eq!(wal_result.mime, "application/x-sqlite-wal");
    assert_eq!(wal_result.by, "magic");
    assert_eq!(wal_result.magic.as_deref(), Some("377f0682"));

    let parquet = temp.path().join("data.parquet");
    fs::write(&parquet, b"PAR1rest").expect("write parquet");
    let parquet_result = recognize(&seed, &parquet, &probe);
    assert_eq!(parquet_result.mime, "application/vnd.apache.parquet");
    assert_eq!(parquet_result.by, "magic");
    assert_eq!(parquet_result.magic.as_deref(), Some("PAR1"));
}

#[test]
fn generic_magic_and_os_answers_yield_to_a_filename_rule() {
    let seed = fixture_seed();
    let temp = tempfile::tempdir().expect("tempdir");
    let dockerfile = temp.path().join("Dockerfile");
    fs::write(&dockerfile, b"FROM scratch\n").expect("write Dockerfile");

    // Linux shape: xdg-mime/gio answers text/plain for the extensionless file; file(1)
    // may also answer text/plain. The filename rule must still win.
    let linux_probe = FixtureProbe::new()
        .with_magic("text/plain")
        .with_os_mime("text/plain");
    let result = recognize(&seed, &dockerfile, &linux_probe);
    assert_eq!(result.mime, "text/x-dockerfile");
    assert_eq!(result.by, "filename");
    assert_eq!(result.language.as_deref(), Some("Dockerfile"));
    assert!(result.disagree.is_empty());

    // macOS UTI shape: a generic UTI mapping to text/plain falls through too.
    let uti_probe = FixtureProbe::new().with_uti("public.plain-text");
    let result = recognize(&seed, &dockerfile, &uti_probe);
    assert_eq!(result.mime, "text/x-dockerfile");
    assert_eq!(result.by, "filename");

    // Real content magic still beats the filename rule.
    let png_bytes = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    fs::write(&dockerfile, png_bytes).expect("write png bytes");
    let result = recognize(&seed, &dockerfile, &FixtureProbe::new());
    assert_eq!(result.mime, "image/png");
    assert_eq!(result.by, "magic");
}

#[test]
fn generic_text_magic_still_answers_without_a_filename_rule() {
    let seed = fixture_seed();
    let temp = tempfile::tempdir().expect("tempdir");
    let path = temp.path().join("blob.zzz");
    fs::write(&path, b"plain words\n").expect("write file");
    let probe = FixtureProbe::new().with_magic("text/plain");
    let result = recognize(&seed, &path, &probe);
    assert_eq!(result.mime, "text/plain");
    assert_eq!(result.by, "magic");
}

#[test]
fn probe_magic_answers_when_the_seed_has_no_magic_rule() {
    let seed = fixture_seed();
    let temp = tempfile::tempdir().expect("tempdir");
    let path = temp.path().join("blob.zzz");
    fs::write(&path, b"custom bytes").expect("write blob");
    let probe = FixtureProbe::new().with_magic("application/x-custom");
    let result = recognize(&seed, &path, &probe);
    assert_eq!(result.mime, "application/x-custom");
    assert_eq!(result.by, "magic");
    assert!(
        result
            .magic
            .as_deref()
            .unwrap_or("")
            .contains("application/x-custom")
    );
}
