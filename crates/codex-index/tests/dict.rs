//! PathDictionary: sorted invariant, incremental insert/remove, prefix ranges, atomic 0600 write,
//! strict sorted read (E_VALIDATION).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_index::{PathDictionary, UNSORTED_ERROR_CODE};
use codex_proto::ErrorCode;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "codex-index-{name}-{}-{nanos}-{count}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn from_paths_sorts_and_dedupes() {
    let dict = PathDictionary::from_paths(["beta", "alpha", "beta", "gamma", "alpha"]);
    assert_eq!(dict.len(), 3);
    assert!(!dict.is_empty());
    assert_eq!(dict.as_slice(), ["alpha", "beta", "gamma"]);
    assert_eq!(dict.prefix(""), ["alpha", "beta", "gamma"]);
    assert_eq!(dict.prefix("beta"), ["beta"]);
    assert_eq!(dict.prefix("beta."), Vec::<String>::new());
    assert!(dict.contains("beta"));
    assert!(!dict.contains("delta"));
    assert!(PathDictionary::from_paths(Vec::<String>::new()).is_empty());
}

#[test]
fn incremental_insert_and_remove_equal_from_paths() {
    let mut dict = PathDictionary::from_paths(["b", "d"]);
    assert!(dict.insert("a"));
    assert!(dict.insert("c"));
    assert!(!dict.insert("a"), "duplicate insert must not add");
    assert!(!dict.insert("c"), "duplicate insert must not add");
    assert!(dict.remove("b"));
    assert!(!dict.remove("zzz"));
    assert!(!dict.remove("b"), "second remove must be false");
    let final_paths = ["d", "a", "c", "a"];
    let rebuilt = PathDictionary::from_paths(final_paths);
    assert_eq!(dict, rebuilt);
    assert_eq!(dict.as_slice(), ["a", "c", "d"]);
}

#[test]
fn prefix_ranges_are_binary_search_slices() {
    let dict = PathDictionary::from_paths([
        "shell.fish.config.confd",
        "shell.fish.config.paths",
        "shell.fish.configuration",
        "shell.fish.functions.greet",
        "shell.fish.update.completions",
        "systemd.services.worker_processes",
        "worker_processes",
    ]);
    let shell_config = dict.prefix("shell.fish.config");
    assert_eq!(
        shell_config,
        [
            "shell.fish.config.confd",
            "shell.fish.config.paths",
            "shell.fish.configuration",
        ]
    );
    assert_eq!(
        dict.prefix("shell.fish.config."),
        ["shell.fish.config.confd", "shell.fish.config.paths",]
    );
    assert_eq!(
        dict.prefix("shell.fish.functions"),
        ["shell.fish.functions.greet"]
    );
    assert_eq!(dict.prefix("worker"), ["worker_processes"]);
    assert_eq!(dict.prefix("zzz"), Vec::<String>::new());
    assert_eq!(dict.prefix(""), dict.as_slice());
}

#[test]
fn unicode_paths_sort_and_prefix_correctly() {
    let dict = PathDictionary::from_paths([
        "fs./etc/日本語",
        "fs./home/café",
        "shell.fish.config.\"日本語\"",
        "shell.fish.config.'café'",
    ]);
    assert!(dict.contains("fs./etc/日本語"));
    assert_eq!(dict.prefix("fs./"), ["fs./etc/日本語", "fs./home/café"]);
    assert_eq!(dict.prefix("shell.fish.config.").len(), 2);
    assert_eq!(dict.as_slice(), {
        let mut expected = vec![
            "fs./etc/日本語".to_string(),
            "fs./home/café".to_string(),
            "shell.fish.config.'café'".to_string(),
            "shell.fish.config.\"日本語\"".to_string(),
        ];
        expected.sort();
        expected
    });
}

#[test]
fn write_and_read_round_trip_with_trailing_newline_and_0600() {
    let dir = temp_dir("dict-roundtrip");
    let path = dir.join("paths.dict");
    let dict = PathDictionary::from_paths([
        "worker_processes",
        "shell.fish.config.paths",
        "fs./etc/日本語",
        "shell.fish.config.confd",
    ]);
    dict.write(&path).expect("write");
    let bytes = fs::read_to_string(&path).expect("read raw");
    assert!(bytes.ends_with('\n'), "must end with a trailing newline");
    let expected =
        "fs./etc/日本語\nshell.fish.config.confd\nshell.fish.config.paths\nworker_processes\n";
    assert_eq!(bytes, expected);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).expect("metadata").permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "dictionary file must be 0600");
    }
    let read_back = PathDictionary::read(&path).expect("read");
    assert_eq!(read_back, dict);
    // No temp file left behind.
    let leftovers: Vec<_> = fs::read_dir(&dir)
        .expect("read dir")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != "paths.dict")
        .collect();
    assert!(leftovers.is_empty(), "temp files left: {leftovers:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn empty_dictionary_writes_an_empty_file_and_reads_back_empty() {
    let dir = temp_dir("dict-empty");
    let path = dir.join("paths.dict");
    let dict = PathDictionary::default();
    dict.write(&path).expect("write");
    assert_eq!(fs::read_to_string(&path).expect("raw"), "");
    let read_back = PathDictionary::read(&path).expect("read");
    assert!(read_back.is_empty());
    assert_eq!(read_back, dict);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn write_replaces_an_existing_dictionary_atomically() {
    let dir = temp_dir("dict-replace");
    let path = dir.join("paths.dict");
    PathDictionary::from_paths(["zeta", "alpha"])
        .write(&path)
        .expect("first write");
    let replacement = PathDictionary::from_paths(["beta", "alpha", "gamma"]);
    replacement.write(&path).expect("second write");
    assert_eq!(PathDictionary::read(&path).expect("read"), replacement);
    assert_eq!(
        fs::read_to_string(&path).expect("raw"),
        "alpha\nbeta\ngamma\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_refuses_unsorted_or_duplicate_files_with_e_validation() {
    let dir = temp_dir("dict-unsorted");
    let path = dir.join("paths.dict");
    for (label, content) in [
        ("unsorted", "beta\nalpha\n"),
        ("duplicate", "alpha\nalpha\n"),
        ("blank", "alpha\n\nbeta\n"),
    ] {
        fs::write(&path, content).expect("write fixture");
        let err = PathDictionary::read(&path).expect_err(label);
        assert_eq!(err.code(), UNSORTED_ERROR_CODE, "{label}");
        assert_eq!(err.code(), ErrorCode::Validation, "{label}");
        assert!(
            err.to_string().contains("not strictly sorted") || label == "blank",
            "{label}: {err}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_missing_file_is_not_found() {
    let dir = temp_dir("dict-missing");
    let path = dir.join("nope.dict");
    let err = PathDictionary::read(&path).expect_err("missing");
    assert_eq!(err.code(), ErrorCode::NotFound);
    assert!(!Path::new(&path).exists());
    let _ = fs::remove_dir_all(&dir);
}
