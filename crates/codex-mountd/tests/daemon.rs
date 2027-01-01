//! `codex-mountd` through its real control socket and volume endpoints, with the in-memory source
//! injected (ORD-191 / T195): mount → one RPC endpoint per volume → the conformance suite over
//! the endpoint → unmount → restore from the persisted set.

use std::sync::Arc;
use std::thread;

use codex_mountd::{Daemon, Opened};
use codex_vfs::Volume;
use codex_vfs::caps::Capabilities;
use codex_vfs::conformance;
use codex_vfs::control::{
    CONTROL_VERSION, ControlRequest, Source, control_call, control_socket, state_file,
    volume_socket,
};
use codex_vfs::mem::MemVolume;
use codex_vfs::remote::RemoteVolume;
use serde_json::Value;
use tempfile::TempDir;

fn memory_opener() -> codex_mountd::Opener {
    Box::new(
        |source: &Source, _state_dir: &std::path::Path| -> Result<Opened, String> {
            let label = source.label();
            let volume = Arc::new(MemVolume::named(&label));
            volume
                .seed("/notes.txt", b"v1 notes\n")
                .map_err(|error| error.to_string())?;
            Ok(Opened {
                volume: volume as Arc<dyn Volume>,
                name: label,
                kind: "memory".to_string(),
                read_only: false,
                capabilities: Capabilities::memory(),
            })
        },
    )
}

fn share(alias: &str, share: &str) -> Source {
    Source::Share {
        alias: alias.to_string(),
        share: share.to_string(),
        prefix: String::new(),
        read_only: false,
    }
}

fn start_daemon(state: &std::path::Path) -> (Arc<Daemon>, thread::JoinHandle<()>) {
    let daemon = Arc::new(Daemon::with_opener(state, memory_opener()));
    let listener = daemon.bind_control().expect("bind control");
    let serving = Arc::clone(&daemon);
    let handle = thread::spawn(move || serving.serve_control(listener));
    (daemon, handle)
}

fn stop(daemon: &Arc<Daemon>, handle: thread::JoinHandle<()>) {
    let _ = daemon.handle(ControlRequest::Stop);
    let _ = handle.join();
    daemon.cleanup();
}

#[test]
fn mount_serves_one_endpoint_per_volume_and_unmount_closes_it() {
    let temp = TempDir::new().expect("tempdir");
    let state = temp.path().join("state");
    std::fs::create_dir_all(&state).expect("state");
    let (daemon, handle) = start_daemon(&state);

    let ping = control_call(
        &state,
        &ControlRequest::Ping {
            version: CONTROL_VERSION,
        },
    )
    .expect("ping");
    assert_eq!(ping["pong"], true);
    assert_eq!(ping["version"], CONTROL_VERSION);

    let mounted = control_call(
        &state,
        &ControlRequest::Mount {
            source: share("a", "proj"),
        },
    )
    .expect("mount");
    assert_eq!(mounted["volume"], "v1");
    assert_eq!(mounted["state"], "serving");
    assert_eq!(mounted["kind"], "memory");
    assert_eq!(mounted["read_only"], false);
    assert_eq!(mounted["capabilities"]["xattr"], false);
    let socket = mounted["socket"].as_str().expect("socket").to_string();
    assert_eq!(socket, volume_socket(&state, "v1").to_string_lossy());
    assert!(
        socket.len() < 80,
        "the volume socket path is short: {socket}"
    );

    // a second mount of the same source is the same volume (idempotent)
    let again = control_call(
        &state,
        &ControlRequest::Mount {
            source: share("a", "proj"),
        },
    )
    .expect("mount again");
    assert_eq!(again["volume"], "v1");

    // the endpoint answers the RPC: read the seeded file and pass the conformance suite
    let remote = RemoteVolume::connect(std::path::Path::new(&socket)).expect("connect");
    assert_eq!(remote.info().kind, "memory");
    assert_eq!(remote.info().capabilities, Capabilities::memory());
    assert_eq!(
        remote.read("/notes.txt", 0, 64).expect("read"),
        b"v1 notes\n"
    );
    let report =
        conformance::run("mountd+rpc+memory", &remote, remote.capabilities()).expect("conformance");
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
    drop(remote);

    // the list reports the volume
    let list = control_call(&state, &ControlRequest::List).expect("list");
    assert_eq!(list["volumes"].as_array().map(Vec::len), Some(1));
    assert_eq!(list["volumes"][0]["volume"], "v1");

    // unmount closes the endpoint: the socket is gone and no new connection is accepted
    let unmounted = control_call(
        &state,
        &ControlRequest::Unmount {
            volume: "v1".to_string(),
        },
    )
    .expect("unmount");
    assert_eq!(unmounted["unmounted"], "v1");
    assert!(
        !std::path::Path::new(&socket).exists(),
        "the endpoint is removed"
    );
    assert!(RemoteVolume::connect(std::path::Path::new(&socket)).is_err());
    let list = control_call(&state, &ControlRequest::List).expect("list");
    assert_eq!(list["volumes"].as_array().map(Vec::len), Some(0));

    // the persisted set is now empty
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(state_file(&state)).expect("state file"))
            .expect("json");
    assert_eq!(saved["volumes"].as_array().map(Vec::len), Some(0));

    stop(&daemon, handle);
    assert!(
        !control_socket(&state).exists(),
        "the control socket is removed on stop"
    );
}

