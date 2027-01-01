//! The conformance suite (2-R100 §13.1; ORD-191 / T195): one set of checks run against every
//! adapter on a fixture volume — the same file operations, the same error taxonomy, the same
//! `E_UNSUPPORTED` for a capability the transport declares absent.
//!
//! [`run`] drives any [`Volume`] (the in-memory transport, the RPC client, a share source, the
//! home source) and returns the list of checks that passed; [`expect_refusals`] is the gate
//! refusal leg (a write without the grant is [`VfsError::PermissionDenied`]). The FUSE-T adapter
//! is driven through the mounted filesystem by the codex-cli conformance test, which wraps the
//! mountpoint in a [`Volume`] and calls the same [`run`].

use crate::caps::Capabilities;
use crate::{Attr, Kind, VfsError, Volume};

/// The conformance report of one target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The target's name (adapter + transport).
    pub target: String,
    /// The capabilities the target declared.
    pub caps: Capabilities,
    /// The checks that passed, in order.
    pub checks: Vec<String>,
}

/// A unique fixture directory name per run.
fn fixture_root() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("conf-{}-{nanos}", std::process::id())
}

fn fail(target: &str, check: &str, detail: impl std::fmt::Display) -> String {
    format!("{target}: {check}: {detail}")
}

fn expect_not_found(
    target: &str,
    check: &str,
    result: Result<Attr, VfsError>,
) -> Result<(), String> {
    match result {
        Err(VfsError::NotFound) => Ok(()),
        other => Err(fail(
            target,
            check,
            format!("expected NotFound, got {other:?}"),
        )),
    }
}

fn expect_unsupported<T: std::fmt::Debug>(
    target: &str,
    check: &str,
    result: Result<T, VfsError>,
    style: UnsupportedStyle,
) -> Result<(), String> {
    match result {
        Err(VfsError::Unsupported(_)) => Ok(()),
        Err(VfsError::PermissionDenied(_)) if style == UnsupportedStyle::Refused => Ok(()),
        other => Err(fail(
            target,
            check,
            format!("expected E_UNSUPPORTED, got {other:?}"),
        )),
    }
}

/// How a target reports an operation its transport cannot carry: the typed `E_UNSUPPORTED`, or a
/// refusal where a POSIX/FUSE front-end flattens the errno (FUSE-T's NFS backend answers `EACCES`
/// for a `-ENOTSUP` from the adapter — the refusal holds, the typed errno does not survive that
/// boundary; the typed form is asserted on the RPC/Volume boundary).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsupportedStyle {
    /// `E_UNSUPPORTED` (`VfsError::Unsupported`).
    Typed,
    /// `E_UNSUPPORTED` or `EACCES` (`VfsError::PermissionDenied`).
    Refused,
}

/// Run the whole suite against one volume. The fixture lives under a fresh directory and is
/// removed again; the volume's own content is untouched.
pub fn run(target: &str, volume: &dyn Volume, caps: &Capabilities) -> Result<Report, String> {
    run_with_style(target, volume, caps, "", UnsupportedStyle::Typed)
}

/// Run the whole suite with the fixture under `base` (a directory that already exists — the
/// `home` source only shows its declared home paths, so it runs with `base` inside one).
pub fn run_in(
    target: &str,
    volume: &dyn Volume,
    caps: &Capabilities,
    base: &str,
) -> Result<Report, String> {
    run_with_style(target, volume, caps, base, UnsupportedStyle::Typed)
}

