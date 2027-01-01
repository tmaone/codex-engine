//! The conformance suite against the transports that need no host driver: the in-memory volume
//! directly, and the same volume behind the RPC client over a Unix socket (the transport the FUSE
//! adapter uses). The FUSE-T adapter and the share/home sources are driven from
//! `crates/codex-cli/tests/mount_conformance.rs`.

use std::os::unix::net::UnixListener;
use std::thread;

use codex_vfs::caps::Capabilities;
use codex_vfs::conformance;
use codex_vfs::mem::MemVolume;
use codex_vfs::remote::RemoteVolume;
use codex_vfs::rpc::{self, info_json};
use codex_vfs::{VfsError, Volume};

#[test]
fn the_in_memory_transport_passes_the_conformance_suite() {
    let volume = MemVolume::new();
    let caps = volume.capabilities();
    let report = conformance::run("memory", &volume, &caps).expect("conformance");
    assert_eq!(report.caps, Capabilities::memory());
    for check in [
        "root_is_a_dir",
        "create_write_flush_read_lookup",
        "truncate_down_and_up",
        "rename_and_unlink",
        "rmdir_empty_and_not_empty",
        "error_taxonomy",
        "xattr_unsupported",
        "rename_dir_carried",
    ] {
        assert!(
            report.checks.iter().any(|name| name == check),
            "missing {check}: {:?}",
            report.checks
        );
    }
    assert_eq!(
        volume.paths(),
        Vec::<String>::new(),
        "the fixture is cleaned up"
    );
}

#[test]
fn the_refusal_leg_holds_on_the_in_memory_transport() {
    let volume = MemVolume::new();
    volume.seed("/keep.txt", b"kept").expect("seed");
    volume.refuse_writes(Some("share.write denied: no grant"));
    conformance::expect_refusals("memory", &volume, "/keep.txt").expect("refusals");
}

#[test]
fn the_rpc_transport_passes_the_conformance_suite_over_a_unix_socket() {
    let dir = tempfile::tempdir().expect("tempdir");
    let socket = dir.path().join("v1.sock");
    let listener = UnixListener::bind(&socket).expect("bind");
    let volume = std::sync::Arc::new(MemVolume::named("fixture"));
    let info = info_json(volume.name(), volume.kind(), false, &volume.capabilities());
    let server = {
        let volume = std::sync::Arc::clone(&volume);
        thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                let _ = rpc::serve_connection(stream, volume.as_ref(), &info);
            }
        })
    };
    let remote = RemoteVolume::connect(&socket).expect("connect");
    assert_eq!(remote.info().name, "fixture");
    assert_eq!(remote.info().kind, "memory");
    assert_eq!(remote.info().protocol, rpc::RPC_VERSION);
    assert!(!remote.info().read_only);
    let report =
        conformance::run("rpc+memory", &remote, remote.capabilities()).expect("conformance");
    assert!(
        report
            .checks
            .iter()
            .any(|check| check == "xattr_unsupported")
    );
    assert!(
        report
            .checks
            .iter()
            .any(|check| check == "rename_dir_carried")
    );
    assert_eq!(
        volume.paths(),
        Vec::<String>::new(),
        "the fixture is cleaned up through the RPC"
    );
    drop(remote);
    let _ = server.join();
}

#[test]
fn the_rpc_transport_carries_the_grant_refusal_and_the_read_only_flag() {
    let dir = tempfile::tempdir().expect("tempdir");
    let socket = dir.path().join("v1.sock");
    let listener = UnixListener::bind(&socket).expect("bind");
    let volume = std::sync::Arc::new(MemVolume::named("fixture"));
    volume.seed("/keep.txt", b"kept").expect("seed");
    volume.refuse_writes(Some("share.write denied: no grant"));
    let info = info_json(volume.name(), volume.kind(), false, &volume.capabilities());
    let server = {
        let volume = std::sync::Arc::clone(&volume);
        thread::spawn(move || {
            for stream in listener.incoming().take(1).flatten() {
                let _ = rpc::serve_connection(stream, volume.as_ref(), &info);
            }
        })
    };
    let remote = RemoteVolume::connect(&socket).expect("connect");
    conformance::expect_refusals("rpc+memory", &remote, "/keep.txt").expect("refusals");
    match remote.setxattr("/keep.txt", "user.x", b"v") {
        Err(VfsError::Unsupported(_)) => {}
        other => panic!("expected E_UNSUPPORTED, got {other:?}"),
    }
    drop(remote);
    let _ = server.join();
}

#[test]
fn a_read_only_transport_is_declared_by_info_and_refuses_writes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let socket = dir.path().join("v2.sock");
    let listener = UnixListener::bind(&socket).expect("bind");
    let volume = std::sync::Arc::new(MemVolume::named("ro-fixture"));
    volume.seed("/a.txt", b"a").expect("seed");
    let info = info_json(volume.name(), volume.kind(), true, &volume.capabilities());
    let server = {
        let volume = std::sync::Arc::clone(&volume);
        thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                let _ = rpc::serve_connection(stream, volume.as_ref(), &info);
            }
        })
    };
    let remote = RemoteVolume::connect(&socket).expect("connect");
    assert!(remote.read_only(), "the read-only flag comes from Info");
    assert!(matches!(
        remote.create("/b.txt", 0o644),
        Err(VfsError::ReadOnly)
    ));
    // the read-only flag is the endpoint's; the in-memory volume itself was not switched
    assert_eq!(remote.read("/a.txt", 0, 8).expect("read"), b"a");
    drop(remote);
    let _ = server.join();
}