#[test]
fn a_restarted_daemon_restores_the_persisted_set_and_keeps_the_volume_id() {
    let temp = TempDir::new().expect("tempdir");
    let state = temp.path().join("state");
    std::fs::create_dir_all(&state).expect("state");
    let (daemon, handle) = start_daemon(&state);
    let mounted = control_call(
        &state,
        &ControlRequest::Mount {
            source: Source::Home {
                alias: "a".to_string(),
                set: "work".to_string(),
            },
        },
    )
    .expect("mount");
    assert_eq!(mounted["volume"], "v1");
    let home_socket = mounted["socket"].as_str().expect("socket").to_string();
    // the daemon stops (SIGTERM-like): the persisted set survives
    let _ = daemon.handle(ControlRequest::Stop);
    let _ = handle.join();
    daemon.cleanup();
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(state_file(&state)).expect("state file"))
            .expect("json");
    assert_eq!(saved["volumes"][0]["volume"], "v1");
    assert_eq!(saved["volumes"][0]["source"]["kind"], "home");

    // a fresh daemon over the same state dir restores it before serving
    let restored = Arc::new(Daemon::with_opener(&state, memory_opener()));
    restored.restore();
    let listener = restored.bind_control().expect("bind");
    let serving = Arc::clone(&restored);
    let handle = thread::spawn(move || serving.serve_control(listener));
    let list = control_call(&state, &ControlRequest::List).expect("list");
    assert_eq!(list["volumes"].as_array().map(Vec::len), Some(1));
    assert_eq!(list["volumes"][0]["volume"], "v1");
    assert_eq!(list["volumes"][0]["state"], "serving");
    assert_eq!(
        list["volumes"][0]["socket"].as_str(),
        Some(home_socket.as_str())
    );
    assert_eq!(list["volumes"][0]["source"]["set"], "work");
    let remote =
        RemoteVolume::connect(std::path::Path::new(&home_socket)).expect("connect after restore");
    assert_eq!(
        remote.read("/notes.txt", 0, 64).expect("read"),
        b"v1 notes\n"
    );
    drop(remote);
    stop(&restored, handle);
}

#[test]
fn a_failed_source_is_typed_and_control_versions_are_checked() {
    let temp = TempDir::new().expect("tempdir");
    let state = temp.path().join("state");
    std::fs::create_dir_all(&state).expect("state");
    let daemon = Arc::new(Daemon::with_opener(
        &state,
        Box::new(
            |_source: &Source, _state: &std::path::Path| -> Result<Opened, String> {
                Err("E_NOT_FOUND: no share `nope` on the peer".to_string())
            },
        ),
    ));
    let failed = daemon.handle(ControlRequest::Mount {
        source: share("a", "nope"),
    });
    assert!(!failed.ok);
    let error = failed.error.expect("error");
    assert_eq!(error.code, "E_MOUNT_SOURCE");
    assert!(error.message.contains("no share `nope`"));

    let bad_version = daemon.handle(ControlRequest::Ping { version: 99 });
    assert!(!bad_version.ok);
    assert_eq!(bad_version.error.expect("error").code, "E_UNSUPPORTED");

    let missing = daemon.handle(ControlRequest::Unmount {
        volume: "v404".to_string(),
    });
    assert_eq!(missing.error.expect("error").code, "E_NOT_FOUND");
    // nothing was mounted, so nothing was persisted
    assert!(
        !state_file(&state).exists()
            || daemon.list_json()["volumes"].as_array().map(Vec::len) == Some(0)
    );
}
