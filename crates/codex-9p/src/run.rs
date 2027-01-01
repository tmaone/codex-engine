//! `codex-9p` — the 9P2000.L export of a codex-mountd volume (ORD-194 / T198).
//!
//! ```text
//! codex-9p --socket <codex-mountd volume endpoint> --listen <unix socket path> [--tcp 127.0.0.1:564]
//! ```
//!
//! It connects to the volume's RPC endpoint as a `RemoteVolume` (the daemon owns the sources;
//! writes go through the gate and the audit) and serves 9P2000.L on the socket. Linux:
//! `mount -t 9p -o trans=unix,version=9p2000.L,uname=<user>,access=any aname=<alias> <dir>`.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{Server, ServerOptions};
use codex_vfs::RemoteVolume;

fn usage() -> ! {
    eprintln!(
        "usage: codex-9p --socket <volume endpoint> --listen <unix socket> [--tcp <addr>] [--msize <n>]\n  serve the volume at `--socket` over 9P2000.L on the socket file (and, opt-in, a TCP address)"
    );
    std::process::exit(2);
}

/// The adapter entry (`codexd 9p …`, ORD-200 / T204): serve the volume over 9P2000.L.
pub fn run() {
    let mut argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().is_some_and(|arg| arg == "9p") {
        argv.remove(0);
    }
    let mut socket: Option<PathBuf> = None;
    let mut listen: Option<PathBuf> = None;
    let mut tcp: Option<String> = None;
    let mut msize: u32 = 65_536;
    let mut index = 0;
    while index < argv.len() {
        let flag = argv[index].as_str();
        let mut value = || -> String {
            index += 1;
            match argv.get(index) {
                Some(value) => value.clone(),
                None => {
                    eprintln!("codex-9p: `{flag}` needs a value");
                    usage();
                }
            }
        };
        match flag {
            "--socket" => socket = Some(PathBuf::from(value())),
            "--listen" => listen = Some(PathBuf::from(value())),
            "--tcp" => tcp = Some(value()),
            "--msize" => {
                let raw = value();
                match raw.parse() {
                    Ok(parsed) => msize = parsed,
                    Err(_) => {
                        eprintln!("codex-9p: `--msize` needs a number, not `{raw}`");
                        usage();
                    }
                }
            }
            other => {
                eprintln!("codex-9p: unknown argument `{other}`");
                usage();
            }
        }
        index += 1;
    }
    let Some(socket) = socket else {
        usage();
    };
    if listen.is_none() && tcp.is_none() {
        usage();
    }
    let remote = match RemoteVolume::connect(&socket) {
        Ok(remote) => remote,
        Err(message) => {
            eprintln!("codex-9p: {message}");
            std::process::exit(1);
        }
    };
    let read_only = codex_vfs::Volume::read_only(&remote);
    if read_only && tcp.is_some() {
        eprintln!("codex-9p: the volume is read-only; serving it read-only over TCP");
    }
    let volume: Arc<dyn codex_vfs::Volume> = Arc::new(remote);
    let options = ServerOptions {
        msize,
        ..ServerOptions::default()
    };
    let server = Arc::new(Server::new(volume, options));
    eprintln!(
        "codex-9p: serving 9P2000.L (msize {msize}) on {}",
        listen
            .as_deref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| tcp.clone().unwrap_or_default())
    );
    if let Some(path) = &listen {
        let server = Arc::clone(&server);
        let path = path.clone();
        std::thread::spawn(move || {
            if let Err(error) = server.serve_unix(&path) {
                eprintln!("codex-9p: the Unix listener failed: {error}");
                std::process::exit(1);
            }
        });
        // the uid/gid of the files the server reports: the process's own (the socket's owner)
        if let Ok(metadata) = std::fs::metadata(Path::new(&socket)) {
            eprintln!(
                "codex-9p: volume owned by uid {} gid {}",
                metadata.uid(),
                metadata.gid()
            );
        }
    }
    if let Some(addr) = &tcp {
        let server = Arc::clone(&server);
        let addr = addr.clone();
        if let Err(error) = server.serve_tcp(&addr) {
            eprintln!("codex-9p: the TCP listener failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    // the Unix listener runs in its thread; park the main thread on it
    loop {
        std::thread::park();
    }
}