/// Run the whole suite with an explicit unsupported-op style (the FUSE-T POSIX side).
pub fn run_with_style(
    target: &str,
    volume: &dyn Volume,
    caps: &Capabilities,
    base: &str,
    style: UnsupportedStyle,
) -> Result<Report, String> {
    let mut checks: Vec<String> = Vec::new();
    let fixture = fixture_root();
    let base = base.trim_matches('/');
    let root = if base.is_empty() {
        format!("/{fixture}")
    } else {
        format!("/{base}/{fixture}")
    };
    let root_name = if base.is_empty() {
        fixture.clone()
    } else {
        format!("{base}/{fixture}")
    };
    let dir = format!("{root}/d1");
    let file = format!("{dir}/a.txt");
    let renamed = format!("{dir}/b.txt");
    let nested = format!("{dir}/sub");

    // cleanup runs whatever the outcome
    let result = (|| -> Result<(), String> {
        // 1. the root is a directory; mkdir; then the root listing shows the fixture
        match volume.getattr("/") {
            Ok(attr) if attr.kind == Kind::Dir => {}
            other => return Err(fail(target, "root_is_a_dir", format!("{other:?}"))),
        }
        checks.push("root_is_a_dir".to_string());
        volume
            .mkdir(&root, 0o755)
            .map_err(|error| fail(target, "mkdir_fixture", error))?;
        volume
            .mkdir(&dir, 0o755)
            .map_err(|error| fail(target, "mkdir", error))?;
        let root_listing = volume
            .readdir("/")
            .map_err(|error| fail(target, "root_readdir", error))?;
        let first_component = root_name.split('/').next().unwrap_or("");
        if !root_listing
            .iter()
            .any(|entry| entry.name == first_component)
        {
            return Err(fail(
                target,
                "root_readdir",
                "the fixture directory is not listed",
            ));
        }
        checks.push("root_readdir".to_string());

        // 2. getattr of the fixture directory
        match volume.getattr(&dir) {
            Ok(attr) if attr.kind == Kind::Dir => {}
            other => return Err(fail(target, "dir_getattr", format!("{other:?}"))),
        }
        checks.push("mkdir_and_dir_getattr".to_string());

        // 3. create + write at two offsets + flush + read back + lookup + size. The tail carries
        //    the fixture's unique marker: two shares on one node hold the same plaintext block by
        //    its content hash, and a confidential share's block is ciphertext, so identical content
        //    across two shares of different keys would collide in the node's blob store
        //    (recorded in D0338; the marker keeps each run's content its own)
        volume
            .create(&file, 0o644)
            .map_err(|error| fail(target, "create", error))?;
        let tail = format!("world {fixture}");
        let expected = format!("hello {tail}");
        let first = volume
            .write(&file, 0, b"hello ")
            .map_err(|error| fail(target, "write", error))?;
        let second = volume
            .write(&file, 6, tail.as_bytes())
            .map_err(|error| fail(target, "write", error))?;
        if first != 6 || second as usize != tail.len() {
            return Err(fail(target, "write_counts", format!("{first}/{second}")));
        }
        volume
            .flush(&file)
            .map_err(|error| fail(target, "flush", error))?;
        let content = volume
            .read(&file, 0, 4096)
            .map_err(|error| fail(target, "read", error))?;
        if content != expected.as_bytes() {
            return Err(fail(
                target,
                "read_back",
                format!("{:?}", String::from_utf8_lossy(&content)),
            ));
        }
        let attr = volume
            .getattr(&file)
            .map_err(|error| fail(target, "file_getattr", error))?;
        if attr.kind != Kind::File || attr.size != expected.len() as u64 {
            return Err(fail(target, "file_getattr", format!("{attr:?}")));
        }
        let looked_up = volume
            .lookup(&dir, "a.txt")
            .map_err(|error| fail(target, "lookup", error))?;
        if looked_up.size != expected.len() as u64 || looked_up.kind != Kind::File {
            return Err(fail(target, "lookup", format!("{looked_up:?}")));
        }
        checks.push("create_write_flush_read_lookup".to_string());

        // 4. offset reads and the end of file
        let slice = volume
            .read(&file, 6, 5)
            .map_err(|error| fail(target, "read_slice", error))?;
        if slice != b"world" {
            return Err(fail(target, "read_slice", format!("{slice:?}")));
        }
        let past = volume
            .read(&file, 100, 5)
            .map_err(|error| fail(target, "read_past_end", error))?;
        if !past.is_empty() {
            return Err(fail(target, "read_past_end", format!("{past:?}")));
        }
        checks.push("read_slice_and_eof".to_string());

        // 5. readdir lists the file, the fixture dir lists the file
        let listing = volume
            .readdir(&dir)
            .map_err(|error| fail(target, "readdir", error))?;
        if !listing
            .iter()
            .any(|entry| entry.name == "a.txt" && entry.kind == Kind::File)
        {
            return Err(fail(target, "readdir", format!("{listing:?}")));
        }
        checks.push("readdir".to_string());

        // 6. truncate down and up (zero-filled) — both keep the fixture marker so the content
        //    stays unique across shares on one node (D0338)
        let keep = expected.len() - 1;
        volume
            .truncate(&file, keep as u64)
            .map_err(|error| fail(target, "truncate_down", error))?;
        let shortened = volume
            .read(&file, 0, 4096)
            .map_err(|error| fail(target, "truncate_read", error))?;
        if shortened != expected.as_bytes()[..keep] {
            return Err(fail(
                target,
                "truncate_down",
                format!("{:?}", String::from_utf8_lossy(&shortened)),
            ));
        }
        let grown_len = expected.len() + 3;
        let mut grown_expected = expected.as_bytes()[..keep].to_vec();
        grown_expected.resize(grown_len, 0);
        volume
            .truncate(&file, grown_len as u64)
            .map_err(|error| fail(target, "truncate_up", error))?;
        let grown = volume
            .read(&file, 0, 4096)
            .map_err(|error| fail(target, "truncate_read", error))?;
        if grown != grown_expected {
            return Err(fail(
                target,
                "truncate_up",
                format!("{:?}", String::from_utf8_lossy(&grown)),
            ));
        }
        checks.push("truncate_down_and_up".to_string());

        if caps.statfs {
            // 7. statfs sees the fixture
            let stats = volume
                .statfs()
                .map_err(|error| fail(target, "statfs", error))?;
            if stats.files == 0 || stats.used_bytes < 8 || stats.block_size == 0 {
                return Err(fail(target, "statfs", format!("{stats:?}")));
            }
            checks.push("statfs".to_string());
        } else {
            // the transport synthesizes statfs itself: it must still answer
            let stats = volume
                .statfs()
                .map_err(|error| fail(target, "statfs", error))?;
            if stats.block_size == 0 {
                return Err(fail(target, "statfs", format!("{stats:?}")));
            }
            checks.push("statfs_synthesized".to_string());
        }

        // 8. rename (file) and unlink
        volume
            .rename(&file, &renamed)
            .map_err(|error| fail(target, "rename", error))?;
        expect_not_found(target, "rename_leaves_source", volume.getattr(&file))?;
        match volume.read(&renamed, 0, 4096) {
            Ok(bytes) if bytes == grown_expected => {}
            Ok(bytes) => {
                return Err(fail(
                    target,
                    "rename_read",
                    format!("content after rename {:?}", bytes),
                ));
            }
            Err(error) => {
                let listing = volume
                    .readdir(&dir)
                    .map(|entries| {
                        entries
                            .into_iter()
                            .map(|entry| format!("{}:{:?}", entry.name, entry.kind))
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .unwrap_or_else(|error| format!("readdir failed: {error}"));
                let attr = format!("{:?}", volume.getattr(&renamed));
                return Err(fail(
                    target,
                    "rename_read",
                    format!("{error}; dir now [{listing}]; getattr({renamed}) = {attr}"),
                ));
            }
        }
        volume
            .unlink(&renamed)
            .map_err(|error| fail(target, "unlink", error))?;
        match volume.unlink(&renamed) {
            Err(VfsError::NotFound) => {}
            other => return Err(fail(target, "unlink_twice", format!("{other:?}"))),
        }
        checks.push("rename_and_unlink".to_string());

        // 9. an empty directory is removed; a non-empty one is refused
        volume
            .mkdir(&nested, 0o755)
            .map_err(|error| fail(target, "mkdir_nested", error))?;
        volume
            .create(&format!("{nested}/x"), 0o644)
            .map_err(|error| fail(target, "create_nested", error))?;
        match volume.rmdir(&nested) {
            Err(VfsError::NotEmpty) => {}
            other => return Err(fail(target, "rmdir_non_empty", format!("{other:?}"))),
        }
        volume
            .unlink(&format!("{nested}/x"))
            .map_err(|error| fail(target, "unlink_nested", error))?;
        volume
            .rmdir(&nested)
            .map_err(|error| fail(target, "rmdir_empty", error))?;
        checks.push("rmdir_empty_and_not_empty".to_string());

        // 10. the error taxonomy
        expect_not_found(
            target,
            "missing_path",
            volume.getattr(&format!("{dir}/missing")),
        )?;
        match volume.read(&dir, 0, 16) {
            Err(VfsError::IsDir) => {}
            other => return Err(fail(target, "read_a_directory", format!("{other:?}"))),
        }
        match volume.readdir(&dir) {
            Ok(_) => {}
            Err(error) => return Err(fail(target, "readdir_after_cleanup", error)),
        }
        match volume.getattr(&format!("{dir}/../escape")) {
            Err(VfsError::Invalid(_)) => {}
            other => return Err(fail(target, "path_escape", format!("{other:?}"))),
        }
        checks.push("error_taxonomy".to_string());

        // 11. capabilities: xattr is carried or E_UNSUPPORTED, never a silent difference
        if caps.xattr {
            volume
                .setxattr(&dir, "user.codex", b"v")
                .map_err(|error| fail(target, "setxattr", error))?;
            let value = volume
                .getxattr(&dir, "user.codex")
                .map_err(|error| fail(target, "getxattr", error))?;
            if value.as_deref() != Some(b"v".as_slice()) {
                return Err(fail(target, "getxattr", format!("{value:?}")));
            }
            let names = volume
                .listxattr(&dir)
                .map_err(|error| fail(target, "listxattr", error))?;
            if !names.iter().any(|name| name == "user.codex") {
                return Err(fail(target, "listxattr", format!("{names:?}")));
            }
            checks.push("xattr_round_trip".to_string());
        } else {
            expect_unsupported(
                target,
                "getxattr_unsupported",
                volume.getxattr(&dir, "user.codex"),
                style,
            )?;
            expect_unsupported(
                target,
                "setxattr_unsupported",
                volume.setxattr(&dir, "user.codex", b"v"),
                style,
            )?;
            expect_unsupported(
                target,
                "listxattr_unsupported",
                volume.listxattr(&dir),
                style,
            )?;
            checks.push("xattr_unsupported".to_string());
        }

        // 12. a directory rename is carried or E_UNSUPPORTED
        if caps.rename_dirs {
            volume
                .rename(&dir, &format!("{root}/d2"))
                .map_err(|error| fail(target, "rename_dir", error))?;
            volume
                .rmdir(&format!("{root}/d2"))
                .map_err(|error| fail(target, "rmdir_renamed", error))?;
            checks.push("rename_dir_carried".to_string());
        } else {
            expect_unsupported(
                target,
                "rename_dir_unsupported",
                volume.rename(&dir, &format!("{root}/d2")),
                style,
            )?;
            checks.push("rename_dir_unsupported".to_string());
        }
        Ok(())
    })();

    // best-effort cleanup of whatever is left
    let _ = volume.unlink(&file);
    let _ = volume.unlink(&renamed);
    let _ = volume.unlink(&format!("{nested}/x"));
    let _ = volume.rmdir(&nested);
    let _ = volume.rmdir(&dir);
    let _ = volume.rmdir(&root);
    let _ = volume.rmdir(&format!("{root}/d2"));

    result?;
    Ok(Report {
        target: target.to_string(),
        caps: *caps,
        checks,
    })
}

/// The read-only sources' leg (ORD-192 / T196): the same six invariants for a volume that
/// cannot be written — the root is a directory, a named file reads back its bytes (offset, EOF,
/// lookup, size), its directory lists it, the error taxonomy holds (missing, not-a-directory,
/// read-a-directory, path escape), every mutation is `EROFS`, and a capability declared absent
/// is `E_UNSUPPORTED`. `sample` is a file every run can read (`/version`, `/PATH@value`, …).
pub fn run_read_only(
    target: &str,
    volume: &dyn Volume,
    caps: &Capabilities,
    sample: &str,
    expected: &[u8],
) -> Result<Report, String> {
    let mut checks: Vec<String> = Vec::new();
    match volume.getattr("/") {
        Ok(attr) if attr.kind == Kind::Dir => {}
        other => return Err(fail(target, "root_is_a_dir", format!("{other:?}"))),
    }
    checks.push("root_is_a_dir".to_string());

    let trimmed = sample.trim_matches('/');
    let (parent, name) = match trimmed.rsplit_once('/') {
        Some((parent, name)) => (format!("/{parent}"), name.to_string()),
        None => ("/".to_string(), trimmed.to_string()),
    };
    let path = format!("/{trimmed}");
    let attr = volume
        .getattr(&path)
        .map_err(|error| fail(target, "sample_getattr", error))?;
    if attr.kind != Kind::File || attr.size != expected.len() as u64 {
        return Err(fail(target, "sample_getattr", format!("{attr:?}")));
    }
    let bytes = volume
        .read(&path, 0, expected.len().saturating_add(16) as u32)
        .map_err(|error| fail(target, "sample_read", error))?;
    if bytes != expected {
        return Err(fail(
            target,
            "sample_read",
            format!("{:?}", String::from_utf8_lossy(&bytes)),
        ));
    }
    if expected.len() > 4 {
        let slice = volume
            .read(&path, 1, 3)
            .map_err(|error| fail(target, "sample_slice", error))?;
        if slice != expected[1..4] {
            return Err(fail(target, "sample_slice", format!("{slice:?}")));
        }
    }
    let past = volume
        .read(&path, expected.len() as u64 + 100, 8)
        .map_err(|error| fail(target, "sample_eof", error))?;
    if !past.is_empty() {
        return Err(fail(target, "sample_eof", format!("{past:?}")));
    }
    let listed = volume
        .readdir(&parent)
        .map_err(|error| fail(target, "sample_listed", error))?;
    if !listed
        .iter()
        .any(|entry| entry.name == name && entry.kind == Kind::File)
    {
        return Err(fail(target, "sample_listed", format!("{listed:?}")));
    }
    let looked_up = volume
        .lookup(&parent, &name)
        .map_err(|error| fail(target, "sample_lookup", error))?;
    if looked_up.size != expected.len() as u64 {
        return Err(fail(target, "sample_lookup", format!("{looked_up:?}")));
    }
    checks.push("sample_reads_back".to_string());

    expect_not_found(
        target,
        "missing_path",
        volume.getattr("/codex-no-such-path"),
    )?;
    match volume.readdir(&path) {
        Err(VfsError::NotDir) => {}
        other => return Err(fail(target, "readdir_of_a_file", format!("{other:?}"))),
    }
    match volume.read(&parent, 0, 8) {
        Err(VfsError::IsDir) => {}
        other => return Err(fail(target, "read_a_directory", format!("{other:?}"))),
    }
    match volume.getattr("/a/../escape") {
        Err(VfsError::Invalid(_)) => {}
        other => return Err(fail(target, "path_escape", format!("{other:?}"))),
    }
    checks.push("error_taxonomy".to_string());

    // every mutation is EROFS
    let fresh = format!("/{parent}/codex-ro-{}.txt", fixture_root());
    let mutations: Vec<(&str, Result<(), VfsError>)> = vec![
        ("create", volume.create(&fresh, 0o644)),
        (
            "mkdir",
            volume.mkdir(&format!("/{parent}/codex-ro-dir"), 0o755),
        ),
        ("rmdir", volume.rmdir(&format!("/{parent}"))),
        ("unlink", volume.unlink(&path)),
        ("truncate", volume.truncate(&path, 0)),
        ("rename", volume.rename(&path, &fresh)),
    ];
    for (label, outcome) in mutations {
        match outcome {
            Err(VfsError::ReadOnly) => {}
            other => {
                return Err(fail(
                    target,
                    "mutation_read_only",
                    format!("{label}: {other:?}"),
                ));
            }
        }
    }
    match volume.write(&path, 0, b"x") {
        Err(VfsError::ReadOnly) => {}
        other => return Err(fail(target, "write_read_only", format!("{other:?}"))),
    }
    match volume.flush(&path) {
        Err(VfsError::ReadOnly) => {}
        other => return Err(fail(target, "flush_read_only", format!("{other:?}"))),
    }
    checks.push("mutations_are_erofs".to_string());

    if caps.xattr {
        return Err(fail(
            target,
            "xattr_declared",
            "a read-only source declares no xattr",
        ));
    }
    expect_unsupported(
        target,
        "getxattr_unsupported",
        volume.getxattr(&path, "user.codex"),
        UnsupportedStyle::Typed,
    )?;
    expect_unsupported(
        target,
        "setxattr_unsupported",
        volume.setxattr(&path, "user.codex", b"v"),
        UnsupportedStyle::Typed,
    )?;
    expect_unsupported(
        target,
        "listxattr_unsupported",
        volume.listxattr(&path),
        UnsupportedStyle::Typed,
    )?;
    checks.push("xattr_unsupported".to_string());

    let stats = volume
        .statfs()
        .map_err(|error| fail(target, "statfs", error))?;
    if stats.block_size == 0 || (caps.statfs && stats.files == 0) {
        return Err(fail(target, "statfs", format!("{stats:?}")));
    }
    checks.push(if caps.statfs {
        "statfs".to_string()
    } else {
        "statfs_synthesized".to_string()
    });

    Ok(Report {
        target: target.to_string(),
        caps: *caps,
        checks,
    })
}

/// The gate refusal leg: with the write grant gone, `create` and `write` answer `E_GRANT_DENIED`
/// and a read still works.
pub fn expect_refusals(target: &str, volume: &dyn Volume, existing: &str) -> Result<(), String> {
    let parent = existing.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
    let fresh = format!("{parent}/codex-denied-{}.txt", fixture_root());
    match volume.create(&fresh, 0o644) {
        Err(VfsError::PermissionDenied(_)) => {}
        Ok(()) => match volume.flush(&fresh) {
            Err(VfsError::PermissionDenied(_)) => {}
            other => return Err(fail(target, "create_flush_refused", format!("{other:?}"))),
        },
        Err(other) => return Err(fail(target, "create_refused", format!("{other:?}"))),
    }
    match volume.write(existing, 0, b"x") {
        Err(VfsError::PermissionDenied(_)) => {}
        Ok(_) => match volume.flush(existing) {
            Err(VfsError::PermissionDenied(_)) => {}
            other => return Err(fail(target, "flush_refused", format!("{other:?}"))),
        },
        Err(other) => return Err(fail(target, "write_refused", format!("{other:?}"))),
    }
    let _ = volume
        .read(existing, 0, 1)
        .map_err(|error| fail(target, "read_still_works", error))?;
    match volume.getattr(&fresh) {
        Err(VfsError::NotFound) => {}
        other => return Err(fail(target, "refusal_leaves_nothing", format!("{other:?}"))),
    }
    Ok(())
}
