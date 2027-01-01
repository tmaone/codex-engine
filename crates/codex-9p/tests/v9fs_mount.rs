//! Linux-only (best-effort CI leg; ORD-194 / T198): `mount -t 9p` with the kernel `v9fs` client
//! against the codex-9p server over a Unix socket (`trans=unix,port=<socket>`). Ignored by
//! default; the pure-Rust client tests (`tests/conformance.rs`) are the acceptance everywhere.
//! When the runner cannot mount (no root, no 9p module), the test records that and returns.
#![cfg(target_os = "linux")]

use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use codex_9p::server::{Server, ServerOptions};
use codex_vfs::Volume;
use codex_vfs::mem::MemVolume;
use tempfile::TempDir;

#[test]
#[ignore = "needs root and the 9p kernel module (CI ubuntu leg, best-effort)"]
fn linux_v9fs_mounts_the_export() {
    let memory = MemVolume::new();
    memory.mkdir("/dir", 0o755).expect("mkdir");
    memory.seed("/hello.txt", b"hello from 9p\n").expect("seed");
    let volume: Arc<dyn Volume> = Arc::new(memory);
    let dir = TempDir::new().expect("tempdir");
    let socket = dir.path().join("9p.sock");
    let mountpoint = dir.path().join("mnt");
    std::fs::create_dir_all(&mountpoint).expect("mountpoint");
    let server = Arc::new(Server::new(volume, ServerOptions::default()));
    let listen = socket.clone();
    thread::spawn(move || {
        let _ = server.serve_unix(&listen);
    });
    for _ in 0..100 {
        if socket.exists() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let options = format!(
        "trans=unix,version=9p2000.L,uname=root,access=any,port={}",
        socket.display()
    );
    let mounted = Command::new("sudo")
        .args([
            "-n",
            "mount",
            "-t",
            "9p",
            "-o",
            &options,
            "codex",
            &mountpoint.to_string_lossy(),
        ])
        .output();
    let mounted = match mounted {
        Ok(output) if output.status.success() => output,
        Ok(output) => {
            eprintln!(
                "the runner could not mount 9p ({}); the pure-Rust client test is the acceptance",
                String::from_utf8_lossy(&output.stderr).trim()
            );
            return;
        }
        Err(error) => {
            eprintln!("could not run mount: {error}; the pure-Rust client test is the acceptance");
            return;
        }
    };
    let _ = mounted;
    let text = std::fs::read_to_string(mountpoint.join("hello.txt")).expect("read through v9fs");
    assert_eq!(text, "hello from 9p\n");
    assert!(
        mountpoint.join("dir").is_dir(),
        "the directory through v9fs"
    );
    let unmounted = Command::new("sudo")
        .args(["-n", "umount", &mountpoint.to_string_lossy()])
        .status()
        .expect("umount");
    assert!(unmounted.success(), "umount -t 9p");
}
